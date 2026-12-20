//! V1.6 Q 节（启动加速与耗时体检）第二阶段完整单测与真实数据离线验证工具
//!
//! 覆盖范围：
//! - 向后兼容反序列化与内置组件识别
//! - 8 阶段剖析与五大防误判守卫
//! - 增量启动日志跟踪器（阶段推进、ready 判定、5s 静默兜底、600s 安全上限、分片半行与截断重置）
//! - `boot_runs` 50 条记录 / 20 份日志快照保留淘汰与 2 MiB 截断
//! - 启动变动对比（新装/卸载/更新/启用/停用/优化项变化）
//! - `launch_game` 到达标题前退出（`exited_before_title`）与闪退（`crashed`）留痕且与既有闪退判定互不干扰
//! - `[管家] 音乐边播边读` 扫描与生成边界（Sound/Ambient/.wav/短音轨/动态 When/Include 子文件/已为 true/outdated 刷新）
//! - 旧版手工包 `Tisu.StreamedVorbisMusicOptimizer` 预览提示、同事务原地停用、后悔药联合回滚、revert 仅动管家包
//! - 游戏运行中拒绝 `apply_boot_optimization` / `revert_boot_optimization`
//! - `stardropium_sinz_cache_conflict` 结构化 `suggested_action` 门控（双开才给、单停/缺失不给、停用不改第三方 config.json）
//! - 环境变量门控的真实日志解析性能对比测试与真实 Mods 只读副本生成+52 首 OGG 头部校验测试

use super::*;

#[test]
fn audit_launch_probe_446() -> Result {
    let (_t, mut e) = sandbox()?;
    for n in 0..446 {
        let uid = format!("Probe.Pack{n}");
        write_cp_mod(
            e.mods(),
            &uid,
            &uid,
            &uid,
            &json!({"Format":"2.4.0","Changes":[]}),
        )?;
    }
    for name in ["A_1", "B_2", "C_3"] {
        let dir = e.save_path(name)?;
        file(dir.join("SaveGameInfo"), "<Farmer/>")?;
        file(dir.join(name), "<SaveGame/>")?;
    }
    e.sync_save_guard_before_launch(None)?;
    for target in [None, Some("A_1")] {
        let mut samples = vec![];
        for _ in 0..9 {
            let start = Instant::now();
            let result = e.sync_save_guard_before_launch(target)?;
            samples.push(start.elapsed().as_micros());
            assert_eq!(result.cached_saves, 3);
        }
        samples.sort();
        eprintln!("446 {target:?} us {samples:?}");
    }
    let mut changed = vec![];
    for n in 0..5 {
        let uid = format!("Extra.Pack{n}");
        write_cp_mod(
            e.mods(),
            &uid,
            &uid,
            &uid,
            &json!({"Format":"2.4.0","Changes":[]}),
        )?;
        let start = Instant::now();
        e.sync_save_guard_before_launch(None)?;
        changed.push(start.elapsed().as_micros());
    }
    assert_eq!(e.lib()?.suites.len(), 451);
    changed.sort();
    eprintln!(
        "external add us {changed:?} suites={}",
        e.lib()?.suites.len()
    );
    Ok(())
}

#[test]
fn audit_boot_preview_tracks_external_removal_at_446_components() -> Result {
    let (_t, mut e) = sandbox()?;
    for n in 0..446 {
        let uid = format!("Audit.Pack{n}");
        write_cp_mod(
            e.mods(),
            &uid,
            &uid,
            &uid,
            &json!({"Format":"2.4.0","Changes":[]}),
        )?;
    }
    let mut elapsed = Vec::new();
    for i in 0..4 {
        if i == 3 {
            fs::remove_dir_all(e.mods().join("Audit.Pack0"))?;
        }
        let start = Instant::now();
        e.preview_boot_optimizations()?;
        elapsed.push(start.elapsed().as_millis());
        assert_eq!(e.lib()?.suites.len(), if i == 3 { 445 } else { 446 });
    }
    eprintln!("446 个合成组件，首次、重复两次、移除后预览耗时（毫秒）{elapsed:?}");
    Ok(())
}

/// 生成一个满足最小体积（>= `bytes`）的假 OGG Vorbis 字节流（带合法 OggS + Vorbis 识别头 + EOS 尾页）
fn fake_ogg_bytes(total_len: usize, channels: u8, sample_rate: u32, granule: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(total_len.max(128));
    // 首页：OggS BOS 页，1 个 segment（30 字节 Vorbis Identification Header）
    out.extend_from_slice(b"OggS");
    out.push(0); // version
    out.push(0x02); // BOS
    out.extend_from_slice(&0u64.to_le_bytes()); // granule = 0
    out.extend_from_slice(&1u32.to_le_bytes()); // serial
    out.extend_from_slice(&0u32.to_le_bytes()); // page seq
    out.extend_from_slice(&0u32.to_le_bytes()); // crc placeholder
    out.push(1); // 1 segment
    out.push(30); // segment len = 30
                  // Vorbis Identification Header (30 bytes)
    out.push(0x01);
    out.extend_from_slice(b"vorbis");
    out.extend_from_slice(&0u32.to_le_bytes()); // vorbis version = 0
    out.push(channels);
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes()); // bitrate max
    out.extend_from_slice(&128_000i32.to_le_bytes()); // bitrate nominal
    out.extend_from_slice(&0i32.to_le_bytes()); // bitrate min
    out.push(0xB8); // blocksize
    out.push(0x01); // framing flag = 1

    // 填充中间占位数据
    let eos_len = 28usize;
    let pad_target = total_len.saturating_sub(eos_len);
    if out.len() < pad_target {
        out.resize(pad_target, 0);
    }

    // 尾页：OggS EOS 页，携带采样帧总数 granule
    out.extend_from_slice(b"OggS");
    out.push(0);
    out.push(0x04); // EOS
    out.extend_from_slice(&granule.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(0); // 0 segments
    out
}

/// 在沙盒内写入一个标准 Content Patcher 音乐内容包
fn write_cp_mod(
    mods_root: &Path,
    rel_dir: &str,
    uid: &str,
    name: &str,
    content_json: &Value,
) -> Result {
    let dir = mods_root.join(rel_dir);
    file(
        dir.join("manifest.json"),
        json!({
            "Name": name,
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": uid,
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    file(
        dir.join("content.json"),
        serde_json::to_string_pretty(content_json)?,
    )?;
    Ok(())
}

/// 构造一个用于单测的轻量 `StoredBootRun`
#[allow(clippy::too_many_arguments)]
fn make_stored_boot_run(
    run_id: &str,
    launched_at: &str,
    status: &str,
    profile_id: Option<&str>,
    total_ms: Option<u64>,
    fingerprint: &str,
    snapshot: Vec<boot_perf::BootSuiteSnapshotItem>,
    applied_opts: Vec<String>,
) -> boot_perf::StoredBootRun {
    let bd = BootTimingBreakdown {
        timing_source: "live_watch".into(),
        precision_ms: 500,
        reached_title_ready: status == "completed",
        title_ready_anchor: (status == "completed").then(|| "locale_set".into()),
        mods_ready_ms: total_ms.map(|t| t / 3),
        total_to_title_ms: total_ms,
        stages: (1..=8)
            .map(|order| BootStageTiming {
                stage_key: format!("stage_{order}"),
                order,
                title_zh: format!("阶段 {order}"),
                duration_ms: total_ms.unwrap_or(0) / 8,
                share_pct: 12.5,
                start_offset_ms: 0,
                end_offset_ms: 0,
                start_line: Some(1),
                end_line: Some(10),
                explain_zh: "测试阶段".into(),
                internal_elapsed_ms: None,
            })
            .collect(),
        ..Default::default()
    };
    boot_perf::StoredBootRun {
        summary: BootRunSummary {
            run_id: run_id.into(),
            launched_at: launched_at.into(),
            ready_at: (status == "completed").then(|| launched_at.into()),
            status: status.into(),
            profile_id: profile_id.map(String::from),
            profile_name: profile_id.map(|p| format!("方案 {p}")),
            target_save_folder: None,
            game_version: Some("1.6.15".into()),
            smapi_version: Some("4.5.2".into()),
            enabled_suite_count: snapshot.iter().filter(|s| s.effective_enabled).count() as u64,
            enabled_component_count: snapshot.iter().filter(|s| s.effective_enabled).count() as u64,
            loaded_mod_count: 100,
            content_pack_count: 120,
            mods_fingerprint: fingerprint.into(),
            timing_source: "live_watch".into(),
            mods_ready_ms: total_ms.map(|t| t / 3),
            total_to_title_ms: total_ms,
            delta_vs_prev_ms: None,
            diff_summary_zh: None,
            top_stages: vec![],
            top_slow_mods: vec![],
            applied_optimizations: applied_opts,
            has_log_snapshot: false,
        },
        breakdown: bd,
        suite_snapshot: snapshot,
    }
}

/// 在沙盒游戏根目录准备毫秒级退出的模拟 `StardewModdingAPI.exe`
fn install_stub_smapi_exe_v16(e: &mut Engine) -> Result {
    let cur = std::env::current_exe()?;
    let target = Path::new(&e.cfg.public.game_dir).join("StardewModdingAPI.exe");
    if fs::hard_link(&cur, &target).is_err() {
        fs::copy(&cur, &target)?;
    }
    e.cfg.public.launch_args = "--exact __sdv_noop_stub__".into();
    Ok(())
}

/// 等待异步启动监控任务完成退出与 `boot_runs` 落库
fn wait_for_launch_exit_v16(e: &Engine) -> AppResult<GameExitVerdict> {
    let deadline = Instant::now() + std::time::Duration::from_secs(8);
    while Instant::now() < deadline {
        let has_reset = e.full_events.lock().unwrap().iter().any(|ev| {
            ev.event_type == "smapi_launch_update"
                && ev.current == 0
                && ev.total == 0
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
        });
        if has_reset {
            if let Some(v) = e.get_last_game_exit()? {
                return Ok(v);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    Err(AppError::new("TIMEOUT", "等待模拟 SMAPI 退出超时"))
}

#[test]
fn v16_boot_contract_defaults_and_builtin_recognition() -> Result {
    let (_t, mut e) = sandbox()?;

    // 1. 空库下正式命令行为正常：list_boot_runs 返回空列表，preview 返回 not_needed，无日志时 detail 返回 NOT_FOUND
    let empty_runs = e.list_boot_runs(ListBootRunsRequest::default())?;
    assert!(empty_runs.runs.is_empty());
    assert_eq!(empty_runs.total_recorded, 0);
    assert_eq!(empty_runs.retention_limit, 50);
    assert_eq!(empty_runs.log_snapshot_retention_limit, 20);
    assert_eq!(
        e.get_boot_run_detail(BootRunDetailRequest::default())
            .unwrap_err()
            .error,
        "NOT_FOUND"
    );
    let preview = e.preview_boot_optimizations()?;
    assert_eq!(preview.items.len(), 1);
    assert_eq!(preview.items[0].optimization_id, "music_stream_vorbis");
    assert_eq!(preview.items[0].status, "not_needed");

    // 2. 验证旧版 V1.5 SmapiLogReport JSON 与不含 suggested_action 的 BootHealthAdvisory 100% 向后兼容
    let legacy_report: SmapiLogReport = serde_json::from_value(json!({
        "log_path": "SMAPI-latest.txt",
        "modified_at": null,
        "game_version": "1.6.15",
        "smapi_version": "4.5.2",
        "loaded_mod_count": 175,
        "content_pack_count": 273,
        "total_load_ms": 20000,
        "error_count": 0,
        "warn_count": 0,
        "alert_count": 0,
        "skipped_count": 0,
        "errors": [],
        "warnings": [],
        "alerts": [],
        "skipped_mods": [],
        "load_times_top": [],
        "issues": []
    }))?;
    assert!(legacy_report.boot_timing.is_none());

    let legacy_adv: BootHealthAdvisory = serde_json::from_value(json!({
        "advisory_id": "stardropium_sinz_cache_conflict",
        "severity": "recommend",
        "title_zh": "旧格式体检建议",
        "detail_zh": "无 suggested_action 字段",
        "estimated_saving_zh": null,
        "action_kind": "open_mod_config",
        "action_target": "nexus:37301",
        "related_suite_keys": ["nexus:37301"]
    }))?;
    assert!(legacy_adv.suggested_action.is_none());

    // 3. 验证内置优化包 UniqueID `SdvModManager.MusicStream` 被扫描器识别为内置组件，不混入用户模组汉化总览
    assert!(scanner::is_builtin_uid("SdvModManager.MusicStream"));
    file(
        e.mods().join("[管家] 音乐边播边读/manifest.json"),
        json!({
            "Name": "[管家] 音乐边播边读",
            "Author": "SdvModManager",
            "Version": "1.0.0",
            "UniqueID": "SdvModManager.MusicStream",
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    e.invalidate_library();
    let s = e.suite("uid:SdvModManager.MusicStream")?;
    assert!(s.is_builtin);
    let loc = e.get_localization_overview()?;
    assert_eq!(loc.total_suites, 0);
    assert_eq!(loc.excluded_builtin_count, 1);

    // 4. 验证新增 Q 节核心结构序列化往返一致
    let sample_diff = BootRunDiff {
        previous_run_id: "boot_001".into(),
        previous_launched_at: "2026-12-16T02:00:00Z".into(),
        previous_profile_name: Some("全扩展主档".into()),
        previous_total_ms: Some(78000),
        delta_ms: Some(41000),
        fingerprint_changed: true,
        installed: vec![BootModChangeItem {
            change_kind: "installed".into(),
            suite_key: "uid:luotianyimusicpack.qiyitu".into(),
            display_name: "星洛谷音乐包 V1.1".into(),
            category: "[2]New".into(),
            old_version: None,
            new_version: Some("1.1.0".into()),
        }],
        summary_zh: "这次比上次慢了 41 秒，期间新装了「星洛谷音乐包 V1.1」".into(),
        ..Default::default()
    };
    let roundtrip: BootRunDiff = serde_json::from_str(&serde_json::to_string(&sample_diff)?)?;
    assert_eq!(roundtrip, sample_diff);

    Ok(())
}

#[test]
fn boot_log_analyzer_stages_and_anti_misattribution() -> Result {
    // 构造还原 450 模组真实日志特征与典型误判陷阱的合成日志
    let sample_log = "\
[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15 build 24356 on Windows 11 (10.0.22631.0)
[10:00:00 TRACE SMAPI] Log started at 2026-12-17T02:00:00 UTC
[10:00:03 DEBUG SMAPI] Waiting for game to launch...
[10:00:04 TRACE game] Instance_Initialize() finished, elapsed = '00:00:00.5800000'
[10:00:04 DEBUG SMAPI] Loading mod metadata...
[10:00:08 DEBUG SMAPI] Loading mods...
[10:00:15 INFO  SMAPI] Loaded 175 mods:
[10:00:15 INFO  SMAPI] Loaded 273 content packs:
[10:00:15 DEBUG SMAPI]    No update keys
[10:00:15 DEBUG SMAPI]       - 模组管家·NPC 外观选择
[10:00:31 DEBUG SMAPI] Launching mods...
[10:00:32 INFO  Stardropium] Detected external image caching mod (SinZational Speedy Solutions / ClearGlasses). Delegating ModContentManager image cache to prevent duplicate hook conflicts.
[10:00:35 DEBUG SMAPI] Mods loaded and ready!
[10:00:36 TRACE game] setGameMode( 'titleScreenGameMode (0)' )
[10:00:36 TRACE SMAPI] Running on GPU: Intel(R) RaptorLake-S Mobile Graphics Controller
[10:00:36 TRACE game] Instance_LoadContent() finished, elapsed = '00:00:17.4500000'
[10:00:37 INFO  SMAPI] Type 'help' for help, or 'help <cmd>' for a command's usage
[10:00:38 TRACE Fashion Sense] Loading hairstyles from pack: Kkunma Hairstyle Bundle 1.0.0 by halpyy
[10:00:41 TRACE Fashion Sense] Loading accessories from pack: Kkunma Hairstyle Bundle 1.0.0 by halpyy
[10:00:42 TRACE Alternative Textures] [(AT) H&W Restaurant Furniture - Chocolate] finished loading in 1.96 seconds
[10:00:45 TRACE Content Patcher] SpaceCore added 4 custom tokens with prefix 'spacechase0.SpaceCore/': CurrentEventId.
[10:00:47 WARN  Content Patcher] Ignored Sharogg's Tilesheets > 'rcti-light' token: its When field is invalid: Mod or pack not found..
[10:00:59 TRACE Content Patcher] Requested cache invalidation for all assets matching a predicate.
[10:00:59 TRACE Event Lookup] Loading LooseSprites/Cursors
[10:01:01 TRACE SMAPI] Content Patcher edited LooseSprites/Cursors (for the '猫露谷物语Cat Valley UI' content pack).
[10:01:05 TRACE SMAPI] Content Patcher edited LooseSprites/Cursors (for the 'DBB's Victorian Gothic UI' content pack).
[10:01:05 TRACE Event Lookup] Loading Data/AudioChanges
[10:01:05 TRACE SMAPI] Content Patcher edited Data/AudioChanges (for the 'Ridgeside Village (Content Patcher component)' content pack).
[10:01:05 TRACE SMAPI] Content Patcher edited Data/AudioChanges (for the 'Weather Wonders - Stable' content pack).
[10:01:05 TRACE SMAPI] Invalidated 85 asset names (Data/AudioChanges, LooseSprites/Cursors).
Propagated 85 core assets (Data/AudioChanges, LooseSprites/Cursors).
[10:01:19 ERROR game] Error loading sound: D:\\Mods\\Music\\TianYi_Music_3.wav
IOException: The process cannot access the file because it is being used by another process.
   at StardewValley.Audio.AudioCueModificationManager.ApplyCueModification_PatchedBy<SinZ.SpeedySolutions>(AudioCueModificationManager this, String key)
[10:01:20 TRACE game] LocalizedContentManager.CurrentLanguageCode CHANGING from 'en' to 'zh'
[10:01:21 TRACE Content Patcher] Requested cache invalidation for all assets matching a predicate.
[10:01:21 TRACE Event Lookup] Loading LooseSprites/Cursors.zh-CN
[10:01:24 TRACE SMAPI] Content Patcher edited LooseSprites/Cursors.zh-CN (for the '猫露谷物语Cat Valley UI' content pack).
[10:01:29 TRACE SMAPI] Content Patcher edited LooseSprites/Cursors.zh-CN (for the 'DBB's Victorian Gothic UI' content pack).
[10:01:30 TRACE SMAPI] Invalidated 27 asset names (LooseSprites/Cursors).
Propagated 27 core assets (LooseSprites/Cursors).
[10:01:30 TRACE SMAPI] Context: locale set to zh (zh-CN).
[10:01:30 TRACE game] Window_ClientSizeChanged(); Window.ClientBounds={X:0 Y:0 Width:2560 Height:1440}
[10:05:00 TRACE SMAPI] Context: loaded save '太阳_413137557', starting spring 1 Y1.
";

    let suites = vec![
        ModSuite {
            suite_key: "nexus:39379".into(),
            display_name: "猫露谷物语Cat Valley UI".into(),
            category: "[1]美化包".into(),
            components: vec![ModComponent {
                unique_id: "RimeNovi.CatValley".into(),
                name: "猫露谷物语Cat Valley UI".into(),
                enabled: true,
                ..Default::default()
            }],
            ..Default::default()
        },
        ModSuite {
            suite_key: "nexus:35996".into(),
            display_name: "DBB's Victorian Gothic UI".into(),
            category: "[1]美化包".into(),
            components: vec![ModComponent {
                unique_id: "DBB.VictorianGothicUI".into(),
                name: "DBB's Victorian Gothic UI".into(),
                enabled: true,
                ..Default::default()
            }],
            ..Default::default()
        },
    ];

    let report = smapi_log::parse_text(sample_log, &suites);
    let bd = report.boot_timing.expect("应生成启动耗时剖析结果");

    assert!(bd.reached_title_ready);
    assert_eq!(bd.mods_ready_ms, Some(35_000));
    assert_eq!(bd.total_to_title_ms, Some(90_000));
    assert_eq!(bd.stages.len(), 8);
    let sum_stages: u64 = bd.stages.iter().map(|s| s.duration_ms).sum();
    assert_eq!(sum_stages, 90_000, "8 个阶段首尾衔接之和必须严格等于总耗时");

    assert!(
        !bd.slow_mods
            .iter()
            .any(|m| m.mod_name.contains("NPC 外观选择") || m.mod_name.contains("Sharogg")),
        "不应误判列表末尾或静默期偶发警告模组: {:?}",
        bd.slow_mods
    );

    let gothic = bd
        .slow_mods
        .iter()
        .find(|m| m.matched_suite_key.as_deref() == Some("nexus:35996"))
        .expect("应命中 DBB's Victorian Gothic UI");
    assert_eq!(gothic.duration_ms, 9_000);
    assert_eq!(gothic.hit_count, 2);

    let cat_ui = bd
        .slow_mods
        .iter()
        .find(|m| m.matched_suite_key.as_deref() == Some("nexus:39379"))
        .expect("应命中猫露谷物语Cat Valley UI");
    assert_eq!(cat_ui.duration_ms, 5_000);

    let at_pack = bd
        .slow_mods
        .iter()
        .find(|m| m.mod_name.contains("H&W Restaurant Furniture - Chocolate"))
        .expect("应命中 AT 自报耗时包");
    assert_eq!(at_pack.evidence_kind, "self_reported");
    assert_eq!(at_pack.confidence, "exact");
    assert_eq!(at_pack.duration_ms, 1_960);

    assert!(bd.is_integrated_gpu);
    let adv_ids: Vec<&str> = bd
        .advisories
        .iter()
        .map(|a| a.advisory_id.as_str())
        .collect();
    assert!(adv_ids.contains(&"integrated_gpu_detected"), "{adv_ids:?}");
    assert!(adv_ids.contains(&"duplicate_ui_themes"), "{adv_ids:?}");
    assert!(adv_ids.contains(&"unstreamed_music_ogg"), "{adv_ids:?}");
    assert!(
        adv_ids.contains(&"speedy_audio_file_lock_race"),
        "{adv_ids:?}"
    );
    assert!(
        adv_ids.contains(&"stardropium_sinz_cache_conflict"),
        "{adv_ids:?}"
    );
    // suites 中未装 SinZ/Stardropium，冲突规则照常返回但 suggested_action 必须为 None
    let conflict = bd
        .advisories
        .iter()
        .find(|a| a.advisory_id == "stardropium_sinz_cache_conflict")
        .unwrap();
    assert!(conflict.suggested_action.is_none());

    // 防误判验证 2：不含 SinZ 堆栈的普通音频错误不误报 SinZ 冲突；未装 Event Lookup 时 Data/AudioChanges 后的音频解压阻塞不冤枉下一个贴图包
    let no_event_lookup_log = "\
[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15 build 24356 on Windows 11
[10:00:05 DEBUG SMAPI] Loading mod metadata...
[10:00:06 DEBUG SMAPI] Loading mods...
[10:00:20 DEBUG SMAPI] Mods loaded and ready!
[10:00:21 INFO  SMAPI] Type 'help' for help
[10:00:25 TRACE Content Patcher] SpaceCore added 4 custom tokens with prefix 'spacechase0.SpaceCore/': CurrentEventId.
[10:00:35 TRACE Content Patcher] Requested cache invalidation for all assets matching a predicate.
[10:00:36 TRACE SMAPI] Content Patcher edited Data/AudioChanges (for the 'Ridgeside Village' content pack).
[10:00:56 TRACE SMAPI] Content Patcher edited Minigames/TitleButtons (for the '猫露谷物语Cat Valley UI' content pack).
[10:00:57 ERROR game] Error loading sound: D:\\Mods\\BadPack\\broken.ogg
[10:00:58 TRACE SMAPI] Context: locale set to zh (zh-CN).
";
    let rep2 = smapi_log::parse_text(no_event_lookup_log, &suites);
    let bd2 = rep2.boot_timing.expect("应生成启动耗时剖析结果");
    assert!(
        !bd2.slow_mods.iter().any(|m| m.mod_name.contains("Cat Valley")),
        "Data/AudioChanges 后的 20s 音频解压停顿不应误扣到紧邻的 Minigames/TitleButtons 编辑包: {:?}",
        bd2.slow_mods
    );
    assert!(!bd2
        .advisories
        .iter()
        .any(|a| a.advisory_id == "speedy_audio_file_lock_race"));
    assert!(bd2
        .advisories
        .iter()
        .any(|a| a.advisory_id == "unstreamed_music_ogg"));

    Ok(())
}

#[test]
fn boot_live_tracker_stages_fallbacks_and_timeout() -> Result {
    // 1. 中文 8 阶段完整增量分片喂入（含跨块半行切分）+ 静默期防早判守卫
    let mut tr = boot_perf::BootLiveTracker::new();
    let chunk1 = b"[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15 build 24356\n[10:00:03 DEBUG SMAPI] Loading mod meta";
    let chunk2 = b"data...\n[10:00:06 DEBUG SMAPI] Loading mods...\n[10:00:10 INFO  SMAPI] Loaded 175 mods:\n[10:00:10 INFO  SMAPI] Loaded 273 content packs:\n";
    assert!(tr.ingest_bytes(chunk1, 450));
    assert_eq!(tr.process_spawn_ms, Some(450));
    assert_eq!(tr.smapi_version.as_deref(), Some("4.5.2"));
    assert_eq!(tr.game_version.as_deref(), Some("1.6.15"));
    assert_eq!(tr.sub_phase, "smapi_init");

    assert!(tr.ingest_bytes(chunk2, 6_200));
    assert_eq!(tr.sub_phase, "dll_load_and_entry");
    assert_eq!(tr.loaded_mods, 175);
    assert_eq!(tr.loaded_packs, 273);

    tr.push_line("[10:00:22 DEBUG SMAPI] Mods loaded and ready!", 22_300);
    assert_eq!(tr.mods_ready_ms, Some(22_300));
    assert!(
        !tr.reached_title_ready,
        "Mods loaded and ready 不应提前判 ready"
    );
    assert_eq!(tr.sub_phase, "game_load_content");

    tr.push_line(
        "[10:00:24 TRACE game] Instance_LoadContent() finished, elapsed = '00:00:18.1000000'",
        24_100,
    );
    tr.push_line("[10:00:24 INFO  SMAPI] Type 'help' for help", 24_500);
    assert_eq!(tr.sub_phase, "game_launched_event");

    tr.push_line(
        "[10:00:32 TRACE Content Patcher] SpaceCore added 4 custom tokens with prefix 'x': Y.",
        32_000,
    );
    assert_eq!(tr.sub_phase, "cp_first_tick_parse");
    // CP 静默解析 12 秒期间，5 秒兜底绝不可误触发 ready
    assert!(!tr.tick_timers(44_000));
    assert!(!tr.reached_title_ready);

    tr.push_line(
        "[10:00:46 TRACE Content Patcher] Requested cache invalidation for all assets matching a predicate.",
        46_000,
    );
    assert_eq!(tr.sub_phase, "first_tick_asset_propagation");
    // 首帧音频同步解压 20 秒静默期间，未见 Propagated 前绝不可误触发 ready
    assert!(!tr.tick_timers(66_000));
    assert!(!tr.reached_title_ready);

    tr.push_line("Propagated 85 core assets (Data/AudioChanges).", 66_500);
    tr.push_line(
        "[10:01:07 TRACE game] LocalizedContentManager.CurrentLanguageCode CHANGING from 'en' to 'zh'",
        67_200,
    );
    assert_eq!(tr.sub_phase, "locale_switch_propagation");
    // 语言切换阶段重算贴图 6 秒静默期间绝不可误触发 ready
    assert!(!tr.tick_timers(73_200));
    assert!(!tr.reached_title_ready);

    tr.push_line(
        "[10:01:15 TRACE SMAPI] Context: locale set to zh (zh-CN).",
        75_400,
    );
    assert!(tr.reached_title_ready);
    assert_eq!(tr.title_ready_anchor, Some("locale_set"));
    assert_eq!(tr.title_ready_ms, Some(75_400));
    assert_eq!(tr.sub_phase, "title_ready");
    assert_eq!(tr.sub_phase_zh(), "游戏已到标题画面");

    let bd = tr.build_live_breakdown(&[], 75_400);
    assert_eq!(bd.timing_source, "live_watch");
    assert_eq!(bd.precision_ms, 500);
    assert_eq!(bd.process_spawn_ms, Some(450));
    assert_eq!(bd.mods_ready_ms, Some(22_300));
    assert_eq!(bd.total_to_title_ms, Some(75_400));
    let sum: u64 = bd.stages.iter().map(|s| s.duration_ms).sum();
    assert_eq!(
        sum, 75_400,
        "live_watch 8 阶段之和必须严格等于 total_to_title_ms"
    );

    // 2. 极简无 CP 环境：`Type 'help' for help` 后静默 5 秒触发 console_help_fallback
    let mut min_tr = boot_perf::BootLiveTracker::new();
    min_tr.push_line(
        "[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15",
        300,
    );
    min_tr.push_line("[10:00:02 DEBUG SMAPI] Mods loaded and ready!", 2_100);
    min_tr.push_line("[10:00:03 INFO  SMAPI] Type 'help' for help", 3_000);
    assert!(!min_tr.tick_timers(7_999), "静默不足 5 秒不应提前判就绪");
    assert!(!min_tr.reached_title_ready);
    assert!(min_tr.tick_timers(8_000), "静默满 5 秒应触发兜底就绪");
    assert!(min_tr.reached_title_ready);
    assert_eq!(min_tr.title_ready_anchor, Some("console_help_fallback"));
    assert_eq!(min_tr.title_ready_ms, Some(3_000));

    // 3. 英文原版有 CP 无语言切换：Propagated 后静默 5 秒触发 first_tick_propagated
    let mut en_tr = boot_perf::BootLiveTracker::new();
    en_tr.push_line(
        "[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15",
        300,
    );
    en_tr.push_line("[10:00:10 DEBUG SMAPI] Mods loaded and ready!", 10_000);
    en_tr.push_line("[10:00:12 INFO  SMAPI] Type 'help' for help", 12_000);
    en_tr.push_line(
        "[10:00:20 TRACE Content Patcher] Requested cache invalidation for all assets matching a predicate.",
        20_000,
    );
    en_tr.push_line("Propagated 32 core assets (Data/AudioChanges).", 24_000);
    assert!(!en_tr.tick_timers(28_999));
    assert!(en_tr.tick_timers(29_000));
    assert!(en_tr.reached_title_ready);
    assert_eq!(en_tr.title_ready_anchor, Some("first_tick_propagated"));
    assert_eq!(en_tr.title_ready_ms, Some(24_000));

    // 4. 600 秒安全上限：长时间未到达标题画面时触发 timed_out 且不误判为 completed
    let mut timeout_tr = boot_perf::BootLiveTracker::new();
    timeout_tr.push_line(
        "[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15",
        500,
    );
    timeout_tr.push_line("[10:00:10 DEBUG SMAPI] Loading mods...", 10_000);
    assert!(!timeout_tr.tick_timers(599_999));
    assert!(!timeout_tr.timed_out);
    assert!(timeout_tr.tick_timers(600_000));
    assert!(timeout_tr.timed_out);
    assert!(!timeout_tr.reached_title_ready);

    // 5. 文件增量轮询与文件截断重置验证
    let tmp = tempfile::tempdir()?;
    let log_f = tmp.path().join("SMAPI-latest.txt");
    fs::write(
        &log_f,
        "[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15\n",
    )?;
    let mut file_tr = boot_perf::BootLiveTracker::new();
    assert!(file_tr.poll_file(&log_f, 400)?);
    assert_eq!(file_tr.line_count, 1);
    assert!(!file_tr.poll_file(&log_f, 900)?, "文件无追加时不重复解析");
    // 模拟 SMAPI 新启动截断覆写日志文件
    fs::write(&log_f, "[11:00:00 INFO  SMAPI] SMAPI 4.5.2\n")?;
    assert!(file_tr.poll_file(&log_f, 1_400)?);
    assert_eq!(file_tr.line_count, 1, "文件变短后应自动重置状态机");

    Ok(())
}

#[test]
fn boot_runs_retention_50_and_log_snapshots_20() -> Result {
    let (_t, mut e) = sandbox()?;

    // 连续写入 55 条启动记录（每条均带日志快照）
    for i in 1..=55u32 {
        let rid = format!("boot_test_{i:03}");
        let ts = format!("2026-12-17T00:{:02}:{:02}Z", i / 60, i % 60);
        let profile = if i % 2 == 0 {
            Some("prof_a")
        } else {
            Some("prof_b")
        };
        let rec = make_stored_boot_run(
            &rid,
            &ts,
            "completed",
            profile,
            Some(50_000 + u64::from(i) * 1_000),
            &format!("{i:016x}"),
            vec![],
            vec![],
        );
        let log_body = if i == 55 {
            // 验证 2 MiB 快照截断上限（带中文多字节字符边界保护）
            "中文日志测试行\n".repeat(120_000)
        } else {
            format!("[10:00:00 INFO  SMAPI] run {i}\n")
        };
        boot_perf::persist_and_prune_boot_run(&e.root, &e.db, rec, Some(&log_body))?;
    }

    let list = e.list_boot_runs(ListBootRunsRequest::default())?;
    assert_eq!(list.total_recorded, 50, "最多保留最近 50 条启动记录");
    assert_eq!(list.runs.len(), 50);
    assert_eq!(list.runs[0].run_id, "boot_test_055");
    assert_eq!(list.runs[49].run_id, "boot_test_006");
    assert_eq!(list.fastest_total_ms, Some(56_000));
    // 50 条偶数项（56000..=105000）中位数为 (80000 + 81000) / 2 = 80500
    assert_eq!(list.median_total_ms, Some(80_500));

    // 前 20 条保留原始日志快照，第 21~50 条淘汰 .txt 但保留结构化 breakdown
    for (idx, r) in list.runs.iter().enumerate() {
        let snap = e.root.join("boot_logs").join(format!("{}.txt", r.run_id));
        if idx < 20 {
            assert!(r.has_log_snapshot, "第 {} 条应保留日志快照", idx + 1);
            assert!(snap.is_file(), "快照文件应存在: {}", r.run_id);
        } else {
            assert!(!r.has_log_snapshot, "第 {} 条日志快照应已淘汰", idx + 1);
            assert!(!snap.exists(), "淘汰的快照文件应已删除: {}", r.run_id);
        }
    }
    let snap_files: Vec<_> = fs::read_dir(e.root.join("boot_logs"))?
        .flatten()
        .filter(|x| txt(x.file_name()).ends_with(".txt"))
        .collect();
    assert_eq!(snap_files.len(), 20, "boot_logs 目录应恰好保留 20 份快照");

    // 校验 2 MiB 截断上限与 UTF-8 完整性
    let big_snap = fs::read(e.root.join("boot_logs/boot_test_055.txt"))?;
    assert!(big_snap.len() <= boot_perf::BOOT_LOG_MAX_BYTES);
    assert!(std::str::from_utf8(&big_snap).is_ok());

    // 第 25 条虽无 .txt 快照，get_boot_run_detail 仍能秒读完整结构化 8 阶段拆分
    let older_detail = e.get_boot_run_detail(BootRunDetailRequest {
        run_id: Some("boot_test_030".into()),
        ..Default::default()
    })?;
    assert_eq!(older_detail.breakdown.stages.len(), 8);
    assert!(older_detail.log_path.is_none());

    // profile_id 筛选与 limit 参数生效
    let filtered = e.list_boot_runs(ListBootRunsRequest {
        limit: Some(5),
        profile_id: Some("prof_a".into()),
    })?;
    assert_eq!(filtered.runs.len(), 5);
    assert!(filtered
        .runs
        .iter()
        .all(|r| r.profile_id.as_deref() == Some("prof_a")));

    Ok(())
}

#[test]
fn boot_run_diff_and_detail_modes() -> Result {
    let (_t, mut e) = sandbox()?;

    let snap_prev = vec![
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:100".into(),
            display_name: "将被卸载的模组".into(),
            category: "[1]功能性".into(),
            installed_version: "1.0.0".into(),
            effective_enabled: true,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:200".into(),
            display_name: "将被更新的模组".into(),
            category: "[1]SVE".into(),
            installed_version: "1.14.0".into(),
            effective_enabled: true,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:300".into(),
            display_name: "将被启用的模组".into(),
            category: "[1]美化包".into(),
            installed_version: "2.0.0".into(),
            effective_enabled: false,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:400".into(),
            display_name: "将被停用的模组".into(),
            category: "[1]美化包".into(),
            installed_version: "3.0.0".into(),
            effective_enabled: true,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "uid:SdvModManager.MusicStream".into(),
            display_name: "[管家] 音乐边播边读".into(),
            category: "未分类".into(),
            installed_version: "1.0.0".into(),
            effective_enabled: false,
            is_builtin: true,
        },
    ];
    let snap_cur = vec![
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:200".into(),
            display_name: "将被更新的模组".into(),
            category: "[1]SVE".into(),
            installed_version: "1.15.2".into(),
            effective_enabled: true,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:300".into(),
            display_name: "将被启用的模组".into(),
            category: "[1]美化包".into(),
            installed_version: "2.0.0".into(),
            effective_enabled: true,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:400".into(),
            display_name: "将被停用的模组".into(),
            category: "[1]美化包".into(),
            installed_version: "3.0.0".into(),
            effective_enabled: false,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "nexus:500".into(),
            display_name: "新装的音乐包".into(),
            category: "[2]New".into(),
            installed_version: "1.2.0".into(),
            effective_enabled: true,
            is_builtin: false,
        },
        boot_perf::BootSuiteSnapshotItem {
            suite_key: "uid:SdvModManager.MusicStream".into(),
            display_name: "[管家] 音乐边播边读".into(),
            category: "未分类".into(),
            installed_version: "1.0.0".into(),
            effective_enabled: true,
            is_builtin: true,
        },
    ];

    let r1 = make_stored_boot_run(
        "boot_diff_1",
        "2026-12-17T01:00:00Z",
        "completed",
        Some("prof_main"),
        Some(90_000),
        "aaaaaaaaaaaaaaaa",
        snap_prev,
        vec![],
    );
    let r2 = make_stored_boot_run(
        "boot_diff_2",
        "2026-12-17T02:00:00Z",
        "completed",
        Some("prof_main"),
        Some(65_000),
        "bbbbbbbbbbbbbbbb",
        snap_cur,
        vec!["music_stream_vorbis".into()],
    );
    boot_perf::persist_and_prune_boot_run(&e.root, &e.db, r1, Some("[10:00:00 INFO  SMAPI] r1\n"))?;
    boot_perf::persist_and_prune_boot_run(&e.root, &e.db, r2, Some("[10:00:00 INFO  SMAPI] r2\n"))?;

    let detail = e.get_boot_run_detail(BootRunDetailRequest {
        run_id: Some("boot_diff_2".into()),
        ..Default::default()
    })?;
    let diff = detail.diff.expect("应自动对比上一条已完成记录");
    assert_eq!(diff.previous_run_id, "boot_diff_1");
    assert_eq!(diff.delta_ms, Some(-25_000));
    assert!(diff.fingerprint_changed);
    assert_eq!(diff.installed.len(), 1);
    assert_eq!(diff.installed[0].suite_key, "nexus:500");
    assert_eq!(diff.uninstalled.len(), 1);
    assert_eq!(diff.uninstalled[0].suite_key, "nexus:100");
    assert_eq!(diff.updated.len(), 1);
    assert_eq!(diff.updated[0].old_version.as_deref(), Some("1.14.0"));
    assert_eq!(diff.updated[0].new_version.as_deref(), Some("1.15.2"));
    assert_eq!(diff.enabled.len(), 1);
    assert_eq!(diff.enabled[0].suite_key, "nexus:300");
    assert_eq!(diff.disabled.len(), 1);
    assert_eq!(diff.disabled[0].suite_key, "nexus:400");
    assert_eq!(
        diff.optimization_changes,
        vec!["启用了「[管家] 音乐边播边读」"]
    );
    assert!(diff.summary_zh.contains("快了 25 秒"));
    assert!(diff.summary_zh.contains("音乐边播边读"));

    // 校验 `log_path` 只读剖析模式与越界路径拒绝
    file(
        e.logs.join("SMAPI-latest.txt"),
        "[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15\n[10:00:05 DEBUG SMAPI] Mods loaded and ready!\n[10:00:06 INFO  SMAPI] Type 'help' for help\n",
    )?;
    let by_log = e.get_boot_run_detail(BootRunDetailRequest {
        log_path: Some("SMAPI-latest.txt".into()),
        ..Default::default()
    })?;
    assert!(by_log.run.is_none());
    assert!(by_log.breakdown.reached_title_ready);
    assert_eq!(by_log.breakdown.mods_ready_ms, Some(5_000));

    assert_eq!(
        e.get_boot_run_detail(BootRunDetailRequest {
            log_path: Some("..\\..\\secret.txt".into()),
            ..Default::default()
        })
        .unwrap_err()
        .error,
        "NOT_FOUND"
    );

    Ok(())
}

#[test]
fn launch_game_exited_before_title_and_crash_isolation() -> Result {
    let (_t, mut e) = sandbox()?;
    install_stub_smapi_exe_v16(&mut e)?;
    e.full_events.lock().unwrap().clear();

    // 1. 模拟在到达标题画面前直接退出（stub exe 以退出码 0 快速退出）
    let lr = e.launch_game(LaunchGameRequest::default())?;
    assert!(lr.launched);
    let verdict = wait_for_launch_exit_v16(&e)?;
    assert_ne!(verdict.kind, "crash");

    let runs = e.list_boot_runs(ListBootRunsRequest::default())?;
    assert_eq!(runs.total_recorded, 1);
    assert_eq!(runs.runs[0].status, "exited_before_title");
    assert!(runs.runs[0].total_to_title_ms.is_none());
    assert!(runs.latest_completed.is_none());

    // 2. 验证退出事件中携带了 boot_run_id 且与 V1.5 退出事件顺序完全兼容
    let evs = e.full_events.lock().unwrap().clone();
    let reset_ev = evs
        .iter()
        .find(|ev| {
            ev.event_type == "smapi_launch_update"
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
        })
        .expect("应推送 phase=exited 事件");
    assert_eq!(
        reset_ev
            .data
            .as_ref()
            .and_then(|d| d["boot_run_id"].as_str()),
        Some(runs.runs[0].run_id.as_str())
    );

    // 3. 模拟启动阶段发生 SMAPI-crash.txt 闪退：boot_runs 记为 crashed，同时 last_game_exit 照常判 crash 互不干扰
    e.full_events.lock().unwrap().clear();
    file(
        e.logs.join("SMAPI-crash.txt"),
        "[10:00:01 CRITICAL SMAPI] The game failed to launch: test crash\n",
    )?;
    let lr2 = e.launch_game(LaunchGameRequest::default())?;
    assert!(lr2.launched);
    let verdict2 = wait_for_launch_exit_v16(&e)?;
    assert_eq!(verdict2.kind, "crash");

    let runs2 = e.list_boot_runs(ListBootRunsRequest::default())?;
    assert_eq!(runs2.total_recorded, 2);
    assert_eq!(runs2.runs[0].status, "crashed");
    assert!(e.get_last_game_exit()?.is_some_and(|v| v.kind == "crash"));

    Ok(())
}

#[test]
fn music_stream_generator_boundaries_and_outdated_refresh() -> Result {
    let (_t, mut e) = sandbox()?;

    // 构造涵盖全部边界条件的合成 CP 内容包
    let mod_rel = "[1]测试拓展/[CP] AudioBoundaryPack";
    let mod_dir = e.mods().join(mod_rel);
    file(
        mod_dir.join("assets/long_music.ogg"),
        fake_ogg_bytes(180 * 1024, 2, 44_100, 44_100 * 12),
    )?;
    file(
        mod_dir.join("assets/include_music.ogg"),
        fake_ogg_bytes(160 * 1024, 2, 48_000, 48_000 * 10),
    )?;
    file(
        mod_dir.join("assets/disabled_cfg_music.ogg"),
        fake_ogg_bytes(160 * 1024, 2, 44_100, 44_100 * 10),
    )?;
    file(
        mod_dir.join("assets/short_music.ogg"),
        fake_ogg_bytes(64 * 1024, 2, 44_100, 44_100 * 3),
    )?;
    file(
        mod_dir.join("assets/sound_fx.ogg"),
        fake_ogg_bytes(200 * 1024, 1, 44_100, 44_100 * 8),
    )?;
    file(
        mod_dir.join("assets/ambient_rain.ogg"),
        fake_ogg_bytes(220 * 1024, 2, 44_100, 44_100 * 15),
    )?;
    file(mod_dir.join("assets/music_wav.wav"), vec![0u8; 250 * 1024])?;
    file(
        mod_dir.join("assets/already_true.ogg"),
        fake_ogg_bytes(190 * 1024, 2, 44_100, 44_100 * 9),
    )?;
    file(
        mod_dir.join("assets/dynamic_when.ogg"),
        fake_ogg_bytes(190 * 1024, 2, 44_100, 44_100 * 9),
    )?;

    // Include 子文件（静态配置启用、静态配置关闭、动态条件跳过）
    file(
        mod_dir.join("Data/IncludedMusic.json"),
        json!({
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Entries": {
                    "{{ModId}}_IncludedTheme": {
                        "ID": "{{ModId}}_IncludedTheme",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/include_music.ogg}}"],
                        "Looped": true
                    }
                }
            }]
        })
        .to_string(),
    )?;
    file(
        mod_dir.join("Data/DisabledCfgMusic.json"),
        json!({
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Entries": {
                    "DisabledCfgSong": {
                        "ID": "DisabledCfgSong",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/disabled_cfg_music.ogg}}"],
                        "StreamedVorbis": false
                    }
                }
            }]
        })
        .to_string(),
    )?;
    file(
        mod_dir.join("Data/DynamicIncludeMusic.json"),
        json!({
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Entries": {
                    "DynamicIncludeSong": {
                        "ID": "DynamicIncludeSong",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/dynamic_when.ogg}}"],
                        "StreamedVorbis": false
                    }
                }
            }]
        })
        .to_string(),
    )?;

    let content = json!({
        "Format": "2.4.0",
        "ConfigSchema": {
            "EnableIncluded": { "AllowValues": "true, false", "Default": true },
            "EnableDisabledCfg": { "AllowValues": "true, false", "Default": false }
        },
        "Changes": [
            {
                "Action": "Include",
                "FromFile": "Data/IncludedMusic.json",
                "When": { "EnableIncluded": true }
            },
            {
                "Action": "Include",
                "FromFile": "Data/DisabledCfgMusic.json",
                "When": { "EnableDisabledCfg": true }
            },
            {
                "Action": "Include",
                "FromFile": "Data/DynamicIncludeMusic.json",
                "When": { "Season": "Winter" }
            },
            {
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Entries": {
                    "EligibleLongMusic": {
                        "ID": "EligibleLongMusic",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/long_music.ogg}}"],
                        "StreamedVorbis": false,
                        "Looped": true
                    },
                    "ShortMusic": {
                        "ID": "ShortMusic",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/short_music.ogg}}"],
                        "StreamedVorbis": false
                    },
                    "SoundCue": {
                        "ID": "SoundCue",
                        "Category": "Sound",
                        "FilePaths": ["{{AbsoluteFilePath: assets/sound_fx.ogg}}"],
                        "StreamedVorbis": false
                    },
                    "AmbientCue": {
                        "ID": "AmbientCue",
                        "Category": "Ambient",
                        "FilePaths": ["{{AbsoluteFilePath: assets/ambient_rain.ogg}}"],
                        "StreamedVorbis": false,
                        "Looped": true
                    },
                    "WavMusicCue": {
                        "ID": "WavMusicCue",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/music_wav.wav}}"],
                        "StreamedVorbis": false
                    },
                    "AlreadyTrueBool": {
                        "ID": "AlreadyTrueBool",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/already_true.ogg}}"],
                        "StreamedVorbis": true
                    },
                    "AlreadyTrueStr": {
                        "ID": "AlreadyTrueStr",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/already_true.ogg}}"],
                        "StreamedVorbis": "true"
                    }
                }
            },
            {
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "When": { "Season": "Summer" },
                "Entries": {
                    "DynamicWhenMusic": {
                        "ID": "DynamicWhenMusic",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/dynamic_when.ogg}}"],
                        "StreamedVorbis": false
                    }
                }
            }
        ]
    });
    write_cp_mod(
        e.mods(),
        mod_rel,
        "Tester.AudioBoundary",
        "Audio Boundary Pack",
        &content,
    )?;
    e.invalidate_library();

    // 1. 验证预览边界：仅命中 EligibleLongMusic + Tester.AudioBoundary_IncludedTheme（共 2 首）
    let prev = e.preview_boot_optimizations()?;
    let item = &prev.items[0];
    assert_eq!(item.status, "not_applied");
    assert_eq!(item.eligible_mod_count, 1);
    assert_eq!(item.eligible_track_count, 2);
    assert_eq!(item.already_streamed_track_count, 2);
    assert_eq!(item.untouched_sound_or_wav_count, 2); // 1 Sound + 1 .wav Music
    assert_eq!(item.affected_mods[0].untouched_sound_count, 1);
    assert_eq!(item.affected_mods[0].untouched_ambient_count, 1);

    // 校验合成 OGG 头部解析器正常
    let ogg_info = boot_opt::inspect_ogg_vorbis_header(&mod_dir.join("assets/long_music.ogg"))?;
    assert_eq!(ogg_info.channels, 2);
    assert_eq!(ogg_info.sample_rate, 44_100);
    assert!(ogg_info.has_eos);
    assert!((ogg_info.duration_secs.unwrap() - 12.0).abs() < 0.01);

    // 2. dry_run 预览不落盘
    let dry = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: true,
    })?;
    assert_eq!(dry.action, "dry_run");
    assert!(!e.mods().join("[管家] 音乐边播边读").exists());

    // 3. 正式应用生成并启用
    let applied = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    assert_eq!(applied.action, "applied");
    assert!(applied.job_id.is_some());
    assert_eq!(applied.item.status, "applied");
    assert_eq!(applied.patched_track_count, 2);

    let generated = jsonc::read(e.mods().join("[管家] 音乐边播边读/content.json"))?;
    let fields = generated["Changes"][0]["Fields"].as_object().unwrap();
    assert_eq!(fields.len(), 2);
    assert!(fields.contains_key("EligibleLongMusic"));
    assert!(fields.contains_key("Tester.AudioBoundary_IncludedTheme"));
    assert!(!fields.contains_key("ShortMusic"));
    assert!(!fields.contains_key("SoundCue"));
    assert!(!fields.contains_key("AmbientCue"));
    assert!(!fields.contains_key("WavMusicCue"));
    assert!(!fields.contains_key("AlreadyTrueBool"));
    assert!(!fields.contains_key("AlreadyTrueStr"));
    assert!(!fields.contains_key("DynamicWhenMusic"));
    assert!(!fields.contains_key("DisabledCfgSong"));
    assert!(!fields.contains_key("DynamicIncludeSong"));

    // 4. 模组库新增音乐包 -> 预览自动识别 outdated 提示刷新 -> apply 更新
    let mod2_rel = "[1]测试拓展/[CP] SecondMusic";
    file(
        e.mods().join(mod2_rel).join("assets/theme2.ogg"),
        fake_ogg_bytes(200 * 1024, 2, 44_100, 44_100 * 15),
    )?;
    write_cp_mod(
        e.mods(),
        mod2_rel,
        "Tester.SecondMusic",
        "Second Music Pack",
        &json!({
            "Format": "2.4.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Entries": {
                    "SecondTheme": {
                        "ID": "SecondTheme",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/theme2.ogg}}"],
                        "StreamedVorbis": false
                    }
                }
            }]
        }),
    )?;
    // 外部安装不会主动清理内存缓存。
    let prev_outdated = e.preview_boot_optimizations()?;
    assert_eq!(prev_outdated.items[0].status, "outdated");
    assert!(prev_outdated.items[0]
        .notes_zh
        .iter()
        .any(|n| n.contains("刷新")));

    let updated = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    assert_eq!(updated.action, "updated");
    assert_eq!(updated.patched_mod_count, 2);
    assert_eq!(updated.patched_track_count, 3);
    assert_eq!(updated.item.status, "applied");

    // 5. disable -> re-enable -> trash -> restore_trash 全闭环
    let pack = e.mods().join("[管家] 音乐边播边读/content.json");
    let mut altered = jsonc::read(&pack)?;
    altered["Changes"][0]["Target"] = json!("Data/Other");
    file(&pack, altered.to_string())?;
    assert_eq!(e.preview_boot_optimizations()?.items[0].status, "outdated");
    e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    let manifest = e.mods().join(mod2_rel).join("manifest.json");
    let stamp = manifest.metadata()?.modified()?;
    let original = fs::read_to_string(&manifest)?;
    file(
        &manifest,
        original.replace("Tester.SecondMusic", "Tester.ThirdMusicX"),
    )?;
    fs::File::options()
        .write(true)
        .open(&manifest)?
        .set_modified(stamp)?;
    assert_eq!(manifest.metadata()?.len(), original.len() as u64);
    assert_eq!(e.preview_boot_optimizations()?.items[0].status, "outdated");
    file(&manifest, original)?;
    let external = e.mods().join(mod2_rel);
    let off = external.with_file_name(".SecondMusic");
    fs::rename(&external, &off)?;
    assert_eq!(
        e.preview_boot_optimizations()?.items[0].eligible_track_count,
        2
    );
    fs::rename(&off, &external)?;
    assert_eq!(
        e.preview_boot_optimizations()?.items[0].eligible_track_count,
        3
    );

    let disabled = e.revert_boot_optimization(RevertBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        mode: Some("disable".into()),
        dry_run: false,
    })?;
    assert_eq!(disabled.action, "disabled");
    assert_eq!(disabled.item.status, "disabled");
    assert!(e.mods().join(".[管家] 音乐边播边读").is_dir());

    let re_enabled = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    assert_eq!(re_enabled.action, "enabled");
    assert_eq!(re_enabled.item.status, "applied");
    assert!(e.mods().join("[管家] 音乐边播边读").is_dir());

    let trashed = e.revert_boot_optimization(RevertBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        mode: Some("trash".into()),
        dry_run: false,
    })?;
    assert_eq!(trashed.action, "trashed");
    let tid = trashed.trash_id.expect("移入回收站应返回 trash_id");
    assert!(!e.mods().join("[管家] 音乐边播边读").exists());
    assert_eq!(e.list_trash()?.len(), 1);

    e.restore_trash(TrashIdPayload { trash_id: tid })?;
    assert!(e.mods().join("[管家] 音乐边播边读").is_dir());

    Ok(())
}

#[test]
fn music_stream_legacy_pack_takeover_rollback_and_revert() -> Result {
    let (_t, mut e) = sandbox()?;

    // 准备一个符合条件音乐包 + 旧版手工包 Tisu.StreamedVorbisMusicOptimizer
    let music_rel = "[1]里村/[CP] MiniMusic";
    file(
        e.mods().join(music_rel).join("assets/song.ogg"),
        fake_ogg_bytes(160 * 1024, 2, 44_100, 44_100 * 10),
    )?;
    write_cp_mod(
        e.mods(),
        music_rel,
        "Tester.MiniMusic",
        "Mini Music",
        &json!({
            "Format": "2.4.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Entries": {
                    "MiniSong": {
                        "ID": "MiniSong",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/song.ogg}}"],
                        "StreamedVorbis": false
                    }
                }
            }]
        }),
    )?;

    let legacy_rel = "[1]功能性/[CP] StreamedVorbis Music Optimizer";
    let legacy_disabled_rel = "[1]功能性/.[CP] StreamedVorbis Music Optimizer";
    write_cp_mod(
        e.mods(),
        legacy_rel,
        "Tisu.StreamedVorbisMusicOptimizer",
        "[CP] StreamedVorbis Music Optimizer",
        &json!({ "Format": "2.4.0", "Changes": [] }),
    )?;
    e.invalidate_library();

    // 1. 预览时提示检测到旧版手工包，启用后由管家接管
    let prev = e.preview_boot_optimizations()?;
    assert!(
        prev.items[0]
            .notes_zh
            .iter()
            .any(|n| n.contains("旧版手工包") && n.contains("接管")),
        "预览应提示旧版手工包接管: {:?}",
        prev.items[0].notes_zh
    );

    // 2. apply 在同一个事务里生成管家包并原地加 `.` 停用旧包（绝不移入回收站）
    let applied = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    let job_id = applied.job_id.clone().expect("应返回事务 job_id");
    assert!(e.mods().join("[管家] 音乐边播边读").is_dir());
    assert!(!e.mods().join(legacy_rel).exists());
    assert!(e.mods().join(legacy_disabled_rel).is_dir());
    assert!(e.list_trash()?.is_empty(), "旧手工包只停用不进回收站");

    // 3. 后悔药 rollback_job 撤销时两者一起原子还原
    e.rollback_job(JobIdPayload { job_id })?;
    assert!(!e.mods().join("[管家] 音乐边播边读").exists());
    assert!(
        e.mods().join(legacy_rel).is_dir(),
        "撤销时旧手工包应一并恢复启用"
    );
    assert!(!e.mods().join(legacy_disabled_rel).exists());

    // 4. 再次启用接管，然后执行 revert_boot_optimization：只处理管家自己的包，不自动重新启用旧包
    let applied2 = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    assert!(applied2.job_id.is_some());
    assert!(e.mods().join(legacy_disabled_rel).is_dir());

    let rev = e.revert_boot_optimization(RevertBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        mode: Some("trash".into()),
        dry_run: false,
    })?;
    assert_eq!(rev.action, "trashed");
    assert!(!e.mods().join("[管家] 音乐边播边读").exists());
    assert!(
        e.mods().join(legacy_disabled_rel).is_dir(),
        "revert 绝不可自动重新启用旧版手工包"
    );
    assert!(!e.mods().join(legacy_rel).exists());
    assert!(
        rev.message.contains("不会自动重新启用旧版手工包"),
        "返回说明须讲清不自动重新启用旧包: {}",
        rev.message
    );

    Ok(())
}

#[test]
fn boot_optimization_rejects_when_game_running() -> Result {
    let (_t, mut e) = sandbox()?;
    e.game_running = || true;

    assert_eq!(
        e.apply_boot_optimization(ApplyBootOptimizationRequest {
            optimization_id: "music_stream_vorbis".into(),
            dry_run: false,
        })
        .unwrap_err()
        .error,
        "GAME_RUNNING"
    );
    assert_eq!(
        e.revert_boot_optimization(RevertBootOptimizationRequest {
            optimization_id: "music_stream_vorbis".into(),
            mode: Some("trash".into()),
            dry_run: false,
        })
        .unwrap_err()
        .error,
        "GAME_RUNNING"
    );

    // dry_run 为只读操作，游戏运行中仍可预览
    let dry_apply = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: true,
    })?;
    assert_eq!(dry_apply.action, "dry_run");
    let dry_revert = e.revert_boot_optimization(RevertBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        mode: Some("disable".into()),
        dry_run: true,
    })?;
    assert_eq!(dry_revert.action, "noop");

    Ok(())
}

#[test]
fn stardropium_sinz_suggested_action_gating() -> Result {
    let (_t, mut e) = sandbox()?;

    // 写入 SinZ 与 Stardropium（均启用，SinZ config.json 保持 EnableImageCache: false）
    let sinz_dir = e.mods().join("[1]功能性/SinZational Speedy Solutions");
    let sinz_cfg_raw = "{\n  \"EnableImageCache\": false,\n  \"EnableAudioCueModificationParallelization\": true,\n  \"EnableSlowGameLocationLoaderBypass\": true\n}\n";
    file(
        sinz_dir.join("manifest.json"),
        json!({
            "Name": "SinZational Speedy Solutions",
            "Author": "SinZ",
            "Version": "1.1.0",
            "UniqueID": "SinZ.SpeedySolutions",
            "EntryDll": "SinZ.dll",
            "UpdateKeys": ["Nexus:37301"]
        })
        .to_string(),
    )?;
    file(sinz_dir.join("config.json"), sinz_cfg_raw)?;

    let star_dir = e.mods().join("[1]功能性/Stardropium");
    file(
        star_dir.join("manifest.json"),
        json!({
            "Name": "Stardropium",
            "Author": "Arshia1381",
            "Version": "0.3.0",
            "UniqueID": "Arshia1381.Stardropium",
            "EntryDll": "Stardropium.dll",
            "UpdateKeys": ["Nexus:52803"]
        })
        .to_string(),
    )?;
    e.invalidate_library();

    let conflict_log = "\
[10:00:00 INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15
[10:00:05 DEBUG SMAPI] Loading mods...
[10:00:10 INFO  Stardropium] Detected external image caching mod (SinZational Speedy Solutions / ClearGlasses). Delegating ModContentManager image cache to prevent duplicate hook conflicts.
[10:00:15 DEBUG SMAPI] Mods loaded and ready!
[10:00:16 INFO  SMAPI] Type 'help' for help
[10:00:20 TRACE Content Patcher] Requested cache invalidation for all assets matching a predicate.
[10:00:25 TRACE game] LocalizedContentManager.CurrentLanguageCode CHANGING from 'en' to 'zh'
[10:00:45 TRACE SMAPI] Context: locale set to zh (zh-CN).
";

    // 情况 1：两者均启用 -> 日志剖析与预览均给出完整 suggested_action（含 suite_key、display_name、currently_enabled 与后果说明）
    let suites_both = e.lib()?.suites.clone();
    let bd_both = boot_perf::analyze_smapi_boot_log(conflict_log, &suites_both);
    let adv_both = bd_both
        .advisories
        .iter()
        .find(|a| a.advisory_id == "stardropium_sinz_cache_conflict")
        .expect("应返回缓存冲突规则");
    assert_eq!(adv_both.action_kind, "toggle_mods");
    let act = adv_both
        .suggested_action
        .as_ref()
        .expect("双开时应附带结构化建议操作");
    assert_eq!(act.kind, "toggle_mods");
    assert_eq!(act.target_type, "suite");
    assert_eq!(act.suite_key, "nexus:37301");
    assert_eq!(act.display_name, "SinZational Speedy Solutions");
    assert!(!act.enable);
    assert!(act.currently_enabled);
    assert!(act.consequence_zh.contains("十几到二十多秒"));
    assert!(act.consequence_zh.contains("丢音效"));
    assert!(act.consequence_zh.contains("切地图"));

    let prev_both = e.preview_boot_optimizations()?;
    assert!(prev_both.advisories.iter().any(|a| a.advisory_id
        == "stardropium_sinz_cache_conflict"
        && a.suggested_action.is_some()));

    // 通过现有 toggle_mods 停用 SinZ：不改第三方 config.json，且可后悔药回滚
    let toggle = e.toggle_mods(ToggleModsRequest {
        target_type: act.target_type.clone(),
        targets: vec![act.suite_key.clone()],
        enable: act.enable,
        cascade_dependents: false,
        dry_run: false,
    })?;
    let toggle_job = toggle.job_id.expect("停用应生成事务 job_id");
    assert_eq!(
        fs::read_to_string(
            e.mods()
                .join("[1]功能性/.SinZational Speedy Solutions/config.json")
        )?,
        sinz_cfg_raw,
        "绝不可修改第三方模组的 config.json"
    );

    // 情况 2：SinZ 停用、Stardropium 启用 -> 日志剖析规则仍返回但 suggested_action 为 None，预览不给建议操作
    let suites_sinz_off = e.lib()?.suites.clone();
    let bd_sinz_off = boot_perf::analyze_smapi_boot_log(conflict_log, &suites_sinz_off);
    let adv_sinz_off = bd_sinz_off
        .advisories
        .iter()
        .find(|a| a.advisory_id == "stardropium_sinz_cache_conflict")
        .unwrap();
    assert!(adv_sinz_off.suggested_action.is_none());
    let prev_sinz_off = e.preview_boot_optimizations()?;
    assert!(!prev_sinz_off
        .advisories
        .iter()
        .any(|a| a.advisory_id == "stardropium_sinz_cache_conflict"));

    // 回滚恢复 SinZ，再停用 Stardropium（情况 3：SinZ 启用、Stardropium 停用 -> 不给建议操作）
    e.rollback_job(JobIdPayload { job_id: toggle_job })?;
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:52803".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    let suites_star_off = e.lib()?.suites.clone();
    let bd_star_off = boot_perf::analyze_smapi_boot_log(conflict_log, &suites_star_off);
    assert!(bd_star_off
        .advisories
        .iter()
        .find(|a| a.advisory_id == "stardropium_sinz_cache_conflict")
        .unwrap()
        .suggested_action
        .is_none());
    assert!(!e
        .preview_boot_optimizations()?
        .advisories
        .iter()
        .any(|a| a.advisory_id == "stardropium_sinz_cache_conflict"));

    // 情况 4：Stardropium 缺失 -> 不给建议操作
    fs::remove_dir_all(e.mods().join("[1]功能性/.Stardropium"))?;
    e.invalidate_library();
    let suites_missing = e.lib()?.suites.clone();
    let bd_missing = boot_perf::analyze_smapi_boot_log(conflict_log, &suites_missing);
    assert!(bd_missing
        .advisories
        .iter()
        .find(|a| a.advisory_id == "stardropium_sinz_cache_conflict")
        .unwrap()
        .suggested_action
        .is_none());

    Ok(())
}

/// 只读验证工具测试 1：当设置 `SDV_BOOT_LOG_COPIES_DIR` 指向 11 份真实 450 模组日志副本目录时，
/// 实测对比旧方案（每 500ms 全量 `smapi_log::parse_text`）与新方案（`BootLiveTracker` 增量追踪 + 结束时单次剖析）
/// 的单次耗时与整个启动期间累计 CPU 时间，并校验日志副本字节 100% 零改动。
#[test]
fn real_copied_smapi_logs_readonly_verification_and_overhead_bench() -> Result {
    let Some(dir_os) = std::env::var_os("SDV_BOOT_LOG_COPIES_DIR") else {
        return Ok(());
    };
    let dir = PathBuf::from(dir_os);
    assert!(dir.is_dir(), "日志副本目录不存在: {}", txt(&dir));

    let mut log_files: Vec<PathBuf> = fs::read_dir(&dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
        })
        .collect();
    log_files.sort();
    assert!(!log_files.is_empty(), "日志副本目录下未找到 .txt 日志");

    let before_snapshots: Vec<(PathBuf, Vec<u8>)> = log_files
        .iter()
        .map(|p| Ok((p.clone(), fs::read(long_path(p))?)))
        .collect::<AppResult<_>>()?;

    println!("\n=== 11 份真实日志副本解析耗时与启动期累计 CPU 开销对比 ===");
    for path in &log_files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let raw_bytes = fs::read(long_path(path))?;
        let raw_text = smapi_log::decode_log(&raw_bytes);

        // 1. 测量单次整份 smapi_log::parse_text 与 analyze_smapi_boot_log 耗时
        let t_full = Instant::now();
        let rep = smapi_log::parse_text(&raw_text, &[]);
        let full_single_us = t_full.elapsed().as_micros();

        let t_boot = Instant::now();
        let bd = boot_perf::analyze_smapi_boot_log(&raw_text, &[]);
        let boot_single_us = t_boot.elapsed().as_micros();

        // 2. 模拟整个启动期间每 500ms 轮询一次：对比「旧版每次全量 parse_text」vs「新版 BootLiveTracker 增量逐块 + 就绪时单次 analyze」
        let arrival_path = path.with_extension("arrival.jsonl");
        let mut ticks: Vec<(u64, String)> = Vec::new();
        if arrival_path.is_file() {
            let mut cur_bucket_ms: u64 = 500;
            let mut cur_buf = String::new();
            for line in fs::read_to_string(&arrival_path)?.lines() {
                if let Ok(v) = serde_json::from_str::<Value>(line) {
                    let ms = v["ms"].as_f64().unwrap_or(0.0).round() as u64;
                    let text = v["text"].as_str().unwrap_or("");
                    while ms > cur_bucket_ms {
                        if !cur_buf.is_empty() {
                            ticks.push((cur_bucket_ms, std::mem::take(&mut cur_buf)));
                        }
                        cur_bucket_ms += 500;
                    }
                    cur_buf.push_str(text);
                    cur_buf.push('\n');
                }
            }
            if !cur_buf.is_empty() {
                ticks.push((cur_bucket_ms, cur_buf));
            }
        } else {
            let lines: Vec<&str> = raw_text.lines().collect();
            let chunk_size = (lines.len() / 120).max(1);
            for (i, ch) in lines.chunks(chunk_size).enumerate() {
                ticks.push(((i as u64 + 1) * 500, format!("{}\n", ch.join("\n"))));
            }
        }

        // 旧方案模拟：每有新字节到达的 500ms tick 都对当前前缀整份跑一次 smapi_log::parse_text（直到真正到达标题画面）
        let mut prefix = String::with_capacity(raw_text.len());
        let mut old_poll_count = 0usize;
        let t_old_total = Instant::now();
        for (_, delta) in &ticks {
            prefix.push_str(delta);
            let r = smapi_log::parse_text(&prefix, &[]);
            old_poll_count += 1;
            if r.boot_timing.as_ref().is_some_and(|b| {
                b.reached_title_ready
                    && b.title_ready_anchor.as_deref() != Some("console_help_fallback")
            }) {
                break;
            }
        }
        let old_total_ms = t_old_total.elapsed().as_secs_f64() * 1000.0;

        // 新方案模拟：每 500ms tick 仅喂入增量 delta 给 BootLiveTracker，到达标题画面时执行一次 build_live_breakdown
        let mut tracker = boot_perf::BootLiveTracker::new();
        let mut new_poll_count = 0usize;
        let t_new_inc = Instant::now();
        let mut final_ms = 0u64;
        for (tick_ms, delta) in &ticks {
            tracker.ingest_bytes(delta.as_bytes(), *tick_ms);
            tracker.tick_timers(*tick_ms);
            new_poll_count += 1;
            final_ms = *tick_ms;
            if tracker.reached_title_ready {
                break;
            }
        }
        let new_inc_only_ms = t_new_inc.elapsed().as_secs_f64() * 1000.0;
        let live_bd = tracker.build_live_breakdown(&[], final_ms);
        let new_total_ms = t_new_inc.elapsed().as_secs_f64() * 1000.0;

        println!(
            "{name:25} | size={:7}B | single(parse={:5.2}ms, boot={:4.2}ms) | ticks={:3}/{:3} | OLD_full_loop={:8.2}ms | NEW_inc_only={:5.2}ms | NEW_inc+1x={:5.2}ms | speedup={:6.1}x | ready={} (anchor={:?}, mods={}/{})",
            raw_bytes.len(),
            full_single_us as f64 / 1000.0,
            boot_single_us as f64 / 1000.0,
            old_poll_count,
            new_poll_count,
            old_total_ms,
            new_inc_only_ms,
            new_total_ms,
            old_total_ms / new_total_ms.max(0.01),
            live_bd.reached_title_ready,
            live_bd.title_ready_anchor,
            rep.loaded_mod_count,
            rep.content_pack_count,
        );
        assert_eq!(bd.stages.len(), 8);
        assert!(old_poll_count >= 1);
        assert!(
            live_bd.reached_title_ready == bd.reached_title_ready,
            "{name}: 增量状态机就绪判定须与离线剖析器一致"
        );
    }

    for (p, old_bytes) in before_snapshots {
        assert_eq!(
            fs::read(long_path(&p))?,
            old_bytes,
            "只读剖析绝不可改动日志副本文件"
        );
    }

    Ok(())
}

/// 只读验证工具测试 2：当设置 `SDV_REAL_MODS_COPY_DIR` 指向真实 Mods 的只读副本目录时，
/// 跑一次完整生成输出到临时目录，逐条比对 6 个包 / 52 首 / 63,163,481 字节与第一阶段原型 `content.json`，
/// 并只读检查全部 52 个 OGG 文件头（Vorbis 标识、声道数、采样率、时长、EOS 完整性）。
#[test]
fn real_mods_copy_readonly_generation_and_ogg_header_audit() -> Result {
    let Some(mods_os) = std::env::var_os("SDV_REAL_MODS_COPY_DIR") else {
        return Ok(());
    };
    let mods_dir = PathBuf::from(mods_os);
    assert!(
        mods_dir.is_dir(),
        "Mods 只读副本目录不存在: {}",
        txt(&mods_dir)
    );

    let tmp = tempfile::tempdir()?;
    let data_dir = tmp.path().join("data");
    let logs_dir = tmp.path().join("logs");
    fs::create_dir_all(&logs_dir)?;
    let mut cfg = config::Config::load(&data_dir, DetectedPaths::default)?;
    cfg.public.mods_dir = txt(&mods_dir);
    let mut engine = Engine::open(data_dir, cfg, logs_dir)?;
    let suites = engine.lib()?.suites.clone();

    let scan = boot_opt::scan_music_stream_candidates(&mods_dir, &suites);
    let (manifest_json, content_json) = boot_opt::build_music_stream_pack_json(&scan);

    // 输出到临时目录核对
    let out_dir = tmp.path().join("generated_pack");
    fs::create_dir_all(&out_dir)?;
    fs::write(
        out_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_json)?,
    )?;
    fs::write(
        out_dir.join("content.json"),
        serde_json::to_string_pretty(&content_json)?,
    )?;

    println!("\n=== 真实 Mods 副本音乐边播边读扫描生成核对 ===");
    println!(
        "命中包数={} | 命中曲目数={} | OGG总字节={} ({:.2} MiB) | 原已流式={} | 未触碰Sound/WAV={}",
        scan.eligible_mod_count,
        scan.eligible_track_count,
        scan.eligible_ogg_bytes,
        scan.eligible_ogg_bytes as f64 / (1024.0 * 1024.0),
        scan.already_streamed_track_count,
        scan.untouched_sound_or_wav_count
    );
    for m in &scan.mods {
        println!(
            "  - {} ({}) | tracks={} | bytes={} ({:.2} MiB) | already_true={} | sound={} | ambient={}",
            m.display_name,
            m.unique_id,
            m.eligible_cues.len(),
            m.eligible_ogg_bytes,
            m.eligible_ogg_bytes as f64 / (1024.0 * 1024.0),
            m.already_streamed_count,
            m.untouched_sound_count,
            m.untouched_ambient_count
        );
    }

    assert_eq!(scan.eligible_mod_count, 6, "应精确命中 6 个内容包");
    assert_eq!(scan.eligible_track_count, 52, "应精确命中 52 首长音轨");
    assert_eq!(
        scan.eligible_ogg_bytes, 63_163_481,
        "总字节数应与第一阶段报告第四节严格一致"
    );

    // 若提供了第一阶段原型 JSON 路径，逐条字段比对
    if let Some(proto_os) = std::env::var_os("SDV_PHASE_A_PROTO_JSON") {
        let proto_raw = fs::read_to_string(PathBuf::from(proto_os))?;
        let proto_val: Value = serde_json::from_str(&proto_raw)?;
        assert_eq!(
            content_json["Format"], proto_val["Format"],
            "Format 字段应一致"
        );
        let gen_changes = content_json["Changes"].as_array().unwrap();
        let proto_changes = proto_val["Changes"].as_array().unwrap();
        assert_eq!(gen_changes.len(), proto_changes.len(), "Changes 长度应一致");
        for p_ch in proto_changes {
            let p_uid = p_ch["When"]["HasMod"].as_str().unwrap();
            let g_ch = gen_changes
                .iter()
                .find(|c| c["When"]["HasMod"].as_str() == Some(p_uid))
                .unwrap_or_else(|| panic!("生成结果缺少包 {p_uid}"));
            assert_eq!(g_ch["Action"], p_ch["Action"]);
            assert_eq!(g_ch["Target"], p_ch["Target"]);
            assert_eq!(g_ch["Priority"], p_ch["Priority"]);
            assert_eq!(g_ch["When"], p_ch["When"]);
            assert_eq!(
                g_ch["Fields"], p_ch["Fields"],
                "包 {p_uid} 的 Fields 须逐条一致"
            );
            if g_ch["LogName"] != p_ch["LogName"] {
                println!(
                    "  [LogName 差异] {p_uid}: gen={:?} vs proto={:?}",
                    g_ch["LogName"], p_ch["LogName"]
                );
            }
        }
        println!(
            "原型逐条字段对比：Format / Action / Target / Priority / When / Fields 100% 一致！"
        );
    }

    // 离线只读解析全部 52 首 OGG 头部
    println!("\n=== 52 首命中 OGG 离线 Vorbis 头部体检 ===");
    let mut checked_files = 0usize;
    let mut anomalies: Vec<String> = Vec::new();
    for m in &scan.mods {
        for cue in &m.eligible_cues {
            for ogg_p in &cue.ogg_paths {
                checked_files += 1;
                match boot_opt::inspect_ogg_vorbis_header(ogg_p) {
                    Ok(info) => {
                        let dur_s = info.duration_secs.unwrap_or(0.0);
                        let mut flags = Vec::new();
                        if !info.has_eos {
                            flags.push("MISSING_EOS");
                        }
                        if info.channels != 2 {
                            flags.push("NON_STEREO");
                        }
                        if info.sample_rate != 44_100 && info.sample_rate != 48_000 {
                            flags.push("UNUSUAL_SAMPLE_RATE");
                        }
                        if dur_s <= 0.0 {
                            flags.push("ZERO_DURATION");
                        }
                        if !flags.is_empty() {
                            anomalies.push(format!(
                                "{} / {} ({}): ch={}, sr={}, dur={:.2}s, flags={:?}",
                                m.unique_id,
                                cue.cue_key,
                                ogg_p.file_name().unwrap_or_default().to_string_lossy(),
                                info.channels,
                                info.sample_rate,
                                dur_s,
                                flags
                            ));
                        }
                        println!(
                            "  [{:02}] {:22} | {:44} | ch={} | sr={:5}Hz | dur={:6.2}s | eos={} | {:8}B",
                            checked_files,
                            m.unique_id,
                            cue.cue_key,
                            info.channels,
                            info.sample_rate,
                            dur_s,
                            info.has_eos,
                            info.file_bytes
                        );
                    }
                    Err(err) => {
                        anomalies.push(format!(
                            "{} / {}: PARSE_ERROR: {}",
                            m.unique_id, cue.cue_key, err.message
                        ));
                    }
                }
            }
        }
    }
    println!(
        "OGG 离线头部核验完成：共检 {} 个文件，异常项 {} 个",
        checked_files,
        anomalies.len()
    );
    for a in &anomalies {
        println!("  [注意] {a}");
    }
    assert_eq!(checked_files, 52, "应检齐全部 52 个 OGG 文件");

    Ok(())
}
