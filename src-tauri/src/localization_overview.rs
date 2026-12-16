//! V1.5 F4 汉化总览：排除内置模组与 SMAPI 自带组件后，将全部用户套件归入固定 1..=8 类并与已登记汉化来源完整对账。

use super::*;

/// 检查字符串是否含面向玩家的未翻译英文文本（排除 `{{i18n:...}}`、`[LocalizedText ...]`、资源路径与无空格内部 ID）。
fn has_player_english_str(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || summaries::chinese(t) {
        return false;
    }
    let stripped = re!(r"\{\{[^{}]*\}\}|\[LocalizedText\s+[^\]]+\]").replace_all(t, " ");
    let stripped = stripped.trim();
    if stripped.is_empty() || summaries::chinese(stripped) {
        return false;
    }
    if !stripped.contains(' ')
        && (stripped.contains('/') || stripped.contains('\\') || stripped.contains('_'))
    {
        return false;
    }
    re!(r"[A-Za-z]{3}").is_match(stripped)
}

fn value_has_player_english(v: &Value) -> bool {
    match v {
        Value::String(s) => has_player_english_str(s),
        Value::Array(xs) => xs.iter().any(value_has_player_english),
        Value::Object(m) => m.values().any(value_has_player_english),
        _ => false,
    }
}

fn scan_named_text_fields(v: &Value) -> bool {
    match v {
        Value::Object(m) => {
            for (k, val) in m {
                if (k.eq_ignore_ascii_case("DisplayName")
                    || k.eq_ignore_ascii_case("Description")
                    || k.eq_ignore_ascii_case("HudMessage"))
                    && value_has_player_english(val)
                {
                    return true;
                }
                if scan_named_text_fields(val) {
                    return true;
                }
            }
            false
        }
        Value::Array(xs) => xs.iter().any(scan_named_text_fields),
        _ => false,
    }
}

/// 在单个 Content Patcher `Changes` 条目中检测是否存在面向玩家的未翻译英文文本。
fn detect_cp_player_text(change: &Value) -> bool {
    let act = scanner::field(change, "Action")
        .as_str()
        .unwrap_or_default()
        .trim();
    if !act.eq_ignore_ascii_case("editdata") {
        return false;
    }
    let targets = scanner::field(change, "Target")
        .as_str()
        .unwrap_or_default();
    let entries = scanner::field(change, "Entries");
    let fields = scanner::field(change, "Fields");
    let text_ops = scanner::field(change, "TextOperations");

    for raw_t in targets.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let tl = raw_t.replace('\\', "/").to_ascii_lowercase();
        let is_text_table = tl.starts_with("characters/dialogue/")
            || tl.starts_with("strings/")
            || matches!(
                tl.as_str(),
                "data/extradialogue"
                    | "data/engagementdialogue"
                    | "data/mail"
                    | "data/quests"
                    | "data/secretnotes"
                    | "data/tv/cookingchannel"
                    | "data/tv/tipchannel"
            );
        if is_text_table
            && (value_has_player_english(entries)
                || value_has_player_english(fields)
                || value_has_player_english(text_ops))
        {
            return true;
        }
        if tl.starts_with("data/events/") {
            if let Some(obj) = entries.as_object() {
                for val in obj.values() {
                    if let Some(script) = val.as_str() {
                        for seg in script.split('/') {
                            let st = seg.trim();
                            if st.starts_with("speak ") || st.starts_with("message ") {
                                if let Some((_, quote)) = st.split_once('"') {
                                    let msg = quote.rsplit_once('"').map(|x| x.0).unwrap_or(quote);
                                    if has_player_english_str(msg) {
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if scan_named_text_fields(entries) || scan_named_text_fields(fields) {
            return true;
        }
        if matches!(
            tl.as_str(),
            "data/objectinformation" | "data/bigcraftablesinformation"
        ) {
            if let Some(obj) = entries.as_object() {
                for val in obj.values() {
                    if let Some(s) = val.as_str() {
                        let segs: Vec<&str> = s.split('/').collect();
                        if segs.get(4).is_some_and(|d| has_player_english_str(d))
                            || segs.get(5).is_some_and(|d| has_player_english_str(d))
                        {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// 统计组件 `i18n/default.json` 或 SMAPI 4.0+ 拆分目录 `i18n/default/*.json` 中的非空词条数。
fn count_nonempty_default_i18n_keys(comp_dir: &Path, has_flat_default: bool) -> usize {
    let mut count = 0usize;
    if has_flat_default {
        if let Ok(p) = checked_existing(comp_dir, "i18n/default.json") {
            if let Ok(Value::Object(m)) = jsonc::read(&p) {
                count += m
                    .values()
                    .filter(|v| v.as_str().is_some_and(|st| !st.trim().is_empty()))
                    .count();
            }
        }
    }
    if let Ok(split_dir) = checked_existing(comp_dir, "i18n/default") {
        if let Ok(rd) = fs::read_dir(long_path(&split_dir)) {
            for entry in rd.flatten() {
                let p = entry.path();
                if long_path(&p).symlink_metadata().is_ok_and(|m| {
                    !link(&m)
                        && m.is_file()
                        && m.len() <= (4 << 20)
                        && p.extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                }) {
                    if let Ok(Value::Object(m)) = jsonc::read(&p) {
                        count += m
                            .values()
                            .filter(|v| v.as_str().is_some_and(|st| !st.trim().is_empty()))
                            .count();
                    }
                }
            }
        }
    }
    count
}

/// 判断未汉化套件是否含有面向玩家的文字，并返回 `(has_player_text, has_i18n_default, default_key_count)`。
fn inspect_untranslated_text(mods_root: &Path, s: &ModSuite) -> (bool, bool, u64) {
    let mut has_default_dict = false;
    let mut default_keys = 0usize;
    let mut has_cp_text = false;

    for c in &s.components {
        let Ok(comp_dir) = checked_existing(mods_root, &c.rel_path) else {
            continue;
        };
        let n = count_nonempty_default_i18n_keys(&comp_dir, c.has_i18n_default);
        if c.has_i18n_default || n > 0 {
            has_default_dict |= n > 0 || c.has_i18n_default;
            default_keys += n;
        }
        if default_keys == 0 && !has_cp_text {
            let is_cp = c.dependencies.iter().any(|d| {
                d.is_content_pack_for
                    && d.unique_id
                        .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
            });
            if is_cp {
                for (_rf, doc) in save_content::load_cp_docs(&comp_dir) {
                    if scanner::field(&doc, "Changes")
                        .as_array()
                        .is_some_and(|chs| chs.iter().any(detect_cp_player_text))
                    {
                        has_cp_text = true;
                        break;
                    }
                }
            }
        }
    }

    let has_text = default_keys > 0 || has_cp_text;
    (
        has_text,
        has_default_dict && default_keys > 0,
        default_keys as u64,
    )
}

fn suite_has_any_i18n_default(mods_root: &Path, s: &ModSuite) -> bool {
    if s.components.iter().any(|c| c.has_i18n_default) {
        return true;
    }
    s.components.iter().any(|c| {
        checked_existing(mods_root, &c.rel_path)
            .ok()
            .is_some_and(|dir| count_nonempty_default_i18n_keys(&dir, false) > 0)
    })
}

fn build_note_zh(
    order: u32,
    s: &ModSuite,
    has_i18n_default: bool,
    effective_missing_keys: u64,
) -> String {
    let p_cnt = s.translation_pairings.len();
    match order {
        1 => {
            if effective_missing_keys > 0 {
                format!("自带中文，还有 {effective_missing_keys} 条新词条未翻")
            } else {
                "自带完整中文".into()
            }
        }
        2 => "国人原创或本来就是中文".into(),
        3 => {
            if effective_missing_keys > 0 {
                format!("已登记汉化来源，还有 {effective_missing_keys} 条新词条待更新或补翻")
            } else {
                "已登记汉化来源".into()
            }
        }
        4 => "外部覆盖安装的中文词典，还没登记来源".into(),
        5 => "独立的汉化模组".into(),
        6 => {
            if p_cnt > 0 {
                "直接把中文写进了内容文件（已登记汉化来源）".into()
            } else {
                "直接把中文写进了模组内容文件".into()
            }
        }
        7 => {
            if p_cnt > 0 {
                "前置框架、纯功能或纯贴图美化，没有文字（含历史登记来源）".into()
            } else {
                "前置框架、纯功能或纯贴图美化，没有文字".into()
            }
        }
        8 => {
            if has_i18n_default {
                if p_cnt > 0 {
                    format!(
                        "含 {effective_missing_keys} 条英文词条（已登记汉化来源，可重装汉化或去补翻）"
                    )
                } else {
                    format!("含 {effective_missing_keys} 条英文词条，可直接去补翻")
                }
            } else {
                "内容文件里有面向玩家的英文文本".into()
            }
        }
        _ => String::new(),
    }
}

impl Engine {
    /// V1.5 F4：返回全库用户模组按中文情况划分的 8 类计数与套件名单。
    pub fn get_localization_overview(&mut self) -> AppResult<LocalizationOverviewResponse> {
        let mods_root = self.mods().to_owned();
        let suites = self.lib()?.suites.clone();
        let total_pairings = self.list_pairings()?.len() as u64;

        let group_defs: [(u32, &str, &str, &str); 8] = [
            (
                1,
                "builtin_i18n",
                "作者自带中文",
                "模组包里本来就带了中文词典，更新模组时会自动带上中文。",
            ),
            (
                2,
                "native_cn",
                "国人原创或本来就是中文",
                "作者原本就用中文制作，不需要额外找汉化。",
            ),
            (
                3,
                "overlay_paired",
                "外部覆盖汉化，已经登记来源",
                "用外部汉化包覆盖安装的中文，已经登记来源，模组更新后管家能提醒重装汉化。",
            ),
            (
                4,
                "overlay_unpaired",
                "外部覆盖汉化，没有登记来源",
                "检测到外部覆盖安装的中文词典，但还没登记汉化来源，建议自动识别补齐。",
            ),
            (
                5,
                "standalone_translation_mod",
                "独立的汉化模组",
                "单独作为一个模组加载的外部汉化包，不会在更新本体时被冲掉。",
            ),
            (
                6,
                "direct_content_cn",
                "直接改了中文",
                "中文直接写进了模组内容文件或覆盖了英文原词典，更新本体时会冲掉中文。",
            ),
            (
                7,
                "no_text",
                "没有文字的模组",
                "前置框架、纯功能或纯贴图美化模组，没有面向玩家的文字，不需要汉化。",
            ),
            (
                8,
                "untranslated_with_text",
                "有文字但没有中文",
                "含有英文词典或面向玩家的英文文本，可以用管家的补翻功能翻成中文。",
            ),
        ];

        let mut groups: Vec<LocalizationOverviewGroup> = group_defs
            .iter()
            .map(
                |&(order, kind, title_zh, description_zh)| LocalizationOverviewGroup {
                    kind: kind.into(),
                    order,
                    title_zh: title_zh.into(),
                    description_zh: description_zh.into(),
                    count: 0,
                    items: Vec::new(),
                },
            )
            .collect();

        let mut excluded_builtin_count = 0u64;
        let mut total_suites = 0u64;

        for s in &suites {
            let is_smapi_or_builtin = s.is_builtin
                || s.components.iter().all(|c| {
                    c.is_builtin || c.unique_id.to_ascii_lowercase().starts_with("smapi.")
                });
            if is_smapi_or_builtin {
                excluded_builtin_count += 1;
                continue;
            }
            total_suites += 1;

            let has_overlay_pairing = s
                .translation_pairings
                .iter()
                .any(|p| p.translation_kind != "standalone_mod");
            let any_zh = s.components.iter().any(|c| c.has_i18n_zh);
            let cjk_title_no_pairing = !has_overlay_pairing
                && s.translation_pairings.is_empty()
                && summaries::chinese(&s.display_name)
                && s.localization_mode != "standalone_translation_mod";

            let (order, has_i18n_default, effective_missing_keys) = if s.localization_mode
                == "standalone_translation_mod"
            {
                (
                    5,
                    suite_has_any_i18n_default(&mods_root, s),
                    s.missing_zh_keys,
                )
            } else if has_overlay_pairing && any_zh && s.localization_mode != "direct_content_cn" {
                // 已登记外部覆盖汉化配对且本地含 zh.json（含管家事务同秒解压本体+汉化的情况），优先归第 3 类
                (
                    3,
                    suite_has_any_i18n_default(&mods_root, s),
                    s.missing_zh_keys,
                )
            } else if cjk_title_no_pairing {
                // 无任何外部配对且模组名本身带中文的国人原创模组（含发在 N 网或填拼音作者名的情况）
                (
                    2,
                    suite_has_any_i18n_default(&mods_root, s),
                    s.missing_zh_keys,
                )
            } else if s.localization_mode == "direct_content_cn" {
                (
                    6,
                    suite_has_any_i18n_default(&mods_root, s),
                    s.missing_zh_keys,
                )
            } else if s.localization_mode == "overlay_translation" {
                let ord = if !s.translation_pairings.is_empty() {
                    3
                } else {
                    4
                };
                (
                    ord,
                    suite_has_any_i18n_default(&mods_root, s),
                    s.missing_zh_keys,
                )
            } else if s.localization_mode == "builtin_i18n" {
                (
                    1,
                    suite_has_any_i18n_default(&mods_root, s),
                    s.missing_zh_keys,
                )
            } else if s.localization_mode == "native_cn" {
                (
                    2,
                    suite_has_any_i18n_default(&mods_root, s),
                    s.missing_zh_keys,
                )
            } else {
                let (has_text, has_def, def_count) = inspect_untranslated_text(&mods_root, s);
                let missing = if s.missing_zh_keys > 0 {
                    s.missing_zh_keys
                } else {
                    def_count
                };
                if has_text {
                    (8, has_def, missing)
                } else {
                    (7, false, 0)
                }
            };

            let note_zh = build_note_zh(order, s, has_i18n_default, effective_missing_keys);
            let item = LocalizationOverviewSuiteItem {
                suite_key: s.suite_key.clone(),
                display_name: s.display_name.clone(),
                category: s.category.clone(),
                enabled_state: s.enabled_state.clone(),
                installed_version: s.installed_version.clone(),
                nexus_mod_id: s.nexus_mod_id.clone(),
                pairing_count: s.translation_pairings.len() as u64,
                pairing_names: s
                    .translation_pairings
                    .iter()
                    .map(|p| p.translation_name.clone())
                    .collect(),
                missing_zh_keys: effective_missing_keys,
                has_i18n_default,
                note_zh,
            };

            let grp = &mut groups[(order - 1) as usize];
            grp.items.push(item);
        }

        for g in &mut groups {
            g.items.sort_by(|a, b| {
                a.display_name
                    .to_lowercase()
                    .cmp(&b.display_name.to_lowercase())
                    .then_with(|| a.suite_key.cmp(&b.suite_key))
            });
            g.count = g.items.len() as u64;
        }

        Ok(LocalizationOverviewResponse {
            total_suites,
            excluded_builtin_count,
            total_pairings,
            hint_zh:
                "只有第 3、4 类外部覆盖安装的汉化需要登记来源，这样模组更新后管家才能提醒你重装汉化。"
                    .into(),
            groups,
        })
    }
}
