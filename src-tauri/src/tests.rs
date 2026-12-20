use super::*;
#[path = "audit_tests.rs"]
mod audit;
#[path = "localization_tests.rs"]
mod localization;
#[path = "move_journal_tests.rs"]
mod move_journal_tests;
#[path = "redirect_tests.rs"]
mod redirects;
#[path = "scheduler_tests.rs"]
mod scheduling;
#[path = "update_flow_tests.rs"]
mod update_flow_suite;
#[path = "v131_tests.rs"]
mod v131;
#[path = "v14_tests.rs"]
mod v14;
#[path = "v15_tests.rs"]
mod v15;
#[path = "v15_launch_tests.rs"]
mod v15_launch;
#[path = "v15_save_tests.rs"]
mod v15_save;
#[path = "v16_boot_tests.rs"]
mod v16_boot;
#[path = "v16_fix_tests.rs"]
mod v16_fix;
#[path = "v16_saveguard_tests.rs"]
mod v16_saveguard;
use std::io::Write;
type Result = AppResult<()>;
pub(super) fn sandbox() -> AppResult<(tempfile::TempDir, Engine)> {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    for dir in ["Mods", "Saves", "logs", "Downloads"] {
        fs::create_dir(p.join(dir))?
    }
    let mut cfg = config::Config::new(DetectedPaths {
        mods_dir: Some(txt(p.join("Mods"))),
        saves_dir: Some(txt(p.join("Saves"))),
        game_dir: Some(txt(p)),
        ..Default::default()
    });
    // 直接注入每例独立的 SDV_MM_DATA_DIR，避免并行测试修改进程全局环境。
    cfg.public.downloads_dir = txt(p.join("Downloads"));
    let root = config::data_dir(&p.join("test.exe"), Some(p.join("isolated/data")));
    let mut e = Engine::open(root, cfg, p.join("logs"))?;
    e.game_running = || false;
    Ok((tmp, e))
}
/// 实机只读测试用的本机目录，全部来自环境变量，没设置就跳过（返回 None）。
/// - `SDV_REAL_DATA_DIR`：模组管家的便携数据目录（exe 同级的 `data/`）
/// - `SDV_REAL_GAME_DIR`：星露谷游戏根目录（里面有 `Mods/`）
pub(crate) fn real_env_dir(var: &str) -> Option<PathBuf> {
    match std::env::var_os(var).filter(|v| !v.is_empty()) {
        Some(v) => Some(PathBuf::from(v)),
        None => {
            eprintln!("跳过：未设置环境变量 {var}");
            None
        }
    }
}
fn file(p: impl AsRef<Path>, data: impl AsRef<[u8]>) -> Result {
    // 测试落盘走 long_path，按原名创建尾随点或空格路径（模拟玩家用 7-Zip 解出的形态）
    let p = long_path(p.as_ref());
    fs::create_dir_all(p.parent().ok_or_else(invalid)?)?;
    fs::write(&p, data)?;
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
    file(t.path().join("Saves/player_1/player_1"), "<SaveGame/>")?;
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
    file(d.join("i18n/zh.json"), r#"{"x":"新","z":"新增"}"#)?;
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
    let suite = e.suite("uid:A")?;
    e.db.put("suite_changelogs", "uid:A", &log_fixture(&suite))?;
    let r = e.apply_staging(p)?;
    let job = e.db.need::<JobRecord>("jobs", &r.job_id)?;
    let details: Value = serde_json::from_str(&job.details_json.ok_or_else(invalid)?)?;
    assert_eq!(
        details["changelogs"],
        json!([{"suite_key":"uid:A","display_name":"A","from_version":"1.0","to_version":"2.0","bullets":["More fish"],"summary_zh":"新增鱼类"}])
    );
    assert_eq!(r.installed_count, 1);
    assert!(a.join("manifest.json").is_file());
    assert!(!a.join("A").exists());
    assert_eq!(jsonc::read(a.join("config.json"))?["flag"], true);
    assert_eq!(
        jsonc::read(a.join("i18n/zh.json"))?,
        json!({"x":"原","y":"保留","z":"新增"})
    );
    assert_eq!(r.skipped_wording_diff_count, 1);
    assert_eq!(r.results[0].wording_diffs[0].key, "x");
    assert_eq!(r.results[0].wording_diffs[0].kept_zh, "原");
    assert_eq!(r.results[0].wording_diffs[0].new_zh, "新");
    undo(&mut e, Some(r.job_id))?;
    assert_eq!(jsonc::read(a.join("i18n/zh.json"))?["x"], "原");
    assert!(jsonc::read(a.join("i18n/zh.json"))?.get("z").is_none());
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
        json!({"a":1,"b":2,"c":4})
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
    for code in [
        "JOB_RUNNING",
        "CONTENT_LOSS_GUARD",
        "NEXUS_VALIDATION_FAILED",
        "UNSUPPORTED_PLATFORM",
        "NOT_IMPLEMENTED",
        "APP_UPDATE_RATE_LIMITED",
        "APP_UPDATE_DIR_NOT_WRITABLE",
        "APP_UPDATE_DIGEST_MISSING",
        "APP_UPDATE_CHECKSUM_MISMATCH",
        "APP_UPDATE_CANCELLED",
        "APP_UPDATE_NOT_AVAILABLE",
        "APP_UPDATE_BACKUP_MISSING",
    ] {
        assert!(spec.contains(code), "{code}");
    }
    assert_eq!(
        handlers.split(',').filter(|s| !s.trim().is_empty()).count(),
        131
    );
    let registered: HashSet<_> = handlers
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    assert_eq!(registered.len(), 131);
    for name in [
        "sync_suite_summaries",
        "translate_suite_summaries",
        "save_suite_summary_zh",
        "fetch_suite_changelog",
        "translate_suite_changelog",
        "search_nexus_mods",
        "get_nexus_mod_bundle",
        "install_nexus_bundle",
        "list_suite_preview_assets",
        "read_preview_images",
        "get_exclusive_comparison",
        "get_suite_guide",
        "save_suite_note",
        "list_all_hotkeys",
        "get_npc_look_status",
        "install_npc_look_mod",
        "disable_npc_look_mod",
        "get_npc_look_summary",
        "get_npc_look_candidates",
        "set_npc_look_choice",
        "reset_npc_look_choices",
        "apply_npc_look_set_to_all",
        "rollback_jobs",
        "get_last_game_exit",
        "bisect_preview",
        "bisect_start",
        "bisect_status",
        "bisect_answer",
        "bisect_restore_saves",
        "bisect_report",
        "bisect_finish",
        "launch_for_save",
        "resolve_save_profile_mismatch",
        "get_localization_overview",
        "get_app_update_status",
        "check_app_update",
        "download_app_update",
        "cancel_app_update_download",
        "apply_app_update",
        "rollback_app_update",
        "skip_app_update_version",
        "restart_app",
        "get_save_guard_status",
        "inspect_save_mods",
        "sync_save_guard",
        "list_boot_runs",
        "get_boot_run_detail",
        "preview_boot_optimizations",
        "apply_boot_optimization",
        "revert_boot_optimization",
    ] {
        assert_eq!(
            handlers.split(',').filter(|x| x.trim() == name).count(),
            1,
            "{name}"
        );
    }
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
#[ignore = "仅显式调用（需 SDV_REAL_GAME_DIR），只读核对七类互斥候选"]
fn real_exclusive_read_only() -> Result {
    let Some(game) = real_env_dir("SDV_REAL_GAME_DIR") else {
        return Ok(());
    };
    let mods_dir = game.join("Mods");
    let mods = mods_dir.as_path();
    let (_t, mut e) = sandbox()?;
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
#[ignore = "仅显式调用（需 SDV_REAL_GAME_DIR），只读扫描真实 Mods 和日志"]
fn real_read_only() -> Result {
    let Some(game_dir) = real_env_dir("SDV_REAL_GAME_DIR") else {
        return Ok(());
    };
    let game = game_dir.as_path();
    let (_t, mut e) = sandbox()?;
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

#[test]
#[ignore = "仅显式调用（需 SDV_REAL_GAME_DIR），真实 Mods 只读，数据库和互斥组均在临时目录"]
fn real_preview_guide_read_only() -> Result {
    let Some(game) = real_env_dir("SDV_REAL_GAME_DIR") else {
        return Ok(());
    };
    let mods_dir = game.join("Mods");
    let mods = mods_dir.as_path();
    let (_t, mut e) = sandbox()?;
    assert!(mods.is_dir() && !e.root.starts_with(mods));
    let before = mods_snapshot(mods)?;
    e.cfg.public.mods_dir = txt(mods);
    let radar = e.list_all_hotkeys()?;
    println!(
        "suites={} total={} enabled={} conflicts={}",
        e.lib()?.suites.len(),
        radar.total_hotkeys,
        radar.enabled_hotkeys,
        radar.conflict_count
    );
    for g in radar.conflicts.iter().take(6) {
        println!(
            "{}: {:?}",
            g.display_binding,
            g.entries
                .iter()
                .map(|i| &i.display_name)
                .collect::<Vec<_>>()
        );
    }
    let mut pair = vec![];
    for uid in [
        "OhoDavi.SDVAnimeP",
        "ManchFisharia",
        "DBB.VictorianGothicUI",
        "Latteholn.AT_Italian_Countryside_Buildings",
    ] {
        let s = e
            .lib()?
            .suites
            .iter()
            .find(|s| s.components.iter().any(|c| c.unique_id == uid))
            .expect("真实样本");
        let key = s.suite_key.clone();
        if pair.len() < 2 {
            pair.push(key.clone());
        }
        let a = e.list_suite_preview_assets(PreviewAssetsRequest {
            suite_key: key,
            max_items: None,
        })?;
        println!(
            "{}: kind={} png={} groups={} returned={}",
            a.display_name,
            a.preview_kind,
            a.total_png_count,
            a.groups.len(),
            a.items.len()
        );
    }
    let comparison = compare_preview(&mut e, pair)?;
    println!(
        "Fisharia / OhoDavi mode={} shared={} {:?}",
        comparison.compare_mode,
        comparison.shared_subjects.len(),
        comparison.shared_subjects
    );
    assert_eq!(mods_snapshot(mods)?, before);
    println!("Mods snapshot unchanged ({} paths)", before.len());
    Ok(())
}

fn compare_preview(
    e: &mut Engine,
    member_suite_keys: Vec<String>,
) -> AppResult<ExclusiveComparisonResponse> {
    let group = ExclusiveGroup {
        id: "preview-test".into(),
        name: "对比".into(),
        member_suite_keys,
        ..Default::default()
    };
    e.db.put("exclusive_groups", &group.id, &group)?;
    e.get_exclusive_comparison(ExclusiveGroupIdPayload { group_id: group.id })
}

fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    b.extend(width.to_be_bytes());
    b.extend(height.to_be_bytes());
    b
}

#[test]
fn preview_headers_batch_and_boundaries() -> Result {
    let (_t, mut e) = setup()?;
    let dir = e.mods().join("分类/A");
    file(dir.join("assets/2.png"), png_header(128, 192))?;
    file(dir.join("assets/10.png"), png_header(1024, 512))?;
    file(dir.join("assets/3.jpg"), [255, 216, 255])?;
    file(dir.join("Portraits/Robin_Winter.png"), png_header(128, 256))?;
    file(dir.join("cover.webp"), b"RIFF0000WEBP")?;
    file(dir.join("bad.png"), b"not png")?;
    file(
        dir.join("nested/manifest.json"),
        r#"{"UniqueID":"Other","Name":"Other"}"#,
    )?;
    file(dir.join("nested/hidden.png"), png_header(16, 16))?;
    file(e.mods().join("分类/B/icon.png"), png_header(16, 16))?;
    let req = PreviewAssetsRequest {
        suite_key: "uid:A".into(),
        max_items: Some(3),
    };
    let a = e.list_suite_preview_assets(req.clone())?;
    assert_eq!((a.total_png_count, a.items.len()), (4, 3));
    assert!(a
        .local_cover_data_url
        .unwrap()
        .starts_with("data:image/webp;base64,"));
    assert_eq!(
        a.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(),
        ["2", "3", "10"]
    );
    let first = &a.items[0];
    assert_eq!((first.width, first.height), (128, 192));
    assert!(first.is_portrait_sheet && first.is_pixel_art);
    assert_eq!((a.items[1].width, a.items[1].height), (0, 0));
    assert!(!a.items[2].is_pixel_art && !a.items[2].is_portrait_sheet);
    assert!(a.groups.iter().any(|g| g.name == "Robin" && g.count == 1));
    let read = |e: &mut Engine, asset_ids| {
        e.read_preview_images(ReadPreviewImagesRequest {
            suite_key: req.suite_key.clone(),
            asset_ids,
        })
    };
    let batch = read(
        &mut e,
        vec![first.asset_id.clone(), a.items[1].asset_id.clone()],
    )?;
    assert!(batch[&first.asset_id].starts_with("data:image/png;base64,"));
    assert!(batch[&a.items[1].asset_id].starts_with("data:image/jpeg;base64,"));
    assert!(read(&mut e, vec![first.asset_id.clone(); 33]).is_err());
    fs::File::create(dir.join("large.png"))?.set_len(6 * 1024 * 1024 + 1)?;
    for id in [
        "分类/A/../B/icon.png",
        r"分类/A/..\B\icon.png",
        "分类/B/icon.png",
        "分类/A/nested/hidden.png",
        "分类/A/manifest.json",
        "分类/A/large.png",
        "分类/A/bad.png",
    ] {
        assert!(read(&mut e, vec![id.into()]).is_err(), "{id}");
    }
    Ok(())
}

#[test]
fn preview_comparison_modes() -> Result {
    let (_t, mut e) = setup()?;
    for m in ["A", "B"] {
        for name in [
            "Abigail_Winter",
            "Abigail",
            "Haley_Beach",
            "Robin",
            "ModdedNpc",
        ] {
            file(
                e.mods().join(format!("分类/{m}/Portraits/{name}.png")),
                png_header(128, 256),
            )?;
        }
    }
    let c = compare_preview(&mut e, vec!["uid:A".into(), "uid:B".into()])?;
    assert_eq!(c.compare_mode, "portrait_matrix");
    assert_eq!(c.shared_subjects, ["Abigail", "Haley", "Robin"]);
    for m in c.members {
        assert_eq!(m.samples.len(), 3);
        assert!(m.samples[0].asset_id.ends_with("/Abigail.png"));
        assert!(m
            .samples
            .iter()
            .all(|i| i.is_portrait_sheet && i.data_url.starts_with("data:image/png;")));
    }
    for name in ["icon", "texture", "Billboard", "menu", "extra", "banner"] {
        file(
            e.mods().join(format!("分类/C/{name}.png")),
            png_header(512, 256),
        )?;
    }
    let c = compare_preview(&mut e, vec!["uid:A".into(), "uid:C".into()])?;
    assert_eq!(c.compare_mode, "cover_cards");
    assert!(c.shared_subjects.is_empty());
    let m = &c.members[1];
    assert!(m.local_cover_data_url.is_some());
    assert_eq!(m.samples.len(), 4);
    assert_eq!(m.samples[0].subject, "Billboard");
    assert!(!m.samples.iter().any(|s| s.subject == "icon"));
    Ok(())
}

#[test]
fn guide_sources_tips_and_notes() -> Result {
    let (_t, mut e) = sandbox()?;
    for (n, framework) in [
        (1, "PeacefulEnd.AlternativeTextures"),
        (2, "PeacefulEnd.FashionSense"),
        (3, "Pathoschild.ContentPatcher"),
        (4, "Esca.FarmTypeManager"),
        (5, "Platonymous.Portraiture"),
    ] {
        file(e.mods().join(format!("Pack{n}/manifest.json")),json!({
            "Name":format!("Pack{n}"),"UniqueID":format!("Test.Pack{n}"),"Version":"1.2","Author":"Test",
            "Description":"  hello\r\nworld  ","UpdateKeys":[format!("Nexus:{n}")],
            "ContentPackFor":{"UniqueID":framework}
        }).to_string())?;
    }
    file(
        e.mods().join("Pack1/docs/ReAdMe.MD"),
        format!("\u{feff}说明\r\n{}", "文".repeat(5000)),
    )?;
    file(e.mods().join("Pack2/a/b/说明.txt"), "超过两层")?;
    e.http.cache_metadata(&HashMap::from([("1".into(),json!({"summary":" 简介 ","pictureUrl":"https://example.org/cover","thumbnailUrl":"https://example.org/thumb"}))]))?;
    let req = SuiteGuideRequest {
        suite_key: "nexus:1".into(),
        fetch_remote_summary: true,
    };
    let g = e.get_suite_guide(req.clone())?;
    assert_eq!(g.manifest_description, "hello\nworld");
    assert_eq!(g.nexus_summary.as_deref(), Some("简介"));
    assert_eq!(g.readme_filename.as_deref(), Some("ReAdMe.MD"));
    let excerpt = g.readme_excerpt.unwrap();
    assert_eq!(excerpt.chars().count(), 4000);
    assert!(excerpt.starts_with("说明\n文"));
    assert!(g.user_note.is_empty() && g.beginner_tips[0].contains("油漆桶"));
    let a = e.list_suite_preview_assets(PreviewAssetsRequest {
        suite_key: req.suite_key.clone(),
        max_items: None,
    })?;
    assert_eq!(a.cover_url.as_deref(), Some("https://example.org/cover"));
    assert_eq!(a.preview_kind, "building_at");
    for (n, tip) in [
        (2, "手镜"),
        (3, "无需手按快捷键"),
        (4, "Farm Type Manager"),
        (5, "P 键"),
    ] {
        let guide = e.get_suite_guide(SuiteGuideRequest {
            suite_key: format!("nexus:{n}"),
            fetch_remote_summary: false,
        })?;
        assert!(guide.beginner_tips[0].contains(tip));
        assert!(guide.readme_excerpt.is_none() && guide.nexus_summary.is_none());
    }
    for note in ["私人笔记\n二行", "更新", "", ""] {
        assert!(
            e.save_suite_note(SaveSuiteNoteRequest {
                suite_key: req.suite_key.clone(),
                note: note.into()
            })?
            .ok
        );
        assert_eq!(
            db::Db::open(&e.root)?.get::<String>("suite_notes", &req.suite_key)?,
            (!note.is_empty()).then(|| note.to_owned())
        );
        assert_eq!(e.get_suite_guide(req.clone())?.user_note, note);
    }
    Ok(())
}

#[test]
fn hotkey_radar_and_guide() -> Result {
    let (_t, mut e) = setup()?;
    add(&e, ".Disabled", "")?;
    file(
        e.mods().join("分类/A/config.json"),
        r#"{
        // 控制项中允许非 Key 后缀
        "Controls":{"General":{"Action":"LeftShift + F2, ControllerA"},"Other":"None","ApiKey":"F2"},
        "Turkey":"F2","updateKeys":"F2","donkey":"A","monkey":"H","KeyColor":"D0","KeyValue":"A","HotkeyBar":"Space",
        "SkipKey":"true","NumberKey":"42","BadKey":"F2 + Nope","UrlKey":"https://example.org","String":"Space",
        "OpenMenuKey":"RightAlt + LeftShift + LeftControl + NumPad9","LookupKey":"MouseMiddle","OtherButton":"MouseMiddle",
    }"#,
    )?;
    file(
        e.mods().join("分类/A/i18n/zh.json"),
        r#"{"gmcm.Action.title":"中文操作"}"#,
    )?;
    file(
        e.mods().join("分类/A/i18n/default.json"),
        r#"{"config.Action.name":"Action","LookupKey.label":"Look up"}"#,
    )?;
    file(
        e.mods().join("分类/B/config.json"),
        r#"{"ToggleKey":"f2 + leftshift","Keys":{"Check":"none"},"Shortcut":"Tab"}"#,
    )?;
    file(
        e.mods().join("分类/C/config.json"),
        r#"{"Hotkeys":{"One":"ControllerA","Two":"RightShift+F2"}}"#,
    )?;
    file(
        e.mods().join("分类/.Disabled/config.json"),
        r#"{"ToggleKey":"Tab","Hotkey":"ControllerA"}"#,
    )?;
    let r = e.list_all_hotkeys()?;
    assert_eq!(
        (r.total_hotkeys, r.enabled_hotkeys, r.conflict_count),
        (12, 10, 2)
    );
    assert!(r.items[0].has_conflict && !r.items.last().unwrap().enabled);
    assert!(r
        .conflicts
        .iter()
        .all(|g| g.entries.len() == 2 && g.entries.iter().all(|i| i.enabled && i.has_conflict)));
    assert!(r
        .conflicts
        .iter()
        .any(|g| g.normalized_binding == "LeftShift+F2"));
    assert!(r
        .conflicts
        .iter()
        .any(|g| g.normalized_binding == "ControllerA"));
    let guide = e.get_suite_guide(SuiteGuideRequest {
        suite_key: "uid:A".into(),
        fetch_remote_summary: false,
    })?;
    let find = |k: &str| {
        guide
            .hotkeys
            .iter()
            .find(|i| i.config_key == k)
            .expect("配置键")
    };
    let action = find("Controls.General.Action");
    assert_eq!(action.label_zh.as_deref(), Some("中文操作"));
    assert_eq!(action.conflict_with, ["B", "C"]);
    assert!(find("Controls.Other").is_unbound && find("Controls.Other").conflict_with.is_empty());
    assert_eq!(find("LookupKey").label_zh.as_deref(), Some("Look up"));
    assert_eq!(find("OpenMenuKey").label_zh.as_deref(), Some("打开菜单"));
    assert_eq!(
        find("OpenMenuKey").normalized_binding,
        "LeftControl+LeftShift+RightAlt+NumPad9"
    );
    assert!(guide.beginner_tips.iter().any(|t| t.contains("5 个快捷键")));
    Ok(())
}

#[test]
#[ignore = "显式联网检查公开 Nexus GraphQL，仅用临时目录，不读取用户密钥"]
fn public_preview_summary() -> Result {
    let (_t, mut e) = sandbox()?;
    file(
        e.mods().join("Sample/manifest.json"),
        r#"{"Name":"Content Patcher","UniqueID":"Pathoschild.ContentPatcher","UpdateKeys":["Nexus:1915"]}"#,
    )?;
    let mut req = SuiteGuideRequest {
        suite_key: "nexus:1915".into(),
        fetch_remote_summary: false,
    };
    assert!(e.get_suite_guide(req.clone())?.nexus_summary.is_none());
    req.fetch_remote_summary = true;
    let guide = e.get_suite_guide(req.clone())?;
    assert!(guide.nexus_summary.is_some());
    req.fetch_remote_summary = false;
    assert_eq!(
        guide.nexus_summary,
        e.get_suite_guide(req.clone())?.nexus_summary
    );
    assert!(e
        .list_suite_preview_assets(PreviewAssetsRequest {
            suite_key: req.suite_key.clone(),
            max_items: None
        })?
        .cover_url
        .is_some());
    e.db.del("remote", "nexus:1915")?;
    block(nexus_client::metadata(&e.http, vec!["1915".into()], true))?;
    assert_eq!(guide.nexus_summary, e.get_suite_guide(req)?.nexus_summary);
    Ok(())
}

#[test]
fn preview_link_and_component_isolation() -> Result {
    let (_t, mut e) = sandbox()?;
    for name in ["First", "Second"] {
        let dir = e.mods().join(name);
        file(
            dir.join("manifest.json"),
            json!({"UniqueID":name,"Name":name,"UpdateKeys":["Nexus:123"]}).to_string(),
        )?;
        file(dir.join("assets/icon.png"), png_header(32, 32))?;
        file(dir.join("config.json"), r#"{"Key":"F1"}"#)?;
    }
    let radar = e.list_all_hotkeys()?;
    assert_eq!((radar.total_hotkeys, radar.conflict_count), (2, 0));
    let target = e.mods().join("Second/assets");
    let alias = e.mods().join("First/link");
    #[cfg(windows)]
    let result = std::os::windows::fs::symlink_dir(target, alias);
    #[cfg(unix)]
    let result = std::os::unix::fs::symlink(target, alias);
    // 未开启开发者模式的 Windows 可能没有创建符号链接的权限。
    if let Err(err) = result {
        if err.raw_os_error() != Some(1314) {
            return Err(err.into());
        }
    }
    let suite_key = "nexus:123".to_string();
    let assets = e.list_suite_preview_assets(PreviewAssetsRequest {
        suite_key: suite_key.clone(),
        max_items: None,
    })?;
    assert_eq!(assets.total_png_count, 2);
    let batch = e.read_preview_images(ReadPreviewImagesRequest {
        suite_key: suite_key.clone(),
        asset_ids: assets.items.into_iter().map(|i| i.asset_id).collect(),
    })?;
    assert_eq!(batch.len(), 2);
    assert!(e
        .read_preview_images(ReadPreviewImagesRequest {
            suite_key,
            asset_ids: vec!["First/link/icon.png".into()]
        })
        .is_err());
    Ok(())
}

#[test]
fn nexus_local_search_and_queries() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "Another", "")?;
    file(
        e.mods().join("分类/Test/manifest.json"),
        r#"{"UniqueID":"Test.Mod","Name":"Zebra","Author":"My Author","UpdateKeys":["Nexus:3753"]}"#,
    )?;
    e.db.put(
        "translation_pairings",
        "1",
        &TranslationPairing {
            id: 1,
            suite_key: "uid:Another".into(),
            source_type: "nexus".into(),
            source_id: "3753".into(),
            translation_name: "中文补丁".into(),
            ..Default::default()
        },
    )?;
    e.save_suite_note(SaveSuiteNoteRequest {
        suite_key: "nexus:3753".into(),
        note: "个人备忘 你好".into(),
    })?;
    for q in [
        "3753",
        "Nexus:3753",
        "nExUs: 3753",
        "https://www.nexusmods.com/stardewvalley/mods/3753?tab=files",
    ] {
        assert_eq!(nexus_bundle::parse_id(q), Some("3753"));
        let list = e.list_suites(SuiteQuery {
            search: Some(q.into()),
            ..Default::default()
        })?;
        assert_eq!(list.total, 2);
        assert_eq!(list.items[0].suite_key, "nexus:3753");
        let graphql = nexus_bundle::search_query(q, "", 12, 0)?;
        assert!(
            graphql.contains("gameId")
                && graphql.contains("modId:[")
                && !graphql.contains("WILDCARD")
        );
    }
    for q in [
        "个人备忘",
        "my AUTHOR",
        "test.mod",
        "ZEBRA",
        "分类/Test",
        "中文补丁",
    ] {
        assert_eq!(
            e.list_suites(SuiteQuery {
                search: Some(q.into()),
                ..Default::default()
            })?
            .total,
            1,
            "{q}"
        );
    }
    for q in [
        "3753abc",
        "https://example.com/stardewvalley/mods/3753",
        "Nexus:-1",
        "Nexus:",
    ] {
        assert!(nexus_bundle::parse_id(q).is_none());
    }
    let q = "foo\" } \n";
    for (sort, field) in [
        ("downloads", "downloads"),
        ("updated", "updatedAt"),
        ("bogus", "endorsements"),
    ] {
        let graphql = nexus_bundle::search_query(q, sort, 24, 48)?;
        assert!(graphql.contains(&json!(q.trim()).to_string()));
        assert!(graphql.contains(&format!("{field}:{{direction:DESC}}")));
        assert!(graphql.contains("count:24,offset:48"));
    }
    Ok(())
}

#[test]
#[ignore = "公开 GraphQL 网络验证，不读取本机密钥或真实模组"]
fn public_nexus_bundle() -> Result {
    let (_t, mut e) = sandbox()?;
    file(
        e.mods().join("Test/manifest.json"),
        r#"{"UniqueID":"Test.Mod","Name":"Sample","Version":"1.2.3","UpdateKeys":["Nexus:3753"]}"#,
    )?;
    for (query, sort) in [
        ("Automate", "endorsements"),
        ("Automate", "downloads"),
        ("Automate", "updated"),
        ("3753", "endorsements"),
    ] {
        let response = e.search_nexus_mods(NexusSearchRequest {
            query: query.into(),
            sort: Some(sort.into()),
            page: None,
            page_size: None,
        })?;
        println!(
            "{} {} total={} len={} first={}",
            query,
            sort,
            response.total_count,
            response.items.len(),
            response.items[0].name
        );
        assert!(!response.items.is_empty() && response.total_count > 0);
        assert_eq!(response.is_id_lookup, query == "3753");
        if response.is_id_lookup {
            assert_eq!(
                response.items[0].installed_suite_key.as_deref(),
                Some("nexus:3753")
            );
            assert_eq!(
                response.items[0].installed_version.as_deref(),
                Some("1.2.3")
            );
        } else {
            assert!(response
                .items
                .iter()
                .any(|x| x.name.to_lowercase().contains("automate")));
        }
    }
    let b = e.get_nexus_mod_bundle(NexusModIdPayload {
        mod_id: "3753".into(),
    })?;
    assert_eq!(b.mod_info.name, "Stardew Valley Expanded");
    assert_eq!(b.files[0].category, "MAIN");
    assert!(b.files[0].is_recommended && b.files[0].size_kb.is_some());
    assert_eq!(b.recommended_file_id, Some(b.files[0].file_id));
    println!(
        "SVE files={} recommended={:?} size_kb={:?} translations={:?}",
        b.files.len(),
        b.recommended_file_id,
        b.files[0].size_kb,
        b.chinese_translations
            .iter()
            .map(|t| (&t.mod_id, t.recommended_file_id))
            .collect::<Vec<_>>()
    );
    let zh = b
        .chinese_translations
        .iter()
        .find(|t| t.mod_id == "10342")
        .expect("SVE 汉化");
    assert!(zh.recommended_file_id.is_some() && zh.recommended_file_name.is_some());
    assert_eq!(
        zh.direct_file_url,
        Some(nexus_client::direct(
            "10342",
            zh.recommended_file_id.unwrap()
        ))
    );
    Ok(())
}

fn bundle_request() -> InstallNexusBundleRequest {
    serde_json::from_value(
        json!({"base_mod_id":"3753","base_file_id":123,"base_name":"Sample",
        "translation_mod_id":"10342","translation_file_id":456,"translation_name":"Sample Chinese",
        "translation_kind":"nexus_overlay","target_category":"新分类"}),
    )
    .unwrap()
}

fn bundle_zip(t: &tempfile::TempDir, name: &str, path: &str, data: &str) -> AppResult<PathBuf> {
    let src = t.path().join(name);
    file(src.join(path), data)?;
    let zip = t.path().join(format!("{name}.zip"));
    staging::zip_tree(&src, &zip)?;
    Ok(zip)
}

#[test]
fn free_bundle_intent_and_nxm_stage() -> Result {
    let (t, mut e) = sandbox()?;
    let p = bundle_request();
    assert!(p.auto_install && p.auto_save_pairing);
    let guided = e.install_nexus_bundle(p)?;
    assert_eq!(guided.mode, "free_nxm_guided");
    assert!(
        !guided.pairing_saved && guided.staged_items.is_empty() && guided.install_report.is_none()
    );
    assert_eq!(
        guided.nxm_urls_to_open,
        [
            nexus_client::direct("3753", 123),
            nexus_client::direct("10342", 456)
        ]
    );
    for key in ["3753:123", "10342:456"] {
        let v: Value = db::Db::open(&e.root)?.need("pending_nexus_intents", key)?;
        assert_eq!(v["target_category"], "新分类");
        assert_eq!(v["base_mod_id"], "3753");
        assert_eq!(v["translation_mod_id"], "10342");
        assert_eq!(v["auto_save_pairing"], true);
    }
    assert!(e
        .ingest_nxm_url(NxmIngestRequest {
            nxm_url: "nxm://stardewvalley/mods/3753/files/123".into()
        })
        .is_err());
    let base = bundle_zip(
        &t,
        "base",
        "MyMod/manifest.json",
        r#"{"Name":"My Mod","UniqueID":"My.Mod"}"#,
    )?;
    let tr = bundle_zip(&t, "tr", "MyMod/i18n/zh.json", r#"{"test":"翻译"}"#)?;
    let (n, f, _) = nxm::parse("nxm://stardewvalley/mods/3753/files/123")?;
    let item = e.stage_nxm_download(&n, f, &base)?;
    assert_eq!(item.target_category.as_deref(), Some("新分类"));
    assert_eq!(item.role, "new_mod");
    assert!(e
        .db
        .get::<Value>("pending_nexus_intents", "3753:123")?
        .is_none());
    assert!(e.lib()?.suites.is_empty());
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![item.stage_id],
        ..Default::default()
    })?;
    let zh = e.stage_nxm_download("10342", 456, &tr)?;
    assert_eq!(zh.matched_suite_key.as_deref(), Some("uid:My.Mod"));
    assert_eq!(zh.target_category.as_deref(), Some("新分类"));
    assert!(zh.order_index > item.order_index);
    let install = e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![zh.stage_id],
        ..Default::default()
    })?;
    assert!(e.mods().join("新分类/MyMod/i18n/zh.json").is_file());
    assert_eq!(
        e.suite("uid:My.Mod")?.translation_pairings[0].source_id,
        "10342"
    );
    undo(&mut e, Some(install.job_id))?;
    assert!(e.list_pairings()?.is_empty());
    assert!(!e.mods().join("新分类/MyMod/i18n/zh.json").exists());
    Ok(())
}

#[test]
fn bundle_premium_install_pipeline() -> Result {
    for standalone in [false, true] {
        let (t, mut e) = sandbox()?;
        let mut p = bundle_request();
        if standalone {
            p.translation_kind = Some("standalone_mod".into());
        }
        let base = bundle_zip(
            &t,
            "base",
            "MyMod/manifest.json",
            r#"{"UniqueID":"My.Mod","UpdateKeys":["Nexus:3753"]}"#,
        )?;
        let tr = if standalone {
            bundle_zip(
                &t,
                "zh",
                "MyZh/manifest.json",
                r#"{"Name":"My Translation","UniqueID":"My.Zh","Version":"1.1","UpdateKeys":["Nexus:10342"]}"#,
            )?
        } else {
            bundle_zip(&t, "zh", "i18n/zh.json", r#"{"k":"中文"}"#)?
        };
        let intents = e.bundle_intents(p.clone())?;
        let items = vec![
            e.stage_bundle_file(&base, &intents[0])?,
            e.stage_bundle_file(&tr, &intents[1])?,
        ];
        assert_eq!(items[1].status, "needs_review");
        let mut stage_only = p.clone();
        stage_only.auto_install = false;
        assert!(e
            .complete_bundle(items.clone(), &stage_only)?
            .install_report
            .is_none());
        assert!(e.lib()?.suites.is_empty());
        let done = e.complete_bundle(items, &p)?;
        assert!(done.pairing_saved);
        let report = done.install_report.unwrap();
        assert_eq!(report.installed_count, 2);
        assert_eq!(report.results[0].role, "new_mod");
        assert_eq!(
            done.staged_items[1].matched_suite_key.as_deref(),
            Some("nexus:3753")
        );
        let pair = &e.suite("nexus:3753")?.translation_pairings[0];
        assert_eq!(pair.source_id, "10342");
        if standalone {
            assert_eq!(pair.translation_unique_id.as_deref(), Some("My.Zh"));
            assert!(e.mods().join("新分类/MyZh/manifest.json").is_file());
        } else {
            assert_eq!(
                jsonc::read(e.mods().join("新分类/MyMod/i18n/zh.json"))?["k"],
                "中文"
            );
        }
        undo(&mut e, Some(report.job_id))?;
        assert!(!e.mods().join("新分类/MyMod").exists());
        assert!(!e.mods().join("新分类/MyZh").exists());
        assert!(e.list_pairings()?.is_empty());
        assert_eq!(
            e.db.need::<StagingItem>("staging_items", &done.staged_items[1].stage_id)?
                .status,
            "needs_review"
        );
    }
    Ok(())
}

#[test]
fn bundle_rejects_invalid_and_guards_game() -> Result {
    let (_t, mut e) = sandbox()?;
    let mut invalid = bundle_request();
    invalid.translation_file_id = None;
    assert!(e.install_nexus_bundle(invalid).is_err());
    let mut invalid = bundle_request();
    invalid.target_category = "../unsafe".into();
    assert!(e.install_nexus_bundle(invalid).is_err());
    assert!(e.db.all::<Value>("pending_nexus_intents")?.is_empty());
    e.cfg.public.nexus_account_mode = "premium".into();
    e.game_running = || true;
    assert_eq!(
        e.install_nexus_bundle(bundle_request()).unwrap_err().error,
        "GAME_RUNNING"
    );
    e.game_running = || false;
    assert_eq!(
        e.install_nexus_bundle(bundle_request()).unwrap_err().error,
        "NEXUS_KEY_REQUIRED"
    );
    Ok(())
}

#[test]
fn bundle_direct_overlay_and_pairing_opt_out() -> Result {
    let (t, mut e) = sandbox()?;
    let mut p = bundle_request();
    p.auto_save_pairing = false;
    let intents = e.bundle_intents(p.clone())?;
    file(
        t.path().join("base/MyMod/content.json"),
        r#"{"Name":"old"}"#,
    )?;
    let base = bundle_zip(
        &t,
        "base",
        "MyMod/manifest.json",
        r#"{"UniqueID":"My.Mod","UpdateKeys":["Nexus:3753"]}"#,
    )?;
    file(t.path().join("zh/MyMod/config.json"), r#"{"ignore":true}"#)?;
    let tr = bundle_zip(&t, "zh", "MyMod/content.json", r#"{"Name":"替换"}"#)?;
    let items = vec![
        e.stage_bundle_file(&base, &intents[0])?,
        e.stage_bundle_file(&tr, &intents[1])?,
    ];
    let done = e.complete_bundle(items, &p)?;
    assert!(!done.pairing_saved && e.list_pairings()?.is_empty());
    assert_eq!(
        jsonc::read(e.mods().join("新分类/MyMod/content.json"))?["Name"],
        "替换"
    );
    assert!(!e.mods().join("新分类/MyMod/config.json").exists());
    Ok(())
}

#[test]
fn nexus_file_order_and_fallback() {
    let mut v = json!([
        {"fileId":8,"category":"REMOVED","name":"unavailable"},
        {"fileId":1,"category":"MAIN","name":"old"},
        {"fileId":3,"category":"MAIN","name":"new","sizeInBytes":"1025"},
        {"fileId":9,"category":"OPTIONAL","name":"extra"},
        {"fileId":4,"category":"UPDATE","name":"update"},
        {"fileId":10,"category":"OLD_VERSION","name":"legacy"}
    ]);
    let rows = nexus_bundle::files("3753", &v);
    assert_eq!(
        rows.iter().map(|x| x.file_id).collect::<Vec<_>>(),
        [3, 1, 4, 9, 10]
    );
    assert_eq!(rows[0].size_kb, Some(2));
    assert_eq!(rows.iter().filter(|x| x.is_recommended).count(), 1);
    v.as_array_mut()
        .unwrap()
        .retain(|x| x["category"] != "MAIN");
    let rows = nexus_bundle::files("3753", &v);
    assert!(rows[0].is_recommended && rows[0].file_id == 4);
}

#[test]
fn changelog_sources_and_filters() {
    assert_eq!(changelog::clean("[list][*][size=2][b]Fix[/b][/size] [URL=https://x]fish[/URL][*][color=red]New[/color][/list]<br /><p>Roe &gt; eggs</p>\n- **See** [map](https://x)"),["Fix fish","New","Roe > eggs","See map"]);
    let files = json!([
        {"fileId":1,"category":"MAIN","version":"1","changelogText":["old"]},
        {"fileId":3,"category":"MAIN","version":"3","changelogText":["new","- more"],"description":"omit","date":1751325459},
        {"fileId":4,"category":"OPTIONAL","version":"4","description":"skip"},
        {"fileId":2,"category":"UPDATE","version":"2","description":"[b]fixed[/b]"},
        {"fileId":5,"category":"MAIN","version":"5","description":"[URL=https://x]Installation Guide[/URL]<br />"}
    ]);
    let files = files.as_array().unwrap();
    let entries = changelog::nexus_entries(files, "1");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].version, "3");
    assert_eq!(entries[0].raw_text, "new\nmore");
    assert!(entries[0].uploaded_at.is_some());
    assert_eq!(entries[1].bullets, ["fixed"]);
    assert_eq!(changelog::nexus_entries(files, "unknown")[1].version, "1");
    let gh = json!([{"tag_name":"v2.0","body":"## What's Changed\n* **Fix** [crash](https://x)"},{"tag_name":"v1","body":"Old"}]);
    assert_eq!(
        changelog::github_entries(&gh, "1")[0].bullets,
        ["Fix crash"]
    );
    assert_eq!(changelog::github_entries(&gh, "3").len(), 1);
    let rest = json!({"1.9":["new"],"1.10":["latest"],"1.0":["old"],"1.1":["older"]});
    assert_eq!(changelog::rest_entries(&rest, "1.8").len(), 2);
    assert_eq!(changelog::rest_entries(&rest, "2.0")[0].version, "1.10");
    assert_eq!(changelog::rest_entries(&rest, "2.0").len(), 3);
}

fn sample_suite(e: &Engine) -> Result {
    file(
        e.mods().join("SVE/manifest.json"),
        r#"{"Name":"Expanded","UniqueID":"Example.SVE","Version":"1.0","UpdateKeys":["Nexus:3753"],"Description":"Expansion pack"}"#,
    )
}

#[test]
fn summaries_search_and_overrides() -> Result {
    let (_t, mut e) = sandbox()?;
    sample_suite(&e)?;
    file(
        e.mods().join("Native/manifest.json"),
        r#"{"Name":"Native","UniqueID":"Native","Description":"自动浇水并收获"}"#,
    )?;
    e.db.put(
        "remote",
        "nexus:3753",
        &json!({"other":"keep","pictureUrl":"https://example.org/image"}),
    )?;
    e.http.cache_metadata(&HashMap::from([(
        "3753".into(),
        json!({"summary":"Castle expansion","pictureUrl":null}),
    )]))?;
    let meta = e.db.need::<Value>("remote", "nexus:3753")?;
    assert_eq!(meta["other"], "keep");
    assert_eq!(meta["pictureUrl"], "https://example.org/image");
    let r = e.sync_suite_summaries(Default::default())?;
    assert_eq!((r.total_targets, r.skipped_cached), (1, 1));
    let query = |s: &str| SuiteQuery {
        search: Some(s.into()),
        ..Default::default()
    };
    let guide = |s: &str| SuiteGuideRequest {
        suite_key: s.into(),
        fetch_remote_summary: false,
    };
    assert_eq!(
        e.list_suites(query("浇水"))?.items[0].summary_zh.as_deref(),
        Some("自动浇水并收获")
    );
    assert_eq!(
        e.get_suite_guide(guide("uid:Native"))?
            .summary_zh_source
            .as_deref(),
        Some("manifest_cn")
    );
    assert_eq!(e.list_suites(query("castle"))?.total, 1);
    let save = |s: &str| SaveSuiteSummaryZhRequest {
        suite_key: "nexus:3753".into(),
        summary_zh: s.into(),
    };
    e.save_suite_summary_zh(save("  新增城堡地图 "))?;
    e.library = None;
    assert_eq!(
        e.list_suites(query("城堡"))?.items[0].display_name,
        "Expanded"
    );
    let g = e.get_suite_guide(guide("nexus:3753"))?;
    assert_eq!(g.summary_zh.as_deref(), Some("新增城堡地图"));
    assert_eq!(g.summary_zh_source.as_deref(), Some("user"));
    let r = e.translate_suite_summaries(TranslateSummariesRequest {
        limit: Some(0),
        ..Default::default()
    })?;
    assert_eq!((r.skipped_already_cn, r.remaining_untranslated), (1, 0));
    e.save_suite_summary_zh(save(" "))?;
    assert_eq!(e.list_suites(query("城堡"))?.total, 0);
    assert_eq!(
        e.translate_suite_summaries(TranslateSummariesRequest {
            limit: Some(0),
            ..Default::default()
        })?
        .remaining_untranslated,
        1
    );
    Ok(())
}

fn log_fixture(s: &ModSuite) -> SuiteChangelogResponse {
    SuiteChangelogResponse {
        suite_key: s.suite_key.clone(),
        display_name: s.display_name.clone(),
        installed_version: s.installed_version.clone(),
        latest_version: s.latest_version.clone(),
        source: Some("nexus_graphql".into()),
        entries: vec![ChangelogVersionBlock {
            version: "2.0".into(),
            uploaded_at: None,
            bullets: vec!["More fish".into()],
            raw_text: "More fish".into(),
        }],
        summary_zh: Some("新增鱼类".into()),
        fetched_at: Some(now()),
    }
}

#[test]
fn queue_only_includes_base_download_when_base_is_outdated() -> Result {
    let (_t, mut e) = sandbox()?;
    sample_suite(&e)?;
    e.cfg.public.nexus_account_mode = "premium".into();
    e.upsert(TranslationPairing {
        suite_key: "nexus:3753".into(),
        source_type: "nexus".into(),
        source_id: "10342".into(),
        installed_version: Some("1.0".into()),
        latest_version: Some("2.0".into()),
        latest_file_id: Some(456),
        ..Default::default()
    })?;
    for (version, status, base_file) in [
        ("1.0", "translation_only_update", None),
        ("2.0", "both_updatable_synced", Some(123)),
    ] {
        e.db.put(
            "remote",
            "Example.SVE",
            &smapi_client::Remote {
                version: Some(version.into()),
                file: Some(123),
                file_version: Some(version.into()),
                ..Default::default()
            },
        )?;
        e.invalidate_library();
        let queue = e.get_update_queue()?;
        assert_eq!(queue.total, 1);
        let item = &queue.items[0];
        assert_eq!(item.dual_track_status, status);
        assert_eq!(item.base_file_id, base_file);
        assert_eq!(
            item.base_direct_file_url,
            base_file.map(|id| nexus_client::direct("3753", id))
        );
        let translation = &item.translation_links[0];
        assert_eq!(translation.file_id, Some(456));
        assert_eq!(
            translation.direct_file_url,
            Some(nexus_client::direct("10342", 456))
        );
    }
    Ok(())
}

#[test]
fn scan_changelog_queue_and_cache() -> Result {
    let (_t, mut e) = sandbox()?;
    sample_suite(&e)?;
    e.db.put(
        "remote",
        "Example.SVE",
        &smapi_client::Remote {
            version: Some("2.0".into()),
            ..Default::default()
        },
    )?;
    e.db.put(
        "translation_pairings",
        "1",
        &TranslationPairing {
            id: 1,
            suite_key: "nexus:3753".into(),
            source_type: "nexus".into(),
            source_id: "10342".into(),
            ..Default::default()
        },
    )?;
    let meta = HashMap::from([
        (
            "3753".into(),
            json!({"files":[{"category":"MAIN","fileId":1,"version":"2.0","changelogText":["More fish","Added pond"]}]}),
        ),
        (
            "10342".into(),
            json!({"files":[{"category":"MAIN","fileId":2,"version":"2.0","changelogText":["2025年07月05日 21:42:00"],"description":"[b]兼容新版[/b]"}]}),
        ),
    ]);
    e.http.cache_metadata(&meta)?;
    let s = e.suite("nexus:3753")?;
    e.db.put("suite_changelogs", &s.suite_key, &log_fixture(&s))?;
    e.cache_scan_changelogs(std::slice::from_ref(&s), &meta)?;
    let mut fresh = e.cached_changelog(&s)?.unwrap();
    assert!(fresh.summary_zh.is_none());
    fresh.summary_zh = Some("新增鱼类".into());
    e.db.put("suite_changelogs", &s.suite_key, &fresh)?;
    e.cache_scan_changelogs(std::slice::from_ref(&s), &meta)?;
    let q = e.get_update_queue()?;
    let item = &q.items[0];
    assert_eq!(
        item.changelog_entries[0].bullets,
        ["More fish", "Added pond"]
    );
    assert_eq!(item.changelog_zh.as_deref(), Some("新增鱼类"));
    assert_eq!(item.changelog_source.as_deref(), Some("nexus_graphql"));
    assert_eq!(
        item.translation_links[0].changelog_note.as_deref(),
        Some("兼容新版")
    );
    let r = e.translate_suite_changelog(TranslateChangelogRequest {
        suite_key: s.suite_key.clone(),
        engine: "invalid".into(),
        force: false,
    })?;
    assert_eq!(r.summary_zh, item.changelog_zh);
    let mut updated = s;
    updated.latest_version = Some("3".into());
    e.cache_scan_changelogs(std::slice::from_ref(&updated), &meta)?;
    assert!(e.cached_changelog(&updated)?.unwrap().summary_zh.is_none());
    Ok(())
}
#[test]
#[ignore = "仅显式访问 Nexus 公开 GraphQL，使用临时模组和缓存"]
fn public_v12_changelog() -> Result {
    let (_t, mut e) = sandbox()?;
    sample_suite(&e)?;
    assert!(e.cfg.nexus_api_key.is_empty());
    let sync = e.sync_suite_summaries(SyncSummariesRequest {
        include_thumbnails: false,
        ..Default::default()
    })?;
    assert_eq!((sync.fetched_count, sync.failed), (1, 0));
    assert_eq!(
        e.sync_suite_summaries(Default::default())?.skipped_cached,
        1
    );
    let r = e.fetch_suite_changelog(FetchChangelogRequest {
        suite_key: "nexus:3753".into(),
        force_refresh: true,
    })?;
    assert_eq!(r.source.as_deref(), Some("nexus_graphql"));
    let rows = block(nexus_client::metadata(
        &e.http,
        vec!["3753".into(), "10342".into()],
        true,
    ))?;
    let first = &r.entries[0];
    let raw = &rows["3753"]["file"]["changelogText"];
    assert!(raw.as_array().is_some_and(|v| !v.is_empty()));
    assert_eq!(
        first.bullets[0],
        changelog::clean(raw[0].as_str().unwrap())[0]
    );
    assert!(!first.raw_text.contains("&gt;"));
    let meta = e.db.need::<Value>("remote", "nexus:10342")?;
    let note = meta["changelog_note"].as_str().ok_or_else(invalid)?;
    assert!(summaries::chinese(note));
    println!(
        "3753 v{} {} 条，首条 {}。10342 {}",
        first.version,
        first.bullets.len(),
        first.bullets[0],
        note
    );
    Ok(())
}

#[test]
fn resumable_translation_and_changelog_zh() -> Result {
    use std::io::{BufRead, BufReader, Read};
    let (_t, mut e) = sandbox()?;
    for i in 0..14 {
        file(e.mods().join(format!("Test{i}/manifest.json")),json!({"Name":format!("Test{i}"),"UniqueID":format!("Test{i}"),"Description":"Local fallback"}).to_string())?;
    }
    let server = std::net::TcpListener::bind("127.0.0.1:0")?;
    e.http = nexus_client::Client::new(
        reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(4))
            .build()?,
        &e.root,
    );
    e.cfg.public.llm_base_url = format!("http://{}", server.local_addr()?);
    e.cfg.public.llm_model = "test".into();
    e.cfg.llm_api_key = "test".into();
    // 首批故意漏掉一项，第二轮仅翻译漏项与超过 limit 的那一项。
    let mock = std::thread::spawn(move || -> Result {
        for (i, size) in [12, 1, 2, 0].into_iter().enumerate() {
            let (mut socket, _) = server.accept()?;
            let mut reader = BufReader::new(&mut socket);
            let mut len = 0;
            for line in reader.by_ref().lines() {
                let line = line?;
                if line.is_empty() {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length: ") {
                    len = n.parse().unwrap();
                }
            }
            let mut data = vec![0; len];
            reader.read_exact(&mut data)?;
            let body: Value = serde_json::from_slice(&data)?;
            assert_eq!(body["messages"][0]["role"], "system");
            assert_eq!(body["messages"][1]["role"], "user");
            let prompt = body["messages"][1]["content"].as_str().unwrap();
            let output = if size == 0 {
                assert!(prompt.contains("More fish"));
                "- 新增鱼类\n- 修复鱼塘".to_owned()
            } else {
                let mut rows: Vec<Value> = serde_json::from_str(prompt.lines().last().unwrap())?;
                assert_eq!(rows.len(), size);
                if i == 0 {
                    rows.pop();
                }
                let result: Vec<_> = rows
                    .iter()
                    .rev()
                    .map(|row| json!({"id":row["id"],"zh":"翻译完成"}))
                    .collect();
                format!("```json\n{}\n```", json!(result))
            };
            let response = json!({"choices":[{"message":{"content":output}}]}).to_string();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                response.len(),
                response
            )?;
        }
        Ok(())
    });
    let r = e.translate_suite_summaries(TranslateSummariesRequest {
        limit: Some(13),
        ..Default::default()
    })?;
    assert_eq!(r.engine_used, "openai_compatible");
    assert_eq!(
        (r.translated_count, r.failed, r.remaining_untranslated),
        (12, 1, 2)
    );
    assert_eq!(e.db.all::<Value>("suite_summaries_zh")?.len(), 12);
    e.library = None;
    let r = e.translate_suite_summaries(Default::default())?;
    assert_eq!(
        (r.translated_count, r.failed, r.remaining_untranslated),
        (2, 0, 0)
    );
    let suite = e.suite("uid:Test0")?;
    assert_eq!(suite.summary_zh.as_deref(), Some("翻译完成"));
    e.db.put("suite_changelogs", &suite.suite_key, &log_fixture(&suite))?;
    let req = TranslateChangelogRequest {
        suite_key: suite.suite_key,
        engine: "auto".into(),
        force: true,
    };
    let log = e.translate_suite_changelog(req.clone())?;
    assert_eq!(log.summary_zh.as_deref(), Some("- 新增鱼类\n- 修复鱼塘"));
    mock.join().unwrap()?;
    assert_eq!(
        e.translate_suite_changelog(TranslateChangelogRequest {
            force: false,
            ..req
        })?
        .summary_zh,
        log.summary_zh
    );
    Ok(())
}

/// V1.6 R 契约与正式命令往返验证：验证 3 个正式命令已完整实现且契约模型序列化不丢字段
#[test]
fn v16_saveguard_contract_and_commands() -> Result {
    let (_t, mut e) = setup()?;
    let st = e.get_save_guard_status()?;
    assert!(!st.builtin_installed);
    assert_eq!(st.bundled_version, "1.2.1");
    assert!(!st.guard_ready);
    assert!(st.saves.is_empty());

    assert_eq!(
        e.inspect_save_mods(InspectSaveModsRequest {
            save_folder: "太阳_413137557".into(),
            force_rescan: false,
        })
        .expect_err("空沙盒无该存档")
        .error,
        "NOT_FOUND"
    );

    let sync_res = e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
    assert!(!sync_res.synced);
    assert!(!sync_res.wrote_file);
    assert_eq!(sync_res.total_saves, 0);

    // 验证契约示例 JSON 反序列化与序列化往返不丢字段
    let status_sample: SaveGuardStatusResponse = serde_json::from_value(json!({
        "builtin_installed": true,
        "builtin_enabled": true,
        "builtin_version": "1.2.0",
        "bundled_version": "1.2.0",
        "builtin_supports_save_guard": true,
        "update_available": false,
        "builtin_rel_path": "SdvModManager.NpcLook",
        "expectation_file_exists": true,
        "expectation_generated_at": "2026-12-17T03:00:00Z",
        "expectation_file_path": "D:\\Mods\\SdvModManager.NpcLook\\save-guard.json",
        "active_profile_id": "prof_light",
        "active_profile_name": "轻量美化方案",
        "bisect_active": false,
        "guard_ready": true,
        "hint_zh": "进存档保护已就绪",
        "saves": [{
            "save_folder": "太阳_413137557",
            "farm_name": "太阳",
            "farmer_name": "阿太阳",
            "bound_profile_ids": ["prof_sve"],
            "bound_profile_names": ["SVE 大型扩展档"],
            "profile_mismatch": true,
            "used_mod_count": 51,
            "missing_mod_count": 2,
            "uninstalled_mod_count": 0,
            "missing_mod_names": ["Stardew Valley Expanded"],
            "status_kind": "both",
            "status_zh": "当前缺少 2 个存档模组",
            "last_scanned_at": "2026-12-17T03:00:00Z"
        }]
    }))?;
    assert!(status_sample.guard_ready);
    assert_eq!(status_sample.saves.len(), 1);
    assert_eq!(status_sample.saves[0].status_kind, "both");
    Ok(())
}
