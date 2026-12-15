//! SMAPI 官方兼容列表状态：规范枚举、说明原文、结构化链接与中文大白话说明。
//! 枚举以 SMAPI 源码 `ModCompatibilityStatus`（原 `WikiCompatibilityStatus`）为准。
use super::*;

pub const STATUSES: [&str; 8] = [
    "ok",
    "optional",
    "workaround",
    "unofficial",
    "broken",
    "abandoned",
    "obsolete",
    "unknown",
];

pub fn normalize(raw: Option<&str>) -> &'static str {
    let s = raw.unwrap_or_default().trim().to_ascii_lowercase();
    STATUSES
        .iter()
        .find(|x| **x == s)
        .copied()
        .unwrap_or("unknown")
}

/// 已损坏、已停更、已过时：官方列表认为装着就会出问题或应删除。
pub fn is_problem(status: &str) -> bool {
    matches!(status, "broken" | "obsolete" | "abandoned")
}

/// smapi.io/mods 列表的锚点与模组名的连字符形式一致，`(#)` 链接指向列表中的同名条目。
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_alphanumeric() || c == '.' {
            out.push(c)
        } else if !out.ends_with('-') {
            out.push('-')
        }
    }
    out.trim_matches('-').to_owned()
}

/// 去掉状态图标、Markdown 链接语法与 HTML 标签，保留说明原文的可读文字。
pub fn plain(summary: &str) -> String {
    let s = summary
        .trim()
        .trim_start_matches(['⚠', '✖', '↻', '✓', '\u{fe0f}'])
        .trim();
    let s = re!(r"\[([^\]]*)\]\([^)]*\)").replace_all(s, "$1");
    let s = re!(r"</?[a-zA-Z][^>]*>").replace_all(&s, "");
    s.replace("**", "").trim().to_owned()
}

pub fn links(summary: &str, status: &str) -> Vec<CompatLink> {
    let mut out: Vec<CompatLink> = vec![];
    let text = summary.to_lowercase();
    let suggests_other = [
        "instead",
        "consider using",
        "replaced by",
        "alternative",
        "use ",
    ]
    .iter()
    .any(|k| text.contains(k));
    for c in re!(r"\[([^\]]+)\]\(([^)\s]*)\)").captures_iter(summary) {
        let label = plain(&c[1]);
        let raw = c[2].trim();
        let url = if raw.is_empty() || raw == "#" {
            format!("https://smapi.io/mods#{}", slug(&label))
        } else if let Some(anchor) = raw.strip_prefix('#') {
            format!("https://smapi.io/mods#{anchor}")
        } else if raw.starts_with("https://") || raw.starts_with("http://") {
            raw.to_owned()
        } else {
            continue;
        };
        let lower = label.to_lowercase();
        let kind = if lower.contains("unofficial") || lower.contains("非官方") {
            "unofficial"
        } else if suggests_other {
            "alternative"
        } else {
            "page"
        };
        if !out.iter().any(|l| l.url == url) {
            out.push(CompatLink {
                label,
                url,
                kind: kind.into(),
            })
        }
    }
    let stripped = re!(r"\[([^\]]+)\]\(([^)\s]*)\)").replace_all(summary, "");
    for m in re!(r#"https?://[^\s)<>"']+"#).find_iter(&stripped) {
        let url = m.as_str().trim_end_matches(['.', ',', ';']).to_owned();
        if !out.iter().any(|l| l.url == url) {
            out.push(CompatLink {
                label: url.clone(),
                url,
                kind: if status == "unofficial" {
                    "unofficial"
                } else {
                    "page"
                }
                .into(),
            })
        }
    }
    out
}

fn broke_in_zh(v: &str) -> String {
    v.replace("Stardew Valley", "星露谷").trim().to_owned()
}

/// 面向普通玩家的中文说明：一句话说清能不能用、为什么、可以换什么。
pub fn explain(status: &str, links: &[CompatLink], broke_in: Option<&str>) -> String {
    let since = broke_in
        .map(|v| format!("（从 {} 开始）", broke_in_zh(v)))
        .unwrap_or_default();
    let mut s = match status {
        "ok" => "兼容：最新版可以正常使用。".to_owned(),
        "optional" => "能用：要下载作者页面上的「可选文件」版本才兼容。".to_owned(),
        "workaround" => format!("有问题{since}：直接用会出错，需要按说明处理或换用别的模组。"),
        "unofficial" => {
            format!("原版已不能用{since}：作者没更新，但有网友做的非官方修复版，可以先用它。")
        }
        "broken" => format!("已损坏{since}：游戏更新后不能用了，作者还没修。"),
        "abandoned" => {
            format!("已停更{since}：作者不再维护，以后也不太会修好，建议删掉或换用别的模组。")
        }
        "obsolete" => "已过时：游戏或别的模组已经自带这个功能了，建议删掉。".to_owned(),
        _ => "官方兼容列表里没有它的记录，没法判断能不能用。".to_owned(),
    };
    let alternatives: Vec<_> = links
        .iter()
        .filter(|l| l.kind == "alternative")
        .map(|l| l.label.as_str())
        .collect();
    if !alternatives.is_empty() {
        s.push_str(&format!("可以换用：{}。", alternatives.join("、")));
    }
    if status != "unofficial" && links.iter().any(|l| l.kind == "unofficial") {
        s.push_str("也有非官方修复版可用。");
    }
    s
}

pub fn build(r: &smapi_client::Remote, installed: &str, summary_zh: Option<String>) -> SmapiCompat {
    let status = normalize(r.status.as_deref());
    let summary = r.message.clone();
    let mut links = summary
        .as_deref()
        .map(|s| links(s, status))
        .unwrap_or_default();
    if let Some(url) = &r.unofficial_url {
        if !links.iter().any(|l| &l.url == url) {
            links.insert(
                0,
                CompatLink {
                    label: format!(
                        "非官方修复版{}",
                        r.unofficial_version
                            .as_deref()
                            .map(|v| format!(" {v}"))
                            .unwrap_or_default()
                    ),
                    url: url.clone(),
                    kind: "unofficial".into(),
                },
            );
        }
    }
    let has_unofficial_update = r
        .unofficial_version
        .as_deref()
        .is_some_and(|v| deps::newer(v, installed));
    SmapiCompat {
        status: status.into(),
        explain_zh: explain(status, &links, r.broke_in.as_deref()),
        summary_zh: summary_zh.filter(|_| summary.is_some()),
        summary,
        broke_in: r.broke_in.clone(),
        is_problem: is_problem(status),
        unofficial_version: r.unofficial_version.clone(),
        unofficial_url: r.unofficial_url.clone(),
        suggested_is_unofficial: r.suggested_unofficial,
        has_unofficial_update,
        links,
    }
}

/// 列表默认句式（如 `use latest version.`）已由 `explain_zh` 覆盖，不必再翻译。
pub fn needs_translation(c: &SmapiCompat) -> bool {
    let Some(text) = c.summary.as_deref().map(plain) else {
        return false;
    };
    !matches!(c.status.as_str(), "ok" | "unknown")
        && !text.is_empty()
        && !summaries::chinese(&text)
        && !re!(r"(?i)^(?:use latest version|use optional download|broken, not updated yet|broken, not open-source|remove this mod \((?:obsolete|no longer maintained)\))\.?$")
            .is_match(&text)
}

pub fn matches(c: &SmapiCompat, filter: &str) -> bool {
    match filter {
        "" | "all" => true,
        "problem" => c.is_problem,
        "unofficial" => c.status == "unofficial" || c.unofficial_url.is_some(),
        "attention" => c.is_problem || matches!(c.status.as_str(), "workaround" | "unofficial"),
        s => c.status == s,
    }
}

impl Engine {
    pub(super) fn compat_zh(&self, summary: Option<&str>) -> AppResult<Option<String>> {
        let Some(text) = summary.map(plain).filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        self.db.get("compat_summaries_zh", &text)
    }
    pub fn translate_compat_summaries(
        &mut self,
        p: TranslateCompatRequest,
    ) -> AppResult<TranslateCompatResult> {
        let selected = p
            .suite_keys
            .map(|ks| ks.into_iter().collect::<HashSet<_>>());
        let mut texts = BTreeMap::<String, String>::new();
        let mut r = TranslateCompatResult {
            engine_used: self.resolve_engine(&p.engine)?,
            ..Default::default()
        };
        for s in &self.lib()?.suites {
            if selected
                .as_ref()
                .is_some_and(|ks| !ks.contains(&s.suite_key))
                || !needs_translation(&s.compat)
            {
                continue;
            }
            let text = plain(s.compat.summary.as_deref().unwrap_or_default());
            texts.entry(text).or_insert_with(|| s.display_name.clone());
        }
        let mut targets = vec![];
        for (text, name) in texts {
            if !p.force
                && self
                    .db
                    .get::<String>("compat_summaries_zh", &text)?
                    .is_some()
            {
                r.cached_count += 1;
                continue;
            }
            targets.push(summaries::Target {
                key: format!("c{}", targets.len()),
                name,
                text,
                untranslated: true,
            });
        }
        let job = id();
        let batch_size = if r.engine_used == "mymemory" { 1 } else { 12 };
        for batch in targets.chunks(batch_size) {
            let engine = r.engine_used.clone();
            let output = self.translate_batch(batch, &engine);
            for t in batch {
                match output
                    .as_ref()
                    .map_err(|e| e.message.as_str())
                    .and_then(|rows| rows.get(&t.key).ok_or("未返回译文"))
                {
                    Ok(zh) => {
                        self.db.put("compat_summaries_zh", &t.text, &zh.trim())?;
                        r.translated_count += 1
                    }
                    Err(e) => {
                        r.failed += 1;
                        r.errors.push(format!("{}: {e}", t.name))
                    }
                }
            }
            self.emit(
                "translate_progress",
                &job,
                (r.translated_count + r.failed) as usize,
                targets.len(),
                "翻译兼容说明",
                None,
            );
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> HashMap<String, smapi_client::Remote> {
        let rows: Vec<Value> =
            serde_json::from_str(include_str!("../../tests/fixtures/smapi_api_compat.json"))
                .unwrap();
        rows.iter()
            .map(|r| {
                (
                    r["id"].as_str().unwrap().to_owned(),
                    smapi_client::decode(r),
                )
            })
            .collect()
    }

    #[test]
    fn statuses_follow_smapi_enum() {
        for (raw, want) in [
            ("Ok", "ok"),
            ("Optional", "optional"),
            ("Workaround", "workaround"),
            ("Unofficial", "unofficial"),
            ("Broken", "broken"),
            ("Abandoned", "abandoned"),
            ("Obsolete", "obsolete"),
            ("Unknown", "unknown"),
            ("error", "unknown"),
            ("", "unknown"),
        ] {
            assert_eq!(normalize(Some(raw)), want, "{raw}");
        }
        assert_eq!(normalize(None), "unknown");
        assert!(is_problem("broken") && is_problem("obsolete") && is_problem("abandoned"));
        assert!(!is_problem("unofficial") && !is_problem("workaround"));
    }

    #[test]
    fn recorded_smapi_responses_are_structured() {
        let rows = fixture();
        let get = |id: &str| build(&rows[id], "1.0.0", None);

        let unofficial = get("Lajna.24hClock");
        assert_eq!(unofficial.status, "unofficial");
        assert!(unofficial.suggested_is_unofficial);
        assert!(unofficial.has_unofficial_update);
        assert_eq!(
            unofficial.unofficial_url.as_deref(),
            Some("https://smapi.io/mods#24h-clock")
        );
        // 非官方建议版本不能冒充作者新版
        assert_eq!(rows["Lajna.24hClock"].version.as_deref(), Some("1.0.0"));
        assert!(unofficial
            .links
            .iter()
            .any(|l| l.kind == "unofficial"
                && l.url.starts_with("https://community.playstarbound.com/")));
        let alt = unofficial
            .links
            .iter()
            .find(|l| l.label == "24H Clock Language")
            .unwrap();
        assert_eq!(alt.kind, "alternative");
        assert_eq!(
            alt.url,
            "https://www.nexusmods.com/stardewvalley/mods/20794"
        );
        assert!(unofficial.explain_zh.contains("非官方修复版"));

        let workaround = get("pepoluan.24h");
        assert_eq!(workaround.status, "workaround");
        assert_eq!(workaround.links.len(), 1);
        assert_eq!(workaround.links[0].url, "https://smapi.io/mods#24h-clock");
        assert_eq!(workaround.links[0].kind, "alternative");
        assert!(workaround.explain_zh.contains("可以换用：24h Clock"));
        assert!(workaround.explain_zh.contains("星露谷 1.6"));
        assert_eq!(
            plain(workaround.summary.as_deref().unwrap()),
            "use 24h Clock instead."
        );

        let broken = get("GrumpyCrouton.AccessibleTiles");
        assert!(broken.is_problem && !broken.suggested_is_unofficial);
        assert!(broken.explain_zh.starts_with("已损坏"));
        assert!(!needs_translation(&broken));

        let obsolete = get("AngelaRanna.LeadRodFixer");
        assert_eq!(obsolete.status, "obsolete");
        assert!(needs_translation(&obsolete));
        assert!(get("mahsouto.Addi18n").is_problem);
        let ok = get("Pathoschild.ContentPatcher");
        assert_eq!(ok.status, "ok");
        assert!(!needs_translation(&ok));
        assert_eq!(get("Totally.Fake.ModId.Xyz").status, "unknown");
        let small = get("punyo.AdjustableStaminaHealing");
        assert_eq!(
            plain(small.summary.as_deref().unwrap()),
            "broken, use unofficial version (1.0.5-unofficial.1-pathoschild)."
        );
        assert!(matches(&small, "unofficial") && !matches(&small, "problem"));
        assert!(matches(&broken, "problem") && matches(&broken, "attention"));
    }

    #[test]
    fn library_queue_filters_and_counts_use_compat() -> AppResult<()> {
        let (_t, mut e) = crate::tests::sandbox()?;
        for (dir, uid) in [
            ("Clock", "Lajna.24hClock"),
            ("Tiles", "GrumpyCrouton.AccessibleTiles"),
            ("Rod", "AngelaRanna.LeadRodFixer"),
            ("CP", "Pathoschild.ContentPatcher"),
        ] {
            let p = e.mods().join(dir);
            fs::create_dir_all(&p)?;
            fs::write(
                p.join("manifest.json"),
                json!({"Name":dir,"UniqueID":uid,"Version":"1.0.0"}).to_string(),
            )?;
        }
        for (id, r) in fixture() {
            e.db.put("remote", &id, &r)?;
        }
        e.db.put(
            "compat_summaries_zh",
            "remove this mod (lead rod drop rate fixed in Stardew Valley 1.5).",
            &"删除此模组（星露谷 1.5 已修复铅钓竿掉率）。",
        )?;
        e.invalidate_library();
        let q = |f: &str| SuiteQuery {
            compat_status: Some(f.into()),
            ..Default::default()
        };
        assert_eq!(e.list_suites(q("problem"))?.total, 2);
        assert_eq!(e.list_suites(q("unofficial"))?.total, 1);
        assert_eq!(e.list_suites(q("ok"))?.total, 1);
        let issues = e.list_suites(SuiteQuery {
            has_issues_only: Some(true),
            ..Default::default()
        })?;
        assert_eq!(issues.total, 2);
        let rod = e
            .list_suites(q("obsolete"))?
            .items
            .pop()
            .expect("obsolete suite");
        assert_eq!(rod.smapi_status, "obsolete");
        assert_eq!(
            rod.compat.summary_zh.as_deref(),
            Some("删除此模组（星露谷 1.5 已修复铅钓竿掉率）。")
        );
        let o = e.get_overview()?;
        assert_eq!(
            (
                o.counts.compat_broken_count,
                o.counts.compat_unofficial_count
            ),
            (2, 1)
        );
        let queue = e.get_update_queue()?;
        let clock = queue
            .items
            .iter()
            .find(|i| i.display_name == "Clock")
            .expect("unofficial fix is queued");
        assert_eq!(clock.update_kind, "unofficial");
        assert_eq!(
            clock.latest_version.as_deref(),
            Some("1.0.1-unofficial.1-pathoschild")
        );
        assert_eq!(
            clock.base_url.as_deref(),
            Some("https://smapi.io/mods#24h-clock")
        );
        assert_eq!(clock.auto_download_via, None);
        // CP 的远端主版本 2.9.1 是作者发布的正常更新
        let cp = queue.items.iter().find(|i| i.display_name == "CP").unwrap();
        assert_eq!(cp.update_kind, "official");
        // 主计数和一键更新都不把非官方修复版当作者新版（CP、Tiles、Rod 有作者新版）
        assert_eq!(queue.active_total, 3);
        assert_eq!(queue.total, 4);
        let clock_key = clock.suite_key.clone();
        let batch = e.apply_updates_batch(ApplyUpdatesBatchRequest {
            suite_keys: Some(vec![clock_key]),
            download_only: true,
            i18n_strategy: None,
        })?;
        assert!(
            batch.pending_items.is_empty(),
            "{:?}",
            batch.pending_items.len()
        );
        assert_eq!(batch.downloaded_count, 0);
        Ok(())
    }

    #[test]
    fn bare_urls_and_relative_anchors() {
        let l = links(
            "see https://example.com/fix. or [Other](#other-mod)",
            "broken",
        );
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].url, "https://smapi.io/mods#other-mod");
        assert_eq!(l[1].url, "https://example.com/fix");
    }
}
