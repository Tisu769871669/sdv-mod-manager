//! V1.6 独立评审问题修复专项单元测试（覆盖 M1/M2/M3/M5、S1/S2/S3/S4/S5/S8 与小问题 5/6/8，M4 专项单测位于 `app_update.rs`）

use super::*;
use std::sync::atomic::Ordering;
use std::time::Duration;

fn write_cp(
    mods_root: &Path,
    rel_dir: &str,
    name: &str,
    uid: &str,
    nexus_id: Option<&str>,
    content_json: &Value,
) -> Result {
    let dir = mods_root.join(rel_dir);
    let mut manifest = json!({
        "Name": name,
        "Author": "Tester",
        "Version": "1.0.0",
        "UniqueID": uid,
        "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
    });
    if let Some(nid) = nexus_id {
        manifest["UpdateKeys"] = json!([format!("Nexus:{nid}")]);
    }
    file(dir.join("manifest.json"), manifest.to_string())?;
    file(
        dir.join("content.json"),
        serde_json::to_string_pretty(content_json)?,
    )?;
    Ok(())
}

fn write_code(
    mods_root: &Path,
    rel_dir: &str,
    name: &str,
    uid: &str,
    nexus_id: Option<&str>,
) -> Result {
    let dir = mods_root.join(rel_dir);
    let mut manifest = json!({
        "Name": name,
        "Author": "Tester",
        "Version": "1.0.0",
        "UniqueID": uid,
        "EntryDll": format!("{uid}.dll")
    });
    if let Some(nid) = nexus_id {
        manifest["UpdateKeys"] = json!([format!("Nexus:{nid}")]);
    }
    file(dir.join("manifest.json"), manifest.to_string())?;
    file(dir.join(format!("{uid}.dll")), b"MZ")?;
    Ok(())
}

fn write_save(
    saves_root: &Path,
    folder: &str,
    farm_name: &str,
    farmer_name: &str,
    main_xml: &str,
) -> Result {
    let dir = saves_root.join(folder);
    file(
        dir.join("SaveGameInfo"),
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><Farmer><name>{farmer_name}</name><farmName>{farm_name}</farmName><daysPlayed>28</daysPlayed><gameVersion>1.6.15</gameVersion></Farmer>"#
        ),
    )?;
    file(dir.join(folder), main_xml)?;
    Ok(())
}

fn fake_ogg_bytes(total_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(total_len.max(128));
    out.extend_from_slice(b"OggS");
    out.push(0);
    out.push(0x02);
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(1);
    out.push(30);
    out.push(0x01);
    out.extend_from_slice(b"vorbis");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(2);
    out.extend_from_slice(&44_100u32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&128_000i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.push(0xB8);
    out.push(0x01);
    if out.len() < total_len {
        out.resize(total_len, 0);
    }
    out
}

fn install_stub_smapi(e: &mut Engine) -> Result {
    let cur = std::env::current_exe()?;
    let target = Path::new(&e.cfg.public.game_dir).join("StardewModdingAPI.exe");
    if fs::hard_link(&cur, &target).is_err() {
        fs::copy(&cur, &target)?;
    }
    e.cfg.public.launch_args = "--exact __sdv_noop_stub__".into();
    Ok(())
}

/// M1：库中同时存在 MusicStream 与 NpcLook（以及多个副本/随父停用副本）时，
/// `find_builtin_mod` 严格命中启用中的 `SdvModManager.NpcLook`，绝不被 `SdvModManager.MusicStream` 劫持；
/// `save-guard.json`、`looks.json`、`choices.json` 与「更新内置模组」只操作 NpcLook 目录，不破坏 MusicStream。
#[test]
fn m1_music_stream_never_hijacks_npclook_or_updates() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    // 1) 安装排名靠前的内置音乐包 SdvModManager.MusicStream（1.0.0，带 content.json）
    let music_dir = mods.join(boot_opt::BUILTIN_MUSIC_STREAM_DIR);
    let music_content = json!({
        "Format": "2.0.0",
        "Changes": [{
            "Action": "EditData",
            "Target": "Data/AudioChanges",
            "Priority": "Late",
            "Entries": {}
        }]
    })
    .to_string();
    file(
        music_dir.join("manifest.json"),
        json!({
            "Name": "[管家] 音乐边播边读",
            "Author": "SDV Mod Manager",
            "Version": "1.0.0",
            "UniqueID": boot_opt::BUILTIN_MUSIC_STREAM_UID,
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    file(music_dir.join("content.json"), &music_content)?;

    // 2) 安装一个旧版停用副本（外层点目录导致 parent_disabled）和一个旧版启用主副本 SdvModManager.NpcLook (1.1.0)
    let parent_dis_copy = mods.join(".旧目录/SdvModManager.NpcLook");
    file(
        parent_dis_copy.join("manifest.json"),
        json!({
            "Name": "SDV Mod Manager NPC Look",
            "Author": "SDV Mod Manager",
            "Version": "1.0.0",
            "UniqueID": npc_look::BUILTIN_MOD_UID,
            "EntryDll": "SdvModManager.NpcLook.dll"
        })
        .to_string(),
    )?;
    let npclook_dir = mods.join(npc_look::BUILTIN_MOD_DIR_NAME);
    file(
        npclook_dir.join("manifest.json"),
        json!({
            "Name": "SDV Mod Manager NPC Look",
            "Author": "SDV Mod Manager",
            "Version": "1.1.0",
            "UniqueID": npc_look::BUILTIN_MOD_UID,
            "EntryDll": "SdvModManager.NpcLook.dll"
        })
        .to_string(),
    )?;
    file(npclook_dir.join("SdvModManager.NpcLook.dll"), b"OLD-110")?;

    // 3) 放入一个测试存档与一个立绘美化包，验证 save-guard.json / looks.json / choices.json 全部落盘到 NpcLook 目录
    write_save(&saves, "FarmM1_1", "太阳", "农夫", "<SaveGame></SaveGame>")?;
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, 128, 128);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer
            .write_image_data(&vec![255u8; 128 * 128 * 4])
            .unwrap();
    }
    file(
        mods.join("[1]美化/AbiPortrait/assets/Abigail.png"),
        &png_bytes,
    )?;
    write_cp(
        &mods,
        "[1]美化/AbiPortrait",
        "Abigail Portrait M1",
        "Test.AbiPortraitM1",
        None,
        &json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "Load",
                "Target": "Portraits/Abigail",
                "FromFile": "assets/Abigail.png"
            }]
        }),
    )?;
    file(
        mods.join("[1]美化/AbiPortraitB/assets/Abigail.png"),
        &png_bytes,
    )?;
    write_cp(
        &mods,
        "[1]美化/AbiPortraitB",
        "Abigail Portrait M1 B",
        "Test.AbiPortraitM1B",
        None,
        &json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "Load",
                "Target": "Portraits/Abigail",
                "FromFile": "assets/Abigail.png"
            }]
        }),
    )?;
    e.invalidate_library();

    // 验证 find_builtin_mod 严格返回启用中的 SdvModManager.NpcLook（1.1.0），绝不是 MusicStream（1.0.0）
    let found = e
        .find_builtin_mod()?
        .expect("应找到已安装的 SdvModManager.NpcLook");
    assert_eq!(found.rel_path, npc_look::BUILTIN_MOD_DIR_NAME);
    assert_eq!(found.installed_version, "1.1.0");
    assert!(found.enabled);

    // 验证 sync_save_guard 只写入 NpcLook 目录，绝不写入 MusicStream 目录
    let sync = e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
    assert!(sync.synced && sync.wrote_file);
    assert!(npclook_dir.join(save_guard::SAVE_GUARD_FILE_NAME).is_file());
    assert!(!music_dir.join(save_guard::SAVE_GUARD_FILE_NAME).exists());

    // 验证同步外观文件 looks.json 与设置外观写入 choices.json 都落在 NpcLook 目录
    e.sync_npc_looks_if_installed()?;
    let cands = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Abigail".into(),
    })?;
    let opt_id = cands
        .portrait
        .options
        .first()
        .expect("应存在阿比盖尔立绘候选项")
        .id
        .clone();
    let _ = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "portrait".into(),
        option_id: Some(opt_id),
    })?;
    assert!(npclook_dir.join("looks.json").is_file());
    assert!(npclook_dir.join("choices.json").is_file());
    assert!(!music_dir.join("looks.json").exists());
    assert!(!music_dir.join("choices.json").exists());

    // 验证「更新内置模组」只更新 NpcLook 目录到内嵌版本，绝不破坏 MusicStream 的 content.json / manifest.json
    let updated = e.install_npc_look_mod()?;
    assert!(updated.status.installed && updated.status.enabled && !updated.status.update_available);
    assert_eq!(
        updated.status.rel_path.as_deref(),
        Some(npc_look::BUILTIN_MOD_DIR_NAME)
    );
    assert!(npclook_dir.join("SdvModManager.NpcLook.dll").is_file());
    assert!(npclook_dir.join(save_guard::SAVE_GUARD_FILE_NAME).is_file());
    assert_eq!(
        fs::read_to_string(music_dir.join("content.json"))?,
        music_content
    );
    assert!(!music_dir.join("SdvModManager.NpcLook.dll").exists());

    // 验证只剩随父目录停用的 NpcLook 副本时，enabled 必须为 false（不再误判为 true）
    fs::remove_dir_all(&npclook_dir)?;
    e.invalidate_library();
    let only_parent_dis = e
        .find_builtin_mod()?
        .expect("应找到随父停用的 NpcLook 副本");
    assert!(
        !only_parent_dis.enabled,
        "外层父目录停用时 find_builtin_mod.enabled 必须为 false"
    );

    // 验证 boot_opt 反查不会错拿到 NpcLook
    let preview = e.preview_boot_optimizations()?;
    assert_eq!(
        preview.items[0].builtin_unique_id,
        boot_opt::BUILTIN_MUSIC_STREAM_UID
    );
    assert_ne!(
        preview.items[0].target_rel_path,
        npc_look::BUILTIN_MOD_DIR_NAME
    );
    Ok(())
}

/// M2 + 小问题 #5：音乐包「应用（含停用旧手工包）」和后悔药「撤销」逐步骤失败注入与恢复验证：
/// 覆盖原地加/去点改名与旧版两跳中转日志；无论哪一步中断，恢复后 Mods 回到事务前状态、
/// 无 `.sdv-mm-*` 残留、无 Pending job、无空 `backups/{job}` 目录，且后续 `recover_installs()` 零报错。
#[test]
fn m2_apply_and_rollback_step_by_step_failure_injection_and_recovery() -> Result {
    // 1) 真实失败注入：apply_boot_optimization 第 2 步（停用旧手工包）目标路径已存在占位目录导致失败
    {
        let (_tmp, mut e) = sandbox()?;
        let mods = e.mods().to_owned();
        let music_dir = mods.join("[1]音乐/BigMusic");
        file(music_dir.join("assets/bgm.ogg"), fake_ogg_bytes(200_000))?;
        write_cp(
            &mods,
            "[1]音乐/BigMusic",
            "Big Music",
            "Test.BigMusic",
            None,
            &json!({
                "Format": "2.0.0",
                "Changes": [{
                    "Action": "EditData",
                    "Target": "Data/AudioChanges",
                    "Entries": {
                        "BigTheme": {
                            "ID": "BigTheme",
                            "Category": "Music",
                            "FilePaths": ["{{AbsoluteFilePath: assets/bgm.ogg}}"]
                        }
                    }
                }]
            }),
        )?;
        // 安装旧手工包与占位冲突目录 `.LegacyManual`
        write_cp(
            &mods,
            "[1]优化/LegacyManual",
            "Legacy Streamer",
            boot_opt::LEGACY_MANUAL_OPTIMIZER_UID,
            None,
            &json!({ "Format": "2.0.0", "Changes": [] }),
        )?;
        file(mods.join("[1]优化/.LegacyManual/blocker.txt"), b"conflict")?;

        let err = e
            .apply_boot_optimization(ApplyBootOptimizationRequest {
                optimization_id: "music_stream_vorbis".into(),
                dry_run: false,
            })
            .unwrap_err();
        assert!(!err.message.is_empty());

        // 核验：Mods 回到事务前状态（新包不存在，旧手工包仍在原位）
        assert!(!mods.join(boot_opt::BUILTIN_MUSIC_STREAM_DIR).exists());
        assert!(mods.join("[1]优化/LegacyManual/manifest.json").is_file());
        // 无 .sdv-mm-* 残留
        for entry in fs::read_dir(&mods)? {
            let name = txt(entry?.file_name());
            assert!(
                !name.starts_with(".sdv-mm-"),
                "失败恢复后不得残留临时目录: {name}"
            );
        }
        // jobs 表无待恢复 Pending 记录
        let pending_jobs: Vec<JobRecord> =
            e.db.all::<JobRecord>("jobs")?
                .into_iter()
                .filter(|j| {
                    j.details_json
                        .as_deref()
                        .is_some_and(|d| d.contains("\"recovery_required\":true"))
                })
                .collect();
        assert!(pending_jobs.is_empty(), "不得残留 Pending 待恢复 job");
        // 小问题 #5：backups/ 下不得留下空的 {job} 目录（跳过 Engine::open 预建的 configs 静态目录）
        let backups_root = e.root.join("backups");
        if backups_root.is_dir() {
            for entry in fs::read_dir(&backups_root)? {
                let p = entry?.path();
                let name = p.file_name().map(txt).unwrap_or_default();
                if p.is_dir() && name != "configs" {
                    assert!(
                        fs::read_dir(&p)?.next().is_some(),
                        "失败后不得留下空的 backups/{{job}} 子目录: {}",
                        txt(&p)
                    );
                }
            }
        }
        // 下次启动 recover_installs() 不报错
        e.recover_installs()?;
        fs::remove_file(mods.join("[1]优化/.LegacyManual/blocker.txt"))?;
        fs::remove_dir(mods.join("[1]优化/.LegacyManual"))?;
        e.invalidate_library();
        e.apply_boot_optimization(ApplyBootOptimizationRequest {
            optimization_id: "music_stream_vorbis".into(),
            dry_run: false,
        })?;
        let gen_dir = mods.join(boot_opt::BUILTIN_MUSIC_STREAM_DIR);
        // 在目录移动完毕、execute_install 写撤销记录时注入真实 SQLite 失败。
        let backups = e.root.join("backups");
        let names = || -> std::io::Result<HashSet<_>> {
            let mut dirs = HashSet::new();
            for entry in fs::read_dir(&backups)? {
                let name = txt(entry?.file_name());
                if !name.starts_with("recovered-") {
                    dirs.insert(name);
                }
            }
            Ok(dirs)
        };
        let before = names()?;
        file(gen_dir.join("content.json"), "{}")?;
        e.invalidate_library();
        e.db.0.execute_batch("CREATE TEMP TRIGGER fail_undo BEFORE INSERT ON undo BEGIN SELECT RAISE(ABORT, 'mid-install'); END;")?;
        let err = e
            .apply_boot_optimization(ApplyBootOptimizationRequest {
                optimization_id: "music_stream_vorbis".into(),
                dry_run: false,
            })
            .unwrap_err();
        e.db.0.execute_batch("DROP TRIGGER fail_undo;")?;
        assert!(err.message.contains("mid-install"), "{err}");
        assert_eq!(names()?, before);
        assert_eq!(fs::read_to_string(gen_dir.join("content.json"))?, "{}");
        assert!(fs::read_dir(&mods)?
            .flatten()
            .all(|p| !txt(p.file_name()).starts_with(".sdv-mm-")));
    }

    // 2) 两种 apply 均覆盖所有目录已移动、尚未提交事务的窗口。
    for use_two_hop in [false, true] {
        for crash_after_steps in 0..=if use_two_hop { 3 } else { 2 } {
            let (_tmp, e) = sandbox()?;
            let mods = e.mods().to_owned();
            let tmp_dir = mods.join(format!(".sdv-mm-apply-{crash_after_steps}"));
            let staged_new = tmp_dir.join("new0");
            let target_new = mods.join(boot_opt::BUILTIN_MUSIC_STREAM_DIR);
            let legacy_from = mods.join("[1]优化/LegacyManual");
            let legacy_hop = tmp_dir.join("legacy0");
            let legacy_to = mods.join("[1]优化/.LegacyManual");

            file(staged_new.join("manifest.json"), r#"{"Name":"New"}"#)?;
            file(legacy_from.join("manifest.json"), r#"{"Name":"Legacy"}"#)?;

            let moves = if use_two_hop {
                vec![
                    (staged_new.clone(), target_new.clone()),
                    (legacy_from.clone(), legacy_hop.clone()),
                    (legacy_hop.clone(), legacy_to.clone()),
                ]
            } else {
                vec![
                    (staged_new.clone(), target_new.clone()),
                    (legacy_from.clone(), legacy_to.clone()),
                ]
            };
            // 通过生产同款 Engine::journal 写入 Pending 事务日志
            let job = e.journal(&moves, &tmp_dir, &[])?;

            // 实际只执行前 crash_after_steps 步后立即「崩溃」
            for (src, dst) in moves.iter().take(crash_after_steps) {
                if let Some(p) = dst.parent() {
                    fs::create_dir_all(p)?;
                }
                fs::rename(src, dst)?;
            }

            e.recover_installs()?;
            assert!(!target_new.exists(), "step={crash_after_steps} 不应留新包");
            assert!(
                legacy_from.join("manifest.json").is_file(),
                "step={crash_after_steps} 旧手工包必须回到原位"
            );
            assert!(
                !legacy_to.exists(),
                "step={crash_after_steps} 不应留停用目录"
            );
            assert!(
                !tmp_dir.exists(),
                "step={crash_after_steps} 不得残留 .sdv-mm-*"
            );
            let job_after: JobRecord = e.db.get("jobs", &job.job_id)?.unwrap();
            assert!(
                job_after
                    .details_json
                    .as_deref()
                    .is_none_or(|d| !d.contains("\"recovery_required\":true")),
                "恢复后 jobs 表不得残留 Pending 待恢复标记"
            );
            // 再次启动 recover_installs 零报错
            e.recover_installs()?;
        }
    }
    // 3) 后悔药 rollback 覆盖直接改名与旧两跳中转的所有中断点。
    for use_two_hop in [false, true] {
        let max_steps = if use_two_hop { 3 } else { 2 };
        for crash_after_steps in 0..=max_steps {
            let (_tmp, e) = sandbox()?;
            let mods = e.mods().to_owned();
            let tmp_dir = mods.join(format!(".sdv-mm-rb-{use_two_hop}-{crash_after_steps}"));
            let removed_new = mods.join(boot_opt::BUILTIN_MUSIC_STREAM_DIR);
            let backup_slot = tmp_dir.join("del0");
            let legacy_disabled = mods.join("[1]优化/.LegacyManual");
            let legacy_hop = tmp_dir.join("rev0");
            let legacy_enabled = mods.join("[1]优化/LegacyManual");

            file(
                removed_new.join("manifest.json"),
                r#"{"Name":"MusicStream"}"#,
            )?;
            file(
                legacy_disabled.join("manifest.json"),
                r#"{"Name":"Legacy"}"#,
            )?;
            fs::create_dir_all(&tmp_dir)?;

            let moves = if use_two_hop {
                vec![
                    (removed_new.clone(), backup_slot.clone()),
                    (legacy_disabled.clone(), legacy_hop.clone()),
                    (legacy_hop.clone(), legacy_enabled.clone()),
                ]
            } else {
                vec![
                    (removed_new.clone(), backup_slot.clone()),
                    (legacy_disabled.clone(), legacy_enabled.clone()),
                ]
            };

            let job = e.journal(&moves, &tmp_dir, &[])?;

            for (src, dst) in moves.iter().take(crash_after_steps) {
                if let Some(p) = dst.parent() {
                    fs::create_dir_all(p)?;
                }
                fs::rename(src, dst)?;
            }

            e.recover_installs()?;
            // 恢复回回滚前状态：MusicStream 在原位，.LegacyManual 仍在原位，无临时目录，无 Pending job
            assert!(removed_new.join("manifest.json").is_file());
            assert!(legacy_disabled.join("manifest.json").is_file());
            assert!(!legacy_enabled.exists());
            assert!(!tmp_dir.exists());
            let job_after: JobRecord = e.db.get("jobs", &job.job_id)?.unwrap();
            assert!(
                job_after
                    .details_json
                    .as_deref()
                    .is_none_or(|d| !d.contains("\"recovery_required\":true")),
                "恢复后 jobs 表不得残留 Pending 待恢复标记"
            );
            e.recover_installs()?;
        }
    }

    Ok(())
}

/// M3：游戏退出不再调用 `Engine::open`：
/// 1) 正在下载中的 `.part` 文件（staging / Downloads / 自更新 exe 同目录）与 `downloading` 记录完好保留；
/// 2) `game_status_changed(false)` 与 `smapi_launch_update(phase="exited")` 严格先于 `save_guard_updated` 发出；
/// 3) `db.rs` 已设置 `PRAGMA busy_timeout = 5000`；
/// 4) 刚退出马上再启动游戏经主 `Runtime` 串行执行，不并发冲突。
#[test]
fn m3_game_exit_no_engine_open_preserves_parts_and_orders_events() -> Result {
    let (tmp, mut e) = sandbox()?;
    install_stub_smapi(&mut e)?;
    e.install_npc_look_mod()?;

    // 确认 busy_timeout 已配置为 5000ms
    let busy_timeout: i64 = e.db.0.query_row("PRAGMA busy_timeout;", [], |r| r.get(0))?;
    assert_eq!(busy_timeout, 5000);

    // 准备一个测试存档与一个 CP 模组，确保退出后主引擎需要跑 save-guard 同步并推送 save_guard_updated
    let saves = tmp.path().join("Saves");
    write_save(&saves, "FarmM3_1", "麦田", "农夫", "<SaveGame></SaveGame>")?;

    // 在 3 处下载目录各放一份正在下载的 `.part` 文件，并在数据库放入一条 downloading 记录
    let staging_part = e.root.join("staging/active_mod.part");
    let downloads_part = Path::new(&e.cfg.public.downloads_dir).join("active_nexus.part");
    let app_upd_part = e
        .exe_path
        .parent()
        .unwrap()
        .join(".sdv-app-update-inflight.part");
    file(&staging_part, b"downloading-staging")?;
    file(&downloads_part, b"downloading-browser")?;
    file(&app_upd_part, b"downloading-self-update")?;

    let dl_item = StagingItem {
        stage_id: "st_dl_m3".into(),
        filename: "active.zip".into(),
        source_path: txt(&staging_part),
        size_bytes: 19,
        role: "new_mod".into(),
        order_index: 0,
        matched_suite_key: None,
        matched_suite_name: None,
        target_category: Some("[1]未分类".into()),
        detected_version: None,
        manifests_found: vec![],
        zh_files_found: vec![],
        nested_flattened: false,
        direct_cn_warning: false,
        target_dirs: vec![],
        status: "downloading".into(),
        conflict_note: None,
        source_key: None,
        linked_suite_keys: vec![],
        sub_targets: vec![],
        portraiture_pack: None,
    };
    e.db.put("staging_items", &dl_item.stage_id, &dl_item)?;

    // 将 Engine 包装进 Runtime::shared（与生产一致，注册 Weak<Runtime> 供退出监控回派主 Engine）
    let events_sink = e.full_events.clone();
    let root_copy = e.root.clone();
    let state = scheduler::Runtime::shared(e);

    // 让第一次启动命令持有主引擎锁直到退出事件到达，确保退出同步、再次启动和写命令真实争锁。
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let first_state = state.clone();
    events_sink.lock().unwrap().clear();
    let first = std::thread::spawn(move || {
        block(dispatch(first_state, "launch_game".into(), move |eng| {
            let launch = eng.launch_game(LaunchGameRequest::default())?;
            release_rx.recv_timeout(Duration::from_secs(15)).unwrap();
            Ok(launch)
        }))
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    while !events_sink.lock().unwrap().iter().any(|ev| {
        ev.event_type == "smapi_launch_update"
            && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
    }) {
        assert!(Instant::now() < deadline, "未收到退出事件");
        std::thread::sleep(Duration::from_millis(5));
    }
    let (restart, write) = block(async {
        let launch = dispatch(state.clone(), "launch_game".into(), |e| {
            e.launch_game(LaunchGameRequest::default())
        });
        let write = dispatch(state.clone(), "create_profile".into(), |e| {
            e.create_profile(CreateProfileRequest {
                name: "退出后立刻写入".into(),
                description: String::new(),
                color: None,
                bound_save_folder: Some("FarmM3_1".into()),
                clone_from_profile_id: None,
            })
        });
        tokio::pin!(launch, write);
        assert!(futures_util::poll!(&mut launch).is_pending());
        assert!(futures_util::poll!(&mut write).is_pending());
        assert!(!events_sink
            .lock()
            .unwrap()
            .iter()
            .rev()
            .take_while(|ev| ev.event_type != "smapi_launch_update")
            .any(|ev| ev.event_type == "save_guard_updated"));
        release_tx.send(()).unwrap();
        tokio::join!(launch, write)
    });
    assert!(first.join().unwrap()?.launched);
    assert!(restart?.launched);
    let profile = write?;

    // 等待直到退出事件之后、主引擎异步发出的 save_guard_updated 到达
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let evs = events_sink.lock().unwrap();
        let exited_pos = evs.iter().position(|ev| {
            ev.event_type == "smapi_launch_update"
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
        });
        let has_post_exit_sg = exited_pos.is_some_and(|ex_i| {
            evs.iter()
                .enumerate()
                .any(|(i, ev)| i > ex_i && ev.event_type == "save_guard_updated")
        });
        if has_post_exit_sg {
            break;
        }
        drop(evs);
        std::thread::sleep(Duration::from_millis(20));
    }

    // 核验 1：所有 .part 文件和 downloading 状态完好无损（证明未调用 Engine::open / clean_downloads）
    assert!(staging_part.is_file(), "staging .part 不得被游戏退出清理");
    assert!(
        downloads_part.is_file(),
        "downloads .part 不得被游戏退出清理"
    );
    assert!(app_upd_part.is_file(), "自更新 .part 不得被游戏退出清理");
    let st_check = db::Db::open(&root_copy)?
        .get::<StagingItem>("staging_items", "st_dl_m3")?
        .expect("downloading staging_items 记录应保留");
    assert_eq!(st_check.status, "downloading");

    // 核验 2：事件顺序 —— game_status_changed(false) 与 smapi_launch_update(exited) 均严格先于退出后的 save_guard_updated
    let evs = events_sink.lock().unwrap().clone();
    let stopped_idx = evs
        .iter()
        .position(|ev| {
            ev.event_type == "game_status_changed"
                && ev.data.as_ref().and_then(|d| d["running"].as_bool()) == Some(false)
        })
        .expect("应发出 game_status_changed(false)");
    let exited_idx = evs
        .iter()
        .position(|ev| {
            ev.event_type == "smapi_launch_update"
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
        })
        .expect("应发出 smapi_launch_update(exited)");
    let post_exit_sg_idx = evs
        .iter()
        .enumerate()
        .find(|(i, ev)| *i > exited_idx && ev.event_type == "save_guard_updated")
        .map(|(i, _)| i)
        .expect("退出后主引擎异步同步完成后应发出 save_guard_updated");
    assert!(
        stopped_idx < exited_idx && exited_idx < post_exit_sg_idx,
        "退出事件必须先于 save-guard 同步发出: stopped={stopped_idx}, exited={exited_idx}, sg={post_exit_sg_idx}"
    );

    // 第二次退出后再确认真实写命令提交成功，避免临时目录先于退出任务被清理。
    let deadline = Instant::now() + Duration::from_secs(10);
    while events_sink
        .lock()
        .unwrap()
        .iter()
        .filter(|ev| {
            ev.event_type == "smapi_launch_update"
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("exited")
        })
        .count()
        < 2
    {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    let profiles = block(dispatch(state, "list_profiles".into(), |e| {
        e.list_profiles()
    }))?;
    assert!(profiles.iter().any(|p| p.id == profile.id));
    Ok(())
}

/// M5：方案 A 历史按「缺模组进档并真实存档」自动清理，而「返回标题画面（不存档）」保留条目，
/// 且 XML/modData 仍有实际证据的模组仍以扫描结果为准继续拦截。
#[test]
fn m5_history_pruned_only_when_save_actually_saved_and_xml_authoritative() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    // 1) 安装 3 个模组：
    //    - TractorMod（纯 C# 兜底，写进 csharp_fallback_mods）
    //    - WearMoreRings（仅靠 modData 命中、无 sample_entity_keys，通过 history.recognized_mods 兜底）
    //    - ARV（有真实 XML 地点证据 Custom_ARVHouse）
    write_code(
        &mods,
        "[1]功能/TractorMod",
        "Tractor Mod",
        "Pathoschild.TractorMod",
        Some("1401"),
    )?;
    write_code(
        &mods,
        "[1]功能/WearMoreRings",
        "Wear More Rings",
        "bcmpinc.WearMoreRings",
        Some("3214"),
    )?;
    write_cp(
        &mods,
        "[1]扩展/ARV",
        "Always Raining in the Valley",
        "HimeTarts.ARV.CP",
        Some("9999"),
        &json!({
            "CustomLocations": [{ "Name": "Custom_ARVHouse" }],
            "Changes": []
        }),
    )?;

    // 存档内有 ARV 地点与 WearMoreRings 的 modData
    write_save(
        &saves,
        "FarmM5_1",
        "桃源",
        "阿桃",
        "<SaveGame><locations><GameLocation><name>Custom_ARVHouse</name></GameLocation></locations><player><modData><item><key><string>bcmpinc.WearMoreRings/ExtraSlot</string></key><value><string>1</string></value></item></modData></player></SaveGame>",
    )?;

    // 2) 首次全启用态：同步扫描并模拟带着这 3 个模组进过档且保存
    e.invalidate_library();
    let _ = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "FarmM5_1".into(),
        force_rescan: true,
    })?;
    let ctx_with_mods = e.capture_launch_save_guard_context();
    let mut mod_set = HashSet::new();
    mod_set.insert("FarmM5_1".to_owned());
    save_guard::record_exit_save_history(
        &e.root,
        &["FarmM5_1".to_owned()],
        &mod_set,
        Some(&ctx_with_mods),
    );

    // 3) 卸载 TractorMod 与 WearMoreRings（模拟玩家不想要它们了），同时把存档里 WearMoreRings 的 modData 删掉但保留 ARV 的地点；
    //    也卸载 ARV 验证 XML 证据仍权威
    fs::remove_dir_all(mods.join("[1]功能/TractorMod"))?;
    fs::remove_dir_all(mods.join("[1]功能/WearMoreRings"))?;
    fs::remove_dir_all(mods.join("[1]扩展/ARV"))?;
    // 清理 modData（模拟只剩 history.recognized_mods 兜底的 WearMoreRings），保留 Custom_ARVHouse
    write_save(
        &saves,
        "FarmM5_1",
        "桃源",
        "阿桃",
        "<SaveGame><locations><GameLocation><name>Custom_ARVHouse</name></GameLocation></locations><player></player></SaveGame>",
    )?;
    e.invalidate_library();

    // 此时三者均应被识别为缺失（会拦）
    let before = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "FarmM5_1".into(),
        force_rescan: true,
    })?;
    let keys_before: HashSet<String> = before
        .used_mods
        .iter()
        .map(|m| m.suite_key.clone())
        .collect();
    assert!(
        keys_before.contains("nexus:1401"),
        "卸载后 TractorMod 应先被拦"
    );
    assert!(
        keys_before.contains("nexus:3214"),
        "卸载后仅靠 history 兜底的 WearMoreRings 应先被拦"
    );
    assert!(
        keys_before.contains("nexus:9999"),
        "XML 中仍有 Custom_ARVHouse 的 ARV 应被拦"
    );

    // 4) 场景 A：缺模组进档但玩家选了「返回标题画面（不存档）」 -> modified_saves 为空 -> 全部保留仍拦截！
    let ctx_missing = e.capture_launch_save_guard_context();
    save_guard::record_exit_save_history(
        &e.root,
        &["FarmM5_1".to_owned()],
        &HashSet::new(),
        Some(&ctx_missing),
    );
    let after_no_save = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "FarmM5_1".into(),
        force_rescan: true,
    })?;
    let keys_no_save: HashSet<String> = after_no_save
        .used_mods
        .iter()
        .map(|m| m.suite_key.clone())
        .collect();
    assert!(
        keys_no_save.contains("nexus:1401"),
        "不存档退出后 TractorMod 仍须保留拦截"
    );
    assert!(
        keys_no_save.contains("nexus:3214"),
        "不存档退出后 history-only 项仍须保留拦截"
    );
    assert!(keys_no_save.contains("nexus:9999"), "ARV 仍须拦截");

    // 5) 场景 B：缺模组进档并真实存了档 -> modified_saves 包含 FarmM5_1 ->
    //    清掉 TractorMod 与 history-only 的 WearMoreRings，不再误拦；但 XML 仍有实体证据的 ARV 依然拦截！
    let mut saved_set = HashSet::new();
    saved_set.insert("FarmM5_1".to_owned());
    save_guard::record_exit_save_history(
        &e.root,
        &["FarmM5_1".to_owned()],
        &saved_set,
        Some(&ctx_missing),
    );
    let after_saved = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "FarmM5_1".into(),
        force_rescan: true,
    })?;
    let keys_saved: HashSet<String> = after_saved
        .used_mods
        .iter()
        .map(|m| m.suite_key.clone())
        .collect();
    assert!(
        !keys_saved.contains("nexus:1401"),
        "缺模组进档并存档后，C# 兜底 TractorMod 必须清除不再永久误拦"
    );
    assert!(
        !keys_saved.contains("nexus:3214"),
        "缺模组进档并存档后，仅靠 history 兜底的条目必须清除不再永久误拦"
    );
    assert!(
        keys_saved.contains("nexus:9999"),
        "XML 仍能查到实体证据的 ARV 必须以扫描结果为准继续拦截"
    );
    Ok(())
}

/// S1：`BootLiveTracker::tick_timers` 在 `stopped_for_gameplay`（如到标题前闪退停在按任意键退出）后不再误判 completed
#[test]
fn s1_boot_live_tracker_stops_timers_after_stopped_for_gameplay() {
    let ready = || {
        let mut tracker = boot_perf::BootLiveTracker::new();
        tracker.ingest_bytes(b"[10:00:00 INFO  SMAPI] Mods loaded and ready!\n", 500);
        tracker.ingest_bytes(
            b"[10:00:01 INFO  SMAPI] Type 'help' for help, or 'help <cmd>' for a command's usage\n",
            1000,
        );
        tracker
    };
    assert!(ready().tick_timers(10_000), "对照组必须触发 5 秒兜底");
    for prefix in ["", "[10:00:02 INFO  SMAPI] "] {
        let mut tracker = ready();
        tracker.ingest_bytes(
            format!("{prefix}Game has ended. Press any key to exit.\n").as_bytes(),
            2000,
        );
        assert!(!tracker.tick_timers(10_000));
        assert!(!tracker.tick_timers(700_000));
        assert!(!tracker.reached_title_ready && !tracker.timed_out);
    }
}

/// S2：细粒度 `save_content_fp`（i18n / 纯外观不失效，adds_to_save 失效）、`launch_for_save` 单存档同步
#[test]
fn s2_fine_grained_fp_and_launch_for_save_single_sync() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");
    e.install_npc_look_mod()?;

    // 1) 初始一个 adds_to_save 模组
    write_cp(
        &mods,
        "[1]扩展/AlphaExp",
        "Alpha Expansion",
        "Test.AlphaExp",
        Some("8001"),
        &json!({ "CustomLocations": [{ "Name": "Custom_Alpha" }], "Changes": [] }),
    )?;
    file(
        mods.join("[1]扩展/AlphaExp/i18n/default.json"),
        r#"{"hello":"Hello"}"#,
    )?;
    e.invalidate_library();
    let fp1 = {
        let suites = e.lib()?.suites.clone();
        save_guard::compute_save_guard_index_fingerprint(&mods, &suites)
    };

    // 修改 i18n/zh.json（只改汉化，不改 adds_to_save） -> 指纹不变！
    file(
        mods.join("[1]扩展/AlphaExp/i18n/zh.json"),
        r#"{"hello":"你好"}"#,
    )?;
    e.invalidate_library();
    let fp2 = {
        let suites = e.lib()?.suites.clone();
        save_guard::compute_save_guard_index_fingerprint(&mods, &suites)
    };
    assert_eq!(fp1, fp2, "只增改 i18n/zh.json 不得导致 save_guard 指纹失效");

    // 新装一个纯外观 CP 模组（EditImage，adds_to_save == false） -> 指纹不变！
    write_cp(
        &mods,
        "[1]美化/PurePortrait",
        "Pure Portrait",
        "Test.PurePortrait",
        Some("8002"),
        &json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditImage",
                "Target": "Portraits/Abigail",
                "FromFile": "assets/abigail.png"
            }]
        }),
    )?;
    e.invalidate_library();
    let fp3 = {
        let suites = e.lib()?.suites.clone();
        save_guard::compute_save_guard_index_fingerprint(&mods, &suites)
    };
    assert_eq!(fp1, fp3, "新装纯外观美化包不得导致全存档缓存失效");

    // 新装一个 adds_to_save 模组（新增地点） -> 指纹必须变化！
    write_cp(
        &mods,
        "[1]扩展/BetaExp",
        "Beta Expansion",
        "Test.BetaExp",
        Some("8003"),
        &json!({ "CustomLocations": [{ "Name": "Custom_Beta" }], "Changes": [] }),
    )?;
    e.invalidate_library();
    let fp4 = {
        let suites = e.lib()?.suites.clone();
        save_guard::compute_save_guard_index_fingerprint(&mods, &suites)
    };
    assert_ne!(fp1, fp4, "新装会往存档加东西的模组必须触发指纹更新");

    // 未解析的内容框架仍会通过 UniqueID 命中存档。
    file(
        mods.join("CustomBuildings/manifest.json"),
        json!({
            "UniqueID":"Test.CustomBuildings","Name":"Buildings","Version":"1.0.0","Author":"Test",
            "ContentPackFor":{"UniqueID":"PeacefulEnd.SolidFoundations"}
        })
        .to_string(),
    )?;
    e.invalidate_library();
    let fp5 = save_guard::compute_save_guard_index_fingerprint(&mods, &e.lib()?.suites);
    assert_ne!(fp4, fp5);

    let beta = mods.join("[1]扩展/BetaExp");
    file(
        beta.join("content.json"),
        r#"{"CustomLocations":[{"Name":"Custom_Beta"}],"Changes":[{"Action":"Include","FromFile":"data/a.json"}]}"#,
    )?;
    file(
        beta.join("data/a.json"),
        r#"{"Changes":[{"Action":"Include","FromFile":"data/b.json"}]}"#,
    )?;
    let nested = beta.join("data/b.json");
    file(&nested, r#"{"CustomLocations":[{"Name":"Custom_C"}]}"#)?;
    e.invalidate_library();
    let fp6 = save_guard::compute_save_guard_index_fingerprint(&mods, &e.lib()?.suites);
    file(&nested, r#"{"CustomLocations":[{"Name":"Custom_D"}]}"#)?;
    e.invalidate_library();
    assert_ne!(
        fp6,
        save_guard::compute_save_guard_index_fingerprint(&mods, &e.lib()?.suites)
    );

    // 2) 验证「从存档启动」单存档同步：存在 2 个未扫描存档时，传入 target_save 只扫描目标存档，不扫无关存档
    write_save(
        &saves,
        "TargetSave_1",
        "目标档",
        "玩家A",
        "<SaveGame><locations><GameLocation><name>Custom_Alpha</name></GameLocation></locations></SaveGame>",
    )?;
    write_save(
        &saves,
        "OtherSave_2",
        "其他档",
        "玩家B",
        "<SaveGame><locations><GameLocation><name>Custom_Beta</name></GameLocation></locations></SaveGame>",
    )?;

    let res_single = e.sync_save_guard_before_launch(Some("TargetSave_1"))?;
    assert!(res_single.synced);
    assert_eq!(res_single.rescanned_saves, 1, "从存档启动只应重扫目标存档");
    // 目标存档已入 SQLite 缓存，而其他存档仍未扫描（未浪费启动前时间）
    assert!(e
        .db
        .get::<Value>("save_guard_cache", "TargetSave_1")?
        .is_some());
    assert!(e
        .db
        .get::<Value>("save_guard_cache", "OtherSave_2")?
        .is_none());

    Ok(())
}

/// S3：游戏运行中 `sync_save_guard` IPC 与变更钩子均不写盘、仅登记待写标记，待游戏退出后统一落盘；
/// Windows 上同时验证 `visual::atomic` 遇到瞬时文件独占锁时自动重试成功。
#[test]
fn s3_game_running_defers_save_guard_write_and_flushes_on_exit() -> Result {
    let (tmp, mut e) = sandbox()?;
    let saves = tmp.path().join("Saves");
    e.install_npc_look_mod()?;
    write_save(&saves, "FarmS3_1", "星光", "农夫", "<SaveGame></SaveGame>")?;

    // 先在未运行时同步一次，记下 save-guard.json 内容
    let init = e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
    assert!(init.synced && init.wrote_file && !init.deferred);
    let sg_path = e
        .mods()
        .join(npc_look::BUILTIN_MOD_DIR_NAME)
        .join(save_guard::SAVE_GUARD_FILE_NAME);
    let before_bytes = fs::read(&sg_path)?;

    // 切换为游戏运行态
    e.game_running = || true;

    // 1) 游戏运行时显式调 sync_save_guard：不写盘、返回 deferred=true、登记 save_guard_dirty
    let deferred_res = e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
    assert!(!deferred_res.synced && !deferred_res.wrote_file && deferred_res.deferred);
    assert!(e.save_guard_dirty.load(Ordering::SeqCst));
    assert_eq!(fs::read(&sg_path)?, before_bytes);

    // 2) 游戏运行时创建绑定该存档的新方案（会调 sync_save_guard_after_mutation）：不写 save-guard.json，只记脏标记
    e.create_profile(CreateProfileRequest {
        name: "运行中新建方案".into(),
        description: String::new(),
        color: None,
        bound_save_folder: Some("FarmS3_1".into()),
        clone_from_profile_id: None,
    })?;
    assert!(e.save_guard_dirty.load(Ordering::SeqCst));
    assert_eq!(
        fs::read(&sg_path)?,
        before_bytes,
        "游戏运行中绝不能写 save-guard.json"
    );

    // 3) 模拟游戏退出：调用 refresh_save_guard_after_game_exit 统一写盘并清除脏标记
    e.game_running = || false;
    e.refresh_save_guard_after_game_exit()?;
    assert!(!e.save_guard_dirty.load(Ordering::SeqCst));
    let after_raw = fs::read_to_string(&sg_path)?;
    assert!(
        after_raw.contains("运行中新建方案"),
        "游戏退出统一同步后应把运行期间的方案绑定变化写入 save-guard.json"
    );

    // Steam 直接启动时没有回调，运行中查询不得补写，退出后查询应落盘。
    e.game_running = || true;
    e.sync_save_guard_after_mutation()?;
    e.get_save_guard_status()?;
    assert!(e.save_guard_dirty.load(Ordering::SeqCst));
    e.game_running = || false;
    fs::remove_file(&sg_path)?;
    assert!(e.get_save_guard_status()?.expectation_file_exists);
    assert!(!e.save_guard_dirty.load(Ordering::SeqCst));
    assert!(fs::read_to_string(&sg_path)?.contains("运行中新建方案"));

    // 4) Windows 瞬时文件锁重试测试：visual::atomic 在目标文件被独占锁 90ms 时重试成功
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let lock_target = tmp.path().join("atomic_retry_target.json");
        fs::write(&lock_target, b"old")?;
        let handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&lock_target)?;
        let releaser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(90));
            drop(handle);
        });
        visual::atomic(&lock_target, b"new-after-retry")?;
        releaser.join().unwrap();
        assert_eq!(fs::read(&lock_target)?, b"new-after-retry");
    }

    Ok(())
}

/// S4：去重判断 `c.enabled && !c.parent_disabled`；多 CP 子包套件的 `suite_default_comp` 不被尾部可选子包覆盖
#[test]
fn s4_parent_disabled_dedup_and_multi_cp_suite_attribution() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    // 1) 同一个地点键由两个套件提供：A 处于外层停用目录（c.enabled=true 但 parent_disabled=true），B 真正启用 -> 归属必须选 B
    write_cp(
        &mods,
        "[1]旧包/.停用外层/OldLoc",
        "Old Loc",
        "Test.OldLoc",
        Some("9001"),
        &json!({ "CustomLocations": [{ "Name": "Custom_SharedBay" }], "Changes": [] }),
    )?;
    write_cp(
        &mods,
        "[1]新包/NewLoc",
        "New Loc",
        "Test.NewLoc",
        Some("9002"),
        &json!({ "CustomLocations": [{ "Name": "Custom_SharedBay" }], "Changes": [] }),
    )?;

    // 2) 同一个 Nexus 套件含两个 CP 子包：主包声明 NPC "Annetta"，尾部可选包声明一个普通地点且两者都启用
    write_cp(
        &mods,
        "[1]复合/SuiteMain",
        "Cape Suite Main",
        "Test.CapeMain",
        Some("9010"),
        &json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/Characters",
                "Entries": { "Annetta": { "DisplayName": "安妮塔" } }
            }]
        }),
    )?;
    write_cp(
        &mods,
        "[1]复合/SuiteOptionalZ",
        "Cape Suite Optional Addon",
        "Test.CapeOptionalZ",
        Some("9010"),
        &json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/Locations",
                "Entries": { "Custom_OptionalRoom": {} }
            }]
        }),
    )?;

    write_save(
        &saves,
        "FarmS4_1",
        "海湾",
        "农夫",
        "<SaveGame><locations><GameLocation><name>Custom_SharedBay</name><characters><NPC><name>Annetta</name></NPC></characters></GameLocation></locations></SaveGame>",
    )?;

    e.invalidate_library();
    let detail = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "FarmS4_1".into(),
        force_rescan: true,
    })?;

    // 验证 SharedBay 归属给真正启用的 NewLoc，而非随父停用的 OldLoc
    assert!(detail.used_mods.iter().any(|m| m.suite_key == "nexus:9002"));
    assert!(
        !detail.used_mods.iter().any(|m| m.suite_key == "nexus:9001"),
        "随父目录停用的提供者不应抢占真正启用提供者的键归属"
    );

    // 验证多 CP 套件仅要求真正提供 Annetta 的主包 Test.CapeMain，而不误绑定尾部可选子包 Test.CapeOptionalZ
    let cape = detail
        .used_mods
        .iter()
        .find(|m| m.suite_key == "nexus:9010")
        .expect("应识别出 Cape 套件");
    assert_eq!(cape.required_unique_ids, vec!["Test.CapeMain".to_owned()]);
    Ok(())
}

/// S5：流式 XML 扫描安全上限 —— `text_buf` 截断在 4 KiB、栈深度超 256 放行、超体积上限放行
#[test]
fn s5_xml_scan_limits_truncate_text_and_pass_on_overflow() -> Result {
    // 1) text_buf 截断在 4 KiB（含多字节中文不截断半个 UTF-8 字符）
    let huge_cn = "星".repeat(4000); // 12000 字节
    let capped = save_guard::test_push_capped_str(&huge_cn);
    assert!(capped.len() <= 4096);
    assert!(capped.len() >= 4092);
    assert!(capped.is_char_boundary(capped.len()));

    // 2) 嵌套深度超过 256 -> 返回 LimitExceeded
    let mut deep_xml = String::new();
    for _ in 0..300 {
        deep_xml.push_str("<x>");
    }
    deep_xml.push('v');
    for _ in 0..300 {
        deep_xml.push_str("</x>");
    }
    assert_eq!(
        save_guard::test_scan_xml_bytes_with_limits(deep_xml.as_bytes(), 1024 * 1024, 256)?,
        save_guard::XmlScanStatus::LimitExceeded
    );

    // 3) 读取字节数超过 max_bytes 上限 -> 返回 LimitExceeded
    let big_xml = format!("<SaveGame><junk>{}</junk></SaveGame>", "A".repeat(4096));
    assert_eq!(
        save_guard::test_scan_xml_bytes_with_limits(big_xml.as_bytes(), 1024, 256)?,
        save_guard::XmlScanStatus::LimitExceeded
    );

    // 4) 端到端验证：损坏超深存档走 inspect_save_mods 时视作无法检查并安全放行（不报错、不误拦）
    let (tmp, mut e) = sandbox()?;
    let saves = tmp.path().join("Saves");
    write_save(&saves, "DeepSave_1", "深层", "农夫", &deep_xml)?;
    let res = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "DeepSave_1".into(),
        force_rescan: true,
    })?;
    assert!(res.used_mods.is_empty(), "超限损坏存档应安全放行不误拦");
    assert_eq!(res.missing_mod_count, 0);
    Ok(())
}

/// S8 + 小问题 #6/#8：
/// - S8：预览/应用/撤销前核对磁盘存在性（手动删除包或只剩空目录自动修复不报错）、多副本优先启用副本、Priority 保持 Late；
/// - 小问题 #6：600 秒超时判定与 `timeout` 状态输出；
/// - 小问题 #8：历史启动记录经 `refresh_advisory_actions` 在 `EnableImageCache: true` 时不给停用 SinZ 按钮。
#[test]
fn s8_disk_consistency_multi_copy_and_small_issues_6_8() -> Result {
    let (_tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();

    // 1) 准备一个可流式化音乐包
    let music_dir = mods.join("[1]音乐/MusicA");
    file(music_dir.join("assets/song.ogg"), fake_ogg_bytes(200_000))?;
    write_cp(
        &mods,
        "[1]音乐/MusicA",
        "Music A",
        "Test.MusicA",
        None,
        &json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Entries": {
                    "SongA": {
                        "ID": "SongA",
                        "Category": "Music",
                        "FilePaths": ["{{AbsoluteFilePath: assets/song.ogg}}"]
                    }
                }
            }]
        }),
    )?;

    // 应用音乐加速并校验 Priority 保持 "Late"
    let applied = e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    assert_eq!(applied.action, "applied");
    let gen_dir = mods.join(boot_opt::BUILTIN_MUSIC_STREAM_DIR);
    let gen_content: Value =
        serde_json::from_str(&fs::read_to_string(gen_dir.join("content.json"))?)?;
    assert_eq!(
        gen_content["Changes"][0]["Priority"].as_str(),
        Some("Late"),
        "Priority 必须保持第一阶段实测验证的 Late"
    );

    // 2) S8：玩家绕过管家手动把生成目录删成只剩空目录（缓存尚未刷新）
    fs::remove_file(gen_dir.join("manifest.json"))?;
    fs::remove_file(gen_dir.join("content.json"))?;
    assert!(gen_dir.is_dir());

    // 预览核对磁盘后自动发现缺失、清掉空目录并重扫 -> 返回 not_applied 而非 outdated 或报错
    let p_after_empty = e.preview_boot_optimizations()?;
    assert_eq!(p_after_empty.items[0].status, "not_applied");
    assert!(!gen_dir.exists(), "仅剩空目录时应自动清理");

    // 再次应用 -> 成功；再手动整目录删除后直接点撤销 -> 核对磁盘失效缓存后返回 noop 不报错
    e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    fs::remove_dir_all(&gen_dir)?;
    let rev_missing = e.revert_boot_optimization(RevertBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        mode: Some("trash".into()),
        dry_run: false,
    })?;
    assert_eq!(rev_missing.action, "noop");

    // 3) S8 多副本优先启用：同时存在停用副本和启用副本时，preview 识别为启用态而非 disabled
    e.apply_boot_optimization(ApplyBootOptimizationRequest {
        optimization_id: "music_stream_vorbis".into(),
        dry_run: false,
    })?;
    let disabled_dup = mods.join(".[1]旧副本/音乐包副本");
    file(
        disabled_dup.join("manifest.json"),
        json!({
            "Name": "[管家] 音乐边播边读",
            "Author": "SDV Mod Manager",
            "Version": "1.0.0",
            "UniqueID": boot_opt::BUILTIN_MUSIC_STREAM_UID,
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    e.invalidate_library();
    let multi_preview = e.preview_boot_optimizations()?;
    assert_eq!(
        multi_preview.items[0].status, "applied",
        "存在停用与启用多个副本时应优先选用启用中的副本"
    );

    // 4) 小问题 #6：600 秒超时到达时 BootLiveTracker 标记 timed_out 且返回 true，驱动 profiles 推 timeout 事件
    let mut tracker = boot_perf::BootLiveTracker::new();
    assert!(!tracker.tick_timers(599_000));
    assert!(tracker.tick_timers(600_000));
    assert!(tracker.timed_out && !tracker.reached_title_ready);

    // 5) 小问题 #8：历史启动记录经 refresh_advisory_actions，当 SinZ EnableImageCache=true 时隐藏停用按钮；改为 false 后恢复
    write_code(
        &mods,
        "[1]性能/Stardropium",
        "Stardropium",
        "spacechase0.Stardropium",
        Some("52803"),
    )?;
    write_code(
        &mods,
        "[1]性能/SinZ",
        "SinZational Speedy Solutions",
        "SinZ.SpeedySolutions",
        Some("37301"),
    )?;
    file(
        mods.join("[1]性能/SinZ/config.json"),
        r#"{ "EnableImageCache": true }"#,
    )?;
    e.invalidate_library();

    let mut sinz = e
        .lib()?
        .suites
        .iter()
        .find(|s| s.suite_key == "nexus:37301")
        .unwrap()
        .clone();
    assert!(boot_perf::is_sinz_image_cache_explicitly_enabled(
        &mods, &sinz
    ));
    sinz.components[0].parent_disabled = true;
    assert!(!boot_perf::is_sinz_image_cache_explicitly_enabled(
        &mods, &sinz
    ));

    // 写入一条历史 boot_runs 记录，里面预先存着一条带 suggested_action 的冲突建议
    let stored = boot_perf::StoredBootRun {
        summary: BootRunSummary {
            run_id: "boot_hist_sinz".into(),
            launched_at: now(),
            status: "completed".into(),
            timing_source: "live_watch".into(),
            ..Default::default()
        },
        breakdown: BootTimingBreakdown {
            timing_source: "live_watch".into(),
            precision_ms: 500,
            reached_title_ready: true,
            advisories: vec![BootHealthAdvisory {
                advisory_id: "stardropium_sinz_cache_conflict".into(),
                severity: "recommend".into(),
                title_zh: "冲突".into(),
                detail_zh: "旧历史记录里的冲突".into(),
                estimated_saving_zh: None,
                action_kind: "toggle_mods".into(),
                action_target: Some("nexus:37301".into()),
                related_suite_keys: vec!["nexus:37301".into(), "nexus:52803".into()],
                suggested_action: Some(BootAdvisorySuggestedAction {
                    kind: "toggle_mods".into(),
                    target_type: "suite".into(),
                    suite_key: "nexus:37301".into(),
                    display_name: "SinZational Speedy Solutions".into(),
                    enable: false,
                    currently_enabled: true,
                    consequence_zh: "旧按钮".into(),
                }),
            }],
            ..Default::default()
        },
        suite_snapshot: vec![],
    };
    e.db.put("boot_runs", "boot_hist_sinz", &stored)?;

    // EnableImageCache=true 时：历史详情里不得给出停用 SinZ 按钮
    let detail_cached = e.get_boot_run_detail(BootRunDetailRequest {
        run_id: Some("boot_hist_sinz".into()),
        ..Default::default()
    })?;
    let adv_cached = detail_cached
        .breakdown
        .advisories
        .iter()
        .find(|a| a.advisory_id == "stardropium_sinz_cache_conflict")
        .unwrap();
    assert!(
        adv_cached.suggested_action.is_none(),
        "EnableImageCache=true 时历史记录里的 SinZ 停用按钮必须隐藏"
    );
    assert_ne!(adv_cached.action_kind, "toggle_mods");

    // 改为 EnableImageCache=false 后：实时刷新应重新给出停用 SinZ 按钮
    file(
        mods.join("[1]性能/SinZ/config.json"),
        r#"{ "EnableImageCache": false }"#,
    )?;
    let detail_uncached = e.get_boot_run_detail(BootRunDetailRequest {
        run_id: Some("boot_hist_sinz".into()),
        ..Default::default()
    })?;
    let adv_uncached = detail_uncached
        .breakdown
        .advisories
        .iter()
        .find(|a| a.advisory_id == "stardropium_sinz_cache_conflict")
        .unwrap();
    assert!(adv_uncached.suggested_action.is_some());
    assert_eq!(adv_uncached.action_kind, "toggle_mods");

    Ok(())
}

#[test]
fn m1_nested_builtin_rejects_parent_disabled_without_moving_files() -> Result {
    for (prefix, version) in [("", "1.2.0"), (".", "1.0.0")] {
        let (_tmp, mut e) = sandbox()?;
        let dir = e.mods().join(format!(
            ".旧目录/{prefix}{}",
            npc_look::BUILTIN_MOD_DIR_NAME
        ));
        file(dir.join("manifest.json"),json!({"Name":"NpcLook","Author":"Test","Version":version,"UniqueID":npc_look::BUILTIN_MOD_UID,"EntryDll":"SdvModManager.NpcLook.dll"}).to_string())?;
        file(dir.join("config.json"), "{}")?;
        let err = e.install_npc_look_mod().unwrap_err();
        assert_eq!(err.error, "INVALID_INPUT");
        assert!(err.message.contains(".旧目录") && err.message.contains("Mods 根目录"));
        assert!(dir.join("config.json").is_file());
        assert!(!e.mods().join(npc_look::BUILTIN_MOD_DIR_NAME).exists());
    }
    Ok(())
}

#[test]
fn m2_recovery_preserves_external_conflicts_and_missing_paths() -> Result {
    assert!(!recovery::is_inplace_dot_toggle(
        Path::new(".foo"),
        Path::new("..foo")
    ));
    for scenario in ["recreated", "missing", "unproduced", "ordinary"] {
        let (_tmp, e) = sandbox()?;
        let temp = e.mods().join(".sdv-mm-conflict");
        fs::create_dir(&temp)?;
        let a = e.mods().join("Foo");
        let b = e.mods().join(if scenario == "ordinary" {
            "Bar"
        } else {
            ".Foo"
        });
        let hop = temp.join("hop");
        let moves = if scenario == "unproduced" {
            vec![(a.clone(), hop.clone()), (hop.clone(), b.clone())]
        } else {
            vec![(a.clone(), b.clone())]
        };
        let job = e.journal(&moves, &temp, &[])?;
        if scenario != "missing" {
            file(a.join("origin"), "a")?;
            file(b.join("external"), "b")?;
        }
        e.recover_installs()?;
        let pending = e.db.get::<JobRecord>("jobs", &job.job_id)?.unwrap();
        assert!(pending.details_json.is_some() && pending.summary.contains("待恢复"));
        assert!(temp.exists() && !hop.exists());
        if scenario != "missing" {
            assert_eq!(fs::read(a.join("origin"))?, b"a");
            assert_eq!(fs::read(b.join("external"))?, b"b");
        }
    }
    Ok(())
}

#[test]
fn m5_same_session_real_files_only_saved_farm_inherits_tractor() -> Result {
    let (tmp, mut e) = sandbox()?;
    let saves = tmp.path().join("Saves");
    write_code(
        e.mods(),
        "Tractor",
        "Tractor Mod",
        "Pathoschild.TractorMod",
        Some("1401"),
    )?;
    e.invalidate_library();
    let ctx = e.capture_launch_save_guard_context();
    assert!(!ctx.enabled_csharp_fallbacks.is_empty());
    let loaded = [
        "Wrong_1".to_owned(),
        "Touch_2".to_owned(),
        "Saved_3".to_owned(),
    ];
    let old = std::time::SystemTime::now() - Duration::from_secs(30);
    for name in &loaded {
        let info = saves.join(name).join("SaveGameInfo");
        file(&info, "<day>1</day>")?;
        fs::File::options()
            .write(true)
            .open(info)?
            .set_modified(old)?;
    }
    let pre = crash::snapshot_save_info_mtimes(&saves);
    file(saves.join("Touch_2/SaveGameInfo"), "<day>1</day>")?;
    file(saves.join("Saved_3/SaveGameInfo"), "<day>2</day>")?;
    let modified = crash::detect_modified_saves(Some(&saves), &loaded, Some(&pre));
    assert_eq!(modified, HashSet::from(["Saved_3".to_owned()]));
    save_guard::record_exit_save_history(&e.root, &loaded, &modified, Some(&ctx));
    for name in loaded {
        let history =
            e.db.get::<Value>("save_guard_history", &name)?
                .unwrap_or_default();
        assert_eq!(
            history["csharp_fallback_mods"]["nexus:1401"].is_object(),
            name == "Saved_3"
        );
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn s3_atomic_permanent_readonly_exhausts_retries() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path().join("readonly.json");
    file(&p, "original")?;
    let original = fs::metadata(&p)?.permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&p, readonly)?;
    let start = Instant::now();
    let result = visual::atomic(&p, b"replacement");
    fs::set_permissions(&p, original)?;
    let err = result.unwrap_err();
    assert_eq!(err.error, "IO_ERROR");
    assert!(err.message.contains("os error 5"), "{err}");
    assert!(start.elapsed() >= Duration::from_millis(590));
    assert_eq!(fs::read(&p)?, b"original");
    Ok(())
}
