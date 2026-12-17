//! V1.6 Q 节（启动加速与耗时体检）第一阶段契约单测、防误判单测与真实日志副本只读验证测试

use super::*;

#[test]
fn v16_boot_contract_placeholders_and_serde_defaults() -> Result {
    let (_t, mut e) = sandbox()?;

    // 1. 验证 Q 节 5 个新增命令均已注册契约占位并返回 NOT_IMPLEMENTED
    assert_eq!(
        e.list_boot_runs(ListBootRunsRequest::default())
            .unwrap_err()
            .error,
        "NOT_IMPLEMENTED"
    );
    assert_eq!(
        e.get_boot_run_detail(BootRunDetailRequest::default())
            .unwrap_err()
            .error,
        "NOT_IMPLEMENTED"
    );
    assert_eq!(
        e.preview_boot_optimizations().unwrap_err().error,
        "NOT_IMPLEMENTED"
    );
    assert_eq!(
        e.apply_boot_optimization(ApplyBootOptimizationRequest {
            optimization_id: "music_stream_vorbis".into(),
            dry_run: true,
        })
        .unwrap_err()
        .error,
        "NOT_IMPLEMENTED"
    );
    assert_eq!(
        e.revert_boot_optimization(RevertBootOptimizationRequest {
            optimization_id: "music_stream_vorbis".into(),
            mode: Some("trash".into()),
            dry_run: true,
        })
        .unwrap_err()
        .error,
        "NOT_IMPLEMENTED"
    );

    // 2. 验证旧版 V1.5 SmapiLogReport JSON（不含 boot_timing 字段）反序列化完全向后兼容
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
    // 构造还原 450 模组真实日志特征与三大典型误判陷阱的合成日志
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
    // 总耗时应定格在 10:01:30（90s），绝不混入 10:05:00 的读档时间
    assert_eq!(bd.total_to_title_ms, Some(90_000));
    assert_eq!(bd.stages.len(), 8);
    let sum_stages: u64 = bd.stages.iter().map(|s| s.duration_ms).sum();
    assert_eq!(sum_stages, 90_000, "8 个阶段首尾衔接之和必须严格等于总耗时");

    // 防误判验证 1：No update keys 末尾的 `模组管家·NPC 外观选择` 与 CP 静默解析期的 `Sharogg's Tilesheets` 绝不能出现在慢模组榜
    assert!(
        !bd.slow_mods
            .iter()
            .any(|m| m.mod_name.contains("NPC 外观选择") || m.mod_name.contains("Sharogg")),
        "不应误判列表末尾或静默期偶发警告模组: {:?}",
        bd.slow_mods
    );

    // 高置信度归因验证：两套 UI 包、FS 包、AT 自报耗时均应准确命中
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

    // 体检建议验证：核显、重复 UI 包、未流式音频阻塞、SinZ 文件锁冲突均应识别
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

    // 防误判验证 2：不含 SinZ 堆栈的普通音频错误不误报 SinZ 冲突；未装 Event Lookup 时 Data/AudioChanges 后的音频解压阻塞不冤枉下一个编辑的贴图包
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
    assert!(
        !bd2.advisories
            .iter()
            .any(|a| a.advisory_id == "speedy_audio_file_lock_race"),
        "未出现 SinZ 堆栈的普通音频错误不应误报 SinZ 并发冲突: {:?}",
        bd2.advisories
    );
    assert!(
        bd2.advisories
            .iter()
            .any(|a| a.advisory_id == "unstreamed_music_ogg"),
        "应识别未流式音频阻塞: {:?}",
        bd2.advisories
    );

    Ok(())
}

/// 只读验证工具测试：当设置环境变量 `SDV_BOOT_LOG_COPIES_DIR` 指向真实 SMAPI 日志副本目录时，
/// 对每份 `.txt` 日志副本运行生产剖析器，打印完整 8 阶段拆分、高置信度慢模组与体检建议，
/// 并校验前后 SHA-256 哈希 100% 零改动。未设置该环境变量时静默跳过，保证 CI 与任意机器绿灯。
#[test]
fn real_copied_smapi_logs_readonly_verification() -> Result {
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

    // 记录剖析前每份日志副本的完整原始字节与元数据修改时间，确保只读零改动
    let before_snapshots: Vec<(PathBuf, Vec<u8>)> = log_files
        .iter()
        .map(|p| Ok((p.clone(), fs::read(long_path(p))?)))
        .collect::<AppResult<_>>()?;

    for path in &log_files {
        let raw = smapi_log::decode_log(&fs::read(long_path(path))?);
        let rep = smapi_log::parse_text(&raw, &[]);
        let bd = rep.boot_timing.expect("boot_timing 应存在");
        println!(
            "\n================ 真实日志副本剖析: {} ================",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        println!(
            "游戏={:?} | SMAPI={:?} | C#模组={} | 内容包={} | 就绪={} (锚点={:?} @ L{:?})",
            rep.game_version,
            rep.smapi_version,
            rep.loaded_mod_count,
            rep.content_pack_count,
            bd.reached_title_ready,
            bd.title_ready_anchor,
            bd.title_ready_line
        );
        println!(
            "旧口径 ModsReady={:?}ms | 新口径 TotalToTitle={:?}ms | GPU={:?} (核显={})",
            bd.mods_ready_ms, bd.total_to_title_ms, bd.gpu_name, bd.is_integrated_gpu
        );
        for st in &bd.stages {
            println!(
                "  [阶段{}] {:18} | {:6.1}s ({:5.1}%) | L{:?}->L{:?} | {}",
                st.order,
                st.title_zh,
                st.duration_ms as f64 / 1000.0,
                st.share_pct,
                st.start_line,
                st.end_line,
                st.explain_zh
            );
        }
        println!("  -- 高置信度慢模组 Top {} --", bd.slow_mods.len().min(8));
        for m in bd.slow_mods.iter().take(8) {
            println!(
                "    * {} | {:.2}s (hits={}, {}, {}) | {}",
                m.mod_name,
                m.duration_ms as f64 / 1000.0,
                m.hit_count,
                m.evidence_kind,
                m.confidence,
                m.summary_zh
            );
        }
        println!("  -- 体检建议 ({}) --", bd.advisories.len());
        for adv in &bd.advisories {
            println!(
                "    ! [{}] {}: {}",
                adv.severity, adv.title_zh, adv.detail_zh
            );
        }
        assert_eq!(bd.stages.len(), 8);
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
