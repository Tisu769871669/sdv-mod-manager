use super::*;
use std::io::Write;
type Result = AppResult<()>;
fn sandbox() -> AppResult<(tempfile::TempDir, Engine)> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    for dir in ["Mods", "Saves", "logs"] {
        fs::create_dir(p.join(dir))?
    }
    let cfg = config::Config::new(DetectedPaths {
        mods_dir: Some(txt(p.join("Mods"))),
        saves_dir: Some(txt(p.join("Saves"))),
        game_dir: Some(txt(p)),
        ..Default::default()
    });
    // 直接注入每例独立的 SDV_MM_DATA_DIR，避免并行测试修改进程全局环境。
    let root = config::data_dir(&p.join("test.exe"), Some(p.join("isolated/data")));
    let mut e = Engine::open(root, cfg, p.join("logs"))?;
    e.game_running = || false;
    Ok((tmp, e))
}
fn file(p: impl AsRef<Path>, data: impl AsRef<[u8]>) -> Result {
    let p = p.as_ref();
    fs::create_dir_all(p.parent().ok_or_else(invalid)?)?;
    fs::write(p, data)?;
    Ok(())
}
fn add(e: &Engine, name: &str, dep: &str) -> Result {
    let mut m = json!({"Name":name,"UniqueID":name,"Version":"1.0"});
    if !dep.is_empty() {
        m["Dependencies"] = json!([{"UniqueID":dep,"MinimumVersion":"1.5"}])
    }
    file(
        e.mods().join(format!("分类/{name}/manifest.json")),
        m.to_string(),
    )
}
fn setup() -> AppResult<(tempfile::TempDir, Engine)> {
    let (t, e) = sandbox()?;
    add(&e, "A", "")?;
    add(&e, "B", "A")?;
    add(&e, "C", "B")?;
    Ok((t, e))
}
fn toggle() -> ToggleModsRequest {
    ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["uid:A".into()],
        enable: false,
        cascade_dependents: true,
        dry_run: false,
    }
}
fn undo(e: &mut Engine, job_id: Option<String>) -> Result {
    e.rollback_job(JobIdPayload {
        job_id: job_id.ok_or_else(invalid)?,
    })?;
    Ok(())
}

#[test]
fn portable_paths_and_redaction() -> Result {
    let (t, mut e) = sandbox()?;
    let p = t.path();
    for m in ["debug", "release", "debug/deps"] {
        assert_eq!(
            config::data_dir(&p.join(format!("src-tauri/target/{m}/sdv.exe")), None),
            p.join("data")
        )
    }
    assert_eq!(
        config::data_dir(&p.join("bin/sdv.exe"), None),
        p.join("bin/data")
    );
    assert_eq!(
        config::data_dir(&p.join("bin/sdv.exe"), Some(e.root.clone())),
        e.root
    );
    assert_eq!(
        e.db.0
            .query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))?,
        "wal"
    );
    let public = e.update_settings(UpdateSettingsRequest {
        github_token: Some("dummy-test-value".into()),
        ..Default::default()
    })?;
    assert!(public.has_github_token && !json!(public).to_string().contains("dummy-test-value"));
    Ok(())
}
#[test]
fn jsonc_and_tokens() -> Result {
    let (encoded, _, _) = encoding_rs::GBK.encode(r#"{"Name":"中文旧包"}"#);
    assert_eq!(jsonc::parse(encoded.into_owned())?["Name"], "中文旧包");
    let v = jsonc::parse(
        "\u{feff}{\"k\":\"https://x/*,*/\\\"//\",// x\n\"v\":[true,/*c*/],}"
            .as_bytes()
            .to_vec(),
    )?;
    assert_eq!(v["k"], "https://x/*,*/\"//");
    assert_eq!(v["v"][0], true);
    assert!(jsonc::parse(b"{}/*".to_vec()).is_err());
    let s = "Hi $1 {{token}} %farm ^ # [LocalizedText hi] @ #$b#";
    let (masked, tokens) = i18n_engine::protect(s);
    assert_eq!(tokens.len(), 8);
    assert!(i18n_engine::restore(String::new(), &tokens).is_err());
    assert_eq!(i18n_engine::restore(masked, &tokens)?, s);
    Ok(())
}
#[test]
fn fixture_grouping_and_cache() -> Result {
    let (_t, mut e) = sandbox()?;
    let v: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/real_mod_edge_cases.json"
    ))?;
    for x in v["mods"].as_array().ok_or_else(invalid)? {
        let dir = e.mods().join(x["rel_path"].as_str().ok_or_else(invalid)?);
        let m = dir.join("manifest.json");
        file(&m, x["manifest"].to_string())?;
        if x["zh_newer"] == true {
            fs::File::options()
                .write(true)
                .open(&m)?
                .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200))?
        }
        for (k, path) in [
            ("i18n_default", "i18n/default.json"),
            ("i18n_zh", "i18n/zh.json"),
            ("content_json", "content.json"),
        ] {
            if !x[k].is_null() {
                file(dir.join(path), x[k].to_string())?
            }
        }
        if x["has_config"] == true {
            file(dir.join("config.json"), "{}")?
        }
    }
    file(e.mods().join(".cache/bad/manifest.json"), "bad")?;
    for _ in 0..2 {
        let r = e.scan_mods(Default::default())?;
        assert_eq!(r.overview.counts.total_manifests, 17);
        assert_eq!(r.overview.counts.total_suites, 12);
    }
    for (n, count, mode) in [
        ("3753", 3, "overlay_translation"),
        ("5787", 2, "builtin_i18n"),
        ("7286", 2, "overlay_translation"),
        ("20599", 2, "direct_content_cn"),
        ("35049", 1, "overlay_translation"),
        ("35313", 1, "native_cn"),
        ("12369", 1, "direct_content_cn"),
    ] {
        let s = e.suite(&format!("nexus:{n}"))?;
        assert_eq!(s.component_count, count);
        assert_eq!(s.localization_mode, mode)
    }
    assert_eq!(e.suite("nexus:3753")?.missing_zh_keys, 1);
    assert_eq!(
        e.suite("uid:wildflour.AtelierChinese.CP")?
            .localization_mode,
        "standalone_translation_mod"
    );
    for k in ["Nexus:-1", "-1", "Nexus:null", "", "Nexus:????"] {
        assert!(scanner::normalize(&[k.into()], "unknown", None).1)
    }
    file(
        e.mods().join("新增/manifest.json"),
        r#"{"UniqueID":"n","UpdateKeys":[27560]}"#,
    )?;
    e.library = None;
    assert_eq!(e.suite("nexus:27560")?.primary_unique_id, "n");
    Ok(())
}
#[test]
fn toggle_cascade_and_atomic_failure() -> Result {
    let (_t, mut e) = setup()?;
    let a = e.preview_disable_impact(DisableImpactRequest {
        target_type: "component".into(),
        targets: vec!["A".into()],
    })?;
    assert_eq!(a.affected_dependents.len(), 2);
    let mut p = toggle();
    p.dry_run = true;
    assert_eq!(e.toggle_mods(p)?.changed_count, 3);
    assert!(e.mods().join("分类/A").exists());
    let job = e.toggle_mods(toggle())?.job_id;
    assert!(e.mods().join("分类/.A").is_dir());
    assert_eq!(e.suite("uid:C")?.enabled_count, 0);
    undo(&mut e, job)?;
    assert!(e.mods().join("分类/A").is_dir());
    let a = e.mods().join("分类/A");
    let b = e.mods().join("分类/.A");
    let res = e.execute(
        &[
            (a.clone(), b.clone()),
            (e.mods().join("missing"), e.mods().join("x")),
        ],
        ok,
    );
    assert!(res.is_err() && a.is_dir() && !b.exists());
    Ok(())
}
#[test]
fn manifest_dependency_flags() -> Result {
    let t = tempfile::tempdir()?;
    let path = t.path().join("manifest.json");
    file(
        &path,
        r#"{
            "UniqueID": "Example",
            "Dependencies": [
                {"UniqueID": "Bool", "IsRequired": false},
                {"UniqueID": "String", "IsRequired": "false"},
                {"UniqueID": "Upper", "IsRequired": "FALSE"},
                {"UniqueID": "Trim", "IsRequired": " FaLsE "},
                {"UniqueID": "Required", "IsRequired": " true "},
                {"UniqueID": "Default"},
                {"UniqueID": "Invalid", "IsRequired": "no"}
            ],
            "ContentPackFor": {"UniqueID": "Host", "IsRequired": "false"}
        }"#,
    )?;
    let deps = scanner::manifest(&path)?.dependencies;
    assert_eq!(
        deps.iter().map(|d| d.is_required).collect::<Vec<_>>(),
        [false, false, false, false, true, true, true, true]
    );
    assert!(deps[7].is_content_pack_for);
    Ok(())
}
#[test]
fn missing_optional_string_dependency() -> Result {
    let (_t, mut e) = sandbox()?;
    file(
        e.mods().join("Example/manifest.json"),
        r#"{"UniqueID":"Example","Dependencies":[{"UniqueID":"Optional","IsRequired":"false"}]}"#,
    )?;
    let g = e.get_dependency_graph()?;
    assert!(!g.issues.iter().any(|i| i.issue_type == "missing_required"));
    assert!(g
        .edges
        .iter()
        .any(|d| d.to_id == "Optional" && !d.is_required && d.status == "missing"));
    Ok(())
}
#[test]
fn diagnostics() -> Result {
    let (_t, mut e) = setup()?;
    add(&e, "D", "missing")?;
    file(e.mods().join("broken/manifest.json"), "{")?;
    file(
        e.mods().join("another/manifest.json"),
        r#"{"UniqueID":"B"}"#,
    )?;
    file(
        e.mods().join("translate/manifest.json"),
        r#"{"UniqueID":"汉化","Name":"Chinese Translation","MinimumApiVersion":"8","ContentPackFor":{"UniqueID":"CP"},"Dependencies":[{"UniqueID":"missing"}]}"#,
    )?;
    file(
        e.logs.join("SMAPI-latest.txt"),
        "[11:00:00 INFO SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15",
    )?;
    let mut p = toggle();
    p.cascade_dependents = false;
    e.toggle_mods(p)?;
    let g = e.get_dependency_graph()?;
    for k in [
        "disabled_required",
        "missing_required",
        "duplicate_unique_id",
        "outdated_dep",
        "broken_manifest",
        "unmet_minimum_api",
        "orphan_translation",
    ] {
        assert!(g.issues.iter().any(|x| x.issue_type == k), "{k}")
    }
    assert!(g.edges.iter().any(|x| x.is_content_pack_for));
    Ok(())
}
#[test]
fn logs() -> Result {
    let (_t, mut e) = setup()?;
    file(e.logs.join("SMAPI-latest.txt"),"[23:59:59 INFO SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15\n[00:00:00 TRACE Save Backup] Backed up to SMAPI 4.5.2 with Stardew Valley 1.6.15.zip.\n[00:00:01 INFO SMAPI] Loaded 3 mods:\n[00:00:01 INFO SMAPI] Loaded 27 content packs:\n[00:00:01 ERROR SMAPI] Skipped mods\n[00:00:01 ERROR SMAPI] - abc because requires something\n[00:00:01 ALERT B] bad\n[00:00:01 WARN A] test\n[00:00:02 DEBUG SMAPI] Mods loaded and ready!\n[00:00:03 DEBUG Profiler] 'B' took 6,970.01ms handling GameLoop.GameLaunched")?;
    let r = e.parse_smapi_log(Default::default())?;
    assert_eq!(
        (
            r.loaded_mod_count,
            r.content_pack_count,
            r.errors.len(),
            r.warnings.len(),
            r.skipped_mods.len(),
            r.total_load_ms
        ),
        (3, 27, 2, 1, 1, Some(3000))
    );
    assert_eq!(
        (r.error_count, r.warn_count, r.alert_count, r.skipped_count),
        (2, 1, 1, 1)
    );
    assert_eq!(r.alerts[0].level, "alert");
    assert_eq!(r.alerts[0].matched_suite_key.as_deref(), Some("uid:B"));
    assert_eq!(e.get_overview()?.counts.smapi_error_count, 2);
    assert_eq!(e.suite("uid:B")?.smapi_log_error_count, 0);
    assert_eq!(r.load_times_top[0].load_ms, 6970);
    assert_eq!(r.warnings[0].matched_suite_key.as_deref(), Some("uid:A"));
    assert!(r.skipped_mods[0].zh_hint.is_some());
    Ok(())
}

#[test]
fn reparse_latest_refreshes_issues_without_rescan() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    add(&e, "B", "")?;
    let latest = e.logs.join("SMAPI-latest.txt");
    file(
        &latest,
        "[10:00:00 ERROR A] old\n\
         [10:00:01 WARN A] old warning\n\
         [10:00:02 DEBUG Profiler] 'A' took 10ms",
    )?;
    let before = e.get_overview()?;
    assert_eq!(before.counts.smapi_error_count, 1);
    assert_eq!(e.suite("uid:A")?.last_load_ms, Some(10));
    // 此时新放入的 C 只有完整扫描才能发现。
    add(&e, "C", "")?;
    file(
        &latest,
        "[11:00:00 ALERT SMAPI] You can update 1 mod:\n\
         [11:00:01 ALERT A] update available\n\
         [11:00:02 ERROR B] failure\n\
         [11:00:03 FATAL B] crash\n\
         [11:00:04 WARN B] warning",
    )?;
    let report = e.parse_smapi_log(Default::default())?;
    assert_eq!(
        (report.error_count, report.alert_count, report.warn_count),
        (2, 2, 1)
    );
    let overview = e.get_overview()?;
    assert_eq!(overview.last_scan_at, before.last_scan_at);
    assert_eq!(overview.counts.total_suites, 2);
    assert_eq!(
        (
            overview.counts.smapi_error_count,
            overview.counts.smapi_warning_count
        ),
        (2, 1)
    );
    assert_eq!(overview.categories.iter().map(|c| c.issues).sum::<u64>(), 1);
    let a = e.suite("uid:A")?;
    assert_eq!(
        (
            a.smapi_log_error_count,
            a.smapi_log_warning_count,
            a.last_load_ms
        ),
        (0, 0, None)
    );
    let issues = SuiteQuery {
        has_issues_only: Some(true),
        ..Default::default()
    };
    let matches = e.list_suites(issues.clone())?;
    assert_eq!(matches.total, 1);
    let b = &matches.items[0];
    assert_eq!(b.suite_key, "uid:B");
    assert_eq!((b.smapi_log_error_count, b.smapi_log_warning_count), (2, 1));
    file(&latest, "[12:00:00 ALERT B] update available")?;
    e.parse_smapi_log(SmapiLogRequest {
        log_path: Some(txt(&latest)),
    })?;
    assert_eq!(e.get_overview()?.counts.smapi_error_count, 0);
    assert_eq!(e.list_suites(issues.clone())?.total, 0);
    let detail = e.get_suite_detail(SuiteKeyPayload {
        suite_key: "uid:B".into(),
    })?;
    assert_eq!(detail.smapi_log_entries.len(), 1);
    assert_eq!(detail.smapi_log_entries[0].level, "alert");

    let (root, cfg, logs) = (e.root.clone(), e.cfg.clone(), e.logs.clone());
    drop(e);
    let mut reopened = Engine::open(root, cfg, logs)?;
    reopened.game_running = || false;
    assert_eq!(reopened.get_overview()?.counts.smapi_error_count, 0);
    assert_eq!(reopened.lib()?.log.as_ref().unwrap().alert_count, 1);
    assert_eq!(reopened.list_suites(issues)?.total, 0);
    Ok(())
}

#[test]
fn historical_log_does_not_replace_latest() -> Result {
    let (_t, mut e) = setup()?;
    file(e.logs.join("SMAPI-latest.txt"), "[11:00:00 ERROR A] live")?;
    file(
        e.logs.join("SMAPI-latest.previous.txt"),
        "[10:00:00 ERROR B] old\n[10:00:01 ERROR B] old again",
    )?;
    assert_eq!(e.get_overview()?.counts.smapi_error_count, 1);
    let old = e.parse_smapi_log(SmapiLogRequest {
        log_path: Some("SMAPI-latest.previous.txt".into()),
    })?;
    assert_eq!(old.error_count, 2);
    assert_eq!(e.get_overview()?.counts.smapi_error_count, 1);
    assert_eq!(e.suite("uid:A")?.smapi_log_error_count, 1);
    assert_eq!(e.suite("uid:B")?.smapi_log_error_count, 0);
    Ok(())
}

#[test]
fn log_overview_without_mods_directory() -> Result {
    let (_t, mut e) = sandbox()?;
    e.cfg.public.mods_dir.clear();
    file(
        e.logs.join("SMAPI-latest.txt"),
        "[11:00:00 CRASH SMAPI] crash\n[11:00:01 ALERT SMAPI] update",
    )?;
    let r = e.parse_smapi_log(Default::default())?;
    assert_eq!((r.error_count, r.alert_count), (1, 1));
    assert_eq!(e.get_overview()?.counts.smapi_error_count, 1);
    assert!(e.library.is_none());
    Ok(())
}

#[test]
#[ignore = "仅显式调用，只读解析本机最新 SMAPI 日志"]
fn real_latest_log_read_only() -> Result {
    let r = smapi_log::parse(&config::logs().join("SMAPI-latest.txt"), &[])?;
    println!(
        "error_count={} alert_count={} warn_count={} skipped_count={}",
        r.error_count, r.alert_count, r.warn_count, r.skipped_count
    );
    Ok(())
}
#[test]
fn profiles_and_groups() -> Result {
    let (_t, mut e) = setup()?;
    let profile = e.create_profile(CreateProfileRequest {
        name: "全部".into(),
        ..Default::default()
    })?;
    assert!(e.list_exclusive_groups()?[0].is_builtin);
    let g = e.save_exclusive_group(SaveExclusiveGroupRequest {
        id: Some("farm_maps".into()),
        name: "农场地图".into(),
        member_suite_keys: vec!["uid:A".into(), "uid:B".into()],
        ..Default::default()
    })?;
    assert_eq!(g.conflict_suite_keys.len(), 2);
    let r = e.select_exclusive_option(SelectExclusiveOptionRequest {
        group_id: g.id.clone(),
        selected_suite_key: Some("uid:B".into()),
        dry_run: false,
    })?;
    assert_eq!(
        e.list_exclusive_groups()?[0].active_suite_key.as_deref(),
        Some("uid:B")
    );
    assert!(r.job_id.is_some());
    let mut p = SwitchProfileRequest {
        profile_id: profile.id.clone(),
        dry_run: true,
    };
    assert_eq!(e.switch_profile(p.clone())?.enabled_count, 1);
    p.dry_run = false;
    let r = e.switch_profile(p)?;
    assert_eq!(r.unchanged_count, 2);
    undo(&mut e, r.job_id)?;
    assert!(e.mods().join("分类/.A").is_dir());
    let result = e.create_playthrough_profile(CreatePlaythroughRequest {
        name: "新农场".into(),
        clone_from_profile_id: Some(profile.id),
        exclusive_selections: HashMap::from([(g.id, Some("uid:A".into()))]),
        activate_now: true,
        ..Default::default()
    })?;
    assert!(result.profile.is_active && result.switch_report.is_some());
    assert!(e.mods().join("分类/.B").exists());
    assert_eq!(result.profile.enabled_count, 2);
    Ok(())
}
#[test]
fn config_and_avatars() -> Result {
    let (t, mut e) = setup()?;
    let dir = e.mods().join("分类/A");
    let image = include_bytes!("../icons/32x32.png");
    file(dir.join("preview.png"), image)?;
    let original = "{/*ok*/\"UseIt\":true,}";
    file(dir.join("config.json"), original)?;
    file(
        dir.join("i18n/zh.json"),
        r#"{"gmcm.useit.title":"启用","config.useit.tooltip":"说明"}"#,
    )?;
    let key = "uid:A".to_string();
    let res = e.get_mod_configs(SuiteKeyPayload {
        suite_key: key.clone(),
    })?;
    let f = &res.configs[0].fields[0];
    assert_eq!(f.label_zh.as_deref(), Some("启用"));
    assert_eq!(f.desc_zh.as_deref(), Some("说明"));
    let saved = e.save_mod_config(SaveModConfigRequest {
        unique_id: "A".into(),
        entries: Some(HashMap::from([("UseIt".into(), json!(false))])),
        raw_json: None,
    })?;
    assert!(saved.has_backup && saved.fields[0].value == false);
    assert_eq!(
        e.restore_mod_config_backup(UniqueIdPayload {
            unique_id: "A".into()
        })?
        .raw_json,
        original
    );
    assert!(e.get_avatar_batch(SuiteKeysPayload {
        suite_keys: vec![key.clone()]
    })?[&key]
        .starts_with("data:image/png;base64,"));
    let src = t.path().join("img.png");
    file(&src, image)?;
    for (source_path, kind) in [(Some(txt(src)), "custom"), (None, "local_mod_image")] {
        assert_eq!(
            e.set_suite_avatar(SetSuiteAvatarRequest {
                suite_key: key.clone(),
                source_path
            })?
            .source,
            kind
        )
    }
    Ok(())
}
#[test]
fn move_trash_restore() -> Result {
    let (_t, mut e) = setup()?;
    let j = e.toggle_mods(toggle())?;
    e.move_suite_category(MoveCategoryRequest {
        suite_key: "uid:A".into(),
        target_category: "新分类".into(),
    })?;
    assert!(e.mods().join("新分类/.A").exists());
    let m = e.list_jobs()?[0].job_id.clone();
    undo(&mut e, Some(m))?;
    let p = UninstallRequest {
        suite_keys: vec!["uid:A".into()],
        ..Default::default()
    };
    e.uninstall_suites(p.clone())?;
    assert!(!e.mods().join("分类/.A").exists());
    e.restore_trash(TrashIdPayload {
        trash_id: e.list_trash()?[0].trash_id.clone(),
    })?;
    assert!(e.mods().join("分类/.A").exists());
    let r = e.uninstall_suites(p)?;
    undo(&mut e, Some(r.job_id))?;
    undo(&mut e, j.job_id)?;
    Ok(())
}
#[test]
fn saves() -> Result {
    let (t, e) = sandbox()?;
    let path = t.path().join("Saves/player_1/SaveGameInfo");
    file(&path,"<Farmer><name>甲</name><farmName>山谷</farmName><stats><daysPlayed>33</daysPlayed></stats><gameVersion>1.6</gameVersion></Farmer>")?;
    let s = e.list_saves()?.remove(0);
    assert_eq!(s.days_played, Some(33));
    assert_eq!(s.farm_name, "山谷");
    let b = e.backup_save(BackupSaveRequest {
        save_folder: s.folder_name,
        ..Default::default()
    })?;
    file(&path, "<Farmer/>")?;
    e.restore_save_backup(SaveBackupIdPayload {
        backup_id: b.backup_id,
    })?;
    assert_eq!(e.list_saves()?[0].backup_count, 2);
    assert_eq!(e.list_saves()?[0].days_played, Some(33));
    Ok(())
}
#[test]
fn archives_install_rollback() -> Result {
    let (t, mut e) = setup()?;
    let d = t.path().join("input/A/A");
    let a = e.mods().join("分类/A");
    file(
        d.join("manifest.json"),
        r#"{"UniqueID":"A","Version":"2.0"}"#,
    )?;
    file(d.join("config.json"), "{}")?;
    file(a.join("config.json"), "{\"flag\":true}")?;
    file(a.join("i18n/zh.json"), r#"{"x":"原","y":"保留"}"#)?;
    file(d.join("i18n/zh.json"), r#"{"x":"新"}"#)?;
    let zip = t.path().join("test.zip");
    staging::zip_tree(&t.path().join("input"), &zip)?;
    let i = e.stage(&zip, None, None)?;
    assert!(i.nested_flattened);
    assert_eq!(i.role, "base_update");
    let mut p = ApplyStagingRequest {
        stage_ids: vec![i.stage_id],
        i18n_strategy: "merge_missing".into(),
        dry_run: true,
        ..Default::default()
    };
    assert!(e.apply_staging(p.clone())?.backup_path.is_none());
    p.dry_run = false;
    let r = e.apply_staging(p)?;
    assert_eq!(r.installed_count, 1);
    assert!(a.join("manifest.json").is_file());
    assert!(!a.join("A").exists());
    assert_eq!(jsonc::read(a.join("config.json"))?["flag"], true);
    assert_eq!(
        jsonc::read(a.join("i18n/zh.json"))?,
        json!({"x":"新","y":"保留"})
    );
    undo(&mut e, Some(r.job_id))?;
    assert_eq!(jsonc::read(a.join("i18n/zh.json"))?["x"], "原");
    assert_eq!(e.suite("uid:A")?.installed_version, "1.0");
    Ok(())
}
#[test]
fn slips_and_merge() -> Result {
    let (t, _e) = sandbox()?;
    let path = t.path().join("slip.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path)?);
    zip.start_file("../escape", zip::write::SimpleFileOptions::default())
        .map_err(staging::archive)?;
    zip.write_all(b"x")?;
    zip.finish().map_err(staging::archive)?;
    assert_eq!(
        staging::extract(&path, &t.path().join("out"), "")
            .expect_err("拒绝穿越")
            .error,
        "PATH_TRAVERSAL"
    );
    assert!(!t.path().join("escape").exists());
    for x in [
        "..",
        "C:/fail",
        "/fail",
        "a\\..\\fail",
        "file:stream",
        "NUL.txt",
    ] {
        assert!(checked(t.path(), x).is_err())
    }
    let old = json!({"a":1,"b":2});
    let new = json!({"b":3,"c":4});
    assert_eq!(
        installer::merge(&old, &new, "merge_missing")?,
        json!({"a":1,"b":3,"c":4})
    );
    assert_eq!(
        installer::merge(&old, &new, "prefer_vault")?,
        json!({"a":1,"b":2,"c":4})
    );
    assert_eq!(installer::merge(&old, &new, "keep_new")?, new);
    Ok(())
}
#[test]
fn running_guard() -> Result {
    let (_t, mut e) = setup()?;
    e.game_running = || true;
    assert_eq!(
        e.toggle_mods(toggle())
            .expect_err("游戏运行时拒绝启停")
            .error,
        "GAME_RUNNING"
    );
    assert_eq!(
        e.save_mod_config(Default::default())
            .expect_err("拒绝配置写入")
            .error,
        "GAME_RUNNING"
    );
    assert_eq!(
        e.restore_save_backup(Default::default())
            .expect_err("拒绝恢复")
            .error,
        "GAME_RUNNING"
    );
    assert!(e.mods().join("分类/A").is_dir());
    Ok(())
}
#[test]
fn protocols() -> Result {
    assert!(nexus_client::chinese("ZH pack"));
    assert!(!nexus_client::chinese("Russian Translation"));
    assert_eq!(nxm::parse("nxm://stardewvalley/mods/123/files/456")?.1, 456);
    assert!(nxm::parse("nxm://other/mods/123/files/456").is_err());
    let mut c = ModComponent {
        unique_id: "Test".into(),
        installed_version: "1.0".into(),
        ..Default::default()
    };
    let v = smapi_client::payload(&[&mut c], &(Some("1.6".into()), Some("4.5".into())));
    assert_eq!(v["Mods"][0]["InstalledVersion"], "1.0");
    assert_eq!(v["IncludeExtendedMetadata"], true);
    let (_t, mut e) = setup()?;
    assert_eq!(
        e.download_nexus_premium(Default::default())
            .expect_err("免费用户拦截")
            .error,
        "PREMIUM_REQUIRED"
    );
    Ok(())
}
#[test]
fn contract_registration() {
    let src = include_str!("lib.rs");
    let handlers = src
        .split_once("generate_handler![")
        .expect("命令清单")
        .1
        .split(']')
        .next()
        .expect("命令");
    let spec = include_str!("../../docs/IPC_CONTRACT.md");
    assert_eq!(
        handlers.split(',').filter(|s| !s.trim().is_empty()).count(),
        71
    );
    for row in spec.lines().filter(|l| l.starts_with("| ")) {
        let Some(names) = row.split('|').nth(1) else {
            continue;
        };
        for name in names.split('`').skip(1).step_by(2) {
            assert!(handlers.split(',').any(|x| x.trim() == name), "{name}")
        }
    }
}

fn cp(e: &Engine, rel: &str, changes: Value) -> Result {
    let dir = e.mods().join(rel);
    let name = rel.rsplit('/').next().unwrap_or_default();
    file(
        dir.join("manifest.json"),
        json!({
            "Name": name, "UniqueID": format!("test.{name}"),
            "ContentPackFor": {"UniqueID":"Pathoschild.ContentPatcher"}
        })
        .to_string(),
    )?;
    file(
        dir.join("content.json"),
        json!({"Changes":changes}).to_string(),
    )
}

fn expect_candidates(e: &mut Engine, kind: &str, expected: &[(&str, f64)]) -> Result {
    let hits = candidates(e, kind)?;
    let got: Vec<_> = hits
        .iter()
        .map(|hit| (hit.display_name.as_str(), hit.confidence))
        .collect();
    assert_eq!(got, expected, "{kind}");
    Ok(())
}

#[test]
fn exclusive_groups_seed_once_and_preserve_user_changes() -> Result {
    let (_t, mut e) = sandbox()?;
    let groups = e.list_exclusive_groups()?;
    assert_eq!(groups.len(), 3);
    for (id, name, icon) in [
        ("farm_maps", "农场地图", "map"),
        ("greenhouses", "温室地图", "home"),
        ("ui_themes", "UI 美化", "palette"),
    ] {
        let g = groups.iter().find(|g| g.id == id).ok_or_else(invalid)?;
        assert_eq!((g.name.as_str(), g.icon.as_str()), (name, icon));
        assert!(g.allow_none && g.member_suite_keys.is_empty());
        assert_eq!(g.is_builtin, id == "farm_maps");
        let deleted = e.delete_exclusive_group(ExclusiveGroupIdPayload {
            group_id: id.into(),
        });
        assert_eq!(deleted.is_err(), g.is_builtin);
    }
    assert_eq!(e.list_exclusive_groups()?.len(), 1);
    let mut reopened = Engine::open(e.root.clone(), e.cfg.clone(), e.logs.clone())?;
    assert_eq!(reopened.list_exclusive_groups()?.len(), 1);

    // 模拟旧库中用户已创建同 ID 的分组。
    e.save_exclusive_group(SaveExclusiveGroupRequest {
        id: Some("greenhouses".into()),
        name: "我的温室".into(),
        ..Default::default()
    })?;
    e.db.del("meta", "seeded_extra_exclusive_groups")?;
    let upgraded = e.list_exclusive_groups()?;
    assert_eq!(upgraded.len(), 3);
    assert!(upgraded
        .iter()
        .any(|g| g.id == "greenhouses" && g.name == "我的温室"));
    Ok(())
}

#[test]
fn exclusive_map_slots_and_actions() -> Result {
    let (_t, mut e) = sandbox()?;
    for (rel, action, target) in [
        ("普通/Z Farm", "Load", "Maps/Farm"),
        ("普通/A Farm", "LoAd", r"Maps\{{Farm}}"),
        ("普通/B Farm", "Load", "maps/Farm_FourCorners"),
        ("普通/Additional", "EditData", " Data/AdditionalFarms "),
        ("普通/Multi", "EditMap", "Maps/Custom_IslandFarm"),
        ("[1]农场地图/Farms", "Include", ""),
        ("[1]农场地图/Greenhouse", "Load", "Maps/Greenhouse"),
        ("[1]农场地图/FarmHouse", "Load", "Maps/FarmHouse"),
        ("[1]农场地图/FarmCave", "Load", "Maps/FarmCave"),
        ("[1]农场地图/Cellar", "Load", "Maps/Cellar"),
        ("[1]农场地图/Junimo Glades", "EditData", "Data/Buildings"),
        ("普通/Story", "EditData", "Data/Events/Farm"),
        ("普通/Patch", "EditMap", "Maps/Farm"),
        ("普通/Picture", "EditImage", "Maps/Greenhouse"),
        ("[1]PIF/Indoor", "Load", "Maps/Farm"),
        ("普通/Conflict", "Load", "Maps/Farm, Maps/FarmHouse2"),
        ("普通/Unrelated", "Load", "Maps/FarmAnimals"),
    ] {
        cp(&e, rel, json!([{"Action":action,"Target":target}]))?;
    }
    cp(
        &e,
        "普通/Transport",
        json!([
            {"Action":"EditMap","Target":"Maps/Custom_MyFarm","MapTiles":[{}]},
            {"Action":"EditMap","Target":"Maps/Custom_SummitFarm","AddWarps":["0 1 Farm 1 1"]}
        ]),
    )?;
    expect_candidates(
        &mut e,
        "farm_map",
        &[
            ("A Farm", 0.95),
            ("B Farm", 0.95),
            ("Z Farm", 0.95),
            ("Additional", 0.88),
            ("Farms", 0.82),
            ("Multi", 0.82),
        ],
    )?;
    assert_eq!(
        candidates(&mut e, "farm_map")?[0].reason,
        "整图覆盖原版农场 (Maps/{{Farm}}，强互斥)"
    );
    expect_candidates(&mut e, "greenhouse", &[("Greenhouse", 0.95)])?;
    expect_candidates(
        &mut e,
        "interior",
        &[
            ("Cellar", 0.95),
            ("Conflict", 0.95),
            ("FarmCave", 0.95),
            ("FarmHouse", 0.95),
        ],
    )?;
    assert!(candidates(&mut e, "unknown").is_err());
    Ok(())
}

#[test]
fn exclusive_rejects_dll_framework_translation_at_and_free_text() -> Result {
    let (_t, mut e) = sandbox()?;
    let all = json!([
        {"Action":"Load","Target":"Maps/Farm, Maps/Greenhouse, Maps/FarmCave, Buildings/houses, Portraits/Leah, LooseSprites/Cursors, Maps/MenuTiles, Maps/Paths, Maps/spring_outdoorsTileSheet"},
    ]);
    for rel in [
        "[1]前置/Framework",
        "普通/Atelier Cauldron Chinese Translation Pack",
        "普通/[AT] UI",
        "普通/.(AT) Buildings",
    ] {
        cp(&e, rel, all.clone())?;
    }
    cp(
        &e,
        "普通/Farm 汉化",
        json!([{"Action":"Load","Target":"Maps/Farm"}]),
    )?;
    for name in ["Farm Type Manager (FTM)", "UI Info Suite 2", "AT textures"] {
        let rel = format!("普通/{name}");
        cp(&e, &rel, all.clone())?;
        let mut manifest = json!({"Name":name,"UniqueID":name,"Dependencies":[{"UniqueID":"Pathoschild.ContentPatcher"}]});
        if name == "AT textures" {
            manifest["ContentPackFor"] = json!({"UniqueID":"PeacefulEnd.AlternativeTextures"});
        } else {
            manifest["EntryDll"] = json!("utility.dll");
        }
        file(
            e.mods().join(rel).join("manifest.json"),
            manifest.to_string(),
        )?;
    }
    cp(&e, "普通/Dialogue", json!([]))?;
    file(
        e.mods().join("普通/Dialogue/content.json"),
        r#"{
        // "Action":"Load","Target":"Maps/Farm"
        "Changes":[{"Action":"EditData","Target":"Data/Events/Farm",
            "Entries":{"1":"农场 Maps/Farm LooseSprites/Cursors Buildings/houses Portraits/Leah"},
            "When":{"Target":"Maps/Greenhouse"}}],
        "Other":[{"Action":"Load","Target":"Maps/Farm"}]
    }"#,
    )?;
    for kind in PRESETS {
        expect_candidates(&mut e, kind, &[])?;
    }
    Ok(())
}

#[test]
fn exclusive_ui_recolor_portrait_and_building() -> Result {
    let (_t, mut e) = sandbox()?;
    for (rel, target) in [
        ("普通/Menus", "LooseSprites/Cursors, LooseSprites/Billboard"),
        (
            "普通/Vanilla Tweaks",
            "LooseSprites/Cursors, loosesprites/cursors",
        ),
        ("普通/Retro UI", "LooseSprites/Font_Chinese"),
        ("普通/Interface", ""),
        (
            "普通/Scenery",
            "Maps/summer_outdoorsTileSheet, TerrainFeatures/grass",
        ),
        ("普通/Autumn Recolour", "Maps/paths"),
        ("普通/Earthy", ""),
        (
            "普通/Villagers",
            "Portraits/Leah_winter, Portraits/Leah_beach, Portraits/Abigail, Portraits/Robin",
        ),
        ("普通/Farmer", "aedenthorn.FarmerPortraits/Portrait"),
        (
            "普通/Eli and Dylan",
            "Portraits/Eli, Portraits/Dylan, Portraits/Leah_Custom",
        ),
        ("[1]里村/New NPC", "Portraits/Abigail"),
        (
            "[1]SVE/Jas Redraw",
            "Portraits/Jas_spring, Portraits/Jas_makeup",
        ),
        ("普通/New faces", "Portraits/Alex,Portraits/Sam_FlowerDance"),
        ("普通/A House", "Buildings/houses"),
        ("普通/B Barn", "Maps/Barn"),
        ("普通/C Barns", "Maps/Barn1, Maps/Barn2"),
        ("普通/D Stables", "Buildings/Stable, Buildings/Well"),
        ("普通/Mail", "Buildings/Mailbox"),
        ("普通/Town Buildings", "Maps/{{season}}_town"),
        ("普通/Other", "Maps/summer_town"),
    ] {
        cp(&e, rel, json!([{"action":"EditImage","target":target}]))?;
    }
    cp(
        &e,
        "[1]SVE/Romanceable Rasmodia",
        json!([{"Action":"EditImage","Target":"LooseSprites/Cursors, LooseSprites/JunimoNote","ToArea":{"Width":32,"Height":32}}]),
    )?;
    expect_candidates(
        &mut e,
        "ui_theme",
        &[("Menus", 0.95), ("Retro UI", 0.95), ("Interface", 0.82)],
    )?;
    expect_candidates(
        &mut e,
        "recolor",
        &[
            ("Autumn Recolour", 0.95),
            ("Scenery", 0.95),
            ("Earthy", 0.85),
        ],
    )?;
    expect_candidates(
        &mut e,
        "portrait",
        &[
            ("Villagers", 0.95),
            ("Farmer", 0.90),
            ("Jas Redraw", 0.78),
            ("New faces", 0.78),
        ],
    )?;
    assert!(candidates(&mut e, "portrait")?[0]
        .reason
        .contains("命中 3 位"));
    expect_candidates(
        &mut e,
        "building",
        &[
            ("A House", 0.95),
            ("B Barn", 0.95),
            ("C Barns", 0.95),
            ("D Stables", 0.95),
            ("Mail", 0.82),
            ("Town Buildings", 0.82),
        ],
    )?;
    Ok(())
}

#[test]
fn exclusive_includes_are_local_one_level_and_bounded() -> Result {
    let (_t, mut e) = sandbox()?;
    let farm = r#"{"Changes":[{"Action":"Load","Target":"Maps/Farm"}]}"#;
    cp(
        &e,
        "普通/Valid",
        json!([{"Action":"Include","FromFile":r"missing.json, .\data\FarmData.json"}]),
    )?;
    file(
        e.mods().join("普通/Valid/data/FarmData.json"),
        r#"{"Changes":[/* 注释 */{"Action":"EditData","Target":"Data/AdditionalFarms"},]}"#,
    )?;
    cp(
        &e,
        "普通/Bounds",
        json!([
            {"Action":"Include","FromFile":"../outside.json, {{Season}}.json, parent.json, large.json"},
            {"Action":"Include","FromFile":"{{Random: missing.json, child.json, other.json}}"}
        ]),
    )?;
    file(e.mods().join("普通/outside.json"), farm)?;
    let dir = e.mods().join("普通/Bounds");
    file(dir.join("{{Season}}.json"), farm)?;
    file(
        dir.join("parent.json"),
        r#"{"Changes":[{"Action":"Include","FromFile":"child.json"}]}"#,
    )?;
    file(dir.join("child.json"), farm)?;
    file(
        dir.join("large.json"),
        format!("{farm}{}", " ".repeat(2 * 1024 * 1024)),
    )?;
    let changes: Vec<_> = (1..=13)
        .map(|i| json!({"Action":"Include","FromFile":format!("{i}.json")}))
        .collect();
    cp(&e, "普通/Limit", json!(changes))?;
    for i in 1..=13 {
        let data = match i {
            13 => r#"{"Changes":[{"Action":"Load","Target":"Portraits/Sam"}]}"#,
            12 => r#"{"Changes":[{"Action":"Load","Target":"Maps/Greenhouse"}]}"#,
            _ => "{}",
        };
        file(e.mods().join(format!("普通/Limit/{i}.json")), data)?;
    }
    expect_candidates(&mut e, "farm_map", &[("Valid", 0.88)])?;
    expect_candidates(&mut e, "greenhouse", &[("Limit", 0.95)])?;
    expect_candidates(&mut e, "portrait", &[])?;
    Ok(())
}

fn mods_snapshot(mods: &Path) -> AppResult<BTreeMap<PathBuf, (u64, std::time::SystemTime)>> {
    walkdir::WalkDir::new(mods)
        .follow_links(false)
        .into_iter()
        .map(|r| {
            let p = r.map_err(staging::archive)?.into_path();
            let m = p.symlink_metadata()?;
            Ok((p, (m.len(), m.modified()?)))
        })
        .collect()
}

const PRESETS: [&str; 7] = [
    "farm_map",
    "greenhouse",
    "interior",
    "ui_theme",
    "recolor",
    "portrait",
    "building",
];

fn candidates(e: &mut Engine, kind: &str) -> AppResult<Vec<ExclusiveCandidate>> {
    let results = e.suggest_exclusive_candidates(SuggestExclusiveRequest {
        preset_kind: kind.into(),
    })?;
    assert!(results
        .windows(2)
        .all(|pair| pair[0].confidence > pair[1].confidence
            || (pair[0].confidence == pair[1].confidence
                && pair[0].display_name <= pair[1].display_name)));
    Ok(results)
}

#[test]
#[ignore = "仅在 TiSu 显式调用，只读核对七类互斥候选"]
fn real_exclusive_read_only() -> Result {
    let (_t, mut e) = sandbox()?;
    let mods = Path::new(r"D:\steam\steamapps\common\Stardew Valley\Mods");
    assert!(mods.is_dir() && !e.root.starts_with(mods));
    let before = mods_snapshot(mods)?;
    e.cfg.public.mods_dir = txt(mods);
    let suites = &e.lib()?.suites;
    println!(
        "suites={} manifests={}",
        suites.len(),
        suites.iter().map(|s| s.components.len()).sum::<usize>()
    );
    let mut unexpected = vec![];
    for kind in PRESETS {
        let hits = candidates(&mut e, kind)?;
        println!("{kind} ({})", hits.len());
        for hit in hits {
            println!(
                "  {:.2} {} | {} | {}",
                hit.confidence, hit.display_name, hit.category, hit.reason
            );
            let suite = e.suite(&hit.suite_key)?;
            if suite.priority_tier == "framework"
                || suite.localization_mode == "standalone_translation_mod"
                || suite.components.iter().any(|c| {
                    matches!(
                        c.unique_id.to_ascii_lowercase().as_str(),
                        "esca.farmtypemanager"
                            | "flashshifter.stardewvalleyexpandedcp"
                            | "rafseazz.rsvcp"
                    ) || re!("(?i)atelier cauldron chinese translation").is_match(&c.name)
                        || (kind == "ui_theme"
                            && re!(
                                "(?i)romanceable rasmodia|ui info suite|vanilla tweaks - farming"
                            )
                            .is_match(&c.name))
                        || (kind == "farm_map"
                            && re!("(?i)sunberry village|integrated minecarts").is_match(&c.name))
                        || (kind == "building"
                            && (re!(r"(?i)^\.*(?:\[AT\]|\(AT\))").is_match(&c.folder_name)
                                || c.dependencies.iter().any(|d| {
                                    d.is_content_pack_for
                                        && d.unique_id
                                            .eq_ignore_ascii_case("PeacefulEnd.AlternativeTextures")
                                })))
                })
            {
                unexpected.push((kind, hit.display_name));
            }
        }
    }
    let after = mods_snapshot(mods)?;
    assert!(before == after);
    println!("unchanged paths+size+mtime={}", after.len());
    assert!(unexpected.is_empty(), "{unexpected:?}");
    Ok(())
}

#[test]
#[ignore = "仅在 TiSu 显式调用，只读扫描真实 Mods 和日志"]
fn real_read_only() -> Result {
    let (_t, mut e) = sandbox()?;
    let game = Path::new(r"D:\steam\steamapps\common\Stardew Valley");
    let mods = game.join("Mods");
    e.game_running = ops::running;
    e.logs = config::logs();
    e.cfg.public.mods_dir = txt(&mods);
    e.cfg.public.game_dir = txt(game);
    assert!(mods.is_dir() && !e.root.starts_with(&mods));
    let before = mods_snapshot(&mods)?;
    for phase in ["cold", "warm"] {
        let r = e.scan_mods(Default::default())?;
        let l = e.lib()?;
        let log = l.log.as_ref().ok_or_else(invalid)?;
        let missing: Vec<_> = l
            .graph
            .issues
            .iter()
            .filter(|i| i.issue_type == "missing_required")
            .map(|i| i.target_id.as_deref().unwrap_or_default())
            .collect();
        println!("{phase} missing_required={} {missing:?}", missing.len());
        for x in l
            .graph
            .issues
            .iter()
            .filter(|x| x.issue_type == "broken_manifest")
        {
            println!("broken {} {}", x.mod_name, x.message);
        }
        assert!(!log
            .game_version
            .as_deref()
            .unwrap_or_default()
            .ends_with('.'));
        println!("{phase} ms={} manifests={} suites={} broken={} disabled={} loaded={} packs={} errors={} warnings={} skipped={} load_ms={:?} timings={} game={:?} api={:?}",r.scan_ms,r.overview.counts.total_manifests,l.suites.len(),l.graph.issues.iter().filter(|i|i.issue_type=="broken_manifest").count(),r.overview.counts.disabled_suites,log.loaded_mod_count,log.content_pack_count,log.errors.len(),log.warnings.len(),log.skipped_mods.len(),log.total_load_ms,log.load_times_top.len(),l.versions.0,l.versions.1);
    }
    let after = mods_snapshot(&mods)?;
    assert!(before == after);
    println!("unchanged paths+size+mtime={}", after.len());
    Ok(())
}

#[test]
fn vault_diff_edit_and_direct_guard() -> Result {
    let (t, mut e) = setup()?;
    let a = e.mods().join("分类/A");
    file(a.join("i18n/default.json"), r#"{"hi":"Hi"}"#)?;
    file(a.join("i18n/zh.json"), r#"{"hi":"你好"}"#)?;
    e.create_vault_snapshot(VaultSnapshotRequest {
        label: "更新前".into(),
    })?;
    file(
        a.join("i18n/default.json"),
        r#"{"hi":"Hello","other":"Other"}"#,
    )?;
    let get = || SuiteKeyPayload {
        suite_key: "uid:A".into(),
    };
    let diff = e.get_i18n_diff(get())?;
    assert_eq!(
        (
            diff.components[0].changed_en_keys,
            diff.components[0].missing_keys
        ),
        (1, 1)
    );
    e.update_i18n_entry(UpdateI18nEntryRequest {
        unique_id: "A".into(),
        file: "i18n/zh.json".into(),
        key: "other".into(),
        value: "其他".into(),
    })?;
    assert_eq!(e.get_i18n_diff(get())?.components[0].missing_keys, 0);
    file(e.mods().join("分类/B/content.json"), r#"{"text":"中文"}"#)?;
    let src = t.path().join("update");
    file(
        src.join("B/manifest.json"),
        r#"{"Name":"B","UniqueID":"B","Version":"2"}"#,
    )?;
    let zip = t.path().join("update.zip");
    staging::zip_tree(&src, &zip)?;
    e.library = None;
    let item = e.stage(&zip, None, None)?;
    assert!(item.direct_cn_warning);
    let err = e
        .apply_staging(ApplyStagingRequest {
            stage_ids: vec![item.stage_id],
            ..Default::default()
        })
        .expect_err("拒绝直改覆盖");
    assert_eq!(err.error, "DIRECT_CN_GUARD");
    assert!(e.mods().join("分类/B/content.json").is_file());
    Ok(())
}
#[test]
fn new_and_overlay_install() -> Result {
    let (t, mut e) = setup()?;
    let src = t.path().join("overlay");
    file(src.join("A/i18n/zh.json"), r#"{"name":"名字"}"#)?;
    let zip = t.path().join("overlay.zip");
    staging::zip_tree(&src, &zip)?;
    let overlay = e.stage(&zip, None, None)?;
    assert_eq!(overlay.role, "overlay_translation");
    let src = t.path().join("new");
    file(src.join("wrap/D/manifest.json"), r#"{"UniqueID":"D"}"#)?;
    let zip = t.path().join("new.zip");
    staging::zip_tree(&src, &zip)?;
    let new = e.stage(&zip, Some("新分类".into()), None)?;
    let r = e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![new.stage_id, overlay.stage_id],
        i18n_strategy: "merge_missing".into(),
        ..Default::default()
    })?;
    assert_eq!(r.results[0].role, "overlay_translation");
    assert_eq!(r.installed_count, 2);
    assert!(e.mods().join("新分类/D/manifest.json").is_file());
    assert!(e.mods().join("分类/A/i18n/zh.json").is_file());
    undo(&mut e, Some(r.job_id))?;
    assert!(!e.mods().join("新分类/D").exists() && !e.mods().join("分类/A/i18n/zh.json").exists());
    Ok(())
}
#[test]
fn pairing_states_and_queue() -> Result {
    let (_t, mut e) = setup()?;
    let mut s = e.suite("uid:A")?;
    assert_eq!(catalog::status(&s), "untracked");
    s.latest_version = Some("1.0".into());
    assert_eq!(catalog::status(&s), "up_to_date");
    s.has_base_update = true;
    assert_eq!(catalog::status(&s), "base_only_update");
    let mut t = e.save_pairing(SavePairingRequest {
        suite_key: s.suite_key.clone(),
        source_type: "custom".into(),
        source_id: "custom".into(),
        translation_kind: "custom_url".into(),
        installed_version: Some("1".into()),
        ..Default::default()
    })?;
    s.translation_pairings = vec![t.clone()];
    assert_eq!(catalog::status(&s), "translation_lagging");
    t.latest_version = Some("2".into());
    s.translation_pairings = vec![t.clone()];
    assert_eq!(catalog::status(&s), "both_updatable_synced");
    s.has_base_update = false;
    assert_eq!(catalog::status(&s), "translation_only_update");
    s.has_base_update = true;
    s.direct_cn_risk = true;
    assert_eq!(catalog::status(&s), "direct_cn_warning");
    let result = e.import_pairings(ImportPairingsRequest {
        json_content: json!([t]).to_string(),
    })?;
    assert_eq!(result.updated, 1);
    assert_eq!(e.get_update_queue()?.total, 1);
    Ok(())
}
#[test]
#[ignore = "仅显式验证公开接口，不读取本机密钥或真实模组"]
fn public_metadata() -> Result {
    let (_t, mut e) = sandbox()?;
    let src = e.mods().join("ContentPatcher/manifest.json");
    file(
        src,
        r#"{"Name":"Content Patcher","UniqueID":"Pathoschild.ContentPatcher","Version":"2.8.0","UpdateKeys":["Nexus:1915"]}"#,
    )?;
    file(
        e.logs.join("SMAPI-latest.txt"),
        "[11:00:00 INFO SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15",
    )?;
    let scan = e.scan_mods(ScanRequest {
        check_remote: true,
        check_smapi: true,
        check_paired_translations: false,
    })?;
    let suite = e.suite("nexus:1915")?;
    println!(
        "smapi={:?} latest={:?} thumbnail={} file={}",
        scan.overview.smapi_latest_version,
        suite.latest_version,
        suite.thumbnail_url.is_some(),
        suite.base_direct_file_url.is_some()
    );
    assert!(
        suite.thumbnail_url.is_some()
            && suite.latest_version.is_some()
            && suite.base_direct_file_url.is_some()
    );
    let r = e.sync_nexus_thumbnails(SyncThumbnailsRequest {
        suite_keys: None,
        download_local_cache: true,
    })?;
    assert_eq!(r.downloaded_files, 1);
    let d = e.discover_pairings(SuiteKeyPayload {
        suite_key: suite.suite_key,
    })?;
    println!("Chinese candidates={}", d.candidates.len());
    Ok(())
}

#[test]
fn native_seven_zip_and_symlink_rejection() -> Result {
    let (t, mut e) = setup()?;
    let src = t.path().join("seven");
    file(
        src.join("A/manifest.json"),
        r#"{"UniqueID":"A","Version":"3"}"#,
    )?;
    let path = t.path().join("mod.7z");
    sevenz_rust2::compress_to_path(src, &path).map_err(staging::archive)?;
    assert_eq!(e.stage(&path, None, None)?.role, "base_update");
    let zip = t.path().join("link.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&zip)?);
    writer
        .add_symlink(
            "unsafe",
            "../outside",
            zip::write::SimpleFileOptions::default(),
        )
        .map_err(staging::archive)?;
    writer.finish().map_err(staging::archive)?;
    assert_eq!(
        e.stage(&zip, None, None).expect_err("拒绝链接").error,
        "PATH_TRAVERSAL"
    );
    Ok(())
}
