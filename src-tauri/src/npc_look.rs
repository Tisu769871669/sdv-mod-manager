//! NPC 外观选择模块：按数据契约 v1 生成 `looks.json` / `choices.json`、管理 XNB->PNG 增量缓存、
//! 安装/更新/停用内置 SMAPI 模组 `SdvModManager.NpcLook`（走事务机制支持后悔药撤销）以及提供全部相关 IPC 命令。

use super::*;
use crate::npc::{
    self, decode_vanilla_portrait_ref, decode_xnb_to_png_bytes, is_non_npc_asset, json_scalar_str,
    match_vanilla_npc, normalize_rel_path, parse_cp_priority, png_dimensions, read_json_bounded,
    read_json_bounded_inner, split_outside_tokens, target_field_strings, xnb_dimensions,
    LazyCompFiles, MAX_IMAGE_BYTES, MAX_INCLUDES_PER_COMPONENT, MAX_INCLUDE_DEPTH, VANILLA_NPCS,
};
use crate::ops::Undo;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::Read;
use std::sync::Mutex;

/// 内置 SMAPI 模组固定 UniqueID
pub const BUILTIN_MOD_UID: &str = "SdvModManager.NpcLook";
/// 内置 SMAPI 模组默认安装目录名（位于 `Mods/SdvModManager.NpcLook/`）
pub const BUILTIN_MOD_DIR_NAME: &str = "SdvModManager.NpcLook";

/// 内嵌内置模组清单与 DLL（合流时替换为 C# worker 编译产物）
const BUNDLED_MANIFEST: &[u8] = include_bytes!("../resources/npc-look/manifest.json");
const BUNDLED_DLL: &[u8] = include_bytes!("../resources/npc-look/SdvModManager.NpcLook.dll");
const BUILTIN_DLL_NAME: &str = "SdvModManager.NpcLook.dll";
// 与已验收的 Release 资源绑定，升级内置 DLL 时须同步核对。
const BUNDLED_DLL_SHA256: &str = "5fd5ba423bc35055b55766eb3f12ec5d2a5a57a2a52b11e3ed8f3b65e4c65094";

pub(super) fn builtin_dll_present(dir: &Path) -> bool {
    checked(dir, BUILTIN_DLL_NAME).is_ok_and(|p| {
        long_path(&p)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    })
}

fn verify_builtin_dll(path: &Path) -> AppResult<()> {
    if app_update::sha256_file(path)? != BUNDLED_DLL_SHA256 {
        return Err(AppError::new(
            "IO_ERROR",
            "内置模组程序文件的 SHA-256 校验失败，请检查杀毒软件的隔离记录或重新下载管家。",
        ));
    }
    Ok(())
}

// 同版修复仅发布一个文件，不能用重建模组目录的升级流程覆盖玩家自定义内容。
fn repair_builtin_dll(bi: &BuiltinInstallInfo, bundled: &str) -> AppResult<()> {
    use std::io::Write;
    if bi.installed_version != bundled {
        return Err(AppError::invalid(format!(
            "已安装的内置模组 v{} 与管家内嵌的 v{bundled} 不一致，请使用对应版本的管家修复。",
            bi.installed_version
        )));
    }
    let target = checked(&bi.dir, BUILTIN_DLL_NAME)?;
    let mut tmp = tempfile::NamedTempFile::new_in(long_path(&bi.dir))?;
    tmp.write_all(BUNDLED_DLL)?;
    tmp.as_file().sync_all()?;
    verify_builtin_dll(tmp.path())?;
    let dest = long_path(&target);
    match dest.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => tmp.persist_noclobber(&dest),
        Ok(m) if !link(&m) && m.is_file() && m.len() == 0 => tmp.persist(&dest),
        Ok(_) => {
            return Err(AppError::invalid(
                "内置模组 DLL 位置已被占用或内容已改变，未覆盖，请刷新后重试。",
            ))
        }
        Err(e) => return Err(e.into()),
    }
    .map_err(|e| {
        AppError::new(
            "IO_ERROR",
            format!(
                "无法补回内置模组 DLL，请检查文件占用和隔离记录。{}",
                e.error
            ),
        )
    })?;
    verify_builtin_dll(&target)
}

/// 最大动态 Token 组合展开上限，防止病态配置导致组合爆炸
const MAX_BRANCH_COMBINATIONS: usize = 32;

// ─────────────────────── 数据契约 v1 文件模型（camelCase） ───────────────────────

/// `Mods/SdvModManager.NpcLook/looks.json` 顶层结构
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LooksFile {
    pub version: u32,
    pub generated_at: String,
    pub npcs: BTreeMap<String, LooksNpcEntry>,
}

/// `looks.json` 中单个 NPC 的外观候选
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LooksNpcEntry {
    pub display_name: String,
    pub portraiture_managed: bool,
    pub portrait: LooksSlot,
    pub sprite: LooksSlot,
    /// V1.5：Portraiture 高清立绘候选槽位（为空时跳过序列化以保持 V1.4 输出精简兼容）
    #[serde(default, skip_serializing_if = "HdLooksSlot::is_empty")]
    pub hd: HdLooksSlot,
}

/// `looks.json` 中单个 NPC 的 Portraiture 高清立绘槽位
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HdLooksSlot {
    #[serde(default)]
    pub options: Vec<HdLookOption>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<HdScanWarning>,
}

impl HdLooksSlot {
    pub fn is_empty(&self) -> bool {
        self.options.is_empty() && self.warnings.is_empty()
    }
}

/// `looks.json` 中的单个 Portraiture 高清候选方案
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HdLookOption {
    /// 与 `choices.json` `hd` 字段一致：`"vanilla"` 或 Portraiture 运行时文件夹名
    pub id: String,
    /// 传给 Portraiture `TextureLoader.setPreset` 的文件夹名（不用高清固定为 `"Vanilla"`）
    pub folder: String,
    /// 面向玩家展示的名称
    pub name: String,
    /// `"vanilla"` | `"direct_folder"` | `"content_pack"` | `"hdp_aggregate"` | `"hdp_sideload"`
    pub source_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_unique_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suite_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rel_path: Option<String>,
    #[serde(default)]
    pub requires_portraiture_plus: bool,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub variants: Vec<HdLookVariant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<HdThumbnailSource>,
}

/// `looks.json` 中单个高清方案下的季节/地点/节日条件变体
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HdLookVariant {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_tokens: Vec<String>,
    #[serde(default)]
    pub is_animated: bool,
    #[serde(default)]
    pub requires_portraiture_plus: bool,
    pub label: String,
}

/// `looks.json` 中高清候选方案的缩略图来源定义
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HdThumbnailSource {
    /// `"mod_asset"` | `"cache_png"`
    pub kind: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suite_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    pub width: u32,
    pub height: u32,
    pub tile_size: u32,
}

/// `looks.json` 中 Portraiture 不可读或异常文件的扫描告警
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HdScanWarning {
    pub rel_path: String,
    pub reason: String,
}

/// 单个外观槽位（立绘或行走图）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LooksSlot {
    pub default_option_id: String,
    pub options: Vec<LookOption>,
}

/// 单个候选方案（对应一个模组套件或 `"vanilla"`）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookOption {
    pub id: String,
    pub name: String,
    pub partial: bool,
    pub notes: Vec<String>,
    pub variants: Vec<LookVariant>,
}

/// 贴图来源：绝对路径 PNG 文件，或无冲突的既有游戏资产名
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LookTexture {
    File(String),
    Asset(String),
}

/// 单个方案中的具体条件变体（已按从具体到一般排序，末尾必为无条件兜底项）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookVariant {
    pub texture: LookTexture,
    pub season: Option<String>,
    pub indoors: bool,
    pub outdoors: bool,
    pub is_island_attire: bool,
    pub condition: Option<String>,
    pub label: String,
}

/// `Mods/SdvModManager.NpcLook/choices.json` 顶层结构
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoicesFile {
    pub version: u32,
    #[serde(default)]
    pub npcs: BTreeMap<String, ChoiceNpcEntry>,
}

/// `choices.json` 中单个 NPC 的选择记录（`None` 或缺省表示默认；`hd` 为 `None` 表示不干预 Portraiture）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceNpcEntry {
    #[serde(default)]
    pub portrait: Option<String>,
    #[serde(default)]
    pub sprite: Option<String>,
    /// V1.5：`None` = 跟随 Portraiture，`Some("vanilla")` = 不用高清，`Some(folder)` = 指定高清文件夹
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd: Option<String>,
}

impl ChoiceNpcEntry {
    pub fn is_all_default(&self) -> bool {
        self.portrait.is_none() && self.sprite.is_none() && self.hd.is_none()
    }
}

/// 探测本机模组库中 Portraiture 与 PortraiturePlus 的安装启用状态及当前全局 active 文件夹
fn detect_portraiture_framework_state(
    mods_root: &Path,
    suites: &[ModSuite],
) -> (bool, bool, bool, Option<String>) {
    let mut p_installed = false;
    let mut p_enabled = false;
    let mut p_plus_enabled = false;
    let mut p_rel: Option<String> = None;

    for s in suites {
        for c in &s.components {
            if c.unique_id.eq_ignore_ascii_case("Platonymous.Portraiture") {
                p_installed = true;
                if c.enabled {
                    p_enabled = true;
                    p_rel = Some(c.rel_path.clone());
                } else if p_rel.is_none() {
                    p_rel = Some(c.rel_path.clone());
                }
            } else if c.unique_id.eq_ignore_ascii_case("Arborsm.PortraiturePlus") && c.enabled {
                p_plus_enabled = true;
            }
        }
    }

    let active_folder = p_rel.and_then(|rel| {
        let dir = checked_existing(mods_root, &rel).ok()?;
        let cfg_val = read_json_bounded(&dir.join("config.json"))?;
        scanner::field(&cfg_val, "active")
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    });

    (p_installed, p_enabled, p_plus_enabled, active_folder)
}

/// 干跑与诊断用统计信息（记录实际覆盖数、partial 原因分布及预览元数据）
#[derive(Debug, Clone, Default)]
pub struct BuildLooksReport {
    pub looks: LooksFile,
    /// 可切换立绘的 NPC 数量（至少 2 套立绘方案）
    pub portrait_switchable_count: usize,
    /// 可切换行走图的 NPC 数量（至少 2 套行走图方案）
    pub sprite_switchable_count: usize,
    /// 至少一种类型可切换的 NPC 总数
    pub switchable_total_count: usize,
    /// `partial` 原因分布统计（原因标签 -> 命中 Option 次数）
    pub partial_reason_counts: BTreeMap<String, usize>,
    /// 供前端预览复用的 (npc_id, kind, option_id) -> 预览引用
    pub previews: HashMap<(String, String, String), NpcAvatarRef>,
    /// 尚无可切换槽位、但存在 Portraiture 高清扫描告警的角色（npc_key_lower -> (npc_id, display_name, warnings)）
    pub hd_warnings_only: HashMap<String, (String, String, Vec<HdScanWarning>)>,
}

/// 读取打包进 exe 的内置模组版本号
pub fn bundled_version() -> String {
    serde_json::from_slice::<Value>(BUNDLED_MANIFEST)
        .ok()
        .and_then(|v| {
            scanner::field(&v, "Version")
                .as_str()
                .map(|s| s.trim().to_owned())
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "0.1.0".into())
}

// ─────────────────────── 纯 Rust SHA-256（用于 XNB 缓存内容哈希） ───────────────────────

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// 计算字节切片的 SHA-256 十六进制小写摘要（零外部依赖，遵循 FIPS 180-4）
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, chunk) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{word:08x}");
    }
    hex
}

/// XNB 缓存项：(缓存 PNG 路径, 宽, 高)
type XnbCacheEntry = Option<(PathBuf, u32, u32)>;

/// 增量将 `.xnb` 解码为 PNG 并按内容哈希落盘到 `cache_dir`；若 `cache_dir` 为 None 仅校验尺寸不写盘。
struct XnbCache<'a> {
    cache_dir: Option<&'a Path>,
    memo: Mutex<HashMap<PathBuf, XnbCacheEntry>>,
}

impl<'a> XnbCache<'a> {
    fn new(cache_dir: Option<&'a Path>) -> Self {
        Self {
            cache_dir,
            memo: Mutex::default(),
        }
    }

    /// 返回 (缓存 PNG 绝对路径或虚拟路径, width, height)
    fn resolve(&self, xnb_path: &Path) -> Option<(PathBuf, u32, u32)> {
        if let Some(cached) = self
            .memo
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(xnb_path)
            .cloned()
        {
            return cached;
        }
        let computed = self.resolve_uncached(xnb_path);
        self.memo
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(xnb_path.to_path_buf(), computed.clone());
        computed
    }

    fn resolve_uncached(&self, xnb_path: &Path) -> Option<(PathBuf, u32, u32)> {
        let meta = xnb_path.symlink_metadata().ok()?;
        if link(&meta) || !meta.is_file() || meta.len() > MAX_IMAGE_BYTES {
            return None;
        }
        let Some(cache_dir) = self.cache_dir else {
            let (w, h) = xnb_dimensions(xnb_path)?;
            return Some((xnb_path.to_path_buf(), w, h));
        };
        let mut raw = Vec::with_capacity(meta.len() as usize);
        fs::File::open(xnb_path)
            .ok()?
            .take(MAX_IMAGE_BYTES + 1)
            .read_to_end(&mut raw)
            .ok()?;
        if raw.len() as u64 > MAX_IMAGE_BYTES {
            return None;
        }
        let hash = sha256_hex(&raw);
        let out_path = cache_dir.join(format!("{}.png", &hash[..24]));
        if let Ok(m) = out_path.symlink_metadata() {
            if !link(&m) && m.is_file() && m.len() > 24 {
                let (w, h) = png_dimensions(&out_path);
                if w > 0 && h > 0 {
                    return Some((out_path, w, h));
                }
            }
        }
        let (w, h, png_bytes) = decode_xnb_to_png_bytes(xnb_path, MAX_IMAGE_BYTES).ok()?;
        fs::create_dir_all(cache_dir).ok()?;
        visual::atomic(&out_path, &png_bytes).ok()?;
        Some((out_path, w, h))
    }
}

// ─────────────────────── 增强型 CP Token 与分支动态 Token 上下文 ───────────────────────

#[derive(Clone, Debug)]
struct DynBranch {
    value: String,
    /// `None` 表示无条件；`Some(w)` 表示生效需满足的运行时 When 条件
    when: Option<Value>,
}

/// 跨模组共享静态环境（已启用 UniqueID 与各模组当前 config.json 值）
#[derive(Default)]
struct SharedEnv {
    enabled_uids: HashSet<String>,
    /// lowercase_uid -> (lowercase_config_key -> scalar_value)
    all_configs: HashMap<String, HashMap<String, String>>,
}

#[derive(Clone)]
struct LookTokenCtx {
    /// 静态单值 token（含 modid、config、已静态收敛的 DynamicTokens）
    static_values: HashMap<String, String>,
    /// 本地 config.json / ConfigSchema 键值（小写）
    config_keys: HashMap<String, String>,
    /// 含运行时条件分支的 DynamicTokens
    branch_tokens: HashMap<String, Vec<DynBranch>>,
    env: Arc<SharedEnv>,
}

fn load_component_config_map(dir: &Path, doc: Option<&Value>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(doc) = doc {
        if let Some(schema) = scanner::field(doc, "ConfigSchema").as_object() {
            for (k, spec) in schema {
                if let Some(def) = json_scalar_str(scanner::field(spec, "Default")) {
                    map.insert(k.trim().to_ascii_lowercase(), def);
                }
            }
        }
    }
    if let Ok(cfg_path) = checked(dir, "config.json") {
        if let Some(cfg) = read_json_bounded(&cfg_path) {
            if let Some(obj) = cfg.as_object() {
                for (k, v) in obj {
                    if let Some(val) = json_scalar_str(v) {
                        map.insert(k.trim().to_ascii_lowercase(), val);
                    }
                }
            }
        }
    }
    map
}

fn split_contains_arg(raw_key: &str) -> (&str, Option<&str>) {
    let mut parts = raw_key.split('|');
    let head = parts.next().unwrap_or(raw_key).trim();
    for p in parts {
        let pt = p.trim();
        if pt.len() >= "contains=".len()
            && pt[.."contains=".len()].eq_ignore_ascii_case("contains=")
        {
            return (head, Some(pt["contains=".len()..].trim()));
        }
    }
    (head, None)
}

fn value_contains_any(actual: &str, needle_list: &str) -> bool {
    let actual_items: Vec<&str> = actual
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    needle_list
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|needle| {
            if actual_items.len() > 1 {
                actual_items.iter().any(|a| a.eq_ignore_ascii_case(needle))
            } else {
                actual.eq_ignore_ascii_case(needle)
                    || actual
                        .to_ascii_lowercase()
                        .contains(&needle.to_ascii_lowercase())
            }
        })
}

fn eval_bool_str(expected: &str, actual_bool: bool) -> bool {
    let actual = if actual_bool { "true" } else { "false" };
    expected
        .split(',')
        .map(str::trim)
        .any(|c| c.eq_ignore_ascii_case(actual))
}

impl LookTokenCtx {
    fn from_root_doc(dir: &Path, unique_id: &str, doc: &Value, env: Arc<SharedEnv>) -> Self {
        let config_keys = load_component_config_map(dir, Some(doc));
        let mut static_values = config_keys.clone();
        static_values.insert("modid".into(), unique_id.trim().to_owned());
        let mut ctx = Self {
            static_values,
            config_keys,
            branch_tokens: HashMap::new(),
            env,
        };
        ctx.ingest_dynamic_tokens(doc);
        ctx
    }

    fn ingest_dynamic_tokens(&mut self, doc: &Value) {
        let Some(arr) = scanner::field(doc, "DynamicTokens").as_array() else {
            return;
        };
        for item in arr {
            let Some(name) = scanner::field(item, "Name").as_str() else {
                continue;
            };
            let Some(val_raw) = json_scalar_str(scanner::field(item, "Value")) else {
                continue;
            };
            let key = name.trim().to_ascii_lowercase();
            let when = scanner::field(item, "When");
            if when.is_null() {
                let expanded = self.expand_static_only(&val_raw, None, None);
                self.branch_tokens.remove(&key);
                if !expanded.contains("{{") {
                    self.static_values.insert(key, expanded);
                } else {
                    self.static_values.remove(&key);
                    self.branch_tokens.insert(
                        key,
                        vec![DynBranch {
                            value: expanded,
                            when: None,
                        }],
                    );
                }
                continue;
            }
            match self.eval_static_when(when, None, None) {
                StaticWhenEval::AlwaysFalse => {
                    // 当前配置或模组环境下明确不生效，忽略此分支
                }
                StaticWhenEval::AlwaysTrue => {
                    let expanded = self.expand_static_only(&val_raw, None, None);
                    self.branch_tokens.remove(&key);
                    if !expanded.contains("{{") {
                        self.static_values.insert(key, expanded);
                    } else {
                        self.static_values.remove(&key);
                        self.branch_tokens.insert(
                            key,
                            vec![DynBranch {
                                value: expanded,
                                when: None,
                            }],
                        );
                    }
                }
                StaticWhenEval::Runtime(rem_when) => {
                    let expanded = self.expand_static_only(&val_raw, None, None);
                    let entry = self.branch_tokens.entry(key.clone()).or_default();
                    if entry.is_empty() {
                        if let Some(prev) = self.static_values.remove(&key) {
                            entry.push(DynBranch {
                                value: prev,
                                when: None,
                            });
                        }
                    }
                    entry.push(DynBranch {
                        value: expanded,
                        when: Some(Value::Object(rem_when)),
                    });
                }
            }
        }
    }

    /// 静态求值单个 When 对象：剥离静态成立的键；若任一键静态不成立返回 AlwaysFalse；其余运行时键保留
    fn eval_static_when(
        &self,
        when: &Value,
        files: Option<&LazyCompFiles<'_>>,
        from_file_expanded: Option<&str>,
    ) -> StaticWhenEval {
        let Some(obj) = when.as_object() else {
            return StaticWhenEval::AlwaysTrue;
        };
        let mut remaining = serde_json::Map::new();
        for (raw_k, raw_v) in obj {
            let Some(expected_raw) = json_scalar_str(raw_v) else {
                remaining.insert(raw_k.clone(), raw_v.clone());
                continue;
            };
            let expected = self.expand_static_only(&expected_raw, None, from_file_expanded);
            let expanded_k = self.expand_static_only(raw_k, None, from_file_expanded);
            let (head, contains_arg) = split_contains_arg(&expanded_k);
            let head_lower = head.to_ascii_lowercase();

            // 1. HasMod
            if head_lower == "hasmod" {
                let present = if let Some(arg) = contains_arg {
                    let has = arg
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .any(|u| self.env.enabled_uids.contains(&u.to_ascii_lowercase()));
                    eval_bool_str(&expected, has)
                } else {
                    expected
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .any(|u| self.env.enabled_uids.contains(&u.to_ascii_lowercase()))
                };
                if !present {
                    return StaticWhenEval::AlwaysFalse;
                }
                continue;
            }

            // 2. HasFile:<path>
            if let Some(rest) = strip_prefix_ignore_case(head, "hasfile:") {
                if let Some(f) = files {
                    let path_part = rest.trim().replace('\\', "/");
                    if !path_part.contains("{{") {
                        let exists = normalize_rel_path("", &path_part)
                            .and_then(|rel| f.index().get(&rel))
                            .is_some();
                        if !eval_bool_str(&expected, exists) {
                            return StaticWhenEval::AlwaysFalse;
                        }
                        continue;
                    }
                }
                remaining.insert(expanded_k, Value::String(expected));
                continue;
            }

            // 3. Spiderbuttons.CMCT/Config: <uid>, <key>
            if let Some(rest) = strip_prefix_ignore_case(head, "spiderbuttons.cmct/config:")
                .or_else(|| strip_prefix_ignore_case(head, "cmct/config:"))
            {
                if let Some((uid_raw, cfg_key_raw)) = rest.split_once(',') {
                    let uid_l = uid_raw.trim().to_ascii_lowercase();
                    let ck_l = cfg_key_raw.trim().to_ascii_lowercase();
                    if let Some(actual) =
                        self.env.all_configs.get(&uid_l).and_then(|m| m.get(&ck_l))
                    {
                        let matched = if let Some(arg) = contains_arg {
                            eval_bool_str(&expected, value_contains_any(actual, arg))
                        } else {
                            expected
                                .split(',')
                                .map(str::trim)
                                .any(|c| c.eq_ignore_ascii_case(actual))
                        };
                        if !matched {
                            return StaticWhenEval::AlwaysFalse;
                        }
                        continue;
                    } else if !self.env.enabled_uids.contains(&uid_l) {
                        // 目标模组未启用时，跨模组配置条件恒不成立
                        if !eval_bool_str(&expected, false) {
                            return StaticWhenEval::AlwaysFalse;
                        }
                        continue;
                    }
                }
            }

            // 4. 静态 Query: 表达式（展开所有静态 token 后求值纯常量布尔比较）
            if let Some(q_expr) = strip_prefix_ignore_case(head, "query:") {
                if !q_expr.contains("{{") {
                    if let Some(q_val) = eval_static_query_bool(q_expr) {
                        if !eval_bool_str(&expected, q_val) {
                            return StaticWhenEval::AlwaysFalse;
                        }
                        continue;
                    }
                }
                remaining.insert(expanded_k, Value::String(expected));
                continue;
            }

            // 5. 本地 config.json 键或静态收敛的 DynamicToken
            if let Some(actual) = self
                .config_keys
                .get(&head_lower)
                .or_else(|| self.static_values.get(&head_lower))
            {
                let matched = if let Some(arg) = contains_arg {
                    eval_bool_str(&expected, value_contains_any(actual, arg))
                } else {
                    expected
                        .split(',')
                        .map(str::trim)
                        .any(|c| c.eq_ignore_ascii_case(actual))
                };
                if !matched {
                    return StaticWhenEval::AlwaysFalse;
                }
                continue;
            }

            // 6. 条件型 DynamicToken 出现在 When 左侧：无法直接静态消解，留给后续翻译或判定
            remaining.insert(expanded_k, Value::String(expected));
        }

        if remaining.is_empty() {
            StaticWhenEval::AlwaysTrue
        } else {
            StaticWhenEval::Runtime(remaining)
        }
    }

    /// 展开所有静态已知的 `{{...}}`（包含 `|contains=`、`Lowercase:`、`ModId`、`Target*`、`FromFile` 与静态 config/DynamicToken）
    fn expand_static_only(
        &self,
        input: &str,
        target: Option<&str>,
        from_file: Option<&str>,
    ) -> String {
        if !input.contains("{{") {
            return input.to_owned();
        }
        let mut current = input.to_owned();
        for _ in 0..5 {
            if !current.contains("{{") {
                break;
            }
            let mut changed = false;
            let next = re!(r"\{\{([^{}]+)\}\}").replace_all(&current, |c: &regex::Captures| {
                let raw_expr = c[1].trim();
                if let Some(val) = self.eval_single_token_static(raw_expr, target, from_file) {
                    changed = true;
                    val
                } else {
                    c[0].to_owned()
                }
            });
            current = next.into_owned();
            if !changed {
                break;
            }
        }
        current
    }

    fn eval_single_token_static(
        &self,
        raw_expr: &str,
        target: Option<&str>,
        from_file: Option<&str>,
    ) -> Option<String> {
        let mut parts = raw_expr.split('|');
        let head = parts.next()?.trim();
        let pipes: Vec<&str> = parts.map(str::trim).collect();
        let lower = head.to_ascii_lowercase();

        // 优先处理嵌套内层的静态 Query / Range / HasMod / CMCT
        let base_val: Option<String> = match lower.as_str() {
            "target" => target.map(|t| t.replace('\\', "/")),
            "targetwithoutpath" => {
                target.map(|t| t.rsplit(['/', '\\']).next().unwrap_or(t).to_owned())
            }
            "targetpathonly" => target.map(|t| {
                t.rsplit_once(['/', '\\'])
                    .map(|(p, _)| p.replace('\\', "/"))
                    .unwrap_or_default()
            }),
            "fromfile" => from_file.map(|f| f.replace('\\', "/")),
            "hasmod" => {
                // `{{HasMod |contains=Foo}}`
                let mut contains = None;
                for p in &pipes {
                    if let Some(arg) = strip_prefix_ignore_case(p, "contains=") {
                        contains = Some(arg.trim());
                    }
                }
                contains.map(|arg| {
                    let has = arg
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .any(|u| self.env.enabled_uids.contains(&u.to_ascii_lowercase()));
                    if has { "true" } else { "false" }.to_owned()
                })
            }
            _ if lower.starts_with("lowercase:") => {
                Some(head["lowercase:".len()..].trim().to_ascii_lowercase())
            }
            _ if lower.starts_with("query:") => {
                let expr = head["query:".len()..].trim();
                eval_static_query_bool(expr).map(|b| if b { "true" } else { "false" }.to_owned())
            }
            _ if lower.starts_with("spiderbuttons.cmct/config:")
                || lower.starts_with("cmct/config:") =>
            {
                let rest = strip_prefix_ignore_case(head, "spiderbuttons.cmct/config:")
                    .or_else(|| strip_prefix_ignore_case(head, "cmct/config:"))?;
                let (uid_raw, cfg_key_raw) = rest.split_once(',')?;
                let uid_l = uid_raw.trim().to_ascii_lowercase();
                let ck_l = cfg_key_raw.trim().to_ascii_lowercase();
                self.env
                    .all_configs
                    .get(&uid_l)
                    .and_then(|m| m.get(&ck_l))
                    .cloned()
            }
            _ => self.static_values.get(&lower).cloned(),
        };

        let mut val = base_val?;
        // 管道变换：contains=、lowercase、uppercase
        for p in pipes {
            if let Some(arg) = strip_prefix_ignore_case(p, "contains=") {
                if lower != "hasmod" {
                    val = if value_contains_any(&val, arg.trim()) {
                        "true"
                    } else {
                        "false"
                    }
                    .to_owned();
                }
            } else if p.eq_ignore_ascii_case("lowercase") {
                val = val.to_ascii_lowercase();
            } else if p.eq_ignore_ascii_case("uppercase") {
                val = val.to_ascii_uppercase();
            }
        }
        Some(val)
    }

    /// 展开带运行时分支（`{{Season}}` 与条件型 DynamicTokens）的模板，返回 `(展开值, 附加 When 列表)`。
    /// 条件更具体的分支排在前面，默认分支排在后面。
    fn expand_with_branches(&self, input: &str, target: Option<&str>) -> Vec<(String, Vec<Value>)> {
        let initial = self.expand_static_only(input, target, None);
        if !initial.contains("{{") {
            return vec![(initial, Vec::new())];
        }
        let mut states: Vec<(String, Vec<Value>)> = vec![(initial, Vec::new())];

        for _ in 0..4 {
            let mut any_expanded = false;
            let mut next_states: Vec<(String, Vec<Value>)> = Vec::new();
            for (cur_str, cur_whens) in states {
                // 查找首个可扩展的运行时 token
                type BranchExpansionHit = (usize, usize, Vec<(String, Option<Value>)>);
                let mut hit: Option<BranchExpansionHit> = None;
                for m in re!(r"\{\{([^{}]+)\}\}").captures_iter(&cur_str) {
                    let full = m.get(0).unwrap();
                    let raw_expr = m[1].trim();
                    let mut parts = raw_expr.split('|');
                    let head = parts.next().unwrap_or("").trim();
                    let pipes: Vec<&str> = parts.map(str::trim).collect();
                    let lower = head.to_ascii_lowercase();

                    if lower == "season" {
                        let branches = ["Spring", "Summer", "Fall", "Winter"]
                            .into_iter()
                            .map(|s| {
                                let v = apply_pipes(s, &pipes);
                                let w = json!({ "Season": s });
                                (v, Some(w))
                            })
                            .collect();
                        hit = Some((full.start(), full.end(), branches));
                        break;
                    }
                    if let Some(dyn_branches) = self.branch_tokens.get(&lower) {
                        // 倒序遍历：Content Patcher 中靠后的 DynamicToken 分支优先级更高
                        let branches: Vec<(String, Option<Value>)> = dyn_branches
                            .iter()
                            .rev()
                            .map(|b| (apply_pipes(&b.value, &pipes), b.when.clone()))
                            .collect();
                        if !branches.is_empty() {
                            hit = Some((full.start(), full.end(), branches));
                            break;
                        }
                    }
                }

                if let Some((start, end, branches)) = hit {
                    any_expanded = true;
                    for (val, extra_w) in branches {
                        if next_states.len() >= MAX_BRANCH_COMBINATIONS {
                            break;
                        }
                        let mut s = String::with_capacity(cur_str.len() + val.len());
                        s.push_str(&cur_str[..start]);
                        s.push_str(&val);
                        s.push_str(&cur_str[end..]);
                        let s = self.expand_static_only(&s, target, None);
                        let mut ws = cur_whens.clone();
                        if let Some(w) = extra_w {
                            ws.push(w);
                        }
                        next_states.push((s, ws));
                    }
                } else {
                    next_states.push((cur_str, cur_whens));
                }
            }
            states = next_states;
            if !any_expanded {
                break;
            }
        }
        states
    }
}

enum StaticWhenEval {
    AlwaysFalse,
    AlwaysTrue,
    Runtime(serde_json::Map<String, Value>),
}

fn apply_pipes(val: &str, pipes: &[&str]) -> String {
    let mut out = val.to_owned();
    for p in pipes {
        if let Some(arg) = strip_prefix_ignore_case(p, "contains=") {
            out = if value_contains_any(&out, arg.trim()) {
                "true"
            } else {
                "false"
            }
            .to_owned();
        } else if p.eq_ignore_ascii_case("lowercase") {
            out = out.to_ascii_lowercase();
        } else if p.eq_ignore_ascii_case("uppercase") {
            out = out.to_ascii_uppercase();
        }
    }
    out
}

fn strip_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

/// 求值仅含静态常量与 AND / OR / `=` / `!=` 的简单 CP Query 表达式
fn eval_static_query_bool(expr: &str) -> Option<bool> {
    let s = expr.trim();
    if s.is_empty() || s.contains("{{") {
        return None;
    }
    if s.eq_ignore_ascii_case("true") {
        return Some(true);
    }
    if s.eq_ignore_ascii_case("false") {
        return Some(false);
    }
    // 剥离成对外层括号
    if s.starts_with('(') && s.ends_with(')') && parens_wrap_entire(s) {
        return eval_static_query_bool(&s[1..s.len() - 1]);
    }
    // 优先按顶层 OR 拆分
    if let Some(parts) = split_top_level_keyword(s, "OR") {
        let mut any = false;
        for p in parts {
            any |= eval_static_query_bool(p)?;
        }
        return Some(any);
    }
    // 再按顶层 AND 拆分
    if let Some(parts) = split_top_level_keyword(s, "AND") {
        let mut all = true;
        for p in parts {
            all &= eval_static_query_bool(p)?;
        }
        return Some(all);
    }
    // 单条 `lhs != rhs` 或 `lhs = rhs`
    for (op, negate) in [("!=", true), ("<>", true), ("=", false)] {
        if let Some((lhs, rhs)) = s.split_once(op) {
            let l = lhs.trim().trim_matches(['\'', '"']).trim();
            let r = rhs.trim().trim_matches(['\'', '"']).trim();
            let eq = l.eq_ignore_ascii_case(r);
            return Some(if negate { !eq } else { eq });
        }
    }
    None
}

fn parens_wrap_entire(s: &str) -> bool {
    let mut depth = 0i32;
    let mut in_quote = false;
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\'' || b == b'"' {
            in_quote = !in_quote;
        } else if !in_quote {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
                if depth == 0 && i + 1 < bytes.len() {
                    return false;
                }
            }
        }
    }
    depth == 0
}

fn split_top_level_keyword<'a>(s: &'a str, kw: &str) -> Option<Vec<&'a str>> {
    let mut depth = 0i32;
    let mut in_quote = false;
    let bytes = s.as_bytes();
    let kw_len = kw.len();
    let mut out = Vec::new();
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            in_quote = !in_quote;
            i += 1;
            continue;
        }
        if !in_quote {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
            } else if depth == 0 && i + kw_len <= bytes.len() {
                let slice = &s[i..i + kw_len];
                let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b')';
                let next_ok = i + kw_len == bytes.len()
                    || bytes[i + kw_len].is_ascii_whitespace()
                    || bytes[i + kw_len] == b'(';
                if slice.eq_ignore_ascii_case(kw) && prev_ok && next_ok {
                    out.push(s[last..i].trim());
                    last = i + kw_len;
                    i += kw_len;
                    continue;
                }
            }
        }
        i += 1;
    }
    if out.is_empty() {
        None
    } else {
        out.push(s[last..].trim());
        Some(out)
    }
}

// ─────────────────────── When 条件与目标后缀翻译为 LookVariant / GSQ ───────────────────────

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PartialReason {
    FestivalFallback,
    SharedOverlayDropped,
    DynamicCondition(String),
    UnresolvedToken,
    SeasonalOnlyFallback,
}

impl PartialReason {
    fn category_key(&self) -> String {
        match self {
            PartialReason::FestivalFallback => "节日装暂不支持（已回退常服）".into(),
            PartialReason::SharedOverlayDropped => "共享资源局部叠加暂不支持".into(),
            PartialReason::DynamicCondition(k) => format!("动态条件暂不支持（{k}）"),
            PartialReason::UnresolvedToken => "含未展开动态 Token".into(),
            PartialReason::SeasonalOnlyFallback => "仅含特定季节/特殊服装（已回退本套贴图）".into(),
        }
    }

    /// 给普通玩家看的说明（界面直接显示，不出现 Token、资源名这类内部说法）
    fn player_note(&self) -> String {
        match self {
            PartialReason::FestivalFallback => {
                "节日装没法单独切换，节日那天会穿这一套的常服".into()
            }
            PartialReason::SharedOverlayDropped => {
                "有些只改局部的小细节（比如饰品、发型）是叠加在别的美化上的，用这一套时不显示"
                    .into()
            }
            PartialReason::DynamicCondition(k) => {
                let what = match k.as_str() {
                    "DayOfWeek" => "按星期几",
                    "PlayerGender" => "按玩家性别",
                    "Weather" => "按天气",
                    _ => "在特殊剧情里",
                };
                format!("{what}换的造型没法单独切换，会用这一套的常服")
            }
            PartialReason::UnresolvedToken => {
                "有些随机出现或特殊条件下的造型没法单独切换，会用这一套的常服".into()
            }
            PartialReason::SeasonalOnlyFallback => {
                "这一套只画了部分季节的衣服，其他时候也穿这一套的常服".into()
            }
        }
    }
}

#[derive(Debug, Clone)]
struct VariantSpec {
    seasons: Option<Vec<&'static str>>,
    indoors: bool,
    outdoors: bool,
    is_island_attire: bool,
    gsq_clauses: Vec<String>,
    label_parts: Vec<String>,
    /// 是否由纯节日/特殊事件后缀构成（不含常服/四季）
    is_festival_or_event: bool,
    /// d 类 Appearance 的 Precedence（越小越先匹配）
    precedence: i32,
    /// CP Priority（越大越先匹配）
    cp_priority: i32,
    /// 同组件内补丁顺序（靠后者覆盖靠前者）
    patch_order: usize,
}

impl Default for VariantSpec {
    fn default() -> Self {
        Self {
            seasons: None,
            indoors: true,
            outdoors: true,
            is_island_attire: false,
            gsq_clauses: Vec::new(),
            label_parts: Vec::new(),
            is_festival_or_event: false,
            precedence: 0,
            cp_priority: 0,
            patch_order: 0,
        }
    }
}

impl VariantSpec {
    fn intersect_seasons(&mut self, allowed: &[&'static str]) -> bool {
        match &mut self.seasons {
            None => {
                self.seasons = Some(allowed.to_vec());
                !allowed.is_empty()
            }
            Some(cur) => {
                cur.retain(|s| allowed.contains(s));
                !cur.is_empty()
            }
        }
    }

    fn push_label(&mut self, lbl: &str) {
        if lbl.is_empty() || self.label_parts.iter().any(|x| x == lbl) {
            return;
        }
        // 若已有更具体的室内/室外季节标签，跳过宽泛季节词；反之用具体标签替换宽泛词
        if matches!(lbl, "春装" | "夏装" | "秋装" | "冬装")
            && self
                .label_parts
                .iter()
                .any(|x| x.starts_with(lbl) && x.len() > lbl.len())
        {
            return;
        }
        for broad in ["春装", "夏装", "秋装", "冬装"] {
            if lbl.starts_with(broad) && lbl.len() > broad.len() {
                if let Some(pos) = self.label_parts.iter().position(|x| x == broad) {
                    self.label_parts[pos] = lbl.to_owned();
                    return;
                }
            }
        }
        self.label_parts.push(lbl.to_owned());
    }

    fn push_gsq(&mut self, clause: String) {
        if !clause.is_empty() && !self.gsq_clauses.iter().any(|c| c == &clause) {
            self.gsq_clauses.push(clause);
        }
    }
}

fn canonical_season(s: &str) -> Option<&'static str> {
    match s.trim().to_ascii_lowercase().as_str() {
        "spring" => Some("Spring"),
        "summer" => Some("Summer"),
        "fall" => Some("Fall"),
        "winter" => Some("Winter"),
        _ => None,
    }
}

fn season_zh(s: &str) -> &'static str {
    match s {
        "Spring" => "春装",
        "Summer" => "夏装",
        "Fall" => "秋装",
        "Winter" => "冬装",
        _ => "换装",
    }
}

fn canonical_day_of_week(s: &str) -> Option<&'static str> {
    match s.trim().to_ascii_lowercase().as_str() {
        "monday" | "mon" => Some("Monday"),
        "tuesday" | "tue" => Some("Tuesday"),
        "wednesday" | "wed" => Some("Wednesday"),
        "thursday" | "thu" => Some("Thursday"),
        "friday" | "fri" => Some("Friday"),
        "saturday" | "sat" => Some("Saturday"),
        "sunday" | "sun" => Some("Sunday"),
        _ => None,
    }
}

fn canonical_weather(s: &str) -> Option<&'static str> {
    match s.trim().to_ascii_lowercase().as_str() {
        "sun" | "sunny" => Some("Sun"),
        "rain" | "rainy" => Some("Rain"),
        "storm" | "stormy" => Some("Storm"),
        "snow" | "snowy" => Some("Snow"),
        "wind" | "windy" => Some("Wind"),
        "greenrain" => Some("GreenRain"),
        "festival" => Some("Festival"),
        "wedding" => Some("Wedding"),
        _ => None,
    }
}

fn canonical_relationship(s: &str) -> Option<&'static str> {
    match s.trim().to_ascii_lowercase().as_str() {
        "unmet" => Some("Unmet"),
        "friendly" => Some("Friendly"),
        "dating" => Some("Dating"),
        "engaged" => Some("Engaged"),
        "married" => Some("Married"),
        "divorced" => Some("Divorced"),
        _ => None,
    }
}

fn is_ginger_island_location(loc: &str) -> bool {
    let l = loc.trim().to_ascii_lowercase();
    l.starts_with("island") || l == "caldera" || l.starts_with("volcanodungeon")
}

fn map_day_event_to_gsq(ev: &str) -> Option<(&'static str, &'static str)> {
    match ev.trim().to_ascii_lowercase().as_str() {
        "egg festival" => Some(("IS_EVENT festival_spring13", "复活节")),
        "flower dance" => Some(("IS_EVENT festival_spring24", "花舞节")),
        "luau" => Some(("IS_EVENT festival_summer11", "夏威夷宴会")),
        "dance of the moonlight jellies" => Some(("IS_EVENT festival_summer28", "月光水母节")),
        "stardew valley fair" => Some(("IS_EVENT festival_fall16", "星露谷展览会")),
        "spirit's eve" | "spirits eve" => Some(("IS_EVENT festival_fall27", "万灵节")),
        "festival of ice" => Some(("IS_EVENT festival_winter8", "冰雪节")),
        "feast of the winter star" => Some(("IS_EVENT festival_winter25", "冬日星盛宴")),
        _ => None,
    }
}

/// 识别并解析受支持的目标贴图后缀（排除事件道具如 abigailDrum / WizardSpellBook 等）。
/// 返回 `Some(true)` 表示可识别的合法服装后缀（并写入 spec），`Some(false)` 表示基础贴图，
/// `None` 表示不可识别的非外观目标。
fn parse_target_outfit_suffix(suffix_raw: &str, spec: &mut VariantSpec) -> Option<bool> {
    let s = suffix_raw.trim().trim_start_matches(['_', '-']);
    if s.is_empty() {
        return Some(false);
    }
    let lower = s.to_ascii_lowercase();
    // 组合后缀拆分（如 winter_outdoor、spring_makeup、beach_indoor）
    match lower.as_str() {
        "spring" => {
            spec.intersect_seasons(&["Spring"]);
            spec.push_label("春装");
            Some(true)
        }
        "summer" => {
            spec.intersect_seasons(&["Summer"]);
            spec.push_label("夏装");
            Some(true)
        }
        "fall" => {
            spec.intersect_seasons(&["Fall"]);
            spec.push_label("秋装");
            Some(true)
        }
        "winter" => {
            spec.intersect_seasons(&["Winter"]);
            spec.push_label("冬装");
            Some(true)
        }
        "winter_indoor" | "winterindoor" | "indoor_winter" => {
            spec.intersect_seasons(&["Winter"]);
            spec.outdoors = false;
            spec.push_label("冬装（室内）");
            Some(true)
        }
        "winter_outdoor" | "winteroutdoor" | "outdoor_winter" => {
            spec.intersect_seasons(&["Winter"]);
            spec.indoors = false;
            spec.push_label("冬装（室外）");
            Some(true)
        }
        "spring_indoor" | "springindoor" => {
            spec.intersect_seasons(&["Spring"]);
            spec.outdoors = false;
            spec.push_label("春装（室内）");
            Some(true)
        }
        "spring_outdoor" | "springoutdoor" => {
            spec.intersect_seasons(&["Spring"]);
            spec.indoors = false;
            spec.push_label("春装（室外）");
            Some(true)
        }
        "summer_indoor" | "summerindoor" => {
            spec.intersect_seasons(&["Summer"]);
            spec.outdoors = false;
            spec.push_label("夏装（室内）");
            Some(true)
        }
        "summer_outdoor" | "summeroutdoor" => {
            spec.intersect_seasons(&["Summer"]);
            spec.indoors = false;
            spec.push_label("夏装（室外）");
            Some(true)
        }
        "fall_indoor" | "fallindoor" => {
            spec.intersect_seasons(&["Fall"]);
            spec.outdoors = false;
            spec.push_label("秋装（室内）");
            Some(true)
        }
        "fall_outdoor" | "falloutdoor" => {
            spec.intersect_seasons(&["Fall"]);
            spec.indoors = false;
            spec.push_label("秋装（室外）");
            Some(true)
        }
        "indoor" | "indoors" => {
            spec.outdoors = false;
            spec.push_label("室内装");
            Some(true)
        }
        "outdoor" | "outdoors" => {
            spec.indoors = false;
            spec.push_label("室外装");
            Some(true)
        }
        "beach" | "swimsuit" | "island" | "resort" => {
            spec.is_island_attire = true;
            spec.push_label("海滩装");
            Some(true)
        }
        "rain" | "rainy" => {
            spec.push_gsq("WEATHER Target Rain Storm".into());
            spec.push_label("雨天装");
            Some(true)
        }
        "hospital" | "clinic" => {
            spec.push_gsq("LOCATION_NAME Target Hospital".into());
            spec.push_label("诊所装");
            Some(true)
        }
        "joja" | "jojamart" => {
            spec.push_gsq("LOCATION_NAME Target JojaMart".into());
            spec.push_label("Joja 工作装");
            Some(true)
        }
        "theater" => {
            spec.push_gsq("LOCATION_NAME Target MovieTheater".into());
            spec.push_label("影院装");
            Some(true)
        }
        "flowerdance" | "spring24" => {
            spec.push_gsq("IS_EVENT festival_spring24".into());
            spec.push_label("花舞节");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "spiritseve" | "fall27" | "fall27-1" | "fall27-2" => {
            spec.push_gsq("IS_EVENT festival_fall27".into());
            spec.push_label("万灵节");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "eggfest" | "eggf" | "spring13" => {
            spec.push_gsq("IS_EVENT festival_spring13".into());
            spec.push_label("复活节");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "luau" | "summer11" => {
            spec.push_gsq("IS_EVENT festival_summer11".into());
            spec.push_label("夏威夷宴会");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "jellies" | "moonlightjellies" | "summer28" => {
            spec.push_gsq("IS_EVENT festival_summer28".into());
            spec.push_label("月光水母节");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "fair" | "fall16" => {
            spec.push_gsq("IS_EVENT festival_fall16".into());
            spec.push_label("星露谷展览会");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "ice" | "icefest" | "winter8" => {
            spec.push_gsq("IS_EVENT festival_winter8".into());
            spec.push_label("冰雪节");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "winterstar" | "winter25" => {
            spec.push_gsq("IS_EVENT festival_winter25".into());
            spec.push_label("冬日星盛宴");
            spec.is_festival_or_event = true;
            Some(true)
        }
        "wedding" | "festival" | "trenchcoat" | "makeup" | "winter_makeup" | "work" | "gym"
        | "aerobics" | "bathhouse" | "fortuneteller" => {
            // 仅作特殊场景目标，若未附带明确 When/Appearance 条件则不应顶替常服
            spec.is_festival_or_event = true;
            None
        }
        _ => None,
    }
}

enum WhenTranslateOutcome {
    Ok,
    StaticallyFalse,
    Unsupported(PartialReason),
}

/// 将一组 CP `When` 链（含父级 Include 继承与动态 Token 分支）翻译进 `VariantSpec`
fn translate_when_chain(
    when_chain: &[Value],
    ctx: &LookTokenCtx,
    files: &LazyCompFiles<'_>,
    from_file_expanded: Option<&str>,
    spec: &mut VariantSpec,
) -> WhenTranslateOutcome {
    for when_val in when_chain {
        match ctx.eval_static_when(when_val, Some(files), from_file_expanded) {
            StaticWhenEval::AlwaysFalse => return WhenTranslateOutcome::StaticallyFalse,
            StaticWhenEval::AlwaysTrue => continue,
            StaticWhenEval::Runtime(map) => {
                for (raw_k, raw_v) in map {
                    let Some(expected) = json_scalar_str(&raw_v) else {
                        return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                            raw_k,
                        ));
                    };
                    if raw_k.contains("{{") || expected.contains("{{") {
                        // 尝试支持 `Query: {{Hearts:Wizard}} >= 4` 这类带内嵌 Hearts 的静态可映射查询
                        if let Some(clause) = try_translate_hearts_query(&raw_k, &expected) {
                            spec.push_gsq(clause);
                            spec.push_label("好感条件");
                            continue;
                        }
                        return WhenTranslateOutcome::Unsupported(PartialReason::UnresolvedToken);
                    }
                    let outcome = translate_single_when_entry(&raw_k, &expected, spec);
                    if !matches!(outcome, WhenTranslateOutcome::Ok) {
                        return outcome;
                    }
                }
            }
        }
    }
    if !spec.indoors && !spec.outdoors {
        return WhenTranslateOutcome::StaticallyFalse;
    }
    WhenTranslateOutcome::Ok
}

fn try_translate_hearts_query(raw_k: &str, expected: &str) -> Option<String> {
    let q = strip_prefix_ignore_case(raw_k.trim(), "query:")?.trim();
    let cap = re!(r"(?i)^\{\{\s*hearts\s*:\s*([A-Za-z0-9_.-]+)\s*\}\}\s*(>=|<=|>|<|=)\s*(\d+)$")
        .captures(q)?;
    let npc = &cap[1];
    let op = &cap[2];
    let n: u32 = cap[3].parse().ok()?;
    let want_true = !expected.trim().eq_ignore_ascii_case("false");
    let eff_op = if want_true {
        op
    } else {
        match op {
            ">=" => "<",
            "<" => ">=",
            ">" => "<=",
            "<=" => ">",
            _ => return None,
        }
    };
    let gsq = match eff_op {
        ">=" => format!("PLAYER_HEARTS Current {npc} {n}"),
        ">" => format!("PLAYER_HEARTS Current {npc} {}", n + 1),
        "<" => {
            if n == 0 {
                return None;
            }
            format!("!PLAYER_HEARTS Current {npc} {n}")
        }
        "<=" => format!("!PLAYER_HEARTS Current {npc} {}", n + 1),
        "=" => format!("PLAYER_HEARTS Current {npc} {n} {n}"),
        _ => return None,
    };
    Some(gsq)
}

fn translate_single_when_entry(
    raw_k: &str,
    expected: &str,
    spec: &mut VariantSpec,
) -> WhenTranslateOutcome {
    let (head, contains_arg) = split_contains_arg(raw_k);
    let head_lower = head.to_ascii_lowercase();
    let expected_trim = expected.trim();
    let is_false = expected_trim.eq_ignore_ascii_case("false");
    let is_true = expected_trim.eq_ignore_ascii_case("true");

    // 1. Season
    if head_lower == "season" {
        let vals_str = contains_arg.unwrap_or(expected_trim);
        let parsed: Vec<&'static str> = vals_str.split(',').filter_map(canonical_season).collect();
        if parsed.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "Season".into(),
            ));
        }
        let allowed: Vec<&'static str> = if contains_arg.is_some() && is_false {
            ["Spring", "Summer", "Fall", "Winter"]
                .into_iter()
                .filter(|s| !parsed.contains(s))
                .collect()
        } else {
            parsed
        };
        if !spec.intersect_seasons(&allowed) {
            return WhenTranslateOutcome::StaticallyFalse;
        }
        if allowed.len() == 1 {
            spec.push_label(season_zh(allowed[0]));
        }
        return WhenTranslateOutcome::Ok;
    }

    // 2. IsOutdoors / IsIndoors
    if head_lower == "isoutdoors" {
        if is_true {
            spec.indoors = false;
            spec.push_label("室外");
            return WhenTranslateOutcome::Ok;
        } else if is_false {
            spec.outdoors = false;
            spec.push_label("室内");
            return WhenTranslateOutcome::Ok;
        }
    }
    if head_lower == "isindoors" {
        if is_true {
            spec.outdoors = false;
            spec.push_label("室内");
            return WhenTranslateOutcome::Ok;
        } else if is_false {
            spec.indoors = false;
            spec.push_label("室外");
            return WhenTranslateOutcome::Ok;
        }
    }

    // 3. LocationContext / LocationName（海岛地点归入 isIslandAttire，其余映射为 LOCATION_NAME）
    if head_lower == "locationcontext" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let items: Vec<&str> = vals
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if items.iter().all(|x| x.eq_ignore_ascii_case("island")) && !items.is_empty() {
            if !(contains_arg.is_some() && is_false) {
                spec.is_island_attire = true;
                spec.push_label("海滩装");
                return WhenTranslateOutcome::Ok;
            } else {
                spec.push_gsq("!LOCATION_CONTEXT Target Island".into());
                return WhenTranslateOutcome::Ok;
            }
        }
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!(
            "{prefix}LOCATION_CONTEXT Target {}",
            items.join(" ")
        ));
        return WhenTranslateOutcome::Ok;
    }

    if head_lower == "locationname" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let items: Vec<&str> = vals
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if items.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "LocationName".into(),
            ));
        }
        if !(contains_arg.is_some() && is_false)
            && items.iter().all(|x| is_ginger_island_location(x))
        {
            spec.is_island_attire = true;
            spec.push_label("海滩装");
            return WhenTranslateOutcome::Ok;
        }
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!("{prefix}LOCATION_NAME Target {}", items.join(" ")));
        spec.push_label("特定地点");
        return WhenTranslateOutcome::Ok;
    }

    // 4. Weather
    if head_lower == "weather" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let ws: Vec<&'static str> = vals.split(',').filter_map(canonical_weather).collect();
        if ws.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "Weather".into(),
            ));
        }
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!("{prefix}WEATHER Target {}", ws.join(" ")));
        if prefix.is_empty() && ws.iter().any(|w| matches!(*w, "Rain" | "Storm")) {
            spec.push_label("雨天装");
        } else {
            spec.push_label("天气条件");
        }
        return WhenTranslateOutcome::Ok;
    }

    // 5. DayOfWeek
    if head_lower == "dayofweek" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let days: Vec<&'static str> = vals.split(',').filter_map(canonical_day_of_week).collect();
        if days.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "DayOfWeek".into(),
            ));
        }
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!("{prefix}DAY_OF_WEEK {}", days.join(" ")));
        spec.push_label("星期条件");
        return WhenTranslateOutcome::Ok;
    }

    // 6. Day
    if head_lower == "day" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let nums = parse_cp_int_list(vals);
        if nums.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "Day".into(),
            ));
        }
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        let joined: Vec<String> = nums.iter().map(ToString::to_string).collect();
        spec.push_gsq(format!("{prefix}DAY_OF_MONTH {}", joined.join(" ")));
        spec.push_label("日期条件");
        return WhenTranslateOutcome::Ok;
    }

    // 7. Year
    if head_lower == "year" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let nums = parse_cp_int_list(vals);
        if nums.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "Year".into(),
            ));
        }
        let min_y = *nums.iter().min().unwrap();
        let max_y = *nums.iter().max().unwrap();
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!("{prefix}YEAR {min_y} {max_y}"));
        spec.push_label("年份条件");
        return WhenTranslateOutcome::Ok;
    }

    // 8. Time
    if head_lower == "time" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let nums = parse_cp_int_list(vals);
        if nums.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "Time".into(),
            ));
        }
        let min_t = *nums.iter().min().unwrap();
        let max_t = *nums.iter().max().unwrap();
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!("{prefix}TIME {min_t} {max_t}"));
        spec.push_label("时段条件");
        return WhenTranslateOutcome::Ok;
    }

    // 9. Hearts:<npc>
    if let Some(npc_raw) = strip_prefix_ignore_case(head, "hearts:") {
        let npc = npc_raw.trim();
        let vals = contains_arg.unwrap_or(expected_trim);
        let nums = parse_cp_int_list(vals);
        if npc.is_empty() || nums.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "Hearts".into(),
            ));
        }
        let min_h = *nums.iter().min().unwrap();
        let max_h = *nums.iter().max().unwrap();
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!(
            "{prefix}PLAYER_HEARTS Current {npc} {min_h} {max_h}"
        ));
        spec.push_label("好感条件");
        return WhenTranslateOutcome::Ok;
    }

    // 10. Relationship:<npc>
    if let Some(npc_raw) = strip_prefix_ignore_case(head, "relationship:") {
        let npc = npc_raw.trim();
        let vals = contains_arg.unwrap_or(expected_trim);
        let rels: Vec<&'static str> = vals.split(',').filter_map(canonical_relationship).collect();
        if npc.is_empty() || rels.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "Relationship".into(),
            ));
        }
        let prefix = if contains_arg.is_some() && is_false {
            "!"
        } else {
            ""
        };
        spec.push_gsq(format!(
            "{prefix}PLAYER_NPC_RELATIONSHIP Current {npc} {}",
            rels.join(" ")
        ));
        spec.push_label("关系条件");
        return WhenTranslateOutcome::Ok;
    }

    // 11. Spouse
    if head_lower == "spouse" {
        let vals = contains_arg.unwrap_or(expected_trim);
        let npcs: Vec<&str> = vals
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if npcs.len() == 1 {
            let prefix = if contains_arg.is_some() && is_false {
                "!"
            } else {
                ""
            };
            spec.push_gsq(format!(
                "{prefix}PLAYER_NPC_RELATIONSHIP Current {} Married",
                npcs[0]
            ));
            spec.push_label("婚后");
            return WhenTranslateOutcome::Ok;
        }
        return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition("Spouse".into()));
    }

    // 12. HasSeenEvent（支持 `HasSeenEvent` 及 `HasSeenEvent: anyPlayer/hostPlayer/currentPlayer`）
    if head_lower == "hasseenevent" || head_lower.starts_with("hasseenevent:") {
        let player_target = parse_cp_player_scope(head_lower.strip_prefix("hasseenevent:"));
        let vals = contains_arg.unwrap_or(expected_trim);
        let evs: Vec<&str> = vals
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if evs.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "HasSeenEvent".into(),
            ));
        }
        let neg = contains_arg.is_some() && is_false;
        if evs.len() == 1 {
            let prefix = if neg { "!" } else { "" };
            spec.push_gsq(format!(
                "{prefix}PLAYER_HAS_SEEN_EVENT {player_target} {}",
                evs[0]
            ));
        } else if neg {
            for e in evs {
                spec.push_gsq(format!("!PLAYER_HAS_SEEN_EVENT {player_target} {e}"));
            }
        } else {
            let branches: Vec<String> = evs
                .iter()
                .map(|e| format!("\"PLAYER_HAS_SEEN_EVENT {player_target} {e}\""))
                .collect();
            spec.push_gsq(format!("ANY {}", branches.join(" ")));
        }
        spec.push_label("剧情条件");
        return WhenTranslateOutcome::Ok;
    }

    // 13. HasFlag（支持 `HasFlag` 及 `HasFlag: anyPlayer/hostPlayer/currentPlayer`）
    if head_lower == "hasflag" || head_lower.starts_with("hasflag:") {
        let player_target = parse_cp_player_scope(head_lower.strip_prefix("hasflag:"));
        let vals = contains_arg.unwrap_or(expected_trim);
        let flags: Vec<&str> = vals
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if flags.is_empty() {
            return WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(
                "HasFlag".into(),
            ));
        }
        let neg = contains_arg.is_some() && is_false;
        if flags.len() == 1 {
            let prefix = if neg { "!" } else { "" };
            spec.push_gsq(format!(
                "{prefix}PLAYER_HAS_MAIL {player_target} {}",
                flags[0]
            ));
            return WhenTranslateOutcome::Ok;
        } else if neg {
            for f in flags {
                spec.push_gsq(format!("!PLAYER_HAS_MAIL {player_target} {f}"));
            }
            return WhenTranslateOutcome::Ok;
        } else {
            let branches: Vec<String> = flags
                .iter()
                .map(|f| format!("\"PLAYER_HAS_MAIL {player_target} {f}\""))
                .collect();
            spec.push_gsq(format!("ANY {}", branches.join(" ")));
            return WhenTranslateOutcome::Ok;
        }
    }

    // 14. HasDialogueAnswer（支持 `HasDialogueAnswer` 及玩家范围参数）
    if head_lower == "hasdialogueanswer" || head_lower.starts_with("hasdialogueanswer:") {
        let player_target = parse_cp_player_scope(head_lower.strip_prefix("hasdialogueanswer:"));
        let vals = contains_arg.unwrap_or(expected_trim);
        let ids: Vec<&str> = vals
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if ids.len() == 1 {
            let prefix = if contains_arg.is_some() && is_false {
                "!"
            } else {
                ""
            };
            spec.push_gsq(format!(
                "{prefix}PLAYER_HAS_DIALOGUE_ANSWER {player_target} {}",
                ids[0]
            ));
            return WhenTranslateOutcome::Ok;
        }
    }

    // 15. DayEvent（已知原版节日转 IS_EVENT，未知或复合节日回退常服并标 partial）
    if head_lower == "dayevent" {
        if expected_trim.is_empty() && contains_arg.is_none() {
            // DayEvent: "" 表示非节日普通日子
            spec.push_gsq("!IS_FESTIVAL_DAY".into());
            return WhenTranslateOutcome::Ok;
        }
        let vals = contains_arg.unwrap_or(expected_trim);
        let evs: Vec<&str> = vals
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if evs.len() == 1 {
            if let Some((gsq, lbl)) = map_day_event_to_gsq(evs[0]) {
                if contains_arg.is_some() && is_false {
                    spec.push_gsq(format!("!{gsq}"));
                } else {
                    spec.push_gsq(gsq.into());
                    spec.push_label(lbl);
                    spec.is_festival_or_event = true;
                }
                return WhenTranslateOutcome::Ok;
            }
        }
        return WhenTranslateOutcome::Unsupported(PartialReason::FestivalFallback);
    }

    // 其余无法稳定映射为 GSQ 的条件（随机、奇偶年、其他模组自定义 Token 等）
    let short_key = head.split(':').next().unwrap_or(head).trim().to_owned();
    WhenTranslateOutcome::Unsupported(PartialReason::DynamicCondition(short_key))
}

fn parse_cp_player_scope(raw_scope: Option<&str>) -> &'static str {
    let Some(s) = raw_scope else {
        return "Current";
    };
    let l = s.trim().to_ascii_lowercase();
    if l.contains("anyplayer") {
        "Any"
    } else if l.contains("hostplayer") && !l.contains("currentplayer") {
        "Host"
    } else {
        "Current"
    }
}

fn parse_cp_int_list(s: &str) -> Vec<i32> {
    let mut out = Vec::new();
    for piece in s.split(',') {
        let p = piece.trim();
        if let Some((a, b)) = p.split_once('~') {
            if let (Ok(lo), Ok(hi)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
                if hi >= lo && hi - lo <= 31 {
                    for x in lo..=hi {
                        out.push(x);
                    }
                }
            }
        } else if let Ok(v) = p.parse::<i32>() {
            out.push(v);
        }
    }
    out
}

/// 清洗 d 类 Appearance 的 `Condition` GSQ 字符串：
/// - 展开静态 CP token；
/// - 消去恒真子句，遇到恒假子句返回 StaticallyFalse；
/// - 将单季节 `SEASON x` 提升到 `spec.seasons`，多季节保留或展开；
/// - 若仍残留未展开 `{{...}}`（如奇偶年、随机 token），标为 Unsupported。
fn clean_appearance_gsq(
    raw_cond: &str,
    ctx: &LookTokenCtx,
    spec: &mut VariantSpec,
) -> WhenTranslateOutcome {
    let expanded = ctx.expand_static_only(raw_cond, None, None);
    let trimmed = expanded.trim();
    if trimmed.is_empty() {
        return WhenTranslateOutcome::Ok;
    }
    if trimmed.contains("{{") {
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("is_event") || lower.contains("festival") {
            return WhenTranslateOutcome::Unsupported(PartialReason::FestivalFallback);
        }
        return WhenTranslateOutcome::Unsupported(PartialReason::UnresolvedToken);
    }

    let clauses = split_gsq_clauses(trimmed);
    for raw_clause in clauses {
        let c = raw_clause.trim();
        if c.is_empty() || c.eq_ignore_ascii_case("true") {
            continue;
        }
        if c.eq_ignore_ascii_case("false") {
            return WhenTranslateOutcome::StaticallyFalse;
        }
        // 处理 `ANY "branch1" "branch2"` 内部静态 true/false 简化
        if let Some(rest) = strip_prefix_ignore_case(c, "any ") {
            if let Some(simplified) = simplify_gsq_any(rest) {
                match simplified {
                    GsqAnySimp::AlwaysTrue => continue,
                    GsqAnySimp::AlwaysFalse => return WhenTranslateOutcome::StaticallyFalse,
                    GsqAnySimp::Clause(s) => {
                        let sl = s.to_ascii_lowercase();
                        if sl.contains("is_event") {
                            spec.is_festival_or_event = true;
                            let fest_lbl = sl
                                .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                                .find(|tok| tok.starts_with("festival_"))
                                .map(festival_id_label)
                                .unwrap_or("节日装");
                            spec.push_label(fest_lbl);
                        }
                        spec.push_gsq(s);
                        continue;
                    }
                }
            }
        }
        let tokens: Vec<&str> = c.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }
        // 识别 `SEASON spring` / `SEASON spring summer fall`
        if tokens[0].eq_ignore_ascii_case("SEASON") && tokens.len() >= 2 {
            let seasons: Vec<&'static str> = tokens[1..]
                .iter()
                .filter_map(|t| canonical_season(t))
                .collect();
            if seasons.len() == tokens.len() - 1 {
                if !spec.intersect_seasons(&seasons) {
                    return WhenTranslateOutcome::StaticallyFalse;
                }
                if seasons.len() == 1 {
                    spec.push_label(season_zh(seasons[0]));
                }
                continue;
            }
        }
        // 识别 `IS_EVENT festival_*` 用于打标签与标记节日装
        if tokens[0].eq_ignore_ascii_case("IS_EVENT") {
            spec.is_festival_or_event = true;
            if let Some(ev) = tokens.get(1) {
                let lbl = festival_id_label(ev);
                spec.push_label(lbl);
            }
        } else if tokens[0].eq_ignore_ascii_case("WEATHER") {
            if tokens
                .iter()
                .skip(2)
                .any(|w| w.eq_ignore_ascii_case("Rain") || w.eq_ignore_ascii_case("Storm"))
            {
                spec.push_label("雨天装");
            }
        } else if tokens[0].eq_ignore_ascii_case("DAY_OF_WEEK") {
            spec.push_label("周末/特定日");
        }
        spec.push_gsq(c.to_owned());
    }
    WhenTranslateOutcome::Ok
}

fn festival_id_label(ev: &str) -> &'static str {
    match ev.to_ascii_lowercase().as_str() {
        "festival_spring13" => "复活节",
        "festival_spring24" => "花舞节",
        "festival_summer11" => "夏威夷宴会",
        "festival_summer28" => "月光水母节",
        "festival_fall16" => "星露谷展览会",
        "festival_fall27" => "万灵节",
        "festival_winter8" => "冰雪节",
        "festival_winter25" => "冬日星盛宴",
        _ => "节日装",
    }
}

enum GsqAnySimp {
    AlwaysTrue,
    AlwaysFalse,
    Clause(String),
}

fn simplify_gsq_any(rest: &str) -> Option<GsqAnySimp> {
    let mut branches = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in rest.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
            if !in_quotes {
                branches.push(std::mem::take(&mut cur));
            }
        } else if in_quotes {
            cur.push(ch);
        }
    }
    if branches.is_empty() {
        return None;
    }
    let mut kept = Vec::new();
    for b in branches {
        let mut sub_parts = Vec::new();
        let mut dead = false;
        for part in split_gsq_clauses(&b) {
            let t = part.trim();
            if t.is_empty() || t.eq_ignore_ascii_case("true") {
                continue;
            }
            if t.eq_ignore_ascii_case("false") {
                dead = true;
                break;
            }
            sub_parts.push(t.to_owned());
        }
        if dead {
            continue;
        }
        if sub_parts.is_empty() {
            return Some(GsqAnySimp::AlwaysTrue);
        }
        kept.push(sub_parts.join(", "));
    }
    if kept.is_empty() {
        Some(GsqAnySimp::AlwaysFalse)
    } else if kept.len() == 1 {
        Some(GsqAnySimp::Clause(kept.remove(0)))
    } else {
        let quoted: Vec<String> = kept.into_iter().map(|k| format!("\"{k}\"")).collect();
        Some(GsqAnySimp::Clause(format!("ANY {}", quoted.join(" "))))
    }
}

fn split_gsq_clauses(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut in_quotes = false;
    let mut start = 0;
    for (i, ch) in s.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out
}

// ─────────────────────── 原始视觉补丁与 Appearance 提取 ───────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum LookKind {
    Portrait,
    Sprite,
}

impl LookKind {
    fn key(self) -> &'static str {
        match self {
            LookKind::Portrait => "portrait",
            LookKind::Sprite => "sprite",
        }
    }
}

/// 组件提取出的单条视觉替换/叠加记录（已展开静态与分支 token）
#[derive(Clone)]
struct ExtractedImagePatch {
    suite_key: String,
    suite_name: String,
    load_order: usize,
    patch_order: usize,
    action: String, // "Load" | "EditImage"
    is_overlay: bool,
    priority_num: i32,
    kind: LookKind,
    target_raw: String,
    target_lower: String,
    /// 解析出的本地绝对文件路径（PNG/XNB/WEBP/JPG）
    file_path: Option<PathBuf>,
    width: u32,
    height: u32,
    /// `Ok` 表示可翻译为变体；`Err(reason)` 表示静态不可翻译需标 partial
    spec_result: Result<VariantSpec, PartialReason>,
}

/// 组件提取出的单条 1.6 `Data/Characters[npc].Appearance` 条目
#[derive(Clone)]
struct ExtractedAppearance {
    suite_key: String,
    suite_name: String,
    load_order: usize,
    patch_order: usize,
    npc_key_raw: String,
    portrait_asset: Option<String>,
    sprite_asset: Option<String>,
    spec_result: Result<VariantSpec, PartialReason>,
}

#[derive(Default)]
struct ComponentLookExtract {
    suite_key: String,
    suite_name: String,
    component_uid: String,
    component_rel_path: String,
    dep_uids_lower: Vec<String>,
    /// Data/Characters 中声明的 TextureName 别名：npc_id_lower -> texture_name
    texture_names: Vec<(String, String)>,
    /// Portraiture 覆盖到的目标尾名（用于判定 portraitureManaged）
    portraiture_targets: Vec<String>,
    image_patches: Vec<ExtractedImagePatch>,
    appearances: Vec<ExtractedAppearance>,
}

fn resolve_single_asset_file(
    files: &LazyCompFiles<'_>,
    include_parent_rel: &str,
    rel_raw: &str,
) -> Option<PathBuf> {
    let clean = rel_raw.replace('\\', "/");
    let clean = clean.trim();
    if clean.is_empty() || clean.contains("{{") {
        return None;
    }
    let mut candidates = Vec::with_capacity(2);
    if !include_parent_rel.is_empty() {
        if let Some(norm) = normalize_rel_path(include_parent_rel, clean) {
            candidates.push(norm);
        }
    }
    if let Some(norm) = normalize_rel_path("", clean) {
        if !candidates.contains(&norm) {
            candidates.push(norm);
        }
    }
    let idx = files.index();
    for base_rel in candidates {
        let has_ext = Path::new(&base_rel).extension().is_some();
        let tries: &[&str] = if has_ext {
            &[""]
        } else {
            &["", ".png", ".xnb", ".webp", ".jpg"]
        };
        for suffix in tries {
            let try_rel = format!("{base_rel}{suffix}");
            if let Some((full, _)) = idx.get(&try_rel) {
                return Some(full.clone());
            }
        }
    }
    None
}

fn image_file_dims(path: &Path) -> Option<(u32, u32)> {
    let meta = path.symlink_metadata().ok()?;
    if link(&meta) || !meta.is_file() || meta.len() > MAX_IMAGE_BYTES {
        return None;
    }
    match staging::ext(path).as_str() {
        "png" => {
            let (w, h) = png_dimensions(path);
            (w > 0 && h > 0).then_some((w, h))
        }
        "xnb" => xnb_dimensions(path),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_cp_look_doc(
    files: &LazyCompFiles<'_>,
    current_rel_dir: &str,
    doc: &Value,
    ctx: &mut LookTokenCtx,
    visited: &mut HashSet<String>,
    depth: usize,
    inherited_when: &[Value],
    patch_counter: &mut usize,
    out: &mut ComponentLookExtract,
) {
    if depth > MAX_INCLUDE_DEPTH || visited.len() > MAX_INCLUDES_PER_COMPONENT {
        return;
    }
    ctx.ingest_dynamic_tokens(doc);
    let Some(changes) = scanner::field(doc, "Changes").as_array() else {
        return;
    };

    for change in changes {
        let Some(action_raw) = scanner::field(change, "Action").as_str() else {
            continue;
        };
        let action_lower = action_raw.trim().to_ascii_lowercase();
        let own_when = scanner::field(change, "When");

        let mut when_chain = inherited_when.to_vec();
        if !own_when.is_null() {
            // 先做一轮无 FromFile 的静态预剪枝，快速跳过整段被 config.json / HasMod 禁用的 Include 或补丁
            if matches!(
                ctx.eval_static_when(own_when, None, None),
                StaticWhenEval::AlwaysFalse
            ) {
                continue;
            }
            when_chain.push(own_when.clone());
        }

        if action_lower == "include" {
            let Some(from_raw) = scanner::field(change, "FromFile").as_str() else {
                continue;
            };
            let idx = files.index();
            for piece in split_outside_tokens(from_raw) {
                if visited.len() >= MAX_INCLUDES_PER_COMPONENT {
                    break;
                }
                for (expanded, branch_whens) in ctx.expand_with_branches(piece, None) {
                    if expanded.contains("{{") || !expanded.to_ascii_lowercase().ends_with(".json")
                    {
                        continue;
                    }
                    let rel_clean = expanded.replace('\\', "/");
                    let rel_clean = rel_clean.trim();
                    let mut candidates = Vec::with_capacity(2);
                    if !current_rel_dir.is_empty() {
                        if let Some(norm) = normalize_rel_path(current_rel_dir, rel_clean) {
                            candidates.push(norm);
                        }
                    }
                    if let Some(norm) = normalize_rel_path("", rel_clean) {
                        if !candidates.contains(&norm) {
                            candidates.push(norm);
                        }
                    }
                    let mut resolved = None;
                    for cand in candidates {
                        if let Some((full, exact_rel)) = idx.get(&cand) {
                            resolved = Some((exact_rel.clone(), full.clone()));
                            break;
                        }
                    }
                    let Some((norm_rel, inc_path)) = resolved else {
                        continue;
                    };
                    // Include 自身的 When（如 `HasFile:{{FromFile}}`、角色开关）需绑定到当前 Include 的 FromFile 当场求值，
                    // 仅将剩余运行时条件透传给子文件，避免 `{{FromFile}}` 泄漏到子文件的 EditData 中造成误报
                    let mut next_when = inherited_when.to_vec();
                    if !own_when.is_null() {
                        match ctx.eval_static_when(own_when, Some(files), Some(&norm_rel)) {
                            StaticWhenEval::AlwaysFalse => continue,
                            StaticWhenEval::AlwaysTrue => {}
                            StaticWhenEval::Runtime(rem) => {
                                if !rem.is_empty() {
                                    next_when.push(Value::Object(rem));
                                }
                            }
                        }
                    }
                    let visit_key = norm_rel.to_ascii_lowercase();
                    if !visited.insert(visit_key) {
                        continue;
                    }
                    if let Some(inc_doc) = read_json_bounded_inner(&inc_path, true) {
                        let next_dir = norm_rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                        next_when.extend(branch_whens);
                        parse_cp_look_doc(
                            files,
                            next_dir,
                            &inc_doc,
                            ctx,
                            visited,
                            depth + 1,
                            &next_when,
                            patch_counter,
                            out,
                        );
                    }
                }
            }
            continue;
        }

        if !matches!(action_lower.as_str(), "load" | "editimage" | "editdata") {
            continue;
        }
        let Some(targets_str) = scanner::field(change, "Target").as_str() else {
            continue;
        };
        let (priority_num, _) = parse_cp_priority(scanner::field(change, "Priority").as_str());

        if action_lower == "editdata" {
            for raw_t in split_outside_tokens(targets_str) {
                let exp_t = ctx
                    .expand_static_only(raw_t, None, None)
                    .replace('\\', "/")
                    .trim()
                    .trim_matches('/')
                    .to_ascii_lowercase();
                if exp_t == "data/characters" {
                    collect_look_appearances(files, change, ctx, &when_chain, patch_counter, out);
                }
            }
            continue;
        }

        // Load / EditImage 处理
        let patch_mode_overlay = scanner::field(change, "PatchMode")
            .as_str()
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("overlay"));
        let has_to_area = !scanner::field(change, "ToArea").is_null();
        let is_overlay = action_lower == "editimage" && (patch_mode_overlay || has_to_area);
        let Some(from_raw) = scanner::field(change, "FromFile").as_str() else {
            continue;
        };
        let action_canonical = if action_lower == "load" {
            "Load"
        } else {
            "EditImage"
        };

        for raw_t in split_outside_tokens(targets_str) {
            for (exp_t, t_branch_whens) in ctx.expand_with_branches(raw_t, None) {
                let norm_t = exp_t.replace('\\', "/").trim().trim_matches('/').to_owned();
                let lower_t = norm_t.to_ascii_lowercase();
                let kind = if lower_t.starts_with("portraits/") {
                    LookKind::Portrait
                } else if lower_t.starts_with("characters/")
                    && !lower_t.starts_with("characters/dialogue/")
                    && !lower_t.starts_with("characters/schedules/")
                    && !lower_t.starts_with("characters/farmer/")
                    && !lower_t.starts_with("characters/monsters/")
                    && lower_t != "characters/farmer"
                {
                    LookKind::Sprite
                } else {
                    continue;
                };

                for ff_part in split_outside_tokens(from_raw) {
                    for (exp_ff, ff_branch_whens) in
                        ctx.expand_with_branches(ff_part, Some(&norm_t))
                    {
                        *patch_counter += 1;
                        let my_order = *patch_counter;
                        let mut full_when = when_chain.clone();
                        full_when.extend(t_branch_whens.iter().cloned());
                        full_when.extend(ff_branch_whens);

                        // 对未展开 FromFile 先按 HasFile 做检查或记录未展开原因
                        let mut spec = VariantSpec {
                            cp_priority: priority_num,
                            patch_order: my_order,
                            ..Default::default()
                        };
                        let outcome =
                            translate_when_chain(&full_when, ctx, files, Some(&exp_ff), &mut spec);
                        match outcome {
                            WhenTranslateOutcome::StaticallyFalse => continue,
                            WhenTranslateOutcome::Unsupported(reason) => {
                                out.image_patches.push(ExtractedImagePatch {
                                    suite_key: out.suite_key.clone(),
                                    suite_name: out.suite_name.clone(),
                                    load_order: 0,
                                    patch_order: my_order,
                                    action: action_canonical.into(),
                                    is_overlay,
                                    priority_num,
                                    kind,
                                    target_raw: norm_t.clone(),
                                    target_lower: lower_t.clone(),
                                    file_path: None,
                                    width: 0,
                                    height: 0,
                                    spec_result: Err(reason),
                                });
                                continue;
                            }
                            WhenTranslateOutcome::Ok => {}
                        }

                        if exp_ff.contains("{{") {
                            out.image_patches.push(ExtractedImagePatch {
                                suite_key: out.suite_key.clone(),
                                suite_name: out.suite_name.clone(),
                                load_order: 0,
                                patch_order: my_order,
                                action: action_canonical.into(),
                                is_overlay,
                                priority_num,
                                kind,
                                target_raw: norm_t.clone(),
                                target_lower: lower_t.clone(),
                                file_path: None,
                                width: 0,
                                height: 0,
                                spec_result: Err(PartialReason::UnresolvedToken),
                            });
                            continue;
                        }

                        let Some(file_path) =
                            resolve_single_asset_file(files, current_rel_dir, &exp_ff)
                        else {
                            continue;
                        };
                        let Some((width, height)) = image_file_dims(&file_path) else {
                            continue;
                        };
                        out.image_patches.push(ExtractedImagePatch {
                            suite_key: out.suite_key.clone(),
                            suite_name: out.suite_name.clone(),
                            load_order: 0,
                            patch_order: my_order,
                            action: action_canonical.into(),
                            is_overlay,
                            priority_num,
                            kind,
                            target_raw: norm_t.clone(),
                            target_lower: lower_t.clone(),
                            file_path: Some(file_path),
                            width,
                            height,
                            spec_result: Ok(spec),
                        });
                    }
                }
            }
        }
    }
}

fn parse_bool_with_tokens(v: &Value, ctx: &LookTokenCtx, default: bool) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) => {
            let exp = ctx.expand_static_only(s, None, None);
            let t = exp.trim();
            if t.eq_ignore_ascii_case("true") {
                true
            } else if t.eq_ignore_ascii_case("false") {
                false
            } else {
                default
            }
        }
        _ => default,
    }
}

fn collect_look_appearances(
    files: &LazyCompFiles<'_>,
    change: &Value,
    ctx: &LookTokenCtx,
    when_chain: &[Value],
    patch_counter: &mut usize,
    out: &mut ComponentLookExtract,
) {
    let tf = target_field_strings(change);

    // 形式 1：TargetField: ["Alissa", "Appearance"] + Entries: { "id": { ... } }
    if tf.len() >= 2 && tf[1].eq_ignore_ascii_case("Appearance") {
        let npc_id = ctx.expand_static_only(&tf[0], None, None);
        let npc_id = npc_id.trim();
        if npc_id.is_empty() || npc_id.contains("{{") || is_non_npc_asset(npc_id) {
            return;
        }
        if let Some(entries) = scanner::field(change, "Entries").as_object() {
            for val in entries.values() {
                ingest_appearance_obj(files, npc_id, val, ctx, when_chain, patch_counter, out);
            }
        } else if let Some(arr) = scanner::field(change, "Entries").as_array() {
            for val in arr {
                ingest_appearance_obj(files, npc_id, val, ctx, when_chain, patch_counter, out);
            }
        }
        return;
    }

    // 形式 2：Entries: { "Sophia": { "TextureName": ..., "Appearance": [ ... ] } }
    if let Some(entries) = scanner::field(change, "Entries").as_object() {
        for (raw_npc, val) in entries {
            let npc_id = ctx.expand_static_only(raw_npc, None, None);
            let npc_id = npc_id.trim();
            if npc_id.is_empty() || npc_id.contains("{{") || is_non_npc_asset(npc_id) {
                continue;
            }
            if let Some(tex) = scanner::field(val, "TextureName").as_str() {
                let exp_tex = ctx.expand_static_only(tex, None, None).replace('\\', "/");
                let exp_tex = exp_tex.trim();
                if !exp_tex.is_empty() && !exp_tex.contains("{{") {
                    out.texture_names
                        .push((npc_id.to_ascii_lowercase(), exp_tex.to_owned()));
                }
            }
            if let Some(apps) = scanner::field(val, "Appearance").as_array() {
                for app in apps {
                    ingest_appearance_obj(files, npc_id, app, ctx, when_chain, patch_counter, out);
                }
            }
        }
    }

    // 形式 3：Fields: { "Sophia": { "Appearance": [...], "TextureName": ... } }
    if let Some(fields) = scanner::field(change, "Fields").as_object() {
        for (raw_npc, val) in fields {
            let npc_id = ctx.expand_static_only(raw_npc, None, None);
            let npc_id = npc_id.trim();
            if npc_id.is_empty() || npc_id.contains("{{") || is_non_npc_asset(npc_id) {
                continue;
            }
            if let Some(tex) = scanner::field(val, "TextureName").as_str() {
                let exp_tex = ctx.expand_static_only(tex, None, None).replace('\\', "/");
                let exp_tex = exp_tex.trim();
                if !exp_tex.is_empty() && !exp_tex.contains("{{") {
                    out.texture_names
                        .push((npc_id.to_ascii_lowercase(), exp_tex.to_owned()));
                }
            }
            let app_val = scanner::field(val, "Appearance");
            if let Some(apps) = app_val.as_array() {
                for app in apps {
                    ingest_appearance_obj(files, npc_id, app, ctx, when_chain, patch_counter, out);
                }
            } else if let Some(obj) = app_val.as_object() {
                for app in obj.values() {
                    ingest_appearance_obj(files, npc_id, app, ctx, when_chain, patch_counter, out);
                }
            }
        }
    }
}

fn ingest_appearance_obj(
    files: &LazyCompFiles<'_>,
    npc_id: &str,
    app: &Value,
    ctx: &LookTokenCtx,
    when_chain: &[Value],
    patch_counter: &mut usize,
    out: &mut ComponentLookExtract,
) {
    if !app.is_object() {
        return;
    }
    let portrait_asset = scanner::field(app, "Portrait")
        .as_str()
        .map(|s| ctx.expand_static_only(s, None, None).replace('\\', "/"))
        .map(|s| s.trim().trim_matches('/').to_owned())
        .filter(|s| !s.is_empty() && !s.contains("{{"));
    let sprite_asset = scanner::field(app, "Sprite")
        .as_str()
        .map(|s| ctx.expand_static_only(s, None, None).replace('\\', "/"))
        .map(|s| s.trim().trim_matches('/').to_owned())
        .filter(|s| !s.is_empty() && !s.contains("{{"));

    if portrait_asset.is_none() && sprite_asset.is_none() {
        return;
    }

    *patch_counter += 1;
    let my_order = *patch_counter;
    let precedence = scanner::field(app, "Precedence").as_i64().unwrap_or(0) as i32;
    let indoors = parse_bool_with_tokens(scanner::field(app, "Indoors"), ctx, true);
    let outdoors = parse_bool_with_tokens(scanner::field(app, "Outdoors"), ctx, true);
    let is_island_attire =
        parse_bool_with_tokens(scanner::field(app, "IsIslandAttire"), ctx, false);

    let mut spec = VariantSpec {
        indoors,
        outdoors,
        is_island_attire,
        precedence,
        patch_order: my_order,
        ..Default::default()
    };
    if is_island_attire {
        spec.push_label("海滩装");
    }
    if let Some(season_raw) = scanner::field(app, "Season").as_str() {
        let exp_s = ctx.expand_static_only(season_raw, None, None);
        if let Some(cs) = canonical_season(&exp_s) {
            spec.intersect_seasons(&[cs]);
            spec.push_label(season_zh(cs));
        }
    }
    if !indoors && outdoors {
        spec.push_label("室外");
    } else if indoors && !outdoors {
        spec.push_label("室内");
    }

    // 1. 先翻译外层 CP 补丁的 When 链
    match translate_when_chain(when_chain, ctx, files, None, &mut spec) {
        WhenTranslateOutcome::StaticallyFalse => return,
        WhenTranslateOutcome::Unsupported(reason) => {
            out.appearances.push(ExtractedAppearance {
                suite_key: out.suite_key.clone(),
                suite_name: out.suite_name.clone(),
                load_order: 0,
                patch_order: my_order,
                npc_key_raw: npc_id.to_owned(),
                portrait_asset,
                sprite_asset,
                spec_result: Err(reason),
            });
            return;
        }
        WhenTranslateOutcome::Ok => {}
    }

    // 2. 再清洗 Appearance 条目自身的 Condition GSQ 字符串
    if let Some(cond_raw) = scanner::field(app, "Condition").as_str() {
        match clean_appearance_gsq(cond_raw, ctx, &mut spec) {
            WhenTranslateOutcome::StaticallyFalse => return,
            WhenTranslateOutcome::Unsupported(reason) => {
                out.appearances.push(ExtractedAppearance {
                    suite_key: out.suite_key.clone(),
                    suite_name: out.suite_name.clone(),
                    load_order: 0,
                    patch_order: my_order,
                    npc_key_raw: npc_id.to_owned(),
                    portrait_asset,
                    sprite_asset,
                    spec_result: Err(reason),
                });
                return;
            }
            WhenTranslateOutcome::Ok => {}
        }
    }

    if !spec.indoors && !spec.outdoors {
        return;
    }

    out.appearances.push(ExtractedAppearance {
        suite_key: out.suite_key.clone(),
        suite_name: out.suite_name.clone(),
        load_order: 0,
        patch_order: my_order,
        npc_key_raw: npc_id.to_owned(),
        portrait_asset,
        sprite_asset,
        spec_result: Ok(spec),
    });
}

/// 扫描 Portraiture 目录（`Mods/Portraiture/Portraits/<pack>/*.png` 或 `ContentPackFor: Portraiture`）
fn collect_portraiture_managed_targets(
    comp_dir: &Path,
    only_portraits_subdir: bool,
    out: &mut Vec<String>,
) {
    let scan_root = if only_portraits_subdir {
        let Ok(p) = checked(comp_dir, "Portraits") else {
            return;
        };
        if !p.is_dir() {
            return;
        }
        p
    } else {
        comp_dir.to_owned()
    };

    for entry in walkdir::WalkDir::new(&scan_root)
        .follow_links(false)
        .follow_root_links(false)
        .max_depth(4)
        .into_iter()
        .filter_entry(|e| {
            !e.file_type().is_symlink()
                && e.path().symlink_metadata().is_ok_and(|m| !link(&m))
                && (e.depth() == 0
                    || !e.file_type().is_dir()
                    || !e.path().join("manifest.json").exists())
        })
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let ext = staging::ext(entry.path());
        if !matches!(ext.as_str(), "png" | "webp" | "jpg" | "jpeg" | "xnb") {
            continue;
        }
        let Some(stem) = entry.path().file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.starts_with('(')
            || stem.starts_with('.')
            || matches!(
                stem.to_ascii_lowercase().as_str(),
                "icon" | "preview" | "thumbnail" | "cover" | "avatar"
            )
        {
            continue;
        }
        out.push(stem.to_owned());
    }
}

fn extract_component_looks(
    mods_root: &Path,
    suite: &ModSuite,
    comp: &ModComponent,
    env: &Arc<SharedEnv>,
) -> ComponentLookExtract {
    let mut out = ComponentLookExtract {
        suite_key: suite.suite_key.clone(),
        suite_name: suite.display_name.clone(),
        component_uid: comp.unique_id.clone(),
        component_rel_path: comp.rel_path.clone(),
        dep_uids_lower: comp
            .dependencies
            .iter()
            .map(|d| d.unique_id.to_ascii_lowercase())
            .collect(),
        ..Default::default()
    };
    if !comp.enabled || comp.is_builtin {
        return out;
    }
    let Ok(comp_dir) = checked(mods_root, &comp.rel_path) else {
        return out;
    };

    // 1. Portraiture 接管检测（标记 portraitureManaged=true，但不作为 Data/Characters.Appearance 候选）
    let uid_lower = comp.unique_id.to_ascii_lowercase();
    if uid_lower == "platonymous.portraiture" || uid_lower.ends_with(".portraiture") {
        collect_portraiture_managed_targets(&comp_dir, true, &mut out.portraiture_targets);
        return out;
    }
    let is_portraiture_pack = comp.dependencies.iter().any(|d| {
        d.is_content_pack_for
            && (d.unique_id.eq_ignore_ascii_case("Platonymous.Portraiture")
                || d.unique_id.to_ascii_lowercase().ends_with(".portraiture"))
    });
    if is_portraiture_pack {
        collect_portraiture_managed_targets(&comp_dir, false, &mut out.portraiture_targets);
        return out;
    }

    // 2. HDPortraits 内容包需要高清框架，不列为候选
    let is_hd_pack = comp.dependencies.iter().any(|d| {
        d.is_content_pack_for
            && (d
                .unique_id
                .eq_ignore_ascii_case("tlitookilakin.HDPortraits")
                || d.unique_id.to_ascii_lowercase().ends_with(".hdportraits"))
    });
    if is_hd_pack {
        return out;
    }

    // 3. Content Patcher 包解析
    let is_cp = comp.dependencies.iter().any(|d| {
        d.is_content_pack_for
            && d.unique_id
                .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
    });
    if !is_cp {
        return out;
    }
    let Ok(content_path) = checked(&comp_dir, "content.json") else {
        return out;
    };
    let Some(root_doc) = read_json_bounded_inner(&content_path, true) else {
        return out;
    };
    let files = LazyCompFiles::new(mods_root, &comp_dir);
    let mut ctx = LookTokenCtx::from_root_doc(&comp_dir, &comp.unique_id, &root_doc, env.clone());
    let mut visited = HashSet::new();
    visited.insert("content.json".into());
    let mut patch_counter = 0usize;
    parse_cp_look_doc(
        &files,
        "",
        &root_doc,
        &mut ctx,
        &mut visited,
        0,
        &[],
        &mut patch_counter,
        &mut out,
    );
    out
}

/// 拓扑排序（复用与 npc.rs 一致的依赖优先 + SMAPI 路径字母序规则）
fn compute_look_load_order(extracts: &[ComponentLookExtract]) -> HashMap<String, usize> {
    let mut indices: Vec<usize> = (0..extracts.len()).collect();
    indices.sort_by(|&a, &b| {
        extracts[a]
            .component_rel_path
            .to_ascii_uppercase()
            .cmp(&extracts[b].component_rel_path.to_ascii_uppercase())
            .then_with(|| {
                extracts[a]
                    .component_uid
                    .to_ascii_uppercase()
                    .cmp(&extracts[b].component_uid.to_ascii_uppercase())
            })
    });
    let mut uid_to_pos = HashMap::<String, usize>::new();
    for (pos, &idx) in indices.iter().enumerate() {
        uid_to_pos
            .entry(extracts[idx].component_uid.to_ascii_lowercase())
            .or_insert(pos);
    }
    let n = indices.len();
    let mut indegree = vec![0usize; n];
    let mut adj = vec![Vec::<usize>::new(); n];
    for (pos, &idx) in indices.iter().enumerate() {
        for dep in &extracts[idx].dep_uids_lower {
            if let Some(&dep_pos) = uid_to_pos.get(dep) {
                if dep_pos != pos {
                    adj[dep_pos].push(pos);
                    indegree[pos] += 1;
                }
            }
        }
    }
    let mut ready = std::collections::BinaryHeap::<std::cmp::Reverse<usize>>::new();
    for (pos, &deg) in indegree.iter().enumerate() {
        if deg == 0 {
            ready.push(std::cmp::Reverse(pos));
        }
    }
    let mut order_rank = HashMap::with_capacity(n);
    let mut rank_counter = 0usize;
    let mut visited = vec![false; n];
    while let Some(std::cmp::Reverse(u)) = ready.pop() {
        visited[u] = true;
        order_rank.insert(
            extracts[indices[u]].component_rel_path.clone(),
            rank_counter,
        );
        rank_counter += 1;
        for &v in &adj[u] {
            indegree[v] = indegree[v].saturating_sub(1);
            if indegree[v] == 0 {
                ready.push(std::cmp::Reverse(v));
            }
        }
    }
    for (u, &seen) in visited.iter().enumerate() {
        if !seen {
            order_rank.insert(
                extracts[indices[u]].component_rel_path.clone(),
                rank_counter,
            );
            rank_counter += 1;
        }
    }
    order_rank
}

// ─────────────────────── looks.json 核心构建流程 ───────────────────────

#[derive(Clone)]
struct CandidateVariant {
    texture: LookTexture,
    /// 供前端预览与缩略图读取的原始文件路径（即便 texture 为 `{asset}` 也保留底层文件定位）
    preview_file: Option<PathBuf>,
    preview_w: u32,
    preview_h: u32,
    season: Option<String>,
    indoors: bool,
    outdoors: bool,
    is_island_attire: bool,
    condition: Option<String>,
    label: String,
    is_festival_or_event: bool,
    from_appearance: bool,
    precedence: i32,
    cp_priority: i32,
    load_order: usize,
    patch_order: usize,
}

impl CandidateVariant {
    fn is_unconditional(&self) -> bool {
        self.season.is_none()
            && self.indoors
            && self.outdoors
            && !self.is_island_attire
            && self.condition.is_none()
    }

    /// 计算变体具体度分数（越高越具体，排在越前面）
    fn specificity_score(&self) -> i32 {
        let mut score = 0i32;
        if self.is_island_attire {
            score += 40;
        }
        if let Some(cond) = &self.condition {
            let lower = cond.to_ascii_lowercase();
            if lower.contains("is_event") {
                score += 50;
            }
            let clauses = split_gsq_clauses(cond).len() as i32;
            score += 30 + clauses * 10;
        }
        if self.season.is_some() {
            score += 20;
        }
        if !self.indoors || !self.outdoors {
            score += 15;
        }
        score
    }

    fn condition_key(&self) -> (Option<String>, bool, bool, bool, Option<String>) {
        (
            self.season.clone(),
            self.indoors,
            self.outdoors,
            self.is_island_attire,
            self.condition
                .as_ref()
                .map(|c| c.trim().to_ascii_lowercase()),
        )
    }

    fn into_look_variant(self) -> LookVariant {
        LookVariant {
            texture: self.texture,
            season: self.season,
            indoors: self.indoors,
            outdoors: self.outdoors,
            is_island_attire: self.is_island_attire,
            condition: self.condition,
            label: self.label,
        }
    }
}

struct SuiteSlotAcc {
    suite_key: String,
    suite_name: String,
    variants: Vec<CandidateVariant>,
    partial_reasons: BTreeSet<PartialReason>,
    /// 赢家评分辅助字段
    has_normal_appearance: bool,
    min_normal_precedence: i32,
    has_base_full: bool,
    best_action_phase: u8,
    best_cp_priority: i32,
    best_load_order: usize,
    /// 该套件是否用整张 EditImage 覆盖了其他套件的 Appearance 资产（如 Rasmodia 的 SCA_SVE_Nuke）
    overrides_other_appearance_asset: bool,
}

impl SuiteSlotAcc {
    fn new(suite_key: String, suite_name: String) -> Self {
        Self {
            suite_key,
            suite_name,
            variants: Vec::new(),
            partial_reasons: BTreeSet::new(),
            has_normal_appearance: false,
            min_normal_precedence: i32::MAX,
            has_base_full: false,
            best_action_phase: 0,
            best_cp_priority: i32::MIN,
            best_load_order: 0,
            overrides_other_appearance_asset: false,
        }
    }
}

fn format_variant_label(spec: &VariantSpec, season_override: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(s) = season_override {
        let zh = season_zh(s);
        parts.push(zh.to_owned());
    }
    for p in &spec.label_parts {
        if !parts.iter().any(|x| x == p) {
            parts.push(p.clone());
        }
    }
    if !spec.indoors && spec.outdoors && !parts.iter().any(|p| p.contains("室外")) {
        parts.push("室外".into());
    } else if spec.indoors && !spec.outdoors && !parts.iter().any(|p| p.contains("室内")) {
        parts.push("室内".into());
    }
    if parts.is_empty() {
        "默认".into()
    } else {
        parts.join("·")
    }
}

/// 将单个文件路径转换为 `LookTexture::File`（PNG 直接用绝对路径，XNB 解码写进 `cache/`）
fn resolve_file_to_look_texture(
    path: &Path,
    xnb_cache: &XnbCache<'_>,
) -> Option<(LookTexture, PathBuf, u32, u32)> {
    let ext = staging::ext(path);
    if ext == "xnb" {
        let (cached_png, w, h) = xnb_cache.resolve(path)?;
        let abs = txt(&cached_png).replace('\\', "/");
        Some((LookTexture::File(abs), path.to_path_buf(), w, h))
    } else if ext == "png" {
        let (w, h) = image_file_dims(path)?;
        let abs = txt(path).replace('\\', "/");
        Some((LookTexture::File(abs), path.to_path_buf(), w, h))
    } else {
        None
    }
}

/// 构造原版 NPC 的 `vanilla` 候选方案（从 Content/Portraits 与 Content/Characters 解码 XNB 放进 cache/）
fn build_vanilla_option(
    game_dir: &Path,
    xnb_stem: &str,
    kind: LookKind,
    xnb_cache: &XnbCache<'_>,
) -> Option<(LookOption, Option<NpcAvatarRef>)> {
    if !game_dir.is_absolute() {
        return None;
    }
    let folder = match kind {
        LookKind::Portrait => "Content/Portraits",
        LookKind::Sprite => "Content/Characters",
    };
    let base_xnb = checked(game_dir, &format!("{folder}/{xnb_stem}.xnb")).ok()?;
    if !base_xnb.is_file() {
        return None;
    }
    let (base_tex, _, base_w, base_h) = resolve_file_to_look_texture(&base_xnb, xnb_cache)?;
    let mut variants = Vec::new();

    // 海滩装（若原版存在 *_Beach.xnb）
    if let Ok(beach_xnb) = checked(game_dir, &format!("{folder}/{xnb_stem}_Beach.xnb")) {
        if beach_xnb.is_file() {
            if let Some((tex, _, _, _)) = resolve_file_to_look_texture(&beach_xnb, xnb_cache) {
                variants.push(LookVariant {
                    texture: tex,
                    season: None,
                    indoors: true,
                    outdoors: true,
                    is_island_attire: true,
                    condition: None,
                    label: "海滩装".into(),
                });
            }
        }
    }

    // 冬装（若原版存在 *_Winter.xnb）
    if let Ok(winter_xnb) = checked(game_dir, &format!("{folder}/{xnb_stem}_Winter.xnb")) {
        if winter_xnb.is_file() {
            if let Some((tex, _, _, _)) = resolve_file_to_look_texture(&winter_xnb, xnb_cache) {
                variants.push(LookVariant {
                    texture: tex,
                    season: Some("Winter".into()),
                    indoors: true,
                    outdoors: true,
                    is_island_attire: false,
                    condition: None,
                    label: "冬装".into(),
                });
            }
        }
    }

    // 末尾无条件兜底项
    variants.push(LookVariant {
        texture: base_tex,
        season: None,
        indoors: true,
        outdoors: true,
        is_island_attire: false,
        condition: None,
        label: "默认".into(),
    });

    let preview = if kind == LookKind::Portrait {
        decode_vanilla_portrait_ref(game_dir, xnb_stem)
    } else {
        npc::xnb_to_png_data_url_with_dims(&base_xnb, MAX_IMAGE_BYTES)
            .ok()
            .map(|(w, h, url)| NpcAvatarRef {
                source: "vanilla".into(),
                suite_key: None,
                suite_name: Some("游戏原版".into()),
                asset_id: None,
                data_url: Some(url),
                width: w,
                height: h,
                is_portrait_sheet: false,
                is_pixel_art: true,
            })
            .or(Some(NpcAvatarRef {
                source: "vanilla".into(),
                suite_key: None,
                suite_name: Some("游戏原版".into()),
                asset_id: None,
                data_url: None,
                width: base_w,
                height: base_h,
                is_portrait_sheet: false,
                is_pixel_art: true,
            }))
    };

    Some((
        LookOption {
            id: "vanilla".into(),
            name: "游戏原版".into(),
            partial: false,
            notes: Vec::new(),
            variants,
        },
        preview,
    ))
}

/// 尝试将资产路径尾名（如 `Abigail_Winter`、`AminaSBV/AminaSBV_Winter`、`Magnus_Spring`）匹配到对应 NPC 及其服装后缀。
/// 严格排除事件临时道具（如 `abigailDrum`、`HaleyShoppingBag1`、`WizardSpellBook`）。
fn match_visual_target_to_npc(
    tail: &str,
    base_aliases_desc: &[(String, String)],
    spec: &mut VariantSpec,
) -> Option<(String, bool)> {
    let clean = tail.trim().trim_matches('/');
    if clean.is_empty() {
        return None;
    }
    let lower = clean.to_ascii_lowercase();
    let leaf_lower = lower.rsplit_once('/').map(|(_, l)| l).unwrap_or(&lower);

    // 1. 精确命中角色基础贴图名（或文件夹/基础名）
    for (alias, npc_key) in base_aliases_desc {
        if lower == *alias || leaf_lower == *alias {
            return Some((npc_key.clone(), true));
        }
    }

    // 2. 命中 `<base>_<受支持服装后缀>`
    for candidate in [lower.as_str(), leaf_lower] {
        for (alias, npc_key) in base_aliases_desc {
            if candidate.len() > alias.len()
                && candidate.starts_with(alias.as_str())
                && matches!(candidate.as_bytes()[alias.len()], b'_' | b'-')
            {
                let suffix = &candidate[alias.len() + 1..];
                if let Some(is_variant) = parse_target_outfit_suffix(suffix, spec) {
                    return Some((npc_key.clone(), !is_variant));
                }
            }
        }
    }
    None
}

/// 核心纯构建函数（可供生产同步与只读干跑测试复用，不触碰真实 Mods 目录以外任何路径）
pub fn build_looks_report(
    game_dir: &Path,
    mods_root: &Path,
    suites: &[ModSuite],
    npc_cache: &npc::NpcCache,
    cache_dir: Option<&Path>,
) -> BuildLooksReport {
    // 1. 构建跨模组共享静态环境（已启用 UniqueID + 所有已启用组件 config.json）
    let mut enabled_uids = HashSet::new();
    let mut all_configs = HashMap::new();
    let enabled_pairs: Vec<(&ModSuite, &ModComponent)> = suites
        .iter()
        .filter(|s| !s.is_builtin)
        .flat_map(|s| {
            s.components
                .iter()
                .filter(|c| c.enabled)
                .map(move |c| (s, c))
        })
        .collect();

    for (_, c) in &enabled_pairs {
        let uid_l = c.unique_id.trim().to_ascii_lowercase();
        enabled_uids.insert(uid_l.clone());
        if let Ok(comp_dir) = checked(mods_root, &c.rel_path) {
            let doc = checked(&comp_dir, "content.json")
                .ok()
                .and_then(|p| read_json_bounded(&p));
            let cfg_map = load_component_config_map(&comp_dir, doc.as_ref());
            if !cfg_map.is_empty() {
                all_configs.insert(uid_l, cfg_map);
            }
        }
    }
    let env = Arc::new(SharedEnv {
        enabled_uids,
        all_configs,
    });

    // 2. 并发提取全部已启用组件的视觉补丁与 1.6 Appearance 定义
    let mut extracts: Vec<ComponentLookExtract> = enabled_pairs
        .par_iter()
        .map(|(s, c)| extract_component_looks(mods_root, s, c, &env))
        .collect();

    let load_order = compute_look_load_order(&extracts);
    for ext in &mut extracts {
        let ord = load_order
            .get(&ext.component_rel_path)
            .copied()
            .unwrap_or(0);
        for p in &mut ext.image_patches {
            p.load_order = ord;
        }
        for a in &mut ext.appearances {
            a.load_order = ord;
        }
    }

    // 3. 构建规范 NPC 基础别名索引（来自 npc_cache 有效非幕后 NPC + 原版别名 + Data/Characters TextureName）
    let mut active_npcs: BTreeMap<String, &NpcSummaryCard> = BTreeMap::new();
    let mut alias_map: HashMap<String, String> = HashMap::new();
    let mut vanilla_xnb_by_key: HashMap<String, &'static str> = HashMap::new();

    for card in &npc_cache.cards {
        if !card.source_enabled || card.backstage_kind.is_some() {
            continue;
        }
        let key = card.id.to_ascii_lowercase();
        active_npcs.insert(key.clone(), card);
        alias_map.insert(key.clone(), key.clone());
    }
    for v in VANILLA_NPCS {
        let key = v.id.to_ascii_lowercase();
        if active_npcs.contains_key(&key) {
            vanilla_xnb_by_key.insert(key.clone(), v.xnb_portrait);
            alias_map.insert(v.xnb_portrait.to_ascii_lowercase(), key.clone());
            for &a in v.aliases {
                alias_map.insert(a.to_ascii_lowercase(), key.clone());
            }
        }
    }
    let mut all_texture_names: Vec<(String, String)> = Vec::new();
    for ext in &extracts {
        for (npc_l, tex_name) in &ext.texture_names {
            all_texture_names.push((npc_l.clone(), tex_name.clone()));
            if let Some(canon) = alias_map.get(npc_l).cloned() {
                alias_map
                    .entry(tex_name.to_ascii_lowercase())
                    .or_insert(canon);
            }
        }
    }
    let mut base_aliases_desc: Vec<(String, String)> = alias_map.into_iter().collect();
    base_aliases_desc.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));

    // 5. 构建全局资产所有权与文件映射：
    //    - full_providers[asset_lower] = 哪些套件对该资产做了整张 Load 或非叠加 EditImage
    //    - suite_asset_files[(suite_key, asset_lower)] = 该套件为该资产提供的最佳本地文件（按 load_order / priority / patch_order）
    //    - suite_overlays[(suite_key, asset_lower)] = 该套件是否对该资产应用了局部叠加
    //    - appearance_asset_owners[asset_lower] = 哪些套件在 Appearance 中引用了该资产（及其对应的 npc_key）
    let mut full_providers: HashMap<String, HashSet<String>> = HashMap::new();
    let mut suite_asset_files: HashMap<(String, String), &ExtractedImagePatch> = HashMap::new();
    let mut suite_overlays: HashMap<(String, String), Vec<&ExtractedImagePatch>> = HashMap::new();
    let mut appearance_targets: HashMap<String, (String, LookKind)> = HashMap::new();

    for ext in &extracts {
        for app in &ext.appearances {
            let raw_l = app.npc_key_raw.to_ascii_lowercase();
            let npc_key = base_aliases_desc
                .iter()
                .find(|(a, _)| a == &raw_l)
                .map(|(_, k)| k.clone())
                .or_else(|| match_vanilla_npc(&app.npc_key_raw).map(str::to_ascii_lowercase));
            let Some(npc_key) = npc_key else {
                continue;
            };
            if let Some(p) = &app.portrait_asset {
                appearance_targets
                    .entry(p.to_ascii_lowercase())
                    .or_insert((npc_key.clone(), LookKind::Portrait));
            }
            if let Some(s) = &app.sprite_asset {
                appearance_targets
                    .entry(s.to_ascii_lowercase())
                    .or_insert((npc_key, LookKind::Sprite));
            }
        }
    }

    // 检查是否同时是原版游戏 Content/<asset>.xnb 资产
    let is_vanilla_asset = |asset_lower: &str| -> bool {
        if !game_dir.is_absolute() {
            return false;
        }
        let rel = if let Some(rest) = asset_lower.strip_prefix("portraits/") {
            format!("Content/Portraits/{rest}.xnb")
        } else if let Some(rest) = asset_lower.strip_prefix("characters/") {
            format!("Content/Characters/{rest}.xnb")
        } else {
            return false;
        };
        checked(game_dir, &rel).is_ok_and(|p| p.is_file())
    };

    for ext in &extracts {
        for p in &ext.image_patches {
            if p.is_overlay {
                if p.spec_result.is_ok() {
                    suite_overlays
                        .entry((p.suite_key.clone(), p.target_lower.clone()))
                        .or_default()
                        .push(p);
                }
                continue;
            }
            if p.spec_result.is_ok() {
                full_providers
                    .entry(p.target_lower.clone())
                    .or_default()
                    .insert(p.suite_key.clone());
                if p.file_path.is_some() {
                    // 立绘宽度 > 128 需要高清框架，不入候选文件
                    if p.kind == LookKind::Portrait && p.width > 128 {
                        continue;
                    }
                    let key = (p.suite_key.clone(), p.target_lower.clone());
                    let replace = match suite_asset_files.get(&key) {
                        None => true,
                        Some(prev) => {
                            let cur_is_uncond = p
                                .spec_result
                                .as_ref()
                                .is_ok_and(|s| s.seasons.is_none() && s.gsq_clauses.is_empty());
                            let prev_is_uncond = prev
                                .spec_result
                                .as_ref()
                                .is_ok_and(|s| s.seasons.is_none() && s.gsq_clauses.is_empty());
                            (cur_is_uncond, p.priority_num, p.load_order, p.patch_order)
                                >= (
                                    prev_is_uncond,
                                    prev.priority_num,
                                    prev.load_order,
                                    prev.patch_order,
                                )
                        }
                    };
                    if replace {
                        suite_asset_files.insert(key, p);
                    }
                }
            }
        }
    }

    // 资产独占性判定：只有当前套件提供整张贴图（且未被其他套件整张 Load / EditImage 触及）
    let is_exclusive_asset = |suite_key: &str, asset_lower: &str| -> bool {
        match full_providers.get(asset_lower) {
            Some(owners) => owners.len() == 1 && owners.contains(suite_key),
            None => false,
        }
    };

    let xnb_cache = XnbCache::new(cache_dir);

    // 5B. 扫描全库 Portraiture / PortraiturePlus / HDP 高清立绘候选槽位与告警
    let known_npcs =
        portraiture_hd::KnownNpcIndex::build(active_npcs.values().copied(), &all_texture_names);
    let mut hd_report = portraiture_hd::scan_hd_looks_slots(
        mods_root,
        suites,
        &known_npcs,
        cache_dir.is_some(),
        |p| xnb_cache.resolve(p),
    );

    // 6. 归集每个 (npc_key, LookKind, suite_key) 的变体与部分支持原因
    let mut acc: HashMap<(String, LookKind), BTreeMap<String, SuiteSlotAcc>> = HashMap::new();

    // 6A. 先处理所有 d 类 Appearance 条目
    // 同时记录每个套件在某 NPC 槽位下已通过 Appearance 消费过的资产，避免 Load 阶段重复塞入同一套变体
    let mut consumed_by_appearance: HashSet<(String, String, LookKind, String)> = HashSet::new();

    for ext in &extracts {
        for app in &ext.appearances {
            let raw_l = app.npc_key_raw.to_ascii_lowercase();
            let npc_key = base_aliases_desc
                .iter()
                .find(|(a, _)| a == &raw_l)
                .map(|(_, k)| k.clone())
                .or_else(|| match_vanilla_npc(&app.npc_key_raw).map(str::to_ascii_lowercase));
            let Some(npc_key) = npc_key else {
                continue;
            };
            if !active_npcs.contains_key(&npc_key) {
                continue;
            }

            for (kind, asset_opt) in [
                (LookKind::Portrait, app.portrait_asset.as_deref()),
                (LookKind::Sprite, app.sprite_asset.as_deref()),
            ] {
                let Some(asset_raw) = asset_opt else {
                    continue;
                };
                let asset_lower = asset_raw.to_ascii_lowercase();
                let slot_acc = acc
                    .entry((npc_key.clone(), kind))
                    .or_default()
                    .entry(app.suite_key.clone())
                    .or_insert_with(|| {
                        SuiteSlotAcc::new(app.suite_key.clone(), app.suite_name.clone())
                    });

                let spec = match &app.spec_result {
                    Ok(s) => s.clone(),
                    Err(reason) => {
                        slot_acc.partial_reasons.insert(reason.clone());
                        continue;
                    }
                };

                // 决定输出 {asset} 还是 {file}
                let own_patch = suite_asset_files
                    .get(&(app.suite_key.clone(), asset_lower.clone()))
                    .copied();
                // 高清大图立绘不列为候选
                if kind == LookKind::Portrait && own_patch.is_some_and(|p| p.width > 128) {
                    continue;
                }
                let exclusive = is_exclusive_asset(&app.suite_key, &asset_lower)
                    && !is_vanilla_asset(&asset_lower);

                let (texture, preview_file, preview_w, preview_h) = if exclusive {
                    let (pf, pw, ph) = own_patch
                        .and_then(|p| {
                            p.file_path
                                .as_ref()
                                .map(|fp| (fp.clone(), p.width, p.height))
                        })
                        .map(|(fp, w, h)| (Some(fp), w, h))
                        .unwrap_or((None, 0, 0));
                    (LookTexture::Asset(asset_raw.to_owned()), pf, pw, ph)
                } else if let Some(p) = own_patch {
                    let Some(fp) = p.file_path.as_deref() else {
                        continue;
                    };
                    let Some((tex, orig, w, h)) = resolve_file_to_look_texture(fp, &xnb_cache)
                    else {
                        continue;
                    };
                    if kind == LookKind::Portrait && w > 128 {
                        continue;
                    }
                    // 若该套件对此共享资产还叠了局部叠加，无法在 {file} 上保留，记为 partial
                    if suite_overlays.contains_key(&(app.suite_key.clone(), asset_lower.clone())) {
                        slot_acc
                            .partial_reasons
                            .insert(PartialReason::SharedOverlayDropped);
                    }
                    (tex, Some(orig), w, h)
                } else {
                    // 该套件的 Appearance 引用了它自己未提供文件的资产（例如引用基础模组或原版资产）：
                    // 若该资产全局仅无冲突存在则跳过不抢占，避免把别的包的贴图算到这个包名下
                    continue;
                };

                consumed_by_appearance.insert((
                    npc_key.clone(),
                    app.suite_key.clone(),
                    kind,
                    asset_lower.clone(),
                ));

                if !spec.is_festival_or_event {
                    slot_acc.has_normal_appearance = true;
                    slot_acc.min_normal_precedence =
                        slot_acc.min_normal_precedence.min(spec.precedence);
                }

                let seasons_to_emit: Vec<Option<String>> = match &spec.seasons {
                    None => vec![None],
                    Some(list) => list.iter().map(|s| Some((*s).to_owned())).collect(),
                };
                let cond_str = (!spec.gsq_clauses.is_empty()).then(|| spec.gsq_clauses.join(", "));
                for season_opt in seasons_to_emit {
                    let label = format_variant_label(&spec, season_opt.as_deref());
                    slot_acc.variants.push(CandidateVariant {
                        texture: texture.clone(),
                        preview_file: preview_file.clone(),
                        preview_w,
                        preview_h,
                        season: season_opt,
                        indoors: spec.indoors,
                        outdoors: spec.outdoors,
                        is_island_attire: spec.is_island_attire,
                        condition: cond_str.clone(),
                        label,
                        is_festival_or_event: spec.is_festival_or_event,
                        from_appearance: true,
                        precedence: spec.precedence,
                        cp_priority: spec.cp_priority,
                        load_order: app.load_order,
                        patch_order: app.patch_order,
                    });
                }
            }
        }
    }

    // 6B. 处理所有整张替换（Load / 非叠加 EditImage）补丁
    for ext in &extracts {
        for p in &ext.image_patches {
            if p.is_overlay {
                continue;
            }
            // 高清立绘大图（宽 > 128）需要高清框架，不列为候选
            if p.kind == LookKind::Portrait && p.width > 128 {
                continue;
            }

            let tail = match p.kind {
                LookKind::Portrait => &p.target_raw["portraits/".len()..],
                LookKind::Sprite => &p.target_raw["characters/".len()..],
            };
            let mut target_spec = VariantSpec::default();
            let (npc_key, is_base_target) = if let Some((k, is_base)) =
                match_visual_target_to_npc(tail, &base_aliases_desc, &mut target_spec)
            {
                (k, is_base)
            } else if let Some((k, ak)) = appearance_targets.get(&p.target_lower) {
                if *ak == p.kind {
                    (k.clone(), false)
                } else {
                    continue;
                }
            } else {
                continue;
            };
            if !active_npcs.contains_key(&npc_key) {
                continue;
            }

            // 已被同一套件的 d 类 Appearance 消费过的非基础目标资产不重复添加
            if consumed_by_appearance.contains(&(
                npc_key.clone(),
                p.suite_key.clone(),
                p.kind,
                p.target_lower.clone(),
            )) {
                continue;
            }

            let slot_acc = acc
                .entry((npc_key.clone(), p.kind))
                .or_default()
                .entry(p.suite_key.clone())
                .or_insert_with(|| SuiteSlotAcc::new(p.suite_key.clone(), p.suite_name.clone()));

            // 若该套件使用 EditImage 覆盖了其他套件在 Appearance 中声明的目标（如 Rasmodia 的 SCA_SVE_Nuke）
            if p.action == "EditImage"
                && appearance_targets.contains_key(&p.target_lower)
                && !consumed_by_appearance.contains(&(
                    npc_key.clone(),
                    p.suite_key.clone(),
                    p.kind,
                    p.target_lower.clone(),
                ))
            {
                slot_acc.overrides_other_appearance_asset = true;
            }

            let patch_spec = match &p.spec_result {
                Ok(s) => s,
                Err(reason) => {
                    slot_acc.partial_reasons.insert(reason.clone());
                    continue;
                }
            };

            let Some(fp) = p.file_path.as_deref() else {
                continue;
            };

            // 合并目标后缀约束（如 _Winter / _Beach）与 When 约束
            let mut merged = target_spec;
            if let Some(ref ps) = patch_spec.seasons {
                if !merged.intersect_seasons(ps) {
                    continue;
                }
            }
            merged.indoors &= patch_spec.indoors;
            merged.outdoors &= patch_spec.outdoors;
            if !merged.indoors && !merged.outdoors {
                continue;
            }
            merged.is_island_attire |= patch_spec.is_island_attire;
            merged.is_festival_or_event |= patch_spec.is_festival_or_event;
            for c in &patch_spec.gsq_clauses {
                merged.push_gsq(c.clone());
            }
            for l in &patch_spec.label_parts {
                merged.push_label(l);
            }
            merged.cp_priority = patch_spec.cp_priority;
            merged.patch_order = patch_spec.patch_order;

            // 判断是否可输出 {asset}（仅当该资产只有本套件提供，且不是原版共享资产，且无外层动态 When 分支差异）
            let has_own_overlay =
                suite_overlays.contains_key(&(p.suite_key.clone(), p.target_lower.clone()));
            let exclusive_for_overlay = has_own_overlay
                && is_exclusive_asset(&p.suite_key, &p.target_lower)
                && !is_vanilla_asset(&p.target_lower)
                && patch_spec.seasons.is_none()
                && patch_spec.gsq_clauses.is_empty();

            let (texture, preview_file, pw, ph) = if exclusive_for_overlay {
                (
                    LookTexture::Asset(p.target_raw.clone()),
                    Some(fp.to_path_buf()),
                    p.width,
                    p.height,
                )
            } else {
                let Some((tex, orig, w, h)) = resolve_file_to_look_texture(fp, &xnb_cache) else {
                    continue;
                };
                if p.kind == LookKind::Portrait && w > 128 {
                    continue;
                }
                if has_own_overlay {
                    slot_acc
                        .partial_reasons
                        .insert(PartialReason::SharedOverlayDropped);
                }
                (tex, Some(orig), w, h)
            };

            // 更新该套件的赢家推测信息（与 npc.rs 保持一致：EditImage > Load，基础图优先）
            let phase = if p.action == "EditImage" { 2u8 } else { 1u8 };
            if is_base_target {
                slot_acc.has_base_full = true;
            }
            if (is_base_target, phase, p.priority_num, p.load_order)
                >= (
                    slot_acc.has_base_full && slot_acc.best_action_phase > 0,
                    slot_acc.best_action_phase,
                    slot_acc.best_cp_priority,
                    slot_acc.best_load_order,
                )
            {
                slot_acc.best_action_phase = phase;
                slot_acc.best_cp_priority = p.priority_num;
                slot_acc.best_load_order = p.load_order;
            }

            let seasons_to_emit: Vec<Option<String>> = match &merged.seasons {
                None => vec![None],
                Some(list) => list.iter().map(|s| Some((*s).to_owned())).collect(),
            };
            let cond_str = (!merged.gsq_clauses.is_empty()).then(|| merged.gsq_clauses.join(", "));
            for season_opt in seasons_to_emit {
                let label = format_variant_label(&merged, season_opt.as_deref());
                slot_acc.variants.push(CandidateVariant {
                    texture: texture.clone(),
                    preview_file: preview_file.clone(),
                    preview_w: pw,
                    preview_h: ph,
                    season: season_opt,
                    indoors: merged.indoors,
                    outdoors: merged.outdoors,
                    is_island_attire: merged.is_island_attire,
                    condition: cond_str.clone(),
                    label,
                    is_festival_or_event: merged.is_festival_or_event,
                    from_appearance: false,
                    precedence: 0,
                    cp_priority: p.priority_num,
                    load_order: p.load_order,
                    patch_order: p.patch_order,
                });
            }
        }
    }

    // 7. 逐 NPC 汇总立绘与行走图候选、生成兜底变体、排序、计算 defaultOptionId 并产出 looks.json
    let mut report = BuildLooksReport {
        looks: LooksFile {
            version: 1,
            generated_at: now(),
            npcs: BTreeMap::new(),
        },
        ..Default::default()
    };

    for (npc_key, card) in &active_npcs {
        let hd_slot = hd_report
            .slots_by_npc_lower
            .remove(npc_key)
            .unwrap_or_default();
        let hd_real_count = hd_slot
            .options
            .iter()
            .filter(|o| o.source_kind != "vanilla")
            .count();
        let portraiture_managed = hd_report.framework.portraiture_enabled && hd_real_count > 0;
        for opt in &hd_slot.options {
            if let Some(prev) = hd_report
                .previews_by_npc_lower
                .remove(&(npc_key.clone(), opt.id.clone()))
            {
                report
                    .previews
                    .insert((card.id.clone(), "hd".into(), opt.id.clone()), prev);
            }
        }
        let mut built_slots: HashMap<LookKind, LooksSlot> = HashMap::new();

        for kind in [LookKind::Portrait, LookKind::Sprite] {
            let mut options_with_rank: Vec<(LookOption, WinnerRank, Option<NpcAvatarRef>)> =
                Vec::new();

            // 7A. 原版 NPC 额外提供 vanilla 候选
            if card.source == "vanilla" {
                if let Some(&xnb_stem) = vanilla_xnb_by_key.get(npc_key) {
                    if let Some((opt, prev)) =
                        build_vanilla_option(game_dir, xnb_stem, kind, &xnb_cache)
                    {
                        options_with_rank.push((opt, WinnerRank::vanilla(), prev));
                    }
                }
            }

            // 7B. 将各模组套件的累积变体收敛为合法 LookOption
            if let Some(suite_map) = acc.remove(&(npc_key.clone(), kind)) {
                for (_, mut s_acc) in suite_map {
                    if s_acc.variants.is_empty() {
                        continue;
                    }
                    // 仅包含节日/特殊事件贴图且不是来源模组的，不作为常驻外观选项（如 East Scarp 的 Jas_FlowerDance）
                    let is_source_mod =
                        card.source_suite_key.as_deref() == Some(s_acc.suite_key.as_str());
                    let has_non_festival = s_acc.variants.iter().any(|v| !v.is_festival_or_event);
                    if !has_non_festival && !is_source_mod {
                        continue;
                    }

                    // 同一条件组去重：保留优先级更高 / 加载更晚 / 补丁更靠后的那条
                    type VariantConditionKey = (Option<String>, bool, bool, bool, Option<String>);
                    let mut dedup_map: HashMap<VariantConditionKey, CandidateVariant> =
                        HashMap::new();
                    for v in s_acc.variants {
                        let ck = v.condition_key();
                        let replace = match dedup_map.get(&ck) {
                            None => true,
                            Some(prev) => {
                                (
                                    v.from_appearance,
                                    -v.precedence,
                                    v.cp_priority,
                                    v.load_order,
                                    v.patch_order,
                                ) >= (
                                    prev.from_appearance,
                                    -prev.precedence,
                                    prev.cp_priority,
                                    prev.load_order,
                                    prev.patch_order,
                                )
                            }
                        };
                        if replace {
                            dedup_map.insert(ck, v);
                        }
                    }
                    let mut vars: Vec<CandidateVariant> = dedup_map.into_values().collect();

                    // 按具体度降序排序（从具体到一般）；同具体度按 Appearance Precedence 升序
                    vars.sort_by(|a, b| {
                        b.specificity_score()
                            .cmp(&a.specificity_score())
                            .then_with(|| a.precedence.cmp(&b.precedence))
                            .then_with(|| a.label.cmp(&b.label))
                    });

                    // 校验末尾无条件兜底变体：若不存在，则用本套自己的常服/春季图补齐兜底，绝不回落到别的包
                    let has_uncond = vars.iter().any(CandidateVariant::is_unconditional);
                    if !has_uncond {
                        // 如果该套件连四季全覆盖都没有（例如仅提供 _Winter），诚实标记 partial 并说明
                        let covered_seasons: HashSet<&str> = vars
                            .iter()
                            .filter(|v| !v.is_island_attire && !v.is_festival_or_event)
                            .filter_map(|v| v.season.as_deref())
                            .collect();
                        if covered_seasons.len() < 4 {
                            s_acc
                                .partial_reasons
                                .insert(PartialReason::SeasonalOnlyFallback);
                        }
                        if let Some(fallback_src) = pick_own_fallback_variant(&vars) {
                            let mut fb = fallback_src.clone();
                            fb.season = None;
                            fb.indoors = true;
                            fb.outdoors = true;
                            fb.is_island_attire = false;
                            fb.condition = None;
                            fb.label = "默认".into();
                            vars.push(fb);
                        }
                    } else {
                        // 确保无条件兜底项一定处于末尾
                        if let Some(pos) = vars.iter().position(CandidateVariant::is_unconditional)
                        {
                            let fb = vars.remove(pos);
                            vars.push(fb);
                        }
                    }

                    // 为该 Option 选择一张最佳缩略图（优先兜底常服或春季图）
                    let preview_ref = build_option_preview(
                        mods_root,
                        &s_acc.suite_key,
                        &s_acc.suite_name,
                        kind,
                        &vars,
                    );

                    let partial = !s_acc.partial_reasons.is_empty();
                    let notes: Vec<String> = s_acc
                        .partial_reasons
                        .iter()
                        .map(PartialReason::player_note)
                        .collect();
                    for r in &s_acc.partial_reasons {
                        *report
                            .partial_reason_counts
                            .entry(r.category_key())
                            .or_insert(0) += 1;
                    }

                    let look_variants: Vec<LookVariant> = vars
                        .into_iter()
                        .map(CandidateVariant::into_look_variant)
                        .collect();

                    let rank = WinnerRank {
                        is_mod: true,
                        // 在 1.6 中，d 类 Appearance 优先级高于基础替换；但若另一个包显式覆盖了该 Appearance 资产则该包胜出
                        appearance_tier: if s_acc.overrides_other_appearance_asset {
                            3
                        } else if s_acc.has_normal_appearance {
                            2
                        } else {
                            1
                        },
                        neg_precedence: if s_acc.has_normal_appearance {
                            -s_acc.min_normal_precedence
                        } else {
                            0
                        },
                        has_base_full: s_acc.has_base_full,
                        action_phase: s_acc.best_action_phase,
                        cp_priority: s_acc.best_cp_priority,
                        load_order: s_acc.best_load_order,
                    };

                    options_with_rank.push((
                        LookOption {
                            id: s_acc.suite_key,
                            name: s_acc.suite_name,
                            partial,
                            notes,
                            variants: look_variants,
                        },
                        rank,
                        preview_ref,
                    ));
                }
            }

            // 推断当前生效那套（defaultOptionId）
            let npc_rs_winner = npc_cache.details.get(npc_key).and_then(|gs| {
                let g_kind = match kind {
                    LookKind::Portrait => "portrait",
                    LookKind::Sprite => "appearance",
                };
                gs.iter()
                    .find(|g| g.kind == g_kind)
                    .and_then(|g| g.effective_suite_key.as_deref())
            });

            let default_option_id = pick_default_option_id(&options_with_rank, npc_rs_winner);

            // 选项排序：当前默认生效项排最前，其次其他模组按名称排序，原版放末尾（除非原版就是默认）
            options_with_rank.sort_by(|(a, _, _), (b, _, _)| {
                let a_def = a.id == default_option_id;
                let b_def = b.id == default_option_id;
                let a_van = a.id == "vanilla";
                let b_van = b.id == "vanilla";
                (!a_def, a_van, &a.name, &a.id).cmp(&(!b_def, b_van, &b.name, &b.id))
            });

            let mut options = Vec::with_capacity(options_with_rank.len());
            for (opt, _, prev) in options_with_rank {
                if let Some(p) = prev {
                    report
                        .previews
                        .insert((card.id.clone(), kind.key().into(), opt.id.clone()), p);
                }
                options.push(opt);
            }

            built_slots.insert(
                kind,
                LooksSlot {
                    default_option_id,
                    options,
                },
            );
        }

        let portrait = built_slots.remove(&LookKind::Portrait).unwrap_or_default();
        let sprite = built_slots.remove(&LookKind::Sprite).unwrap_or_default();
        let can_switch_portrait = portrait.options.len() >= 2;
        let can_switch_sprite = sprite.options.len() >= 2;
        let can_switch_hd = hd_real_count >= 1;

        if can_switch_portrait {
            report.portrait_switchable_count += 1;
        }
        if can_switch_sprite {
            report.sprite_switchable_count += 1;
        }
        if can_switch_portrait || can_switch_sprite || can_switch_hd {
            report.switchable_total_count += 1;
            report.looks.npcs.insert(
                card.id.clone(),
                LooksNpcEntry {
                    display_name: card.display_name.clone(),
                    portraiture_managed,
                    portrait,
                    sprite,
                    hd: hd_slot,
                },
            );
        } else if !hd_slot.warnings.is_empty() {
            report.hd_warnings_only.insert(
                npc_key.clone(),
                (card.id.clone(), card.display_name.clone(), hd_slot.warnings),
            );
        }
    }

    report
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct WinnerRank {
    is_mod: bool,
    appearance_tier: u8,
    neg_precedence: i32,
    has_base_full: bool,
    action_phase: u8,
    cp_priority: i32,
    load_order: usize,
}

impl WinnerRank {
    fn vanilla() -> Self {
        Self {
            is_mod: false,
            appearance_tier: 0,
            neg_precedence: i32::MIN,
            has_base_full: false,
            action_phase: 0,
            cp_priority: i32::MIN,
            load_order: 0,
        }
    }
}

fn pick_default_option_id(
    options: &[(LookOption, WinnerRank, Option<NpcAvatarRef>)],
    npc_rs_winner: Option<&str>,
) -> String {
    // 若存在 d 类 Appearance（如 RSV Seasonal Outfits / SCC SVE）或覆盖 Appearance 的包（如 Rasmodia），
    // 以真实 1.6 生效顺序为准；否则优先沿用 npc.rs 推断的当前生效套件。
    let has_appearance_contest = options.iter().any(|(_, r, _)| r.appearance_tier >= 2);
    if !has_appearance_contest {
        if let Some(w) = npc_rs_winner {
            if options.iter().any(|(o, _, _)| o.id == w) {
                return w.to_owned();
            }
        }
    }
    options
        .iter()
        .max_by_key(|(_, r, _)| *r)
        .map(|(o, _, _)| o.id.clone())
        .unwrap_or_default()
}

/// 当某个 Option 没有显式无条件基础图时，从其自身变体中挑选最合适的常服作为兜底
fn pick_own_fallback_variant(vars: &[CandidateVariant]) -> Option<&CandidateVariant> {
    vars.iter()
        .find(|v| {
            !v.is_island_attire
                && !v.is_festival_or_event
                && v.season.as_deref() == Some("Spring")
                && v.condition.is_none()
                && v.indoors
                && v.outdoors
        })
        .or_else(|| {
            vars.iter().find(|v| {
                !v.is_island_attire
                    && !v.is_festival_or_event
                    && v.season.as_deref() == Some("Spring")
                    && v.condition.is_none()
            })
        })
        .or_else(|| {
            vars.iter()
                .find(|v| !v.is_island_attire && !v.is_festival_or_event && v.condition.is_none())
        })
        .or_else(|| {
            vars.iter()
                .find(|v| !v.is_island_attire && !v.is_festival_or_event)
        })
        .or_else(|| vars.last())
}

fn build_option_preview(
    mods_root: &Path,
    suite_key: &str,
    suite_name: &str,
    kind: LookKind,
    vars: &[CandidateVariant],
) -> Option<NpcAvatarRef> {
    // 优先使用末尾兜底变体（常服）的原始贴图作为缩略图
    let picked = vars
        .iter()
        .rev()
        .find(|v| v.preview_file.is_some())
        .or_else(|| vars.iter().find(|v| v.preview_file.is_some()))?;
    let fp = picked.preview_file.as_deref()?;
    let rel_asset = fp
        .strip_prefix(mods_root)
        .ok()
        .map(|r| txt(r).replace('\\', "/"));
    let is_portrait_sheet =
        kind == LookKind::Portrait && picked.preview_w >= 128 && picked.preview_h >= 64;
    let is_pixel_art = picked.preview_w > 0 && picked.preview_w <= 512 && picked.preview_h <= 1024;
    rel_asset.map(|asset_id| NpcAvatarRef {
        source: "mod".into(),
        suite_key: Some(suite_key.to_owned()),
        suite_name: Some(suite_name.to_owned()),
        asset_id: Some(asset_id),
        data_url: None,
        width: picked.preview_w,
        height: picked.preview_h,
        is_portrait_sheet,
        is_pixel_art,
    })
}

/// 将某 NPC 的立绘和行走图 options 按 `id` 合并成套列表 `sets`
pub fn build_npc_sets(entry: &LooksNpcEntry) -> Vec<NpcLookSetSummary> {
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, NpcLookSetSummary> = HashMap::new();

    for opt in &entry.portrait.options {
        if !map.contains_key(&opt.id) {
            order.push(opt.id.clone());
        }
        let item = map
            .entry(opt.id.clone())
            .or_insert_with(|| NpcLookSetSummary {
                id: opt.id.clone(),
                name: opt.name.clone(),
                has_portrait: false,
                has_sprite: false,
            });
        item.has_portrait = true;
    }
    for opt in &entry.sprite.options {
        if !map.contains_key(&opt.id) {
            order.push(opt.id.clone());
        }
        let item = map
            .entry(opt.id.clone())
            .or_insert_with(|| NpcLookSetSummary {
                id: opt.id.clone(),
                name: opt.name.clone(),
                has_portrait: false,
                has_sprite: false,
            });
        item.has_sprite = true;
    }

    let mut sets: Vec<NpcLookSetSummary> =
        order.into_iter().filter_map(|id| map.remove(&id)).collect();
    // 兼有立绘与行走图的完整套排前，原版排末尾（除非是唯一套）
    sets.sort_by(|a, b| {
        let a_both = a.has_portrait && a.has_sprite;
        let b_both = b.has_portrait && b.has_sprite;
        let a_van = a.id == "vanilla";
        let b_van = b.id == "vanilla";
        (a_van, !a_both, &a.name, &a.id).cmp(&(b_van, !b_both, &b.name, &b.id))
    });
    sets
}

// ─────────────────────── 原子读写与 choices.json 清理 ───────────────────────

/// 原子写入 `looks.json`；若既有文件有效且 `version` 与 `npcs` 完全未变，则跳过写盘（返回 `false`）。
pub fn write_looks_if_changed(looks_path: &Path, next: &LooksFile) -> AppResult<bool> {
    let lp = long_path(looks_path);
    if lp.is_file() {
        if let Ok(bytes) = fs::read(&lp) {
            if let Ok(existing) = serde_json::from_slice::<LooksFile>(&bytes) {
                if existing.version == next.version && existing.npcs == next.npcs {
                    return Ok(false);
                }
            }
        }
    }
    if let Some(parent) = lp.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(next)?;
    visual::atomic(looks_path, &bytes)?;
    Ok(true)
}

/// 清理 `choices.json` 中已不存在的 NPC 或选项 ID，回退为默认并原子写回。
pub fn clean_choices_file(
    choices_path: &Path,
    looks: &LooksFile,
) -> AppResult<Vec<NpcLookCleanedChoice>> {
    let lp = long_path(choices_path);
    if !lp.is_file() {
        return Ok(Vec::new());
    }
    let raw = match fs::read(&lp) {
        Ok(b) => b,
        Err(_) => return Ok(Vec::new()),
    };
    let mut choices: ChoicesFile = match serde_json::from_slice(&raw) {
        Ok(c) => c,
        Err(_) => {
            // 读到半写/损坏状态时保留原文件，不崩也不盲目覆盖
            return Ok(Vec::new());
        }
    };

    let mut cleaned = Vec::new();
    let mut changed = false;
    let mut to_remove = Vec::new();

    for (npc_id, entry) in &mut choices.npcs {
        let Some(npc_looks) = looks.npcs.get(npc_id) else {
            if let Some(opt_id) = entry.portrait.take() {
                cleaned.push(NpcLookCleanedChoice {
                    npc_id: npc_id.clone(),
                    display_name: npc_id.clone(),
                    kind: "portrait".into(),
                    removed_option_id: opt_id,
                    reason: "该角色当前已无可切换的外观方案，已回退默认".into(),
                });
                changed = true;
            }
            if let Some(opt_id) = entry.sprite.take() {
                cleaned.push(NpcLookCleanedChoice {
                    npc_id: npc_id.clone(),
                    display_name: npc_id.clone(),
                    kind: "sprite".into(),
                    removed_option_id: opt_id,
                    reason: "该角色当前已无可切换的外观方案，已回退默认".into(),
                });
                changed = true;
            }
            if let Some(opt_id) = entry.hd.take() {
                cleaned.push(NpcLookCleanedChoice {
                    npc_id: npc_id.clone(),
                    display_name: npc_id.clone(),
                    kind: "hd".into(),
                    removed_option_id: opt_id,
                    reason: "该角色当前已无可用的高清立绘方案，已回退跟随 Portraiture".into(),
                });
                changed = true;
            }
            to_remove.push(npc_id.clone());
            continue;
        };

        if let Some(opt_id) = entry.portrait.as_ref() {
            if !npc_looks.portrait.options.iter().any(|o| &o.id == opt_id) {
                cleaned.push(NpcLookCleanedChoice {
                    npc_id: npc_id.clone(),
                    display_name: npc_looks.display_name.clone(),
                    kind: "portrait".into(),
                    removed_option_id: opt_id.clone(),
                    reason: "所选立绘模组已停用、卸载或配置关闭，已回退默认".into(),
                });
                entry.portrait = None;
                changed = true;
            }
        }
        if let Some(opt_id) = entry.sprite.as_ref() {
            if !npc_looks.sprite.options.iter().any(|o| &o.id == opt_id) {
                cleaned.push(NpcLookCleanedChoice {
                    npc_id: npc_id.clone(),
                    display_name: npc_looks.display_name.clone(),
                    kind: "sprite".into(),
                    removed_option_id: opt_id.clone(),
                    reason: "所选行走图模组已停用、卸载或配置关闭，已回退默认".into(),
                });
                entry.sprite = None;
                changed = true;
            }
        }
        if let Some(opt_id) = entry.hd.as_ref() {
            let hd_invalid = if !npc_looks.hd.options.is_empty() {
                !npc_looks.hd.options.iter().any(|o| &o.id == opt_id)
            } else {
                !npc_looks.portraiture_managed
            };
            if hd_invalid {
                cleaned.push(NpcLookCleanedChoice {
                    npc_id: npc_id.clone(),
                    display_name: npc_looks.display_name.clone(),
                    kind: "hd".into(),
                    removed_option_id: opt_id.clone(),
                    reason: "所选高清立绘文件夹或 Portraiture 已移除或停用，已回退跟随 Portraiture"
                        .into(),
                });
                entry.hd = None;
                changed = true;
            }
        }
        if entry.is_all_default() {
            to_remove.push(npc_id.clone());
            changed = true;
        }
    }

    for k in to_remove {
        choices.npcs.remove(&k);
    }

    if changed {
        choices.version = 1;
        let bytes = serde_json::to_vec_pretty(&choices)?;
        visual::atomic(choices_path, &bytes)?;
    }
    Ok(cleaned)
}

/// 外观候选缓存的键：游戏目录 + 是否写 cache/（内置模组装没装、装在哪）
fn look_memo_key(game_dir: &Path, cache_dir: Option<&Path>) -> String {
    format!(
        "{}|{}",
        game_dir.display(),
        cache_dir
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    )
}

// ─────────────────────── 整套换高清立绘联动纯逻辑（与 C# LookCycleHelper 对齐） ───────────────────────

/// 规范化高清立绘选项 ID：去首尾空白，空串转 `None`，`"vanilla"` 不区分大小写统一为小写 `"vanilla"`。
pub(crate) fn normalize_hd_option_id(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|s| !s.is_empty()).map(|s| {
        if s.eq_ignore_ascii_case("vanilla") {
            "vanilla".to_owned()
        } else {
            s.to_owned()
        }
    })
}

/// 整套切换（`kind == "both"`）时高清立绘（`hd` 槽位）的联动计算结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkedSetHdDecision {
    /// 切换后应写入的 `hd` 值（`None` = 跟随 Portraiture，`Some("vanilla")` = 不用高清，`Some(id)` = 指定高清文件夹）
    pub next_hd: Option<String>,
    /// 本次是否实际写入或变更了 `hd` 槽位（为 `true` 时需同步离线镜像到 `Portraiture/config.json`）
    pub applied_hd: bool,
    /// 是否由后端自动从非 `"vanilla"`（`None` 跟随 Portraiture 或某套高清）改成了 `"vanilla"`（不用高清）
    pub hd_auto_disabled: bool,
    /// 切换前规范化的 `hd` 值（供前端在 `hd_auto_disabled == true` 时一键「改回高清」）
    pub previous_hd_id: Option<String>,
}

/// 按游戏内 F6（`smapi-mod/NpcLook/Core/LookCycleHelper.cs` 的 `CycleLinkedSet`）规则计算整套切换时的高清立绘联动结果：
/// - 若该角色无任何可用高清文件夹（`hd.options` 除去 `"vanilla"` 为空）：保持当前 `hd` 不动；
/// - 若该角色有可用高清文件夹：
///   - 目标为默认（`target_set_id == None`）：`hd` 回归 `None`（跟随 Portraiture）；
///   - 目标为某套（`target_set_id == Some(set_id)`）：
///     1. 同套件恰好有 1 个可用高清文件夹（`suite_key == Some(set_id)`，无论是否有普通立绘）：联动切换到该高清文件夹；
///     2. 否则若该套含普通立绘（`has_portrait == true`）：自动将 `hd` 设为 `"vanilla"`（不用高清），避免高清遮挡普通立绘；
///        若切换前 `hd` 不是 `"vanilla"`，标记 `hd_auto_disabled = true`；
///     3. 否则（仅含行走图、`has_portrait == false`）：`hd` 回归 `None`（立绘与高清均跟随默认）。
pub(crate) fn compute_linked_set_hd(
    entry: &LooksNpcEntry,
    target_set_id: Option<&str>,
    has_portrait: bool,
    current_hd: Option<&str>,
) -> LinkedSetHdDecision {
    let previous_hd_id = normalize_hd_option_id(current_hd);
    let real_hd_opts: Vec<&HdLookOption> = entry
        .hd
        .options
        .iter()
        .filter(|o| o.source_kind != "vanilla" && !o.id.eq_ignore_ascii_case("vanilla"))
        .collect();

    if real_hd_opts.is_empty() {
        return LinkedSetHdDecision {
            next_hd: previous_hd_id.clone(),
            applied_hd: false,
            hd_auto_disabled: false,
            previous_hd_id,
        };
    }

    let Some(set_id) = target_set_id else {
        let applied_hd = previous_hd_id.is_some();
        return LinkedSetHdDecision {
            next_hd: None,
            applied_hd,
            hd_auto_disabled: false,
            previous_hd_id,
        };
    };

    let same_suite_hds: Vec<&HdLookOption> = real_hd_opts
        .into_iter()
        .filter(|o| o.suite_key.as_deref() == Some(set_id))
        .collect();

    if same_suite_hds.len() == 1 {
        return LinkedSetHdDecision {
            next_hd: Some(same_suite_hds[0].id.clone()),
            applied_hd: true,
            hd_auto_disabled: false,
            previous_hd_id,
        };
    }

    if has_portrait {
        let hd_auto_disabled = previous_hd_id.as_deref() != Some("vanilla");
        return LinkedSetHdDecision {
            next_hd: Some("vanilla".to_owned()),
            applied_hd: true,
            hd_auto_disabled,
            previous_hd_id,
        };
    }

    let applied_hd = previous_hd_id.is_some();
    LinkedSetHdDecision {
        next_hd: None,
        applied_hd,
        hd_auto_disabled: false,
        previous_hd_id,
    }
}

// ─────────────────────── 内置模组定位、事务安装/更新/停用与 IPC 入口 ───────────────────────

pub(crate) struct BuiltinInstallInfo {
    pub(crate) dir: PathBuf,
    pub(crate) rel_path: String,
    pub(crate) enabled: bool,
    pub(crate) installed_version: String,
    pub(crate) comp: Option<ModComponent>,
}

impl Engine {
    /// 定位已安装的内置外观/存档保护模组目录（严格按 UniqueID 匹配 `SdvModManager.NpcLook`，
    /// 兼容用户移动分类后的路径以及 `.` 停用态；存在多副本时优先选实际启用且未随父级停用的副本）
    pub(crate) fn find_builtin_mod(&mut self) -> AppResult<Option<BuiltinInstallInfo>> {
        if !self.mods().is_dir() {
            return Ok(None);
        }
        let mods_root = self.mods().to_owned();
        let mut candidates: Vec<(ModComponent, PathBuf)> = self
            .lib()?
            .suites
            .iter()
            .flat_map(|s| &s.components)
            .filter(|c| c.unique_id.trim().eq_ignore_ascii_case(BUILTIN_MOD_UID))
            .filter_map(|c| {
                let dir = checked_existing(&mods_root, &c.rel_path).ok()?;
                long_path(&dir).is_dir().then(|| (c.clone(), dir))
            })
            .collect();
        // 多副本时优先用实际启用（enabled && !parent_disabled）的副本，其次非父级停用副本，最后按相对路径稳定排序
        candidates.sort_by(|(a, _), (b, _)| {
            let eff_a = a.enabled && !a.parent_disabled;
            let eff_b = b.enabled && !b.parent_disabled;
            eff_b
                .cmp(&eff_a)
                .then_with(|| a.parent_disabled.cmp(&b.parent_disabled))
                .then_with(|| {
                    a.rel_path
                        .to_ascii_lowercase()
                        .cmp(&b.rel_path.to_ascii_lowercase())
                })
        });
        if let Some((c, dir)) = candidates.into_iter().next() {
            let eff_enabled = c.enabled && !c.parent_disabled;
            return Ok(Some(BuiltinInstallInfo {
                dir,
                rel_path: c.rel_path.clone(),
                enabled: eff_enabled,
                installed_version: c.installed_version.clone(),
                comp: Some(c),
            }));
        }
        // 兜底检查默认安装位置（严格校验 UniqueID 为 SdvModManager.NpcLook，不被其他内置组件劫持）
        for (name, enabled) in [
            (BUILTIN_MOD_DIR_NAME, true),
            (&format!(".{BUILTIN_MOD_DIR_NAME}"), false),
        ] {
            let Ok(dir) = checked(self.mods(), name) else {
                continue;
            };
            let manifest = dir.join("manifest.json");
            if manifest.is_file() {
                if let Ok(m) = scanner::manifest(&manifest) {
                    if m.unique_id.trim().eq_ignore_ascii_case(BUILTIN_MOD_UID) {
                        return Ok(Some(BuiltinInstallInfo {
                            dir,
                            rel_path: name.to_owned(),
                            enabled,
                            installed_version: m.installed_version,
                            comp: None,
                        }));
                    }
                }
            }
        }
        Ok(None)
    }

    /// 安全读取 `choices.json`；遇到损坏或半写状态时保留上一次成功读到的内容，不崩溃
    fn read_choices_resilient(&mut self, dir: &Path) -> ChoicesFile {
        let path = dir.join("choices.json");
        let lp = long_path(&path);
        if !lp.is_file() {
            let empty = ChoicesFile {
                version: 1,
                npcs: BTreeMap::new(),
            };
            self.last_good_choices = Some(empty.clone());
            return empty;
        }
        match fs::read(&lp)
            .ok()
            .and_then(|b| serde_json::from_slice::<ChoicesFile>(&b).ok())
        {
            Some(c) => {
                self.last_good_choices = Some(c.clone());
                c
            }
            None => self.last_good_choices.clone().unwrap_or(ChoicesFile {
                version: 1,
                npcs: BTreeMap::new(),
            }),
        }
    }

    /// 安全读取磁盘上的 `looks.json`；遇到损坏或半写状态时保留上一次成功读到的内容
    fn read_looks_resilient(&mut self, dir: &Path) -> Option<LooksFile> {
        let path = dir.join("looks.json");
        let lp = long_path(&path);
        if !lp.is_file() {
            return None;
        }
        match fs::read(&lp)
            .ok()
            .and_then(|b| serde_json::from_slice::<LooksFile>(&b).ok())
        {
            Some(l) => {
                self.last_good_looks = Some(l.clone());
                Some(l)
            }
            None => self.last_good_looks.clone(),
        }
    }

    /// 若内置模组已安装，则重新生成 `looks.json`（原子写，内容未变不写）并清理失效 `choices.json`。
    /// 供 `scan_mods`、`toggle_mods`、`apply_staging`、`uninstall_suites`、`rollback_job`、`save_mod_config` 等自动调用。
    pub(crate) fn sync_npc_looks_if_installed(&mut self) -> AppResult<Vec<NpcLookCleanedChoice>> {
        let Some(info) = self.find_builtin_mod()? else {
            return Ok(Vec::new());
        };
        let (npc_cache, _) = self.ensure_npc_cache()?;
        let suites = self.lib()?.suites.clone();
        let game_dir = PathBuf::from(&self.cfg.public.game_dir);
        let mods_root = self.mods().to_owned();
        let cache_dir = info.dir.join("cache");

        // 同步总是重算（配置文件改了也走这里），算完顺手给查询类命令复用
        let built =
            build_looks_report(&game_dir, &mods_root, &suites, &npc_cache, Some(&cache_dir));
        self.npc_look_memo = Some((
            look_memo_key(&game_dir, Some(&cache_dir)),
            Arc::new(built.clone()),
        ));
        let looks_path = info.dir.join("looks.json");
        let _wrote = write_looks_if_changed(&looks_path, &built.looks)?;
        // 回读最新落盘（保留未变时的原 generatedAt）
        let effective_looks = self
            .read_looks_resilient(&info.dir)
            .unwrap_or(built.looks.clone());

        let choices_path = info.dir.join("choices.json");
        let prev_choices_bytes = fs::read(long_path(&choices_path)).ok();
        // 二分排查期间模组是被临时停掉的，选择先留着（内置模组遇到找不到的方案会安全回退默认），
        // 等排查收尾恢复启用状态后再清理。
        let cleaned = if self.bisect_in_progress() {
            Vec::new()
        } else {
            clean_choices_file(&choices_path, &effective_looks)?
        };
        // 刷新内存缓存
        let latest_choices = self.read_choices_resilient(&info.dir);
        if !self.bisect_in_progress() && cleaned.iter().any(|c| c.kind == "hd") {
            let _ = self.mirror_hd_choices_to_portraiture_offline(
                &info.dir,
                &latest_choices,
                Some(&effective_looks),
                portraiture_hd::OfflineMirrorTxMode::AttachOrSilent {
                    attach_job_id: None,
                    prev_choices_bytes,
                },
            );
        }
        self.last_npc_look_cleaned = cleaned.clone();

        if !cleaned.is_empty() || _wrote {
            self.emit(
                "npc_looks_updated",
                "",
                built.switchable_total_count,
                built.switchable_total_count,
                if cleaned.is_empty() {
                    "已更新角色换装列表"
                } else {
                    "已更新角色换装列表，有些失效的选择回到了默认"
                },
                Some(json!({
                    "generated_at": effective_looks.generated_at,
                    "switchable_npc_count": built.switchable_total_count,
                    "cleaned_choices": cleaned,
                })),
            );
        }
        Ok(cleaned)
    }

    /// 供查询类命令使用：内置模组已装时直接复用/同步 `looks.json`，未装时在内存中只读计算
    fn compute_looks_and_choices(
        &mut self,
    ) -> AppResult<(Option<BuiltinInstallInfo>, BuildLooksReport, ChoicesFile)> {
        let info = self.find_builtin_mod()?;
        let (npc_cache, _) = self.ensure_npc_cache()?;
        let suites = self.lib()?.suites.clone();
        let game_dir = PathBuf::from(&self.cfg.public.game_dir);
        let mods_root = self.mods().to_owned();
        let cache_dir = info.as_ref().map(|i| i.dir.join("cache"));
        let key = look_memo_key(&game_dir, cache_dir.as_deref());
        let mut built = match &self.npc_look_memo {
            Some((k, b)) if *k == key => (**b).clone(),
            _ => {
                let b = build_looks_report(
                    &game_dir,
                    &mods_root,
                    &suites,
                    &npc_cache,
                    cache_dir.as_deref(),
                );
                self.npc_look_memo = Some((key, Arc::new(b.clone())));
                b
            }
        };
        let choices = if let Some(ref bi) = info {
            if let Some(existing) = self.read_looks_resilient(&bi.dir) {
                if existing.version == built.looks.version && existing.npcs == built.looks.npcs {
                    built.looks.generated_at = existing.generated_at;
                }
            }
            self.read_choices_resilient(&bi.dir)
        } else {
            ChoicesFile {
                version: 1,
                npcs: BTreeMap::new(),
            }
        };
        Ok((info, built, choices))
    }

    /// 内部工具：通过现有 `execute_install` 事务安装或更新内置模组（更新时保留 `config.json`、`choices.json` 和 `cache/`）
    fn install_or_update_builtin_files(&mut self, target_rel: &str) -> AppResult<String> {
        self.guard()?;
        let start = Instant::now();
        let job = id();
        let dst = checked_existing(self.mods(), target_rel)?;
        let backup_dir = checked(&self.root, &format!("backups/{job}"))?;
        fs::create_dir(&backup_dir)?;
        let tmp = LongTempDir::new_in(".sdv-mm-", self.mods())?;
        let staged = tmp.path().join("new0");
        fs::create_dir_all(&staged)?;

        // 写入打包的 manifest.json 和 SdvModManager.NpcLook.dll
        fs::write(staged.join("manifest.json"), BUNDLED_MANIFEST)?;
        fs::write(staged.join(BUILTIN_DLL_NAME), BUNDLED_DLL)?;
        verify_builtin_dll(&staged.join(BUILTIN_DLL_NAME))?;

        let mut moves = Vec::new();
        let mut u = Undo {
            install_root: Some(self.mods().to_owned()),
            ..Default::default()
        };

        let saved_backup = if long_path(&dst).is_dir() {
            // 备份旧目录供后悔药完整撤销
            let zip = backup_dir.join("0.zip");
            staging::zip_tree(&dst, &zip)?;
            // 保留 config.json、choices.json、托管高清 preset 表、save-guard.json 与 cache/
            for keep_file in [
                "config.json",
                "choices.json",
                portraiture_hd::MANAGED_HD_PRESETS_FILE,
                save_guard::SAVE_GUARD_FILE_NAME,
            ] {
                let src_f = dst.join(keep_file);
                if long_path(&src_f).is_file() {
                    fs::copy(long_path(&src_f), staged.join(keep_file))?;
                }
            }
            let src_cache = dst.join("cache");
            if long_path(&src_cache).is_dir() {
                staging::copy_tree(&src_cache, &staged.join("cache"))?;
            }
            moves.push((dst.clone(), tmp.path().join("old0")));
            Some(zip)
        } else {
            None
        };

        moves.push((staged.clone(), dst));
        u.track_install(target_rel.to_owned(), saved_backup)?;
        u.installed_ids.insert(
            target_rel.to_owned(),
            (BUILTIN_MOD_UID.to_owned(), bundled_version()),
        );

        self.execute_install(&moves, Some(tmp), &u.install.clone(), || {
            verify_builtin_dll(&checked_existing(
                self.mods(),
                &format!("{target_rel}/{BUILTIN_DLL_NAME}"),
            )?)?;
            self.record(&job, "install", 1, start, Some(&u))
        })?;
        self.invalidate_library();
        Ok(job)
    }

    // ─────────────────────── 7 个 IPC 命令实现 ───────────────────────

    /// 1. `get_npc_look_status`：查询内置外观选择模组安装/启用/版本及 looks.json 状态
    pub fn get_npc_look_status(&mut self) -> AppResult<NpcLookStatus> {
        let bundled = bundled_version();
        let (info, built, choices) = self.compute_looks_and_choices()?;
        let customized_npc_count = choices
            .npcs
            .values()
            .filter(|c| !c.is_all_default())
            .count() as u64;

        let Some(bi) = info else {
            return Ok(NpcLookStatus {
                installed: false,
                enabled: false,
                installed_version: None,
                bundled_version: bundled,
                update_available: false,
                rel_path: None,
                looks_generated_at: None,
                looks_exists: false,
                switchable_npc_count: built.switchable_total_count as u64,
                customized_npc_count: 0,
                cleaned_choices: self.last_npc_look_cleaned.clone(),
            });
        };

        let looks_file = self.read_looks_resilient(&bi.dir);
        let update_available = deps::newer(&bundled, &bi.installed_version);
        Ok(NpcLookStatus {
            installed: true,
            enabled: bi.enabled,
            installed_version: Some(bi.installed_version),
            bundled_version: bundled,
            update_available,
            rel_path: Some(bi.rel_path),
            looks_generated_at: looks_file.as_ref().map(|l| l.generated_at.clone()),
            looks_exists: looks_file.is_some(),
            switchable_npc_count: built.switchable_total_count as u64,
            customized_npc_count,
            cleaned_choices: self.last_npc_look_cleaned.clone(),
        })
    }

    /// 2. `install_npc_look_mod`：安装、启用、更新或修复内置模组。同版本补 DLL 不重建用户配置。
    pub fn install_npc_look_mod(&mut self) -> AppResult<NpcLookModActionResult> {
        self.guard()?;
        self.invalidate_library();
        let bundled = bundled_version();
        let existing = self.find_builtin_mod()?;

        let (job_id, action, message) = match existing {
            None => {
                let job = self.install_or_update_builtin_files(BUILTIN_MOD_DIR_NAME)?;
                (
                    Some(job),
                    "installed".to_owned(),
                    format!("已安装内置模组「模组管家·换装与存档保护」v{bundled}"),
                )
            }
            Some(bi) => {
                let needs_update = deps::newer(&bundled, &bi.installed_version);
                let enable_pair = || -> AppResult<RenamedPathPair> {
                    let pair = if let Some(c) = &bi.comp {
                        if c.parent_disabled {
                            let parent = Path::new(&bi.rel_path)
                                .parent()
                                .unwrap_or(Path::new(&bi.rel_path));
                            return Err(AppError::invalid(format!("内置模组的外层文件夹「{}」被停用了，请先启用外层文件夹，或将内置模组移到 Mods 根目录。", parent.display())));
                        }
                        ops::toggle_path(c, true)?
                    } else {
                        RenamedPathPair {
                            from: bi.rel_path.clone(),
                            to: BUILTIN_MOD_DIR_NAME.into(),
                        }
                    };
                    if pair.from == pair.to {
                        return Err(AppError::invalid(
                            "内置模组路径未变化，请检查目录的启用状态。",
                        ));
                    }
                    Ok(pair)
                };
                if !needs_update && !builtin_dll_present(&bi.dir) {
                    let enable = (!bi.enabled).then(enable_pair).transpose()?;
                    self.check_pending_moves(&[&bi.dir])?;
                    repair_builtin_dll(&bi, &bundled)?;
                    self.invalidate_library();
                    if let Some(pair) = enable {
                        let job = self.perform(&[pair], false, "toggle", None)?;
                        (
                            job,
                            "repaired_and_enabled".to_owned(),
                            "已补回并校验内置模组 DLL，已启用，玩家配置保持不变。".to_owned(),
                        )
                    } else {
                        (
                            None,
                            "repaired".to_owned(),
                            "已补回并校验内置模组 DLL，玩家配置保持不变。".to_owned(),
                        )
                    }
                } else if !bi.enabled && !needs_update {
                    let pair = enable_pair()?;
                    let job = self.perform(&[pair], false, "toggle", None)?;
                    (
                        job,
                        "enabled".to_owned(),
                        "已启用内置模组「模组管家·换装与存档保护」".to_owned(),
                    )
                } else if bi.enabled && needs_update {
                    let job = self.install_or_update_builtin_files(&bi.rel_path)?;
                    (
                        Some(job),
                        "updated".to_owned(),
                        format!(
                            "已将内置模组从 v{} 更新到 v{bundled}（已保留配置、外观选择、存档保护清单与缓存）",
                            bi.installed_version
                        ),
                    )
                } else if !bi.enabled && needs_update {
                    // 先启用，再原地更新（每步均记录事务、均可后悔药撤销且保留配置/选择/缓存）
                    let pair = enable_pair()?;
                    let new_rel = pair.to.clone();
                    let _ = self.perform(&[pair], false, "toggle", None)?;
                    let job = self.install_or_update_builtin_files(&new_rel)?;
                    (
                        Some(job),
                        "updated_and_enabled".to_owned(),
                        format!("已启用并更新内置模组至 v{bundled}（已保留配置、外观选择、存档保护清单与缓存）"),
                    )
                } else {
                    (
                        None,
                        "already_ready".to_owned(),
                        format!("内置模组已是最新启用态（v{bundled}），已刷新外观列表与存档保护"),
                    )
                }
            }
        };

        let cleaned = if matches!(action.as_str(), "repaired" | "repaired_and_enabled") {
            // 修复不能顺带清理 choices 或回写 Portraiture 预设。
            Vec::new()
        } else {
            self.sync_npc_looks_if_installed()?
        };
        let _ = self.sync_save_guard_after_mutation();
        let status = self.get_npc_look_status()?;
        Ok(NpcLookModActionResult {
            job_id,
            action,
            message,
            status,
            cleaned_choices: cleaned,
        })
    }

    /// 3. `disable_npc_look_mod`：停用内置模组（`.` 前缀原子重命名，走事务可从后悔药撤销）
    pub fn disable_npc_look_mod(&mut self) -> AppResult<NpcLookModActionResult> {
        self.guard()?;
        let existing = self.find_builtin_mod()?;
        let (job_id, action, message) = match existing {
            None => (
                None,
                "not_installed".to_owned(),
                "尚未安装内置模组「模组管家·换装与存档保护」".to_owned(),
            ),
            Some(bi) if !bi.enabled => (
                None,
                "already_disabled".to_owned(),
                "内置模组已处于停用状态".to_owned(),
            ),
            Some(bi) => {
                let pair = if let Some(c) = &bi.comp {
                    ops::toggle_path(c, false)?
                } else {
                    RenamedPathPair {
                        from: bi.rel_path.clone(),
                        to: format!(".{}", bi.rel_path.trim_start_matches('.')),
                    }
                };
                let job = self.perform(&[pair], false, "toggle", None)?;
                (
                    job,
                    "disabled".to_owned(),
                    "已停用内置模组「模组管家·换装与存档保护」（可随时重新启用或从后悔药撤销）"
                        .to_owned(),
                )
            }
        };
        let status = self.get_npc_look_status()?;
        Ok(NpcLookModActionResult {
            job_id,
            action,
            message,
            status,
            cleaned_choices: Vec::new(),
        })
    }

    /// 4. `get_npc_look_summary`：返回所有可切换外观 NPC 的汇总与按套合并 `sets`（供图鉴卡片角标用）
    pub fn get_npc_look_summary(&mut self) -> AppResult<NpcLookSummaryResponse> {
        let status = self.get_npc_look_status()?;
        let suites = self.lib()?.suites.clone();
        let mods_root = self.mods().to_owned();
        let (p_installed, p_enabled, p_plus_enabled, p_active) =
            detect_portraiture_framework_state(&mods_root, &suites);
        let (_, built, choices) = self.compute_looks_and_choices()?;
        let mut items = Vec::with_capacity(built.looks.npcs.len());
        let mut customized_npc_count = 0u64;
        let mut hd_switchable_count = 0u64;
        let mut hd_folder_map: BTreeMap<String, NpcLookHdFolderSummary> = BTreeMap::new();

        for (npc_id, entry) in &built.looks.npcs {
            let ch = choices.npcs.get(npc_id);
            let sel_p = ch.and_then(|c| c.portrait.clone());
            let sel_s = ch.and_then(|c| c.sprite.clone());
            let sel_hd = ch.and_then(|c| c.hd.clone());
            let has_custom = sel_p.is_some() || sel_s.is_some() || sel_hd.is_some();
            if has_custom {
                customized_npc_count += 1;
            }
            let hd_real_count = entry
                .hd
                .options
                .iter()
                .filter(|o| o.source_kind != "vanilla")
                .count() as u64;
            if hd_real_count > 0 {
                hd_switchable_count += 1;
                for o in &entry.hd.options {
                    if o.source_kind == "vanilla" {
                        continue;
                    }
                    let sum = hd_folder_map.entry(o.id.clone()).or_insert_with(|| {
                        NpcLookHdFolderSummary {
                            id: o.id.clone(),
                            folder: o.folder.clone(),
                            name: o.name.clone(),
                            source_kind: o.source_kind.clone(),
                            source_unique_id: o.source_unique_id.clone(),
                            suite_key: o.suite_key.clone(),
                            npc_count: 0,
                        }
                    });
                    sum.npc_count += 1;
                }
            }
            let has_partial = entry.portrait.options.iter().any(|o| o.partial)
                || entry.sprite.options.iter().any(|o| o.partial);
            let sets = build_npc_sets(entry);

            items.push(NpcLookNpcSummary {
                npc_id: npc_id.clone(),
                display_name: entry.display_name.clone(),
                portraiture_managed: entry.portraiture_managed,
                portrait_option_count: entry.portrait.options.len() as u64,
                sprite_option_count: entry.sprite.options.len() as u64,
                hd_option_count: hd_real_count,
                portrait_default_option_id: (!entry.portrait.default_option_id.is_empty())
                    .then(|| entry.portrait.default_option_id.clone()),
                sprite_default_option_id: (!entry.sprite.default_option_id.is_empty())
                    .then(|| entry.sprite.default_option_id.clone()),
                selected_portrait_id: sel_p,
                selected_sprite_id: sel_s,
                selected_hd_id: sel_hd,
                has_custom_choice: has_custom,
                has_partial_option: has_partial,
                sets,
            });
        }

        let mut hd_folders: Vec<NpcLookHdFolderSummary> = hd_folder_map.into_values().collect();
        hd_folders.sort_by(|a, b| {
            b.npc_count
                .cmp(&a.npc_count)
                .then_with(|| a.name.cmp(&b.name))
        });

        Ok(NpcLookSummaryResponse {
            status,
            switchable_npc_count: built.switchable_total_count as u64,
            portrait_switchable_count: built.portrait_switchable_count as u64,
            sprite_switchable_count: built.sprite_switchable_count as u64,
            hd_switchable_count,
            customized_npc_count,
            portraiture_installed: p_installed,
            portraiture_enabled: p_enabled,
            portraiture_plus_enabled: p_plus_enabled,
            portraiture_active_folder: p_active,
            hd_folders,
            items,
        })
    }

    /// 5. `get_npc_look_candidates`：取单个 NPC 的立绘、行走图与 Portraiture 高清立绘候选
    pub fn get_npc_look_candidates(
        &mut self,
        p: NpcDetailRequest,
    ) -> AppResult<NpcLookCandidatesResponse> {
        let q = p.npc_id.trim();
        if q.is_empty() {
            return Err(invalid());
        }
        let suites = self.lib()?.suites.clone();
        let mods_root = self.mods().to_owned();
        let (p_installed, p_enabled, p_plus_enabled, p_active) =
            detect_portraiture_framework_state(&mods_root, &suites);
        let (info, built, choices) = self.compute_looks_and_choices()?;
        let canonical_lower = match_vanilla_npc(q)
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| q.to_ascii_lowercase());

        let (npc_id, entry) = built
            .looks
            .npcs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&canonical_lower))
            .map(|(k, v)| (k.clone(), v.clone()))
            .or_else(|| {
                built
                    .hd_warnings_only
                    .get(&canonical_lower)
                    .map(|(id, disp, warns)| {
                        (
                            id.clone(),
                            LooksNpcEntry {
                                display_name: disp.clone(),
                                portraiture_managed: false,
                                portrait: LooksSlot::default(),
                                sprite: LooksSlot::default(),
                                hd: HdLooksSlot {
                                    options: Vec::new(),
                                    warnings: warns.clone(),
                                },
                            },
                        )
                    })
            })
            .ok_or_else(|| AppError::not_found(q))?;

        let ch = choices.npcs.get(&npc_id);
        let sel_portrait = ch.and_then(|c| c.portrait.clone());
        let sel_sprite = ch.and_then(|c| c.sprite.clone());
        let sel_hd = ch.and_then(|c| c.hd.clone());

        let build_slot = |slot: &LooksSlot, kind: &str, selected: Option<String>| {
            let default_opt =
                (!slot.default_option_id.is_empty()).then(|| slot.default_option_id.clone());
            let effective_sel = selected.as_deref().or(default_opt.as_deref());
            let options = slot
                .options
                .iter()
                .map(|o| {
                    let variant_labels: Vec<String> = {
                        let mut ls = Vec::new();
                        for v in &o.variants {
                            if !ls.contains(&v.label) {
                                ls.push(v.label.clone());
                            }
                        }
                        ls
                    };
                    NpcLookOptionView {
                        id: o.id.clone(),
                        name: o.name.clone(),
                        is_default: default_opt.as_deref() == Some(o.id.as_str()),
                        is_selected: effective_sel == Some(o.id.as_str()),
                        partial: o.partial,
                        notes: o.notes.clone(),
                        variant_count: o.variants.len() as u64,
                        variant_labels,
                        preview: built
                            .previews
                            .get(&(npc_id.clone(), kind.to_owned(), o.id.clone()))
                            .cloned(),
                    }
                })
                .collect();
            NpcLookSlotCandidates {
                default_option_id: default_opt,
                selected_option_id: selected,
                options,
            }
        };

        let hd_options = entry
            .hd
            .options
            .iter()
            .map(|o| {
                let mut variant_labels = Vec::new();
                for v in &o.variants {
                    if !variant_labels.contains(&v.label) {
                        variant_labels.push(v.label.clone());
                    }
                }
                let preview = built
                    .previews
                    .get(&(npc_id.clone(), "hd".to_owned(), o.id.clone()))
                    .cloned()
                    .or_else(|| {
                        o.thumbnail.as_ref().map(|t| NpcAvatarRef {
                            source: "mod".into(),
                            suite_key: t.suite_key.clone(),
                            suite_name: Some(o.name.clone()),
                            asset_id: t.asset_id.clone(),
                            data_url: None,
                            width: t.width,
                            height: t.height,
                            is_portrait_sheet: t.width >= 128 && t.height >= 64,
                            is_pixel_art: t.width > 0 && t.width <= 512 && t.height <= 1024,
                        })
                    });
                NpcLookHdOptionView {
                    id: o.id.clone(),
                    folder: o.folder.clone(),
                    name: o.name.clone(),
                    source_kind: o.source_kind.clone(),
                    source_unique_id: o.source_unique_id.clone(),
                    suite_key: o.suite_key.clone(),
                    is_selected: sel_hd.as_deref() == Some(o.id.as_str()),
                    requires_portraiture_plus: o.requires_portraiture_plus,
                    notes: o.notes.clone(),
                    variant_count: o.variants.len() as u64,
                    variant_labels,
                    tile_size: o.thumbnail.as_ref().map(|t| t.tile_size),
                    preview,
                }
            })
            .collect();
        let hd_warnings = entry
            .hd
            .warnings
            .iter()
            .map(|w| NpcLookHdWarning {
                rel_path: w.rel_path.clone(),
                reason: w.reason.clone(),
            })
            .collect();

        let sets = build_npc_sets(&entry);
        let portrait = build_slot(&entry.portrait, "portrait", sel_portrait);
        let sprite = build_slot(&entry.sprite, "sprite", sel_sprite);
        let hd = NpcLookHdSlotCandidates {
            selected_option_id: sel_hd,
            options: hd_options,
            warnings: hd_warnings,
        };

        Ok(NpcLookCandidatesResponse {
            npc_id,
            display_name: entry.display_name,
            portraiture_managed: entry.portraiture_managed,
            mod_installed: info.is_some(),
            mod_enabled: info.as_ref().is_some_and(|i| i.enabled),
            portraiture_installed: p_installed,
            portraiture_enabled: p_enabled,
            portraiture_plus_enabled: p_plus_enabled,
            portraiture_active_folder: p_active,
            portrait,
            sprite,
            hd,
            sets,
        })
    }

    fn save_look_choices(
        &mut self,
        dir: &Path,
        mut choices: ChoicesFile,
        mirror_hd: bool,
        looks: Option<&LooksFile>,
    ) -> AppResult<()> {
        choices.version = 1;
        let path = checked(dir, "choices.json")?;
        let previous = portraiture_hd::read_optional(&path)?;
        let bytes = serde_json::to_vec_pretty(&choices)?;
        portraiture_hd::write_then(&path, previous.as_deref(), Some(&bytes), || {
            if mirror_hd {
                self.mirror_hd_choices_to_portraiture_offline(
                    dir,
                    &choices,
                    looks,
                    portraiture_hd::OfflineMirrorTxMode::StandaloneJob {
                        prev_choices_bytes: previous.clone(),
                    },
                )?;
            }
            Ok(())
        })?;
        self.last_good_choices = Some(choices);
        Ok(())
    }

    /// 6. `set_npc_look_choice`：设置某个 NPC 的立绘 / 行走图 / 整套（`both`）/ 高清立绘（`hd`）外观选择。
    ///
    /// 允许游戏运行中写入 `choices.json`，内置 SMAPI 模组每 2 秒轮询自动热切换。
    pub fn set_npc_look_choice(
        &mut self,
        p: SetNpcLookChoiceRequest,
    ) -> AppResult<SetNpcLookChoiceResult> {
        let q = p.npc_id.trim();
        let kind = p.kind.trim().to_ascii_lowercase();
        if q.is_empty() || !matches!(kind.as_str(), "portrait" | "sprite" | "both" | "hd") {
            return Err(invalid());
        }
        let Some(bi) = self.find_builtin_mod()? else {
            return Err(AppError::invalid(
                "尚未安装内置模组「模组管家·换装与存档保护」，请先安装后再切换外观",
            ));
        };

        let (_, built, mut choices) = self.compute_looks_and_choices()?;
        let canonical_lower = match_vanilla_npc(q)
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| q.to_ascii_lowercase());
        let (npc_id, entry) = built
            .looks
            .npcs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&canonical_lower))
            .map(|(k, v)| (k.clone(), v.clone()))
            .or_else(|| {
                built
                    .hd_warnings_only
                    .get(&canonical_lower)
                    .map(|(id, disp, warns)| {
                        (
                            id.clone(),
                            LooksNpcEntry {
                                display_name: disp.clone(),
                                portraiture_managed: false,
                                portrait: LooksSlot::default(),
                                sprite: LooksSlot::default(),
                                hd: HdLooksSlot {
                                    options: Vec::new(),
                                    warnings: warns.clone(),
                                },
                            },
                        )
                    })
            })
            .ok_or_else(|| AppError::not_found(q))?;

        let req_opt = p
            .option_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if kind == "hd" && s.eq_ignore_ascii_case("vanilla") {
                    "vanilla".to_owned()
                } else {
                    s.to_owned()
                }
            });

        let mut applied_portrait = false;
        let mut applied_sprite = false;
        let mut applied_hd = false;
        let mut hd_auto_disabled = false;

        let npc_choice = choices.npcs.entry(npc_id.clone()).or_default();
        let previous_hd_id = normalize_hd_option_id(npc_choice.hd.as_deref());
        match kind.as_str() {
            "portrait" => {
                if let Some(ref opt_id) = req_opt {
                    if !entry.portrait.options.iter().any(|o| &o.id == opt_id) {
                        return Err(AppError::not_found(opt_id));
                    }
                }
                npc_choice.portrait = req_opt.clone();
                applied_portrait = true;
            }
            "sprite" => {
                if let Some(ref opt_id) = req_opt {
                    if !entry.sprite.options.iter().any(|o| &o.id == opt_id) {
                        return Err(AppError::not_found(opt_id));
                    }
                }
                npc_choice.sprite = req_opt.clone();
                applied_sprite = true;
            }
            "hd" => {
                if let Some(ref opt_id) = req_opt {
                    // 第二阶段补齐 hd.options 扫描后严格校验；第一阶段占位期允许 "vanilla" 或已列出的候选
                    let valid = if !entry.hd.options.is_empty() {
                        entry.hd.options.iter().any(|o| &o.id == opt_id)
                    } else {
                        opt_id == "vanilla" && entry.portraiture_managed
                    };
                    if !valid {
                        return Err(AppError::not_found(opt_id));
                    }
                }
                npc_choice.hd = req_opt.clone();
                applied_hd = true;
            }
            "both" => {
                if let Some(ref opt_id) = req_opt {
                    let has_p = entry.portrait.options.iter().any(|o| &o.id == opt_id);
                    let has_s = entry.sprite.options.iter().any(|o| &o.id == opt_id);
                    if !has_p && !has_s {
                        return Err(AppError::not_found(opt_id));
                    }
                    npc_choice.portrait = has_p.then(|| opt_id.clone());
                    npc_choice.sprite = has_s.then(|| opt_id.clone());
                    applied_portrait = has_p;
                    applied_sprite = has_s;
                    // 与游戏内 F6（LookCycleHelper.CycleLinkedSet）保持完全一致的高清立绘联动规则
                    let hd_decision = compute_linked_set_hd(
                        &entry,
                        Some(opt_id.as_str()),
                        has_p,
                        previous_hd_id.as_deref(),
                    );
                    npc_choice.hd = hd_decision.next_hd;
                    applied_hd = hd_decision.applied_hd;
                    hd_auto_disabled = hd_decision.hd_auto_disabled;
                } else {
                    npc_choice.portrait = None;
                    npc_choice.sprite = None;
                    applied_portrait = true;
                    applied_sprite = true;
                    // 有可用高清选项时，整套恢复默认同步把高清立绘恢复为跟随 Portraiture
                    let hd_decision =
                        compute_linked_set_hd(&entry, None, false, previous_hd_id.as_deref());
                    npc_choice.hd = hd_decision.next_hd;
                    applied_hd = hd_decision.applied_hd;
                }
            }
            _ => unreachable!(),
        }

        let sel_portrait = npc_choice.portrait.clone();
        let sel_sprite = npc_choice.sprite.clone();
        let sel_hd = npc_choice.hd.clone();
        if npc_choice.is_all_default() {
            choices.npcs.remove(&npc_id);
        }

        // 确保 looks.json 与 cache 已落盘，再原子写 choices.json
        let looks_path = bi.dir.join("looks.json");
        let _ = write_looks_if_changed(&looks_path, &built.looks)?;
        self.save_look_choices(&bi.dir, choices, applied_hd, Some(&built.looks))?;

        // 仅在分开选模式改了普通立绘且未联动高清时提示「高清会盖住普通立绘」
        let hd_occluding_portrait = !applied_hd
            && applied_portrait
            && sel_portrait.is_some()
            && entry.portraiture_managed
            && sel_hd.as_deref() != Some("vanilla");

        let message = match (kind.as_str(), &req_opt) {
            ("both", None) => {
                if applied_hd {
                    format!(
                        "已将「{}」的立绘、行走图与高清立绘恢复默认",
                        entry.display_name
                    )
                } else {
                    format!("已将「{}」的立绘与行走图恢复默认", entry.display_name)
                }
            }
            ("both", Some(opt_id)) => {
                let opt_name = entry
                    .portrait
                    .options
                    .iter()
                    .chain(&entry.sprite.options)
                    .find(|o| &o.id == opt_id)
                    .map(|o| o.name.as_str())
                    .unwrap_or(opt_id.as_str());
                let mut base = match (applied_portrait, applied_sprite) {
                    (true, true) => {
                        format!(
                            "已将「{}」的立绘与行走图切换为「{opt_name}」",
                            entry.display_name
                        )
                    }
                    (true, false) => format!(
                        "已将「{}」切换为「{opt_name}」（仅含立绘，行走图保持默认）",
                        entry.display_name
                    ),
                    (false, true) => format!(
                        "已将「{}」切换为「{opt_name}」（仅含行走图，立绘保持默认）",
                        entry.display_name
                    ),
                    (false, false) => format!("已将「{}」恢复默认", entry.display_name),
                };
                if hd_auto_disabled {
                    base.push_str("，高清立绘已自动改成不用高清");
                } else if applied_hd
                    && sel_hd
                        .as_deref()
                        .is_some_and(|h| !h.eq_ignore_ascii_case("vanilla"))
                {
                    base.push_str("，同套高清立绘已一并切换");
                }
                base
            }
            ("portrait", None) => format!("已将「{}」的立绘恢复默认", entry.display_name),
            ("sprite", None) => format!("已将「{}」的行走图恢复默认", entry.display_name),
            ("hd", None) => format!(
                "已将「{}」的高清立绘恢复为跟随 Portraiture",
                entry.display_name
            ),
            ("hd", Some(opt_id)) if opt_id == "vanilla" => format!(
                "已将「{}」设为不用高清立绘（显示所选普通立绘）",
                entry.display_name
            ),
            ("hd", Some(opt_id)) => {
                let opt_name = entry
                    .hd
                    .options
                    .iter()
                    .find(|o| &o.id == opt_id)
                    .map(|o| o.name.as_str())
                    .unwrap_or(opt_id.as_str());
                format!(
                    "已将「{}」的高清立绘切换为「{opt_name}」",
                    entry.display_name
                )
            }
            ("portrait", Some(opt_id)) => {
                let opt_name = entry
                    .portrait
                    .options
                    .iter()
                    .find(|o| &o.id == opt_id)
                    .map(|o| o.name.as_str())
                    .unwrap_or(opt_id.as_str());
                format!("已将「{}」的立绘切换为「{opt_name}」", entry.display_name)
            }
            ("sprite", Some(opt_id)) => {
                let opt_name = entry
                    .sprite
                    .options
                    .iter()
                    .find(|o| &o.id == opt_id)
                    .map(|o| o.name.as_str())
                    .unwrap_or(opt_id.as_str());
                format!("已将「{}」的行走图切换为「{opt_name}」", entry.display_name)
            }
            _ => unreachable!(),
        };

        Ok(SetNpcLookChoiceResult {
            npc_id,
            display_name: entry.display_name,
            kind,
            selected_portrait_id: sel_portrait,
            selected_sprite_id: sel_sprite,
            selected_hd_id: sel_hd,
            applied_portrait,
            applied_sprite,
            applied_hd,
            portraiture_managed: entry.portraiture_managed,
            hd_occluding_portrait,
            hd_auto_disabled,
            previous_hd_id,
            message,
        })
    }

    /// 8. `apply_npc_look_set_to_all`：把所有候选里有这一套的 NPC 都换成它，没有这一套的保持不变。
    ///
    /// `kind = both` 时与单个 NPC 的整套切换一致：这一套缺立绘或行走图的，那一类回到默认；
    /// `portrait` / `sprite` / `hd` 只看并只改这一类。一次原子写 `choices.json`，游戏开着也能写（内置模组轮询热切换）。
    pub fn apply_npc_look_set_to_all(
        &mut self,
        p: ApplyNpcLookSetToAllRequest,
    ) -> AppResult<ApplyNpcLookSetToAllResult> {
        let raw_set_id = p.set_id.trim();
        let kind = p
            .kind
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "both".into());
        if raw_set_id.is_empty() || !matches!(kind.as_str(), "both" | "portrait" | "sprite" | "hd")
        {
            return Err(invalid());
        }
        let set_id = if kind == "hd" && raw_set_id.eq_ignore_ascii_case("vanilla") {
            "vanilla".to_owned()
        } else {
            raw_set_id.to_owned()
        };
        let Some(bi) = self.find_builtin_mod()? else {
            return Err(AppError::invalid(
                "尚未安装内置模组「模组管家·换装与存档保护」，请先安装后再切换外观",
            ));
        };
        let (_, built, mut choices) = self.compute_looks_and_choices()?;

        let mut set_name: Option<String> = None;
        let mut applied = Vec::new();
        let mut changed = 0u64;
        let mut skipped = 0u64;
        let mut hd_auto_disabled_count = 0u64;
        for (npc_id, entry) in &built.looks.npcs {
            if kind == "hd" {
                let hd_opt = entry.hd.options.iter().find(|o| o.id == set_id);
                let has_hd = hd_opt.is_some()
                    || (entry.hd.options.is_empty()
                        && set_id == "vanilla"
                        && entry.portraiture_managed);
                if !has_hd {
                    skipped += 1;
                    continue;
                }
                if set_name.is_none() {
                    set_name = hd_opt.map(|o| o.name.clone()).or_else(|| {
                        (set_id == "vanilla").then(|| "不用高清（显示普通立绘）".into())
                    });
                }
                let before = choices.npcs.get(npc_id).cloned().unwrap_or_default();
                let mut after = before.clone();
                after.hd = Some(set_id.clone());
                if after != before {
                    changed += 1;
                }
                if after.is_all_default() {
                    choices.npcs.remove(npc_id);
                } else {
                    choices.npcs.insert(npc_id.clone(), after);
                }
                applied.push(npc_id.clone());
                continue;
            }

            let p_opt = entry.portrait.options.iter().find(|o| o.id == set_id);
            let s_opt = entry.sprite.options.iter().find(|o| o.id == set_id);
            let (want_p, want_s) = match kind.as_str() {
                "portrait" => (p_opt.is_some(), false),
                "sprite" => (false, s_opt.is_some()),
                _ => (p_opt.is_some(), s_opt.is_some()),
            };
            if !want_p && !want_s {
                skipped += 1;
                continue;
            }
            if set_name.is_none() {
                set_name = p_opt.or(s_opt).map(|o| o.name.clone());
            }
            let before = choices.npcs.get(npc_id).cloned().unwrap_or_default();
            let mut after = before.clone();
            match kind.as_str() {
                "portrait" => after.portrait = Some(set_id.clone()),
                "sprite" => after.sprite = Some(set_id.clone()),
                _ => {
                    after.portrait = want_p.then(|| set_id.clone());
                    after.sprite = want_s.then(|| set_id.clone());
                    // 与单个 NPC 整套换及游戏内 F6（LookCycleHelper.CycleLinkedSet）保持完全一致
                    let hd_decision =
                        compute_linked_set_hd(entry, Some(&set_id), want_p, before.hd.as_deref());
                    after.hd = hd_decision.next_hd;
                    if hd_decision.hd_auto_disabled {
                        hd_auto_disabled_count += 1;
                    }
                }
            }
            if after != before {
                changed += 1;
            }
            if after.is_all_default() {
                choices.npcs.remove(npc_id);
            } else {
                choices.npcs.insert(npc_id.clone(), after);
            }
            applied.push(npc_id.clone());
        }
        let Some(set_name) = set_name else {
            return Err(AppError::not_found(set_id));
        };

        if changed > 0 {
            let looks_path = bi.dir.join("looks.json");
            let _ = write_looks_if_changed(&looks_path, &built.looks)?;
            self.save_look_choices(
                &bi.dir,
                choices,
                matches!(kind.as_str(), "hd" | "both"),
                Some(&built.looks),
            )?;
        }

        let what = match kind.as_str() {
            "portrait" => "立绘",
            "sprite" => "行走图",
            "hd" => "高清立绘",
            _ => "外观",
        };
        let mut message = if skipped > 0 {
            format!(
                "已把 {} 位角色的{what}换成「{set_name}」，另有 {skipped} 位没有这一套，保持不变",
                applied.len()
            )
        } else {
            format!("已把 {} 位角色的{what}换成「{set_name}」", applied.len())
        };
        if hd_auto_disabled_count > 0 {
            message.push_str(&format!(
                "；其中 {hd_auto_disabled_count} 位的高清立绘已自动改成不用高清，可在角色详情里改回"
            ));
        }
        Ok(ApplyNpcLookSetToAllResult {
            set_id,
            set_name,
            kind,
            applied_count: applied.len() as u64,
            changed_count: changed,
            skipped_count: skipped,
            hd_auto_disabled_count,
            applied_npc_ids: applied,
            message,
        })
    }

    /// 7. `reset_npc_look_choices`：批量将全部或指定 NPC 的外观选择重置为默认（游戏运行中也可写）
    pub fn reset_npc_look_choices(
        &mut self,
        p: ResetNpcLookChoicesRequest,
    ) -> AppResult<ResetNpcLookChoicesResult> {
        let kind = p
            .kind
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "both".into());
        if !matches!(kind.as_str(), "both" | "portrait" | "sprite" | "hd" | "all") {
            return Err(invalid());
        }
        let Some(bi) = self.find_builtin_mod()? else {
            return Ok(ResetNpcLookChoicesResult {
                reset_count: 0,
                reset_npc_ids: Vec::new(),
                message: "内置模组尚未安装，无需重置".into(),
            });
        };

        let mut choices = self.read_choices_resilient(&bi.dir);
        let filter_set: Option<HashSet<String>> = p.npc_ids.filter(|v| !v.is_empty()).map(|v| {
            v.into_iter()
                .map(|id| {
                    match_vanilla_npc(&id)
                        .map(str::to_ascii_lowercase)
                        .unwrap_or_else(|| id.trim().to_ascii_lowercase())
                })
                .collect()
        });

        let mut reset_ids = Vec::new();
        let mut to_remove = Vec::new();

        for (npc_id, entry) in &mut choices.npcs {
            if let Some(ref set) = filter_set {
                if !set.contains(&npc_id.to_ascii_lowercase()) {
                    continue;
                }
            }
            let mut touched = false;
            if matches!(kind.as_str(), "both" | "portrait" | "all") && entry.portrait.is_some() {
                entry.portrait = None;
                touched = true;
            }
            if matches!(kind.as_str(), "both" | "sprite" | "all") && entry.sprite.is_some() {
                entry.sprite = None;
                touched = true;
            }
            if matches!(kind.as_str(), "hd" | "all") && entry.hd.is_some() {
                entry.hd = None;
                touched = true;
            }
            if touched {
                reset_ids.push(npc_id.clone());
            }
            if entry.is_all_default() {
                to_remove.push(npc_id.clone());
            }
        }
        for k in to_remove {
            choices.npcs.remove(&k);
        }

        if !reset_ids.is_empty() {
            self.save_look_choices(
                &bi.dir,
                choices,
                matches!(kind.as_str(), "hd" | "all"),
                None,
            )?;
        }

        let count = reset_ids.len() as u64;
        let message = if count == 0 {
            "当前没有需要重置的自定义外观选择".into()
        } else {
            format!("已将 {count} 位角色的外观选择重置为默认")
        };

        Ok(ResetNpcLookChoicesResult {
            reset_count: count,
            reset_npc_ids: reset_ids,
            message,
        })
    }
}

#[cfg(test)]
#[path = "npc_look_tests.rs"]
mod unit_tests;
