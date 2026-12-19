//! V1.5 后端第二阶段 B2（F2 + F3 + F5）专项单元测试与真实库只读复核

use super::*;

#[test]
fn audit_failed_save_launch_undoes_only_its_profile_switch() -> Result {
    let (t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    write_mock_save(&e, "Farm_1", "山谷", "甲")?;
    file(t.path().join("StardewModdingAPI.exe"), b"invalid")?;
    let original = e.create_profile(CreateProfileRequest {
        name: "原方案".into(),
        ..Default::default()
    })?;
    e.switch_profile(SwitchProfileRequest {
        profile_id: original.id.clone(),
        dry_run: false,
    })?;
    let key = profiles::key(&e.component("A")?);
    let target = e.create_with(
        CreateProfileRequest {
            name: "目标".into(),
            bound_save_folder: Some("Farm_1".into()),
            ..Default::default()
        },
        HashMap::from([(key, false)]),
    )?;
    let req = LaunchForSaveRequest {
        save_folder: "Farm_1".into(),
        confirm_save_risk: true,
        ..Default::default()
    };
    assert!(e.launch_for_save(req.clone()).is_err());
    assert_eq!(e.active()?.as_deref(), Some(original.id.as_str()));
    assert!(e.mods().join("分类/A").is_dir());
    e.switch_profile(SwitchProfileRequest {
        profile_id: target.id.clone(),
        dry_run: false,
    })?;
    assert!(e.launch_for_save(req).is_err());
    assert_eq!(e.active()?.as_deref(), Some(target.id.as_str()));
    assert!(e.mods().join("分类/.A").is_dir());
    Ok(())
}

#[test]
fn audit_save_launch_rejects_bisect_and_missing_main_and_warns_on_guard_error() -> Result {
    let (t, mut e) = sandbox()?;
    write_mock_save(&e, "Farm_1", "山谷", "甲")?;
    let request = LaunchForSaveRequest {
        save_folder: "Farm_1".into(),
        dry_run: true,
        ..Default::default()
    };
    e.db.put("bisect", "current", &json!({}))?;
    assert!(e
        .launch_for_save(request.clone())
        .unwrap_err()
        .message
        .contains("排查"));
    e.db.del("bisect", "current")?;
    fs::remove_file(t.path().join("Saves/Farm_1/Farm_1"))?;
    assert!(e
        .launch_for_save(request)
        .unwrap_err()
        .message
        .contains("缺失"));
    write_mock_save(&e, "Farm_1", "山谷", "甲")?;
    install_stub_smapi_exe(&mut e)?;
    e.db.0.execute_batch("DROP TABLE save_guard_cache")?;
    let result = e.launch_game(LaunchGameRequest {
        backup_bound_save: true,
        ..Default::default()
    })?;
    let warning = result.warning.unwrap_or_default();
    assert!(warning.contains("未绑定") && warning.contains("保护清单更新失败"));
    wait_for_exit_settled(&e)?;
    Ok(())
}

#[test]
fn audit_save_backup_validates_before_swap_and_keeps_legacy_support() -> Result {
    let (t, mut e) = sandbox()?;
    let dir = t.path().join("Saves/Farm_1");
    let main = dir.join("Farm_1");
    write_mock_save(&e, "Farm_1", "山谷", "甲")?;
    let req = BackupSaveRequest {
        save_folder: "Farm_1".into(),
        label: None,
    };
    e.game_running = || true;
    assert_eq!(
        e.backup_save(req.clone()).unwrap_err().error,
        "GAME_RUNNING"
    );
    e.game_running = || false;
    let b = e.backup_save(req.clone())?;
    let payload = SaveBackupIdPayload {
        backup_id: b.backup_id.clone(),
    };
    let mut bytes = fs::read(&b.archive_path)?;
    bytes[0] ^= 1;
    file(&b.archive_path, &bytes)?;
    file(&main, "day2")?;
    assert!(e
        .restore_save_backup(payload)
        .unwrap_err()
        .message
        .contains("更改"));
    assert_eq!(fs::read(&main)?, b"day2");
    fs::remove_file(&main)?;
    let partial = e.backup_save(req.clone())?;
    file(&main, "day3")?;
    assert!(e
        .restore_save_backup(SaveBackupIdPayload {
            backup_id: partial.backup_id
        })
        .unwrap_err()
        .message
        .contains("缺失"));
    assert_eq!(fs::read(&main)?, b"day3");
    assert_eq!(e.list_save_backups(Default::default())?.len(), 2);
    let legacy = e.backup_save(req)?;
    e.db.put("save_backups", &legacy.backup_id, &legacy)?;
    file(&main, "day4")?;
    e.restore_save_backup(SaveBackupIdPayload {
        backup_id: legacy.backup_id,
    })?;
    assert_eq!(fs::read(&main)?, b"day3");
    Ok(())
}

#[test]
fn audit_full_backup_includes_non_utf8_and_failed_launch_keeps_version_gate() -> Result {
    let (t, mut e) = sandbox()?;
    let game = t.path();
    let dll = game.join("Stardew Valley.dll");
    file(game.join("StardewModdingAPI.exe"), "invalid-exe")?;
    file(
        &dll,
        pe_version::build_minimal_pe_with_version((1, 6, 14, 0), Some("1.6.14")),
    )?;
    e.save_version_baseline(&pe_version::probe_current_baseline(game))?;
    let mut bytes = pe_version::build_minimal_pe_with_version((1, 6, 15, 0), Some("1.6.15"));
    bytes.extend([0; 12]);
    file(&dll, bytes)?;
    file(game.join("Saves/Farm_1/SaveGameInfo"), [0xff, 0xfe, 0xff])?;
    let req = LaunchGameRequest {
        acknowledge_version_change: true,
        backup_all_saves: true,
        ..Default::default()
    };
    assert!(e
        .launch_game(req.clone())
        .unwrap_err()
        .message
        .contains("Farm_1"));
    assert!(e.check_version_change_on_launch(false)?.0.is_some());
    file(game.join("Saves/Farm_1/Farm_1"), "data")?;
    assert!(e.launch_game(req).is_err());
    assert_eq!(e.list_save_backups(Default::default())?.len(), 1);
    assert!(e.check_version_change_on_launch(false)?.0.is_some());
    Ok(())
}

/// 在沙盒 `Saves/` 下创建一个带标准 `SaveGameInfo` XML 的测试存档
fn write_mock_save(e: &Engine, folder: &str, farm_name: &str, farmer_name: &str) -> Result {
    let saves = Path::new(&e.cfg.public.saves_dir);
    let dir = saves.join(folder);
    file(
        dir.join("SaveGameInfo"),
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><Farmer><name>{farmer_name}</name><farmName>{farm_name}</farmName><daysPlayed>28</daysPlayed><gameVersion>1.6.15</gameVersion></Farmer>"#
        ),
    )?;
    file(
        dir.join(folder),
        format!("<SaveGame><player><name>{farmer_name}</name></player></SaveGame>"),
    )?;
    Ok(())
}

/// 在沙盒游戏根目录准备一个真实可启动、零副作用、毫秒级以退出码 0 退出的模拟 `StardewModdingAPI.exe`：
/// 直接将当前测试二进制硬链接（跨盘回退复制）为 `StardewModdingAPI.exe`，并传入空过滤参数 `--exact __sdv_noop_stub__`
fn install_stub_smapi_exe(e: &mut Engine) -> Result {
    let cur = std::env::current_exe()?;
    let target = Path::new(&e.cfg.public.game_dir).join("StardewModdingAPI.exe");
    if fs::hard_link(&cur, &target).is_err() {
        fs::copy(&cur, &target)?;
    }
    e.cfg.public.launch_args = "--exact __sdv_noop_stub__".into();
    Ok(())
}

/// 等待异步退出监控任务写出 `last_game_exit.json` 并推送完清零进度事件
fn wait_for_exit_settled(e: &Engine) -> AppResult<GameExitVerdict> {
    let deadline = Instant::now() + std::time::Duration::from_secs(8);
    while Instant::now() < deadline {
        let has_reset_event = e.full_events.lock().unwrap().iter().any(|ev| {
            ev.event_type == "smapi_launch_update"
                && ev.current == 0
                && ev.total == 0
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
        });
        if has_reset_event {
            if let Some(v) = e.get_last_game_exit()? {
                return Ok(v);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    Err(AppError::new(
        "TIMEOUT",
        "等待模拟 SMAPI 子进程退出事件超时",
    ))
}

#[test]
fn pe_version_parses_synthetic_and_malformed_binaries() -> Result {
    let (_t, e) = sandbox()?;
    let game_dir = Path::new(&e.cfg.public.game_dir);

    // 1. 模拟星露谷 DLL：FileVersion 1.6.15.24356，ProductVersion 带逗号构建号
    let sdv_bytes =
        pe_version::build_minimal_pe_with_version((1, 6, 15, 24356), Some("1.6.15, , 24356,"));
    let sdv_dll = game_dir.join("Stardew Valley.dll");
    file(&sdv_dll, &sdv_bytes)?;
    let sdv_ver = pe_version::read_pe_version(&sdv_dll).expect("应成功解析星露谷 PE 版本");
    assert_eq!(sdv_ver.normalized, "1.6.15");
    assert_eq!(sdv_ver.file_version, "1.6.15.24356");

    // 2. 模拟 SMAPI 正式版 DLL：ProductVersion 附带 +commit 哈希
    let smapi_bytes = pe_version::build_minimal_pe_with_version(
        (4, 5, 2, 0),
        Some("4.5.2+821167e5c511bf3a2d98f604e5e838561c469219"),
    );
    let smapi_dll = game_dir.join("StardewModdingAPI.dll");
    file(&smapi_dll, &smapi_bytes)?;
    let smapi_ver = pe_version::read_pe_version(&smapi_dll).expect("应成功解析 SMAPI PE 版本");
    assert_eq!(smapi_ver.normalized, "4.5.2");
    assert_eq!(smapi_ver.file_version, "4.5.2.0");

    // 3. 模拟 SMAPI 预发布版：保留 -beta.2 后缀并裁掉 +commit
    let beta_bytes =
        pe_version::build_minimal_pe_with_version((4, 6, 0, 0), Some("4.6.0-beta.2+998877"));
    let beta_ver = pe_version::parse_pe_version_bytes(&beta_bytes).expect("应解析 beta 版本");
    assert_eq!(beta_ver.normalized, "4.6.0-beta.2");

    // 4. 无 ProductVersion 时回退 VS_FIXEDFILEINFO 前三段
    let fixed_only = pe_version::build_minimal_pe_with_version((1, 6, 14, 0), None);
    let fixed_ver = pe_version::parse_pe_version_bytes(&fixed_only).expect("应回退四段主版本");
    assert_eq!(fixed_ver.normalized, "1.6.14");

    // 5. 即使日志里写着过期的旧版本且 deps.json 无 SMAPI 条目，config::versions 也优先返回最新 PE 版本
    file(
        e.logs.join("SMAPI-latest.txt"),
        "[10:00:00 INFO  SMAPI] SMAPI 4.0.0 with Stardew Valley 1.6.1 running on Windows\n",
    )?;
    file(
        game_dir.join("StardewModdingAPI.deps.json"),
        r#"{"targets":{".NETCoreApp,Version=v6.0":{"Stardew Valley/1.6.1":{}}}}"#,
    )?;
    assert_eq!(
        config::versions(&e.cfg.public.game_dir, &e.logs),
        (Some("1.6.15".into()), Some("4.5.2".into()))
    );

    // 6. 畸形、截断或不存在的文件安全返回 None
    assert!(pe_version::read_pe_version(&game_dir.join("missing.dll")).is_none());
    assert!(pe_version::parse_pe_version_bytes(b"").is_none());
    assert!(pe_version::parse_pe_version_bytes(b"MZ_TRUNCATED").is_none());
    let mut corrupted = sdv_bytes.clone();
    corrupted.truncate(0x90);
    assert!(pe_version::parse_pe_version_bytes(&corrupted).is_none());

    Ok(())
}

#[test]
fn scanner_parses_minimum_game_version_across_cold_and_warm_cache() -> Result {
    let (_t, mut e) = sandbox()?;
    file(
        e.mods().join("[1]功能性/StrictMod/manifest.json"),
        json!({
            "Name": "Strict Mod",
            "Author": "Tester",
            "Version": "2.1.0",
            "UniqueID": "tester.strictmod",
            "MinimumApiVersion": "4.5.0",
            "MinimumGameVersion": "1.6.15"
        })
        .to_string(),
    )?;
    file(
        e.mods().join("[1]功能性/PlainMod/manifest.json"),
        json!({
            "Name": "Plain Mod",
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": "tester.plainmod"
        })
        .to_string(),
    )?;

    // 连续两次扫描覆盖冷启动解析与 SQLite fingerprints v7 缓存反序列化
    for _ in 0..2 {
        e.invalidate_library();
        let strict = e.suite("uid:tester.strictmod")?;
        assert_eq!(
            strict.components[0].minimum_api_version.as_deref(),
            Some("4.5.0")
        );
        assert_eq!(
            strict.components[0].minimum_game_version.as_deref(),
            Some("1.6.15")
        );
        let plain = e.suite("uid:tester.plainmod")?;
        assert!(plain.components[0].minimum_game_version.is_none());
    }
    Ok(())
}

#[test]
fn f2_launch_version_gate_intercepts_once_and_supports_backup_all() -> Result {
    let (_t, mut e) = sandbox()?;
    install_stub_smapi_exe(&mut e)?;
    write_mock_save(&e, "太阳_413137557", "太阳", "阿太阳")?;
    write_mock_save(&e, "猫咪_415343088", "猫咪", "小猫")?;

    // 安装 3 个测试模组：分别触发 unmet_game、unmet_api 与 compat_unofficial
    file(
        e.mods().join("[1]功能性/FutureGameMod/manifest.json"),
        json!({
            "Name": "Future Game Mod",
            "Version": "1.0.0",
            "UniqueID": "test.futuregame",
            "MinimumGameVersion": "1.6.16"
        })
        .to_string(),
    )?;
    file(
        e.mods().join("[1]功能性/FutureApiMod/manifest.json"),
        json!({
            "Name": "Future Api Mod",
            "Version": "1.0.0",
            "UniqueID": "test.futureapi",
            "MinimumApiVersion": "4.6.0"
        })
        .to_string(),
    )?;
    file(
        e.mods().join("[1]功能性/UnofficialNeedMod/manifest.json"),
        json!({
            "Name": "甜蜜的床测试",
            "Version": "1.4.2",
            "UniqueID": "test.unofficialbed"
        })
        .to_string(),
    )?;
    e.db.put(
        "remote",
        "test.unofficialbed",
        &json!({
            "status": "unofficial",
            "unofficial_version": "1.4.3-unofficial.1",
            "unofficial_url": "https://smapi.io/mods#bed",
            "message": "broken, use unofficial version."
        }),
    )?;

    let game_dir = PathBuf::from(&e.cfg.public.game_dir);
    let sdv_dll = game_dir.join("Stardew Valley.dll");
    let smapi_dll = game_dir.join("StardewModdingAPI.dll");

    // 初始安装 1.6.14 + 4.5.2
    file(
        &sdv_dll,
        pe_version::build_minimal_pe_with_version((1, 6, 14, 24000), Some("1.6.14, , 24000,")),
    )?;
    file(
        &smapi_dll,
        pe_version::build_minimal_pe_with_version((4, 5, 2, 0), Some("4.5.2+commit1")),
    )?;

    // 1. 首次启动：尚无基线记录，不拦截并自动记录首份基线
    e.full_events.lock().unwrap().clear();
    let r1 = e.launch_game(LaunchGameRequest::default())?;
    assert!(r1.launched);
    assert!(r1.version_change.is_none());
    let _ = wait_for_exit_settled(&e)?;

    // 2. 指纹未变化时再次启动：直接放行
    e.full_events.lock().unwrap().clear();
    let r2 = e.launch_game(LaunchGameRequest::default())?;
    assert!(r2.launched);
    assert!(r2.version_change.is_none());
    let _ = wait_for_exit_settled(&e)?;

    // 3. 模拟游戏自动更新到 1.6.15（附加填充字节改变文件大小与指纹），SMAPI 仍停留在 4.5.2
    let mut sdv_1615 =
        pe_version::build_minimal_pe_with_version((1, 6, 15, 24356), Some("1.6.15, , 24356,"));
    sdv_1615.extend_from_slice(&[0u8; 32]);
    file(&sdv_dll, sdv_1615)?;
    e.invalidate_library();

    let blocked = e.launch_game(LaunchGameRequest::default())?;
    assert!(!blocked.launched);
    assert!(blocked.pid.is_none());
    let vc = blocked.version_change.expect("应返回版本变化拦截详情");
    assert!(vc.game_changed && !vc.smapi_changed);
    assert!(vc.smapi_lagging_behind_game);
    assert_eq!(vc.old_game_version.as_deref(), Some("1.6.14"));
    assert_eq!(vc.new_game_version.as_deref(), Some("1.6.15"));
    assert_eq!(vc.old_smapi_version.as_deref(), Some("4.5.2"));
    assert_eq!(vc.new_smapi_version.as_deref(), Some("4.5.2"));
    assert_eq!(
        vc.summary_zh,
        "星露谷从 1.6.14 更新到了 1.6.15，但 SMAPI 还是 4.5.2"
    );
    assert_eq!(vc.unmet_game_mods.len(), 1);
    assert_eq!(vc.unmet_game_mods[0].suite_key, "uid:test.futuregame");
    assert_eq!(
        vc.unmet_game_mods[0].required_version.as_deref(),
        Some("1.6.16")
    );
    assert_eq!(vc.unmet_api_mods.len(), 1);
    assert_eq!(vc.unmet_api_mods[0].suite_key, "uid:test.futureapi");
    assert_eq!(vc.compat_problem_mods.len(), 1);
    assert_eq!(vc.compat_problem_mods[0].reason_kind, "compat_unofficial");

    // 4. 玩家在检查框点击「先备份全部存档再启动」（acknowledge_version_change + backup_all_saves）
    e.full_events.lock().unwrap().clear();
    let confirmed = e.launch_game(LaunchGameRequest {
        acknowledge_version_change: true,
        backup_all_saves: true,
        ..Default::default()
    })?;
    assert!(confirmed.launched);
    assert!(confirmed.version_change.is_none());
    assert_eq!(confirmed.backups_created.len(), 2);
    let _ = wait_for_exit_settled(&e)?;

    // 5. 同一版本变化此后不再重复拦截
    e.full_events.lock().unwrap().clear();
    let r_next = e.launch_game(LaunchGameRequest::default())?;
    assert!(r_next.launched);
    assert!(r_next.version_change.is_none());
    let _ = wait_for_exit_settled(&e)?;

    // 6. 当 DLL 无可读 PE 版本资源时，兜底文案为「检测到游戏文件变了」
    file(&sdv_dll, b"OPAQUE_BINARY_WITHOUT_PE_VERSION_RESOURCE_12345")?;
    let fallback = e
        .launch_game(LaunchGameRequest::default())?
        .version_change
        .expect("无版本资源但指纹变化仍应拦截");
    assert!(fallback.new_game_version.is_none());
    assert_eq!(fallback.summary_zh, "检测到游戏文件变了");

    Ok(())
}

#[test]
fn f3_crash_log_streams_loaded_saves_and_savegameinfo_mtime_fallback() -> Result {
    let (_t, e) = sandbox()?;
    write_mock_save(&e, "猫咪_415343088", "猫咪", "小猫")?;
    write_mock_save(&e, "太阳_413137557", "太阳", "阿太阳")?;
    let saves_dir = Path::new(&e.cfg.public.saves_dir);

    // 1. 单行解析覆盖单机、多人主机与农场帮工变体
    assert_eq!(
        crash::extract_loaded_save(
            "[10:52:01 TRACE SMAPI] Context: loaded save '太阳_413137557', starting spring 1 Y1, locale set to zh-CN. Single-player."
        ),
        Some("太阳_413137557")
    );
    assert_eq!(
        crash::extract_loaded_save(
            "[21:03:19 TRACE SMAPI] Context: loaded save 'CoopFarm_999', starting fall 14 Y2, locale set to en. Main player with 3 player(s) online."
        ),
        Some("CoopFarm_999")
    );

    // 2. 构造超过 650 KiB 的超大日志（读档行位于文件头 200 字节处，超出 512 KiB 尾部截断窗口）
    let mut big_log = String::with_capacity(680 << 10);
    big_log.push_str("[20:00:01 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15\n");
    big_log.push_str("[20:00:05 INFO  SMAPI] Mods loaded and ready!\n");
    big_log.push_str(
        "[20:00:15 TRACE SMAPI] Context: loaded save '猫咪_415343088', starting spring 3 Y1, locale set to zh-CN. Single-player.\n",
    );
    big_log.push_str(
        "[20:05:22 TRACE SMAPI] Context: loaded save '太阳_413137557', starting summer 8 Y3, locale set to zh-CN. Single-player.\n",
    );
    while big_log.len() < (640 << 10) {
        big_log.push_str("[20:10:00 TRACE Content Patcher] Routine asset tick line padding.\n");
    }
    big_log.push_str("[20:30:00 TRACE SMAPI] Disposing...\n");
    file(e.logs.join("SMAPI-latest.txt"), &big_log)?;

    let pre = crash::snapshot_save_info_mtimes(saves_dir);
    let launched = std::time::SystemTime::now() - std::time::Duration::from_secs(30);
    let v = crash::record_exit_with_saves(
        &e.root,
        &e.logs,
        Some(saves_dir),
        Some(&pre),
        Some(0),
        launched,
        600,
    );
    assert_eq!(
        v.loaded_save_folders,
        vec!["猫咪_415343088".to_owned(), "太阳_413137557".to_owned()]
    );

    // 3. 日志缺失时兜底：仅外层存档文件夹 DirMtime 变化（子目录写入杂项文件）绝不能误判，只有内部 SaveGameInfo 文件 mtime 变新才命中
    fs::remove_file(e.logs.join("SMAPI-latest.txt"))?;
    let pre_before_run = crash::snapshot_save_info_mtimes(saves_dir);
    std::thread::sleep(std::time::Duration::from_millis(30));
    let run_launched = std::time::SystemTime::now();
    std::thread::sleep(std::time::Duration::from_millis(30));

    // 触碰「猫咪」存档外层目录（新建子文件刷新文件夹 mtime，但不动 SaveGameInfo 文件）
    file(saves_dir.join("猫咪_415343088/JsonAssets/touch.json"), "{}")?;
    // 真实更新「太阳」存档内部的 SaveGameInfo 文件
    write_mock_save(&e, "太阳_413137557", "太阳", "阿太阳")?;

    let v_fallback = crash::record_exit_with_saves(
        &e.root,
        &e.logs,
        Some(saves_dir),
        Some(&pre_before_run),
        Some(0),
        run_launched,
        120,
    );
    assert_eq!(
        v_fallback.loaded_save_folders,
        vec!["太阳_413137557".to_owned()],
        "外层目录 mtime 变化的存档不应被误判，仅 SaveGameInfo 文件变新的存档才应命中"
    );

    Ok(())
}

#[test]
fn f3_save_profile_mismatch_lifecycle_and_resolution() -> Result {
    let (_t, mut e) = sandbox()?;
    add(&e, "LightMod", "")?;
    add(&e, "SveMod", "")?;
    write_mock_save(&e, "太阳_413137557", "太阳", "阿太阳")?;
    write_mock_save(&e, "自由_999999", "自由农场", "旅人")?;
    let saves_dir = PathBuf::from(&e.cfg.public.saves_dir);

    let prof_light = e.create_profile(CreateProfileRequest {
        name: "轻量美化方案".into(),
        ..Default::default()
    })?;
    let prof_sve = e.create_profile(CreateProfileRequest {
        name: "SVE 大型扩展档".into(),
        bound_save_folder: Some("太阳_413137557".into()),
        ..Default::default()
    })?;

    // 切换到「轻量美化方案」
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_light.id.clone(),
        dry_run: false,
    })?;

    // 1. 游玩未绑定任何方案的存档：不产生提醒
    file(
        e.logs.join("SMAPI-latest.txt"),
        "[10:00:01 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15\n[10:00:10 TRACE SMAPI] Context: loaded save '自由_999999', starting spring 1 Y1, locale set to zh-CN. Single-player.\n",
    )?;
    let launched = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
    let v_unbound = crash::record_exit_with_saves(
        &e.root,
        &e.logs,
        Some(&saves_dir),
        None,
        Some(0),
        launched,
        60,
    );
    assert_eq!(v_unbound.loaded_save_folders, vec!["自由_999999"]);
    assert!(v_unbound.save_profile_mismatch.is_none());
    assert!(e.get_overview()?.save_profile_mismatch.is_none());

    // 2. 用「轻量美化方案」进了绑定「SVE 大型扩展档」的存档「太阳」（且未保存直接关游戏）：日志命中并持久化提醒
    file(
        e.logs.join("SMAPI-latest.txt"),
        "[11:00:01 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15\n[11:00:12 TRACE SMAPI] Context: loaded save '太阳_413137557', starting summer 5 Y2, locale set to zh-CN. Single-player.\n",
    )?;
    let v_mismatch = crash::record_exit_with_saves(
        &e.root,
        &e.logs,
        Some(&saves_dir),
        None,
        Some(0),
        launched,
        45,
    );
    let notice = v_mismatch
        .save_profile_mismatch
        .expect("退出判断应携带不一致提醒");
    assert_eq!(notice.save_folder, "太阳_413137557");
    assert_eq!(notice.farm_name, "太阳");
    assert_eq!(notice.farmer_name, "阿太阳");
    assert_eq!(
        notice.played_profile_id.as_deref(),
        Some(prof_light.id.as_str())
    );
    assert_eq!(notice.bound_profile_ids, vec![prof_sve.id.clone()]);
    assert_eq!(notice.bound_profile_names, vec!["SVE 大型扩展档"]);
    assert_eq!(notice.detected_via, "smapi_log");
    assert_eq!(
        notice.message_zh,
        "上次你用「轻量美化方案」玩了绑定「SVE 大型扩展档」的存档「太阳」"
    );
    assert_eq!(
        e.get_overview()?
            .save_profile_mismatch
            .expect("总览应携带待处理提醒")
            .message_zh,
        notice.message_zh
    );

    // 3. 玩家选择「改成绑定方案 A」（rebind_to_played）：清空原方案绑定并改绑到上次游玩的方案
    e.resolve_save_profile_mismatch(ResolveSaveProfileMismatchRequest {
        action: "rebind_to_played".into(),
    })?;
    assert!(e.get_overview()?.save_profile_mismatch.is_none());
    let saves_after = e.list_saves()?;
    let sun_save = saves_after
        .iter()
        .find(|s| s.folder_name == "太阳_413137557")
        .unwrap();
    assert_eq!(sun_save.bound_profile_ids, vec![prof_light.id.clone()]);
    assert_eq!(sun_save.bound_profile_names, vec!["轻量美化方案"]);

    // 4. 再次制造不一致（切到 SVE 方案去玩现已绑定轻量方案的太阳档），验证通过 switch_profile 切回正确方案时自动清除提醒
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_sve.id.clone(),
        dry_run: false,
    })?;
    let _ = crash::record_exit_with_saves(
        &e.root,
        &e.logs,
        Some(&saves_dir),
        None,
        Some(0),
        launched,
        30,
    );
    assert!(e.get_overview()?.save_profile_mismatch.is_some());
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_light.id.clone(),
        dry_run: false,
    })?;
    assert!(
        e.get_overview()?.save_profile_mismatch.is_none(),
        "切到该存档绑定的方案后提醒应自动清除"
    );

    // 5. 未选任何方案游玩已绑定存档 -> 请求 rebind_to_played 返回 INVALID_INPUT，dismiss 正常清除
    e.db.del("meta", "active")?;
    let v_no_prof = crash::record_exit_with_saves(
        &e.root,
        &e.logs,
        Some(&saves_dir),
        None,
        Some(0),
        launched,
        30,
    );
    assert!(v_no_prof
        .save_profile_mismatch
        .as_ref()
        .unwrap()
        .played_profile_id
        .is_none());
    let err_rebind = e
        .resolve_save_profile_mismatch(ResolveSaveProfileMismatchRequest {
            action: "rebind_to_played".into(),
        })
        .unwrap_err();
    assert_eq!(err_rebind.error, "INVALID_INPUT");
    let err_bad_act = e
        .resolve_save_profile_mismatch(ResolveSaveProfileMismatchRequest {
            action: "unknown_action".into(),
        })
        .unwrap_err();
    assert_eq!(err_bad_act.error, "INVALID_INPUT");
    e.resolve_save_profile_mismatch(ResolveSaveProfileMismatchRequest {
        action: "dismiss".into(),
    })?;
    assert!(e.get_overview()?.save_profile_mismatch.is_none());

    Ok(())
}

#[test]
fn f3_launch_for_save_covers_unbound_multiple_risk_and_version_confirm() -> Result {
    let (_t, mut e) = sandbox()?;
    install_stub_smapi_exe(&mut e)?;
    // 用真实的 Content Patcher 物品新增模组走 save_content.rs 完整识别链路（不依赖任何测试注入钩子）
    file(
        e.mods().join("分类/ContentMod/manifest.json"),
        json!({
            "Name": "ContentMod",
            "Author": "TestAuthor",
            "Version": "1.0.0",
            "UniqueID": "ContentMod",
            "ContentPackFor": {
                "UniqueID": "Pathoschild.ContentPatcher"
            }
        })
        .to_string(),
    )?;
    file(
        e.mods().join("分类/ContentMod/content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Objects",
                    "Entries": {
                        "{{ModId}}_Berry1": { "Name": "Berry1", "DisplayName": "星露测试果一" },
                        "{{ModId}}_Berry2": { "Name": "Berry2", "DisplayName": "星露测试果二" },
                        "{{ModId}}_Berry3": { "Name": "Berry3", "DisplayName": "星露测试果三" },
                        "{{ModId}}_Berry4": { "Name": "Berry4", "DisplayName": "星露测试果四" },
                        "{{ModId}}_Berry5": { "Name": "Berry5", "DisplayName": "星露测试果五" }
                    }
                }
            ]
        })
        .to_string(),
    )?;
    add(&e, "CosmeticMod", "")?;
    write_mock_save(&e, "太阳_413137557", "太阳", "阿太阳")?;
    write_mock_save(&e, "猫咪_415343088", "猫咪", "小猫")?;
    write_mock_save(&e, "新档_100001", "清晨农场", "农夫")?;

    // 先核对真实识别结果：ContentMod 被识别为会往存档加 5 种物品，CosmeticMod 无存档风险
    let content_suite = e.suite("uid:ContentMod")?;
    assert!(content_suite.adds_to_save);
    assert_eq!(content_suite.save_content.len(), 1);
    assert_eq!(content_suite.save_content[0].category, "items");
    assert_eq!(content_suite.save_content[0].count, 5);
    assert!(!e.suite("uid:CosmeticMod")?.adds_to_save);

    // 方案 Full：两个模组全开，绑定「猫咪」
    let prof_full = e.create_profile(CreateProfileRequest {
        name: "全开扩展方案".into(),
        bound_save_folder: Some("猫咪_415343088".into()),
        ..Default::default()
    })?;
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_full.id.clone(),
        dry_run: false,
    })?;

    // 停用 ContentMod 后捕获方案 Lite1 与 Lite2，均绑定「太阳」（形成多方案绑定）
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["uid:ContentMod".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    let prof_lite1 = e.create_profile(CreateProfileRequest {
        name: "太阳方案一".into(),
        bound_save_folder: Some("太阳_413137557".into()),
        ..Default::default()
    })?;
    let prof_lite2 = e.create_profile(CreateProfileRequest {
        name: "太阳方案二".into(),
        bound_save_folder: Some("太阳_413137557".into()),
        ..Default::default()
    })?;

    // 切回 Full 方案（此时 ContentMod 为启用状态）
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_full.id.clone(),
        dry_run: false,
    })?;

    // 1. 未绑定方案存档：launched_unbound 并返回当前 active_profile
    e.full_events.lock().unwrap().clear();
    let res_unbound = e.launch_for_save(LaunchForSaveRequest {
        save_folder: "新档_100001".into(),
        backup_save: Some(false),
        ..Default::default()
    })?;
    assert_eq!(res_unbound.status, "launched_unbound");
    assert_eq!(res_unbound.binding_state, "unbound");
    assert_eq!(
        res_unbound.active_profile.as_ref().map(|p| p.id.as_str()),
        Some(prof_full.id.as_str())
    );
    assert!(res_unbound.launch_result.as_ref().unwrap().launched);
    let _ = wait_for_exit_settled(&e)?;

    // 2. 多方案绑定未传 chosen_profile_id -> choose_profile
    let res_choose = e.launch_for_save(LaunchForSaveRequest {
        save_folder: "太阳_413137557".into(),
        ..Default::default()
    })?;
    assert_eq!(res_choose.status, "choose_profile");
    assert_eq!(res_choose.binding_state, "multiple");
    assert_eq!(res_choose.candidate_profiles.len(), 2);

    // 传入未绑定该存档的方案 ID -> INVALID_INPUT；传入不存在的方案 ID -> NOT_FOUND
    assert_eq!(
        e.launch_for_save(LaunchForSaveRequest {
            save_folder: "太阳_413137557".into(),
            chosen_profile_id: Some(prof_full.id.clone()),
            ..Default::default()
        })
        .unwrap_err()
        .error,
        "INVALID_INPUT"
    );
    assert_eq!(
        e.launch_for_save(LaunchForSaveRequest {
            save_folder: "太阳_413137557".into(),
            chosen_profile_id: Some("nonexistent_prof".into()),
            ..Default::default()
        })
        .unwrap_err()
        .error,
        "NOT_FOUND"
    );

    // 3. 真实 F1 存档风险：从 Full 切到 Lite1 会停用新增 5 种物品的 ContentMod -> needs_save_risk_confirm
    let res_risk = e.launch_for_save(LaunchForSaveRequest {
        save_folder: "太阳_413137557".into(),
        chosen_profile_id: Some(prof_lite1.id.clone()),
        ..Default::default()
    })?;
    assert_eq!(res_risk.status, "needs_save_risk_confirm");
    let sr = res_risk.switch_report.expect("应返回切换预览报告");
    assert_eq!(sr.save_content_risks.len(), 1);
    assert_eq!(sr.save_content_risks[0].suite_key, "uid:ContentMod");
    assert_eq!(sr.save_content_risks[0].reason_kind, "direct");
    assert_eq!(sr.save_content_risks[0].save_content[0].category, "items");
    assert_eq!(sr.save_content_risks[0].save_content[0].count, 5);
    assert_eq!(
        sr.save_content_risks[0].save_content[0].summary_zh,
        "新增 5 种物品"
    );
    assert_eq!(
        sr.active_bound_save_folder.as_deref(),
        Some("猫咪_415343088")
    );
    assert_eq!(sr.active_bound_save_farm_name.as_deref(), Some("猫咪"));
    // 拦截期间磁盘模组尚未被切换
    assert!(e.suite("uid:ContentMod")?.components[0].enabled);

    // 4. 同时叠加 F2 版本变化拦截：即使 confirm_save_risk=true，未确认版本变化前仍先拦在 needs_version_confirm 且不改模组目录
    let game_dir = PathBuf::from(&e.cfg.public.game_dir);
    let sdv_dll = game_dir.join("Stardew Valley.dll");
    file(
        &sdv_dll,
        pe_version::build_minimal_pe_with_version((1, 6, 14, 0), Some("1.6.14")),
    )?;
    let old_base = pe_version::probe_current_baseline(&game_dir);
    e.save_version_baseline(&old_base)?;
    let mut new_pe = pe_version::build_minimal_pe_with_version((1, 6, 15, 0), Some("1.6.15"));
    new_pe.extend_from_slice(&[1, 2, 3, 4]);
    file(&sdv_dll, new_pe)?;

    let res_ver = e.launch_for_save(LaunchForSaveRequest {
        save_folder: "太阳_413137557".into(),
        chosen_profile_id: Some(prof_lite1.id.clone()),
        confirm_save_risk: true,
        ..Default::default()
    })?;
    assert_eq!(res_ver.status, "needs_version_confirm");
    assert!(res_ver.version_change.is_some());
    assert!(
        e.suite("uid:ContentMod")?.components[0].enabled,
        "版本拦截返回前绝不能提前改动磁盘模组启用状态"
    );

    // 5. 玩家确认存档风险（附带额外备份旧方案绑定的猫咪档）并确认版本变化 -> 完整执行额外备份 + 切方案 + 备份太阳档 + 启动
    e.full_events.lock().unwrap().clear();
    let res_launched = e.launch_for_save(LaunchForSaveRequest {
        save_folder: "太阳_413137557".into(),
        chosen_profile_id: Some(prof_lite1.id.clone()),
        confirm_save_risk: true,
        extra_backup_save_folder: Some("猫咪_415343088".into()),
        acknowledge_version_change: true,
        ..Default::default()
    })?;
    assert_eq!(res_launched.status, "launched");
    assert_eq!(
        res_launched
            .extra_backup_created
            .as_ref()
            .map(|b| b.save_folder.as_str()),
        Some("猫咪_415343088")
    );
    let lr = res_launched.launch_result.expect("应返回启动结果");
    assert!(lr.launched);
    let auto_bkp = lr.backup_created.expect("按绑定方案启动应自动备份目标存档");
    assert_eq!(auto_bkp.save_folder, "太阳_413137557");
    assert_eq!(auto_bkp.label, "按存档启动前自动备份");
    assert!(!e.suite("uid:ContentMod")?.components[0].enabled);
    assert_eq!(e.active()?.as_deref(), Some(prof_lite1.id.as_str()));
    let _ = wait_for_exit_settled(&e)?;

    // 6. 已处于目标方案且目录无漂移时再次按单绑定方案启动：跳过重命名空事务（job_id 为 None）
    e.update_profile(UpdateProfileRequest {
        profile_id: prof_lite2.id,
        bound_save_folder: Some(String::new()),
        ..Default::default()
    })?;
    let jobs_before = e.list_jobs()?.len();
    e.full_events.lock().unwrap().clear();
    let res_same = e.launch_for_save(LaunchForSaveRequest {
        save_folder: "太阳_413137557".into(),
        ..Default::default()
    })?;
    assert_eq!(res_same.status, "launched");
    assert_eq!(res_same.binding_state, "single");
    assert!(res_same.switch_report.unwrap().job_id.is_none());
    assert_eq!(
        e.list_jobs()?.len(),
        jobs_before,
        "已在目标方案且无漂移时不应产生多余切换事务"
    );
    let _ = wait_for_exit_settled(&e)?;

    Ok(())
}

#[test]
fn f5_exit_resets_launch_progress_and_orders_events() -> Result {
    let (_t, mut e) = sandbox()?;
    install_stub_smapi_exe(&mut e)?;
    e.full_events.lock().unwrap().clear();

    let lr = e.launch_game(LaunchGameRequest::default())?;
    assert!(lr.launched);
    let _verdict = wait_for_exit_settled(&e)?;

    let evs = e.full_events.lock().unwrap().clone();
    let started_idx = evs
        .iter()
        .position(|ev| {
            ev.event_type == "game_status_changed"
                && ev.data.as_ref().and_then(|d| d["running"].as_bool()) == Some(true)
        })
        .expect("应发出启动事件");
    let stopped_idx = evs
        .iter()
        .position(|ev| {
            ev.event_type == "game_status_changed"
                && ev.data.as_ref().and_then(|d| d["running"].as_bool()) == Some(false)
                && ev.data.as_ref().and_then(|d| d["game_running"].as_bool()) == Some(false)
        })
        .expect("应发出退出事件");
    let reset_idx = evs
        .iter()
        .position(|ev| {
            ev.event_type == "smapi_launch_update"
                && ev.current == 0
                && ev.total == 0
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
        })
        .expect("应发出进度清零复位事件");

    assert!(
        started_idx < stopped_idx && stopped_idx < reset_idx,
        "退出事件须在启动事件之后，且紧接着发送清零加载进度的 smapi_launch_update"
    );
    assert!(!e.get_health()?.game_running);
    assert!(!e.get_overview()?.game_running);

    Ok(())
}

#[test]
fn f5_nested_parent_disabled_display_counts_and_enable_warning() -> Result {
    let (_t, mut e) = sandbox()?;

    // 1. 正常启用模组
    file(
        e.mods().join("[1]功能性/NormalMod/manifest.json"),
        json!({
            "Name": "Normal Mod",
            "Version": "1.0.0",
            "UniqueID": "test.normal"
        })
        .to_string(),
    )?;

    // 2. 跨套件父子嵌套：父模组已停用 (.BetterJunimos)，内部子模组文件夹自身未带点
    file(
        e.mods().join("[1]功能性/.BetterJunimos/manifest.json"),
        json!({
            "Name": "Better Junimos",
            "Version": "3.0.0",
            "UniqueID": "hawkfalcon.BetterJunimos",
            "UpdateKeys": ["Nexus:2221"]
        })
        .to_string(),
    )?;
    file(
        e.mods()
            .join("[1]功能性/.BetterJunimos/[CP] Better Junimos Config Wizard/manifest.json"),
        json!({
            "Name": "[CP] Better Junimos Config Wizard",
            "Version": "1.2.0",
            "UniqueID": "ceruleandeep.BetterJunimos.CP"
        })
        .to_string(),
    )?;

    // 3. 无父 manifest 的外层 `.` 包装文件夹停用：.UES/UnifiedExperienceSystem
    file(
        e.mods()
            .join("[2]New/.UES/UnifiedExperienceSystem/manifest.json"),
        json!({
            "Name": "UnifiedExperienceSystem",
            "Version": "1.1.0",
            "UniqueID": "Darkmushu.UnifiedExperienceSystem",
            "UpdateKeys": ["Nexus:34216"]
        })
        .to_string(),
    )?;

    let wiz = e.suite("uid:ceruleandeep.BetterJunimos.CP")?;
    assert_eq!(wiz.enabled_state, "enabled", "不改原 enabled_state 口径");
    assert!(
        wiz.components[0].enabled,
        "不改原 ModComponent.enabled 口径"
    );
    assert!(wiz.components[0].parent_disabled);
    assert_eq!(
        wiz.components[0].disabled_parent_name.as_deref(),
        Some("Better Junimos")
    );
    assert!(wiz.parent_disabled);
    assert_eq!(wiz.disabled_parent_name.as_deref(), Some("Better Junimos"));

    let ues = e.suite("nexus:34216")?;
    assert!(ues.components[0].enabled);
    assert!(ues.components[0].parent_disabled);
    assert_eq!(
        ues.components[0].disabled_parent_name.as_deref(),
        Some(".UES")
    );
    assert!(ues.parent_disabled);
    assert_eq!(ues.disabled_parent_name.as_deref(), Some(".UES"));

    // 校验 OverviewCounts 与 CategoryNode 停用计数：共 4 个套件，仅 NormalMod 计入 enabled_suites(1)，其余 3 个均计入 disabled_suites(3)
    let ov = e.get_overview()?;
    assert_eq!(ov.counts.total_suites, 4);
    assert_eq!(ov.counts.enabled_suites, 1);
    assert_eq!(ov.counts.disabled_suites, 3);
    assert_eq!(ov.counts.partial_suites, 0);

    let cat_func = ov
        .categories
        .iter()
        .find(|c| c.name == "[1]功能性")
        .unwrap();
    assert_eq!(
        (cat_func.total, cat_func.enabled, cat_func.disabled),
        (3, 1, 2)
    );
    let cat_new = ov.categories.iter().find(|c| c.name == "[2]New").unwrap();
    assert_eq!(
        (cat_new.total, cat_new.enabled, cat_new.disabled),
        (1, 0, 1)
    );

    // list_suites 按 enabled_filter 过滤的结果与总览计数严格一致
    assert_eq!(
        e.list_suites(SuiteQuery {
            enabled_filter: Some("enabled".into()),
            ..Default::default()
        })?
        .total,
        1
    );
    assert_eq!(
        e.list_suites(SuiteQuery {
            enabled_filter: Some("disabled".into()),
            ..Default::default()
        })?
        .total,
        3
    );

    // 先将子模组自身也停用为 `.[CP] Better Junimos Config Wizard`，再单独启用它 -> 应返回父模组停用提醒
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["uid:ceruleandeep.BetterJunimos.CP".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    let warn_res = e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["uid:ceruleandeep.BetterJunimos.CP".into()],
        enable: true,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert_eq!(warn_res.changed_count, 1);
    assert_eq!(
        warn_res.parent_disabled_warning.as_deref(),
        Some("父模组「Better Junimos」停用中，单独启用它也不会被游戏加载。")
    );

    // 对处于外层 `.UES` 内的套件调用启用 -> 应提示外层目录停用中
    let warn_dir = e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:34216".into()],
        enable: true,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert_eq!(
        warn_dir.parent_disabled_warning.as_deref(),
        Some("外层目录「.UES」停用中，单独启用它也不会被游戏加载。")
    );

    // 按分类一键同时启用父模组与子模组 -> 父模组一并启用，不应误报警告，且启用套件数升至 3
    let both_on = e.toggle_mods(ToggleModsRequest {
        target_type: "category".into(),
        targets: vec!["[1]功能性".into()],
        enable: true,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert!(both_on.parent_disabled_warning.is_none());
    let wiz_after = e.suite("uid:ceruleandeep.BetterJunimos.CP")?;
    assert!(!wiz_after.parent_disabled);
    assert!(!wiz_after.components[0].parent_disabled);
    assert_eq!(e.get_overview()?.counts.enabled_suites, 3);

    Ok(())
}

#[test]
#[ignore = "V1.5 第二阶段 B2 真实库只读复核（需 SDV_REAL_DATA_DIR，可选 SDV_REAL_GAME_DIR），校验前后快照哈希零变化"]
fn real_v15_b2_readonly_review() -> Result {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let Some(data_dir) = real_env_dir("SDV_REAL_DATA_DIR") else {
        return Ok(());
    };
    let game = real_env_dir("SDV_REAL_GAME_DIR")
        .or_else(|| config::detect().game_dir.map(PathBuf::from))
        .ok_or_else(|| AppError::not_found("未找到游戏根目录"))?;
    let mods_dir = game.join("Mods");
    let saves_dir = dirs::data_dir()
        .ok_or_else(invalid)?
        .join("StardewValley/Saves");
    let roots = [mods_dir.as_path(), saves_dir.as_path(), data_dir.as_path()];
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
    let (_tmp, mut e) = sandbox()?;
    for root in roots {
        assert!(root.is_dir() && !e.root.starts_with(root));
    }
    let before = snapshot()?;

    // 只读复制正式版 manager.db（含 -wal）到临时目录导入非敏感表，全程不读 settings.json
    let ro_db_dir = _tmp.path().join("ro_real_db");
    fs::create_dir_all(&ro_db_dir)?;
    for fname in ["manager.db", "manager.db-wal"] {
        let src = data_dir.join(fname);
        if src.is_file() {
            fs::copy(&src, ro_db_dir.join(fname))?;
        }
    }
    {
        let src_conn = rusqlite::Connection::open(ro_db_dir.join("manager.db"))?;
        e.db.transaction(|| {
            for table in [
                "remote",
                "translation_pairings",
                "deferred_suites",
                "suite_tags",
            ] {
                let mut stmt = src_conn.prepare(&format!("SELECT id, body FROM {table}"))?;
                let rows =
                    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                for row in rows {
                    let (k, body) = row?;
                    e.db.0.execute(
                        &format!("INSERT OR REPLACE INTO {table}(id, body) VALUES (?1, ?2)"),
                        [&k, &body],
                    )?;
                }
            }
            Ok(())
        })?;
    }

    e.cfg.public.game_dir = txt(&game);
    e.cfg.public.mods_dir = txt(&mods_dir);
    e.cfg.public.saves_dir = txt(&saves_dir);
    e.logs = config::logs();

    // 1. F2 复核：PE 版本读取、MinimumGameVersion / MinimumApiVersion 扫描与模拟更新检查
    let sdv_pe = pe_version::read_pe_version(&game.join("Stardew Valley.dll"))
        .expect("真实 Stardew Valley.dll 应解析出 PE 版本");
    let smapi_pe = pe_version::read_pe_version(&game.join("StardewModdingAPI.dll"))
        .expect("真实 StardewModdingAPI.dll 应解析出 PE 版本");
    let cur_baseline = pe_version::probe_current_baseline(&game);

    let overview = e.get_overview()?;
    let suites = e.lib()?.suites.clone();
    let min_api_comps = suites
        .iter()
        .flat_map(|s| &s.components)
        .filter(|c| c.minimum_api_version.is_some())
        .count();
    let min_api_suites = suites
        .iter()
        .filter(|s| s.components.iter().any(|c| c.minimum_api_version.is_some()))
        .count();
    let min_game_comps = suites
        .iter()
        .flat_map(|s| &s.components)
        .filter(|c| c.minimum_game_version.is_some())
        .count();
    let min_game_suites = suites
        .iter()
        .filter(|s| {
            s.components
                .iter()
                .any(|c| c.minimum_game_version.is_some())
        })
        .count();

    let sim_old = pe_version::VersionBaseline {
        game_dll: Some(pe_version::DllFingerprint {
            size: 1,
            mtime_ns: 1,
        }),
        smapi_dll: cur_baseline.smapi_dll.clone(),
        game_version: Some("1.6.14".into()),
        smapi_version: cur_baseline.smapi_version.clone(),
        recorded_at: now(),
    };
    let sim_vc = pe_version::build_version_change_check(&sim_old, &cur_baseline, &suites)
        .expect("模拟游戏更新应生成检查结果");

    // 2. F3 复核：真实 SMAPI-latest.txt 流式读档扫描 + 真实存档列表读取
    let real_latest = e.logs.join("SMAPI-latest.txt");
    let (real_log_ready, real_log_saves) = crash::scan_log_session(&real_latest);
    let real_saves = e.list_saves()?;
    // 在沙盒临时目录下拼接真实日志 + 真实存档名的读档行验证流式提取
    let synth_log = _tmp.path().join("synth-smapi-with-save.txt");
    let mut raw_log = fs::read(&real_latest).unwrap_or_default();
    if let Some(first_save) = real_saves.first() {
        raw_log.extend_from_slice(
            format!(
                "\n[10:55:00 TRACE SMAPI] Context: loaded save '{}', starting spring 1 Y1, locale set to zh-CN. Single-player.\n",
                first_save.folder_name
            )
            .as_bytes(),
        );
    }
    fs::write(&synth_log, &raw_log)?;
    let (synth_ready, synth_saves) = crash::scan_log_session(&synth_log);

    // 3. F5-2 复核：组件级与套件级 parent_disabled 明细及新旧口径总览计数对比
    let mut old_enabled_suites = 0u64;
    let mut old_disabled_suites = 0u64;
    let mut old_partial_suites = 0u64;
    for s in &suites {
        match s.enabled_state.as_str() {
            "enabled" => old_enabled_suites += 1,
            "disabled" => old_disabled_suites += 1,
            _ => old_partial_suites += 1,
        }
    }
    let parent_disabled_comps: Vec<Value> = suites
        .iter()
        .flat_map(|s| {
            s.components
                .iter()
                .filter(|c| c.parent_disabled)
                .map(move |c| {
                    json!({
                        "suite_key": s.suite_key,
                        "unique_id": c.unique_id,
                        "rel_path": c.rel_path,
                        "enabled": c.enabled,
                        "parent_disabled": c.parent_disabled,
                        "disabled_parent_name": c.disabled_parent_name,
                    })
                })
        })
        .collect();
    let parent_disabled_suites: Vec<Value> = suites
        .iter()
        .filter(|s| s.parent_disabled)
        .map(|s| {
            json!({
                "suite_key": s.suite_key,
                "display_name": s.display_name,
                "enabled_state": s.enabled_state,
                "parent_disabled": s.parent_disabled,
                "disabled_parent_name": s.disabled_parent_name,
            })
        })
        .collect();

    println!(
        "=== B2 REAL REVIEW ===\nSDV PE: {sdv_pe:?}\nSMAPI PE: {smapi_pe:?}\nmin_api: {min_api_comps} comps / {min_api_suites} suites\nmin_game: {min_game_comps} comps / {min_game_suites} suites\nsim_vc: summary={} compat_problems={:?}\nreal_log: ready={real_log_ready} saves={real_log_saves:?}\nsynth_log: ready={synth_ready} saves={synth_saves:?}\nreal_saves_count: {}\nparent_disabled_comps ({}): {parent_disabled_comps:#?}\nparent_disabled_suites ({}): {parent_disabled_suites:#?}\ncounts V1.4 -> V1.5: enabled {} -> {}, disabled {} -> {}, partial {} -> {} (total={})",
        sim_vc.summary_zh,
        sim_vc.compat_problem_mods,
        real_saves.len(),
        parent_disabled_comps.len(),
        parent_disabled_suites.len(),
        old_enabled_suites,
        overview.counts.enabled_suites,
        old_disabled_suites,
        overview.counts.disabled_suites,
        old_partial_suites,
        overview.counts.partial_suites,
        overview.counts.total_suites,
    );

    let after = snapshot()?;
    for ((name, (paths, hash)), (post, post_hash)) in ["Mods", "Saves", "data"]
        .into_iter()
        .zip(&before)
        .zip(&after)
    {
        assert!(
            paths == post && hash == post_hash,
            "{name} 文件快照发生变化！只读保证被破坏"
        );
    }
    println!(
        "READONLY HASH VERIFIED: Mods=({}, {:016x}), Saves=({}, {:016x}), data=({}, {:016x})",
        after[0].0.len(),
        after[0].1,
        after[1].0.len(),
        after[1].1,
        after[2].0.len(),
        after[2].1
    );

    Ok(())
}
