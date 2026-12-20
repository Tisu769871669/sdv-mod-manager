//! V1.6 R 进存档时的保护：全库内容键反查索引、流式 XML/SpaceCore 扫描、SQLite 增量缓存、
//! 方案 A 读档历史快照补充、`save-guard.json` 原子同步与三个正式 IPC 命令实现。

use super::*;
use quick_xml::events::Event;
use quick_xml::Reader;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
use std::io::{BufRead, BufReader, Cursor, Read};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Condvar, LazyLock,
};

/// 内置模组目录下的期望文件名（与 C# `SaveGuardFileReader.DefaultFileName` 严格一致）。
pub(crate) const SAVE_GUARD_FILE_NAME: &str = "save-guard.json";

/// 支持进存档保护的内置模组最低版本号。
pub(crate) const MIN_SAVE_GUARD_BUILTIN_VERSION: &str = "1.2.0";

/// SQLite 扫描缓存结构版本号（调整索引/扫描规则时递增以自动失效旧缓存）。
const CACHE_SCHEMA_VERSION: u32 = 1;

/// 常规变更挂钩（切方案/启停/安装等）中，未命中缓存的存档总字节数不超过此阈值时同步内联扫描，
/// 超过此阈值（如 41 MB / 53 MB 大存档首扫）时立即写盘元数据并转入后台线程增量扫，绝不卡住界面。
const INLINE_SCAN_MAX_BYTES: u64 = 4 << 20;

/// 单个 `spacecore-serialization*.json` 文件允许读取的安全上限（32 MiB）。
const MAX_SPACECORE_JSON_BYTES: u64 = 32 << 20;

/// 流式 XML 扫描安全上限（S5）：文本缓冲截断 4 KiB、嵌套深度上限 256、单文件最多读 512 MiB（超限视作无法检查并放行）。
pub(crate) const MAX_XML_TEXT_BUF_BYTES: usize = 4 * 1024;
pub(crate) const MAX_XML_STACK_DEPTH: usize = 256;
pub(crate) const MAX_SAVE_XML_BYTES: u64 = 512 << 20;
const MAX_XML_EVENT_BUF_BYTES: usize = 8 << 20;

/// 每个套件在历史记录中保留的最多存档命中样例键数（供模组彻底卸载后依然能在 XML 中认出）。
const MAX_SAMPLE_ENTITY_KEYS: usize = 16;

// ─────────────────────── 后台扫描协调器（防重复并发 + 启游前取消排空） ───────────────────────

struct BgWarmCoordinator {
    state: Mutex<bool>,
    cv: Condvar,
    cancelled: AtomicBool,
}

static BG_WARM: LazyLock<BgWarmCoordinator> = LazyLock::new(|| BgWarmCoordinator {
    state: Mutex::new(false),
    cv: Condvar::new(),
    cancelled: AtomicBool::new(false),
});

impl BgWarmCoordinator {
    /// 尝试占用后台扫描槽位；若已有后台扫描在进行则返回 `false`。
    fn try_acquire(&self) -> bool {
        let mut running = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if *running {
            return false;
        }
        self.cancelled.store(false, Ordering::SeqCst);
        *running = true;
        true
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// 释放后台扫描槽位并唤醒可能正在等待启动游戏的线程。
    fn release(&self) {
        let mut running = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *running = false;
        self.cv.notify_all();
    }

    /// 启动游戏前发出取消信号并等待运行中的后台扫描尽快退出，避免与启游同步及 SMAPI 抢占资源。
    fn cancel_and_wait(&self, timeout: std::time::Duration) -> bool {
        let running = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.cancelled.store(true, Ordering::SeqCst);
        let (busy, _) = self
            .cv
            .wait_timeout_while(running, timeout, |busy| *busy)
            .unwrap_or_else(|e| e.into_inner());
        !*busy
    }
}

struct BgWarmGuard;
impl Drop for BgWarmGuard {
    fn drop(&mut self) {
        BG_WARM.release();
    }
}

/// 在执行会重命名 `Mods/` 内目录的写事务前取消并排空后台扫描，避免 Windows 上与 `BG_WARM` 写 `save-guard.json` 发生 `os error 5` 目录句柄竞争。
pub(crate) fn cancel_background_warm() -> AppResult<()> {
    if !BG_WARM.cancel_and_wait(std::time::Duration::from_secs(5)) {
        return Err(AppError::new(
            "JOB_RUNNING",
            "存档后台扫描尚未退出，请稍后重试。",
        ));
    }
    Ok(())
}

#[test]
fn s2_bg_warm_cancel_waits_for_worker_and_resets_next_run() {
    use std::time::Duration;
    // 测试独立槽位，避免其它并行用例的全局取消信号造成假阳性。
    let slot = BgWarmCoordinator {
        state: Mutex::new(false),
        cv: Condvar::new(),
        cancelled: AtomicBool::new(false),
    };
    assert!(slot.try_acquire());
    assert!(!slot.try_acquire());
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let deadline = Instant::now() + Duration::from_secs(3);
            while !slot.is_cancelled() && Instant::now() < deadline {
                std::thread::yield_now();
            }
            assert!(slot.is_cancelled());
            slot.release();
        });
        assert!(slot.cancel_and_wait(Duration::from_secs(4)));
        assert!(!*slot.state.lock().unwrap());
    });
    assert!(slot.try_acquire());
    assert!(!slot.is_cancelled());
    assert!(!slot.cancel_and_wait(Duration::ZERO));
    slot.release();
}

// ─────────────────────── 磁盘 `save-guard.json` 交换结构（camelCase） ───────────────────────

/// 对应 `Mods/SdvModManager.NpcLook/save-guard.json`（与 C# `SaveGuardDocument` 字段 1:1 对齐）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveGuardFileDoc {
    pub version: u32,
    pub generated_at: String,
    pub bisect_active: bool,
    pub active_profile_id: Option<String>,
    pub active_profile_name: Option<String>,
    pub saves: BTreeMap<String, SaveGuardFileSave>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveGuardFileSave {
    pub save_folder: String,
    pub farm_name: String,
    pub farmer_name: String,
    pub bound_profile_ids: Vec<String>,
    pub bound_profile_names: Vec<String>,
    pub scanned_save_mtime: Option<String>,
    pub used_mods: Vec<SaveGuardFileMod>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveGuardFileMod {
    pub suite_key: String,
    pub display_name: String,
    pub required_unique_ids: Vec<String>,
    pub categories: Vec<String>,
    pub summary_zh: String,
    pub consequence_zh: String,
    pub save_evidence_zh: Option<String>,
    pub source: String,
}

impl SaveGuardFileDoc {
    /// 比较除 `generatedAt` 外的全部业务字段，避免无实质变化时反复写盘。
    fn same_payload(&self, other: &Self) -> bool {
        self.version == other.version
            && self.bisect_active == other.bisect_active
            && self.active_profile_id == other.active_profile_id
            && self.active_profile_name == other.active_profile_name
            && self.saves == other.saves
    }
}

// ─────────────────────── SQLite 持久化缓存与方案 A 历史快照结构 ───────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SaveScanCacheEntry {
    schema_version: u32,
    save_folder: String,
    main_mtime_ns: u128,
    main_size_bytes: u64,
    spacecore_mtime_ns: u128,
    spacecore_size_bytes: u64,
    save_content_fingerprint: String,
    scanned_save_mtime: Option<String>,
    scanned_at: String,
    hits: Vec<ScannedSuiteHit>,
    /// 通过历史快照在 XML 中认出的已卸载模组命中记录
    #[serde(default)]
    uninstalled_hits: Vec<ScannedUninstalledHit>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ScannedSuiteHit {
    suite_key: String,
    matched_comp_uids: Vec<String>,
    farm_count: u32,
    location_count: u32,
    npc_count: u32,
    building_count: u32,
    item_count: u32,
    crop_count: u32,
    animal_count: u32,
    mod_data_hits: u32,
    #[serde(default)]
    sample_entity_keys: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ScannedUninstalledHit {
    suite_key: String,
    farm_count: u32,
    location_count: u32,
    npc_count: u32,
    building_count: u32,
    item_count: u32,
    crop_count: u32,
    animal_count: u32,
    mod_data_hits: u32,
}

/// 跨存档复用的模组元数据快照（供卸载后依然能报出中文名、类别、加了什么与后果）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct ModMetadataSnapshot {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub known_unique_ids: Vec<String>,
    pub save_content: Vec<SaveContentEntry>,
    pub summary_zh: String,
    pub consequence_zh: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RecognizedModRecord {
    snapshot: ModMetadataSnapshot,
    required_unique_ids: Vec<String>,
    save_evidence_zh: Option<String>,
    sample_entity_keys: Vec<String>,
    last_seen_at: String,
}

/// 方案 A 存档历史表：记录某存档曾玩过时加载的纯 C# 兜底模组，以及曾识别出的模组快照。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SaveHistoryEntry {
    save_folder: String,
    csharp_fallback_mods: BTreeMap<String, ModMetadataSnapshot>,
    recognized_mods: BTreeMap<String, RecognizedModRecord>,
    updated_at: String,
}

/// 启动游戏前捕获的轻量只读上下文（传入退出后异步任务，不持有 `Engine` 锁）。
#[derive(Debug, Clone, Default)]
pub(crate) struct LaunchSaveGuardContext {
    pub enabled_csharp_fallbacks: Vec<ModMetadataSnapshot>,
    pub all_mod_snapshots: Vec<ModMetadataSnapshot>,
    /// 本次启动时实际处于启用状态（`enabled && !parent_disabled`）的组件 UniqueID 小写集合（供 M5 判定哪些模组缺失）
    pub enabled_unique_ids: HashSet<String>,
    /// 本次启动时至少有一个实际启用组件的套件 `suite_key` 集合
    pub enabled_suite_keys: HashSet<String>,
}

/// 单个存档文件的轻量磁盘指纹（用于判断是否命中 SQLite 缓存）。
#[derive(Debug, Clone, Default)]
struct SaveFileFingerprint {
    main_file: Option<PathBuf>,
    main_mtime_ns: u128,
    main_mtime_rfc3339: Option<String>,
    main_size_bytes: u64,
    spacecore_file: Option<PathBuf>,
    spacecore_farmer_file: Option<PathBuf>,
    spacecore_mtime_ns: u128,
    spacecore_size_bytes: u64,
}

// ─────────────────────── 全库内容键反查索引 ───────────────────────

#[derive(Debug, Clone)]
struct CompTarget {
    suite_key: String,
    comp_uid: String,
    enabled: bool,
}

/// 当两个套件声明了同一个实体键（例如老独立包已停用、内容已合并进新版大扩展包并启用）时，
/// 优先将键归属给当前已启用的组件，避免把已合并迁移的旧停用包误报成缺模组。
fn insert_prefer_enabled(map: &mut HashMap<String, CompTarget>, key: String, target: CompTarget) {
    map.entry(key)
        .and_modify(|cur| {
            if !cur.enabled && target.enabled {
                *cur = target.clone();
            }
        })
        .or_insert(target);
}

/// 基于 `save_content.rs` 与 `npc.rs` 构建的全库实体键反查索引。
pub(crate) struct SaveContentLookupIndex {
    /// 全库非内置组件 `UniqueID`（小写） -> 组件归属
    all_uids: HashMap<String, CompTarget>,
    /// 点号转下划线形式（适配 SpaceCore `xsi:type="Mods_Author_Mod_Class"`）
    all_uids_underscore: HashMap<String, CompTarget>,
    /// 仅限 `adds_to_save == true` 套件组件 `UniqueID`（供 `<modData>` 严格匹配，零误报）
    adds_to_save_uids: HashMap<String, CompTarget>,
    /// 自定义地点键（`CustomLocations`、`Data/Locations`、`DLX.PIF/Farms`）
    locations: HashMap<String, CompTarget>,
    /// 自定义角色内部 ID（`Data/Characters`、`Data/NPCDispositions`、`npc.rs`）
    npcs: HashMap<String, CompTarget>,
    /// 自定义建筑键（`Data/Buildings` + 已知纯 C# 建筑键）
    buildings: HashMap<String, CompTarget>,
    /// 自定义物品键（`ITEM_TABLES`、JA、ItemExtensions、`DLX.PIF` 衍生门物品）
    items: HashMap<String, CompTarget>,
    /// 自定义作物/果树/野树/巨型作物/灌木键
    crops: HashMap<String, CompTarget>,
    /// 自定义农场类型键（`Data/AdditionalFarms` 键名与 `ID` 字段）
    farms: HashMap<String, CompTarget>,
    /// 自定义动物与宠物键（`Data/FarmAnimals`、`Data/Pets`）
    animals: HashMap<String, CompTarget>,
    /// 已卸载模组的历史 `UniqueID`（小写） -> `suite_key`
    uninstalled_uids: HashMap<String, String>,
    /// 已卸载模组的历史下划线 `UniqueID` -> `suite_key`
    uninstalled_uids_underscore: HashMap<String, String>,
    /// 已卸载模组的历史存档实体样例键（小写） -> `suite_key`
    uninstalled_entity_keys: HashMap<String, String>,
}

#[derive(Default)]
struct SuiteKeyExtract {
    locations: Vec<(String, CompTarget)>,
    npcs: Vec<(String, CompTarget)>,
    buildings: Vec<(String, CompTarget)>,
    items: Vec<(String, CompTarget)>,
    crops: Vec<(String, CompTarget)>,
    farms: Vec<(String, CompTarget)>,
    animals: Vec<(String, CompTarget)>,
}

impl SaveContentLookupIndex {
    /// 构建全库内容键反查索引（并发解析各套件 CP/JA 清单，合并 `npc.rs` 角色表与已卸载历史快照）。
    pub(crate) fn build(
        mods_root: &Path,
        suites: &[ModSuite],
        custom_npcs: &[(String, String)],
        historical_snapshots: &[ModMetadataSnapshot],
        historical_entity_keys: &[(String, String)],
    ) -> Self {
        let vanilla = save_content::vanilla_keys();
        let mut uid_to_suite: HashMap<String, String> = HashMap::new();
        let mut installed_suites: HashSet<String> = HashSet::new();
        let mut all_uids: HashMap<String, CompTarget> = HashMap::new();
        let mut all_uids_underscore: HashMap<String, CompTarget> = HashMap::new();
        let mut adds_to_save_uids: HashMap<String, CompTarget> = HashMap::new();
        let mut suite_default_comp: HashMap<String, (u8, CompTarget)> = HashMap::new();

        for s in suites {
            installed_suites.insert(s.suite_key.clone());
            if save_content::is_smapi_or_builtin(s)
                || s.localization_mode == "standalone_translation_mod"
            {
                continue;
            }
            for c in &s.components {
                let uid_lower = c.unique_id.trim().to_ascii_lowercase();
                if uid_lower.is_empty() || uid_lower.starts_with("smapi.") || c.is_builtin {
                    continue;
                }
                uid_to_suite.insert(uid_lower.clone(), s.suite_key.clone());
                let eff_enabled = c.enabled && !c.parent_disabled;
                let target = CompTarget {
                    suite_key: s.suite_key.clone(),
                    comp_uid: c.unique_id.clone(),
                    enabled: eff_enabled,
                };
                // 若有重复组件，统一按实际启用（enabled && !parent_disabled）优先保留
                all_uids
                    .entry(uid_lower.clone())
                    .and_modify(|cur| {
                        if !cur.enabled && target.enabled {
                            *cur = target.clone();
                        }
                    })
                    .or_insert_with(|| target.clone());
                let us = uid_lower.replace('.', "_");
                all_uids_underscore
                    .entry(us)
                    .and_modify(|cur| {
                        if !cur.enabled && target.enabled {
                            *cur = target.clone();
                        }
                    })
                    .or_insert_with(|| target.clone());
                if s.adds_to_save {
                    adds_to_save_uids
                        .entry(uid_lower)
                        .and_modify(|cur| {
                            if !cur.enabled && target.enabled {
                                *cur = target.clone();
                            }
                        })
                        .or_insert_with(|| target.clone());
                }
                // 为套件选一个默认代表组件：严格按优先级选主 CP 包，避免被尾部可选 CP 子包覆盖
                let is_cp = c.dependencies.iter().any(|d| {
                    d.is_content_pack_for
                        && d.unique_id
                            .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
                });
                let is_primary_cp = is_cp
                    && (c.unique_id.eq_ignore_ascii_case(&s.primary_unique_id)
                        || !c.is_subordinate);
                let rank: u8 = match (eff_enabled, is_primary_cp, is_cp) {
                    (true, _, _) if c.unique_id.eq_ignore_ascii_case(&s.primary_unique_id) => 5,
                    (true, true, _) => 4,
                    (true, false, true) => 3,
                    (true, false, false) => 2,
                    (false, true, _) => 1,
                    (false, false, _) => 0,
                };
                suite_default_comp
                    .entry(s.suite_key.clone())
                    .and_modify(|(cur_rank, cur_target)| {
                        if rank > *cur_rank {
                            *cur_rank = rank;
                            *cur_target = target.clone();
                        }
                    })
                    .or_insert((rank, target));
            }
        }

        // 并发提取每个套件的 CP / JA 实体键
        let per_suite: Vec<SuiteKeyExtract> = suites
            .par_iter()
            .filter(|s| {
                !save_content::is_smapi_or_builtin(s)
                    && s.localization_mode != "standalone_translation_mod"
            })
            .map(|s| extract_suite_keys(mods_root, s, &uid_to_suite, vanilla))
            .collect();

        let mut locations: HashMap<String, CompTarget> = HashMap::new();
        let mut npcs: HashMap<String, CompTarget> = HashMap::new();
        let mut buildings: HashMap<String, CompTarget> = HashMap::new();
        let mut items: HashMap<String, CompTarget> = HashMap::new();
        let mut crops: HashMap<String, CompTarget> = HashMap::new();
        let mut farms: HashMap<String, CompTarget> = HashMap::new();
        let mut animals: HashMap<String, CompTarget> = HashMap::new();

        for ext in per_suite {
            for (k, v) in ext.locations {
                insert_prefer_enabled(&mut locations, k, v);
            }
            for (k, v) in ext.npcs {
                insert_prefer_enabled(&mut npcs, k, v);
            }
            for (k, v) in ext.buildings {
                insert_prefer_enabled(&mut buildings, k, v);
            }
            for (k, v) in ext.items {
                insert_prefer_enabled(&mut items, k, v);
            }
            for (k, v) in ext.crops {
                insert_prefer_enabled(&mut crops, k, v);
            }
            for (k, v) in ext.farms {
                insert_prefer_enabled(&mut farms, k, v);
            }
            for (k, v) in ext.animals {
                insert_prefer_enabled(&mut animals, k, v);
            }
        }

        // 合并 npc.rs 识别出的模组新增角色（补充动态 Include / Data/NPCDispositions 定义）
        let vanilla_chars = vanilla.get("data/characters");
        for (npc_id, sk) in custom_npcs {
            let nl = npc_id.trim().to_ascii_lowercase();
            if nl.is_empty() || vanilla_chars.is_some_and(|v| v.contains(&nl)) {
                continue;
            }
            // 若 extract_suite_keys 已把该角色精确归属到同一套件的具体子组件（即使该子组件已停用），不再用默认子包覆盖
            if npcs.get(&nl).is_some_and(|cur| cur.suite_key == *sk) {
                continue;
            }
            if let Some((_, default_target)) = suite_default_comp.get(sk) {
                insert_prefer_enabled(&mut npcs, nl, default_target.clone());
            }
        }

        // 已知纯 C# 建筑别名兜底（如拖拉机旧版建筑键 TractorGarage）
        if let Some(t) = all_uids.get("pathoschild.tractormod").cloned() {
            buildings.entry("tractorgarage".into()).or_insert(t);
        }

        // 已卸载模组的历史反查键（仅收录当前未安装在 Mods/ 的套件）
        let mut uninstalled_uids: HashMap<String, String> = HashMap::new();
        let mut uninstalled_uids_underscore: HashMap<String, String> = HashMap::new();
        for snap in historical_snapshots {
            if installed_suites.contains(&snap.suite_key) {
                continue;
            }
            for uid in &snap.known_unique_ids {
                let ul = uid.trim().to_ascii_lowercase();
                if ul.len() >= 4 && !all_uids.contains_key(&ul) {
                    uninstalled_uids
                        .entry(ul.clone())
                        .or_insert_with(|| snap.suite_key.clone());
                    uninstalled_uids_underscore
                        .entry(ul.replace('.', "_"))
                        .or_insert_with(|| snap.suite_key.clone());
                }
            }
        }
        let mut uninstalled_entity_keys: HashMap<String, String> = HashMap::new();
        for (key_lower, sk) in historical_entity_keys {
            if installed_suites.contains(sk) || key_lower.is_empty() {
                continue;
            }
            uninstalled_entity_keys
                .entry(key_lower.clone())
                .or_insert_with(|| sk.clone());
        }

        Self {
            all_uids,
            all_uids_underscore,
            adds_to_save_uids,
            locations,
            npcs,
            buildings,
            items,
            crops,
            farms,
            animals,
            uninstalled_uids,
            uninstalled_uids_underscore,
            uninstalled_entity_keys,
        }
    }

    /// 按最长边界前缀匹配全库组件 `UniqueID`（支持 `_`、`.`、`/`、`:` 分隔符及完全匹配，O(分隔符数)）。
    fn match_uid_prefix<'a>(
        map: &'a HashMap<String, CompTarget>,
        value_lower: &str,
    ) -> Option<&'a CompTarget> {
        if let Some(t) = map.get(value_lower) {
            return Some(t);
        }
        for (idx, ch) in value_lower.char_indices().rev() {
            if matches!(ch, '_' | '.' | '/' | ':') && idx >= 4 {
                if let Some(t) = map.get(&value_lower[..idx]) {
                    return Some(t);
                }
            }
        }
        None
    }

    /// 按最长边界前缀匹配已卸载模组的历史 `UniqueID`。
    fn match_uninstalled_uid<'a>(
        map: &'a HashMap<String, String>,
        value_lower: &str,
    ) -> Option<&'a str> {
        if let Some(sk) = map.get(value_lower) {
            return Some(sk.as_str());
        }
        for (idx, ch) in value_lower.char_indices().rev() {
            if matches!(ch, '_' | '.' | '/' | ':') && idx >= 4 {
                if let Some(sk) = map.get(&value_lower[..idx]) {
                    return Some(sk.as_str());
                }
            }
        }
        None
    }

    /// 匹配 SpaceCore `xsi:type`（如 `Mods_ApryllForever_PolyamorySweetLove_LantanaTemple`）。
    fn match_xsi_type(&self, raw_type: &str) -> Option<&CompTarget> {
        let trimmed = raw_type.trim();
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        let stripped = lower.strip_prefix("mods_").unwrap_or(&lower);
        Self::match_uid_prefix(&self.all_uids, stripped)
            .or_else(|| Self::match_uid_prefix(&self.all_uids_underscore, stripped))
    }

    fn match_uninstalled_xsi_type(&self, raw_type: &str) -> Option<&str> {
        let trimmed = raw_type.trim();
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        let stripped = lower.strip_prefix("mods_").unwrap_or(&lower);
        Self::match_uninstalled_uid(&self.uninstalled_uids, stripped)
            .or_else(|| Self::match_uninstalled_uid(&self.uninstalled_uids_underscore, stripped))
    }
}

/// 提取单个套件下所有组件的 CP / JA 实体键映射。
fn extract_suite_keys(
    mods_root: &Path,
    s: &ModSuite,
    uid_to_suite: &HashMap<String, String>,
    vanilla: &HashMap<String, HashSet<String>>,
) -> SuiteKeyExtract {
    let mut out = SuiteKeyExtract::default();
    let suite_uids_lower: Vec<String> = s
        .components
        .iter()
        .map(|c| c.unique_id.to_ascii_lowercase())
        .collect();

    for c in &s.components {
        if c.is_builtin || c.unique_id.to_ascii_lowercase().starts_with("smapi.") {
            continue;
        }
        let Ok(comp_dir) = checked_existing(mods_root, &c.rel_path) else {
            continue;
        };
        let comp_uid_lower = c.unique_id.to_ascii_lowercase();
        let target = CompTarget {
            suite_key: s.suite_key.clone(),
            comp_uid: c.unique_id.clone(),
            enabled: c.enabled && !c.parent_disabled,
        };

        // 1. Json Assets 物品/作物内容包
        let is_ja = c.dependencies.iter().any(|d| {
            d.is_content_pack_for && d.unique_id.eq_ignore_ascii_case("spacechase0.JsonAssets")
        });
        if is_ja {
            let vanilla_objects = vanilla.get("data/objects");
            for &(sub, jf) in save_content::JA_ITEM_DIRS {
                if let Ok(p) = checked_existing(&comp_dir, sub) {
                    if let Ok(rd) = fs::read_dir(long_path(&p)) {
                        for entry in rd.flatten() {
                            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                                continue;
                            }
                            if let Some(name) = read_ja_raw_name(&entry.path().join(jf)) {
                                let nl = name.to_ascii_lowercase();
                                out.items
                                    .push((format!("{comp_uid_lower}_{nl}"), target.clone()));
                                if nl.len() >= 4
                                    && !vanilla_objects.is_some_and(|v| v.contains(&nl))
                                {
                                    out.items.push((nl, target.clone()));
                                }
                            }
                        }
                    }
                }
            }
            for &(sub, jf) in save_content::JA_CROP_DIRS {
                if let Ok(p) = checked_existing(&comp_dir, sub) {
                    if let Ok(rd) = fs::read_dir(long_path(&p)) {
                        for entry in rd.flatten() {
                            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                                continue;
                            }
                            if let Some(name) = read_ja_raw_name(&entry.path().join(jf)) {
                                let nl = name.to_ascii_lowercase();
                                out.crops
                                    .push((format!("{comp_uid_lower}_{nl}"), target.clone()));
                                if nl.len() >= 4 {
                                    out.crops.push((nl, target.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. Content Patcher CustomLocations 与顶层 EditData 条目键
        let is_cp = c.dependencies.iter().any(|d| {
            d.is_content_pack_for
                && d.unique_id
                    .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
        });
        if !is_cp {
            continue;
        }

        for (_rf, doc) in save_content::load_cp_docs(&comp_dir) {
            if let Some(cls) = scanner::field(&doc, "CustomLocations").as_array() {
                for cl in cls {
                    if let Some(nm) = scanner::field(cl, "Name").as_str() {
                        let expanded = expand_mod_id(nm.trim(), &c.unique_id);
                        if !expanded.is_empty() && !expanded.contains("{{") {
                            out.locations
                                .push((expanded.to_ascii_lowercase(), target.clone()));
                        }
                    }
                }
            }

            let Some(changes) = scanner::field(&doc, "Changes").as_array() else {
                continue;
            };
            for ch in changes {
                if !scanner::field(ch, "Action")
                    .as_str()
                    .is_some_and(|a| a.trim().eq_ignore_ascii_case("editdata"))
                {
                    continue;
                }
                let tf = scanner::field(ch, "TargetField");
                let has_target_field = match tf {
                    Value::Null => false,
                    Value::Array(a) => !a.is_empty(),
                    Value::String(st) => !st.trim().is_empty(),
                    _ => true,
                };
                if has_target_field {
                    continue;
                }
                let Some(entries) = scanner::field(ch, "Entries").as_object() else {
                    continue;
                };
                let targets = scanner::field(ch, "Target").as_str().unwrap_or_default();

                for raw_t in targets.split(',').map(str::trim).filter(|x| !x.is_empty()) {
                    let tl = raw_t.replace('\\', "/").to_ascii_lowercase();

                    // 规则 5：PIF 个人室内房间包同时衍生房间地点键与门物品键
                    if tl == "dlx.pif/farms" {
                        for (rk, rv) in entries {
                            if rv.is_null() {
                                continue;
                            }
                            let exp = expand_mod_id(rk.trim(), &c.unique_id).to_ascii_lowercase();
                            if exp.is_empty() || exp.contains("{{") {
                                continue;
                            }
                            out.locations.push((format!("pif_{exp}"), target.clone()));
                            out.locations.push((exp.clone(), target.clone()));
                            out.items
                                .push((format!("dlx.pif_door_{exp}"), target.clone()));
                        }
                        continue;
                    }

                    if tl == "furyx639.custombush/data" {
                        for (rk, rv) in entries {
                            if rv.is_null() {
                                continue;
                            }
                            let exp = expand_mod_id(rk.trim(), &c.unique_id).to_ascii_lowercase();
                            if !exp.is_empty() && !exp.contains("{{") {
                                out.crops.push((exp, target.clone()));
                            }
                        }
                        continue;
                    }

                    if tl == "mods/mistyspring.itemextensions/data" {
                        for (rk, rv) in entries {
                            if rv.is_null() {
                                continue;
                            }
                            let exp = expand_mod_id(rk.trim(), &c.unique_id).to_ascii_lowercase();
                            if !exp.is_empty() && !exp.contains("{{") {
                                out.items.push((exp, target.clone()));
                            }
                        }
                        continue;
                    }

                    // 新增角色同时读取 Data/Characters 与 Data/NPCDispositions 精确归属到具体组件
                    if tl == "data/characters" || tl == "data/npcdispositions" {
                        let vset = vanilla.get("data/characters");
                        for (raw_k, val) in entries {
                            if val.is_null() {
                                continue;
                            }
                            let exp_k = expand_mod_id(raw_k.trim(), &c.unique_id);
                            let kl = exp_k.to_ascii_lowercase();
                            if kl.is_empty()
                                || kl.contains("{{")
                                || vset.is_some_and(|v| v.contains(&kl))
                            {
                                continue;
                            }
                            if belongs_to_other_suite(
                                raw_k,
                                &kl,
                                &comp_uid_lower,
                                &suite_uids_lower,
                                &s.suite_key,
                                uid_to_suite,
                            ) {
                                continue;
                            }
                            out.npcs.push((kl, target.clone()));
                        }
                        continue;
                    }

                    let Some(vset) = vanilla.get(&tl) else {
                        continue;
                    };

                    for (raw_k, val) in entries {
                        if val.is_null() {
                            continue;
                        }
                        let exp_k = expand_mod_id(raw_k.trim(), &c.unique_id);
                        let kl = exp_k.to_ascii_lowercase();
                        if kl.is_empty() || kl.contains("{{") || vset.contains(&kl) {
                            continue;
                        }
                        if belongs_to_other_suite(
                            raw_k,
                            &kl,
                            &comp_uid_lower,
                            &suite_uids_lower,
                            &s.suite_key,
                            uid_to_suite,
                        ) {
                            continue;
                        }

                        if save_content::ITEM_TABLES.contains(&tl.as_str()) {
                            out.items.push((kl, target.clone()));
                        } else if save_content::CROP_TABLES.contains(&tl.as_str()) {
                            out.crops.push((kl, target.clone()));
                        } else if tl == "data/buildings" {
                            out.buildings.push((kl, target.clone()));
                        } else if tl == "data/locations" {
                            out.locations.push((kl, target.clone()));
                        } else if tl == "data/additionalfarms" {
                            out.farms.push((kl, target.clone()));
                            if let Some(id_val) = scanner::field(val, "ID").as_str() {
                                let id_exp =
                                    expand_mod_id(id_val.trim(), &c.unique_id).to_ascii_lowercase();
                                if !id_exp.is_empty()
                                    && !id_exp.contains("{{")
                                    && !vset.contains(&id_exp)
                                {
                                    out.farms.push((id_exp, target.clone()));
                                }
                            }
                        } else if tl == "data/farmanimals" || tl == "data/pets" {
                            out.animals.push((kl, target.clone()));
                        }
                    }
                }
            }
        }
    }

    out
}

fn expand_mod_id(raw: &str, unique_id: &str) -> String {
    re!(r"(?i)\{\{ModId\}\}")
        .replace_all(raw, unique_id)
        .into_owned()
}

fn belongs_to_other_suite(
    raw_k: &str,
    kl: &str,
    comp_uid_lower: &str,
    suite_uids_lower: &[String],
    suite_key: &str,
    uid_to_suite: &HashMap<String, String>,
) -> bool {
    let has_own_uid = raw_k.to_ascii_lowercase().contains("{{modid}}")
        || kl.starts_with(comp_uid_lower)
        || suite_uids_lower.iter().any(|u| kl.starts_with(u));
    !has_own_uid
        && uid_to_suite.iter().any(|(other_uid, other_sk)| {
            other_sk != suite_key
                && other_uid.len() >= 6
                && (kl.starts_with(&format!("{other_uid}_"))
                    || kl.starts_with(&format!("{other_uid}."))
                    || kl.starts_with(&format!("{other_uid}/")))
        })
}

fn read_ja_raw_name(path: &Path) -> Option<String> {
    if !long_path(path)
        .symlink_metadata()
        .is_ok_and(|m| !link(&m) && m.is_file() && m.len() <= (1 << 20))
    {
        return None;
    }
    let doc = jsonc::read(path).ok()?;
    scanner::field(&doc, "Name")
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

// ─────────────────────── 流式 XML + SpaceCore 扫描器 ───────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitCategory {
    Farm,
    Location,
    Npc,
    Building,
    Item,
    Crop,
    Animal,
    ModData,
}

#[derive(Default)]
struct SuiteHitAccumulator {
    matched_comp_uids: BTreeSet<String>,
    farms: HashSet<String>,
    locations: HashSet<String>,
    npcs: HashSet<String>,
    buildings: HashSet<String>,
    items: HashSet<String>,
    crops: HashSet<String>,
    animals: HashSet<String>,
    mod_data_hits: u32,
    sample_entity_keys: BTreeSet<String>,
}

impl SuiteHitAccumulator {
    fn record(&mut self, comp_uid: Option<&str>, cat: HitCategory, key_lower: &str) {
        if let Some(uid) = comp_uid {
            self.matched_comp_uids.insert(uid.to_owned());
        }
        match cat {
            HitCategory::Farm => {
                self.farms.insert(key_lower.to_owned());
            }
            HitCategory::Location => {
                self.locations.insert(key_lower.to_owned());
            }
            HitCategory::Npc => {
                self.npcs.insert(key_lower.to_owned());
            }
            HitCategory::Building => {
                self.buildings.insert(key_lower.to_owned());
            }
            HitCategory::Item => {
                self.items.insert(key_lower.to_owned());
            }
            HitCategory::Crop => {
                self.crops.insert(key_lower.to_owned());
            }
            HitCategory::Animal => {
                self.animals.insert(key_lower.to_owned());
            }
            HitCategory::ModData => {
                self.mod_data_hits = self.mod_data_hits.saturating_add(1);
            }
        }
        if cat != HitCategory::ModData
            && self.sample_entity_keys.len() < MAX_SAMPLE_ENTITY_KEYS
            && !key_lower.is_empty()
        {
            self.sample_entity_keys.insert(key_lower.to_owned());
        }
    }
}

#[derive(Default)]
struct SaveScanAccumulator {
    installed: HashMap<String, SuiteHitAccumulator>,
    uninstalled: HashMap<String, SuiteHitAccumulator>,
}

impl SaveScanAccumulator {
    fn hit_installed(&mut self, target: &CompTarget, cat: HitCategory, key_lower: &str) {
        self.installed
            .entry(target.suite_key.clone())
            .or_default()
            .record(Some(&target.comp_uid), cat, key_lower);
    }

    fn hit_uninstalled(&mut self, suite_key: &str, cat: HitCategory, key_lower: &str) {
        self.uninstalled
            .entry(suite_key.to_owned())
            .or_default()
            .record(None, cat, key_lower);
    }

    fn into_hits(self) -> (Vec<ScannedSuiteHit>, Vec<ScannedUninstalledHit>) {
        let mut hits: Vec<ScannedSuiteHit> = self
            .installed
            .into_iter()
            .map(|(suite_key, acc)| ScannedSuiteHit {
                suite_key,
                matched_comp_uids: acc.matched_comp_uids.into_iter().collect(),
                farm_count: acc.farms.len() as u32,
                location_count: acc.locations.len() as u32,
                npc_count: acc.npcs.len() as u32,
                building_count: acc.buildings.len() as u32,
                item_count: acc.items.len() as u32,
                crop_count: acc.crops.len() as u32,
                animal_count: acc.animals.len() as u32,
                mod_data_hits: acc.mod_data_hits,
                sample_entity_keys: acc.sample_entity_keys.into_iter().collect(),
            })
            .collect();
        hits.sort_by(|a, b| a.suite_key.cmp(&b.suite_key));

        let mut uninstalled_hits: Vec<ScannedUninstalledHit> = self
            .uninstalled
            .into_iter()
            .map(|(suite_key, acc)| ScannedUninstalledHit {
                suite_key,
                farm_count: acc.farms.len() as u32,
                location_count: acc.locations.len() as u32,
                npc_count: acc.npcs.len() as u32,
                building_count: acc.buildings.len() as u32,
                item_count: acc.items.len() as u32,
                crop_count: acc.crops.len() as u32,
                animal_count: acc.animals.len() as u32,
                mod_data_hits: acc.mod_data_hits,
            })
            .collect();
        uninstalled_hits.sort_by(|a, b| a.suite_key.cmp(&b.suite_key));

        (hits, uninstalled_hits)
    }
}

/// 流式 XML 元素栈槽位（全栈仅占极小固定枚举字节，不建 DOM 树）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum XmlTag {
    Other,
    GameLocation,
    Indoors,
    Characters,
    Npc,
    Building,
    FriendshipData,
    ModData,
    MapItem,
    MapKey,
    MapValue,
    FarmAnimal,
    GiantCrop,
    Bush,
    Capture(CaptureKind),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaptureKind {
    WhichFarm,
    LocationName,
    LocationUniqueName,
    NpcName,
    BuildingType,
    ItemId,
    CropOrTree,
    AnimalOrPet,
    FriendshipKey,
    ModDataKey,
    ModDataCustomBushValue,
}

/// 解析 PIF 真实存档地点名 `dlx.pif_mine_<RoomKey>_<FarmerId>_<DoorId>` 去掉前缀后的部分，
/// 按数字农夫 ID 段（形如 `_-9035375095575551625_`）拆分出 `(room_key, optional_door_id)`。
fn split_pif_mine_location(rest: &str) -> Option<(&str, Option<&str>)> {
    let caps = re!(r"^(.+?)_-?\d{6,}(?:_(.*))?$").captures(rest)?;
    let room_key = caps.get(1)?.as_str().trim();
    if room_key.is_empty() {
        return None;
    }
    let door = caps.get(2).map(|m| m.as_str().trim());
    Some((room_key, door))
}

/// 剥离 SDV 1.6 物品限定类型前缀（如 `(O)`、`(BC)`、`(F)`、`(W)`、`(TR)` 等）。
fn strip_qualified_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('(') {
        if let Some((prefix, tail)) = rest.split_once(')') {
            if !prefix.is_empty()
                && prefix.len() <= 5
                && prefix.bytes().all(|b| b.is_ascii_alphanumeric())
                && !tail.is_empty()
            {
                return tail.trim();
            }
        }
    }
    trimmed
}

/// 在流式读取过程中匹配单条提取值到全库索引或历史卸载快照。
fn match_captured_value(
    kind: CaptureKind,
    raw: &str,
    index: &SaveContentLookupIndex,
    acc: &mut SaveScanAccumulator,
    last_mod_data_is_custom_bush: &mut bool,
) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }

    // 跳过纯数字原版 ID（如 `1`、`388`、`-1`）
    if trimmed
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'-' || b == b'+')
    {
        return;
    }

    match kind {
        CaptureKind::WhichFarm => {
            let lower = trimmed.to_ascii_lowercase();
            if let Some(t) = index
                .farms
                .get(&lower)
                .or_else(|| SaveContentLookupIndex::match_uid_prefix(&index.all_uids, &lower))
            {
                acc.hit_installed(t, HitCategory::Farm, &lower);
            } else if let Some(sk) = index
                .uninstalled_entity_keys
                .get(&lower)
                .map(String::as_str)
                .or_else(|| {
                    SaveContentLookupIndex::match_uninstalled_uid(&index.uninstalled_uids, &lower)
                })
            {
                acc.hit_uninstalled(sk, HitCategory::Farm, &lower);
            }
        }
        CaptureKind::LocationName | CaptureKind::LocationUniqueName => {
            let lower = trimmed.to_ascii_lowercase();
            // 规则 5（真存档实测增强）：PIF 实际存档地点名格式为
            // `DLX.PIF_MINE_<RoomKey>_<FarmerId>_<DoorId>`，需同时识别 PIF 框架、房间子包与门包
            if let Some(rest) = lower.strip_prefix("dlx.pif_mine_") {
                if let Some(t) = index.all_uids.get("dlx.pif") {
                    acc.hit_installed(t, HitCategory::Location, &lower);
                }
                if let Some((room_key, door_id)) = split_pif_mine_location(rest) {
                    if let Some(t) = index.locations.get(room_key).or_else(|| {
                        SaveContentLookupIndex::match_uid_prefix(&index.all_uids, room_key)
                    }) {
                        acc.hit_installed(t, HitCategory::Location, room_key);
                    } else if let Some(sk) = index
                        .uninstalled_entity_keys
                        .get(room_key)
                        .map(String::as_str)
                        .or_else(|| {
                            SaveContentLookupIndex::match_uninstalled_uid(
                                &index.uninstalled_uids,
                                room_key,
                            )
                        })
                    {
                        acc.hit_uninstalled(sk, HitCategory::Location, room_key);
                    }
                    if let Some(door) = door_id.filter(|d| !d.is_empty()) {
                        let door_item_key = format!("dlx.pif_door_{door}");
                        if let Some(t) = index
                            .items
                            .get(door)
                            .or_else(|| index.items.get(&door_item_key))
                            .or_else(|| {
                                SaveContentLookupIndex::match_uid_prefix(&index.all_uids, door)
                            })
                        {
                            acc.hit_installed(t, HitCategory::Item, door);
                        }
                    }
                    return;
                }
            }
            // PIF 房间 uniqueName 形如 `pif_<roomkey>_<guid>`，同时尝试截去末段 UUID 后缀
            let pif_base = if lower.starts_with("pif_") {
                lower.rsplit_once('_').map(|(head, _)| head)
            } else {
                None
            };
            let hit = index
                .locations
                .get(&lower)
                .or_else(|| pif_base.and_then(|b| index.locations.get(b)))
                .or_else(|| SaveContentLookupIndex::match_uid_prefix(&index.all_uids, &lower));
            if let Some(t) = hit {
                acc.hit_installed(t, HitCategory::Location, &lower);
            } else if let Some(sk) = index
                .uninstalled_entity_keys
                .get(&lower)
                .map(String::as_str)
                .or_else(|| {
                    pif_base.and_then(|b| index.uninstalled_entity_keys.get(b).map(String::as_str))
                })
                .or_else(|| {
                    SaveContentLookupIndex::match_uninstalled_uid(&index.uninstalled_uids, &lower)
                })
            {
                acc.hit_uninstalled(sk, HitCategory::Location, &lower);
            }
        }
        CaptureKind::NpcName | CaptureKind::FriendshipKey => {
            let lower = trimmed.to_ascii_lowercase();
            if let Some(t) = index
                .npcs
                .get(&lower)
                .or_else(|| SaveContentLookupIndex::match_uid_prefix(&index.all_uids, &lower))
            {
                acc.hit_installed(t, HitCategory::Npc, &lower);
            } else if let Some(sk) = index
                .uninstalled_entity_keys
                .get(&lower)
                .map(String::as_str)
                .or_else(|| {
                    SaveContentLookupIndex::match_uninstalled_uid(&index.uninstalled_uids, &lower)
                })
            {
                acc.hit_uninstalled(sk, HitCategory::Npc, &lower);
            }
        }
        CaptureKind::BuildingType => {
            let lower = trimmed.to_ascii_lowercase();
            if let Some(t) = index
                .buildings
                .get(&lower)
                .or_else(|| SaveContentLookupIndex::match_uid_prefix(&index.all_uids, &lower))
            {
                acc.hit_installed(t, HitCategory::Building, &lower);
            } else if let Some(sk) = index
                .uninstalled_entity_keys
                .get(&lower)
                .map(String::as_str)
                .or_else(|| {
                    SaveContentLookupIndex::match_uninstalled_uid(&index.uninstalled_uids, &lower)
                })
            {
                acc.hit_uninstalled(sk, HitCategory::Building, &lower);
            }
        }
        CaptureKind::ItemId => {
            let stripped = strip_qualified_prefix(trimmed);
            if stripped.is_empty()
                || stripped
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b == b'-' || b == b'+')
            {
                return;
            }
            let lower = stripped.to_ascii_lowercase();
            if let Some(t) = index.items.get(&lower) {
                acc.hit_installed(t, HitCategory::Item, &lower);
            } else if let Some(t) = index.crops.get(&lower) {
                acc.hit_installed(t, HitCategory::Crop, &lower);
            } else if let Some(t) =
                SaveContentLookupIndex::match_uid_prefix(&index.all_uids, &lower)
            {
                acc.hit_installed(t, HitCategory::Item, &lower);
            } else if let Some(sk) = index
                .uninstalled_entity_keys
                .get(&lower)
                .map(String::as_str)
                .or_else(|| {
                    SaveContentLookupIndex::match_uninstalled_uid(&index.uninstalled_uids, &lower)
                })
            {
                acc.hit_uninstalled(sk, HitCategory::Item, &lower);
            }
        }
        CaptureKind::CropOrTree | CaptureKind::ModDataCustomBushValue => {
            let stripped = strip_qualified_prefix(trimmed);
            if stripped.is_empty()
                || stripped
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b == b'-' || b == b'+')
            {
                return;
            }
            let lower = stripped.to_ascii_lowercase();
            if let Some(t) = index.crops.get(&lower) {
                acc.hit_installed(t, HitCategory::Crop, &lower);
            } else if let Some(t) = index.items.get(&lower) {
                acc.hit_installed(t, HitCategory::Crop, &lower);
            } else if let Some(t) =
                SaveContentLookupIndex::match_uid_prefix(&index.all_uids, &lower)
            {
                acc.hit_installed(t, HitCategory::Crop, &lower);
            } else if let Some(sk) = index
                .uninstalled_entity_keys
                .get(&lower)
                .map(String::as_str)
                .or_else(|| {
                    SaveContentLookupIndex::match_uninstalled_uid(&index.uninstalled_uids, &lower)
                })
            {
                acc.hit_uninstalled(sk, HitCategory::Crop, &lower);
            }
        }
        CaptureKind::AnimalOrPet => {
            let lower = trimmed.to_ascii_lowercase();
            if let Some(t) = index
                .animals
                .get(&lower)
                .or_else(|| SaveContentLookupIndex::match_uid_prefix(&index.all_uids, &lower))
            {
                acc.hit_installed(t, HitCategory::Animal, &lower);
            } else if let Some(sk) = index
                .uninstalled_entity_keys
                .get(&lower)
                .map(String::as_str)
                .or_else(|| {
                    SaveContentLookupIndex::match_uninstalled_uid(&index.uninstalled_uids, &lower)
                })
            {
                acc.hit_uninstalled(sk, HitCategory::Animal, &lower);
            }
        }
        CaptureKind::ModDataKey => {
            let lower = trimmed.to_ascii_lowercase();
            *last_mod_data_is_custom_bush = lower == "furyx639.custombush/id";
            // 规则 3：<modData> 严格限制在 adds_to_save == true 的套件内，绝不误报 Automate 等辅助模组
            if let Some(t) =
                SaveContentLookupIndex::match_uid_prefix(&index.adds_to_save_uids, &lower)
            {
                acc.hit_installed(t, HitCategory::ModData, &lower);
            }
        }
    }
}

/// S5：流式 XML 扫描执行状态（区分正常扫完、触发安全上限放行与后台取消）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum XmlScanStatus {
    Completed,
    LimitExceeded,
    Cancelled,
}

/// 在不超过 `cap` 字节且遵循 UTF-8 字符边界的前提下向 `dst` 追加字符串
fn push_capped_str(dst: &mut String, src: &str, cap: usize) {
    if dst.len() >= cap || src.is_empty() {
        return;
    }
    let remain = cap - dst.len();
    if src.len() <= remain {
        dst.push_str(src);
        return;
    }
    let mut end = remain;
    while end > 0 && !src.is_char_boundary(end) {
        end -= 1;
    }
    if end > 0 {
        dst.push_str(&src[..end]);
    }
}

/// 在不超过 `cap` 字节的前提下向 `dst` 追加单个字符
fn push_capped_char(dst: &mut String, ch: char, cap: usize) {
    if dst.len() + ch.len_utf8() <= cap {
        dst.push(ch);
    }
}

/// 对任意 XML 流（主存档 XML 文件或 `spacecore-serialization.json` 中的内嵌 XML 片段）执行单趟流式扫描。
fn scan_xml_stream<R: BufRead>(
    reader_in: R,
    index: &SaveContentLookupIndex,
    acc: &mut SaveScanAccumulator,
) -> AppResult<XmlScanStatus> {
    scan_xml_stream_with_limits(
        reader_in,
        index,
        acc,
        MAX_SAVE_XML_BYTES,
        MAX_XML_STACK_DEPTH,
        None,
    )
}

#[cfg(test)]
pub(crate) fn test_scan_xml_bytes_with_limits(
    xml: &[u8],
    max_bytes: u64,
    max_stack: usize,
) -> AppResult<XmlScanStatus> {
    let idx = SaveContentLookupIndex {
        all_uids: HashMap::new(),
        all_uids_underscore: HashMap::new(),
        adds_to_save_uids: HashMap::new(),
        locations: HashMap::new(),
        npcs: HashMap::new(),
        buildings: HashMap::new(),
        items: HashMap::new(),
        crops: HashMap::new(),
        farms: HashMap::new(),
        animals: HashMap::new(),
        uninstalled_uids: HashMap::new(),
        uninstalled_uids_underscore: HashMap::new(),
        uninstalled_entity_keys: HashMap::new(),
    };
    let mut acc = SaveScanAccumulator::default();
    let limited = std::io::Read::take(std::io::Cursor::new(xml), max_bytes.saturating_add(1));
    let reader = std::io::BufReader::new(limited);
    scan_xml_stream_with_limits(reader, &idx, &mut acc, max_bytes, max_stack, None)
}

#[cfg(test)]
pub(crate) fn test_push_capped_str(input: &str) -> String {
    let mut buf = String::new();
    push_capped_str(&mut buf, input, MAX_XML_TEXT_BUF_BYTES);
    buf
}

/// 带体积/深度/文本上限与可选取消信号的流式 XML 扫描（供主扫描与 S5 单元测试复用）。
fn scan_xml_stream_with_limits<R: BufRead>(
    reader_in: R,
    index: &SaveContentLookupIndex,
    acc: &mut SaveScanAccumulator,
    max_bytes: u64,
    max_stack: usize,
    cancel: Option<&AtomicBool>,
) -> AppResult<XmlScanStatus> {
    let mut reader = Reader::from_reader(reader_in);
    reader.config_mut().check_end_names = false;
    reader.config_mut().trim_text(false);

    let mut buf = Vec::with_capacity(8192);
    let mut stack: Vec<XmlTag> = Vec::with_capacity(32);
    let mut text_buf = String::with_capacity(128);
    let mut active_capture: Option<CaptureKind> = None;
    let mut last_mod_data_is_custom_bush = false;
    let mut events_seen: u32 = 0;

    loop {
        events_seen = events_seen.wrapping_add(1);
        if events_seen & 0xFF == 0 && cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Ok(XmlScanStatus::Cancelled);
        }
        buf.clear();
        let prev_pos = reader.buffer_position();
        match reader.read_event_into(&mut buf) {
            Ok(ev) => {
                let cur_pos = reader.buffer_position();
                if cur_pos > max_bytes
                    || cur_pos.saturating_sub(prev_pos) > MAX_XML_EVENT_BUF_BYTES as u64
                {
                    return Ok(XmlScanStatus::LimitExceeded);
                }
                match ev {
                    Event::Start(e) => {
                        if stack.len() >= max_stack {
                            return Ok(XmlScanStatus::LimitExceeded);
                        }
                        let tag_name = e.local_name().into_inner();
                        inspect_xsi_type_attr(&e, tag_name, index, acc);
                        let slot =
                            classify_open_tag(tag_name, &stack, last_mod_data_is_custom_bush);
                        if matches!(slot, XmlTag::MapItem) {
                            last_mod_data_is_custom_bush = false;
                        }
                        if let XmlTag::Capture(kind) = slot {
                            active_capture = Some(kind);
                            text_buf.clear();
                        } else {
                            active_capture = None;
                        }
                        stack.push(slot);
                    }
                    Event::Empty(e) => {
                        let tag_name = e.local_name().into_inner();
                        inspect_xsi_type_attr(&e, tag_name, index, acc);
                    }
                    Event::Text(e) => {
                        if active_capture.is_some() {
                            push_capped_str(
                                &mut text_buf,
                                &e.xml10_content(),
                                MAX_XML_TEXT_BUF_BYTES,
                            );
                        }
                    }
                    Event::CData(e) => {
                        if active_capture.is_some() {
                            push_capped_str(
                                &mut text_buf,
                                &e.xml10_content(),
                                MAX_XML_TEXT_BUF_BYTES,
                            );
                        }
                    }
                    Event::GeneralRef(e) => {
                        if active_capture.is_some() {
                            if let Ok(Some(ch)) = e.resolve_char_ref() {
                                push_capped_char(&mut text_buf, ch, MAX_XML_TEXT_BUF_BYTES);
                            } else {
                                match e.xml10_content().as_ref() {
                                    "amp" => {
                                        push_capped_char(&mut text_buf, '&', MAX_XML_TEXT_BUF_BYTES)
                                    }
                                    "lt" => {
                                        push_capped_char(&mut text_buf, '<', MAX_XML_TEXT_BUF_BYTES)
                                    }
                                    "gt" => {
                                        push_capped_char(&mut text_buf, '>', MAX_XML_TEXT_BUF_BYTES)
                                    }
                                    "quot" => {
                                        push_capped_char(&mut text_buf, '"', MAX_XML_TEXT_BUF_BYTES)
                                    }
                                    "apos" => push_capped_char(
                                        &mut text_buf,
                                        '\'',
                                        MAX_XML_TEXT_BUF_BYTES,
                                    ),
                                    other => {
                                        push_capped_char(
                                            &mut text_buf,
                                            '&',
                                            MAX_XML_TEXT_BUF_BYTES,
                                        );
                                        push_capped_str(
                                            &mut text_buf,
                                            other,
                                            MAX_XML_TEXT_BUF_BYTES,
                                        );
                                        push_capped_char(
                                            &mut text_buf,
                                            ';',
                                            MAX_XML_TEXT_BUF_BYTES,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    Event::End(_) => {
                        if let Some(XmlTag::Capture(kind)) = stack.pop() {
                            if active_capture == Some(kind) && !text_buf.is_empty() {
                                match_captured_value(
                                    kind,
                                    &text_buf,
                                    index,
                                    acc,
                                    &mut last_mod_data_is_custom_bush,
                                );
                            }
                            text_buf.clear();
                            active_capture = None;
                        } else {
                            active_capture = None;
                        }
                    }
                    Event::Eof => break,
                    _ => {}
                }
            }
            Err(_) => {
                // 容错：遇到非致命 XML 异常直接结束当前片段扫描，不让单个损坏文件阻塞整库
                break;
            }
        }
    }

    Ok(XmlScanStatus::Completed)
}

/// 检查元素上的 `xsi:type` 属性（捕获 SpaceCore 自定义 C# 地点、建筑、物品子类）。
fn inspect_xsi_type_attr(
    e: &quick_xml::events::BytesStart<'_>,
    tag_name: &str,
    index: &SaveContentLookupIndex,
    acc: &mut SaveScanAccumulator,
) {
    let cat = match tag_name {
        "GameLocation" | "indoors" => HitCategory::Location,
        "Building" => HitCategory::Building,
        "NPC" | "Character" => HitCategory::Npc,
        "Item" | "Object" | "Furniture" | "Hat" | "Boots" | "Clothing" | "Ring" | "Tool"
        | "MeleeWeapon" | "Trinket" | "heldObject" => HitCategory::Item,
        "TerrainFeature" | "ResourceClump" => HitCategory::Crop,
        "FarmAnimal" => HitCategory::Animal,
        _ => return,
    };

    for attr in e.attributes().flatten() {
        let key_str = attr.key.into_inner();
        if key_str == "xsi:type" || key_str.ends_with(":type") {
            let val = attr
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| attr.value.into_owned());
            if let Some(t) = index.match_xsi_type(&val) {
                acc.hit_installed(t, cat, &val.to_ascii_lowercase());
            } else if let Some(sk) = index.match_uninstalled_xsi_type(&val) {
                acc.hit_uninstalled(sk, cat, &val.to_ascii_lowercase());
            }
            break;
        }
    }
}

/// 根据标签名与父级栈决定压栈类型（零堆分配）。
fn classify_open_tag(
    tag_name: &str,
    stack: &[XmlTag],
    last_mod_data_is_custom_bush: bool,
) -> XmlTag {
    let parent = stack.last().copied().unwrap_or(XmlTag::Other);
    match tag_name {
        "GameLocation" => XmlTag::GameLocation,
        "indoors" => XmlTag::Indoors,
        "characters" => XmlTag::Characters,
        "NPC" => XmlTag::Npc,
        "Character" if parent == XmlTag::Characters => XmlTag::Npc,
        "Building" => XmlTag::Building,
        "friendshipData" => XmlTag::FriendshipData,
        "modData" => XmlTag::ModData,
        "item" if matches!(parent, XmlTag::FriendshipData | XmlTag::ModData) => XmlTag::MapItem,
        "key" if parent == XmlTag::MapItem => XmlTag::MapKey,
        "value" if parent == XmlTag::MapItem => XmlTag::MapValue,
        "FarmAnimal" => XmlTag::FarmAnimal,
        "GiantCrop" => XmlTag::GiantCrop,
        "Bush" => XmlTag::Bush,
        "whichFarm" => XmlTag::Capture(CaptureKind::WhichFarm),
        "name" => match parent {
            XmlTag::GameLocation | XmlTag::Indoors => XmlTag::Capture(CaptureKind::LocationName),
            XmlTag::Npc => XmlTag::Capture(CaptureKind::NpcName),
            _ => XmlTag::Other,
        },
        "uniqueName" if matches!(parent, XmlTag::GameLocation | XmlTag::Indoors) => {
            XmlTag::Capture(CaptureKind::LocationUniqueName)
        }
        "spouse" => XmlTag::Capture(CaptureKind::NpcName),
        "buildingType" => XmlTag::Capture(CaptureKind::BuildingType),
        "itemId" | "QualifiedItemId" | "preservedParentSheetIndex" | "wallpaperId" | "floorId" => {
            XmlTag::Capture(CaptureKind::ItemId)
        }
        "seedIndex" | "netSeedIndex" | "indexOfHarvest" | "treeId" | "treeType" | "cropId"
        | "whichCrop" => XmlTag::Capture(CaptureKind::CropOrTree),
        "id" if matches!(parent, XmlTag::GiantCrop | XmlTag::Bush) => {
            XmlTag::Capture(CaptureKind::CropOrTree)
        }
        "type" if parent == XmlTag::FarmAnimal => XmlTag::Capture(CaptureKind::AnimalOrPet),
        "petType" | "whichBreed" => XmlTag::Capture(CaptureKind::AnimalOrPet),
        "string" => {
            let n = stack.len();
            if n >= 3 && stack[n - 2] == XmlTag::MapItem {
                match (stack[n - 3], stack[n - 1]) {
                    (XmlTag::FriendshipData, XmlTag::MapKey) => {
                        XmlTag::Capture(CaptureKind::FriendshipKey)
                    }
                    (XmlTag::ModData, XmlTag::MapKey) => XmlTag::Capture(CaptureKind::ModDataKey),
                    (XmlTag::ModData, XmlTag::MapValue) if last_mod_data_is_custom_bush => {
                        XmlTag::Capture(CaptureKind::ModDataCustomBushValue)
                    }
                    _ => XmlTag::Other,
                }
            } else {
                XmlTag::Other
            }
        }
        _ => XmlTag::Other,
    }
}

/// 扫描同目录下的 `spacecore-serialization*.json`：提取内嵌 XML 字符串送入同一流式 XML 扫描器。
fn scan_spacecore_json_file(
    path: &Path,
    index: &SaveContentLookupIndex,
    acc: &mut SaveScanAccumulator,
) {
    let lp = long_path(path);
    let Ok(meta) = lp.symlink_metadata() else {
        return;
    };
    if link(&meta) || !meta.is_file() || meta.len() <= 2 || meta.len() > MAX_SPACECORE_JSON_BYTES {
        return;
    }
    let Ok(bytes) = fs::read(&lp) else {
        return;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
        return;
    };
    walk_spacecore_json(&val, index, acc);
}

fn walk_spacecore_json(val: &Value, index: &SaveContentLookupIndex, acc: &mut SaveScanAccumulator) {
    match val {
        Value::String(s) => {
            if s.contains('<') {
                let _ = scan_xml_stream(Cursor::new(s.as_bytes()), index, acc);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                walk_spacecore_json(item, index, acc);
            }
        }
        Value::Object(map) => {
            for (_k, v) in map {
                walk_spacecore_json(v, index, acc);
            }
        }
        _ => {}
    }
}

/// 定位存档主 XML 文件与 SpaceCore 附属文件并采集轻量磁盘指纹。
fn inspect_save_fingerprint(save_dir: &Path, save_folder: &str) -> SaveFileFingerprint {
    let mut fp = SaveFileFingerprint::default();

    // 优先 `<save_dir>/<save_folder>`；若不存在则回退查找同目录内最大的非 SaveGameInfo XML 文件
    let primary = save_dir.join(save_folder);
    let main_path = if long_path(&primary)
        .symlink_metadata()
        .is_ok_and(|m| !link(&m) && m.is_file())
    {
        Some(primary)
    } else {
        fs::read_dir(long_path(save_dir))
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = txt(e.file_name());
                let lower = name.to_ascii_lowercase();
                if lower == "savegameinfo"
                    || lower.ends_with("_old")
                    || lower.ends_with(".json")
                    || lower.ends_with(".bak")
                {
                    return None;
                }
                let m = e.metadata().ok()?;
                if !m.is_file() {
                    return None;
                }
                Some((m.len(), save_dir.join(name)))
            })
            .max_by_key(|(sz, _)| *sz)
            .map(|(_, p)| p)
    };

    if let Some(p) = main_path {
        if let Ok(m) = long_path(&p).symlink_metadata() {
            if !link(&m) && m.is_file() {
                fp.main_size_bytes = m.len();
                if let Ok(t) = m.modified() {
                    fp.main_mtime_ns = t
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    fp.main_mtime_rfc3339 =
                        Some(chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
                }
                fp.main_file = Some(p);
            }
        }
    }

    let sc = save_dir.join("spacecore-serialization.json");
    let sc_farmer = save_dir.join("spacecore-serialization-farmer.json");
    let mut sc_mtime = 0u128;
    let mut sc_size = 0u64;
    if let Ok(m) = long_path(&sc).symlink_metadata() {
        if !link(&m) && m.is_file() {
            sc_size = sc_size.saturating_add(m.len());
            if let Ok(t) = m.modified() {
                sc_mtime ^= t
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
            }
            fp.spacecore_file = Some(sc);
        }
    }
    if let Ok(m) = long_path(&sc_farmer).symlink_metadata() {
        if !link(&m) && m.is_file() {
            sc_size = sc_size.saturating_add(m.len());
            if let Ok(t) = m.modified() {
                sc_mtime ^= t
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
                    .rotate_left(17);
            }
            fp.spacecore_farmer_file = Some(sc_farmer);
        }
    }
    fp.spacecore_mtime_ns = sc_mtime;
    fp.spacecore_size_bytes = sc_size;
    fp
}

fn cache_matches(
    entry: &SaveScanCacheEntry,
    fp: &SaveFileFingerprint,
    save_content_fp: &str,
) -> bool {
    entry.schema_version == CACHE_SCHEMA_VERSION
        && entry.main_mtime_ns == fp.main_mtime_ns
        && entry.main_size_bytes == fp.main_size_bytes
        && entry.spacecore_mtime_ns == fp.spacecore_mtime_ns
        && entry.spacecore_size_bytes == fp.spacecore_size_bytes
        && entry.save_content_fingerprint == save_content_fp
}

/// 对单个存档执行流式主 XML + SpaceCore JSON 扫描，产出持久化缓存条目。
/// 若文件超过 512 MiB 或触发安全深度上限，按无法检查处理（返回空命中列表以放行）。
fn scan_single_save(
    save_folder: &str,
    fp: &SaveFileFingerprint,
    save_guard_fp: &str,
    index: &SaveContentLookupIndex,
    cancel: Option<&AtomicBool>,
) -> AppResult<SaveScanCacheEntry> {
    let empty_entry = || SaveScanCacheEntry {
        schema_version: CACHE_SCHEMA_VERSION,
        save_folder: save_folder.to_owned(),
        main_mtime_ns: fp.main_mtime_ns,
        main_size_bytes: fp.main_size_bytes,
        spacecore_mtime_ns: fp.spacecore_mtime_ns,
        spacecore_size_bytes: fp.spacecore_size_bytes,
        save_content_fingerprint: save_guard_fp.to_owned(),
        scanned_save_mtime: fp.main_mtime_rfc3339.clone(),
        scanned_at: now(),
        hits: Vec::new(),
        uninstalled_hits: Vec::new(),
    };

    if fp.main_size_bytes > MAX_SAVE_XML_BYTES {
        return Ok(empty_entry());
    }

    let mut acc = SaveScanAccumulator::default();
    if let Some(main_path) = &fp.main_file {
        let file = fs::File::open(long_path(main_path))?;
        let limited = file.take(MAX_SAVE_XML_BYTES.saturating_add(1));
        let reader = BufReader::with_capacity(256 << 10, limited);
        match scan_xml_stream_with_limits(
            reader,
            index,
            &mut acc,
            MAX_SAVE_XML_BYTES,
            MAX_XML_STACK_DEPTH,
            cancel,
        )? {
            XmlScanStatus::Completed => {}
            XmlScanStatus::LimitExceeded => return Ok(empty_entry()),
            XmlScanStatus::Cancelled => {
                return Err(AppError::new("CANCELLED", "后台存档扫描已取消"));
            }
        }
    }
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(AppError::new("CANCELLED", "后台存档扫描已取消"));
    }
    if let Some(sc_path) = &fp.spacecore_file {
        scan_spacecore_json_file(sc_path, index, &mut acc);
    }
    if let Some(sc_farmer) = &fp.spacecore_farmer_file {
        scan_spacecore_json_file(sc_farmer, index, &mut acc);
    }
    let (hits, uninstalled_hits) = acc.into_hits();
    Ok(SaveScanCacheEntry {
        schema_version: CACHE_SCHEMA_VERSION,
        save_folder: save_folder.to_owned(),
        main_mtime_ns: fp.main_mtime_ns,
        main_size_bytes: fp.main_size_bytes,
        spacecore_mtime_ns: fp.spacecore_mtime_ns,
        spacecore_size_bytes: fp.spacecore_size_bytes,
        save_content_fingerprint: save_guard_fp.to_owned(),
        scanned_save_mtime: fp.main_mtime_rfc3339.clone(),
        scanned_at: now(),
        hits,
        uninstalled_hits,
    })
}

// ─────────────────────── 文案合成、多组件依赖展开与最终条目装配 ───────────────────────

#[derive(Clone, Copy, Default)]
struct HitCounts {
    farm: u32,
    location: u32,
    npc: u32,
    building: u32,
    item: u32,
    crop: u32,
    animal: u32,
    mod_data: u32,
}

impl From<&ScannedSuiteHit> for HitCounts {
    fn from(h: &ScannedSuiteHit) -> Self {
        Self {
            farm: h.farm_count,
            location: h.location_count,
            npc: h.npc_count,
            building: h.building_count,
            item: h.item_count,
            crop: h.crop_count,
            animal: h.animal_count,
            mod_data: h.mod_data_hits,
        }
    }
}

impl From<&ScannedUninstalledHit> for HitCounts {
    fn from(h: &ScannedUninstalledHit) -> Self {
        Self {
            farm: h.farm_count,
            location: h.location_count,
            npc: h.npc_count,
            building: h.building_count,
            item: h.item_count,
            crop: h.crop_count,
            animal: h.animal_count,
            mod_data: h.mod_data_hits,
        }
    }
}

fn format_evidence_zh(c: HitCounts, required_uids: &[String]) -> Option<String> {
    let mut parts = Vec::new();
    if c.farm > 0 {
        parts.push(format!("{} 种农场地图", c.farm));
    }
    if c.location > 0 {
        parts.push(format!("{} 处地点", c.location));
    }
    if c.npc > 0 {
        parts.push(format!("{} 位角色", c.npc));
    }
    if c.building > 0 {
        parts.push(format!("{} 座建筑", c.building));
    }
    if c.item > 0 {
        parts.push(format!("{} 种物品", c.item));
    }
    if c.crop > 0 {
        parts.push(format!("{} 种作物或果树", c.crop));
    }
    if c.animal > 0 {
        parts.push(format!("{} 种动物或宠物", c.animal));
    }
    if !parts.is_empty() {
        return Some(format!("存档中含 {}", parts.join("、")));
    }
    if c.mod_data > 0 {
        if required_uids
            .iter()
            .any(|u| u.eq_ignore_ascii_case("bcmpinc.WearMoreRings"))
        {
            return Some("存档 modData 中检测到额外戒指栏数据".into());
        }
        return Some("存档 modData 中检测到该模组持久化数据".into());
    }
    None
}

fn synthetic_save_content_from_hit(hit: &ScannedSuiteHit) -> Vec<SaveContentEntry> {
    let mut out = Vec::new();
    if hit.farm_count > 0 {
        out.push(SaveContentEntry {
            category: "farms".into(),
            label_zh: "农场类型".into(),
            count: hit.farm_count as u64,
            summary_zh: format!("使用自定义农场类型（{} 种）", hit.farm_count),
            examples: Vec::new(),
        });
    }
    if hit.location_count > 0 {
        out.push(SaveContentEntry {
            category: "locations".into(),
            label_zh: "地点".into(),
            count: hit.location_count as u64,
            summary_zh: format!("存档中含 {} 处自定义地点", hit.location_count),
            examples: Vec::new(),
        });
    }
    if hit.npc_count > 0 {
        out.push(SaveContentEntry {
            category: "npcs".into(),
            label_zh: "角色".into(),
            count: hit.npc_count as u64,
            summary_zh: format!("存档中含 {} 位自定义角色", hit.npc_count),
            examples: Vec::new(),
        });
    }
    if hit.building_count > 0 {
        out.push(SaveContentEntry {
            category: "buildings".into(),
            label_zh: "建筑".into(),
            count: hit.building_count as u64,
            summary_zh: format!("存档中含 {} 种自定义建筑", hit.building_count),
            examples: Vec::new(),
        });
    }
    if hit.item_count > 0 {
        out.push(SaveContentEntry {
            category: "items".into(),
            label_zh: "物品".into(),
            count: hit.item_count as u64,
            summary_zh: format!("存档中含 {} 种自定义物品", hit.item_count),
            examples: Vec::new(),
        });
    }
    if hit.crop_count > 0 {
        out.push(SaveContentEntry {
            category: "crops".into(),
            label_zh: "作物或果树".into(),
            count: hit.crop_count as u64,
            summary_zh: format!("存档中含 {} 种自定义作物或果树", hit.crop_count),
            examples: Vec::new(),
        });
    }
    if hit.animal_count > 0 {
        out.push(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: hit.animal_count as u64,
            summary_zh: format!("存档中含 {} 种自定义动物或宠物", hit.animal_count),
            examples: Vec::new(),
        });
    }
    if out.is_empty() && hit.mod_data_hits > 0 {
        out.push(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: hit.mod_data_hits as u64,
            summary_zh: "在存档中写入了持久化数据".into(),
            examples: Vec::new(),
        });
    }
    out
}

fn summary_zh_from_entries(entries: &[SaveContentEntry]) -> String {
    let parts: Vec<&str> = entries
        .iter()
        .map(|e| e.summary_zh.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        "往存档里新增过自定义物品、地点、建筑或角色".into()
    } else {
        parts.join("；")
    }
}

fn consequence_zh_from_entries(entries: &[SaveContentEntry], suite: Option<&ModSuite>) -> String {
    // 若套件命中纯 C# 静态兜底表且无其他大类，直接复用精确后果句
    if let Some(s) = suite {
        let fallbacks: Vec<SaveContentEntry> = s
            .components
            .iter()
            .filter_map(|c| save_content::csharp_static_fallback(&c.unique_id.to_ascii_lowercase()))
            .collect();
        if !fallbacks.is_empty() && entries.len() <= fallbacks.len() {
            return fallbacks
                .into_iter()
                .map(|f| f.summary_zh)
                .collect::<Vec<_>>()
                .join("；");
        }
    }

    let has = |cat: &str| entries.iter().any(|e| e.category == cat);
    let mut parts = Vec::new();
    if has("farms") {
        parts.push("农场地形与布局可能错乱");
    }
    if has("items") || has("crops") {
        parts.push("自定义物品或作物会变成错误物品或消失");
    }
    if has("buildings") {
        parts.push("自定义建筑及内部物品会消失");
    }
    if has("locations") {
        parts.push("自定义地图与室内布置无法加载");
    }
    if has("npcs") {
        parts.push("新增角色及好感度事件会缺失");
    }

    if parts.is_empty() {
        if let Some(other) = entries
            .iter()
            .find(|e| e.category == "other" && e.summary_zh.contains("可能"))
        {
            return other.summary_zh.clone();
        }
        return "缺少该模组时，存档里的自定义物品、建筑、角色或地图内容在睡觉存档后可能永久丢失"
            .into();
    }

    format!(
        "缺少该模组时，{}；睡觉存档后这些改动可能永久丢失",
        parts.join("，")
    )
}

/// 规则 6：按「存档实际命中的子组件 + 同套件内 IsRequired 依赖闭包」生成 `required_unique_ids`。
fn resolve_required_unique_ids(suite: &ModSuite, matched_comp_uids: &[String]) -> Vec<String> {
    let comp_by_lower: HashMap<String, &ModComponent> = suite
        .components
        .iter()
        .filter(|c| !c.is_builtin)
        .map(|c| (c.unique_id.to_ascii_lowercase(), c))
        .collect();

    let mut required_lower: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();

    for uid in matched_comp_uids {
        let lower = uid.to_ascii_lowercase();
        if comp_by_lower.contains_key(&lower) && required_lower.insert(lower.clone()) {
            queue.push_back(lower);
        }
    }

    // 兜底：若命中记录未关联到具体子组件（极少数纯历史条目），选套件核心组件
    if required_lower.is_empty() {
        if suite.components.len() == 1 {
            if let Some(c) = suite.components.first() {
                let lower = c.unique_id.to_ascii_lowercase();
                required_lower.insert(lower.clone());
                queue.push_back(lower);
            }
        } else {
            let any_eff_enabled = suite
                .components
                .iter()
                .any(|x| !x.is_builtin && x.enabled && !x.parent_disabled);
            for c in &suite.components {
                let eff_enabled = c.enabled && !c.parent_disabled;
                if !c.is_builtin && (eff_enabled || !any_eff_enabled) {
                    let lower = c.unique_id.to_ascii_lowercase();
                    if required_lower.insert(lower.clone()) {
                        queue.push_back(lower);
                    }
                }
            }
        }
    }

    // 同套件必需依赖闭包（如 SVE CP -> SVECode）
    while let Some(cur_lower) = queue.pop_front() {
        let Some(comp) = comp_by_lower.get(&cur_lower) else {
            continue;
        };
        for dep in &comp.dependencies {
            if dep.is_required || dep.is_content_pack_for {
                let dep_lower = dep.unique_id.to_ascii_lowercase();
                if comp_by_lower.contains_key(&dep_lower)
                    && required_lower.insert(dep_lower.clone())
                {
                    queue.push_back(dep_lower);
                }
            }
        }
    }

    required_lower
        .into_iter()
        .filter_map(|lower| comp_by_lower.get(&lower).map(|c| c.unique_id.clone()))
        .collect()
}

/// 检查 `required_unique_ids` 在套件中的当前有效启用态与父级停用状态。
fn evaluate_suite_enabled_state(suite: &ModSuite, required_uids: &[String]) -> (bool, bool) {
    if required_uids.is_empty() {
        return (false, suite.parent_disabled);
    }
    let mut all_enabled = true;
    let mut any_parent_disabled = false;
    for uid in required_uids {
        let matching: Vec<&ModComponent> = suite
            .components
            .iter()
            .filter(|c| c.unique_id.eq_ignore_ascii_case(uid))
            .collect();
        if matching.is_empty() {
            all_enabled = false;
            continue;
        }
        let active_copy = matching.iter().any(|c| c.enabled && !c.parent_disabled);
        if !active_copy {
            all_enabled = false;
        }
        if matching.iter().any(|c| c.parent_disabled) {
            any_parent_disabled = true;
        }
    }
    (all_enabled, any_parent_disabled)
}

fn build_mod_snapshot(
    suite: &ModSuite,
    override_entries: Option<&[SaveContentEntry]>,
) -> ModMetadataSnapshot {
    let entries = if !suite.save_content.is_empty() {
        suite.save_content.clone()
    } else {
        override_entries.map(|s| s.to_vec()).unwrap_or_default()
    };
    let summary_zh = summary_zh_from_entries(&entries);
    let consequence_zh = consequence_zh_from_entries(&entries, Some(suite));
    let known_unique_ids: Vec<String> = suite
        .components
        .iter()
        .filter(|c| !c.is_builtin)
        .map(|c| c.unique_id.clone())
        .collect();
    ModMetadataSnapshot {
        suite_key: suite.suite_key.clone(),
        display_name: suite.display_name.clone(),
        category: suite.category.clone(),
        known_unique_ids,
        save_content: entries,
        summary_zh,
        consequence_zh,
        updated_at: now(),
    }
}

/// 合并单存档的方案 B 扫描结果与方案 A 历史快照，生成统一排序的 `Vec<SaveUsedModItem>`。
fn assemble_used_mods(
    cache: &SaveScanCacheEntry,
    history: Option<&SaveHistoryEntry>,
    suite_map: &HashMap<&str, &ModSuite>,
    global_snapshots: &HashMap<String, ModMetadataSnapshot>,
) -> Vec<SaveUsedModItem> {
    let mut by_suite: BTreeMap<String, SaveUsedModItem> = BTreeMap::new();

    // 1. 方案 B 扫描命中的当前已安装套件
    for hit in &cache.hits {
        let Some(&suite) = suite_map.get(hit.suite_key.as_str()) else {
            // 套件刚被卸载但仍在旧扫描命中里：转由下方历史快照兜底
            if let Some(snap) = history
                .and_then(|h| {
                    h.recognized_mods
                        .get(&hit.suite_key)
                        .map(|r| &r.snapshot)
                        .or_else(|| h.csharp_fallback_mods.get(&hit.suite_key))
                })
                .or_else(|| global_snapshots.get(&hit.suite_key))
            {
                let evidence = format_evidence_zh(hit.into(), &snap.known_unique_ids);
                by_suite.insert(
                    hit.suite_key.clone(),
                    SaveUsedModItem {
                        suite_key: snap.suite_key.clone(),
                        display_name: snap.display_name.clone(),
                        category: snap.category.clone(),
                        required_unique_ids: snap.known_unique_ids.clone(),
                        installed: false,
                        currently_enabled: false,
                        parent_disabled: false,
                        source: if history.is_some_and(|h| {
                            h.recognized_mods.contains_key(&hit.suite_key)
                                || h.csharp_fallback_mods.contains_key(&hit.suite_key)
                        }) {
                            "both".into()
                        } else {
                            "save_scan".into()
                        },
                        save_content: snap.save_content.clone(),
                        save_evidence_zh: evidence,
                        consequence_zh: snap.consequence_zh.clone(),
                    },
                );
            }
            continue;
        };

        let required_unique_ids = resolve_required_unique_ids(suite, &hit.matched_comp_uids);
        let (currently_enabled, parent_disabled) =
            evaluate_suite_enabled_state(suite, &required_unique_ids);
        let save_content = if !suite.save_content.is_empty() {
            suite.save_content.clone()
        } else {
            synthetic_save_content_from_hit(hit)
        };
        let evidence = format_evidence_zh(hit.into(), &required_unique_ids);
        let consequence_zh = consequence_zh_from_entries(&save_content, Some(suite));
        let in_history = history.is_some_and(|h| {
            h.csharp_fallback_mods.contains_key(&hit.suite_key)
                || h.recognized_mods.contains_key(&hit.suite_key)
        });

        by_suite.insert(
            hit.suite_key.clone(),
            SaveUsedModItem {
                suite_key: suite.suite_key.clone(),
                display_name: suite.display_name.clone(),
                category: suite.category.clone(),
                required_unique_ids,
                installed: true,
                currently_enabled,
                parent_disabled,
                source: if in_history {
                    "both".into()
                } else {
                    "save_scan".into()
                },
                save_content,
                save_evidence_zh: evidence,
                consequence_zh,
            },
        );
    }

    // 2. 方案 B 通过历史键在 XML 中直接命中的已卸载模组
    for uhit in &cache.uninstalled_hits {
        if by_suite.contains_key(&uhit.suite_key) {
            continue;
        }
        let Some(snap) = history
            .and_then(|h| {
                h.recognized_mods
                    .get(&uhit.suite_key)
                    .map(|r| &r.snapshot)
                    .or_else(|| h.csharp_fallback_mods.get(&uhit.suite_key))
            })
            .or_else(|| global_snapshots.get(&uhit.suite_key))
        else {
            continue;
        };
        let evidence = format_evidence_zh(uhit.into(), &snap.known_unique_ids);
        by_suite.insert(
            uhit.suite_key.clone(),
            SaveUsedModItem {
                suite_key: snap.suite_key.clone(),
                display_name: snap.display_name.clone(),
                category: snap.category.clone(),
                required_unique_ids: snap.known_unique_ids.clone(),
                installed: false,
                currently_enabled: false,
                parent_disabled: false,
                source: "both".into(),
                save_content: snap.save_content.clone(),
                save_evidence_zh: evidence,
                consequence_zh: snap.consequence_zh.clone(),
            },
        );
    }

    // 3. 方案 A 补充：游戏退出记录的纯 C# 兜底模组（已安装未扫到键，或已卸载）
    if let Some(hist) = history {
        for (sk, snap) in &hist.csharp_fallback_mods {
            if let Some(existing) = by_suite.get_mut(sk) {
                if existing.source == "save_scan" {
                    existing.source = "both".into();
                }
                continue;
            }
            if let Some(&suite) = suite_map.get(sk.as_str()) {
                let csharp_uids: Vec<String> = suite
                    .components
                    .iter()
                    .filter(|c| {
                        save_content::csharp_static_fallback(&c.unique_id.to_ascii_lowercase())
                            .is_some()
                    })
                    .map(|c| c.unique_id.clone())
                    .collect();
                let required_unique_ids = resolve_required_unique_ids(suite, &csharp_uids);
                let (currently_enabled, parent_disabled) =
                    evaluate_suite_enabled_state(suite, &required_unique_ids);
                let entries = if !suite.save_content.is_empty() {
                    suite.save_content.clone()
                } else {
                    snap.save_content.clone()
                };
                let consequence_zh = consequence_zh_from_entries(&entries, Some(suite));
                by_suite.insert(
                    sk.clone(),
                    SaveUsedModItem {
                        suite_key: suite.suite_key.clone(),
                        display_name: suite.display_name.clone(),
                        category: suite.category.clone(),
                        required_unique_ids,
                        installed: true,
                        currently_enabled,
                        parent_disabled,
                        source: "manager_history".into(),
                        save_content: entries,
                        save_evidence_zh: Some("管家记录到上次游玩该存档时加载了此模组".into()),
                        consequence_zh,
                    },
                );
            } else {
                by_suite.insert(
                    sk.clone(),
                    SaveUsedModItem {
                        suite_key: snap.suite_key.clone(),
                        display_name: snap.display_name.clone(),
                        category: snap.category.clone(),
                        required_unique_ids: snap.known_unique_ids.clone(),
                        installed: false,
                        currently_enabled: false,
                        parent_disabled: false,
                        source: "manager_history".into(),
                        save_content: snap.save_content.clone(),
                        save_evidence_zh: Some(
                            "管家记录到此前游玩该存档时加载过此模组（现已卸载）".into(),
                        ),
                        consequence_zh: snap.consequence_zh.clone(),
                    },
                );
            }
        }

        // 若某此前已识别过的模组被彻底卸载，但本次扫描未携带样例键（例如首次卸载后或仅靠历史记录），
        // 依然在历史中保留提示直到重新进入并清干净为止（若已卸载且有样例键则优先由步骤 2 实扫确认）
        for (sk, rec) in &hist.recognized_mods {
            if by_suite.contains_key(sk) || suite_map.contains_key(sk.as_str()) {
                continue;
            }
            if rec.sample_entity_keys.is_empty() {
                by_suite.insert(
                    sk.clone(),
                    SaveUsedModItem {
                        suite_key: rec.snapshot.suite_key.clone(),
                        display_name: rec.snapshot.display_name.clone(),
                        category: rec.snapshot.category.clone(),
                        required_unique_ids: rec.required_unique_ids.clone(),
                        installed: false,
                        currently_enabled: false,
                        parent_disabled: false,
                        source: "manager_history".into(),
                        save_content: rec.snapshot.save_content.clone(),
                        save_evidence_zh: rec
                            .save_evidence_zh
                            .clone()
                            .or_else(|| Some("此前识别到该存档使用过此模组（现已卸载）".into())),
                        consequence_zh: rec.snapshot.consequence_zh.clone(),
                    },
                );
            }
        }
    }

    let mut out: Vec<SaveUsedModItem> = by_suite.into_values().collect();
    out.sort_by(|a, b| {
        // 优先级：已卸载 > 已停用 > 正常启用，组内按名称排序
        let rank = |m: &SaveUsedModItem| -> u8 {
            if !m.installed {
                0
            } else if !m.currently_enabled {
                1
            } else {
                2
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        })
    });
    out
}

fn to_file_mod(item: &SaveUsedModItem) -> SaveGuardFileMod {
    let mut categories: Vec<String> = Vec::new();
    for entry in &item.save_content {
        if !categories.contains(&entry.category) {
            categories.push(entry.category.clone());
        }
    }
    let display_name = if item.installed || item.display_name.contains("已卸载") {
        item.display_name.clone()
    } else {
        format!("{}（已卸载）", item.display_name)
    };
    SaveGuardFileMod {
        suite_key: item.suite_key.clone(),
        display_name,
        required_unique_ids: item.required_unique_ids.clone(),
        categories,
        summary_zh: summary_zh_from_entries(&item.save_content),
        consequence_zh: item.consequence_zh.clone(),
        save_evidence_zh: item.save_evidence_zh.clone(),
        source: item.source.clone(),
    }
}

fn read_existing_guard_doc(path: &Path) -> Option<SaveGuardFileDoc> {
    let lp = long_path(path);
    if !lp.is_file() {
        return None;
    }
    let bytes = fs::read(&lp).ok()?;
    serde_json::from_slice::<SaveGuardFileDoc>(&bytes).ok()
}

/// 原子写入 `save-guard.json`；除 `generatedAt` 外业务内容未变时不写盘，返回 `(wrote, effective_generated_at)`。
fn write_guard_doc_if_changed(path: &Path, mut doc: SaveGuardFileDoc) -> AppResult<(bool, String)> {
    if let Some(existing) = read_existing_guard_doc(path) {
        if existing.same_payload(&doc) {
            return Ok((false, existing.generated_at));
        }
    }
    let gen_at = now();
    doc.generated_at = gen_at.clone();
    let bytes = serde_json::to_vec_pretty(&doc)?;
    visual::atomic(path, &bytes)?;
    Ok((true, gen_at))
}

fn build_save_summary(
    sv: &SaveGameInfo,
    active_profile_id: Option<&str>,
    used_mods: Option<&[SaveUsedModItem]>,
    last_scanned_at: Option<String>,
) -> SaveGuardSaveSummary {
    let profile_mismatch = !sv.bound_profile_ids.is_empty()
        && !active_profile_id.is_some_and(|aid| sv.bound_profile_ids.iter().any(|bid| bid == aid));
    let bound_label = sv.bound_profile_names.join(" / ");

    let Some(mods) = used_mods else {
        let status_zh = if profile_mismatch {
            format!("等待扫描该存档模组；当前方案与绑定方案「{bound_label}」不一致")
        } else {
            "等待扫描该存档用到的模组".into()
        };
        return SaveGuardSaveSummary {
            save_folder: sv.folder_name.clone(),
            farm_name: sv.farm_name.clone(),
            farmer_name: sv.farmer_name.clone(),
            bound_profile_ids: sv.bound_profile_ids.clone(),
            bound_profile_names: sv.bound_profile_names.clone(),
            profile_mismatch,
            used_mod_count: 0,
            missing_mod_count: 0,
            uninstalled_mod_count: 0,
            missing_mod_names: Vec::new(),
            status_kind: "unscanned".into(),
            status_zh,
            last_scanned_at,
        };
    };

    let missing: Vec<&SaveUsedModItem> = mods.iter().filter(|m| !m.currently_enabled).collect();
    let missing_mod_count = missing.len() as u64;
    let uninstalled_mod_count = mods.iter().filter(|m| !m.installed).count() as u64;
    let missing_mod_names: Vec<String> = missing
        .iter()
        .take(5)
        .map(|m| m.display_name.clone())
        .collect();

    let status_kind = match (missing_mod_count > 0, profile_mismatch) {
        (true, true) => "both",
        (true, false) => "missing_mods",
        (false, true) => "profile_mismatch",
        (false, false) => "ok",
    }
    .to_owned();

    let status_zh = match status_kind.as_str() {
        "both" => format!(
            "当前缺少 {missing_mod_count} 个存档模组，且激活方案与绑定方案「{bound_label}」不一致"
        ),
        "missing_mods" => format!("当前缺少 {missing_mod_count} 个该存档用到的模组"),
        "profile_mismatch" => format!("当前激活方案与绑定方案「{bound_label}」不一致"),
        _ => "模组与方案均就绪".into(),
    };

    SaveGuardSaveSummary {
        save_folder: sv.folder_name.clone(),
        farm_name: sv.farm_name.clone(),
        farmer_name: sv.farmer_name.clone(),
        bound_profile_ids: sv.bound_profile_ids.clone(),
        bound_profile_names: sv.bound_profile_names.clone(),
        profile_mismatch,
        used_mod_count: mods.len() as u64,
        missing_mod_count,
        uninstalled_mod_count,
        missing_mod_names,
        status_kind,
        status_zh,
        last_scanned_at,
    }
}

fn builtin_version_supports_guard(version: &str) -> bool {
    !deps::newer(MIN_SAVE_GUARD_BUILTIN_VERSION, version)
}

// ─────────────────────── 方案 A：游戏退出落库与历史快照维护 ───────────────────────

fn load_all_snapshots(db: &db::Db) -> HashMap<String, ModMetadataSnapshot> {
    db.all::<ModMetadataSnapshot>("save_guard_mod_snapshots")
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.suite_key.clone(), s))
        .collect()
}

fn load_all_histories(db: &db::Db) -> HashMap<String, SaveHistoryEntry> {
    db.all::<SaveHistoryEntry>("save_guard_history")
        .unwrap_or_default()
        .into_iter()
        .map(|h| (h.save_folder.clone(), h))
        .collect()
}

fn collect_historical_entity_keys(
    histories: &HashMap<String, SaveHistoryEntry>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for h in histories.values() {
        for (sk, rec) in &h.recognized_mods {
            for k in &rec.sample_entity_keys {
                out.push((k.clone(), sk.clone()));
            }
        }
    }
    out
}

/// 将单次存档扫描中命中的已安装套件批量写入 `save_guard_mod_snapshots` 与该存档的 `save_guard_history`（单事务落盘避免逐条 fsync）。
fn persist_recognized_snapshots(
    db: &db::Db,
    save_folder: &str,
    cache: &SaveScanCacheEntry,
    suite_map: &HashMap<&str, &ModSuite>,
) {
    if cache.hits.is_empty() {
        return;
    }
    let mut history = db
        .get::<SaveHistoryEntry>("save_guard_history", save_folder)
        .ok()
        .flatten()
        .unwrap_or_else(|| SaveHistoryEntry {
            save_folder: save_folder.to_owned(),
            ..Default::default()
        });
    let ts = now();
    let mut snaps_to_write: Vec<ModMetadataSnapshot> = Vec::new();
    let mut changed = false;

    for hit in &cache.hits {
        let Some(&suite) = suite_map.get(hit.suite_key.as_str()) else {
            continue;
        };
        let synth = synthetic_save_content_from_hit(hit);
        let snap = build_mod_snapshot(suite, Some(&synth));
        let req_uids = resolve_required_unique_ids(suite, &hit.matched_comp_uids);
        let evidence = format_evidence_zh(hit.into(), &req_uids);
        let mut keys: BTreeSet<String> = history
            .recognized_mods
            .get(&hit.suite_key)
            .map(|r| r.sample_entity_keys.iter().cloned().collect())
            .unwrap_or_default();
        for k in &hit.sample_entity_keys {
            if keys.len() < MAX_SAMPLE_ENTITY_KEYS {
                keys.insert(k.clone());
            }
        }
        history.recognized_mods.insert(
            hit.suite_key.clone(),
            RecognizedModRecord {
                snapshot: snap.clone(),
                required_unique_ids: req_uids,
                save_evidence_zh: evidence,
                sample_entity_keys: keys.into_iter().collect(),
                last_seen_at: ts.clone(),
            },
        );
        snaps_to_write.push(snap);
        changed = true;
    }

    if changed {
        history.updated_at = ts;
        let _ = db.transaction(|| {
            for snap in &snaps_to_write {
                db.put("save_guard_mod_snapshots", &snap.suite_key, snap)?;
            }
            db.put("save_guard_history", save_folder, &history)
        });
    }
}

/// 判定某个历史模组条目在本次游戏启动上下文中是否处于「缺失（未全部启用加载）」状态
fn is_mod_missing_in_session(
    required_uids: &[String],
    suite_key: &str,
    ctx: &LaunchSaveGuardContext,
) -> bool {
    if !required_uids.is_empty() {
        !required_uids
            .iter()
            .all(|u| ctx.enabled_unique_ids.contains(&u.to_ascii_lowercase()))
    } else {
        !ctx.enabled_suite_keys.contains(suite_key)
    }
}

/// 方案 A + M5：在游戏退出解析读档行后（非二分排查期间），单事务更新模组元数据快照与各存档历史：
/// 1. 仅向真实保存过的档写入当次纯 C# 兜底模组，刷新已识别模组元数据快照；
/// 2. 若玩家在缺少某模组的状态下进了该存档且**真实存了档**（`modified_saves` 包含该存档，即 SaveGameInfo 时间变新且内容改变），
///    说明玩家已接受后果，自动从该存档历史中清掉该模组的 `csharp_fallback_mods` 与只靠 history 兜底（无实体样例键）的 `recognized_mods`；
/// 3. 若玩家选择「返回标题画面（不存档）」（mtime 未变），保留历史条目不变。
pub(crate) fn record_exit_save_history(
    root: &Path,
    loaded_saves: &[String],
    modified_saves: &HashSet<String>,
    ctx: Option<&LaunchSaveGuardContext>,
) {
    if loaded_saves.is_empty() {
        return;
    }
    let Ok(db) = db::Db::open(root) else {
        return;
    };
    // 闪退二分排查期间不记方案 A 历史，也不清历史
    if db
        .get::<Value>("bisect", "current")
        .ok()
        .flatten()
        .is_some()
    {
        return;
    }

    let ts = now();
    let mut snap_by_suite: HashMap<String, ModMetadataSnapshot> = load_all_snapshots(&db);
    let mut enabled_csharp: Vec<ModMetadataSnapshot> = Vec::new();

    if let Some(c) = ctx {
        // M3：整批 save_guard_mod_snapshots 写入合并进单个事务，避免逐条 FULL fsync 拖慢退出
        if !c.all_mod_snapshots.is_empty() {
            let _ = db.transaction(|| {
                for snap in &c.all_mod_snapshots {
                    db.put("save_guard_mod_snapshots", &snap.suite_key, snap)?;
                }
                Ok(())
            });
        }
        for snap in &c.all_mod_snapshots {
            snap_by_suite.insert(snap.suite_key.clone(), snap.clone());
        }
        enabled_csharp = c.enabled_csharp_fallbacks.clone();
    }

    let enabled_csharp_keys: HashSet<&str> = enabled_csharp
        .iter()
        .map(|s| s.suite_key.as_str())
        .collect();

    let mut histories_to_write: Vec<(String, SaveHistoryEntry)> = Vec::new();
    for folder in loaded_saves {
        if leaf(folder).is_err() {
            continue;
        }
        let saved = modified_saves.contains(folder);
        let mut history = db
            .get::<SaveHistoryEntry>("save_guard_history", folder)
            .ok()
            .flatten()
            .unwrap_or_else(|| SaveHistoryEntry {
                save_folder: folder.clone(),
                ..Default::default()
            });

        let mut changed = false;
        // 1. 错方案进档后直接返回标题不能污染此前的兜底记录。
        if saved {
            for fb in &enabled_csharp {
                history
                    .csharp_fallback_mods
                    .insert(fb.suite_key.clone(), fb.clone());
                changed = true;
            }
        }
        // 2. 给此前已扫描识别的模组补齐或刷新中文名与“加了什么”快照
        //    注意：若本次已真实存过档，旧 save_guard_cache 已过时，绝不把本次缺失的纯历史兜底条目重新插回来
        if let Ok(Some(cache)) = db.get::<SaveScanCacheEntry>("save_guard_cache", folder) {
            for hit in &cache.hits {
                if let Some(snap) = snap_by_suite.get(&hit.suite_key) {
                    let req_uids = if hit.matched_comp_uids.is_empty() {
                        snap.known_unique_ids.clone()
                    } else {
                        hit.matched_comp_uids.clone()
                    };
                    if saved
                        && hit.sample_entity_keys.is_empty()
                        && ctx.is_some_and(|c| {
                            is_mod_missing_in_session(&req_uids, &hit.suite_key, c)
                        })
                    {
                        continue;
                    }
                    let mut keys: BTreeSet<String> = history
                        .recognized_mods
                        .get(&hit.suite_key)
                        .map(|r| r.sample_entity_keys.iter().cloned().collect())
                        .unwrap_or_default();
                    for k in &hit.sample_entity_keys {
                        if keys.len() < MAX_SAMPLE_ENTITY_KEYS {
                            keys.insert(k.clone());
                        }
                    }
                    let evidence = format_evidence_zh(hit.into(), &snap.known_unique_ids);
                    history.recognized_mods.insert(
                        hit.suite_key.clone(),
                        RecognizedModRecord {
                            snapshot: snap.clone(),
                            required_unique_ids: req_uids,
                            save_evidence_zh: evidence,
                            sample_entity_keys: keys.into_iter().collect(),
                            last_seen_at: ts.clone(),
                        },
                    );
                    changed = true;
                }
            }
        }

        // 3. M5：若本次在缺少某些模组的状态下进档且真的存了档，清掉这些缺失模组的纯历史兜底记录
        //    （现有 XML 或 modData 实扫仍能找到证据的模组不受此规则影响，以实扫为准）
        if saved {
            if let Some(c) = ctx {
                let prev_fb_len = history.csharp_fallback_mods.len();
                history
                    .csharp_fallback_mods
                    .retain(|sk, _| enabled_csharp_keys.contains(sk.as_str()));
                if history.csharp_fallback_mods.len() != prev_fb_len {
                    changed = true;
                }

                let prev_rec_len = history.recognized_mods.len();
                history.recognized_mods.retain(|sk, rec| {
                    if !rec.sample_entity_keys.is_empty() {
                        // 带实体样例键的记录不走纯历史兜底，仅用于卸载后辅助实扫确认 XML 是否仍有残留
                        return true;
                    }
                    !is_mod_missing_in_session(&rec.required_unique_ids, sk, c)
                });
                if history.recognized_mods.len() != prev_rec_len {
                    changed = true;
                }
            }
        }

        if changed {
            history.updated_at = ts.clone();
            histories_to_write.push((folder.clone(), history));
        }
    }

    if !histories_to_write.is_empty() {
        let _ = db.transaction(|| {
            for (folder, history) in &histories_to_write {
                db.put("save_guard_history", folder, history)?;
            }
            Ok(())
        });
    }
}

/// 只排除可确认的纯贴图 CP 包。未知框架即使没有 adds_to_save 也会通过 all_uids 参与反查。
fn guard_component_fingerprint(mods_root: &Path, c: &ModComponent, adds: bool) -> Option<String> {
    use sha2::{Digest, Sha256};
    let framework = c
        .dependencies
        .iter()
        .find(|d| d.is_content_pack_for)
        .map(|d| d.unique_id.to_ascii_lowercase())
        .unwrap_or_default();
    let mut hash = Sha256::new();
    if let Ok(dir) = checked_existing(mods_root, &c.rel_path) {
        for name in ["manifest.json", "config.json"] {
            if let Ok(path) = checked(&dir, name) {
                if let Ok(digest) = app_update::sha256_file(&path) {
                    hash.update(digest.as_bytes());
                }
            }
        }
        let manifest = save_content::file_mtime_size(&dir, "manifest.json");
        hash.update(manifest.0.to_le_bytes());
        hash.update(manifest.1.to_le_bytes());
        if framework == "pathoschild.contentpatcher" {
            // 与反查索引使用同一套静态 Include 路径与安全限制；同大小、同时间戳替换也能识别。
            let docs = save_content::load_cp_docs(&dir);
            if !adds && docs.len() == 1 {
                let root = &docs[0].1;
                if scanner::field(root, "CustomLocations").is_null()
                    && scanner::field(root, "Changes")
                        .as_array()
                        .is_some_and(|changes| {
                            !changes.is_empty()
                                && changes.iter().all(|ch| {
                                    let action =
                                        scanner::field(ch, "Action").as_str().unwrap_or_default();
                                    let target = scanner::field(ch, "Target")
                                        .as_str()
                                        .unwrap_or_default()
                                        .to_ascii_lowercase();
                                    action.eq_ignore_ascii_case("EditImage")
                                        || (action.eq_ignore_ascii_case("Load")
                                            && (target.starts_with("portraits/")
                                                || target.starts_with("characters/"))
                                            && !target.contains(','))
                                })
                        })
                {
                    return None;
                }
            }
            for (rel, doc) in docs {
                hash.update(rel.as_bytes());
                hash.update(doc.to_string().as_bytes());
            }
        } else if framework == "spacechase0.jsonassets" {
            // JA 的实体定义分散在子目录中，避免使用包含汉化文件的整个目录大小。
            for entry in walkdir::WalkDir::new(long_path(&dir))
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|e| {
                    !e.file_name().eq_ignore_ascii_case("i18n")
                        && e.path().symlink_metadata().is_ok_and(|m| !link(&m))
                })
                .flatten()
                .filter(|e| {
                    e.file_type().is_file()
                        && e.path()
                            .extension()
                            .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                })
            {
                if let Ok(rel) = entry.path().strip_prefix(long_path(&dir)) {
                    let name = txt(rel);
                    let (mtime, len) = save_content::file_mtime_size(&dir, &name);
                    hash.update(name.as_bytes());
                    hash.update(mtime.to_le_bytes());
                    hash.update(len.to_le_bytes());
                }
            }
        } else {
            let (mtime, len) = save_content::file_mtime_size(&dir, "content.json");
            hash.update(mtime.to_le_bytes());
            hash.update(len.to_le_bytes());
        }
    }
    Some(format!(
        "{}:{}:{framework}:{};",
        c.unique_id,
        c.installed_version,
        app_update::sha256_finalize_hex(hash)
    ))
}

pub(crate) fn compute_save_guard_index_fingerprint(
    mods_root: &Path,
    suites: &[ModSuite],
) -> String {
    use sha2::{Digest, Sha256};
    let parts: Vec<_> = suites
        .par_iter()
        .filter(|s| {
            !save_content::is_smapi_or_builtin(s)
                && s.localization_mode != "standalone_translation_mod"
        })
        .filter_map(|s| {
            let keys: String = s
                .components
                .iter()
                .filter(|c| {
                    !c.is_builtin && !c.unique_id.to_ascii_lowercase().starts_with("smapi.")
                })
                .filter_map(|c| guard_component_fingerprint(mods_root, c, s.adds_to_save))
                .collect();
            (!keys.is_empty()).then(|| format!("{}:{}:{keys}", s.suite_key, s.adds_to_save))
        })
        .collect();
    let mut hash = Sha256::new();
    hash.update(txt(mods_root).as_bytes());
    for part in parts {
        hash.update(part.as_bytes());
    }
    format!("save_guard_fp_v3:{}", app_update::sha256_finalize_hex(hash))
}

// ─────────────────────── 后台线程预扫任务（不持 Engine 锁、不抢启游资源） ───────────────────────

struct BackgroundWarmJob {
    root: PathBuf,
    mods_dir: PathBuf,
    saves: Vec<SaveGameInfo>,
    suites: Vec<ModSuite>,
    custom_npcs: Vec<(String, String)>,
    save_content_fp: String,
    active_profile_id: Option<String>,
    active_profile_name: Option<String>,
    bisect_active: bool,
    builtin_dir: Option<PathBuf>,
    retry: Arc<AtomicBool>,
    app: Option<tauri::AppHandle>,
    game_running: fn() -> bool,
}

fn spawn_background_warm(job: BackgroundWarmJob) {
    if (job.game_running)() {
        return;
    }
    if !BG_WARM.try_acquire() {
        return;
    }
    let retry = job.retry.clone();
    let spawned = std::thread::Builder::new()
        .name("sdv-save-guard-scan".into())
        .spawn(move || {
            let _guard = BgWarmGuard;
            if BG_WARM.is_cancelled() || (job.game_running)() {
                return;
            }
            let Ok(db) = db::Db::open(&job.root) else {
                job.retry.store(true, Ordering::SeqCst);
                return;
            };
            let histories = load_all_histories(&db);
            let global_snapshots = load_all_snapshots(&db);
            let suite_map: HashMap<&str, &ModSuite> = job
                .suites
                .iter()
                .map(|s| (s.suite_key.as_str(), s))
                .collect();

            // 筛选真正需要扫描的存档
            let mut stale: Vec<(&SaveGameInfo, SaveFileFingerprint)> = Vec::new();
            let mut cached_map: HashMap<String, SaveScanCacheEntry> = HashMap::new();
            for sv in &job.saves {
                if BG_WARM.is_cancelled() || (job.game_running)() {
                    return;
                }
                let fp = inspect_save_fingerprint(Path::new(&sv.path), &sv.folder_name);
                if let Ok(Some(entry)) =
                    db.get::<SaveScanCacheEntry>("save_guard_cache", &sv.folder_name)
                {
                    if cache_matches(&entry, &fp, &job.save_content_fp) {
                        cached_map.insert(sv.folder_name.clone(), entry);
                        continue;
                    }
                }
                stale.push((sv, fp));
            }

            let mut rescanned = 0u64;
            if !stale.is_empty() {
                if BG_WARM.is_cancelled() || (job.game_running)() {
                    return;
                }
                let snaps_vec: Vec<ModMetadataSnapshot> =
                    global_snapshots.values().cloned().collect();
                let hist_keys = collect_historical_entity_keys(&histories);
                let index = SaveContentLookupIndex::build(
                    &job.mods_dir,
                    &job.suites,
                    &job.custom_npcs,
                    &snaps_vec,
                    &hist_keys,
                );
                if BG_WARM.is_cancelled() || (job.game_running)() {
                    return;
                }
                let scanned: Vec<AppResult<SaveScanCacheEntry>> = stale
                    .par_iter()
                    .map(|(sv, fp)| {
                        if BG_WARM.is_cancelled() || (job.game_running)() {
                            return Err(AppError::new("CANCELLED", "后台存档扫描已取消"));
                        }
                        scan_single_save(
                            &sv.folder_name,
                            fp,
                            &job.save_content_fp,
                            &index,
                            Some(&BG_WARM.cancelled),
                        )
                    })
                    .collect();
                for result in scanned {
                    if BG_WARM.is_cancelled() || (job.game_running)() {
                        return;
                    }
                    let Ok(entry) = result else {
                        job.retry.store(true, Ordering::SeqCst);
                        return;
                    };
                    if db
                        .put("save_guard_cache", &entry.save_folder, &entry)
                        .is_err()
                    {
                        job.retry.store(true, Ordering::SeqCst);
                        return;
                    }
                    persist_recognized_snapshots(&db, &entry.save_folder, &entry, &suite_map);
                    cached_map.insert(entry.save_folder.clone(), entry);
                    rescanned += 1;
                }
            }

            if BG_WARM.is_cancelled() || (job.game_running)() {
                return;
            }

            // 重新读取已更新的历史与快照，写最新 save-guard.json
            let fresh_histories = load_all_histories(&db);
            let fresh_snapshots = load_all_snapshots(&db);
            let mut doc = SaveGuardFileDoc {
                version: 1,
                generated_at: now(),
                bisect_active: job.bisect_active,
                active_profile_id: job.active_profile_id.clone(),
                active_profile_name: job.active_profile_name.clone(),
                saves: BTreeMap::new(),
            };
            for sv in &job.saves {
                if let Some(entry) = cached_map.get(&sv.folder_name) {
                    let used = assemble_used_mods(
                        entry,
                        fresh_histories.get(&sv.folder_name),
                        &suite_map,
                        &fresh_snapshots,
                    );
                    doc.saves.insert(
                        sv.folder_name.clone(),
                        SaveGuardFileSave {
                            save_folder: sv.folder_name.clone(),
                            farm_name: sv.farm_name.clone(),
                            farmer_name: sv.farmer_name.clone(),
                            bound_profile_ids: sv.bound_profile_ids.clone(),
                            bound_profile_names: sv.bound_profile_names.clone(),
                            scanned_save_mtime: entry.scanned_save_mtime.clone(),
                            used_mods: used.iter().map(to_file_mod).collect(),
                        },
                    );
                }
            }

            // S2：真正写 save-guard.json 之前再检查一次取消信号与游戏是否已启动，绝不在游戏运行中写盘
            if BG_WARM.is_cancelled() || (job.game_running)() {
                return;
            }
            let mut wrote_file = false;
            let mut generated_at = doc.generated_at.clone();
            if let Some(bi_dir) = &job.builtin_dir {
                if let Ok((w, g)) =
                    write_guard_doc_if_changed(&bi_dir.join(SAVE_GUARD_FILE_NAME), doc)
                {
                    wrote_file = w;
                    generated_at = g;
                } else {
                    job.retry.store(true, Ordering::SeqCst);
                    return;
                }
            }

            if rescanned > 0 || wrote_file {
                event(
                    &job.app,
                    "save_guard_updated",
                    "",
                    job.saves.len(),
                    job.saves.len(),
                    "后台已更新进存档保护清单",
                    Some(json!({
                        "generated_at": generated_at,
                        "total_saves": job.saves.len(),
                        "rescanned_saves": rescanned,
                        "wrote_file": wrote_file,
                    })),
                );
            }
        });
    if spawned.is_err() {
        retry.store(true, Ordering::SeqCst);
        BG_WARM.release();
    }
}

// ─────────────────────── Engine 方法与 3 个正式 IPC 命令 ───────────────────────

impl Engine {
    /// 读取内存缓存的细粒度 `save_guard` 索引指纹（未缓存时计算并缓存，随库失效一起清空）。
    fn current_save_guard_fp(&mut self, suites: &[ModSuite]) -> String {
        if let Some(fp) = &self.save_guard_fp {
            return fp.clone();
        }
        let fp = compute_save_guard_index_fingerprint(self.mods(), suites);
        self.save_guard_fp = Some(fp.clone());
        fp
    }

    /// 获取或构建全库反查索引（同一内容指纹且无新增历史卸载快照时复用内存索引，避免多存档重复建表）。
    fn ensure_save_guard_index(
        &mut self,
        suites: &[ModSuite],
        save_content_fp: &str,
        global_snapshots: &HashMap<String, ModMetadataSnapshot>,
        histories: &HashMap<String, SaveHistoryEntry>,
    ) -> Arc<SaveContentLookupIndex> {
        let installed_keys: HashSet<&str> = suites.iter().map(|s| s.suite_key.as_str()).collect();
        let has_uninstalled_history = global_snapshots
            .keys()
            .any(|k| !installed_keys.contains(k.as_str()))
            || histories.values().any(|h| {
                h.recognized_mods
                    .keys()
                    .any(|k| !installed_keys.contains(k.as_str()))
            });

        // 注意：同一内容指纹下，模组启停状态变化可能改变多提供者键归属优先级，
        // 仅在无历史卸载快照且组件启停位图一致时复用内存索引。
        let enabled_sig: String = suites
            .iter()
            .flat_map(|s| &s.components)
            .map(|c| {
                if c.enabled && !c.parent_disabled {
                    '1'
                } else {
                    '0'
                }
            })
            .collect();
        let memo_key = format!("{save_content_fp}|{enabled_sig}");

        if !has_uninstalled_history {
            if let Some((fp, idx)) = &self.save_guard_index {
                if *fp == memo_key {
                    return idx.clone();
                }
            }
        }

        let mods_root = self.mods().to_owned();
        let custom_npcs = self.collect_custom_npc_ids_by_suite(suites);
        let snaps_vec: Vec<ModMetadataSnapshot> = global_snapshots.values().cloned().collect();
        let hist_keys = collect_historical_entity_keys(histories);
        let built = Arc::new(SaveContentLookupIndex::build(
            &mods_root,
            suites,
            &custom_npcs,
            &snaps_vec,
            &hist_keys,
        ));
        if !has_uninstalled_history {
            self.save_guard_index = Some((memo_key, built.clone()));
        }
        built
    }

    /// 启动游戏前捕获当前已启用的纯 C# 兜底模组、已启用组件集合及全库 `adds_to_save` 快照（供退出后方案 A 与 M5 落库）。
    pub(crate) fn capture_launch_save_guard_context(&mut self) -> LaunchSaveGuardContext {
        let mut ctx = LaunchSaveGuardContext::default();
        let Ok(lib) = self.lib() else {
            return ctx;
        };
        for s in &lib.suites {
            if save_content::is_smapi_or_builtin(s) {
                continue;
            }
            let mut any_eff_enabled = false;
            for c in &s.components {
                if !c.is_builtin && c.enabled && !c.parent_disabled {
                    let ul = c.unique_id.trim().to_ascii_lowercase();
                    if !ul.is_empty() && !ul.starts_with("smapi.") {
                        ctx.enabled_unique_ids.insert(ul);
                        any_eff_enabled = true;
                    }
                }
            }
            if any_eff_enabled {
                ctx.enabled_suite_keys.insert(s.suite_key.clone());
            }
            let has_enabled_csharp_fb = s.components.iter().any(|c| {
                c.enabled
                    && !c.parent_disabled
                    && save_content::csharp_static_fallback(&c.unique_id.to_ascii_lowercase())
                        .is_some()
            });
            if has_enabled_csharp_fb {
                ctx.enabled_csharp_fallbacks
                    .push(build_mod_snapshot(s, None));
            }
            if s.adds_to_save || has_enabled_csharp_fb {
                ctx.all_mod_snapshots.push(build_mod_snapshot(s, None));
            }
        }
        ctx
    }

    /// 启动游戏前执行增量同步（S2）：先向可能运行中的后台扫描发送取消信号并等待排空，
    /// 再增量扫描变新的存档并落盘 `save-guard.json`；从存档启动时传入 `target_save` 仅同步目标存档。
    pub(crate) fn sync_save_guard_before_launch(
        &mut self,
        target_save: Option<&str>,
    ) -> AppResult<SyncSaveGuardResult> {
        cancel_background_warm()
            .and_then(|_| self.check_launch_inputs())
            .and_then(|_| self.sync_save_guard_inner(false, false, target_save))
            .inspect_err(|_| {
                self.save_guard_dirty.store(true, Ordering::SeqCst);
            })
    }

    /// M3 + S3：游戏退出后由主 `AppState` 的 `Engine` 串行执行的增量同步（复用热缓存，不新开 `Engine::open`）；
    /// 若此时玩家已立即重启游戏，则保留待写标记待下次退出再写。
    pub(crate) fn refresh_save_guard_after_game_exit(&mut self) -> AppResult<()> {
        cancel_background_warm()?;
        if self.cfg.public.mods_dir.trim().is_empty() {
            return Ok(());
        }
        if (self.game_running)() {
            self.save_guard_dirty.store(true, Ordering::SeqCst);
            return Ok(());
        }
        self.save_guard_dirty.store(true, Ordering::SeqCst);
        self.check_launch_inputs()?;
        self.sync_save_guard_inner(false, true, None).map(|_| ())
    }

    /// 供 6 类日常变更入口调用：
    /// - 游戏运行中（S3）：绝不写 `save-guard.json`，只置 `save_guard_dirty = true`，待退出后由 M3 同步统一落盘；
    /// - 所有存档命中缓存或未缓存大存档体积 <= 4 MiB：同步内联完成（缓存命中 < 2 ms）；
    /// - 存在未缓存的超大存档（如首次扫描 53 MB / 41 MB）：立即更新 `bisectActive` 与激活/绑定方案到 `save-guard.json`，
    ///   同时把大文件扫描派发到后台线程，绝不卡界面。
    pub(crate) fn sync_save_guard_after_mutation(&mut self) -> AppResult<()> {
        self.try_sync_after_mutation().inspect_err(|err| {
            // 模组操作已提交，不能谎报失败。下次状态读取或启动时重试。
            self.save_guard_dirty.store(true, Ordering::SeqCst);
            self.emit(
                "save_guard_updated",
                "",
                0,
                0,
                "保护清单同步失败，将在下次检查时重试",
                Some(json!({"synced":false,"deferred":true,"reason":err.message})),
            );
        })
    }

    fn try_sync_after_mutation(&mut self) -> AppResult<()> {
        cancel_background_warm()?;
        if self.cfg.public.mods_dir.trim().is_empty() {
            return Ok(());
        }
        if (self.game_running)() {
            self.save_guard_dirty.store(true, Ordering::SeqCst);
            return Ok(());
        }
        let saves = self.list_saves()?;
        let suites = self.lib()?.suites.clone();
        let save_guard_fp = self.current_save_guard_fp(&suites);

        let mut stale_bytes = 0u64;
        for sv in &saves {
            let fp = inspect_save_fingerprint(Path::new(&sv.path), &sv.folder_name);
            let fresh = self
                .db
                .get::<SaveScanCacheEntry>("save_guard_cache", &sv.folder_name)
                .ok()
                .flatten()
                .is_some_and(|e| cache_matches(&e, &fp, &save_guard_fp));
            if !fresh {
                stale_bytes = stale_bytes.saturating_add(fp.main_size_bytes);
            }
        }

        if stale_bytes <= INLINE_SCAN_MAX_BYTES {
            return self.sync_save_guard_inner(false, false, None).map(|_| ());
        }

        // 大存档未缓存：立即用现有缓存重写 bisectActive / 激活方案 / 绑定关系，再转后台扫描大 XML
        self.write_guard_doc_from_existing_cache(&saves, &suites)?;
        self.trigger_background_warm_with(&saves, &suites, save_guard_fp);
        Ok(())
    }

    fn trigger_background_warm_with(
        &mut self,
        saves: &[SaveGameInfo],
        suites: &[ModSuite],
        save_content_fp: String,
    ) {
        if (self.game_running)() {
            return;
        }
        let (active_profile_id, active_profile_name) = self.active_profile_pair();
        let bisect_active = self.bisect_in_progress();
        let builtin_dir = self.find_builtin_mod().ok().flatten().map(|b| b.dir);
        let custom_npcs = self.collect_custom_npc_ids_by_suite(suites);

        spawn_background_warm(BackgroundWarmJob {
            root: self.root.clone(),
            mods_dir: self.mods().to_owned(),
            saves: saves.to_vec(),
            suites: suites.to_vec(),
            custom_npcs,
            save_content_fp,
            active_profile_id,
            active_profile_name,
            bisect_active,
            builtin_dir,
            retry: self.save_guard_dirty.clone(),
            app: self.app.clone(),
            game_running: self.game_running,
        });
    }

    fn active_profile_pair(&self) -> (Option<String>, Option<String>) {
        let Ok(profiles) = self.list_profiles() else {
            return (None, None);
        };
        match profiles.into_iter().find(|p| p.is_active) {
            Some(p) => (Some(p.id), Some(p.name)),
            None => (None, None),
        }
    }

    /// 利用已有 SQLite 缓存立即写出 `save-guard.json`（不触碰大 XML，耗时 < 2 ms）。
    fn write_guard_doc_from_existing_cache(
        &mut self,
        saves: &[SaveGameInfo],
        suites: &[ModSuite],
    ) -> AppResult<()> {
        let Some(bi) = self.find_builtin_mod()? else {
            return Ok(());
        };
        let (active_profile_id, active_profile_name) = self.active_profile_pair();
        let bisect_active = self.bisect_in_progress();
        let histories = load_all_histories(&self.db);
        let global_snapshots = load_all_snapshots(&self.db);
        let suite_map: HashMap<&str, &ModSuite> =
            suites.iter().map(|s| (s.suite_key.as_str(), s)).collect();

        let mut doc = SaveGuardFileDoc {
            version: 1,
            generated_at: now(),
            bisect_active,
            active_profile_id,
            active_profile_name,
            saves: BTreeMap::new(),
        };

        let current_fp = self.current_save_guard_fp(suites);
        for sv in saves {
            if let Some(entry) = self
                .db
                .get::<SaveScanCacheEntry>("save_guard_cache", &sv.folder_name)?
            {
                let fp = inspect_save_fingerprint(Path::new(&sv.path), &sv.folder_name);
                if !cache_matches(&entry, &fp, &current_fp) {
                    continue;
                }
                let used = assemble_used_mods(
                    &entry,
                    histories.get(&sv.folder_name),
                    &suite_map,
                    &global_snapshots,
                );
                doc.saves.insert(
                    sv.folder_name.clone(),
                    SaveGuardFileSave {
                        save_folder: sv.folder_name.clone(),
                        farm_name: sv.farm_name.clone(),
                        farmer_name: sv.farmer_name.clone(),
                        bound_profile_ids: sv.bound_profile_ids.clone(),
                        bound_profile_names: sv.bound_profile_names.clone(),
                        scanned_save_mtime: entry.scanned_save_mtime.clone(),
                        used_mods: used.iter().map(to_file_mod).collect(),
                    },
                );
            }
        }

        let path = bi.dir.join(SAVE_GUARD_FILE_NAME);
        let (wrote, generated_at) = write_guard_doc_if_changed(&path, doc)?;
        if wrote {
            self.emit(
                "save_guard_updated",
                "",
                saves.len(),
                saves.len(),
                "已更新进存档保护清单",
                Some(json!({
                    "generated_at": generated_at,
                    "total_saves": saves.len(),
                    "wrote_file": true,
                })),
            );
        }
        Ok(())
    }

    /// 内部核心同步：支持增量/全量扫描，以及 `target_save` 单存档定向同步，将结果落盘到 SQLite 缓存与 `save-guard.json`。
    fn sync_save_guard_inner(
        &mut self,
        force_rescan: bool,
        emit_when_unchanged: bool,
        target_save: Option<&str>,
    ) -> AppResult<SyncSaveGuardResult> {
        cancel_background_warm()?;
        let t0 = Instant::now();
        let saves = self.list_saves()?;
        if let Some(target) = target_save {
            if !saves.iter().any(|s| s.folder_name == target) {
                return Err(AppError::invalid(format!(
                    "无法读取「{target}」的存档信息，请检查文件是否被占用或损坏"
                )));
            }
        }
        // 玩家点“重新检查全部存档”时，外部安装和覆盖的内容也必须进入新索引。
        if force_rescan {
            self.invalidate_library();
        }
        let suites = self.lib()?.suites.clone();
        let save_guard_fp = self.current_save_guard_fp(&suites);
        let suite_map: HashMap<&str, &ModSuite> =
            suites.iter().map(|s| (s.suite_key.as_str(), s)).collect();

        let histories = load_all_histories(&self.db);
        let global_snapshots = load_all_snapshots(&self.db);

        let mut cached_entries: HashMap<String, SaveScanCacheEntry> = HashMap::new();
        let mut to_scan: Vec<(&SaveGameInfo, SaveFileFingerprint)> = Vec::new();

        for sv in &saves {
            let is_target = target_save.is_none_or(|t| t == sv.folder_name);
            let existing_entry = self
                .db
                .get::<SaveScanCacheEntry>("save_guard_cache", &sv.folder_name)?;
            // 别的存档从未扫描时维持按档启动的快速路径。已有缓存过期则必须重扫。
            if !is_target && existing_entry.is_none() {
                continue;
            }
            let fp = inspect_save_fingerprint(Path::new(&sv.path), &sv.folder_name);
            if !force_rescan {
                if let Some(entry) = existing_entry {
                    if cache_matches(&entry, &fp, &save_guard_fp) {
                        cached_entries.insert(sv.folder_name.clone(), entry);
                        continue;
                    }
                }
            }
            to_scan.push((sv, fp));
        }

        let rescanned_saves = to_scan.len() as u64;
        let cached_saves = cached_entries.len() as u64;

        // 仅在至少有 1 个存档需要重扫时才构建或复用全库内容键反查索引（全命中缓存时 0 构建开销）
        if !to_scan.is_empty() {
            let index = self.ensure_save_guard_index(
                &suites,
                &save_guard_fp,
                &global_snapshots,
                &histories,
            );

            let scanned: Vec<AppResult<SaveScanCacheEntry>> = to_scan
                .par_iter()
                .map(|(sv, fp)| scan_single_save(&sv.folder_name, fp, &save_guard_fp, &index, None))
                .collect();

            for res in scanned {
                let entry = res?;
                self.db
                    .put("save_guard_cache", &entry.save_folder, &entry)?;
                persist_recognized_snapshots(&self.db, &entry.save_folder, &entry, &suite_map);
                cached_entries.insert(entry.save_folder.clone(), entry);
            }
        }

        // 重载刷新后的历史与快照，构建 save-guard.json
        let fresh_histories = if rescanned_saves > 0 {
            load_all_histories(&self.db)
        } else {
            histories
        };
        let fresh_snapshots = if rescanned_saves > 0 {
            load_all_snapshots(&self.db)
        } else {
            global_snapshots
        };

        let (active_profile_id, active_profile_name) = self.active_profile_pair();
        let bisect_active = self.bisect_in_progress();
        let mut doc = SaveGuardFileDoc {
            version: 1,
            generated_at: now(),
            bisect_active,
            active_profile_id,
            active_profile_name,
            saves: BTreeMap::new(),
        };

        for sv in &saves {
            if let Some(entry) = cached_entries.get(&sv.folder_name) {
                let used = assemble_used_mods(
                    entry,
                    fresh_histories.get(&sv.folder_name),
                    &suite_map,
                    &fresh_snapshots,
                );
                doc.saves.insert(
                    sv.folder_name.clone(),
                    SaveGuardFileSave {
                        save_folder: sv.folder_name.clone(),
                        farm_name: sv.farm_name.clone(),
                        farmer_name: sv.farmer_name.clone(),
                        bound_profile_ids: sv.bound_profile_ids.clone(),
                        bound_profile_names: sv.bound_profile_names.clone(),
                        scanned_save_mtime: entry.scanned_save_mtime.clone(),
                        used_mods: used.iter().map(to_file_mod).collect(),
                    },
                );
            }
        }

        let builtin = self.find_builtin_mod()?;
        let (synced, wrote_file, expectation_file_path, generated_at) = match builtin {
            Some(bi) => {
                let path = bi.dir.join(SAVE_GUARD_FILE_NAME);
                let (wrote, gen_at) = write_guard_doc_if_changed(&path, doc)?;
                (true, wrote, Some(txt(&path)), gen_at)
            }
            None => (false, false, None, now()),
        };

        // 只有在整库同步（非单存档定向同步）且成功落盘时才清掉待写标记
        if target_save.is_none() {
            self.save_guard_dirty.store(false, Ordering::SeqCst);
        }

        let total_saves = saves.len() as u64;
        let scan_duration_ms = t0.elapsed().as_millis() as u64;
        let message = if !synced {
            format!("已扫描 {total_saves} 个存档，但尚未安装内置模组")
        } else if rescanned_saves > 0 {
            format!("已扫描 {rescanned_saves} 个存档并更新进存档保护清单")
        } else if wrote_file {
            format!("已同步 {total_saves} 个存档的进存档保护清单（全部命中缓存）")
        } else {
            format!("进存档保护清单已是最新（{total_saves} 个存档全部命中缓存）")
        };

        if wrote_file || rescanned_saves > 0 || emit_when_unchanged {
            self.emit(
                "save_guard_updated",
                "",
                total_saves as usize,
                total_saves as usize,
                &message,
                Some(json!({
                    "synced": synced,
                    "wrote_file": wrote_file,
                    "generated_at": generated_at,
                    "total_saves": total_saves,
                    "rescanned_saves": rescanned_saves,
                    "cached_saves": cached_saves,
                })),
            );
        }

        Ok(SyncSaveGuardResult {
            synced,
            wrote_file,
            deferred: false,
            expectation_file_path,
            generated_at,
            total_saves,
            rescanned_saves,
            cached_saves,
            scan_duration_ms,
            message,
        })
    }

    // ─────────────────────── 3 个正式 IPC 命令入口 ───────────────────────

    // Steam 直接启动时没有退出回调，由下次查询补写；失败保留标记供重试。
    fn flush_deferred_save_guard(&mut self) -> AppResult<()> {
        if self.save_guard_dirty.load(Ordering::SeqCst) && !(self.game_running)() {
            self.check_launch_inputs()?;
            self.sync_save_guard_inner(false, false, None)?;
        }
        Ok(())
    }

    /// R.4-1：`get_save_guard_status` — 查询进存档保护整体就绪状态与全部存档摘要。
    /// 若存在未扫描或过期存档，不阻塞当前查询，而是静默派发后台线程预扫并在完成后推送 `save_guard_updated`。
    pub(crate) fn get_save_guard_status(&mut self) -> AppResult<SaveGuardStatusResponse> {
        self.flush_deferred_save_guard()?;
        if self.cfg.public.mods_dir.trim().is_empty() {
            return Err(AppError::not_found("尚未配置 Mods 目录"));
        }

        let bundled = npc_look::bundled_version();
        let mut builtin = self.find_builtin_mod()?;
        if builtin.as_ref().is_some_and(|bi| bi.comp.is_none()) {
            // 直接在磁盘上发现内置助手时，旧库可能还没有它的套件记录。
            self.invalidate_library();
            builtin = self.find_builtin_mod()?;
        }
        let (active_profile_id, active_profile_name) = self.active_profile_pair();
        let bisect_active = self.bisect_in_progress();

        let builtin_installed = builtin.is_some();
        let builtin_enabled = builtin.as_ref().is_some_and(|b| b.enabled);
        let builtin_version = builtin.as_ref().map(|b| b.installed_version.clone());
        let builtin_supports_save_guard = builtin
            .as_ref()
            .is_some_and(|b| b.enabled && builtin_version_supports_guard(&b.installed_version));
        let update_available = builtin
            .as_ref()
            .is_some_and(|b| deps::newer(&bundled, &b.installed_version));
        let builtin_rel_path = builtin.as_ref().map(|b| b.rel_path.clone());

        let (expectation_file_exists, expectation, expectation_file_path) = match &builtin {
            Some(bi) => {
                let p = checked(&bi.dir, SAVE_GUARD_FILE_NAME)?;
                let exists = long_path(&p).is_file();
                (exists, read_existing_guard_doc(&p), Some(txt(&p)))
            }
            None => (false, None, None),
        };
        let expectation_generated_at = expectation.as_ref().map(|d| d.generated_at.clone());
        let config_enabled = builtin.as_ref().and_then(|bi| {
            let cfg = checked(&bi.dir, "config.json").ok()?;
            if !long_path(&cfg).try_exists().ok()? {
                return Some(true);
            }
            let doc = jsonc::read(cfg).ok()?;
            let values = doc.as_object()?;
            match values
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("EnableSaveGuard"))
            {
                None => Some(true),
                Some((_, Value::Bool(value))) => Some(*value),
                Some((_, Value::String(value))) => value.trim().to_ascii_lowercase().parse().ok(),
                _ => None,
            }
        });
        use SaveGuardReason::*;
        let guard_reason = if !builtin_installed {
            NotInstalled
        } else if !builtin_enabled {
            Disabled
        } else if !builtin_supports_save_guard {
            VersionTooLow
        } else if bisect_active {
            BisectPaused
        } else if !builtin
            .as_ref()
            .is_some_and(|bi| npc_look::builtin_dll_present(&bi.dir))
        {
            DllMissing
        } else if config_enabled == Some(false) {
            SwitchOff
        } else if config_enabled.is_none() {
            SwitchUnknown
        } else if !expectation_file_exists {
            ManifestMissing
        } else {
            match expectation.as_ref() {
                None => ManifestCorrupt,
                Some(doc) if !matches!(doc.version, 1 | 2) => ManifestUnsupported,
                Some(doc) if doc.bisect_active => ManifestBisectStale,
                Some(_) => Ready,
            }
        };
        let guard_ready = guard_reason == Ready;
        let hint_zh = match guard_reason {
            NotInstalled => "尚未安装管家内置模组「模组管家·换装与存档保护」，安装后即可开启进存档时的缺模组与错方案保护。".into(),
            Disabled => "管家内置模组当前已停用，重新启用后即可恢复进存档保护。".into(),
            VersionTooLow => format!(
                "当前内置模组为 v{}，更新至 v{bundled} 即可开启进存档时的缺模组与错方案保护。",
                builtin_version.as_deref().unwrap_or("?")
            ),
            BisectPaused => "当前处于闪退排查期间，游戏内进存档保护弹窗已自动暂停，排查结束后恢复。".into(),
            DllMissing => "内置模组的程序文件缺失或不可读，请检查并重新安装内置模组。".into(),
            SwitchOff => "内置模组已关闭进存档保护，请在模组设置中开启 EnableSaveGuard 后重新启动游戏。".into(),
            SwitchUnknown => "无法确认内置模组的保护开关，请检查 config.json 的 EnableSaveGuard 设置。".into(),
            ManifestMissing => "内置模组已就绪，点击「重新检查全部存档」或启动游戏后将自动生成进存档保护清单。".into(),
            ManifestCorrupt | ManifestUnsupported | ManifestBisectStale => "保护清单损坏、版本不支持或仍处于排查状态，请重新检查全部存档。".into(),
            Ready => "进存档保护已就绪：读档时会自动核对存档用到的模组与绑定方案。".into(),
        };

        let saves = self.list_saves()?;
        let suites = self.lib()?.suites.clone();
        let builtin_suite_key = builtin.as_ref().and_then(|bi| {
            suites
                .iter()
                .find(|s| {
                    s.components.iter().any(|c| {
                        c.rel_path == bi.rel_path
                            && c.unique_id.eq_ignore_ascii_case(npc_look::BUILTIN_MOD_UID)
                    })
                })
                .map(|s| s.suite_key.clone())
        });
        let save_guard_fp = self.current_save_guard_fp(&suites);
        let suite_map: HashMap<&str, &ModSuite> =
            suites.iter().map(|s| (s.suite_key.as_str(), s)).collect();
        let histories = load_all_histories(&self.db);
        let global_snapshots = load_all_snapshots(&self.db);

        let mut summaries = Vec::with_capacity(saves.len());
        let mut any_stale = false;
        for sv in &saves {
            let fp = inspect_save_fingerprint(Path::new(&sv.path), &sv.folder_name);
            let cached = self
                .db
                .get::<SaveScanCacheEntry>("save_guard_cache", &sv.folder_name)
                .ok()
                .flatten();
            if let Some(entry) = cached.filter(|e| cache_matches(e, &fp, &save_guard_fp)) {
                let used = assemble_used_mods(
                    &entry,
                    histories.get(&sv.folder_name),
                    &suite_map,
                    &global_snapshots,
                );
                summaries.push(build_save_summary(
                    sv,
                    active_profile_id.as_deref(),
                    Some(&used),
                    Some(entry.scanned_at),
                ));
            } else {
                any_stale = true;
                summaries.push(build_save_summary(
                    sv,
                    active_profile_id.as_deref(),
                    None,
                    None,
                ));
            }
        }

        // 有未扫/过期存档时，在后台静默预扫（游戏运行中不抢资源）
        if any_stale {
            self.trigger_background_warm_with(&saves, &suites, save_guard_fp);
        }

        Ok(SaveGuardStatusResponse {
            builtin_installed,
            builtin_enabled,
            builtin_version,
            bundled_version: bundled,
            builtin_supports_save_guard,
            update_available,
            builtin_rel_path,
            expectation_file_exists,
            expectation_generated_at,
            expectation_file_path,
            active_profile_id,
            active_profile_name,
            bisect_active,
            guard_ready,
            guard_reason,
            builtin_suite_key,
            hint_zh,
            saves: summaries,
        })
    }

    /// R.4-2：`inspect_save_mods` — 读取或强制重扫单个存档用到的「会往存档里加东西」的模组明细。
    pub(crate) fn inspect_save_mods(
        &mut self,
        p: InspectSaveModsRequest,
    ) -> AppResult<SaveModsDetailResponse> {
        self.flush_deferred_save_guard()?;
        let t0 = Instant::now();
        let save_dir = self.save_path(&p.save_folder)?;
        let info_path = checked(&save_dir, "SaveGameInfo")?;
        if !long_path(&save_dir).is_dir() || !long_path(&info_path).is_file() {
            return Err(AppError::not_found(format!(
                "找不到存档：{}",
                p.save_folder
            )));
        }

        let (farm_name, farmer_name) =
            crash::read_save_names(Some(Path::new(&self.cfg.public.saves_dir)), &p.save_folder);
        let profiles = self.list_profiles()?;
        let active_prof = profiles.iter().find(|x| x.is_active);
        let active_profile_id = active_prof.map(|x| x.id.clone());
        let active_profile_name = active_prof.map(|x| x.name.clone());
        let bound: Vec<&ModProfile> = profiles
            .iter()
            .filter(|x| x.bound_save_folder.as_deref() == Some(p.save_folder.as_str()))
            .collect();
        let bound_profile_ids: Vec<String> = bound.iter().map(|x| x.id.clone()).collect();
        let bound_profile_names: Vec<String> = bound.iter().map(|x| x.name.clone()).collect();
        let profile_mismatch = !bound_profile_ids.is_empty()
            && !active_profile_id
                .as_deref()
                .is_some_and(|aid| bound_profile_ids.iter().any(|bid| bid == aid));

        let suites = self.lib()?.suites.clone();
        let save_guard_fp = self.current_save_guard_fp(&suites);
        let suite_map: HashMap<&str, &ModSuite> =
            suites.iter().map(|s| (s.suite_key.as_str(), s)).collect();
        let fp = inspect_save_fingerprint(&save_dir, &p.save_folder);

        let histories = load_all_histories(&self.db);
        let global_snapshots = load_all_snapshots(&self.db);

        let (entry, from_cache) = if !p.force_rescan {
            if let Some(cached) = self
                .db
                .get::<SaveScanCacheEntry>("save_guard_cache", &p.save_folder)?
                .filter(|e| cache_matches(e, &fp, &save_guard_fp))
            {
                (cached, true)
            } else {
                let index = self.ensure_save_guard_index(
                    &suites,
                    &save_guard_fp,
                    &global_snapshots,
                    &histories,
                );
                let scanned = scan_single_save(&p.save_folder, &fp, &save_guard_fp, &index, None)?;
                self.db.put("save_guard_cache", &p.save_folder, &scanned)?;
                persist_recognized_snapshots(&self.db, &p.save_folder, &scanned, &suite_map);
                (scanned, false)
            }
        } else {
            let index = self.ensure_save_guard_index(
                &suites,
                &save_guard_fp,
                &global_snapshots,
                &histories,
            );
            let scanned = scan_single_save(&p.save_folder, &fp, &save_guard_fp, &index, None)?;
            self.db.put("save_guard_cache", &p.save_folder, &scanned)?;
            persist_recognized_snapshots(&self.db, &p.save_folder, &scanned, &suite_map);
            (scanned, false)
        };

        let fresh_histories = if from_cache {
            histories
        } else {
            load_all_histories(&self.db)
        };
        let fresh_snapshots = if from_cache {
            global_snapshots
        } else {
            load_all_snapshots(&self.db)
        };

        let used_mods = assemble_used_mods(
            &entry,
            fresh_histories.get(&p.save_folder),
            &suite_map,
            &fresh_snapshots,
        );
        let missing_mod_count = used_mods.iter().filter(|m| !m.currently_enabled).count() as u64;
        let uninstalled_mod_count = used_mods.iter().filter(|m| !m.installed).count() as u64;

        let save_size_bytes = if fp.main_size_bytes > 0 {
            fp.main_size_bytes
        } else {
            staging::files(&save_dir)
                .unwrap_or_default()
                .iter()
                .map(|x| long_path(x).metadata().map(|m| m.len()).unwrap_or(0))
                .sum()
        };

        Ok(SaveModsDetailResponse {
            save_folder: p.save_folder,
            farm_name,
            farmer_name,
            save_size_bytes,
            bound_profile_ids,
            bound_profile_names,
            active_profile_id,
            active_profile_name,
            profile_mismatch,
            from_cache,
            scan_duration_ms: t0.elapsed().as_millis() as u64,
            scanned_at: entry.scanned_at,
            missing_mod_count,
            uninstalled_mod_count,
            used_mods,
        })
    }

    /// R.4-3：`sync_save_guard` — 增量或全量扫描本地存档并原子写入 `Mods/SdvModManager.NpcLook/save-guard.json`。
    /// S3：游戏运行时不写盘，只记 `save_guard_dirty` 待写标记，待游戏退出后由主 Engine 统一同步。
    pub(crate) fn sync_save_guard(
        &mut self,
        p: SyncSaveGuardRequest,
    ) -> AppResult<SyncSaveGuardResult> {
        if (self.game_running)() {
            self.save_guard_dirty.store(true, Ordering::SeqCst);
            let saves = self.list_saves().unwrap_or_default();
            let builtin = self.find_builtin_mod().ok().flatten();
            let (expectation_file_path, generated_at) = match builtin {
                Some(bi) => {
                    let path = bi.dir.join(SAVE_GUARD_FILE_NAME);
                    let gen = read_existing_guard_doc(&path)
                        .map(|d| d.generated_at)
                        .unwrap_or_else(now);
                    (Some(txt(&path)), gen)
                }
                None => (None, now()),
            };
            return Ok(SyncSaveGuardResult {
                synced: false,
                wrote_file: false,
                deferred: true,
                expectation_file_path,
                generated_at,
                total_saves: saves.len() as u64,
                rescanned_saves: 0,
                cached_saves: 0,
                scan_duration_ms: 0,
                message: "游戏正在运行，已记录待同步标记，将在退出游戏后自动更新进存档保护清单"
                    .into(),
            });
        }
        self.sync_save_guard_inner(p.force_rescan, false, None)
    }
}
