//! V1.5 F1 存档安全 A：识别「会往存档里加东西」的模组套件，并在停用、卸载、切换方案、切换互斥组预览时生成风险清单。

use super::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
use std::sync::LazyLock;

/// 编译期内嵌的 26 张原版数据表键清单（由 `scripts/export-vanilla-keys.ps1` 从游戏 `Content/Data/*.xnb` 生成）。
static VANILLA_KEYS: LazyLock<HashMap<String, HashSet<String>>> = LazyLock::new(|| {
    let raw: HashMap<String, Vec<String>> =
        serde_json::from_str(include_str!("../resources/vanilla_keys.json"))
            .expect("内置 vanilla_keys.json 格式合法");
    raw.into_iter()
        .map(|(table, keys)| {
            (
                table.to_ascii_lowercase(),
                keys.into_iter().map(|k| k.to_ascii_lowercase()).collect(),
            )
        })
        .collect()
});

/// 供 `save_guard` 复用编译期内嵌原版数据表键清单。
pub(crate) fn vanilla_keys() -> &'static HashMap<String, HashSet<String>> {
    &VANILLA_KEYS
}

pub(crate) const ITEM_TABLES: &[&str] = &[
    "data/objects",
    "data/bigcraftables",
    "data/weapons",
    "data/tools",
    "data/boots",
    "data/hats",
    "data/shirts",
    "data/pants",
    "data/furniture",
    "data/trinkets",
    "data/mannequins",
    "data/fences",
    "data/floorsandpaths",
    "data/additionalwallpaperflooring",
];

pub(crate) const CROP_TABLES: &[&str] = &[
    "data/crops",
    "data/fruittrees",
    "data/wildtrees",
    "data/giantcrops",
];

pub(crate) const JA_ITEM_DIRS: &[(&str, &str)] = &[
    ("Objects", "object.json"),
    ("BigCraftables", "big-craftable.json"),
    ("Hats", "hat.json"),
    ("Weapons", "weapon.json"),
    ("Shirts", "shirt.json"),
    ("Pants", "pants.json"),
    ("Boots", "boots.json"),
    ("Fences", "fence.json"),
];

pub(crate) const JA_CROP_DIRS: &[(&str, &str)] =
    &[("Crops", "crop.json"), ("FruitTrees", "tree.json")];

/// SQLite 持久化的存档新增内容扫描缓存（按与启停无关的内容指纹索引，避免切换模组时重复解析全库 JSON）。
#[derive(Clone, Default, Serialize, Deserialize)]
struct SaveContentCache {
    fingerprint: String,
    by_suite: HashMap<String, Vec<SaveContentEntry>>,
}

/// 纯 C# 模组静态兜底表：针对运行时通过代码动态写入建筑/地点/槽位、无法从 CP JSON 静态看出的高危模组，给出具体大白话后果。
pub(crate) fn csharp_static_fallback(uid_lower: &str) -> Option<SaveContentEntry> {
    match uid_lower {
        "pathoschild.tractormod" => Some(SaveContentEntry {
            category: "buildings".into(),
            label_zh: "建筑".into(),
            count: 1,
            summary_zh: "农场里建好的拖拉机车库和拖拉机工具会消失或报错".into(),
            examples: vec!["拖拉机车库".into(), "拖拉机".into()],
        }),
        "maxmakesmods.deepwoodsmod" | "maxvollmer.deepwoodsmod" => Some(SaveContentEntry {
            category: "locations".into(),
            label_zh: "地点".into(),
            count: 1,
            summary_zh: "深林地图、林中方尖碑建筑和石中剑等物品会消失或报错".into(),
            examples: vec!["深林".into(), "林中方尖碑".into(), "石中剑".into()],
        }),
        "d5a1lamdtd.markettown" | "ha1fheart.markettown" => Some(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: 0,
            summary_zh: "摆好的集市摊位、经营许可证和集镇存档进度会失效或丢失".into(),
            examples: vec!["集市摊位".into(), "经营许可证".into()],
        }),
        "summerfleur.biggercontainers" => Some(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: 0,
            summary_zh: "扩容箱子和冰箱多出来的格子里的东西可能拿不到或丢失".into(),
            examples: Vec::new(),
        }),
        "furyx639.unlimitedstorage" | "imjustmatt.unlimitedstorage" => Some(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: 0,
            summary_zh: "无限容量箱子多出来的页面和格子里的东西可能拿不到".into(),
            examples: Vec::new(),
        }),
        "furyx639.expandedstorage" | "imjustmatt.expandedstorage" => Some(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: 0,
            summary_zh: "自定义扩容箱子以及多出来的格子里的东西可能会消失或拿不到".into(),
            examples: Vec::new(),
        }),
        "bcmpinc.wearmorerings" => Some(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: 0,
            summary_zh: "多出来的戒指栏里戴着的戒指可能会消失或拿不下来".into(),
            examples: Vec::new(),
        }),
        _ => None,
    }
}

/// 递归加载 Content Patcher 组件的 `content.json` 及全部静态 `Include` 子文件（供 F1 与 F4 共用）。
pub(crate) fn load_cp_docs(comp_dir: &Path) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let Ok(root_path) = checked_existing(comp_dir, "content.json") else {
        return out;
    };
    let Ok(meta) = long_path(&root_path).symlink_metadata() else {
        return out;
    };
    if link(&meta) || !meta.is_file() || meta.len() > (8 << 20) {
        return out;
    }
    let Ok(root_doc) = jsonc::read(&root_path) else {
        return out;
    };

    let mut queue = VecDeque::new();
    let mut visited = HashSet::new();
    visited.insert("content.json".to_owned());
    queue.push_back(("content.json".to_owned(), root_doc));

    while let Some((rel_file, doc)) = queue.pop_front() {
        if let Some(changes) = scanner::field(&doc, "Changes").as_array() {
            for ch in changes {
                let Some(act) = scanner::field(ch, "Action").as_str() else {
                    continue;
                };
                if !act.trim().eq_ignore_ascii_case("include") {
                    continue;
                }
                let Some(from) = scanner::field(ch, "FromFile").as_str() else {
                    continue;
                };
                // 先遮蔽动态占位符内部的逗号，避免误拆多候选表达式
                let masked = re!(r"\{\{[^}]*\}\}").replace_all(from, "{{}}");
                for raw in masked.split(',').map(str::trim) {
                    if raw.contains("{{")
                        || raw.contains("}}")
                        || !raw.to_ascii_lowercase().ends_with(".json")
                    {
                        continue;
                    }
                    let norm = raw.replace('\\', "/");
                    let norm = norm.trim_start_matches("./");
                    let key = norm.to_ascii_lowercase();
                    if visited.len() < 512 && visited.insert(key) {
                        if let Ok(p) = checked_existing(comp_dir, norm) {
                            if long_path(&p)
                                .symlink_metadata()
                                .is_ok_and(|m| !link(&m) && m.is_file() && m.len() <= (8 << 20))
                            {
                                if let Ok(sub_doc) = jsonc::read(&p) {
                                    queue.push_back((norm.to_owned(), sub_doc));
                                }
                            }
                        }
                    }
                }
            }
        }
        out.push((rel_file, doc));
    }
    out
}

/// 组件级轻量词典读取器（按需懒加载，用于低成本解析 `{{i18n:...}}` 显示名，中文优先）。
#[derive(Default)]
struct LazyCompI18n {
    loaded: bool,
    zh: HashMap<String, String>,
    default: HashMap<String, String>,
}

impl LazyCompI18n {
    fn ensure_loaded(&mut self, comp_dir: &Path) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let Ok(i18n_dir) = checked_existing(comp_dir, "i18n") else {
            return;
        };
        let Ok(rd) = fs::read_dir(long_path(&i18n_dir)) else {
            return;
        };
        let mut paths: Vec<PathBuf> = rd
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(|n| i18n_dir.join(n)))
            .collect();
        paths.sort();
        for p in paths {
            let Ok(meta) = long_path(&p).symlink_metadata() else {
                continue;
            };
            if link(&meta) {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if meta.is_file() && lower.ends_with(".json") && meta.len() <= (4 << 20) {
                if lower == "default.json" {
                    Self::merge_file(&p, &mut self.default);
                } else if staging::zh_dictionary(&format!("i18n/{lower}")) {
                    Self::merge_file(&p, &mut self.zh);
                }
            } else if meta.is_dir() {
                if lower == "default" {
                    Self::merge_dir(&p, &mut self.default);
                } else if lower == "zh" || lower.starts_with("zh-") || lower.starts_with("zh_") {
                    Self::merge_dir(&p, &mut self.zh);
                }
            }
        }
    }

    fn merge_dir(dir: &Path, dst: &mut HashMap<String, String>) {
        let Ok(rd) = fs::read_dir(long_path(dir)) else {
            return;
        };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(|n| dir.join(n)))
            .collect();
        files.sort();
        for p in files {
            if long_path(&p).symlink_metadata().is_ok_and(|m| {
                !link(&m)
                    && m.is_file()
                    && m.len() <= (4 << 20)
                    && p.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            }) {
                Self::merge_file(&p, dst);
            }
        }
    }

    fn merge_file(path: &Path, dst: &mut HashMap<String, String>) {
        if let Ok(Value::Object(map)) = jsonc::read(path) {
            for (k, v) in map {
                if let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    dst.insert(k.to_ascii_lowercase(), s.to_owned());
                }
            }
        }
    }

    fn resolve_display_name(&mut self, comp_dir: &Path, raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.contains("[LocalizedText") {
            return None;
        }
        let resolved = if trimmed.to_ascii_lowercase().contains("{{i18n:") {
            self.ensure_loaded(comp_dir);
            let mut failed = false;
            let out = re!(r"(?i)\{\{\s*i18n\s*:\s*([^{}|]+)(?:\|[^{}]*)?\}\}").replace_all(
                trimmed,
                |caps: &regex::Captures<'_>| {
                    let key = caps[1].trim().to_ascii_lowercase();
                    if let Some(v) = self.zh.get(&key).or_else(|| self.default.get(&key)) {
                        v.clone()
                    } else {
                        failed = true;
                        String::new()
                    }
                },
            );
            if failed {
                return None;
            }
            out.into_owned()
        } else {
            trimmed.to_owned()
        };

        let clean = resolved.trim();
        if clean.is_empty()
            || clean.chars().count() > 36
            || clean.contains("{{")
            || clean.contains("}}")
            || clean.contains('[')
            || clean.contains(']')
            || clean.contains('/')
            || clean.contains('\\')
            || clean.chars().any(char::is_control)
        {
            return None;
        }
        // 过滤形如 ModAuthor.Pack_InternalId 的纯内部标识符
        if !summaries::chinese(clean)
            && !clean.contains(' ')
            && (clean.contains('_') || clean.contains('.'))
        {
            return None;
        }
        Some(clean.to_owned())
    }
}

/// 代表性名称样例收集器（中文优先，最多保留 5 个，收满 5 个中文后自动停止解析以节省开销）。
#[derive(Default)]
struct ExampleCollector {
    seen_lower: HashSet<String>,
    zh: Vec<String>,
    other: Vec<String>,
}

impl ExampleCollector {
    fn full_zh(&self) -> bool {
        self.zh.len() >= 5
    }

    fn push(&mut self, name: String) {
        let key = name.to_lowercase();
        if !self.seen_lower.insert(key) {
            return;
        }
        if summaries::chinese(&name) {
            if self.zh.len() < 5 {
                self.zh.push(name);
            }
        } else if self.other.len() < 5 {
            self.other.push(name);
        }
    }

    fn finish(mut self) -> Vec<String> {
        for s in self.other {
            if self.zh.len() >= 5 {
                break;
            }
            self.zh.push(s);
        }
        self.zh
    }
}

/// 从 CP `EditData` 条目值中提取原始 `DisplayName` 字符串（兼容对象表与斜杠分隔表）。
fn extract_cp_raw_display_name<'a>(table_lower: &str, val: &'a Value) -> Option<&'a str> {
    match val {
        Value::Object(_) => scanner::field(val, "DisplayName")
            .as_str()
            .filter(|s| !s.trim().is_empty()),
        Value::String(s) => {
            let idx = match table_lower {
                "data/furniture" => 7,
                "data/boots" => 6,
                "data/hats" => 5,
                _ => return None,
            };
            s.split('/').nth(idx).filter(|x| !x.trim().is_empty())
        }
        _ => None,
    }
}

/// 从 Json Assets 子目录 JSON（如 `object.json` / `crop.json`）读取显示名（优先 `NameLocalization.zh`）。
fn read_ja_example_name(
    item_dir: &Path,
    json_filename: &str,
    comp_dir: &Path,
    i18n: &mut LazyCompI18n,
) -> Option<String> {
    let p = item_dir.join(json_filename);
    if !long_path(&p)
        .symlink_metadata()
        .is_ok_and(|m| !link(&m) && m.is_file() && m.len() <= (1 << 20))
    {
        return None;
    }
    let doc = jsonc::read(&p).ok()?;
    let zh_loc = scanner::field(scanner::field(&doc, "NameLocalization"), "zh")
        .as_str()
        .or_else(|| scanner::field(scanner::field(&doc, "NameLocalization"), "zh-CN").as_str());
    if let Some(z) = zh_loc.and_then(|s| i18n.resolve_display_name(comp_dir, s)) {
        return Some(z);
    }
    scanner::field(&doc, "Name")
        .as_str()
        .and_then(|s| i18n.resolve_display_name(comp_dir, s))
}

pub(crate) fn file_mtime_size(dir: &Path, rel: &str) -> (u128, u64) {
    let Ok(p) = checked_existing(dir, rel) else {
        return (0, 0);
    };
    let Ok(m) = long_path(&p).symlink_metadata() else {
        return (0, 0);
    };
    let ns = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    (ns, m.len())
}

/// 计算与组件启停状态（`.` 前缀）无关的内容指纹：仅切换模组开关或方案时 100% 命中缓存。
pub(crate) fn compute_save_content_fingerprint(mods_root: &Path, suites: &[ModSuite]) -> String {
    let mut buf = format!("save_content_v1|{}|", txt(mods_root));
    for s in suites.iter().filter(|s| !s.is_builtin) {
        buf.push_str(&format!(
            "{}:{}:{};",
            s.suite_key, s.localization_mode, s.missing_zh_keys
        ));
        for c in &s.components {
            let (m_mt, m_sz) = if let Ok(dir) = checked_existing(mods_root, &c.rel_path) {
                let a = file_mtime_size(&dir, "manifest.json");
                let b = file_mtime_size(&dir, "content.json");
                let z = file_mtime_size(&dir, "i18n/zh.json");
                (
                    a.0 ^ b.0.rotate_left(13) ^ z.0.rotate_left(29),
                    a.1 + b.1 + z.1,
                )
            } else {
                (0, 0)
            };
            buf.push_str(&format!(
                "{}:{}:{}:{}:{}:{};",
                c.unique_id, c.installed_version, c.disk_bytes, c.has_i18n_zh as u8, m_mt, m_sz
            ));
        }
    }
    buf
}

pub(crate) fn is_smapi_or_builtin(s: &ModSuite) -> bool {
    s.is_builtin
        || s.components
            .iter()
            .all(|c| c.is_builtin || c.unique_id.to_ascii_lowercase().starts_with("smapi."))
}

fn analyze_suite_save_content(
    mods_root: &Path,
    s: &ModSuite,
    uid_to_suite: &HashMap<String, String>,
    npcs: &[String],
) -> Vec<SaveContentEntry> {
    if is_smapi_or_builtin(s) || s.localization_mode == "standalone_translation_mod" {
        return Vec::new();
    }

    let vanilla = &*VANILLA_KEYS;
    let suite_uids_lower: Vec<String> = s
        .components
        .iter()
        .map(|c| c.unique_id.to_ascii_lowercase())
        .collect();

    let mut items = BTreeSet::new();
    let mut crops = BTreeSet::new();
    let mut buildings = BTreeSet::new();
    let mut core_locs = BTreeSet::new();
    let mut pif_rooms = BTreeSet::new();
    let mut farms = BTreeSet::new();
    let mut animals_other = BTreeSet::new();
    let mut ja_item_count = 0usize;
    let mut ja_crop_count = 0usize;
    let mut dga_or_ie_pack = false;
    let mut csharp_fallbacks: Vec<SaveContentEntry> = Vec::new();

    let mut item_examples = ExampleCollector::default();
    let mut loc_examples = ExampleCollector::default();
    let mut building_examples = ExampleCollector::default();
    let mut crop_examples = ExampleCollector::default();
    let mut farm_examples = ExampleCollector::default();
    let mut other_examples = ExampleCollector::default();

    for c in &s.components {
        let comp_uid_lower = c.unique_id.to_ascii_lowercase();
        if let Some(fb) = csharp_static_fallback(&comp_uid_lower) {
            if !csharp_fallbacks
                .iter()
                .any(|x| x.summary_zh == fb.summary_zh)
            {
                csharp_fallbacks.push(fb);
            }
        }

        let Ok(comp_dir) = checked_existing(mods_root, &c.rel_path) else {
            continue;
        };
        let mut comp_i18n = LazyCompI18n::default();

        // 1. Json Assets 物品/作物内容包
        let is_ja = c.dependencies.iter().any(|d| {
            d.is_content_pack_for && d.unique_id.eq_ignore_ascii_case("spacechase0.JsonAssets")
        });
        if is_ja {
            for &(sub, jf) in JA_ITEM_DIRS {
                if let Ok(p) = checked_existing(&comp_dir, sub) {
                    if let Ok(rd) = fs::read_dir(long_path(&p)) {
                        let mut sub_dirs: Vec<PathBuf> = rd
                            .flatten()
                            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                            .filter_map(|e| e.file_name().to_str().map(|n| p.join(n)))
                            .collect();
                        sub_dirs.sort();
                        ja_item_count += sub_dirs.len();
                        for sd in &sub_dirs {
                            if item_examples.full_zh() {
                                break;
                            }
                            if let Some(nm) =
                                read_ja_example_name(sd, jf, &comp_dir, &mut comp_i18n)
                            {
                                item_examples.push(nm);
                            }
                        }
                    }
                }
            }
            for &(sub, jf) in JA_CROP_DIRS {
                if let Ok(p) = checked_existing(&comp_dir, sub) {
                    if let Ok(rd) = fs::read_dir(long_path(&p)) {
                        let mut sub_dirs: Vec<PathBuf> = rd
                            .flatten()
                            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                            .filter_map(|e| e.file_name().to_str().map(|n| p.join(n)))
                            .collect();
                        sub_dirs.sort();
                        ja_crop_count += sub_dirs.len();
                        for sd in &sub_dirs {
                            if crop_examples.full_zh() {
                                break;
                            }
                            if let Some(nm) =
                                read_ja_example_name(sd, jf, &comp_dir, &mut comp_i18n)
                            {
                                crop_examples.push(nm);
                            }
                        }
                    }
                }
            }
        }

        // 2. Dynamic Game Assets / Item Extensions 内容包
        if c.dependencies.iter().any(|d| {
            d.is_content_pack_for
                && (d
                    .unique_id
                    .eq_ignore_ascii_case("spacechase0.DynamicGameAssets")
                    || d.unique_id
                        .eq_ignore_ascii_case("mistyspring.ItemExtensions"))
        }) {
            dga_or_ie_pack = true;
        }

        // 3. Content Patcher CustomLocations 与顶层 EditData 新增键
        let is_cp = c.dependencies.iter().any(|d| {
            d.is_content_pack_for
                && d.unique_id
                    .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
        });
        if !is_cp {
            continue;
        }

        for (_rf, doc) in load_cp_docs(&comp_dir) {
            if let Some(cls) = scanner::field(&doc, "CustomLocations").as_array() {
                for cl in cls {
                    if let Some(nm) = scanner::field(cl, "Name").as_str() {
                        let expanded = re!(r"(?i)\{\{ModId\}\}")
                            .replace_all(nm.trim(), c.unique_id.as_str())
                            .into_owned();
                        if !expanded.is_empty() {
                            core_locs.insert(expanded.to_ascii_lowercase());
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
                // CP EditData 只认 TargetField 为空的顶层条目操作；非空代表改既有实体的外观/钓鱼等内部子字段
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

                    if tl == "dlx.pif/farms" {
                        for (rk, rv) in entries {
                            if rv.is_null() {
                                continue;
                            }
                            let exp = re!(r"(?i)\{\{ModId\}\}")
                                .replace_all(rk.trim(), c.unique_id.as_str())
                                .to_ascii_lowercase();
                            pif_rooms.insert(exp);
                            if !loc_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, rv) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        loc_examples.push(dn);
                                    }
                                }
                            }
                        }
                        continue;
                    }

                    if tl == "furyx639.custombush/data" {
                        for (rk, rv) in entries {
                            if rv.is_null() {
                                continue;
                            }
                            crops.insert(rk.trim().to_ascii_lowercase());
                            if !crop_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, rv) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        crop_examples.push(dn);
                                    }
                                }
                            }
                        }
                        continue;
                    }

                    if tl == "mods/mistyspring.itemextensions/data" {
                        for (rk, rv) in entries {
                            if rv.is_null() {
                                continue;
                            }
                            items.insert(rk.trim().to_ascii_lowercase());
                            if !item_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, rv) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        item_examples.push(dn);
                                    }
                                }
                            }
                        }
                        continue;
                    }

                    if tl == "data/characters" {
                        // 新增 NPC 严格复用角色图鉴（list_npcs）结果
                        continue;
                    }

                    let Some(vset) = vanilla.get(&tl) else {
                        continue;
                    };

                    for (raw_k, val) in entries {
                        if val.is_null() {
                            continue;
                        }
                        let exp_k = re!(r"(?i)\{\{ModId\}\}")
                            .replace_all(raw_k.trim(), c.unique_id.as_str())
                            .into_owned();
                        let kl = exp_k.to_ascii_lowercase();
                        if vset.contains(&kl) {
                            continue;
                        }
                        // 排除跨模组联动/美化补丁（键前缀属于库内其他已装套件的 UniqueID）
                        let has_own_uid = raw_k.to_ascii_lowercase().contains("{{modid}}")
                            || kl.starts_with(&comp_uid_lower)
                            || suite_uids_lower.iter().any(|u| kl.starts_with(u));
                        let belongs_to_other = !has_own_uid
                            && uid_to_suite.iter().any(|(other_uid, other_sk)| {
                                other_sk != &s.suite_key
                                    && other_uid.len() >= 6
                                    && (kl.starts_with(&format!("{other_uid}_"))
                                        || kl.starts_with(&format!("{other_uid}."))
                                        || kl.starts_with(&format!("{other_uid}/")))
                            });
                        if belongs_to_other {
                            continue;
                        }

                        if ITEM_TABLES.contains(&tl.as_str()) {
                            items.insert(kl);
                            if !item_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, val) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        item_examples.push(dn);
                                    }
                                }
                            }
                        } else if CROP_TABLES.contains(&tl.as_str()) {
                            crops.insert(kl);
                            if !crop_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, val) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        crop_examples.push(dn);
                                    }
                                }
                            }
                        } else if tl == "data/buildings" {
                            buildings.insert(kl);
                            if !building_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, val) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        building_examples.push(dn);
                                    }
                                }
                            }
                        } else if tl == "data/locations" {
                            core_locs.insert(kl);
                            if !loc_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, val) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        loc_examples.push(dn);
                                    }
                                }
                            }
                        } else if tl == "data/additionalfarms" {
                            farms.insert(kl);
                            if !farm_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, val) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        farm_examples.push(dn);
                                    }
                                }
                            }
                        } else if tl == "data/farmanimals" || tl == "data/pets" {
                            animals_other.insert(kl);
                            if !other_examples.full_zh() {
                                if let Some(raw_dn) = extract_cp_raw_display_name(&tl, val) {
                                    if let Some(dn) =
                                        comp_i18n.resolve_display_name(&comp_dir, raw_dn)
                                    {
                                        other_examples.push(dn);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let total_items = ja_item_count + items.len();
    let total_crops = ja_crop_count + crops.len();
    let total_locs = core_locs.len() + pif_rooms.len();

    let mut out = Vec::new();

    if !npcs.is_empty() {
        let preview: Vec<String> = npcs.iter().take(3).cloned().collect();
        let summary_zh = if npcs.len() <= 3 {
            format!("新增角色：{}", preview.join("、"))
        } else {
            format!("新增角色：{} 等 {} 人", preview.join("、"), npcs.len())
        };
        out.push(SaveContentEntry {
            category: "npcs".into(),
            label_zh: "角色".into(),
            count: npcs.len() as u64,
            summary_zh,
            examples: npcs.iter().take(5).cloned().collect(),
        });
    }

    if total_items > 0 || dga_or_ie_pack {
        out.push(SaveContentEntry {
            category: "items".into(),
            label_zh: "物品".into(),
            count: total_items as u64,
            summary_zh: if total_items > 0 {
                format!("新增 {total_items} 种物品")
            } else {
                "新增自定义物品包".into()
            },
            examples: item_examples.finish(),
        });
    }

    if total_locs > 0 {
        let summary_zh = if core_locs.is_empty() && !pif_rooms.is_empty() {
            format!("新增室内房间 {} 处", pif_rooms.len())
        } else {
            format!("新增地点 {total_locs} 处")
        };
        out.push(SaveContentEntry {
            category: "locations".into(),
            label_zh: "地点".into(),
            count: total_locs as u64,
            summary_zh,
            examples: loc_examples.finish(),
        });
    }

    if !buildings.is_empty() {
        out.push(SaveContentEntry {
            category: "buildings".into(),
            label_zh: "建筑".into(),
            count: buildings.len() as u64,
            summary_zh: format!("新增 {} 种建筑", buildings.len()),
            examples: building_examples.finish(),
        });
    }

    if total_crops > 0 {
        out.push(SaveContentEntry {
            category: "crops".into(),
            label_zh: "作物或果树".into(),
            count: total_crops as u64,
            summary_zh: format!("新增 {total_crops} 种作物或果树"),
            examples: crop_examples.finish(),
        });
    }

    if !farms.is_empty() {
        out.push(SaveContentEntry {
            category: "farms".into(),
            label_zh: "农场类型".into(),
            count: farms.len() as u64,
            summary_zh: format!("新增 {} 种农场类型", farms.len()),
            examples: farm_examples.finish(),
        });
    }

    if !animals_other.is_empty() {
        out.push(SaveContentEntry {
            category: "other".into(),
            label_zh: "其他".into(),
            count: animals_other.len() as u64,
            summary_zh: format!("新增 {} 种农场动物或宠物", animals_other.len()),
            examples: other_examples.finish(),
        });
    }

    // 合并纯 C# 静态兜底表条目（若同套件尚未被同文案覆盖则追加）
    for fb in csharp_fallbacks {
        if !out.iter().any(|e| e.summary_zh == fb.summary_zh) {
            out.push(fb);
        }
    }

    out
}

/// 根据本次将从「启用」变为「停用」的组件集合，生成直接停用与连带失效的存档内容风险清单。
pub(crate) fn risks_for_disabling(
    suites: &[ModSuite],
    disabling_enabled_components: &[ModComponent],
) -> Vec<SaveContentRiskItem> {
    if disabling_enabled_components.is_empty() {
        return Vec::new();
    }

    let disabling_paths: HashSet<&str> = disabling_enabled_components
        .iter()
        .map(|c| c.rel_path.as_str())
        .collect();

    let mut uid_to_suite_name: HashMap<String, String> = HashMap::new();
    let mut suite_map: HashMap<&str, &ModSuite> = HashMap::new();
    for s in suites {
        suite_map.insert(s.suite_key.as_str(), s);
        for c in &s.components {
            uid_to_suite_name.insert(c.unique_id.to_ascii_lowercase(), s.display_name.clone());
        }
    }

    let mut seen_suites = HashSet::new();
    let mut risks = Vec::new();

    // 1. 直接被停用的套件（至少有一个已启用组件在本次停用列表中）
    for s in suites {
        if s.adds_to_save
            && s.components
                .iter()
                .any(|c| c.enabled && disabling_paths.contains(c.rel_path.as_str()))
            && seen_suites.insert(s.suite_key.clone())
        {
            risks.push(SaveContentRiskItem {
                suite_key: s.suite_key.clone(),
                display_name: s.display_name.clone(),
                category: s.category.clone(),
                reason_kind: "direct".into(),
                via_suite_name: None,
                save_content: s.save_content.clone(),
            });
        }
    }

    // 2. 因必需前置被停用而连带失效的已启用下游套件
    for dep in deps::impact(suites, disabling_enabled_components, true) {
        if !dep.enabled || seen_suites.contains(&dep.suite_key) {
            continue;
        }
        let Some(s) = suite_map.get(dep.suite_key.as_str()) else {
            continue;
        };
        if s.adds_to_save && seen_suites.insert(s.suite_key.clone()) {
            let via_name = uid_to_suite_name
                .get(&dep.via_dependency_id.to_ascii_lowercase())
                .cloned()
                .unwrap_or_else(|| dep.via_dependency_id.clone());
            risks.push(SaveContentRiskItem {
                suite_key: s.suite_key.clone(),
                display_name: s.display_name.clone(),
                category: s.category.clone(),
                reason_kind: "cascade".into(),
                via_suite_name: Some(via_name),
                save_content: s.save_content.clone(),
            });
        }
    }

    risks
}

/// 根据本次要卸载的目标套件列表，生成直接卸载（无论当前启用或停用）与连带失效下游的存档内容风险清单。
pub(crate) fn risks_for_uninstalling(
    suites: &[ModSuite],
    target_suite_keys: &[String],
    selected_components: &[ModComponent],
) -> Vec<SaveContentRiskItem> {
    let target_set: HashSet<&str> = target_suite_keys.iter().map(String::as_str).collect();
    let mut uid_to_suite_name: HashMap<String, String> = HashMap::new();
    let mut suite_map: HashMap<&str, &ModSuite> = HashMap::new();
    for s in suites {
        suite_map.insert(s.suite_key.as_str(), s);
        for c in &s.components {
            uid_to_suite_name.insert(c.unique_id.to_ascii_lowercase(), s.display_name.clone());
        }
    }

    let mut seen_suites = HashSet::new();
    let mut risks = Vec::new();

    for s in suites {
        if target_set.contains(s.suite_key.as_str())
            && s.adds_to_save
            && seen_suites.insert(s.suite_key.clone())
        {
            risks.push(SaveContentRiskItem {
                suite_key: s.suite_key.clone(),
                display_name: s.display_name.clone(),
                category: s.category.clone(),
                reason_kind: "direct".into(),
                via_suite_name: None,
                save_content: s.save_content.clone(),
            });
        }
    }

    for dep in deps::impact(suites, selected_components, true) {
        if !dep.enabled
            || target_set.contains(dep.suite_key.as_str())
            || seen_suites.contains(&dep.suite_key)
        {
            continue;
        }
        let Some(s) = suite_map.get(dep.suite_key.as_str()) else {
            continue;
        };
        if s.adds_to_save && seen_suites.insert(s.suite_key.clone()) {
            let via_name = uid_to_suite_name
                .get(&dep.via_dependency_id.to_ascii_lowercase())
                .cloned()
                .unwrap_or_else(|| dep.via_dependency_id.clone());
            risks.push(SaveContentRiskItem {
                suite_key: s.suite_key.clone(),
                display_name: s.display_name.clone(),
                category: s.category.clone(),
                reason_kind: "cascade".into(),
                via_suite_name: Some(via_name),
                save_content: s.save_content.clone(),
            });
        }
    }

    risks
}

impl Engine {
    /// 查询当前激活玩法方案绑定的存档文件夹与农场名称（无激活方案或未绑定存档时返回 `(None, None)`）。
    pub(crate) fn active_bound_save_info(&self) -> AppResult<(Option<String>, Option<String>)> {
        let Some(active_id) = self.active()? else {
            return Ok((None, None));
        };
        let Some(prof) = self.db.get::<ModProfile>("profiles", &active_id)? else {
            return Ok((None, None));
        };
        let Some(folder) = prof.bound_save_folder.filter(|f| !f.trim().is_empty()) else {
            return Ok((None, None));
        };
        let farm_name = self
            .list_saves()
            .ok()
            .and_then(|saves| {
                saves
                    .into_iter()
                    .find(|s| s.folder_name == folder)
                    .map(|s| s.farm_name)
            })
            .unwrap_or_else(|| {
                folder
                    .split('_')
                    .next()
                    .unwrap_or(folder.as_str())
                    .to_owned()
            });
        Ok((Some(folder), Some(farm_name)))
    }

    /// 在 `Engine::refresh` 构建完 `self.library` 后填充每个套件的 `adds_to_save` 与 `save_content`。
    pub(crate) fn populate_save_content(&mut self) -> AppResult<()> {
        let mods_root = self.mods().to_owned();
        let Some(lib) = self.library.as_ref() else {
            return Ok(());
        };
        let fp = format!(
            "{}|{}",
            lib.launch_stamp,
            compute_save_content_fingerprint(&mods_root, &lib.suites)
        );
        self.save_content_fp = Some(fp.clone());

        if let Ok(Some(cached)) = self
            .db
            .get::<SaveContentCache>("meta", "save_content_cache_v1")
        {
            if cached.fingerprint == fp {
                if let Some(lib_mut) = self.library.as_mut() {
                    for s in &mut lib_mut.suites {
                        let entries = cached
                            .by_suite
                            .get(&s.suite_key)
                            .cloned()
                            .unwrap_or_default();
                        s.adds_to_save = !entries.is_empty();
                        s.save_content = entries;
                    }
                }
                return Ok(());
            }
        }

        let suites_snapshot = self
            .library
            .as_ref()
            .map(|l| l.suites.clone())
            .unwrap_or_default();

        // 复用角色图鉴的非幕后模组新增角色结果（不提前改写 list_npcs 的 from_cache 状态）
        let npcs_by_suite = self.collect_custom_npcs_by_suite(&suites_snapshot);

        let mut uid_to_suite: HashMap<String, String> = HashMap::new();
        for s in &suites_snapshot {
            for c in &s.components {
                uid_to_suite.insert(c.unique_id.to_ascii_lowercase(), s.suite_key.clone());
            }
        }

        let computed: Vec<(String, Vec<SaveContentEntry>)> = suites_snapshot
            .par_iter()
            .filter_map(|s| {
                let npcs = npcs_by_suite
                    .get(&s.suite_key)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let entries = analyze_suite_save_content(&mods_root, s, &uid_to_suite, npcs);
                (!entries.is_empty()).then(|| (s.suite_key.clone(), entries))
            })
            .collect();

        let by_suite: HashMap<String, Vec<SaveContentEntry>> = computed.into_iter().collect();
        let _ = self.db.put(
            "meta",
            "save_content_cache_v1",
            &SaveContentCache {
                fingerprint: fp,
                by_suite: by_suite.clone(),
            },
        );

        if let Some(lib_mut) = self.library.as_mut() {
            for s in &mut lib_mut.suites {
                let entries = by_suite.get(&s.suite_key).cloned().unwrap_or_default();
                s.adds_to_save = !entries.is_empty();
                s.save_content = entries;
            }
        }
        Ok(())
    }
}
