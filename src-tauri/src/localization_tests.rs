use super::*;

#[test]
fn translation_relocates_component_after_network_rename() -> Result {
    let (_t, mut e) = setup()?;
    let mods = e.mods().to_owned();
    file(mods.join("分类/A/i18n/default.json"), r#"{"k":"Hello"}"#)?;
    let base = mods.clone();
    let mock = mock_chat(&mut e, 1, move |_, _| {
        fs::rename(base.join("分类/A"), base.join("分类/.A")).unwrap();
        (200, r#"[{"id":"0","zh":"你好"}]"#.into())
    })?;
    let state = scheduler::Runtime::shared(e);
    block(dispatch(state.clone(), "translate_i18n".into(), |e| {
        e.translate_i18n(fill(false, 1))
    }))?;
    mock.join().unwrap()?;
    assert!(!mods.join("分类/A").exists());
    assert_eq!(jsonc::read(mods.join("分类/.A/i18n/zh.json"))?["k"], "你好");
    block(dispatch(state, "toggle_mods".into(), |e| {
        e.toggle_mods(ToggleModsRequest {
            enable: true,
            ..toggle()
        })
    }))?;
    assert!(mods.join("分类/A/manifest.json").is_file());
    Ok(())
}

#[test]
fn changelog_translation_preserves_refreshed_entries() -> Result {
    let (_t, mut e) = setup()?;
    let mut log = log_fixture(&e.suite("uid:A")?);
    log.summary_zh = None;
    e.db.put("suite_changelogs", "uid:A", &log)?;
    log.entries[0].bullets = vec!["New release".into()];
    let root = e.root.clone();
    let mock = mock_chat(&mut e, 1, move |_, _| {
        db::Db::open(&root)
            .unwrap()
            .put("suite_changelogs", "uid:A", &log)
            .unwrap();
        (200, "旧的更新".into())
    })?;
    let response = e.translate_suite_changelog(TranslateChangelogRequest {
        suite_key: "uid:A".into(),
        engine: "auto".into(),
        force: true,
    })?;
    mock.join().unwrap()?;
    for current in [response, e.db.need("suite_changelogs", "uid:A")?] {
        assert_eq!(current.entries[0].bullets, ["New release"]);
        assert!(current.summary_zh.is_none());
    }
    Ok(())
}
use sdv_glossary::{local_terms, retrieve_terms, MAX_RETRIEVED_TERMS};

#[test]
#[ignore = "显式联网验证 Nexus 公开汉化排名，使用临时库"]
fn public_nexus_pairing_rank() -> Result {
    let (_t, mut e) = sandbox()?;
    let suites = [
        (
            "16220",
            "Childhood Sweetheart Caroline (Overhaul)",
            "2.2.6",
            "none",
            0,
        ),
        ("28046", "Haley Ever After", "1.50.0", "builtin_zh", 1383),
    ]
    .map(|(id, name, version, mode, missing)| ModSuite {
        suite_key: format!("nexus:{id}"),
        display_name: name.into(),
        nexus_mod_id: Some(id.into()),
        installed_version: version.into(),
        localization_mode: mode.into(),
        missing_zh_keys: missing,
        ..Default::default()
    });
    e.library = Some(scanner::Library {
        suites: suites.into(),
        ..Default::default()
    });
    let r = e.discover_pairings_batch(BatchDiscoverRequest {
        only_unpaired_overlay: true,
        limit: 2,
        ..Default::default()
    })?;
    assert_eq!(r.processed, 2);
    for item in &r.items {
        let c = item.top_candidate.as_ref().expect("缺少中文候选");
        println!(
            "{} -> {} {} v{} {:?} 👍{} {:.4} {}",
            item.suite_key,
            c.source_id,
            c.name,
            c.version.as_deref().unwrap_or_default(),
            c.updated_at,
            c.endorsements,
            c.confidence,
            c.match_reason
        );
        assert!(c.confidence >= 0.70);
    }
    assert_eq!(r.items[0].suite_key, "nexus:28046");
    let haley = r.items[0].top_candidate.as_ref().unwrap();
    assert_eq!(haley.version.as_deref(), Some("1.50.0"));
    assert!(!haley.name.to_ascii_lowercase().contains("sweet edition"));
    let caroline = r.items[1].top_candidate.as_ref().unwrap();
    assert_eq!(caroline.source_id, "39489");
    assert_eq!(caroline.version.as_deref(), Some("2.2.6"));
    assert!(caroline.summary.contains("授权"));
    Ok(())
}

fn mock_chat(
    e: &mut Engine,
    count: usize,
    reply: impl Fn(usize, &Value) -> (u16, String) + Send + 'static,
) -> AppResult<std::thread::JoinHandle<Result>> {
    use std::io::{BufRead, BufReader, Read};
    use std::time::Duration;
    let server = std::net::TcpListener::bind("127.0.0.1:0")?;
    e.http = nexus_client::Client::new(
        reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()?,
        &e.root,
    );
    e.cfg.public.llm_base_url = format!("http://{}", server.local_addr()?);
    e.cfg.public.ollama_base_url = e.cfg.public.llm_base_url.clone();
    e.cfg.public.ollama_model = "test".into();
    e.cfg.public.llm_model = "test".into();
    e.cfg.llm_api_key = "test".into();
    server.set_nonblocking(true)?;
    Ok(std::thread::spawn(move || {
        for i in 0..count {
            let start = Instant::now();
            let mut socket = loop {
                match server.accept() {
                    Ok((socket, _)) => break socket,
                    Err(err)
                        if err.kind() == std::io::ErrorKind::WouldBlock
                            && start.elapsed() < Duration::from_secs(6) =>
                    {
                        std::thread::sleep(Duration::from_millis(5))
                    }
                    Err(err) => return Err(err.into()),
                }
            };
            socket.set_nonblocking(false)?;
            socket.set_read_timeout(Some(Duration::from_secs(5)))?;
            let mut reader = BufReader::new(&mut socket);
            let mut len = 0;
            for line in reader.by_ref().lines() {
                let line = line?;
                if line.is_empty() {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
                    len = n.parse().unwrap();
                }
            }
            let mut buf = vec![0; len];
            reader.read_exact(&mut buf)?;
            let body: Value = serde_json::from_slice(&buf)?;
            let (status, output) = reply(i, &body);
            let response = if status >= 400 {
                json!({"error":{"message":output}})
            } else if body.get("messages").is_some() {
                json!({"choices":[{"message":{"content":output}}]})
            } else {
                json!({"response":output})
            }
            .to_string();
            write!(socket,"HTTP/1.1 {status} Mock\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{response}",response.len())?;
        }
        Ok(())
    }))
}

fn chat_messages(body: &Value) -> (&str, &str) {
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[1]["role"], "user");
    (
        messages[0]["content"].as_str().unwrap(),
        messages[1]["content"].as_str().unwrap(),
    )
}

#[test]
fn flash_retries_400_once_and_ollama_uses_native_system() -> Result {
    let (_t, mut e) = sandbox()?;
    let mock = mock_chat(&mut e, 6, |i, body| {
        if i == 5 {
            assert_eq!(
                body,
                &json!({"model":"test","system":"规则","prompt":"输入","stream":false})
            );
        } else {
            assert_eq!(chat_messages(body), ("规则", "输入"));
            assert_eq!(body["temperature"], 0.2);
            if matches!(i, 0 | 2 | 3) {
                assert_eq!(body["thinking"], json!({"type":"disabled"}));
            } else {
                assert!(body.get("thinking").is_none());
            }
        }
        (if i == 0 { 400 } else { 200 }, "成功".into())
    })?;
    for model in [
        "deepseek-flash",
        "provider/DeepSeek-V4-Flash",
        "DeepSeek-V4.1-Flash",
        "other",
    ] {
        e.cfg.public.llm_model = model.into();
        assert_eq!(
            block(i18n_engine::send_chat(
                &e.http,
                &e.cfg,
                "openai_compatible",
                Some("规则"),
                "输入",
                ""
            ))?,
            "成功"
        );
    }
    assert_eq!(
        block(i18n_engine::send_chat(
            &e.http,
            &e.cfg,
            "ollama",
            Some("规则"),
            "输入",
            ""
        ))?,
        "成功"
    );
    mock.join().unwrap()
}

fn fill(dry_run: bool, max_keys: u64) -> TranslateI18nRequest {
    TranslateI18nRequest {
        suite_keys: vec!["uid:A".into()],
        engine: "auto".into(),
        mode: "fill_missing".into(),
        dry_run,
        max_keys,
    }
}

#[test]
fn flash_content_filter_is_distinct_from_auth_and_parameter_errors() -> Result {
    let (_t, mut e) = sandbox()?;
    let mock = mock_chat(&mut e, 5, |i, body| {
        assert_eq!(body["thinking"], json!({"type":"disabled"}));
        let (status, msg) = [
            (400, "Content Exists Risk"),
            (422, "CONTENT_FILTER"),
            (451, "content_management_policy"),
            (401, "Sensitive credential"),
            (500, "Content Exists Risk"),
        ][i];
        (status, msg.into())
    })?;
    e.cfg.public.llm_model = "deepseek-flash".into();
    for status in [400, 422, 451, 401, 500] {
        let err = block(i18n_engine::send_chat(
            &e.http,
            &e.cfg,
            "openai_compatible",
            None,
            "测试",
            "",
        ))
        .unwrap_err();
        if matches!(status, 401 | 500) {
            assert_eq!(err.error, "NETWORK_ERROR");
            assert!(err.message.contains(&status.to_string()));
            assert!(!err.message.contains("credential") && !err.message.contains("Risk"));
        } else {
            assert_eq!(err.error, "CONTENT_FILTERED");
            assert_eq!(err.message, "翻译接口触发内容安全审核，已拦截该内容");
        }
    }
    mock.join().unwrap()
}

#[test]
fn filtered_batch_isolates_fifteen_entries_and_writes_fourteen() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    let dir = e.mods().join("分类/A/i18n");
    let mut en = json!({});
    for i in 0..15 {
        en[format!("line.{i:02}")] = if i == 7 {
            json!("R18 RestrictedTerm")
        } else {
            json!("Hello @")
        };
    }
    file(dir.join("default.json"), en.to_string())?;
    file(
        e.root.join("glossary.json"),
        r#"{"RestrictedTerm":"仅限敏感项"}"#,
    )?;
    let mock = mock_chat(&mut e, 16, |i, body| {
        assert_eq!(body["thinking"], json!({"type":"disabled"}));
        let (system, input) = chat_messages(body);
        let rows: Vec<Value> = serde_json::from_str(input).unwrap();
        assert_eq!(rows.len(), if i == 0 { 15 } else { 1 });
        assert_eq!(system.contains("仅限敏感项"), input.contains("R18"));
        if i > 0 {
            assert_eq!(rows[0]["id"], "0");
            assert_eq!(rows[0]["key"], format!("line.{:02}", i - 1));
        }
        if input.contains("R18") {
            return (400, "Content Exists Risk".into());
        }
        (
            200,
            json!([{"id":"0","zh":format!("译文{i}__SDV0__")}]).to_string(),
        )
    })?;
    e.cfg.public.llm_model = "deepseek-v4.1-flash".into();
    let r = e.translate_i18n(fill(false, 15))?;
    mock.join().unwrap()?;
    assert_eq!(r.translated_count, 14);
    assert_eq!(r.items.len(), 14);
    let zh = jsonc::read(dir.join("zh.json"))?;
    assert_eq!(zh.as_object().unwrap().len(), 14);
    assert!(zh.get("line.07").is_none());
    for i in (0..15).filter(|i| *i != 7) {
        assert_eq!(zh[format!("line.{i:02}")], format!("译文{}@", i + 1));
    }
    let diff = e.get_i18n_diff(SuiteKeyPayload {
        suite_key: "uid:A".into(),
    })?;
    let c = &diff.components[0];
    assert_eq!(c.missing_keys, 1);
    assert_eq!(c.entries[7].key, "line.07");
    assert_eq!(c.entries[7].status, "missing");
    Ok(())
}

#[test]
fn filtered_repair_is_skipped_and_isolated_auth_failure_aborts_write() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    let dir = e.mods().join("分类/A/i18n");
    file(dir.join("default.json"), r#"{"a":"A","b":"B"}"#)?;
    let mock = mock_chat(&mut e, 5, |i, _| match i {
        0 | 3 => (200, r#"[{"id":"0","zh":"甲"}]"#.into()),
        1 | 2 => (400, "Content Exists Risk".into()),
        _ => (401, "denied".into()),
    })?;
    let preview = e.translate_i18n(fill(true, 2))?;
    assert_eq!(preview.translated_count, 1);
    assert_eq!(preview.items[0].key, "a");
    let err = e.translate_i18n(fill(false, 2)).unwrap_err();
    assert_eq!(err.error, "NETWORK_ERROR");
    assert!(err.message.contains("401"));
    assert!(!dir.join("zh.json").exists());
    mock.join().unwrap()
}

#[test]
fn component_batches_retry_only_invalid_items_preview_then_commit() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    let dir = e.mods().join("分类/A/i18n");
    let mut en = json!({"item.Name":"Keg"});
    for i in 0..17 {
        en[format!("dialogue.{i:02}")] = json!(format!("Keg {i} in Pelican Town @"));
    }
    file(dir.join("default.json"), en.to_string())?;
    file(dir.join("zh.json"), r#"{"item.Name":"同包小桶"}"#)?;
    file(
        e.root.join("glossary.json"),
        r#"{"Pelican Town":"用户小镇"}"#,
    )?;
    let before = mods_snapshot(e.mods())?;
    let mock = mock_chat(&mut e, 8, |i, body| {
        let (sys, input) = chat_messages(body);
        assert!(sys.contains("- Keg => 同包小桶") && sys.contains("- Pelican Town => 用户小镇"));
        let rows: Vec<Value> = serde_json::from_str(input).unwrap();
        let part = i % 4;
        assert_eq!(rows.len(), [15, 1, 1, 1][part]);
        assert_eq!(
            rows[0]["key"],
            ["dialogue.00", "dialogue.02", "dialogue.07", "dialogue.15"][part]
        );
        assert_eq!(sys.contains("只返回这一项"), matches!(part, 1 | 2));
        let mut results = vec![];
        for (n, row) in rows.iter().enumerate() {
            assert_eq!(row["id"], n.to_string());
            assert!(row["text"].as_str().unwrap().ends_with("__SDV0__"));
            if n == 2 {
                continue;
            }
            let zh = if n == 7 {
                "损坏".into()
            } else {
                format!("译文{}__SDV0__", row["key"].as_str().unwrap())
            };
            results.push(json!({"id":row["id"],"zh":zh}));
        }
        results.reverse();
        (200, json!(results).to_string())
    })?;
    let preview = e.translate_i18n(fill(true, 16))?;
    assert_eq!(preview.translated_count, 16);
    assert_eq!(mods_snapshot(e.mods())?, before);
    let written = e.translate_i18n(fill(false, 16))?;
    assert_eq!(json!(written.items), json!(preview.items));
    let zh = jsonc::read(dir.join("zh.json"))?;
    assert_eq!(zh["item.Name"], "同包小桶");
    assert!(zh.get("dialogue.16").is_none());
    for row in preview.items {
        assert_eq!(zh[&row.key], format!("译文{}@", row.key));
    }
    mock.join().unwrap()
}

#[test]
fn malformed_batch_repairs_long_text_but_bad_tokens_and_http_fail_closed() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    let dir = e.mods().join("分类/A/i18n");
    file(
        dir.join("default.json"),
        json!({"a":"a".repeat(4499),"b":"Hello @"}).to_string(),
    )?;
    let mock = mock_chat(&mut e, 5, |i, body| {
        let (_, input) = chat_messages(body);
        let rows: Vec<Value> = serde_json::from_str(input).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["key"], ["a", "a", "b", "b", "a"][i]);
        match i {
            0 => (200, "invalid".into()),
            4 => (401, "denied".into()),
            _ => (200, r#"[{"id":"0","zh":"中文"}]"#.into()),
        }
    })?;
    assert!(e
        .translate_i18n(fill(false, 2))
        .unwrap_err()
        .message
        .contains("词条 b"));
    assert_eq!(
        e.translate_i18n(fill(false, 2)).unwrap_err().error,
        "NETWORK_ERROR"
    );
    assert!(!dir.join("zh.json").exists());
    mock.join().unwrap()
}

#[test]
fn failed_job_rolls_back_new_and_existing_localizations() -> Result {
    let (_t, mut e) = sandbox()?;
    for name in ["A", "B"] {
        add(&e, name, "")?;
        file(
            e.mods().join(format!("分类/{name}/i18n/default.json")),
            r#"{"a":"abc"}"#,
        )?;
    }
    let original = r#"{"before":"原文"}"#;
    let path = e.mods().join("分类/A/i18n/zh.json");
    file(&path, original)?;
    let mock = mock_chat(&mut e, 2, |_, _| {
        (200, r#"[{"id":"0","zh":"译文"}]"#.into())
    })?;
    e.db.0.execute_batch(
        "CREATE TRIGGER reject_job BEFORE INSERT ON jobs BEGIN SELECT RAISE(ABORT, 'test'); END;",
    )?;
    let mut req = fill(false, 2);
    req.suite_keys.push("uid:B".into());
    assert_eq!(e.translate_i18n(req).unwrap_err().error, "DB_ERROR");
    assert_eq!(fs::read_to_string(path)?, original);
    assert!(!e.mods().join("分类/B/i18n/zh.json").exists());
    mock.join().unwrap()
}

#[test]
fn summaries_and_changelog_retrieve_only_matching_terms() -> Result {
    let (_t, mut e) = sandbox()?;
    file(
        e.mods().join("A/manifest.json"),
        r#"{"Name":"East Scarp","UniqueID":"A","Description":"Adds Moon Lily and Casks"}"#,
    )?;
    file(
        e.mods().join("B/manifest.json"),
        r#"{"Name":"Blank","UniqueID":"B","Description":"Plain message"}"#,
    )?;
    file(
        e.mods().join("B/i18n/default.json"),
        r#"{"name":"Moon Lily"}"#,
    )?;
    file(e.mods().join("B/i18n/zh.json"), r#"{"name":"月百合"}"#)?;
    file(e.root.join("glossary.json"), r#"{"East Scarp":"东崖"}"#)?;
    let mock = mock_chat(&mut e, 4, |i, body| {
        let (sys, input) = chat_messages(body);
        assert!(!sys.contains("- Keg =>"));
        if i % 2 == 0 {
            for term in ["East Scarp => 东崖", "Moon Lily => 月百合", "Cask => 木桶"] {
                assert!(sys.contains(term), "{sys}");
            }
        } else {
            assert!(!sys.contains("【本批命中") && !sys.contains(" => "));
        }
        let output = if i < 2 {
            let rows: Vec<Value> = serde_json::from_str(input).unwrap();
            json!([{"id":rows[0]["id"],"zh":"中文简介"}]).to_string()
        } else {
            assert!(input.starts_with("- "));
            "- 更新说明".into()
        };
        (200, output)
    })?;
    for uid in ["uid:A", "uid:B"] {
        let r = e.translate_suite_summaries(TranslateSummariesRequest {
            suite_keys: Some(vec![uid.into()]),
            ..Default::default()
        })?;
        assert_eq!(r.translated_count, 1);
    }
    for uid in ["uid:A", "uid:B"] {
        let s = e.suite(uid)?;
        let mut log = log_fixture(&s);
        if uid == "uid:A" {
            log.entries[0].bullets = vec!["Added Moon Lily to Cask".into()];
        }
        e.db.put("suite_changelogs", uid, &log)?;
        let r = e.translate_suite_changelog(TranslateChangelogRequest {
            suite_key: uid.into(),
            engine: "auto".into(),
            force: true,
        })?;
        assert_eq!(r.summary_zh.as_deref(), Some("- 更新说明"));
    }
    mock.join().unwrap()
}
fn term(en: &str, zh: &str) -> (String, String) {
    (en.into(), zh.into())
}

#[test]
fn glossary_boundaries_priority_and_budget() {
    use sdv_glossary::{contains_term_word_boundary as hit, CORE_TERMS};
    for s in ["keg", "(kegs)", "keg's", "keges!", "中keg文", "xkeg keg"] {
        assert!(hit(s, "keg"), "{s}");
    }
    for s in ["kegstand", "1keg", "kegs2", "kegesx", "keg1", "ak eg"] {
        assert!(!hit(s, "keg"), "{s}");
    }
    let terms = retrieve_terms(
        "EAST SCARP Casks KEG Rose Cake",
        &[term("East Scarp", "用户")],
        &[term("east scarp", "次选"), term("Cask", "同包")],
        &[term("Keg", "其他"), term("Rose Cake", "玫瑰糕")],
        45,
    );
    assert_eq!(
        terms,
        [
            term("East Scarp", "用户"),
            term("Cask", "同包"),
            term("Keg", "小桶"),
            term("Rose Cake", "玫瑰糕")
        ]
    );
    let names = CORE_TERMS.iter().map(|(en, _)| *en).collect::<Vec<_>>();
    assert_eq!(names.len(), 309);
    assert_eq!(
        names
            .iter()
            .map(|en| en.to_ascii_lowercase())
            .collect::<HashSet<_>>()
            .len(),
        309
    );
    let all = names.join("\n");
    let hits = retrieve_terms(&all, &[], &[], &[], usize::MAX);
    assert_eq!(hits.len(), 45);
    assert!(hits
        .windows(2)
        .all(|x| x[0].0.len() > x[1].0.len() || (x[0].0.len() == x[1].0.len() && x[0].0 < x[1].0)));
    assert_eq!(retrieve_terms(&all, &[], &[], &[], 3), hits[..3]);
    assert!(retrieve_terms("cat dog wood stone gold spring summer fall winter star tree fish farm egg milk oil tea wine beer seed",&[],&[],&[],45).is_empty());
}

#[test]
fn glossary_overrides_formats_and_malformed_file() -> Result {
    let (_t, e) = sandbox()?;
    let p = e.root.join("glossary.json");
    assert!(sdv_glossary::user_terms(&e.root).is_empty());
    for raw in [
        r#"{"East Scarp":"自定义"}"#,
        r#"[{"en":"East Scarp","zh":"自定义"},{"en":"缺失"}]"#,
    ] {
        file(&p, raw)?;
        assert_eq!(
            sdv_glossary::user_terms(&e.root),
            [term("East Scarp", "自定义")]
        );
    }
    file(&p, "[bad")?;
    assert!(sdv_glossary::user_terms(&e.root).is_empty());
    Ok(())
}

#[test]
fn same_mod_uses_only_translated_names() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    let dir = e.mods().join("分类/A/i18n");
    let mut en = json!({"item.Name":"blue fig","unknown":"Moon Lily","dialogue":"I love this","changed":"Old Berry","missing":"Cloud Fruit"});
    let mut zh =
        json!({"item.Name":"蓝无花果","unknown":"月百合","dialogue":"我喜欢","changed":"旧浆果"});
    for (i, text) in [
        "Yes",
        "Okay",
        "CANCEL",
        "open",
        "Settings",
        "@Test",
        "Blue\nFig",
        "No!",
        "A B C D E F",
        "Tea #",
        "{{name}}",
        "X",
        "French",
        "Hello.",
        "[LocalizedText xx]",
        "Short",
    ]
    .iter()
    .enumerate()
    {
        let k = format!("npc.{i}");
        en[&k] = json!(text);
        zh[k] = json!(match *text {
            "French" => "No Han",
            "Short" => "多\n行",
            _ => "无效",
        });
    }
    file(dir.join("default.json"), en.to_string())?;
    file(dir.join("zh.json"), zh.to_string())?;
    let suite = e.suite("uid:A")?;
    file(
        e.root.join("分类/A/i18n/default.json"),
        r#"{"changed":"New Berry"}"#,
    )?;
    let diff = e.diff(&suite, Some(&e.root))?;
    assert_eq!(
        sdv_glossary::same_mod_terms(&diff.components[0].entries),
        [term("blue fig", "蓝无花果"), term("Moon Lily", "月百合")]
    );
    Ok(())
}

#[test]
fn ecosystem_votes_limits_and_invalidation() -> Result {
    let (_t, mut e) = setup()?;
    for (id, en, zh) in [
        ("A", "Moon Lily", "月百合"),
        ("B", "moon lily", "月百合"),
        ("C", "Moon Lily", "夜百合"),
    ] {
        let dir = e.mods().join(format!("分类/{id}/i18n"));
        file(
            dir.join("default.json"),
            json!({"item.Name":en}).to_string(),
        )?;
        file(dir.join("zh.json"), json!({"item.Name":zh}).to_string())?;
    }
    add(&e, "D", "")?;
    let dir = e.mods().join("分类/D/i18n");
    file(dir.join("default.json"), r#"{"name":"Huge Berry"}"#)?;
    file(
        dir.join("zh.json"),
        format!(r#"{{"name":"巨大浆果"}}{}"#, " ".repeat(2 * 1024 * 1024)),
    )?;
    e.lib()?;
    assert!(e.local_glossary.is_none());
    let hits = e.matched_terms("moon lily Huge Berry", &[])?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].1, "月百合");
    e.refresh(Default::default(), "test")?;
    assert!(e.local_glossary.is_none());
    e.matched_terms("", &[])?;
    e.update_i18n_entry(UpdateI18nEntryRequest {
        unique_id: "A".into(),
        file: "zh.json".into(),
        key: "item.Name".into(),
        value: "夜百合".into(),
    })?;
    assert!(e.library.is_none() && e.local_glossary.is_none());
    assert_eq!(e.matched_terms("Moon Lily", &[])?[0].1, "夜百合");
    Ok(())
}

#[test]
fn dialogue_protection_allows_only_format_reordering() -> Result {
    use i18n_engine::{protect, restore};
    let s = r#"Hi @!#$b#Next#$e#$h %pet {{token}} [LocalizedText a] {0} {1:N0} ^ \n\r\t#$q 0 yes#What?#$r 1 0 Yes#I agree!"#;
    let (masked, tokens) = protect(s);
    assert_eq!(
        tokens,
        [
            "@",
            "#$b#",
            "#$e#",
            "$h",
            "%pet",
            "{{token}}",
            "[LocalizedText a]",
            "{0}",
            "{1:N0}",
            "^",
            r"\n",
            r"\r",
            r"\t",
            "#$q",
            "#",
            "#$r",
            "#"
        ]
    );
    assert!(masked.contains("Yes") && masked.contains("I agree!"));
    assert_eq!(restore(masked.clone(), &tokens)?, s);
    for corrupt in [
        masked.replace("__SDV0__", ""),
        format!("{masked}__SDV0__"),
        format!("{masked}__SDV99__"),
        format!("{masked}#"),
        masked.replace("__SDV1__Next__SDV2__", "__SDV2__Next__SDV1__"),
    ] {
        assert_ne!(corrupt, masked);
        assert!(restore(corrupt, &tokens).is_err());
    }
    let (_, tokens) = protect("{0} {1:N0} {{PlayerName}}");
    assert_eq!(
        restore("__SDV2__ 的 __SDV1__ 和 __SDV0__".into(), &tokens)?,
        "{{PlayerName}} 的 {1:N0} 和 {0}"
    );
    Ok(())
}

#[test]
fn legacy_syntax_is_recovered_for_read_only_indexing() -> Result {
    let (_t, e) = sandbox()?;
    let path = e.root.join("legacy.json");
    let raw = "{ // example\n Name: \"Moon Lily\", Desc: \"{{Random:1,2}}\tA\\'s\nB\", }";
    file(&path, raw)?;
    assert!(jsonc::read(&path).is_err());
    let v = sdv_glossary::read_index_dict(&path)?;
    assert_eq!(v["Name"], "Moon Lily");
    assert_eq!(v["Desc"], "{{Random:1,2}}\tA's\nB");
    assert_eq!(fs::read_to_string(path)?, raw);
    Ok(())
}

#[test]
fn auto_checks_config_and_refresh_uses_only_changed_keys() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    let dir = e.mods().join("分类/A/i18n");
    file(dir.join("default.json"), r#"{"hi":"Hi","keep":"Keep"}"#)?;
    file(dir.join("zh.json"), r#"{"hi":"你好","keep":"保留"}"#)?;
    e.create_vault_snapshot(VaultSnapshotRequest {
        label: "原版".into(),
    })?;
    file(
        dir.join("default.json"),
        r#"{"hi":"Hello","keep":"Keep","new":"Absent"}"#,
    )?;
    let mut req = fill(true, 0);
    e.cfg.public.ollama_model.clear();
    e.cfg.public.llm_model = "test".into();
    e.cfg.llm_api_key.clear();
    assert_eq!(e.translate_i18n(req.clone())?.engine_used, "mymemory");
    e.cfg.llm_api_key = "test".into();
    e.cfg.public.llm_base_url.clear();
    assert_eq!(e.translate_i18n(req.clone())?.engine_used, "mymemory");
    assert!(e.local_glossary.is_none());
    let mock = mock_chat(&mut e, 1, |_, body| {
        let (_, input) = chat_messages(body);
        assert_eq!(
            serde_json::from_str::<Value>(input).unwrap(),
            json!([{"id":"0","key":"hi","text":"Hello"}])
        );
        (200, r#"[{"id":"0","zh":"嗨"}]"#.into())
    })?;
    req.max_keys = 20;
    req.mode = "refresh_changed".into();
    let r = e.translate_i18n(req)?;
    assert_eq!(r.translated_count, 1);
    assert_eq!(r.items[0].old_zh.as_deref(), Some("你好"));
    assert_eq!(r.items[0].new_zh, "嗨");
    mock.join().unwrap()
}

fn visible_english(v: &Value) -> bool {
    match v {
        Value::String(s) => {
            re!(r"[A-Za-z]{3}").is_match(s) && !s.contains("{{i18n:") && !summaries::chinese(s)
        }
        Value::Array(a) => a.iter().any(visible_english),
        Value::Object(o) => o.values().any(visible_english),
        _ => false,
    }
}

fn cp_candidate(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.iter().any(cp_candidate),
        Value::Object(o) => {
            let dialogue = o
                .get("Target")
                .and_then(Value::as_str)
                .is_some_and(|s| re!(r"(?i)Characters[/\\]Dialogue|Strings[/\\]").is_match(s));
            o.iter().any(|(key, value)| {
                let field = key.eq_ignore_ascii_case("DisplayName")
                    || key.eq_ignore_ascii_case("Description")
                    || (dialogue
                        && matches!(key.as_str(), "Entries" | "Fields" | "TextOperations"));
                (field && visible_english(value)) || cp_candidate(value)
            })
        }
        _ => false,
    }
}

#[test]
#[ignore = "显式盘点本机汉化与术语（需 SDV_REAL_DATA_DIR、SDV_REAL_GAME_DIR），所有缓存、数据库均在临时目录"]
fn real_localization_and_glossary_audit_read_only() -> Result {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let (Some(data_dir), Some(game)) = (
        real_env_dir("SDV_REAL_DATA_DIR"),
        real_env_dir("SDV_REAL_GAME_DIR"),
    ) else {
        return Ok(());
    };
    let (_tmp, mut e) = sandbox()?;
    let mods_dir = game.join("Mods");
    let mods = mods_dir.as_path();
    let saves = dirs::data_dir()
        .ok_or_else(invalid)?
        .join("StardewValley/Saves");
    let data = data_dir.as_path();
    let roots = [mods, saves.as_path(), data];
    let snapshot = || -> AppResult<Vec<_>> {
        roots
            .iter()
            .map(|root| {
                let entries = mods_snapshot(root)?;
                let mut hash = DefaultHasher::new();
                entries.hash(&mut hash);
                Ok((entries, hash.finish()))
            })
            .collect()
    };
    for root in roots {
        assert!(root.is_dir() && !e.root.starts_with(root));
    }
    let before = snapshot()?;
    e.cfg.public.mods_dir = txt(mods);
    let suites = &e.lib()?.suites;
    println!(
        "suites={} components={}",
        suites.len(),
        suites.iter().map(|s| s.components.len()).sum::<usize>()
    );
    let mut missing = vec![];
    let mut no_zh = (0, 0);
    let mut partial = (0, 0);
    let mut empty_zh = (0, 0);
    let mut cp = 0;
    let mut errors = 0;
    let mut cp_errors = 0;
    let mut sample = None;
    for s in suites {
        let mut total = 0;
        let mut gap = 0;
        let mut has_zh = false;
        let mut any_i18n = false;
        for c in &s.components {
            let dir = checked(mods, &c.rel_path)?;
            any_i18n |= checked(&dir, "i18n")?.is_dir();
            has_zh |= c.has_i18n_zh;
            if !c.has_i18n_default {
                continue;
            }
            let Ok(Value::Object(en)) =
                sdv_glossary::read_index_dict(&checked(&dir, "i18n/default.json")?)
            else {
                println!("unreadable default: {}", c.unique_id);
                errors += 1;
                continue;
            };
            let mut keys = HashSet::new();
            for zh in &c.zh_files {
                let Ok(Value::Object(map)) = sdv_glossary::read_index_dict(&checked(&dir, zh)?)
                else {
                    println!("unreadable {zh}: {}", c.unique_id);
                    errors += 1;
                    continue;
                };
                keys.extend(map.into_iter().filter_map(|(k, v)| {
                    v.as_str()
                        .is_some_and(|s| !s.trim().is_empty())
                        .then_some(k)
                }));
            }
            let mut query = format!("{}\n{}", s.display_name, c.name);
            let mut count = 0;
            let sve = c
                .unique_id
                .to_ascii_lowercase()
                .contains("stardewvalleyexpanded");
            for (k, v) in en {
                let Some(text) = v.as_str() else { continue };
                total += 1;
                let absent = !keys.contains(&k);
                gap += usize::from(absent);
                if count < 15 && (sve || absent) {
                    query.push_str(&format!("\n{k}\n{text}"));
                    count += 1;
                }
            }
            if count > 0 && (sample.is_none() || (sve && count == 15)) {
                sample = Some((c.unique_id.clone(), query, count));
            }
        }
        if !any_i18n {
            for c in &s.components {
                let p = checked(mods, &format!("{}/content.json", c.rel_path))?;
                if !p.is_file() {
                    continue;
                }
                match jsonc::read(p) {
                    Ok(v) if cp_candidate(&v) => {
                        cp += 1;
                        break;
                    }
                    Err(_) => cp_errors += 1,
                    _ => {}
                }
            }
        }
        if gap == 0 {
            continue;
        }
        let bucket = if !has_zh {
            &mut no_zh
        } else if gap == total {
            println!("zh present with no covered key: {} ({gap})", s.display_name);
            &mut empty_zh
        } else {
            &mut partial
        };
        bucket.0 += 1;
        bucket.1 += gap;
        missing.push((std::cmp::Reverse(gap), &s.display_name, total));
    }
    println!("none={no_zh:?} partial={partial:?} empty_zh={empty_zh:?} cp={cp} parse_errors={errors} cp_errors={cp_errors}");
    missing.sort();
    for (std::cmp::Reverse(gap), name, total) in missing.iter().take(15) {
        println!(
            "{name} {gap}/{total} {:.2}%",
            100.0 * (total - gap) as f64 / *total as f64
        );
    }
    let (uid, query, count) = sample.ok_or_else(invalid)?;
    let start = Instant::now();
    let local = local_terms(mods, suites);
    let index_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let terms = retrieve_terms(&query, &[], &[], &local, MAX_RETRIEVED_TERMS);
    let lookup_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!("local={} index_ms={index_ms:.3} sample={uid} rows={count} chars={} hits={} lookup_ms={lookup_ms:.3}",local.len(),query.chars().count(),terms.len());
    let after = snapshot()?;
    for ((name, (paths, hash)), (post, post_hash)) in
        ["Mods", "Saves", "data"].into_iter().zip(before).zip(after)
    {
        let files = paths.keys().filter(|p| p.is_file()).count();
        println!(
            "{name} files={files} paths={} hash={hash:016x} -> {post_hash:016x}",
            paths.len()
        );
        assert!(
            paths == post && hash == post_hash,
            "{name} 文件快照发生变化"
        );
    }
    Ok(())
}
