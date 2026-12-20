use super::*;
use std::process::{Command, Stdio};

fn reopen(root: &Path) -> AppResult<Engine> {
    reopen_with_probe(root, || false)
}

// 在执行启动恢复之前注入状态，避免并行启动测试的同名 SMAPI 替身影响当前夹具。
fn reopen_with_probe(root: &Path, game_running: fn() -> bool) -> AppResult<Engine> {
    let mut cfg = config::Config::new(DetectedPaths {
        mods_dir: Some(txt(root.join("Mods"))),
        saves_dir: Some(txt(root.join("Saves"))),
        game_dir: Some(txt(root)),
        ..Default::default()
    });
    cfg.public.downloads_dir = txt(root.join("Downloads"));
    let data = if root.join("other-volume").is_file() {
        let other = PathBuf::from(fs::read_to_string(root.join("other-volume"))?);
        assert_eq!(fs::read_to_string(other.join("fixture-only"))?, txt(root));
        other.join("data")
    } else {
        root.join("isolated/data")
    };
    Engine::open_with_exe(data, cfg, root.join("logs"), None, game_running)
}

#[test]
fn crash_child() -> Result {
    let Ok(action) = std::env::var("SDV_AUDIT_CRASH_ACTION") else {
        return Ok(());
    };
    let root = std::env::current_dir()?;
    assert!(root.starts_with(std::env::temp_dir()) && root.join("fixture-only").is_file());
    let mut e = reopen(&root)?;
    match action.as_str() {
        "toggle" => {
            e.toggle_mods(toggle())?;
        }
        "cross" | "real-cross" => {
            e.uninstall_suites(UninstallRequest {
                suite_keys: vec!["uid:A".into()],
                ..Default::default()
            })?;
        }
        "save" => {
            let backup = e.list_save_backups(Default::default())?.pop().unwrap();
            e.restore_save_backup(SaveBackupIdPayload {
                backup_id: backup.backup_id,
            })?;
        }
        "purge" => {
            e.purge_trash(TrashIdPayload {
                trash_id: e.list_trash()?[0].trash_id.clone(),
            })?;
        }
        "rollback" => {
            e.execute(
                &[(e.mods().join("分类/A"), e.mods().join("分类/.A"))],
                || Err::<(), _>(invalid()),
            )?;
        }
        _ => panic!("未知的测试场景"),
    }
    panic!("未在预期阶段中断")
}

fn kill_at(root: &Path, action: &str, stage: &str) -> Result {
    let marker = root.join("checkpoint");
    file(root.join("fixture-only"), b"isolated")?;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.current_dir(root)
        .args([
            "--exact",
            "tests::move_journal_tests::crash_child",
            "--nocapture",
        ])
        .env("SDV_AUDIT_CRASH_ACTION", action)
        .env("SDV_AUDIT_CRASH_MARKER", &marker)
        .env("SDV_AUDIT_CRASH_STAGE", stage)
        .stdout(Stdio::null());
    if action == "cross" {
        cmd.env("SDV_AUDIT_CROSS_VOLUME", "1");
    }
    let mut child = cmd.spawn()?;
    let start = Instant::now();
    while !marker.is_file() {
        assert!(
            child.try_wait()?.is_none(),
            "{action}/{stage} 子进程过早退出"
        );
        if start.elapsed().as_secs() > 12 {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{action}/{stage} 等待超时");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    child.kill()?;
    child.wait()?;
    Ok(())
}

#[test]
fn journal_process_kill_at_directory_and_commit_boundaries() -> Result {
    for (action, stages) in [
        (
            "toggle",
            "intent-0 renamed-0 renamed-1 before-commit committed",
        ),
        ("rollback", "reversed"),
        (
            "cross",
            "copying copy-file copied renamed-0 renamed-1 before-commit committed",
        ),
        (
            "save",
            "prepared extract-file staged renamed-0 intent-1 renamed-1 before-commit committed",
        ),
        ("purge", "renamed-0 before-commit committed"),
    ] {
        for stage in stages.split_whitespace() {
            let (tmp, mut e) = setup()?;
            let root = tmp.path();
            if action == "cross" {
                file(e.mods().join("分类/A/another.dat"), "second")?;
            }
            let main = root.join("Saves/Farm_1/Farm_1");
            if action == "save" {
                file(root.join("Saves/Farm_1/SaveGameInfo"), "<Farmer/>")?;
                file(&main, "from-zip")?;
                e.backup_save(BackupSaveRequest {
                    save_folder: "Farm_1".into(),
                    label: None,
                })?;
                file(&main, "original")?;
            }
            if action == "purge" {
                e.uninstall_suites(UninstallRequest {
                    suite_keys: vec!["uid:A".into()],
                    ..Default::default()
                })?;
            }
            drop(e);
            kill_at(root, action, stage)?;
            if action == "toggle" && stage == "before-commit" {
                let busy = reopen_with_probe(root, || true)?;
                assert!(busy.mods().join("分类/.A").is_dir());
                assert_eq!(busy.db.all::<Value>("move_journal")?.len(), 1);
                assert!(busy
                    .list_jobs()?
                    .iter()
                    .any(|j| j.summary.contains("正在运行")));
            }
            let committed = stage == "committed";
            for _ in 0..2 {
                let e = reopen(root)?;
                assert!(
                    e.db.all::<Value>("move_journal")?.is_empty(),
                    "{action}/{stage} {:?}",
                    e.list_jobs()?
                );
                assert!(e.db.all::<Value>("move_steps")?.is_empty());
                match action {
                    "save" => assert_eq!(
                        fs::read_to_string(&main)?,
                        if committed { "from-zip" } else { "original" }
                    ),
                    "toggle" | "rollback" => {
                        for name in ["A", "B", "C"] {
                            assert_eq!(
                                e.mods()
                                    .join(format!("分类/{name}/manifest.json"))
                                    .is_file(),
                                !committed
                            );
                            assert_eq!(
                                e.mods()
                                    .join(format!("分类/.{name}/manifest.json"))
                                    .is_file(),
                                committed
                            );
                        }
                        assert_eq!(e.list_jobs()?.iter().any(|j| j.can_rollback), committed);
                    }
                    "cross" | "purge" => {
                        let in_trash = if action == "purge" {
                            !committed
                        } else {
                            committed
                        };
                        assert_eq!(e.list_trash()?.len(), usize::from(in_trash));
                        if in_trash {
                            let tid = &e.list_trash()?[0].trash_id;
                            assert!(e
                                .root
                                .join("trash")
                                .join(tid)
                                .join("分类/A/manifest.json")
                                .is_file());
                        }
                        assert_eq!(
                            e.mods().join("分类/A/manifest.json").is_file(),
                            action == "cross" && !committed
                        );
                        if action == "cross" && !committed {
                            assert_eq!(fs::read(e.mods().join("分类/A/another.dat"))?, b"second");
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(())
}

#[test]
fn journal_conflict_preserves_both_save_directories_and_reports_paths() -> Result {
    let (tmp, e) = sandbox()?;
    let root = tmp.path();
    let save = root.join("Saves").join("Farm_1");
    file(save.join("SaveGameInfo"), "<Farmer/>")?;
    file(save.join("Farm_1"), "saved")?;
    e.backup_save(BackupSaveRequest {
        save_folder: "Farm_1".into(),
        label: None,
    })?;
    file(save.join("Farm_1"), "original")?;
    drop(e);
    kill_at(root, "save", "renamed-0")?;
    file(save.join("Farm_1"), "external")?;
    let old = fs::read_dir(root.join("Saves"))?
        .flatten()
        .map(|e| e.path().join("old"))
        .find(|p| p.is_dir())
        .unwrap();
    for _ in 0..2 {
        let mut e = reopen(root)?;
        assert_eq!(fs::read(save.join("Farm_1"))?, b"external");
        assert!(e
            .launch_game(Default::default())
            .unwrap_err()
            .message
            .contains("待恢复"));
        assert!(e
            .launch_for_save(LaunchForSaveRequest {
                save_folder: "Farm_1".into(),
                ..Default::default()
            })
            .unwrap_err()
            .message
            .contains("待恢复"));
        assert_eq!(fs::read(old.join("Farm_1"))?, b"original");
        let retry = e
            .restore_save_backup(SaveBackupIdPayload {
                backup_id: e.list_save_backups(Default::default())?[0]
                    .backup_id
                    .clone(),
            })
            .unwrap_err();
        assert!(retry.message.contains("待恢复"));
        assert_eq!(fs::read(save.join("Farm_1"))?, b"external");
        assert!(e
            .list_jobs()?
            .iter()
            .any(|j| j.summary.contains(&txt(&save)) && j.summary.contains(&txt(&old))));
    }
    Ok(())
}

#[test]
fn journal_real_second_volume_when_available() -> Result {
    let Some(base) = std::env::var_os("SDV_AUDIT_SECOND_TEMP") else {
        return Ok(());
    };
    let other = tempfile::Builder::new()
        .prefix("sdv-audit-")
        .tempdir_in(base)?;
    let (tmp, first) = setup()?;
    drop(first);
    let root = tmp.path();
    file(other.path().join("fixture-only"), txt(root))?;
    file(root.join("other-volume"), txt(other.path()))?;
    kill_at(root, "real-cross", "renamed-1")?;
    let mut engine = reopen(root)?;
    assert!(engine.list_trash()?.is_empty());
    let original = engine.mods().join("分类/A/manifest.json");
    let bytes = fs::read(&original)?;
    assert!(engine
        .list_jobs()?
        .iter()
        .any(|j| j.summary.contains("暂存目录")));
    engine.uninstall_suites(UninstallRequest {
        suite_keys: vec!["uid:A".into()],
        ..Default::default()
    })?;
    let trash_id = engine.list_trash()?[0].trash_id.clone();
    assert!(!original.exists());
    engine.restore_trash(TrashIdPayload { trash_id })?;
    assert_eq!(fs::read(original)?, bytes);
    drop(engine);
    other.close()?;
    Ok(())
}
