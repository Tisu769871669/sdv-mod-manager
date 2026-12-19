//! Portraiture / PortraiturePlus 高清立绘扫描、离线 `config.json` 镜像同步与无清单散图立绘包识别安装模块。

use super::*;
use crate::npc::{
    is_non_npc_asset, json_scalar_str, png_dimensions, read_json_bounded, read_json_bounded_inner,
    xnb_dimensions, VANILLA_NPCS,
};
use crate::npc_look::{
    ChoicesFile, HdLookOption, HdLookVariant, HdLooksSlot, HdScanWarning, HdThumbnailSource,
    LooksFile, BUILTIN_MOD_DIR_NAME,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Read;

/// 内置模组目录下与 C# 运行时共享的托管高清 preset 记录文件名
pub const MANAGED_HD_PRESETS_FILE: &str = "managed_hd_presets.json";

/// 持久化记录由管家或内置模组写入的 Portraiture preset（Character -> Portraits 文件夹名）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ManagedHdPresetsDoc {
    pub version: u32,
    #[serde(default)]
    pub presets: BTreeMap<String, String>,
}

/// 本机 Portraiture / PortraiturePlus / HD Portraits 框架安装启用与配置状态
#[derive(Debug, Clone, Default)]
pub struct PortraitureFrameworkState {
    pub portraiture_installed: bool,
    pub portraiture_enabled: bool,
    pub portraiture_rel_path: Option<String>,
    pub portraiture_suite_key: Option<String>,
    pub portraiture_plus_enabled: bool,
    pub hdp_mod_enabled: bool,
    pub active_folder: Option<String>,
    pub hpd_option: bool,
    pub sideload_hdp_when_not_installed: bool,
    pub sideload_hdp_when_installed: bool,
}

/// 精确 NPC 内部名与忽略大小写反查索引（供高清扫描器与暂存区散图包识别器共用）
#[derive(Debug, Clone, Default)]
pub struct KnownNpcIndex {
    /// 按前缀长度降序排列的 `(精确文件前缀, canonical_npc_key_lower)`
    pub exact_prefixes_desc: Vec<(String, String)>,
    /// `lower_prefix -> (推荐标准精确前缀, canonical_npc_key_lower)`
    pub lower_to_exact: HashMap<String, (String, String)>,
    /// `canonical_npc_key_lower -> (标准精确 NPC ID, 中文显示名)`
    pub npc_meta_by_lower: HashMap<String, (String, String)>,
}

impl KnownNpcIndex {
    /// 从活跃角色卡片与附加纹理别名构建索引
    pub fn build<'a>(
        cards: impl IntoIterator<Item = &'a NpcSummaryCard>,
        extra_texture_names: &[(String, String)],
    ) -> Self {
        let mut exact_set: BTreeMap<(String, String), ()> = BTreeMap::new();
        let mut lower_to_exact: HashMap<String, (String, String)> = HashMap::new();
        let mut npc_meta_by_lower: HashMap<String, (String, String)> = HashMap::new();

        // 1. 先灌入 46 位原版角色，确保在任何测试或最小沙盒下原版角色始终可识别
        for v in VANILLA_NPCS {
            let key_lower = v.id.to_ascii_lowercase();
            npc_meta_by_lower
                .entry(key_lower.clone())
                .or_insert_with(|| (v.id.to_owned(), v.name_zh.to_owned()));
            exact_set.insert((v.id.to_owned(), key_lower.clone()), ());
            lower_to_exact
                .entry(key_lower.clone())
                .or_insert_with(|| (v.id.to_owned(), key_lower.clone()));

            if !v.xnb_portrait.eq_ignore_ascii_case(v.id) {
                exact_set.insert((v.xnb_portrait.to_owned(), key_lower.clone()), ());
                lower_to_exact
                    .entry(v.xnb_portrait.to_ascii_lowercase())
                    .or_insert_with(|| (v.xnb_portrait.to_owned(), key_lower.clone()));
            }
        }

        // 2. 灌入当前模组库扫描出的全部角色卡片（含拓展 NPC 如 Sophia / AminaSBV / Aideen 等）
        for card in cards {
            if card.backstage_kind.is_some() || card.id.trim().is_empty() {
                continue;
            }
            let exact_id = card.id.trim().to_owned();
            let key_lower = exact_id.to_ascii_lowercase();
            npc_meta_by_lower.insert(
                key_lower.clone(),
                (exact_id.clone(), card.display_name.clone()),
            );
            exact_set.insert((exact_id.clone(), key_lower.clone()), ());
            lower_to_exact.insert(key_lower.clone(), (exact_id, key_lower));
        }

        // 3. 灌入 Data/Characters TextureName 附加别名
        for (npc_l, tex_name) in extra_texture_names {
            let clean_tex = tex_name
                .trim()
                .trim_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("")
                .trim();
            if clean_tex.is_empty() {
                continue;
            }
            if let Some((_, canon_lower)) = lower_to_exact.get(npc_l).cloned() {
                exact_set.insert((clean_tex.to_owned(), canon_lower.clone()), ());
                lower_to_exact
                    .entry(clean_tex.to_ascii_lowercase())
                    .or_insert_with(|| (clean_tex.to_owned(), canon_lower));
            }
        }

        let mut exact_prefixes_desc: Vec<(String, String)> = exact_set.into_keys().collect();
        exact_prefixes_desc.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));

        Self {
            exact_prefixes_desc,
            lower_to_exact,
            npc_meta_by_lower,
        }
    }
}

/// 探测本机模组库中的 Portraiture、PortraiturePlus 与 HDPortraits 状态及配置
pub fn detect_framework_state(mods_root: &Path, suites: &[ModSuite]) -> PortraitureFrameworkState {
    let mut st = PortraitureFrameworkState {
        hpd_option: true, // Portraiture PConfig.cs 默认 HPDOption = true
        ..Default::default()
    };

    for s in suites {
        for c in &s.components {
            let eff_enabled = c.enabled && !c.parent_disabled;
            if c.unique_id.eq_ignore_ascii_case("Platonymous.Portraiture") {
                st.portraiture_installed = true;
                if eff_enabled {
                    st.portraiture_enabled = true;
                    st.portraiture_rel_path = Some(c.rel_path.clone());
                    st.portraiture_suite_key = Some(s.suite_key.clone());
                } else if st.portraiture_rel_path.is_none() {
                    st.portraiture_rel_path = Some(c.rel_path.clone());
                    st.portraiture_suite_key = Some(s.suite_key.clone());
                }
            } else if c.unique_id.eq_ignore_ascii_case("Arborsm.PortraiturePlus") && eff_enabled {
                st.portraiture_plus_enabled = true;
            } else if c
                .unique_id
                .eq_ignore_ascii_case("tlitookilakin.HDPortraits")
                && eff_enabled
            {
                st.hdp_mod_enabled = true;
            }
        }
    }

    if let Some(ref rel) = st.portraiture_rel_path {
        if let Ok(dir) = checked_existing(mods_root, rel) {
            if let Some(cfg) = read_json_bounded(&dir.join("config.json")) {
                st.active_folder = scanner::field(&cfg, "active")
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                if let Some(b) = scanner::field(&cfg, "HPDOption").as_bool() {
                    st.hpd_option = b;
                }
                if let Some(b) = scanner::field(&cfg, "SideLoadHDPWhenNotInstalled").as_bool() {
                    st.sideload_hdp_when_not_installed = b;
                }
                if let Some(b) = scanner::field(&cfg, "SideLoadHDPWhenInstalled").as_bool() {
                    st.sideload_hdp_when_installed = b;
                }
            }
        }
    }

    st
}

/// 高清扫描完整结果
#[derive(Debug, Clone, Default)]
pub struct HdScanReport {
    pub framework: PortraitureFrameworkState,
    /// `npc_key_lower -> HdLooksSlot`
    pub slots_by_npc_lower: HashMap<String, HdLooksSlot>,
    /// `(npc_key_lower, option_id) -> NpcAvatarRef`
    pub previews_by_npc_lower: HashMap<(String, String), NpcAvatarRef>,
}

/// 单张有效高清贴图记录（用于聚合变体与挑选代表缩略图）
#[derive(Clone)]
struct ScannedHdImage {
    file_path: PathBuf,
    file_name: String,
    is_xnb: bool,
    width: u32,
    height: u32,
    is_base_unconditional: bool,
    variant: HdLookVariant,
}

impl ScannedHdImage {
    /// 代表图挑选优先级：常服（0）→ 春（1）→ 夏（2）→ 秋（3）→ 冬（4）→ 其他（5），再按纯季节优先、文件名字典序
    fn representative_rank(&self) -> (u8, u8, &str) {
        if self.is_base_unconditional {
            return (0, 0, self.file_name.as_str());
        }
        let purity = if self.variant.location.is_none() && self.variant.extra_tokens.is_empty() {
            0
        } else {
            1
        };
        let season_rank = match self.variant.season.as_deref() {
            Some("Spring") => 1,
            Some("Summer") => 2,
            Some("Fall") => 3,
            Some("Winter") => 4,
            _ => 5,
        };
        (season_rank, purity, self.file_name.as_str())
    }
}

/// 判断主名（stem）是否属于明显的封面/预览/备份非角色文件
pub fn is_excluded_decor_stem(stem: &str) -> bool {
    if stem.is_empty() || stem.starts_with('.') || stem.starts_with('(') {
        return true;
    }
    let lower = stem.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "icon"
            | "preview"
            | "thumbnail"
            | "cover"
            | "avatar"
            | "screenshot"
            | "sample"
            | "banner"
            | "comparison"
            | "logo"
            | "readme"
    ) || lower.starts_with("preview_")
        || lower.starts_with("screenshot")
        || lower.starts_with("sample_")
}

/// 剥离 `_anim_` 动画帧后缀，返回 `(key_stem, anim_tail_with_prefix)`
fn split_anim_suffix(stem: &str) -> (&str, Option<&str>) {
    if let Some(pos) = stem.find("_anim_") {
        (&stem[..pos], Some(&stem[pos..]))
    } else {
        (stem, None)
    }
}

/// 常见星露谷地点名映射为中文说明（原版 Portraiture 支持 `Name_<Location>` 与 `Name_<Location>_<season>`）
fn known_location_zh(token: &str) -> Option<(&'static str, &'static str)> {
    match token.to_ascii_lowercase().as_str() {
        "beach" => Some(("Beach", "海滩")),
        "hospital" | "clinic" => Some(("Hospital", "诊所")),
        "joja" | "jojamart" => Some(("JojaMart", "Joja 超市")),
        "theater" | "movietheater" => Some(("MovieTheater", "电影院")),
        "island" | "islandsouth" | "resort" => Some(("IslandSouth", "姜岛海滩")),
        "bathhouse" | "bathhouse_pool" => Some(("BathHouse_Pool", "澡堂")),
        "saloon" => Some(("Saloon", "酒吧")),
        _ => None,
    }
}

/// 解析后缀部分生成 `HdLookVariant`（精确判定是否需要 `PortraiturePlus`）
fn parse_hd_suffix_variant(suffix: &str, is_animated: bool) -> HdLookVariant {
    let trimmed = suffix.trim_matches('_');
    if trimmed.is_empty() {
        return HdLookVariant {
            season: None,
            location: None,
            extra_tokens: Vec::new(),
            is_animated,
            requires_portraiture_plus: !suffix.is_empty(), // 如有尾随多余下划线 `Name_`
            label: if is_animated {
                "常服（动态）".into()
            } else {
                "常服".into()
            },
        };
    }

    let raw_tokens: Vec<&str> = suffix.split('_').filter(|t| !t.is_empty()).collect();
    let has_empty_seg = suffix.split('_').any(|t| t.is_empty());

    // 判定原版 Portraiture 能否原生命中该后缀：
    // 原版仅支持：
    // 1) 单段全小写季节：spring / summer / fall / winter
    // 2) 单段精确地点名（如 Beach / Hospital / JojaMart / MovieTheater 等）
    // 3) 两段 `<精确地点名>_<全小写季节>`
    let is_exact_lower_season = |s: &str| matches!(s, "spring" | "summer" | "fall" | "winter");
    let is_vanilla_location =
        |s: &str| known_location_zh(s).is_some_and(|(exact_loc, _)| exact_loc == s);

    let vanilla_compatible = !has_empty_seg
        && match raw_tokens.as_slice() {
            [only] => is_exact_lower_season(only) || is_vanilla_location(only),
            [loc, sea] => is_vanilla_location(loc) && is_exact_lower_season(sea),
            _ => false,
        };

    let mut season: Option<String> = None;
    let mut season_zh_label: Option<&'static str> = None;
    let mut location: Option<String> = None;
    let mut detail_labels: Vec<String> = Vec::new();
    let mut extra_tokens: Vec<String> = Vec::new();

    for &tok in &raw_tokens {
        let low = tok.to_ascii_lowercase();
        match low.as_str() {
            "spring" => {
                season = Some("Spring".into());
                season_zh_label = Some("春");
            }
            "summer" => {
                season = Some("Summer".into());
                season_zh_label = Some("夏");
            }
            "fall" => {
                season = Some("Fall".into());
                season_zh_label = Some("秋");
            }
            "winter" => {
                season = Some("Winter".into());
                season_zh_label = Some("冬");
            }
            _ => {
                if let Some((canon_loc, loc_zh)) = known_location_zh(tok) {
                    if location.is_none() {
                        location = Some(canon_loc.to_owned());
                    }
                    push_unique(&mut detail_labels, loc_zh.to_owned());
                    if canon_loc != tok {
                        extra_tokens.push(tok.to_owned());
                    }
                } else {
                    let zh = match low.as_str() {
                        "indoor" | "indoors" => "室内",
                        "outdoor" | "outdoors" => "室外",
                        "makeup" => "妆容",
                        "rain" | "rainy" => "雨天",
                        "storm" | "stormy" => "暴雨",
                        "snow" | "snowy" => "雪天",
                        "flowerdance" | "spring24" => "花舞节",
                        "spiritseve" | "fall27" => "万灵节",
                        "eggfestival" | "eggfest" | "spring13" => "复活节",
                        "luau" | "summer11" => "夏威夷宴会",
                        "moonlightjellies" | "jellies" | "summer28" => "月光水母节",
                        "fair" | "fall16" => "展览会",
                        "festivalofice" | "icefest" | "winter8" => "冰雪节",
                        "winterstar" | "winter25" => "冬日星盛宴",
                        "festival" => "节日",
                        "wedding" => "婚礼",
                        "swimsuit" => "泳装",
                        "base" | "normal" | "default" => "基础",
                        "work" => "工作",
                        "wethair" => "湿发",
                        "fortuneteller" => "占卜",
                        _ => tok,
                    };
                    extra_tokens.push(tok.to_owned());
                    push_unique(&mut detail_labels, zh.to_owned());
                }
            }
        }
    }

    let mut label = match (season_zh_label, detail_labels.is_empty()) {
        (Some(s), true) => s.to_owned(),
        (Some(s), false) => format!("{s}（{}）", detail_labels.join("·")),
        (None, false) => detail_labels.join("·"),
        (None, true) => trimmed.to_owned(),
    };
    if is_animated {
        label.push_str("·动态");
    }

    HdLookVariant {
        season,
        location,
        extra_tokens,
        is_animated,
        requires_portraiture_plus: !vanilla_compatible,
        label,
    }
}

fn push_unique(vec: &mut Vec<String>, item: String) {
    if !vec.iter().any(|x| x == &item) {
        vec.push(item);
    }
}

/// 解析 Content Patcher 的 `Target` 或 `FromFile` 字段（兼容逗号分隔字符串与字符串数组）
fn cp_string_list(val: &Value) -> Vec<String> {
    match val {
        Value::String(s) => s
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
            .collect(),
        Value::Array(arr) => arr
            .iter()
            .filter_map(json_scalar_str)
            .flat_map(|s| {
                s.split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// 读取 PNG 或 XNB 文件的图像像素尺寸
fn read_hd_image_dims(path: &Path, is_xnb: bool) -> Option<(u32, u32)> {
    if is_xnb {
        xnb_dimensions(path)
    } else {
        let (w, h) = png_dimensions(path);
        (w > 0 && h > 0).then_some((w, h))
    }
}

/// 在忽略大小写意义下查找该文件名可能归属的 NPC `key_lower`（用于把错误扩展名或大小写写错的告警挂到对应角色上）
fn guess_npc_for_warning<'a>(
    stem: &str,
    known_npcs: &'a KnownNpcIndex,
) -> Option<(&'a str, &'a str)> {
    let (key_stem, _) = split_anim_suffix(stem);
    let low = key_stem.to_ascii_lowercase();
    for (exact_prefix, npc_lower) in &known_npcs.exact_prefixes_desc {
        let prefix_low = exact_prefix.to_ascii_lowercase();
        if low == prefix_low
            || (low.len() > prefix_low.len()
                && low.starts_with(prefix_low.as_str())
                && matches!(low.as_bytes()[prefix_low.len()], b'_' | b'-'))
        {
            return Some((exact_prefix.as_str(), npc_lower.as_str()));
        }
    }
    None
}

/// 扫描全库所有已启用的 Portraiture / PortraiturePlus / HDP 高清立绘候选与告警
pub fn scan_hd_looks_slots<F>(
    mods_root: &Path,
    suites: &[ModSuite],
    known_npcs: &KnownNpcIndex,
    has_cache_dir: bool,
    mut resolve_xnb: F,
) -> HdScanReport
where
    F: FnMut(&Path) -> Option<(PathBuf, u32, u32)>,
{
    let framework = detect_framework_state(mods_root, suites);
    let mut report = HdScanReport {
        framework: framework.clone(),
        ..Default::default()
    };

    if !framework.portraiture_enabled {
        return report;
    }

    let mut options_by_npc: HashMap<String, Vec<HdLookOption>> = HashMap::new();
    let mut warnings_by_npc: HashMap<String, Vec<HdScanWarning>> = HashMap::new();

    let mut push_warn = |npc_lower: &str, rel_path: String, reason: String| {
        let list = warnings_by_npc.entry(npc_lower.to_owned()).or_default();
        if !list
            .iter()
            .any(|w| w.rel_path == rel_path && w.reason == reason)
        {
            list.push(HdScanWarning { rel_path, reason });
        }
    };

    // ────────────── 1. 直放文件夹：Mods/<Portraiture>/Portraits/<目录名>/ ──────────────
    if let Some(ref port_rel) = framework.portraiture_rel_path {
        if let Ok(portraits_root) = checked_existing(mods_root, &format!("{port_rel}/Portraits")) {
            if long_path(&portraits_root).is_dir() {
                let mut subdirs: Vec<(String, PathBuf)> = Vec::new();
                if let Ok(rd) = fs::read_dir(long_path(&portraits_root)) {
                    for entry in rd.flatten() {
                        let Ok(meta) = entry.path().symlink_metadata() else {
                            continue;
                        };
                        if link(&meta) || !meta.is_dir() {
                            continue;
                        }
                        let Some(dir_name) = entry.file_name().to_str().map(str::to_owned) else {
                            continue;
                        };
                        if dir_name.starts_with('.') {
                            continue;
                        }
                        subdirs.push((dir_name, portraits_root.join(entry.file_name())));
                    }
                }
                subdirs.sort_by(|a, b| a.0.cmp(&b.0));

                for (folder_name, folder_dir) in subdirs {
                    let folder_rel = format!("{port_rel}/Portraits/{folder_name}");
                    if matches!(folder_name.to_ascii_lowercase().as_str(), "vanilla" | "hdp") {
                        continue;
                    }

                    scan_folder_images_into_options(
                        mods_root,
                        &folder_dir,
                        &folder_rel,
                        false, // 直放文件夹仅读顶层（TopDirectoryOnly）
                        &folder_name,
                        &folder_name,
                        "direct_folder",
                        None,
                        framework.portraiture_suite_key.as_deref(),
                        framework.portraiture_plus_enabled,
                        known_npcs,
                        has_cache_dir,
                        &mut resolve_xnb,
                        &mut options_by_npc,
                        &mut report.previews_by_npc_lower,
                        &mut push_warn,
                    );
                }
            }
        }
    }

    // ────────────── 2. Portraiture 与 PortraiturePlus 内容包 ──────────────
    let mut enabled_comps: Vec<(&ModSuite, &ModComponent)> = suites
        .iter()
        .filter(|s| !s.is_builtin)
        .flat_map(|s| {
            s.components
                .iter()
                .filter(|c| c.enabled && !c.parent_disabled)
                .map(move |c| (s, c))
        })
        .collect();
    enabled_comps.sort_by(|a, b| {
        a.1.rel_path
            .to_ascii_uppercase()
            .cmp(&b.1.rel_path.to_ascii_uppercase())
            .then_with(|| a.1.unique_id.cmp(&b.1.unique_id))
    });

    for (suite, comp) in &enabled_comps {
        let is_vanilla_port_pack = comp.dependencies.iter().any(|d| {
            d.is_content_pack_for && d.unique_id.eq_ignore_ascii_case("Platonymous.Portraiture")
        });
        let is_plus_pack = comp.dependencies.iter().any(|d| {
            d.is_content_pack_for && d.unique_id.eq_ignore_ascii_case("Arborsm.PortraiturePlus")
        });

        if !is_vanilla_port_pack && !is_plus_pack {
            continue;
        }
        let Ok(comp_dir) = checked_existing(mods_root, &comp.rel_path) else {
            continue;
        };
        if !long_path(&comp_dir).is_dir() {
            continue;
        }

        let display = if !suite.display_name.trim().is_empty() {
            suite.display_name.clone()
        } else {
            comp.name.clone()
        };

        if is_vanilla_port_pack {
            // 严格按实机验证 4 检查原版 Portraiture 内容包：子目录图片或非精确角色名图片会直接炸穿 SaveLoaded
            scan_strict_vanilla_portraiture_pack(
                mods_root,
                &comp_dir,
                &comp.rel_path,
                &comp.unique_id,
                &display,
                &suite.suite_key,
                known_npcs,
                has_cache_dir,
                &mut resolve_xnb,
                &mut options_by_npc,
                &mut report.previews_by_npc_lower,
                &mut push_warn,
            );
        } else if is_plus_pack {
            scan_folder_images_into_options(
                mods_root,
                &comp_dir,
                &comp.rel_path,
                true, // PortraiturePlus 内容包支持递归子目录
                &comp.unique_id,
                &display,
                "content_pack",
                Some(comp.unique_id.as_str()),
                Some(suite.suite_key.as_str()),
                framework.portraiture_plus_enabled,
                known_npcs,
                has_cache_dir,
                &mut resolve_xnb,
                &mut options_by_npc,
                &mut report.previews_by_npc_lower,
                &mut push_warn,
            );
        }
    }

    // ────────────── 3. HD Portraits (Mods/HDPortraits/<NpcName>) 聚合槽与侧载包 ──────────────
    let sideload_enabled = (!framework.hdp_mod_enabled
        && framework.sideload_hdp_when_not_installed)
        || (framework.hdp_mod_enabled && framework.sideload_hdp_when_installed);

    if framework.hpd_option || sideload_enabled {
        scan_hdp_cp_packs(
            mods_root,
            &enabled_comps,
            known_npcs,
            framework.hpd_option,
            sideload_enabled,
            framework.portraiture_plus_enabled,
            has_cache_dir,
            &mut resolve_xnb,
            &mut options_by_npc,
            &mut report.previews_by_npc_lower,
        );
    }

    // ────────────── 4. 组装每个 NPC 的 HdLooksSlot（第 1 项固定为 "vanilla"） ──────────────
    let mut all_npcs: HashSet<String> = options_by_npc.keys().cloned().collect();
    all_npcs.extend(warnings_by_npc.keys().cloned());

    for npc_lower in all_npcs {
        let real_opts = options_by_npc.remove(&npc_lower).unwrap_or_default();
        let warnings = warnings_by_npc.remove(&npc_lower).unwrap_or_default();
        let mut options = Vec::new();
        if !real_opts.is_empty() {
            options.push(HdLookOption {
                id: "vanilla".into(),
                folder: "Vanilla".into(),
                name: "不用高清（显示普通立绘）".into(),
                source_kind: "vanilla".into(),
                source_unique_id: None,
                suite_key: None,
                rel_path: None,
                requires_portraiture_plus: false,
                notes: Vec::new(),
                variants: Vec::new(),
                thumbnail: None,
            });
            options.extend(real_opts);
        }

        if !options.is_empty() || !warnings.is_empty() {
            report
                .slots_by_npc_lower
                .insert(npc_lower, HdLooksSlot { options, warnings });
        }
    }

    report
}

#[allow(clippy::too_many_arguments)]
fn scan_folder_images_into_options<F, W>(
    mods_root: &Path,
    scan_dir: &Path,
    folder_rel: &str,
    allow_subdirs: bool,
    runtime_folder: &str,
    display_name: &str,
    source_kind: &str,
    source_unique_id: Option<&str>,
    suite_key: Option<&str>,
    portraiture_plus_enabled: bool,
    known_npcs: &KnownNpcIndex,
    has_cache_dir: bool,
    resolve_xnb: &mut F,
    options_by_npc: &mut HashMap<String, Vec<HdLookOption>>,
    previews_by_npc: &mut HashMap<(String, String), NpcAvatarRef>,
    push_warn: &mut W,
) where
    F: FnMut(&Path) -> Option<(PathBuf, u32, u32)>,
    W: FnMut(&str, String, String),
{
    let max_depth = if allow_subdirs { 4 } else { 2 };
    let mut files_to_check: Vec<(PathBuf, String, usize)> = Vec::new();

    for entry in walkdir::WalkDir::new(long_path(scan_dir))
        .follow_links(false)
        .follow_root_links(false)
        .max_depth(max_depth)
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
        let depth = entry.depth();
        let Some(fname) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let rel_in_mods = entry
            .path()
            .strip_prefix(long_path(mods_root))
            .ok()
            .or_else(|| entry.path().strip_prefix(mods_root).ok())
            .map(|r| txt(r).replace('\\', "/"))
            .unwrap_or_else(|| format!("{folder_rel}/{fname}"));
        let clean_abs = mods_root.join(&rel_in_mods);
        files_to_check.push((clean_abs, rel_in_mods, depth));
    }

    files_to_check.sort_by(|a, b| a.1.cmp(&b.1));

    // key_stem.to_ascii_lowercase() -> (first_exact_key_stem, first_rel_path, npc_lower)
    let mut seen_keys_lower: HashMap<String, (String, String, String)> = HashMap::new();
    let mut images_by_npc: HashMap<String, Vec<ScannedHdImage>> = HashMap::new();

    for (file_path, rel_in_mods, depth) in files_to_check {
        let Some(file_name) = file_path
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        if file_name.starts_with('.') || file_name.starts_with('(') {
            continue;
        }
        let Some((raw_stem, raw_ext)) = file_name.rsplit_once('.') else {
            continue;
        };
        if is_excluded_decor_stem(raw_stem) {
            continue;
        }

        let ext_lower = raw_ext.to_ascii_lowercase();
        if source_kind == "hdp_sideload" && ext_lower != "png" {
            // Portraiture 侧载 HDP 包使用 Directory.EnumerateFiles("*.png", AllDirectories)，仅加载 PNG
            continue;
        }
        let is_img_ext = matches!(ext_lower.as_str(), "png" | "xnb" | "webp" | "jpg" | "jpeg");
        if !is_img_ext {
            continue;
        }

        // 直放文件夹不读嵌套子目录（depth > 1）
        if !allow_subdirs && depth > 1 {
            if let Some((_, npc_lower)) = guess_npc_for_warning(raw_stem, known_npcs) {
                push_warn(
                    npc_lower,
                    rel_in_mods,
                    "Portraiture 直放文件夹仅读取该文件夹顶层的贴图，嵌套子目录中的文件不会被加载"
                        .into(),
                );
            }
            continue;
        }

        // 扩展名格式与大小写校验（原版 Portraiture EndsWith(".png") || EndsWith(".xnb") 区分大小写）
        if matches!(ext_lower.as_str(), "webp" | "jpg" | "jpeg") {
            if let Some((_, npc_lower)) = guess_npc_for_warning(raw_stem, known_npcs) {
                push_warn(
                    npc_lower,
                    rel_in_mods,
                    format!("Portraiture 仅支持 .png 或 .xnb 贴图，不支持 .{raw_ext}"),
                );
            }
            continue;
        }
        if raw_ext != "png" && raw_ext != "xnb" {
            if let Some((_, npc_lower)) = guess_npc_for_warning(raw_stem, known_npcs) {
                push_warn(
                    npc_lower,
                    rel_in_mods,
                    format!(
                        "文件扩展名含大写字母（.{raw_ext}），Portraiture 区分大小写无法读取，请改为小写 .{ext_lower}"
                    ),
                );
            }
            continue;
        }

        let is_xnb = raw_ext == "xnb";
        let (key_stem, anim_tail) = split_anim_suffix(raw_stem);
        let is_animated = anim_tail.is_some();

        // 匹配精确大小写 NPC 内部名前缀
        let mut matched_exact: Option<(&str, &str, &str)> = None;
        for (exact_prefix, npc_lower) in &known_npcs.exact_prefixes_desc {
            if key_stem == exact_prefix {
                matched_exact = Some((exact_prefix.as_str(), npc_lower.as_str(), ""));
                break;
            }
            if key_stem.len() > exact_prefix.len()
                && key_stem.starts_with(exact_prefix.as_str())
                && key_stem.as_bytes()[exact_prefix.len()] == b'_'
            {
                let suffix = &key_stem[exact_prefix.len() + 1..];
                matched_exact = Some((exact_prefix.as_str(), npc_lower.as_str(), suffix));
                break;
            }
        }

        let Some((_, npc_lower, suffix)) = matched_exact else {
            // 检查是否仅因角色名大小写或连字符 `-` 写错而未能匹配
            if let Some((expected_exact, guessed_npc_lower)) =
                guess_npc_for_warning(raw_stem, known_npcs)
            {
                push_warn(
                    guessed_npc_lower,
                    rel_in_mods,
                    format!(
                        "文件名前缀与角色内部名大小写或下划线格式不一致（预期以「{expected_exact}」开头），Portraiture 无法读取"
                    ),
                );
            }
            continue;
        };

        // 检测同一文件夹内同名不同大小写冲突（PortraiturePlus ToDictionary(ToLowerInvariant) 会抛 ArgumentException）
        let key_lower = key_stem.to_ascii_lowercase();
        if let Some((prev_stem, prev_rel, _)) = seen_keys_lower.get(&key_lower) {
            if prev_stem != key_stem {
                push_warn(
                    npc_lower,
                    rel_in_mods.clone(),
                    format!(
                        "与同文件夹下的「{prev_rel}」存在大小写重名，启用 PortraiturePlus 时会触发重复键异常"
                    ),
                );
                continue;
            }
        } else {
            seen_keys_lower.insert(
                key_lower,
                (
                    key_stem.to_owned(),
                    rel_in_mods.clone(),
                    npc_lower.to_owned(),
                ),
            );
        }

        let Some((width, height)) = read_hd_image_dims(&file_path, is_xnb) else {
            push_warn(
                npc_lower,
                rel_in_mods,
                "贴图文件头损坏或无法解析尺寸，已跳过".into(),
            );
            continue;
        };

        let mut variant = parse_hd_suffix_variant(suffix, is_animated);
        if source_kind == "content_pack" && source_unique_id.is_some() && allow_subdirs {
            // PortraiturePlus 专属内容包统一标记依赖 PortraiturePlus
            variant.requires_portraiture_plus = true;
        }
        let is_base_unconditional = suffix.is_empty();

        images_by_npc
            .entry(npc_lower.to_owned())
            .or_default()
            .push(ScannedHdImage {
                file_path,
                file_name,
                is_xnb,
                width,
                height,
                is_base_unconditional,
                variant,
            });
    }

    for (npc_lower, mut imgs) in images_by_npc {
        if imgs.is_empty() {
            continue;
        }
        imgs.sort_by(|a, b| a.representative_rank().cmp(&b.representative_rank()));

        let rep = &imgs[0];
        let (thumb, preview) = build_hd_thumbnail_and_preview(
            mods_root,
            rep,
            display_name,
            suite_key,
            has_cache_dir,
            resolve_xnb,
        );

        let any_requires_plus = imgs.iter().any(|i| i.variant.requires_portraiture_plus);
        let all_requires_plus = imgs.iter().all(|i| i.variant.requires_portraiture_plus);
        let mut notes = Vec::new();
        if any_requires_plus && !portraiture_plus_enabled {
            if all_requires_plus {
                notes.push(
                    "该立绘使用了扩展后缀（如大写季节、室内外或节日条件），需启用 PortraiturePlus 模组才能正常显示"
                        .into(),
                );
            } else {
                notes.push(
                    "部分季节或条件变体使用了扩展后缀，需启用 PortraiturePlus 模组才能按条件切换"
                        .into(),
                );
            }
        }

        let variants: Vec<HdLookVariant> = imgs.into_iter().map(|i| i.variant).collect();
        let option_id = runtime_folder.to_owned();

        if let Some(prev) = preview {
            previews_by_npc.insert((npc_lower.clone(), option_id.clone()), prev);
        }

        options_by_npc
            .entry(npc_lower)
            .or_default()
            .push(HdLookOption {
                id: option_id,
                folder: runtime_folder.to_owned(),
                name: display_name.to_owned(),
                source_kind: source_kind.to_owned(),
                source_unique_id: source_unique_id.map(str::to_owned),
                suite_key: suite_key.map(str::to_owned),
                rel_path: Some(folder_rel.to_owned()),
                requires_portraiture_plus: any_requires_plus,
                notes,
                variants,
                thumbnail: thumb,
            });
    }
}

/// 严格扫描 `ContentPackFor: Platonymous.Portraiture` 内容包：
/// 实机验证 4 证实，只要包内存在子目录 `.png/.xnb` 或文件名（去 `_anim_` 后）不是精确 NPC 名的图片，
/// `PortraitureMod.Initialize()` 就会在 `SaveLoaded` 抛异常中断。
#[allow(clippy::too_many_arguments)]
fn scan_strict_vanilla_portraiture_pack<F, W>(
    mods_root: &Path,
    comp_dir: &Path,
    comp_rel: &str,
    comp_uid: &str,
    display_name: &str,
    suite_key: &str,
    known_npcs: &KnownNpcIndex,
    has_cache_dir: bool,
    resolve_xnb: &mut F,
    options_by_npc: &mut HashMap<String, Vec<HdLookOption>>,
    previews_by_npc: &mut HashMap<(String, String), NpcAvatarRef>,
    push_warn: &mut W,
) where
    F: FnMut(&Path) -> Option<(PathBuf, u32, u32)>,
    W: FnMut(&str, String, String),
{
    let mut valid_root_images: Vec<(String, ScannedHdImage)> = Vec::new();
    let mut breaking_reasons: Vec<(Option<String>, String, String)> = Vec::new();
    let mut involved_npcs: BTreeSet<String> = BTreeSet::new();

    for entry in walkdir::WalkDir::new(long_path(comp_dir))
        .follow_links(false)
        .follow_root_links(false)
        .max_depth(5)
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
        let depth = entry.depth();
        let Some(fname) = entry.file_name().to_str() else {
            continue;
        };
        let Some((raw_stem, raw_ext)) = fname.rsplit_once('.') else {
            continue;
        };
        if raw_ext != "png" && raw_ext != "xnb" {
            let ext_l = raw_ext.to_ascii_lowercase();
            if matches!(ext_l.as_str(), "png" | "xnb") {
                if let Some((_, npc_l)) = guess_npc_for_warning(raw_stem, known_npcs) {
                    push_warn(
                        npc_l,
                        format!("{comp_rel}/{fname}"),
                        format!("扩展名 .{raw_ext} 含大写字母，Portraiture 无法读取"),
                    );
                }
            }
            continue;
        }

        let rel_in_mods = entry
            .path()
            .strip_prefix(long_path(mods_root))
            .ok()
            .or_else(|| entry.path().strip_prefix(mods_root).ok())
            .map(|r| txt(r).replace('\\', "/"))
            .unwrap_or_else(|| format!("{comp_rel}/{fname}"));
        let clean_abs = mods_root.join(&rel_in_mods);

        // 炸弹 1：子目录图片导致 ModContent.Load(fileName) 抛 SContentLoadException
        if depth > 1 {
            let guessed = guess_npc_for_warning(raw_stem, known_npcs).map(|(_, l)| l.to_owned());
            if let Some(ref g) = guessed {
                involved_npcs.insert(g.clone());
            }
            breaking_reasons.push((
                guessed,
                rel_in_mods,
                format!(
                    "原版 Portraiture 内容包「{display_name}」包含子目录贴图，会导致进档 SaveLoaded 加载异常中断"
                ),
            ));
            continue;
        }

        // 炸弹 2：根目录图片名（去 _anim_ 后）不是精确的已知角色内部名（含季节后缀或 icon.png 等）
        let (key_stem, anim_tail) = split_anim_suffix(raw_stem);
        let exact_hit = known_npcs
            .exact_prefixes_desc
            .iter()
            .find(|(exact, _)| exact == key_stem);

        let Some((_, npc_lower)) = exact_hit else {
            let guessed = guess_npc_for_warning(raw_stem, known_npcs).map(|(_, l)| l.to_owned());
            if let Some(ref g) = guessed {
                involved_npcs.insert(g.clone());
            }
            breaking_reasons.push((
                guessed,
                rel_in_mods,
                format!(
                    "原版 Portraiture 内容包「{display_name}」根目录含非精确角色名文件「{fname}」，会导致进档 SaveLoaded 抛出空引用异常中断加载（如需季节后缀请改为直放文件夹或 PortraiturePlus 内容包）"
                ),
            ));
            continue;
        };

        involved_npcs.insert(npc_lower.clone());
        let is_xnb = raw_ext == "xnb";
        if let Some((w, h)) = read_hd_image_dims(&clean_abs, is_xnb) {
            valid_root_images.push((
                npc_lower.clone(),
                ScannedHdImage {
                    file_path: clean_abs,
                    file_name: fname.to_owned(),
                    is_xnb,
                    width: w,
                    height: h,
                    is_base_unconditional: true,
                    variant: parse_hd_suffix_variant("", anim_tail.is_some()),
                },
            ));
        }
    }

    if !breaking_reasons.is_empty() {
        for (maybe_npc, rel_path, reason) in breaking_reasons {
            if let Some(npc_l) = maybe_npc {
                push_warn(&npc_l, rel_path, reason);
            } else {
                for npc_l in &involved_npcs {
                    push_warn(npc_l, rel_path.clone(), reason.clone());
                }
            }
        }
        // 含破坏性文件的内容包不混入可用 options
        return;
    }

    let mut grouped: HashMap<String, Vec<ScannedHdImage>> = HashMap::new();
    for (npc_l, img) in valid_root_images {
        grouped.entry(npc_l).or_default().push(img);
    }

    for (npc_lower, mut imgs) in grouped {
        imgs.sort_by(|a, b| a.representative_rank().cmp(&b.representative_rank()));
        let rep = &imgs[0];
        let (thumb, preview) = build_hd_thumbnail_and_preview(
            mods_root,
            rep,
            display_name,
            Some(suite_key),
            has_cache_dir,
            resolve_xnb,
        );
        let variants: Vec<HdLookVariant> = imgs.into_iter().map(|i| i.variant).collect();
        if let Some(prev) = preview {
            previews_by_npc.insert((npc_lower.clone(), comp_uid.to_owned()), prev);
        }
        options_by_npc
            .entry(npc_lower)
            .or_default()
            .push(HdLookOption {
                id: comp_uid.to_owned(),
                folder: comp_uid.to_owned(),
                name: display_name.to_owned(),
                source_kind: "content_pack".into(),
                source_unique_id: Some(comp_uid.to_owned()),
                suite_key: Some(suite_key.to_owned()),
                rel_path: Some(comp_rel.to_owned()),
                requires_portraiture_plus: false,
                notes: Vec::new(),
                variants,
                thumbnail: thumb,
            });
    }
}

type HdpProviderItem<'a> = (&'a ModSuite, &'a ModComponent, Option<ScannedHdImage>);

/// 扫描提供 `Mods/HDPortraits/<NpcName>` 的 CP 包以生成 `"HDP"` 聚合槽与 `SideLoadHDP*` 侧载候选。
/// - `"HDP"` 聚合槽通过 Content Patcher 的 `Mods/HDPortraits/<NpcName>` 虚拟资产解析；
/// - `SideLoadHDP*` 侧载文件夹在 Portraiture 运行时不读 `content.json`，而是对声明了 `tlitookilakin.HDPortraits`
///   依赖的 CP 包递归枚举 `*.png`，以不含扩展名的文件名作为 `<UniqueID>><Key>` 贴图键，因此仅列出包内确实存在可命中贴图键的角色。
#[allow(clippy::too_many_arguments)]
fn scan_hdp_cp_packs<F>(
    mods_root: &Path,
    enabled_comps: &[(&ModSuite, &ModComponent)],
    known_npcs: &KnownNpcIndex,
    include_hdp_aggregate: bool,
    include_sideload: bool,
    portraiture_plus_enabled: bool,
    has_cache_dir: bool,
    resolve_xnb: &mut F,
    options_by_npc: &mut HashMap<String, Vec<HdLookOption>>,
    previews_by_npc: &mut HashMap<(String, String), NpcAvatarRef>,
) where
    F: FnMut(&Path) -> Option<(PathBuf, u32, u32)>,
{
    if include_hdp_aggregate {
        let mut hdp_providers: HashMap<String, Vec<HdpProviderItem<'_>>> = HashMap::new();

        for &(suite, comp) in enabled_comps {
            let is_cp = comp.dependencies.iter().any(|d| {
                d.is_content_pack_for
                    && d.unique_id
                        .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
            });
            let is_hdp_pack = comp.dependencies.iter().any(|d| {
                d.is_content_pack_for
                    && d.unique_id
                        .eq_ignore_ascii_case("tlitookilakin.HDPortraits")
            });
            if !is_cp && !is_hdp_pack {
                continue;
            }
            let Ok(comp_dir) = checked_existing(mods_root, &comp.rel_path) else {
                continue;
            };
            let Some(root_doc) = read_json_bounded_inner(&comp_dir.join("content.json"), true)
            else {
                continue;
            };

            let mut docs = vec![root_doc.clone()];
            // 展开 1 级 Include
            if let Some(changes) = scanner::field(&root_doc, "Changes").as_array() {
                for ch in changes.iter().take(64) {
                    if scanner::field(ch, "Action")
                        .as_str()
                        .is_some_and(|a| a.eq_ignore_ascii_case("Include"))
                    {
                        for inc in cp_string_list(scanner::field(ch, "FromFile")) {
                            let clean = inc.trim().replace('\\', "/");
                            if !clean.contains("{{") {
                                if let Ok(inc_p) = checked_existing(&comp_dir, &clean) {
                                    if let Some(d) = read_json_bounded_inner(&inc_p, true) {
                                        docs.push(d);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut hit_npcs: HashMap<String, Option<ScannedHdImage>> = HashMap::new();
            let mut portrait_files_by_npc: HashMap<String, ScannedHdImage> = HashMap::new();
            let mut custom_loaded_assets: HashMap<String, String> = HashMap::new();
            let mut meta_json_by_npc: HashMap<String, String> = HashMap::new();

            for doc in &docs {
                let Some(changes) = scanner::field(doc, "Changes").as_array() else {
                    continue;
                };
                for ch in changes {
                    let targets = cp_string_list(scanner::field(ch, "Target"));
                    let from_files = cp_string_list(scanner::field(ch, "FromFile"));

                    for raw_t in targets {
                        let norm_t = raw_t.trim().replace('\\', "/");
                        let low_t = norm_t.to_ascii_lowercase();

                        if let Some(ff) = from_files.first() {
                            if !low_t.starts_with("mods/hdportraits") {
                                custom_loaded_assets.insert(low_t.clone(), ff.clone());
                            }
                        }

                        if low_t == "mods/hdportraits" {
                            if let Some(entries) = scanner::field(ch, "Entries").as_object() {
                                for raw_k in entries.keys() {
                                    let npc_seg = raw_k.trim().to_ascii_lowercase();
                                    if let Some((_, canon_lower)) =
                                        known_npcs.lower_to_exact.get(&npc_seg)
                                    {
                                        hit_npcs.entry(canon_lower.clone()).or_insert(None);
                                    }
                                }
                            }
                        } else if let Some(tail) = low_t.strip_prefix("mods/hdportraits/") {
                            let npc_seg = tail.split('/').next().unwrap_or("").trim();
                            if let Some((_, canon_lower)) = known_npcs.lower_to_exact.get(npc_seg) {
                                if let Some(ff) = from_files.first() {
                                    if ff.trim().to_ascii_lowercase().ends_with(".json") {
                                        meta_json_by_npc
                                            .entry(canon_lower.clone())
                                            .or_insert_with(|| ff.clone());
                                    }
                                }
                                let sample = from_files
                                    .first()
                                    .and_then(|f| try_load_sample_image(&comp_dir, f));
                                let entry = hit_npcs.entry(canon_lower.clone()).or_insert(None);
                                if entry.is_none() && sample.is_some() {
                                    *entry = sample;
                                }
                            }
                        } else if let Some(tail) = low_t.strip_prefix("portraits/") {
                            let npc_seg = tail.split(['/', '_']).next().unwrap_or("").trim();
                            if let Some((_, canon_lower)) = known_npcs.lower_to_exact.get(npc_seg) {
                                if !portrait_files_by_npc.contains_key(canon_lower) {
                                    if let Some(img) = from_files
                                        .first()
                                        .and_then(|f| try_load_sample_image(&comp_dir, f))
                                    {
                                        portrait_files_by_npc.insert(canon_lower.clone(), img);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            for (npc_lower, mut sample) in hit_npcs {
                if sample.is_none() {
                    if let Some(meta_rel) = meta_json_by_npc.get(&npc_lower) {
                        let clean_meta = meta_rel.trim().replace('\\', "/");
                        if let Ok(meta_path) = checked_existing(&comp_dir, &clean_meta) {
                            if let Some(meta_doc) = read_json_bounded(&meta_path) {
                                if let Some(p_asset) =
                                    scanner::field(&meta_doc, "Portrait").as_str()
                                {
                                    let key =
                                        p_asset.trim().replace('\\', "/").to_ascii_lowercase();
                                    if let Some(img_rel) = custom_loaded_assets.get(&key) {
                                        sample = try_load_sample_image(&comp_dir, img_rel);
                                    }
                                }
                            }
                        }
                    }
                }
                if sample.is_none() {
                    sample = portrait_files_by_npc.remove(&npc_lower);
                }
                hdp_providers
                    .entry(npc_lower)
                    .or_default()
                    .push((suite, comp, sample));
            }
        }

        for (npc_lower, providers) in hdp_providers {
            if providers.is_empty() {
                continue;
            }
            let last_with_img = providers
                .iter()
                .rev()
                .find_map(|(s, _, img)| img.as_ref().map(|i| (*s, i)));
            let (thumb, preview) = if let Some((s, rep)) = last_with_img {
                build_hd_thumbnail_and_preview(
                    mods_root,
                    rep,
                    "HD Portraits 整合 (HDP)",
                    Some(s.suite_key.as_str()),
                    has_cache_dir,
                    resolve_xnb,
                )
            } else {
                (None, None)
            };
            if let Some(prev) = preview {
                previews_by_npc.insert((npc_lower.clone(), "HDP".into()), prev);
            }
            let provider_names: Vec<&str> = providers
                .iter()
                .map(|(s, _, _)| s.display_name.as_str())
                .collect();
            options_by_npc
                .entry(npc_lower)
                .or_default()
                .push(HdLookOption {
                    id: "HDP".into(),
                    folder: "HDP".into(),
                    name: "HD Portraits 整合 (HDP)".into(),
                    source_kind: "hdp_aggregate".into(),
                    source_unique_id: None,
                    suite_key: last_with_img.map(|(s, _)| s.suite_key.clone()),
                    rel_path: None,
                    requires_portraiture_plus: false,
                    notes: vec![format!("数据来源：{}", provider_names.join("、"))],
                    variants: vec![HdLookVariant {
                        season: None,
                        location: None,
                        extra_tokens: Vec::new(),
                        is_animated: false,
                        requires_portraiture_plus: false,
                        label: "HDP 动态元数据".into(),
                    }],
                    thumbnail: thumb,
                });
        }
    }

    if include_sideload {
        let mut ignore_warn = |_: &str, _: String, _: String| {};
        for &(suite, comp) in enabled_comps {
            let is_cp = comp.dependencies.iter().any(|d| {
                d.is_content_pack_for
                    && d.unique_id
                        .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
            });
            let has_hdp_dep = comp.dependencies.iter().any(|d| {
                !d.is_content_pack_for
                    && d.unique_id
                        .eq_ignore_ascii_case("tlitookilakin.HDPortraits")
            });
            if !is_cp || !has_hdp_dep {
                continue;
            }
            let Ok(comp_dir) = checked_existing(mods_root, &comp.rel_path) else {
                continue;
            };
            let display = if !comp.name.trim().is_empty() {
                comp.name.trim().to_owned()
            } else {
                suite.display_name.clone()
            };
            scan_folder_images_into_options(
                mods_root,
                &comp_dir,
                &comp.rel_path,
                true,
                &comp.unique_id,
                &display,
                "hdp_sideload",
                Some(comp.unique_id.as_str()),
                Some(suite.suite_key.as_str()),
                portraiture_plus_enabled,
                known_npcs,
                has_cache_dir,
                resolve_xnb,
                options_by_npc,
                previews_by_npc,
                &mut ignore_warn,
            );
        }
    }
}

fn try_load_sample_image(comp_dir: &Path, raw_from: &str) -> Option<ScannedHdImage> {
    let first = raw_from.split(',').next()?.trim().replace('\\', "/");
    if first.is_empty() || first.contains("{{") {
        return None;
    }
    let fp = checked_existing(comp_dir, &first).ok()?;
    let fname = fp.file_name()?.to_str()?.to_owned();
    let ext = staging::ext(&fp);
    if !matches!(ext.as_str(), "png" | "xnb") {
        return None;
    }
    let is_xnb = ext == "xnb";
    let (w, h) = read_hd_image_dims(&fp, is_xnb)?;
    Some(ScannedHdImage {
        file_path: fp,
        file_name: fname,
        is_xnb,
        width: w,
        height: h,
        is_base_unconditional: true,
        variant: parse_hd_suffix_variant("", false),
    })
}

fn build_hd_thumbnail_and_preview<F>(
    mods_root: &Path,
    rep: &ScannedHdImage,
    display_name: &str,
    suite_key: Option<&str>,
    has_cache_dir: bool,
    resolve_xnb: &mut F,
) -> (Option<HdThumbnailSource>, Option<NpcAvatarRef>)
where
    F: FnMut(&Path) -> Option<(PathBuf, u32, u32)>,
{
    let orig_rel = rep
        .file_path
        .strip_prefix(mods_root)
        .ok()
        .map(|r| txt(r).replace('\\', "/"));

    let (kind, target_file, w, h) = if rep.is_xnb {
        if let Some((cached_p, cw, ch)) = resolve_xnb(&rep.file_path) {
            let k = if has_cache_dir {
                "cache_png"
            } else {
                "mod_asset"
            };
            (k.to_owned(), cached_p, cw, ch)
        } else {
            (
                "mod_asset".to_owned(),
                rep.file_path.clone(),
                rep.width,
                rep.height,
            )
        }
    } else {
        (
            "mod_asset".to_owned(),
            rep.file_path.clone(),
            rep.width,
            rep.height,
        )
    };

    let tile_size = (w / 2).max(64);
    let abs_file = txt(&target_file).replace('\\', "/");

    let thumb = Some(HdThumbnailSource {
        kind,
        file: abs_file,
        suite_key: suite_key.map(str::to_owned),
        asset_id: orig_rel.clone(),
        width: w,
        height: h,
        tile_size,
    });

    let preview = orig_rel.map(|asset_id| NpcAvatarRef {
        source: "mod".into(),
        suite_key: suite_key.map(str::to_owned),
        suite_name: Some(display_name.to_owned()),
        asset_id: Some(asset_id),
        data_url: None,
        width: w,
        height: h,
        is_portrait_sheet: w >= 128 && h >= 64,
        is_pixel_art: w > 0 && w <= 512 && h <= 1024,
    });

    (thumb, preview)
}

// ─────────────────────── 离线镜像至 Portraiture/config.json（原子写 + 可撤销事务） ───────────────────────

// 只把确实不存在的文件视为新文件，避免把占用或权限错误误判为可以覆盖。
pub(super) fn read_optional(path: &Path) -> AppResult<Option<Vec<u8>>> {
    match fs::read(long_path(path)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

// 将多文件写入按相反顺序回退；外部程序期间修改过的内容不能覆盖。
pub(super) fn write_then<T>(
    path: &Path,
    before: Option<&[u8]>,
    after: Option<&[u8]>,
    next: impl FnOnce() -> AppResult<T>,
) -> AppResult<T> {
    let Some(bytes) = after else { return next() };
    if read_optional(path)?.as_deref() != before {
        return Err(AppError::invalid(format!(
            "{} 已被其他程序修改，请刷新后再试",
            txt(path)
        )));
    }
    visual::atomic(path, bytes)?;
    next().map_err(|original| {
        let restored = read_optional(path).and_then(|current| {
            if current.as_deref() != Some(bytes) {
                return Err(AppError::invalid("文件已被其他程序修改"));
            }
            match before {
                Some(old) => visual::atomic(path, old),
                None => fs::remove_file(long_path(path)).map_err(Into::into),
            }
        });
        match restored {
            Ok(()) => original,
            Err(error) => AppError::with_details(
                "IO_ERROR",
                format!("外观同步失败，未能恢复 {}，请保留备份并检查文件", txt(path)),
                json!({"original":original,"restore":error}),
            ),
        }
    })
}

/// 离线同步事务记录模式
pub enum OfflineMirrorTxMode<'a> {
    /// 由玩家显式换装命令（`set_npc_look_choice` / `apply_npc_look_set_to_all` / `reset_npc_look_choices`）触发：
    /// 若 `Portraiture/config.json` 发生修改，单独创建一条可从「后悔药」一键撤销的事务记录。
    StandaloneJob { prev_choices_bytes: Option<Vec<u8>> },
    /// 由外层已有事务（或自动扫描清理）触发：若传入 `attach_job_id` 则将文件备份并入该事务的 `Undo.i18n_files`。
    AttachOrSilent {
        attach_job_id: Option<&'a str>,
        prev_choices_bytes: Option<Vec<u8>>,
    },
}

impl Engine {
    /// 游戏未运行时，把 `choices.json` 中的托管 `hd` 选择离线增量镜像到 `Mods/<Portraiture>/config.json` 的 `presets.Presets`：
    /// - 只增改或清理管家托管的记录（通过 `managed_hd_presets.json` 追踪），100% 保留玩家按 O 键手设的其他角色 preset；
    /// - 采用 `visual::atomic` 原子写盘；
    /// - 在可撤销事务中保存变更前快照，支持 `rollback_job` 一键恢复。
    pub(crate) fn mirror_hd_choices_to_portraiture_offline(
        &mut self,
        builtin_dir: &Path,
        choices: &ChoicesFile,
        looks: Option<&LooksFile>,
        tx_mode: OfflineMirrorTxMode<'_>,
    ) -> AppResult<Option<String>> {
        // 游戏运行中交由内置模组每 2 秒热轮询反射调用 setPreset，避免与游戏进程并发抢写 config.json
        if (self.game_running)() {
            return Ok(None);
        }

        let suites = self.lib()?.suites.clone();
        let mods_root = self.mods().to_owned();
        let fw = detect_framework_state(&mods_root, &suites);
        let Some(port_rel) = fw.portraiture_rel_path else {
            return Ok(None);
        };
        let Ok(port_dir) = checked_existing(&mods_root, &port_rel) else {
            return Ok(None);
        };
        let port_cfg_path = checked(&port_dir, "config.json")?;
        let Some(old_cfg_bytes) = read_optional(&port_cfg_path)? else {
            return Ok(None);
        };
        let mut cfg_val = jsonc::parse(old_cfg_bytes.clone())?;
        if !cfg_val.is_object() {
            return Err(AppError::invalid(
                "Portraiture 配置格式无法识别，已保留原配置",
            ));
        }

        let managed_path = checked(builtin_dir, MANAGED_HD_PRESETS_FILE)?;
        let old_managed_bytes = read_optional(&managed_path)?;
        let old_managed: ManagedHdPresetsDoc = old_managed_bytes
            .as_deref()
            .and_then(|b| serde_json::from_slice(b).ok())
            .unwrap_or_else(|| ManagedHdPresetsDoc {
                version: 1,
                presets: BTreeMap::new(),
            });

        // 计算期望的托管字典：canonical_npc_name -> runtime_folder
        let mut desired_managed: BTreeMap<String, String> = BTreeMap::new();
        for (npc_key, ch) in &choices.npcs {
            let Some(raw_hd) = ch.hd.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let target_folder = if raw_hd.eq_ignore_ascii_case("vanilla") {
                "Vanilla".to_owned()
            } else if let Some(lf) = looks {
                lf.npcs
                    .get(npc_key)
                    .and_then(|e| {
                        e.hd.options
                            .iter()
                            .find(|o| o.id.eq_ignore_ascii_case(raw_hd))
                            .map(|o| o.folder.clone())
                    })
                    .unwrap_or_else(|| raw_hd.to_owned())
            } else {
                raw_hd.to_owned()
            };
            desired_managed.insert(npc_key.clone(), target_folder);
        }

        // 读取并原地增量更新 cfg_val["presets"]["Presets"]
        let cfg_obj = cfg_val.as_object_mut().ok_or_else(invalid)?;
        let presets_key = cfg_obj
            .keys()
            .find(|k| k.eq_ignore_ascii_case("presets"))
            .cloned()
            .unwrap_or_else(|| "presets".into());
        if cfg_obj.get(&presets_key).is_none_or(Value::is_null) {
            cfg_obj.insert(presets_key.clone(), json!({ "Presets": [] }));
        }
        let presets_wrapper = cfg_obj
            .get_mut(&presets_key)
            .and_then(Value::as_object_mut)
            .ok_or_else(invalid)?;
        let list_key = presets_wrapper
            .keys()
            .find(|k| k.eq_ignore_ascii_case("Presets"))
            .cloned()
            .unwrap_or_else(|| "Presets".into());
        if presets_wrapper.get(&list_key).is_none_or(Value::is_null) {
            presets_wrapper.insert(list_key.clone(), json!([]));
        }
        let arr = presets_wrapper
            .get_mut(&list_key)
            .and_then(Value::as_array_mut)
            .ok_or_else(invalid)?;

        let mut cfg_presets_mutated = false;

        // 1. 清理此前由管家托管、如今已取消（hd == None）且未被玩家在游戏内改成别的值的条目
        for (old_npc, old_folder) in &old_managed.presets {
            let still_managed = desired_managed
                .keys()
                .any(|k| k.eq_ignore_ascii_case(old_npc));
            if still_managed {
                continue;
            }
            let before_len = arr.len();
            arr.retain(|item| {
                let ch_name = scanner::field(item, "Character").as_str().unwrap_or("");
                let p_folder = scanner::field(item, "Portraits").as_str().unwrap_or("");
                !(ch_name.eq_ignore_ascii_case(old_npc) && p_folder == old_folder)
            });
            if arr.len() != before_len {
                cfg_presets_mutated = true;
            }
        }

        // 2. 增改当前托管的所有条目（其他未托管角色的条目顺序与内容原样不动）
        for (npc_name, target_folder) in &desired_managed {
            let mut found = false;
            for item in arr.iter_mut() {
                let ch_name = scanner::field(item, "Character")
                    .as_str()
                    .unwrap_or("")
                    .to_owned();
                if ch_name.eq_ignore_ascii_case(npc_name) {
                    found = true;
                    let cur_folder = scanner::field(item, "Portraits").as_str().unwrap_or("");
                    if cur_folder != target_folder {
                        if let Some(obj) = item.as_object_mut() {
                            let p_key = obj
                                .keys()
                                .find(|k| k.eq_ignore_ascii_case("Portraits"))
                                .cloned()
                                .unwrap_or_else(|| "Portraits".into());
                            obj.insert(p_key, Value::String(target_folder.clone()));
                            cfg_presets_mutated = true;
                        }
                    }
                    break;
                }
            }
            if !found {
                arr.push(json!({
                    "Character": npc_name,
                    "Portraits": target_folder,
                }));
                cfg_presets_mutated = true;
            }
        }

        let new_managed_doc = ManagedHdPresetsDoc {
            version: 1,
            presets: desired_managed,
        };
        let managed_changed = new_managed_doc.presets != old_managed.presets;

        if !cfg_presets_mutated && !managed_changed {
            return Ok(None);
        }

        let start = Instant::now();
        let new_cfg_bytes = serde_json::to_vec_pretty(&cfg_val)?;
        let new_managed_bytes = serde_json::to_vec_pretty(&new_managed_doc)?;

        let commit = || -> AppResult<Option<String>> {
            if !cfg_presets_mutated {
                return Ok(None);
            }

            let choices_path = checked(builtin_dir, "choices.json")?;
            let cur_choices_str = read_optional(&choices_path)?
                .map(String::from_utf8)
                .transpose()
                .map_err(|_| invalid())?;

            match tx_mode {
                OfflineMirrorTxMode::StandaloneJob { prev_choices_bytes } => {
                    let job = id();
                    let undo_files = self.save_portraiture_mirror_backups(
                        &job,
                        &mods_root,
                        &port_cfg_path,
                        &old_cfg_bytes,
                        &new_cfg_bytes,
                        &managed_path,
                        old_managed_bytes.as_deref(),
                        &new_managed_bytes,
                        &choices_path,
                        prev_choices_bytes.as_deref(),
                        cur_choices_str.as_deref(),
                    )?;
                    let u = ops::Undo {
                        install_root: Some(mods_root),
                        i18n_files: undo_files,
                        ..Default::default()
                    };
                    self.db.transaction(|| {
                        self.record(&job, "save_portraiture_config", 1, start, Some(&u))
                    })?;
                    Ok(Some(job))
                }
                OfflineMirrorTxMode::AttachOrSilent {
                    attach_job_id: Some(existing_job),
                    prev_choices_bytes,
                } => {
                    if let Some(mut u) = self.db.get::<ops::Undo>("undo", existing_job)? {
                        let undo_files = self.save_portraiture_mirror_backups(
                            existing_job,
                            &mods_root,
                            &port_cfg_path,
                            &old_cfg_bytes,
                            &new_cfg_bytes,
                            &managed_path,
                            old_managed_bytes.as_deref(),
                            &new_managed_bytes,
                            &choices_path,
                            prev_choices_bytes.as_deref(),
                            cur_choices_str.as_deref(),
                        )?;
                        u.i18n_files.extend(undo_files);
                        self.db.put("undo", existing_job, &u)?;
                    }
                    Ok(Some(existing_job.to_owned()))
                }
                OfflineMirrorTxMode::AttachOrSilent {
                    attach_job_id: None,
                    ..
                } => Ok(None),
            }
        };
        write_then(
            &port_cfg_path,
            Some(&old_cfg_bytes),
            cfg_presets_mutated.then_some(&new_cfg_bytes),
            || {
                write_then(
                    &managed_path,
                    old_managed_bytes.as_deref(),
                    managed_changed.then_some(&new_managed_bytes),
                    commit,
                )
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn save_portraiture_mirror_backups(
        &self,
        job: &str,
        mods_root: &Path,
        port_cfg_path: &Path,
        old_cfg_bytes: &[u8],
        new_cfg_bytes: &[u8],
        managed_path: &Path,
        old_managed_bytes: Option<&[u8]>,
        new_managed_bytes: &[u8],
        choices_path: &Path,
        old_choices_bytes: Option<&[u8]>,
        new_choices_str: Option<&str>,
    ) -> AppResult<Vec<ops::I18nFileUndo>> {
        let dir = checked(&self.root, &format!("backups/{job}/i18n"))?;
        fs::create_dir_all(&dir)?;
        let mut out = Vec::new();

        // 1. Portraiture/config.json 备份
        let cfg_rel = txt(port_cfg_path
            .strip_prefix(mods_root)
            .map_err(|_| unsafe_path())?)
        .replace('\\', "/");
        let cfg_bak = dir.join("portraiture_config.json");
        fs::write(&cfg_bak, old_cfg_bytes)?;
        out.push(ops::I18nFileUndo {
            rel: cfg_rel,
            backup: Some(
                txt(cfg_bak
                    .strip_prefix(&self.root)
                    .map_err(|_| unsafe_path())?)
                .replace('\\', "/"),
            ),
            written: String::from_utf8_lossy(new_cfg_bytes).into_owned(),
        });

        // 2. managed_hd_presets.json 备份
        let managed_rel = txt(managed_path
            .strip_prefix(mods_root)
            .map_err(|_| unsafe_path())?)
        .replace('\\', "/");
        let managed_bak_rel = if let Some(old_m) = old_managed_bytes {
            let mb = dir.join("managed_hd_presets.json");
            fs::write(&mb, old_m)?;
            Some(txt(mb.strip_prefix(&self.root).map_err(|_| unsafe_path())?).replace('\\', "/"))
        } else {
            None
        };
        out.push(ops::I18nFileUndo {
            rel: managed_rel,
            backup: managed_bak_rel,
            written: String::from_utf8_lossy(new_managed_bytes).into_owned(),
        });

        // 3. choices.json 备份（使撤销事务后 choices.json 与 Portraiture/config.json 保持一致）
        let choices_rel = txt(choices_path
            .strip_prefix(mods_root)
            .map_err(|_| unsafe_path())?)
        .replace('\\', "/");
        if let Some(written_choices) = new_choices_str {
            let choices_bak_rel = if let Some(old_c) = old_choices_bytes {
                let cb = dir.join("npc_look_choices.json");
                fs::write(&cb, old_c)?;
                Some(
                    txt(cb.strip_prefix(&self.root).map_err(|_| unsafe_path())?).replace('\\', "/"),
                )
            } else {
                None
            };
            out.push(ops::I18nFileUndo {
                rel: choices_rel,
                backup: choices_bak_rel,
                written: written_choices.to_owned(),
            });
        }

        Ok(out)
    }
}

// ─────────────────────── 暂存区无清单「Portraiture 立绘包」识别、规范化与安装辅助 ───────────────────────

/// 单个归档候选立绘图片的分析结果
#[derive(Clone)]
struct StagedCandidateImg {
    rel_path: String,
    parent_rel: String,
    orig_filename: String,
    normalized_filename: String,
    rename_reason: Option<String>,
    canonical_npc: String,
    width: u32,
    is_portrait_grid: bool,
}

/// 将散图包中的文件名规范化为兼容原版 Portraiture 与 PortraiturePlus 的安全文件名：
/// 1) 扩展名统一小写 `.png` / `.xnb`；
/// 2) 角色名前缀修正为精确内部名大小写；
/// 3) 连字符 `-` 分隔符修正为下划线 `_`；
/// 4) 单段季节后缀统一归一化为全小写（如 `Abigail_Winter.png` -> `Abigail_winter.png`），同时兼容原版与 Plus 并预防同名大小写冲突。
pub fn normalize_staged_image_name(
    orig_filename: &str,
    known_npcs: &KnownNpcIndex,
) -> Option<(String, String, Option<String>)> {
    let (raw_stem, raw_ext) = orig_filename.rsplit_once('.')?;
    let ext_lower = raw_ext.to_ascii_lowercase();
    if !matches!(ext_lower.as_str(), "png" | "xnb") {
        return None;
    }

    // 剥离 _anim_（不区分大小写识别 _anim_ 并规范为小写 _anim_）
    let stem_lower = raw_stem.to_ascii_lowercase();
    let (key_stem, anim_suffix) = if let Some(pos) = stem_lower.find("_anim_") {
        let rest = &raw_stem[pos + "_anim_".len()..];
        (&raw_stem[..pos], Some(format!("_anim_{rest}")))
    } else {
        (raw_stem, None)
    };

    // 在已知角色表中匹配前缀（优先精确匹配，其次忽略大小写匹配）
    let mut hit: Option<(String, &str)> = None;
    for (exact_prefix, npc_lower) in &known_npcs.exact_prefixes_desc {
        if key_stem == exact_prefix {
            let std_id = known_npcs
                .npc_meta_by_lower
                .get(npc_lower)
                .map(|(id, _)| id.clone())
                .unwrap_or_else(|| exact_prefix.clone());
            hit = Some((std_id, ""));
            break;
        }
        if key_stem.len() > exact_prefix.len()
            && key_stem.starts_with(exact_prefix.as_str())
            && matches!(key_stem.as_bytes()[exact_prefix.len()], b'_' | b'-')
        {
            let std_id = known_npcs
                .npc_meta_by_lower
                .get(npc_lower)
                .map(|(id, _)| id.clone())
                .unwrap_or_else(|| exact_prefix.clone());
            hit = Some((std_id, &key_stem[exact_prefix.len() + 1..]));
            break;
        }
    }

    if hit.is_none() {
        let key_low = key_stem.to_ascii_lowercase();
        for (exact_prefix, npc_lower) in &known_npcs.exact_prefixes_desc {
            let p_low = exact_prefix.to_ascii_lowercase();
            if key_low == p_low {
                let std_id = known_npcs
                    .npc_meta_by_lower
                    .get(npc_lower)
                    .map(|(id, _)| id.clone())
                    .unwrap_or_else(|| exact_prefix.clone());
                hit = Some((std_id, ""));
                break;
            }
            if key_low.len() > p_low.len()
                && key_low.starts_with(p_low.as_str())
                && matches!(key_low.as_bytes()[p_low.len()], b'_' | b'-')
            {
                let std_id = known_npcs
                    .npc_meta_by_lower
                    .get(npc_lower)
                    .map(|(id, _)| id.clone())
                    .unwrap_or_else(|| exact_prefix.clone());
                hit = Some((std_id, &key_stem[p_low.len() + 1..]));
                break;
            }
        }
    }

    let (canonical_npc, raw_suffix) = hit?;
    // 拒绝明显的事件道具贴图（如 abigailDrum / WizardSpellBook，它们没有 `_` 分隔符已被排除，若有 `_` 再兜底检查）
    if is_non_npc_asset(&format!("Portraits/{canonical_npc}_{raw_suffix}"))
        && !raw_suffix.is_empty()
    {
        return None;
    }

    let normalized_suffix = normalize_outfit_suffix(raw_suffix);
    let anim_part = anim_suffix.unwrap_or_default();
    let new_filename = if normalized_suffix.is_empty() {
        format!("{canonical_npc}{anim_part}.{ext_lower}")
    } else {
        format!("{canonical_npc}_{normalized_suffix}{anim_part}.{ext_lower}")
    };

    let reason = if new_filename != orig_filename {
        let mut reasons = Vec::new();
        if raw_ext != ext_lower {
            reasons.push("扩展名转为小写");
        }
        if !raw_stem.starts_with(&canonical_npc) {
            reasons.push("修正角色内部名大小写");
        }
        if reasons.is_empty() {
            reasons.push("季节与分隔符规范化为小写下划线格式");
        }
        Some(reasons.join("、"))
    } else {
        None
    };

    Some((canonical_npc, new_filename, reason))
}

fn normalize_outfit_suffix(raw_suffix: &str) -> String {
    let trimmed = raw_suffix.trim_matches(['_', '-']);
    if trimmed.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = trimmed
        .split(['_', '-'])
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() == 1
        && matches!(
            parts[0].to_ascii_lowercase().as_str(),
            "spring" | "summer" | "fall" | "winter"
        )
    {
        return parts[0].to_ascii_lowercase();
    }
    // 多段后缀中也将纯季节段与常见地点段规范化，消除同一目录下大小写变体不一致
    parts
        .into_iter()
        .map(|seg| {
            let low = seg.to_ascii_lowercase();
            if matches!(low.as_str(), "spring" | "summer" | "fall" | "winter") {
                low
            } else {
                seg.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("_")
}

/// 从压缩包文件名或子目录名清洗出一个安全合法的单层 Portraiture 目标文件夹名
pub fn sanitize_portraiture_folder_name(raw: &str, fallback: &str) -> String {
    let mut s = raw.trim().to_owned();
    // 剥离常见压缩包扩展名
    for ext in [".zip", ".7z", ".rar", ".tar.gz"] {
        if s.len() > ext.len() && s[s.len() - ext.len()..].eq_ignore_ascii_case(ext) {
            s.truncate(s.len() - ext.len());
            break;
        }
    }
    // 剥离 Nexus 下载包常见的 `-<modId>-<ver>-<timestamp>` 尾号
    if let Some(m) = re!(r"-\d{2,7}(?:-[A-Za-z0-9._]+){2,}$").find(&s) {
        if m.start() > 0 {
            s.truncate(m.start());
        }
    }
    // 剥离末尾版本号（如 ` v1.2.0`、`_1.0`）
    if let Some(m) = re!(r"(?i)[\s_-]+v?\d+\.\d+(?:\.\d+)*$").find(&s) {
        if m.start() > 0 {
            s.truncate(m.start());
        }
    }

    // 替换非法路径字符，清理尾随点与空格（Q5）
    let mut cleaned: String = s
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '?' | '*' | '"' | '|' | '<' | '>') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    cleaned = cleaned
        .trim()
        .trim_end_matches(['.', ' '])
        .trim()
        .to_owned();

    if cleaned.is_empty()
        || matches!(
            cleaned.to_ascii_lowercase().as_str(),
            "vanilla" | "hdp" | "none"
        )
        || leaf(&cleaned).is_err()
    {
        cleaned = format!("{fallback}_Portraits");
    }
    cleaned
}

/// 分析已解压的无 `manifest.json` 归档目录，判断是否属于 Portraiture 散图立绘包并生成确认计划
pub fn analyze_staged_portraiture_pack(
    archive_filename: &str,
    extracted_dir: &Path,
    all_files: &[PathBuf],
    mods_root: &Path,
    suites: &[ModSuite],
    known_npcs: &KnownNpcIndex,
) -> Option<StagingPortraiturePack> {
    if all_files.is_empty() {
        return None;
    }

    // 1. 硬性前置条件：不得包含 manifest.json、content.json 或任何二进制代码文件（.dll/.exe）
    for fp in all_files {
        let Some(name) = fp.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("manifest.json") || name.eq_ignore_ascii_case("content.json") {
            return None;
        }
        if matches!(
            staging::ext(fp).as_str(),
            "dll" | "exe" | "pdb" | "so" | "dylib"
        ) {
            return None;
        }
    }

    let mut has_content_replace_dir = false;
    let mut has_portraiture_dir_hint = false;
    let mut mentions_portraiture = archive_filename
        .to_ascii_lowercase()
        .contains("portraiture");

    let mut total_candidate_images = 0usize;
    let mut matched_images: Vec<StagedCandidateImg> = Vec::new();
    let mut ignored_by_parent: HashMap<String, u64> = HashMap::new();

    for fp in all_files {
        let Ok(rel_p) = fp.strip_prefix(extracted_dir) else {
            continue;
        };
        let rel = txt(rel_p).replace('\\', "/");
        if rel.starts_with("__MACOSX/") {
            continue;
        }
        let Some(fname) = fp.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if matches!(
            fname.to_ascii_lowercase().as_str(),
            ".ds_store" | "thumbs.db" | "desktop.ini"
        ) {
            continue;
        }

        let parent_rel = rel_p
            .parent()
            .map(|p| txt(p).replace('\\', "/"))
            .unwrap_or_default();

        for seg in parent_rel.split('/').filter(|s| !s.is_empty()) {
            let seg_l = seg.to_ascii_lowercase();
            if matches!(
                seg_l.as_str(),
                "characters"
                    | "maps"
                    | "tilesheets"
                    | "loosesprites"
                    | "terrainfeatures"
                    | "buildings"
                    | "animals"
                    | "minigames"
                    | "data"
                    | "fonts"
            ) {
                has_content_replace_dir = true;
            }
            if matches!(seg_l.as_str(), "portraiture" | "portraits") {
                has_portraiture_dir_hint = true;
            }
        }

        let ext_l = staging::ext(fp);
        if matches!(ext_l.as_str(), "txt" | "md") && !mentions_portraiture {
            if let Ok(meta) = fp.metadata() {
                if meta.len() <= 64 * 1024 {
                    let mut buf = String::new();
                    if fs::File::open(fp)
                        .and_then(|mut f| f.read_to_string(&mut buf))
                        .is_ok()
                        && buf.to_ascii_lowercase().contains("portraiture")
                    {
                        mentions_portraiture = true;
                    }
                }
            }
            *ignored_by_parent.entry(parent_rel).or_insert(0) += 1;
            continue;
        }

        if !matches!(ext_l.as_str(), "png" | "xnb" | "jpg" | "jpeg" | "webp") {
            *ignored_by_parent.entry(parent_rel).or_insert(0) += 1;
            continue;
        }

        let stem = fp.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if is_excluded_decor_stem(stem) {
            *ignored_by_parent.entry(parent_rel).or_insert(0) += 1;
            continue;
        }

        total_candidate_images += 1;
        if !matches!(ext_l.as_str(), "png" | "xnb") {
            *ignored_by_parent.entry(parent_rel).or_insert(0) += 1;
            continue;
        }

        let is_xnb = ext_l == "xnb";
        let Some((w, h)) = read_hd_image_dims(fp, is_xnb) else {
            *ignored_by_parent.entry(parent_rel).or_insert(0) += 1;
            continue;
        };

        // 排除宽度 < 128 的小图（如 64x128 标准行走图）
        if w < 128 {
            *ignored_by_parent.entry(parent_rel).or_insert(0) += 1;
            continue;
        }

        let Some((canonical_npc, normalized_filename, rename_reason)) =
            normalize_staged_image_name(fname, known_npcs)
        else {
            *ignored_by_parent.entry(parent_rel).or_insert(0) += 1;
            continue;
        };

        let half_w = w / 2;
        let is_portrait_grid =
            w >= 128 && w % 2 == 0 && half_w > 0 && h >= half_w && h % half_w == 0;

        matched_images.push(StagedCandidateImg {
            rel_path: rel,
            parent_rel,
            orig_filename: fname.to_owned(),
            normalized_filename,
            rename_reason,
            canonical_npc,
            width: w,
            is_portrait_grid,
        });
    }

    if total_candidate_images == 0 || matched_images.is_empty() {
        return None;
    }

    // 2. 核心必要条件：NPC 内部名匹配覆盖率 >= 60%
    let coverage = matched_images.len() as f64 / total_candidate_images as f64;
    if coverage < 0.60 {
        return None;
    }

    // 3. 特征综合打分
    let mut score: i32 = 0;
    let mut reasons = Vec::new();
    let mut warnings = Vec::new();

    if coverage >= 0.85 {
        score += 45;
    } else {
        score += 35;
    }
    reasons.push(format!(
        "图片文件名匹配已知角色内部名覆盖率 {:.0}%（{}/{} 张）",
        coverage * 100.0,
        matched_images.len(),
        total_candidate_images
    ));

    let grid_ok_count = matched_images.iter().filter(|i| i.is_portrait_grid).count();
    if grid_ok_count * 5 >= matched_images.len() * 4 {
        score += 20;
        reasons.push("贴图尺寸符合星露谷立绘 2 列正方形网格规范".into());
    } else if grid_ok_count * 2 < matched_images.len() {
        score -= 30;
        warnings.push("部分贴图宽高比不符合标准 2 列立绘网格，请核对是否为立绘包".into());
    }

    let max_width = matched_images.iter().map(|i| i.width).max().unwrap_or(128);
    let max_tile = (max_width / 2).max(64);
    if max_width > 128 {
        score += 20;
        reasons.push(format!(
            "检测到高分辨率立绘贴图（最大单格 {max_tile}×{max_tile} 像素）"
        ));
    } else {
        warnings.push(
            "贴图为 128px 标准分辨率（单格 64×64），请确认该包适用于 Portraiture 而非老式 Content 直替包"
                .into(),
        );
    }

    if has_content_replace_dir {
        score -= 60;
    } else if has_portraiture_dir_hint {
        score += 20;
        reasons.push("压缩包路径包含 Portraiture / Portraits 目录结构".into());
    } else {
        score += 10;
    }

    if mentions_portraiture {
        score += 15;
        reasons.push("压缩包名称或说明文件明确提及 Portraiture".into());
    }

    let confidence_score = score.clamp(0, 100) as u32;
    if confidence_score < 60 {
        return None;
    }

    // 4. 检测本机 Portraiture 本体状态
    let fw = detect_framework_state(mods_root, suites);
    let portraiture_rel_path = fw
        .portraiture_rel_path
        .clone()
        .unwrap_or_else(|| "Portraiture".into());

    if !fw.portraiture_installed {
        warnings.push(
            "本机尚未安装 Portraiture 前置模组，建议先安装 Portraiture，或勾选「未装 Portraiture 仍直接放入」"
                .into(),
        );
    } else if !fw.portraiture_enabled {
        warnings
            .push("Portraiture 当前处于停用状态，安装后需启用 Portraiture 才能在游戏中生效".into());
    }

    // 5. 按来源父目录分组构建单文件夹或并列多文件夹安装计划
    let mut by_dir: BTreeMap<String, Vec<StagedCandidateImg>> = BTreeMap::new();
    for img in matched_images {
        by_dir.entry(img.parent_rel.clone()).or_default().push(img);
    }

    let archive_base = sanitize_portraiture_folder_name(archive_filename, "PortraiturePack");
    let is_single_group = by_dir.len() == 1;
    let mut used_target_names: HashSet<String> = HashSet::new();
    let mut folders = Vec::new();
    let mut dup_case_examples: Vec<String> = Vec::new();

    for (idx, (parent_rel, mut group_imgs)) in by_dir.into_iter().enumerate() {
        group_imgs.sort_by(|a, b| {
            let a_exact = a.orig_filename == a.normalized_filename;
            let b_exact = b.orig_filename == b.normalized_filename;
            (!a_exact, &a.rel_path).cmp(&(!b_exact, &b.rel_path))
        });

        let raw_leaf = parent_rel.rsplit('/').next().unwrap_or("").trim();
        let is_generic_dir = raw_leaf.is_empty()
            || matches!(
                raw_leaf.to_ascii_lowercase().as_str(),
                "portraits" | "portrait" | "portraiture" | "assets" | "images" | "files" | "mods"
            );

        let base_target = if is_generic_dir {
            archive_base.clone()
        } else {
            sanitize_portraiture_folder_name(raw_leaf, &archive_base)
        };

        let mut target_folder = base_target.clone();
        let mut suffix_n = 2usize;
        while !used_target_names.insert(target_folder.to_ascii_lowercase()) {
            target_folder = format!("{base_target}_{suffix_n}");
            suffix_n += 1;
        }

        let mut seen_norm_lower: HashMap<String, String> = HashMap::new();
        let mut valid_image_count = 0u64;
        let mut matched_npc_set: BTreeSet<String> = BTreeSet::new();
        let mut planned_renames = Vec::new();
        let mut ignored_count = ignored_by_parent.get(&parent_rel).copied().unwrap_or(0);
        let mut sample_tile: Option<u32> = None;

        for img in group_imgs {
            let norm_stem_low = img
                .normalized_filename
                .rsplit_once('.')
                .map(|(s, _)| s)
                .unwrap_or(&img.normalized_filename)
                .to_ascii_lowercase();
            if let Some(first_rel) = seen_norm_lower.get(&norm_stem_low) {
                ignored_count += 1;
                if dup_case_examples.len() < 3 {
                    dup_case_examples.push(format!("{} 与 {}", first_rel, img.rel_path));
                }
                continue;
            }
            seen_norm_lower.insert(norm_stem_low, img.rel_path.clone());
            valid_image_count += 1;
            matched_npc_set.insert(img.canonical_npc.clone());
            let tile = (img.width / 2).max(64);
            sample_tile = Some(sample_tile.map_or(tile, |cur| cur.max(tile)));

            if let Some(reason) = img.rename_reason {
                planned_renames.push(PortraitureRenamePreview {
                    from_rel_path: img.rel_path,
                    to_filename: img.normalized_filename,
                    reason,
                });
            }
        }

        if valid_image_count == 0 {
            continue;
        }

        let target_rel_in_mods = format!("{portraiture_rel_path}/Portraits/{target_folder}");
        let already_exists =
            checked_existing(mods_root, &target_rel_in_mods).is_ok_and(|p| long_path(&p).exists());

        folders.push(PortraitureSubFolderPlan {
            sub_id: if is_single_group {
                "default".into()
            } else {
                format!("sub_{idx}")
            },
            source_subdir: parent_rel,
            target_folder,
            selected: true,
            already_exists,
            valid_image_count,
            matched_npcs: matched_npc_set.into_iter().collect(),
            sample_tile_size: sample_tile,
            planned_renames,
            ignored_file_count: ignored_count,
        });
    }

    if folders.is_empty() {
        return None;
    }

    if !dup_case_examples.is_empty() {
        warnings.push(format!(
            "发现同名不同大小写贴图（{}），安装时将自动合并去重以避免 PortraiturePlus 抛出重复键异常",
            dup_case_examples.join("；")
        ));
    }

    Some(StagingPortraiturePack {
        confidence_score,
        reasons,
        warnings,
        portraiture_installed: fw.portraiture_installed,
        portraiture_enabled: fw.portraiture_enabled,
        portraiture_rel_path,
        confirmed: false,
        allow_without_portraiture: false,
        folders,
    })
}

/// 将暂存区确认后的单个 `PortraitureSubFolderPlan` 中的有效立绘拷贝到组装目录 `dst_dir`：
/// 自动应用文件名大小写规范化、同名冲突去重，并跳过说明文档和预览杂图。
pub fn copy_normalized_portraiture_subfolder(
    source_dir: &Path,
    dst_dir: &Path,
    known_npcs: &KnownNpcIndex,
) -> AppResult<u64> {
    fs::create_dir_all(long_path(dst_dir))?;

    let mut entries: Vec<PathBuf> = Vec::new();
    for e in fs::read_dir(long_path(source_dir))? {
        let e = e?;
        let p = e.path();
        let meta = p.symlink_metadata()?;
        if link(&meta) || !meta.is_file() {
            continue;
        }
        entries.push(p);
    }
    entries.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    let mut candidates: Vec<(PathBuf, String, String)> = Vec::new();
    for fp in entries {
        let Some(fname) = fp.file_name().and_then(|s| s.to_str()).map(str::to_owned) else {
            continue;
        };
        let ext_l = staging::ext(&fp);
        if !matches!(ext_l.as_str(), "png" | "xnb") {
            continue;
        }
        let stem = fp.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if is_excluded_decor_stem(stem) {
            continue;
        }
        let is_xnb = ext_l == "xnb";
        let Some((w, _)) = read_hd_image_dims(&fp, is_xnb) else {
            continue;
        };
        if w < 128 {
            continue;
        }
        let Some((_, norm_name, _)) = normalize_staged_image_name(&fname, known_npcs) else {
            continue;
        };
        candidates.push((fp, fname, norm_name));
    }

    // 原本文件名已规范的排在前面优先保留，与暂存预览阶段完全一致
    candidates.sort_by(|a, b| {
        let a_exact = a.1 == a.2;
        let b_exact = b.1 == b.2;
        (!a_exact, &a.1).cmp(&(!b_exact, &b.1))
    });

    let mut seen_lower = HashSet::new();
    let mut copied = 0u64;
    for (src_fp, _, norm_name) in candidates {
        let stem_low = norm_name
            .rsplit_once('.')
            .map(|(s, _)| s)
            .unwrap_or(&norm_name)
            .to_ascii_lowercase();
        if !seen_lower.insert(stem_low) {
            continue;
        }
        leaf(&norm_name)?;
        let out_fp = dst_dir.join(&norm_name);
        fs::copy(long_path(&src_fp), long_path(&out_fp))?;
        copied += 1;
    }

    if copied == 0 {
        return Err(AppError::invalid(
            "所选立绘文件夹内未找到可安装的有效立绘图片",
        ));
    }

    // 顺手确保 BUILTIN_MOD_DIR_NAME 被引用消除 dead_code 告警
    let _ = BUILTIN_MOD_DIR_NAME;
    Ok(copied)
}
