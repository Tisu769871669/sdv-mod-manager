use super::*;

#[test]
fn audit_unindexed_backups_are_read_only_and_respect_recovery_references() -> Result {
    let (_tmp, e) = sandbox()?;
    let dir = e.save_path("Farm_1")?;
    file(dir.join("SaveGameInfo"), "<Farmer/>")?;
    file(dir.join("Farm_1"), "day1")?;
    let request = BackupSaveRequest {
        save_folder: "Farm_1".into(),
        label: None,
    };
    let indexed = e.backup_save(request.clone())?;
    e.db.0.execute_batch("CREATE TRIGGER fail_registration BEFORE INSERT ON save_backups BEGIN SELECT RAISE(ABORT, '模拟登记失败'); END;")?;
    assert!(e.backup_save(request).is_err());
    let pending = id();
    let protected = e.root.join("backups").join(&pending).join("0.zip");
    file(&protected, b"pending")?;
    e.db.put(
        "jobs",
        "interrupted",
        &JobRecord {
            job_id: "interrupted".into(),
            details_json: Some(json!({"backups":[format!("backups/{pending}/0.zip")]}).to_string()),
            ..Default::default()
        },
    )?;
    file(e.root.join("backups/configs/manual.bak"), b"manual")?;
    let inventory = || -> AppResult<Vec<JobRecord>> {
        Ok(e.list_jobs()?
            .into_iter()
            .filter(|j| j.job_id.starts_with("unindexed-"))
            .collect())
    };
    let rows = inventory()?;
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].can_rollback);
    let details: Value = serde_json::from_str(rows[0].details_json.as_ref().unwrap())?;
    let rel = details["relative_path"].as_str().unwrap();
    assert!(rel.starts_with("save_backups/") && !rel.contains(&indexed.backup_id));
    let unindexed = e.root.join(rel);
    let bytes = fs::read(&unindexed)?;
    assert_eq!(details["size_bytes"], bytes.len());
    assert_eq!(inventory()?.len(), 1);
    assert_eq!(fs::read(&unindexed)?, bytes);
    assert_eq!(fs::read(&protected)?, b"pending");
    assert_eq!(e.db.all::<JobRecord>("jobs")?.len(), 1);
    Ok(())
}

#[test]
fn audit_changed_mod_backup_does_not_replace_live_install() -> Result {
    let (tmp, mut e) = setup()?;
    let zip = package(&tmp, &[("A/i18n/zh.json", r#"{"k":"new"}"#)])?;
    let item = e.stage(&zip, None, None)?;
    let report = apply(&mut e, &item)?;
    let u: ops::Undo = e.db.need("undo", &report.job_id)?;
    let backup = u.install[0].1.as_ref().unwrap();
    let original = fs::read(backup)?;
    let empty = tmp.path().join("empty");
    fs::create_dir(&empty)?;
    fs::remove_file(backup)?;
    staging::zip_tree(&empty, backup)?;
    let req = JobIdPayload {
        job_id: report.job_id,
    };
    assert_eq!(
        e.rollback_job(req.clone()).unwrap_err().error,
        "ARCHIVE_ERROR"
    );
    let live = e.mods().join("分类/A/i18n/zh.json");
    assert_eq!(jsonc::read(&live)?["k"], "new");
    file(backup, original)?;
    e.rollback_job(req)?;
    assert!(!live.exists());
    Ok(())
}

#[cfg(windows)]
#[test]
fn audit_multi_file_undo_retries_after_second_file_is_locked() -> Result {
    use std::os::windows::fs::OpenOptionsExt;
    let (_tmp, mut e) = setup()?;
    let first = e.mods().join("分类/A/i18n/zh-CN.json");
    let second = e.mods().join("分类/A/i18n/zh.json");
    file(&second, r#"{"text":"old"}"#)?;
    let rows = ["i18n/zh-CN.json", "i18n/zh.json"].map(|f| UpdateI18nEntryRequest {
        unique_id: "A".into(),
        file: f.into(),
        key: "text".into(),
        value: "new".into(),
    });
    let job_id = e.write_entries(rows.into(), true)?;
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&second)?;
    let req = JobIdPayload { job_id };
    let err = e.rollback_job(req.clone()).unwrap_err();
    assert!(err.message.contains("zh.json"));
    for path in [&first, &second] {
        assert_eq!(jsonc::read(path)?["text"], "new");
    }
    drop(held);
    e.rollback_job(req)?;
    assert!(!first.exists());
    assert_eq!(jsonc::read(&second)?["text"], "old");
    Ok(())
}

#[test]
fn audit_failed_wording_record_does_not_leave_orphan_undo() -> Result {
    let (_tmp, mut e) = setup()?;
    let path = e.mods().join("分类/A/i18n/zh.json");
    file(&path, r#"{"text":"old"}"#)?;
    e.db.0.execute_batch("CREATE TRIGGER fail_record BEFORE INSERT ON jobs BEGIN SELECT RAISE(ABORT, '模拟写入失败'); END;")?;
    let row = UpdateI18nEntryRequest {
        unique_id: "A".into(),
        file: "zh.json".into(),
        key: "text".into(),
        value: "new".into(),
    };
    assert!(e.write_entries(vec![row], true).is_err());
    assert_eq!(jsonc::read(&path)?["text"], "old");
    assert!(e.db.all::<ops::Undo>("undo")?.is_empty());
    Ok(())
}

#[test]
fn audit_config_restore_archives_manual_changes_and_preserves_unrelated_files() -> Result {
    let (_tmp, mut e) = setup()?;
    let path = e.mods().join("分类/A/config.json");
    let config = e.root.join("backups/configs");
    let history = config.join("A.history");
    let note = history.join("000-player.bak");
    file(&note, "player")?;
    file(config.join("A.json.bak"), "[]")?;
    file(&path, r#"{"n":0}"#)?;
    let request = UniqueIdPayload {
        unique_id: "A".into(),
    };
    assert!(e.restore_mod_config_backup(request.clone()).is_err());
    assert_eq!(jsonc::read(&path)?["n"], 0);
    file(config.join("A.json.bak"), r#"{"n":9}"#)?;
    for n in 1..=6 {
        file(&path, json!({"n":n}).to_string())?;
        e.restore_mod_config_backup(request.clone())?;
    }
    assert_eq!(jsonc::read(&path)?["n"], 9);
    assert_eq!(fs::read(&note)?, b"player");
    let files = staging::files(&history)?;
    assert_eq!(files.len(), 5);
    assert!(files
        .iter()
        .any(|f| fs::read_to_string(f).unwrap() == r#"{"n":6}"#));
    Ok(())
}

#[test]
fn full_update_normalizes_uppercase_zh_before_merging() -> Result {
    let (t, mut e) = setup()?;
    let a = e.mods().join("分类/A");
    file(a.join("i18n/zh.json"), r#"{"j":"世界"}"#)?;
    let zip = package(
        &t,
        &[
            ("A/manifest.json", r#"{"UniqueID":"A","Version":"2"}"#),
            ("A/content.json", "{}"),
            ("A/I18N/ZH.JSON", r#"{"k":"你好"}"#),
        ],
    )?;
    let i = e.stage(&zip, None, None)?;
    apply(&mut e, &i)?;
    let paths: Vec<_> = staging::files(&a)?
        .iter()
        .map(|p| txt(p.strip_prefix(&a).unwrap()).replace('\\', "/"))
        .collect();
    assert!(paths.iter().any(|p| p == "i18n/zh.json"));
    assert_eq!(
        jsonc::read(a.join("i18n/zh.json"))?,
        json!({"j":"世界","k":"你好"})
    );
    Ok(())
}

#[test]
fn manual_import_reports_first_error_only_when_all_paths_fail() -> Result {
    let (t, mut e) = setup()?;
    let bad = t.path().join("bad.zip");
    file(&bad, "invalid")?;
    let good = package(&t, &[("A/i18n/zh.json", "{}")])?;
    let request = |second: &Path| StagePathsRequest {
        paths: vec![txt(&bad), txt(second)],
        default_category: None,
    };
    let first = e.stage(&bad, None, None).unwrap_err();
    let err = e
        .stage_archive_paths(request(&t.path().join("missing.zip")))
        .unwrap_err();
    assert_eq!((err.error, err.message), (first.error, first.message));
    let partial = e.stage_archive_paths(request(&good))?;
    assert_eq!(partial.len(), 1);
    assert_eq!(partial[0].source_path, txt(good));
    Ok(())
}

#[test]
fn uppercase_nested_dictionaries_merge_into_lowercase_files() -> Result {
    let (t, mut e) = setup()?;
    let dir = e.mods().join("分类/A/i18n");
    file(dir.join("default.json"), r#"{"k":"Hello","j":"World"}"#)?;
    file(dir.join("zh.json"), r#"{"j":"世界"}"#)?;
    let zip = package(
        &t,
        &[
            ("汉化/Pack/A/I18N/ZH.JSON", r#"{"k":"你好"}"#),
            ("汉化/Pack/A/I18N/ZH-CN.JSON", r#"{"k":"您好"}"#),
        ],
    )?;
    let i = e.stage(&zip, None, None)?;
    assert_eq!(i.matched_suite_key.as_deref(), Some("uid:A"));
    apply(&mut e, &i)?;
    let mut names = fs::read_dir(&dir)?
        .map(|entry| entry.map(|f| txt(f.file_name())))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.sort();
    assert_eq!(names, ["default.json", "zh-cn.json", "zh.json"]);
    assert_eq!(
        jsonc::read(dir.join("zh.json"))?,
        json!({"j":"世界","k":"你好"})
    );
    Ok(())
}

#[test]
fn startup_removes_only_prefixed_download_files() -> Result {
    let (t, e) = sandbox()?;
    let dirs = [e.root.join("staging"), t.path().join("Downloads")];
    for dir in &dirs {
        file(dir.join(".sdv-dl-stale"), "part")?;
        file(dir.join(".tmp123"), "keep")?;
        file(dir.join("farm.zip"), "keep")?;
        file(dir.join(".sdv-dl-dir/.sdv-dl-nested"), "keep")?;
    }
    file(e.root.join(".sdv-dl-other"), "keep")?;
    let _reopened = Engine::open(e.root.clone(), e.cfg.clone(), e.logs.clone())?;
    for dir in &dirs {
        assert!(!dir.join(".sdv-dl-stale").exists());
        for name in [".tmp123", "farm.zip", ".sdv-dl-dir/.sdv-dl-nested"] {
            assert_eq!(fs::read(dir.join(name))?, b"keep");
        }
    }
    assert_eq!(fs::read(e.root.join(".sdv-dl-other"))?, b"keep");
    Ok(())
}

#[test]
fn startup_drops_residue_only_after_directory_disappears() -> Result {
    let (_t, e) = sandbox()?;
    let dir = e.mods().join(".sdv-mm-unused");
    fs::create_dir(&dir)?;
    e.recover_installs()?;
    let key = "residue-.sdv-mm-unused";
    assert!(e.db.get::<JobRecord>("jobs", key)?.is_some());
    fs::remove_dir(dir)?;
    let reopened = Engine::open(e.root.clone(), e.cfg.clone(), e.logs.clone())?;
    assert!(reopened.db.get::<JobRecord>("jobs", key)?.is_none());
    Ok(())
}

#[test]
fn stalled_download_times_out_and_removes_prefixed_partial_file() -> Result {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let t = tempfile::tempdir()?;
    block(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/slow.zip", listener.local_addr()?);
        let idle = Duration::from_millis(350);
        let client = github_client::download_client(idle)?;
        let root = t.path().to_owned();
        let download =
            tokio::spawn(async move { github_client::download(&client, &url, &root).await });
        let (mut socket, _) = listener.accept().await?;
        let mut header = vec![];
        while !header.ends_with(b"\r\n\r\n") {
            header.push(socket.read_u8().await?);
        }
        let start = Instant::now();
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\npartial")
            .await?;
        let active = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Some(entry) = fs::read_dir(t.path()).unwrap().next() {
                    break txt(entry.unwrap().file_name());
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        let error = tokio::time::timeout(Duration::from_secs(3), download)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err();
        assert_eq!(error.error, "NETWORK_ERROR");
        assert!(start.elapsed() >= idle);
        assert_eq!(fs::read_dir(t.path())?.count(), 0);
        assert!(active.starts_with(".sdv-dl-"));
        Ok(())
    })
}

mod safety {
    use super::*;

    const CP: &str = r#"{"Name":"A","UniqueID":"A","Version":"1.0","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}}"#;

    fn content_pack(
        t: &tempfile::TempDir,
        e: &mut Engine,
        version: &str,
    ) -> AppResult<StagingItem> {
        let a = e.mods().join("分类/A");
        file(a.join("manifest.json"), CP)?;
        file(a.join("content.json"), r#"{"Changes":[]}"#)?;
        file(a.join("assets/a.png"), "png")?;
        file(a.join("i18n/default.json"), r#"{"k":"Hello"}"#)?;
        let zip = package(
            t,
            &[
                ("A/manifest.json", &CP.replace("1.0", version)),
                (
                    "A/content.json",
                    r#"{"Changes":[{"Entries":{"x":"中文"}}]}"#,
                ),
            ],
        )?;
        e.stage(&zip, None, None)
    }

    #[test]
    fn direct_content_overlay_keeps_assets_and_rolls_back() -> Result {
        let (t, mut e) = setup()?;
        let i = content_pack(&t, &mut e, "1.0")?;
        let contents = |dir: &Path| -> AppResult<_> {
            staging::files(dir)?
                .into_iter()
                .map(|p| Ok((p.clone(), fs::read(p)?)))
                .collect::<AppResult<Vec<_>>>()
        };
        let before = contents(e.mods())?;
        let report = apply(&mut e, &i)?;
        let a = e.mods().join("分类/A");
        assert_eq!(fs::read(a.join("assets/a.png"))?, b"png");
        assert_eq!(i.role, "overlay_translation");
        assert_eq!(
            jsonc::read(a.join("content.json"))?["Changes"][0]["Entries"]["x"],
            "中文"
        );
        assert_eq!(jsonc::read(a.join("i18n/default.json"))?["k"], "Hello");
        undo(&mut e, Some(report.job_id))?;
        assert_eq!(contents(e.mods())?, before);
        Ok(())
    }

    #[test]
    fn only_newer_full_updates_may_remove_top_level_entries() -> Result {
        let (t, mut e) = setup()?;
        let upgrade = content_pack(&t, &mut e, "2.0")?;
        assert_eq!(upgrade.role, "base_update");
        let job = apply(&mut e, &upgrade)?;
        assert!(!e.mods().join("分类/A/assets").exists());
        undo(&mut e, Some(job.job_id))?;
        let i = content_pack(&t, &mut e, "1.0")?;
        let forced = e.update_staging_item(UpdateStagingRequest {
            stage_id: i.stage_id,
            role: Some("base_update".into()),
            ..Default::default()
        })?;
        assert_eq!(
            apply(&mut e, &forced).unwrap_err().error,
            "CONTENT_LOSS_GUARD"
        );
        Ok(())
    }

    fn changed_id(
        t: &tempfile::TempDir,
        e: &mut Engine,
        folder: &str,
        name: &str,
    ) -> AppResult<StagingItem> {
        let m = json!({"Name":name,"UniqueID":"A.CN","Version":"1.0","EntryDll":"A.dll"});
        let zip = package(
            t,
            &[
                (&format!("{folder}/manifest.json"), &m.to_string()),
                (&format!("{folder}/i18n/zh.json"), r#"{"k":"你好"}"#),
            ],
        )?;
        e.stage(&zip, None, None)
    }
    #[test]
    fn renamed_uid_without_dll_targets_unique_folder_or_name() -> Result {
        for (folder, name) in [("A", "Translation"), ("Translation", "A")] {
            let (t, mut e) = setup()?;
            let a = e.mods().join("分类/A");
            file(
                a.join("manifest.json"),
                r#"{"Name":"A","UniqueID":"A","Version":"1.0","EntryDll":"A.dll"}"#,
            )?;
            file(a.join("A.dll"), "code")?;
            let i = changed_id(&t, &mut e, folder, name)?;
            assert_eq!(i.role, "overlay_translation");
            let r = apply(&mut e, &i)?;
            assert_eq!(r.results[0].target_dirs, ["分类/A"]);
            assert_eq!(fs::read(a.join("A.dll"))?, b"code");
            assert_eq!(jsonc::read(a.join("manifest.json"))?["UniqueID"], "A");
            assert_eq!(jsonc::read(a.join("i18n/zh.json"))?["k"], "你好");
        }
        Ok(())
    }
    #[test]
    fn unresolved_missing_dll_requires_review_even_after_role_override() -> Result {
        let (t, mut e) = setup()?;
        for (folder, name) in [("Unknown", "Translation"), ("A", "B")] {
            let i = changed_id(&t, &mut e, folder, name)?;
            assert_eq!(i.status, "needs_review");
            assert!(i.conflict_note.as_deref().unwrap().contains("EntryDll"));
            let forced = e.update_staging_item(UpdateStagingRequest {
                stage_id: i.stage_id,
                role: Some("new_mod".into()),
                ..Default::default()
            })?;
            assert_eq!(
                apply(&mut e, &forced).unwrap_err().error,
                "CONTENT_LOSS_GUARD"
            );
        }
        Ok(())
    }

    fn reopen(e: Engine) -> AppResult<Engine> {
        let args = (e.root.clone(), e.cfg.clone(), e.logs.clone());
        drop(e);
        Engine::open(args.0, args.1, args.2)
    }
    #[test]
    fn failed_recovery_is_retryable_with_contract_status() -> Result {
        for legacy in [true, false] {
            let (_t, e) = setup()?;
            let dst = e.mods().join("分类/A");
            let temp = e.mods().join(".sdv-mm-retry");
            fs::create_dir(&temp)?;
            let mut j = e.journal(&[(dst.clone(), temp.join("old0"))], &temp, &[])?;
            if legacy {
                j.status = "pending".into();
                let mut legacy_plan: Value =
                    serde_json::from_str(j.details_json.as_deref().unwrap())?;
                legacy_plan
                    .as_object_mut()
                    .unwrap()
                    .remove("recovery_required");
                j.details_json = Some(legacy_plan.to_string());
                e.db.put("jobs", &j.job_id, &j)?;
            } else {
                assert_eq!(j.status, "failed");
            }
            fs::rename(&dst, temp.join("old0"))?;
            file(
                dst.join("manifest.json"),
                r#"{"UniqueID":"A","Version":"9"}"#,
            )?;
            let e = reopen(e)?;
            let failed = e.db.need::<JobRecord>("jobs", &j.job_id)?;
            assert_eq!(failed.status, "failed");
            assert!(failed.summary.starts_with("待恢复："));
            assert!(temp.join("old0/manifest.json").is_file());
            fs::rename(&dst, e.mods().join("rebuilt"))?;
            let e = reopen(e)?;
            assert_eq!(jsonc::read(dst.join("manifest.json"))?["Version"], "1.0");
            let e = reopen(e)?;
            assert!(!e
                .db
                .need::<JobRecord>("jobs", &j.job_id)?
                .summary
                .starts_with("待恢复："));
        }
        Ok(())
    }
    #[test]
    fn recovered_install_archives_config_created_after_crash() -> Result {
        let (_t, e) = setup()?;
        let dst = e.mods().join("分类/A");
        let tmp = e.mods().join(".sdv-mm-both");
        file(
            tmp.join("new0/manifest.json"),
            r#"{"UniqueID":"A","Version":"2"}"#,
        )?;
        let moves = [
            (dst.clone(), tmp.join("old0")),
            (tmp.join("new0"), dst.clone()),
        ];
        let j = e.journal(&moves, &tmp, &[])?;
        for (a, b) in &moves {
            fs::rename(a, b)?;
        }
        file(dst.join("config.json"), "generated")?;
        let e = reopen(e)?;
        assert_eq!(
            fs::read(
                e.root
                    .join(format!("backups/recovered-{}/new0/config.json", j.job_id))
            )?,
            b"generated"
        );
        assert_eq!(jsonc::read(dst.join("manifest.json"))?["Version"], "1.0");
        Ok(())
    }
}

fn apply(e: &mut Engine, i: &StagingItem) -> AppResult<InstallJobReport> {
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![i.stage_id.clone()],
        ..Default::default()
    })
}
fn package(t: &tempfile::TempDir, entries: &[(&str, &str)]) -> AppResult<PathBuf> {
    let name = id();
    let dir = t.path().join(&name);
    for (path, data) in entries {
        file(dir.join(path), data)?;
    }
    let zip = t.path().join(format!("{name}.zip"));
    staging::zip_tree(&dir, &zip)?;
    Ok(zip)
}
fn code_translation(t: &tempfile::TempDir, e: &mut Engine) -> AppResult<StagingItem> {
    let a = e.mods().join("分类/A");
    let m = r#"{"UniqueID":"A","Version":"1.0","EntryDll":"A.dll"}"#;
    file(a.join("manifest.json"), m)?;
    file(a.join("A.dll"), "code")?;
    file(a.join("assets/x.png"), "image")?;
    file(a.join("i18n/default.json"), r#"{"k":"Hello"}"#)?;
    let zip = package(
        t,
        &[
            ("A/manifest.json", m),
            ("A/i18n/zh.json", r#"{"k":"你好"}"#),
        ],
    )?;
    e.stage(&zip, None, None)
}

#[test]
fn base_update_guard_rejects_missing_entry_dll() -> Result {
    let (t, mut e) = setup()?;
    let i = code_translation(&t, &mut e)?;
    let forced = e.update_staging_item(UpdateStagingRequest {
        stage_id: i.stage_id,
        role: Some("base_update".into()),
        ..Default::default()
    })?;
    let before = mods_snapshot(e.mods())?;
    assert_eq!(
        apply(&mut e, &forced).unwrap_err().error,
        "CONTENT_LOSS_GUARD"
    );
    assert_eq!(mods_snapshot(e.mods())?, before);
    assert_eq!(fs::read(e.mods().join("分类/A/A.dll"))?, b"code");
    Ok(())
}

#[test]
fn installed_staging_item_stays_installed_after_update() -> Result {
    let (t, mut e) = setup()?;
    let zip = package(&t, &[("A/i18n/zh.json", "{}")])?;
    let i = e.stage(&zip, None, None)?;
    apply(&mut e, &i)?;
    let done = e.update_staging_item(UpdateStagingRequest {
        stage_id: i.stage_id,
        target_category: Some("other".into()),
        ..Default::default()
    })?;
    assert_eq!(done.status, "installed");
    assert!(apply(&mut e, &done).is_err());
    Ok(())
}

#[test]
fn translation_pack_with_base_manifest_never_replaces_dll() -> Result {
    let (t, mut e) = setup()?;
    let i = code_translation(&t, &mut e)?;
    assert_eq!(i.role, "overlay_translation");
    apply(&mut e, &i)?;
    let a = e.mods().join("分类/A");
    assert_eq!(fs::read(a.join("A.dll"))?, b"code");
    assert_eq!(fs::read(a.join("assets/x.png"))?, b"image");
    assert_eq!(jsonc::read(a.join("i18n/default.json"))?["k"], "Hello");
    assert_eq!(jsonc::read(a.join("i18n/zh.json"))?["k"], "你好");
    Ok(())
}
const OPTIONAL: &str = r#"{"Name":"可选_地点名中文","UniqueID":"Opt","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}}"#;
#[test]
fn mixed_pack_installs_both_optional_manifest_and_root_zh() -> Result {
    let (t, mut e) = setup()?;
    let p = package(
        &t,
        &[("A/i18n/zh.json", "{}"), ("可选/manifest.json", OPTIONAL)],
    )?;
    let i = e.stage(&p, Some("分类".into()), Some("uid:A".into()))?;
    assert_eq!(i.role, "mixed_bundle");
    let r = apply(&mut e, &i)?;
    for (d, name) in [("分类/A", "i18n/zh.json"), ("分类/可选", "manifest.json")] {
        assert!(r.results[0].target_dirs.contains(&d.to_string()));
        assert!(e.mods().join(d).join(name).is_file());
    }
    Ok(())
}
#[test]
fn multi_mod_zh_collection_splits_sub_targets_even_with_single_hint() -> Result {
    let (t, mut e) = setup()?;
    let entries = [
        ("A/i18n/zh.json", r#"{"a":"甲"}"#),
        ("B/i18n/zh.json", r#"{"b":"乙"}"#),
        ("C/i18n/zh.json", r#"{"c":"丙"}"#),
        ("Cauldron Chinese/manifest.json", OPTIONAL),
    ];
    let i = e.stage(
        &package(&t, &entries)?,
        Some("分类".into()),
        Some("uid:A".into()),
    )?;
    assert_eq!(i.status, "ready");
    assert!(i.matched_suite_key.is_none());
    assert_eq!(i.sub_targets.len(), 4);
    // 三个覆盖汉化照常勾选；只写了 ContentPackFor 的独立汉化没法确认本体，默认不勾、拦下自动安装
    for st in &i.sub_targets {
        if st.kind == "standalone_mod" {
            assert_eq!(st.match_status, "new_standalone");
            assert!(!st.selected);
        } else {
            assert!(st.match_status == "matched" && st.selected, "{}", st.sub_id);
        }
    }
    assert!(update_flow::auto_install_block_reason(&i).is_some());
    apply(&mut e, &i)?;
    for (path, _) in &entries[..3] {
        assert!(e.mods().join("分类").join(path).is_file())
    }
    assert!(!e
        .mods()
        .join("分类/Cauldron Chinese/manifest.json")
        .exists());
    Ok(())
}
#[test]
fn collection_skipping_an_ambiguous_sub_target_unblocks_the_rest() -> Result {
    let (t, mut e) = sandbox()?;
    add(&e, "B", "")?;
    // 两个分类下都有名为 A 的文件夹：合集里的 A 汉化没法自动确定装到哪个
    for (cat, uid) in [("分类", "A1"), ("其他", "A2")] {
        file(
            e.mods().join(format!("{cat}/A/manifest.json")),
            json!({"Name":"A","UniqueID":uid,"Version":"1.0"}).to_string(),
        )?;
    }
    let p = package(
        &t,
        &[
            ("A/i18n/zh.json", r#"{"a":"甲"}"#),
            ("B/i18n/zh.json", r#"{"b":"乙"}"#),
            ("Optional/manifest.json", OPTIONAL),
        ],
    )?;
    let i = e.stage(&p, Some("分类".into()), None)?;
    let a = i.sub_targets.iter().find(|st| st.label == "A").unwrap();
    assert_eq!(a.match_status, "ambiguous");
    assert_eq!(i.status, "needs_review");
    assert!(apply(&mut e, &i).is_err());
    let i = e.update_staging_item(UpdateStagingRequest {
        stage_id: i.stage_id.clone(),
        sub_target_selections: Some(HashMap::from([(a.sub_id.clone(), false)])),
        ..Default::default()
    })?;
    let a = i.sub_targets.iter().find(|st| st.label == "A").unwrap();
    assert_eq!(a.match_status, "skipped_by_user");
    assert_eq!(i.status, "ready");
    // 不装的子项不能再被直接勾选，只能先手动指定目标
    assert!(e
        .update_staging_item(UpdateStagingRequest {
            stage_id: i.stage_id.clone(),
            sub_target_selections: Some(HashMap::from([(a.sub_id.clone(), true)])),
            ..Default::default()
        })
        .is_err());
    apply(&mut e, &i)?;
    assert!(e.mods().join("分类/B/i18n/zh.json").is_file());
    assert!(!e.mods().join("分类/A/i18n/zh.json").exists());
    assert!(!e.mods().join("其他/A/i18n/zh.json").exists());
    Ok(())
}
#[test]
fn collection_with_missing_component_skips_uninstalled_without_falling_back() -> Result {
    let (t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    let p = package(
        &t,
        &[
            ("A/i18n/zh.json", r#"{"a":"甲"}"#),
            ("Absent/i18n/zh.json", r#"{"absent":"不应写入A"}"#),
            ("Optional/manifest.json", OPTIONAL),
        ],
    )?;
    let i = e.stage(&p, Some("分类".into()), None)?;
    assert_eq!(i.status, "ready");
    let absent = i
        .sub_targets
        .iter()
        .find(|st| st.label == "Absent")
        .expect("应包含未安装子项");
    assert_eq!(absent.match_status, "skipped_not_installed");
    assert!(!absent.selected);
    apply(&mut e, &i)?;
    let zh_a = jsonc::read(e.mods().join("分类/A/i18n/zh.json"))?;
    assert_eq!(zh_a["a"], "甲");
    assert!(zh_a.get("absent").is_none());
    Ok(())
}
#[test]
fn keep_new_combines_all_translation_shards() -> Result {
    let (t, mut e) = setup()?;
    let dest = e.mods().join("分类/A/i18n/zh.json");
    file(&dest, r#"{"old":"旧"}"#)?;
    let p = package(
        &t,
        &[
            ("A/i18n/zh/a.json", r#"{"a":"甲"}"#),
            ("A/i18n/zh/b.json", r#"{"b":"乙"}"#),
        ],
    )?;
    let i = e.stage(&p, None, None)?;
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![i.stage_id],
        i18n_strategy: "keep_new".into(),
        ..Default::default()
    })?;
    assert_eq!(jsonc::read(dest)?, json!({"a":"甲","b":"乙"}));
    Ok(())
}
#[test]
fn full_update_normalizes_root_zh_and_keeps_english() -> Result {
    let (t, mut e) = setup()?;
    let a = e.mods().join("分类/A");
    file(a.join("i18n/default.json"), r#"{"k":"Hello"}"#)?;
    let zip = package(
        &t,
        &[
            ("A/manifest.json", r#"{"UniqueID":"A","Version":"2"}"#),
            ("A/content.json", "{}"),
            ("A/zh.json", r#"{"j":"在根目录"}"#),
            ("A/i18n/default.json", r#"{"k":"你好"}"#),
        ],
    )?;
    let i = e.stage(&zip, None, None)?;
    assert_eq!(i.role, "base_update");
    apply(&mut e, &i)?;
    assert_eq!(jsonc::read(a.join("i18n/default.json"))?["k"], "Hello");
    assert_eq!(
        jsonc::read(a.join("i18n/zh.json"))?,
        json!({"j":"在根目录","k":"你好"})
    );
    assert!(!a.join("zh.json").exists());
    Ok(())
}
#[test]
fn chinese_default_json_installs_as_zh_without_touching_english() -> Result {
    let (t, mut e) = setup()?;
    let a = e.mods().join("分类/A/i18n");
    file(a.join("default.json"), r#"{"k":"Hello"}"#)?;
    let i = e.stage(
        &package(&t, &[("A/i18n/default.json", r#"{"k":"你好"}"#)])?,
        None,
        None,
    )?;
    assert_eq!(i.role, "overlay_translation");
    apply(&mut e, &i)?;
    assert_eq!(jsonc::read(a.join("default.json"))?["k"], "Hello");
    assert_eq!(jsonc::read(a.join("zh.json"))?["k"], "你好");
    Ok(())
}
#[test]
fn bare_root_zh_json_targets_component_i18n() -> Result {
    let (t, mut e) = setup()?;
    for entries in [
        vec![("zh.json", "{}")],
        vec![
            ("A/zh.json", "{}"),
            ("A/manifest.json", r#"{"UniqueID":"A"}"#),
        ],
    ] {
        let i = e.stage(&package(&t, &entries)?, None, Some("uid:A".into()))?;
        assert_eq!(i.status, "ready");
        apply(&mut e, &i)?;
        assert!(e.mods().join("分类/A/i18n/zh.json").is_file());
        assert!(!e.mods().join("分类/A/zh.json").exists());
    }
    Ok(())
}
#[test]
fn bare_zh_json_picks_component_by_key_overlap() -> Result {
    let (t, mut e) = sandbox()?;
    for uid in ["A", "B"] {
        file(
            e.mods().join(uid).join("manifest.json"),
            json!({"UniqueID":uid,"UpdateKeys":["Nexus:1"]}).to_string(),
        )?;
        file(
            e.mods().join(uid).join("i18n/default.json"),
            json!({uid:"Hello","common":"x"}).to_string(),
        )?;
    }
    let key = e.lib()?.suites[0].suite_key.clone();
    let i = e.stage(
        &package(&t, &[("zh.json", r#"{"common":"相同"}"#)])?,
        None,
        Some(key.clone()),
    )?;
    assert_eq!(i.status, "needs_review");
    let i = e.stage(
        &package(&t, &[("zh.json", r#"{"B":"你好"}"#)])?,
        None,
        Some(key),
    )?;
    apply(&mut e, &i)?;
    assert!(e.mods().join("B/i18n/zh.json").is_file());
    assert!(!e.mods().join("A/i18n/zh.json").exists());
    Ok(())
}
#[test]
fn zh_dictionary_name_matrix() {
    for name in [
        "zh.json",
        "zh-CN.json",
        "zh_Hant.json",
        "A/i18n/zh/dialogue.json",
    ] {
        assert!(staging::zh_dictionary(name))
    }
    for name in [
        "zh_patch_config.json",
        "zh2.json",
        "zh.txt",
        "foo/zh/config.json",
    ] {
        assert!(!staging::zh_dictionary(name))
    }
}

#[test]
fn auto_github_skips_deferred_suites() -> Result {
    let (_t, mut e) = setup()?;
    for k in ["A", "B"] {
        e.db.put(
            "remote",
            k,
            &json!({"version":"9","asset":format!("https://github.com/test/releases/{k}.zip")}),
        )?;
    }
    let s = e.set_suite_defer(DeferSuiteRequest {
        suite_key: "uid:A".into(),
        deferred: true,
    })?;
    assert!(!s.auto_downloadable);
    let selected = e.github_targets(&AutoGithubDownloadRequest::default())?;
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].0, "uid:B");
    let r = e.download_auto_github(AutoGithubDownloadRequest {
        suite_keys: Some(vec!["uid:A".into()]),
        auto_stage: true,
    })?;
    assert_eq!(r.failed, 1);
    assert!(r.errors[0].contains("暂缓"));
    Ok(())
}
#[test]
fn premium_batch_dedups_mod_file_pairs() -> Result {
    let (t, mut e) = setup()?;
    let items = [("A", 111), ("B", 111), ("C", 112)]
        .into_iter()
        .map(|(k, f)| NexusDownloadTarget {
            suite_key: k.into(),
            nexus_mod_id: "28436".into(),
            file_id: f,
            ..Default::default()
        })
        .collect();
    let targets = github_client::premium_targets(items);
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].suite_key, "A");
    let zip = package(&t, &[("A/i18n/zh.json", "{}")])?;
    let i = e.stage_nxm_download("28436", 111, &zip)?;
    assert_eq!(
        e.stage_nxm_download("28436", 111, &zip)?.stage_id,
        i.stage_id
    );
    e.cfg.public.nexus_account_mode = "premium".into();
    let r = e.download_nexus_premium(NexusPremiumDownloadRequest {
        items: vec![targets[0].clone()],
    })?;
    assert_eq!(r.staged_items[0].stage_id, i.stage_id);
    Ok(())
}
#[test]
fn remove_staging_deletes_downloaded_source() -> Result {
    let (t, mut e) = setup()?;
    let zip = package(&t, &[("A/i18n/zh.json", "{}")])?;
    let local = e.root.join("staging/x.zip");
    fs::copy(&zip, &local)?;
    for p in [&local, &zip] {
        let i = e.stage(p, None, None)?;
        assert_eq!(i.stage_id, e.stage(p, None, None)?.stage_id);
        e.remove_staging_item(StageIdPayload {
            stage_id: i.stage_id,
        })?;
    }
    assert!(zip.exists() && !local.exists());
    Ok(())
}
#[test]
fn staging_db_failure_leaves_no_extracted_directory() -> Result {
    let (t, mut e) = setup()?;
    let zip = package(&t, &[("A/i18n/zh.json", "{}")])?;
    e.db.0.execute_batch("CREATE TRIGGER fail_stage BEFORE INSERT ON staging_sources BEGIN SELECT RAISE(ABORT,'test'); END")?;
    assert!(e.stage(&zip, None, None).is_err());
    assert!(e.list_staging()?.items.is_empty());
    assert_eq!(fs::read_dir(e.root.join("staging"))?.count(), 0);
    assert!(zip.is_file());
    Ok(())
}
#[test]
fn download_survives_slow_body_over_total_timeout() -> Result {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (t, _e) = sandbox()?;
    let bytes = fs::read(package(&t, &[("A/manifest.json", "{}")])?)?;
    let expected = bytes.clone();
    block(async {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/file", server.local_addr()?);
        let send = tokio::spawn(async move {
            let (mut socket, _) = server.accept().await.unwrap();
            let mut header = Vec::new();
            while !header.ends_with(b"\r\n\r\n") {
                header.push(socket.read_u8().await.unwrap());
            }
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Disposition: attachment; filename=\"farm.zip\"\r\nContent-Length: {}\r\n\r\n",bytes.len()).as_bytes()).await.unwrap();
            for chunk in bytes.chunks(bytes.len().div_ceil(6)) {
                tokio::time::sleep(Duration::from_millis(90)).await;
                socket.write_all(chunk).await.unwrap();
            }
        });
        let idle = Duration::from_millis(350);
        let start = Instant::now();
        let path =
            github_client::download(&github_client::download_client(idle)?, &url, t.path()).await?;
        send.await.unwrap();
        assert!(start.elapsed() > idle);
        assert!(txt(&path).ends_with("-farm.zip"));
        assert_eq!(fs::read(path)?, expected);
        Ok(())
    })
}

#[test]
fn version_compare_matrix() {
    for (a, b, newer) in [
        ("1.5.5b", "1.5.4", true),
        ("1.5.4", "1.5.4b", false),
        ("1.2.3+5", "1.2.2", true),
        ("1.2.3+5", "1.2.3", false),
        ("1.2.3", "1.2.3+5", false),
        ("1.0.0-beta.10", "1.0.0-beta.9", true),
        ("1.0.0", "1.0.0-rc.1", true),
        (" 1.2 ", "1.2.0", false),
        ("1.2.0", " 1.2 ", false),
        ("v2", "1.9.9", true),
        ("2.0 hotfix", "1.9.9", true),
    ] {
        assert_eq!(deps::newer(a, b), newer, "{a} > {b}")
    }
}
#[test]
fn base_file_must_be_newer_than_installed() -> Result {
    let files = [
        json!({"fileId":10,"version":"2.0","category":"MAIN"}),
        json!({"fileId":12,"version":"1.0","category":"MAIN"}),
        json!({"fileId":14,"version":"3.0","category":"OPTIONAL"}),
    ];
    assert_eq!(
        nexus_client::newest_file(&files, Some("1.5")).unwrap()["fileId"],
        10
    );
    assert!(nexus_client::newest_file(&files, Some("2.0")).is_none());
    let (_t, mut e) = sandbox()?;
    sample_suite(&e)?;
    e.db.put(
        "remote",
        "Example.SVE",
        &json!({"version":"3","file":12,"file_version":"1.0","files_checked":true}),
    )?;
    assert!(!e.suite("nexus:3753")?.has_base_update);
    assert_eq!(e.get_update_queue()?.total, 0);
    Ok(())
}
#[test]
fn suite_primary_prefers_code_component_over_short_named_pack() -> Result {
    let (_t, mut e) = sandbox()?;
    file(
        e.mods().join("分类/BL/manifest.json"),
        r#"{"Name":"Bus Locations","UniqueID":"BL","EntryDll":"BL.dll","Version":"2.0","UpdateKeys":["Nexus:1"]}"#,
    )?;
    let child = e.mods().join("分类/BL/Desert/manifest.json");
    for v in ["1.0", "3.0"] {
        file(&child,json!({"Name":"Desert","UniqueID":"BL.D","ContentPackFor":{"UniqueID":"BL"},"Version":v,"UpdateKeys":["Nexus:1"]}).to_string())?;
        e.db.put(
            "remote",
            "BL",
            &json!({"version":if v=="1.0" {"2.0"} else {"2.5"}}),
        )?;
        e.invalidate_library();
        let s = e.suite("nexus:1")?;
        assert_eq!(s.primary_unique_id, "BL");
        assert_eq!(s.installed_version, "2.0");
        assert!(!s.has_base_update);
    }
    Ok(())
}
#[test]
fn pairing_without_installed_version_not_flagged_when_fully_translated() -> Result {
    let (_t, mut e) = setup()?;
    let dir = e.mods().join("分类/A/i18n");
    file(dir.join("default.json"), r#"{"k":"x"}"#)?;
    file(dir.join("zh.json"), r#"{"k":"中"}"#)?;
    let mut pair = e.save_pairing(SavePairingRequest {
        suite_key: "uid:A".into(),
        source_type: "manual".into(),
        ..Default::default()
    })?;
    pair.latest_version = Some("2".into());
    e.upsert(pair.clone())?;
    e.invalidate_library();
    assert_ne!(
        e.suite("uid:A")?.dual_track_status,
        "translation_only_update"
    );
    assert_eq!(e.get_update_queue()?.total, 0);
    e.import_pairings(ImportPairingsRequest {
        json_content: json!([pair]).to_string(),
    })?;
    assert_eq!(
        e.list_pairings()?[0].installed_version.as_deref(),
        Some("2")
    );
    file(dir.join("zh.json"), "{}")?;
    e.invalidate_library();
    assert_eq!(
        e.suite("uid:A")?.dual_track_status,
        "translation_only_update"
    );
    Ok(())
}

#[test]
fn overlay_pairing_uses_matching_nexus_file_not_manifest_version() -> Result {
    for (file_id, expected) in [(456, Some("2.1")), (457, None)] {
        let (t, mut e) = sandbox()?;
        sample_suite(&e)?;
        let mut pair = TranslationPairing {
            suite_key: "nexus:3753".into(),
            source_type: "nexus".into(),
            source_id: "10342".into(),
            ..Default::default()
        };
        nexus_client::fill(
            &mut pair,
            &json!({"version":"9","file":{"fileId":file_id,"version":"2.1"}}),
        );
        e.upsert(pair)?;
        let p = package(
            &t,
            &[
                (
                    "SVE/manifest.json",
                    r#"{"UniqueID":"Example.SVE","Version":"8"}"#,
                ),
                ("SVE/i18n/zh.json", r#"{"k":"中文"}"#),
            ],
        )?;
        let intents = e.bundle_intents(bundle_request())?;
        let i = e.stage_bundle_file(&p, &intents[1])?;
        assert_eq!(i.role, "overlay_translation");
        apply(&mut e, &i)?;
        assert_eq!(e.list_pairings()?[0].installed_version.as_deref(), expected);
    }
    Ok(())
}
#[test]
fn scan_downloads_skips_bad_archive_and_continues() -> Result {
    let (t, mut e) = setup()?;
    let dir = t.path().join("downloads");
    let bad = dir.join("a_bad.zip");
    let good = dir.join("b_good.zip");
    file(&bad, "broken")?;
    fs::copy(package(&t, &[("A/i18n/zh.json", "{}")])?, &good)?;
    let p = ScanFolderRequest {
        folder: Some(txt(&dir)),
        days: 7,
    };
    let items = e.scan_downloads_folder(p.clone())?;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].filename, "b_good.zip");
    let count = e.events.lock().unwrap().len();
    assert!(e.scan_downloads_folder(p)?.is_empty());
    assert_eq!(count, e.events.lock().unwrap().len());
    let dragged = e.stage_archive_paths(StagePathsRequest {
        paths: vec![txt(bad), txt(good)],
        ..Default::default()
    })?;
    assert_eq!(dragged.len(), 1);
    Ok(())
}
#[test]
fn remove_staging_tolerates_missing_dir() -> Result {
    let (t, mut e) = setup()?;
    let i = e.stage(&package(&t, &[("A/i18n/zh.json", "{}")])?, None, None)?;
    fs::remove_dir_all(e.stage_dir(&i.stage_id)?.parent().unwrap())?;
    e.remove_staging_item(StageIdPayload {
        stage_id: i.stage_id,
    })?;
    assert!(e.list_staging()?.items.is_empty());
    Ok(())
}
fn trash_a(e: &mut Engine) -> AppResult<String> {
    e.uninstall_suites(UninstallRequest {
        suite_keys: vec!["uid:A".into()],
        ..Default::default()
    })?;
    Ok(e.list_trash()?[0].trash_id.clone())
}
#[test]
fn purge_trash_tolerates_missing_dir() -> Result {
    let (_t, mut e) = setup()?;
    let trash_id = trash_a(&mut e)?;
    fs::remove_dir_all(e.root.join("trash").join(&trash_id))?;
    e.purge_trash(TrashIdPayload { trash_id })?;
    assert!(e.list_trash()?.is_empty());
    Ok(())
}
#[test]
fn launch_backup_ignores_unrelated_broken_save_dir() -> Result {
    let (t, e) = sandbox()?;
    file(t.path().join("Saves/Bad/SaveGameInfo"), [255, 254, 255])?;
    file(
        t.path().join("Saves/Good/SaveGameInfo"),
        "<Save><farmName>Farm</farmName></Save>",
    )?;
    assert_eq!(e.list_saves()?.len(), 1);
    for (name, farm) in [("Good", "Farm"), ("Bad", "Bad")] {
        let b = e.backup_save(BackupSaveRequest {
            save_folder: name.into(),
            label: None,
        })?;
        assert_eq!(b.farm_name, farm);
        assert!(Path::new(&b.archive_path).is_file());
    }
    Ok(())
}
#[test]
fn discover_batch_continues_after_single_failure() -> Result {
    let (_t, mut e) = setup()?;
    let mut n = 0;
    let r = e.discover_batch_with(
        BatchDiscoverRequest {
            limit: 3,
            ..Default::default()
        },
        |_, _| {
            n += 1;
            if n == 2 {
                Err(invalid())
            } else {
                Ok(DiscoverPairingsResponse {
                    candidates: vec![Default::default()],
                    ..Default::default()
                })
            }
        },
    )?;
    assert_eq!((r.processed, r.discovered), (3, 2));
    assert_eq!(r.items[1].candidates_count, 0);
    assert_eq!(r.items[2].candidates_count, 1);
    assert!(e
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|(k, d)| k == "discover_progress" && d.is_some()));
    Ok(())
}
#[test]
fn scan_succeeds_when_remote_check_fails() -> Result {
    let (_t, mut e) = setup()?;
    let local = std::net::TcpListener::bind("127.0.0.1:0")?;
    let proxy = reqwest::Proxy::all(format!("http://{}", local.local_addr()?))?;
    let reject = std::thread::spawn(move || {
        drop(local.accept().unwrap());
    });
    e.http = nexus_client::Client::new(
        reqwest::Client::builder()
            .proxy(proxy)
            .timeout(std::time::Duration::from_secs(2))
            .build()?,
        &e.root,
    );
    e.db.put("meta", "checked", &"old")?;
    e.db.put("remote", "A", &json!({"version":"2"}))?;
    e.scan_mods(ScanRequest {
        check_remote: true,
        ..Default::default()
    })?;
    reject.join().unwrap();
    assert_eq!(e.lib()?.suites.len(), 3);
    assert_eq!(e.remote("A")?.version.as_deref(), Some("2"));
    assert_eq!(e.db.need::<String>("meta", "checked")?, "old");
    assert!(
        e.events
            .lock()
            .unwrap()
            .iter()
            .any(|(k, d)| k == "scan_progress"
                && d.as_ref().is_some_and(|v| v.get("error").is_some()))
    );
    Ok(())
}

#[test]
fn audit_recovery_waits_for_game_exit_without_consuming_journal() -> Result {
    let (_t, mut e) = setup()?;
    let dst = e.mods().join("分类/A");
    let tmp = e.mods().join(".sdv-mm-game-running");
    fs::create_dir(&tmp)?;
    let old = tmp.join("old0");
    let job = e.journal(&[(dst.clone(), old.clone())], &tmp, &[])?;
    fs::rename(&dst, &old)?;
    e.game_running = || true;
    e.recover_installs()?;
    let pending: JobRecord = e.db.need("jobs", &job.job_id)?;
    assert!(pending.summary.contains("正在运行"));
    assert!(pending.details_json.is_some() && old.is_dir() && !dst.exists());
    e.game_running = || false;
    e.recover_installs()?;
    assert!(dst.join("manifest.json").is_file() && !tmp.exists());
    assert!(e
        .db
        .need::<JobRecord>("jobs", &job.job_id)?
        .details_json
        .is_none());
    Ok(())
}

#[test]
fn startup_recovers_interrupted_install() -> Result {
    for count in 0..=2 {
        let (_t, e) = setup()?;
        let dst = e.mods().join("分类/A");
        let tmp = e.mods().join(".sdv-mm-x");
        file(
            tmp.join("new0/manifest.json"),
            r#"{"UniqueID":"A","Version":"2"}"#,
        )?;
        let moves = [
            (dst.clone(), tmp.join("old0")),
            (tmp.join("new0"), dst.clone()),
        ];
        let job = e.journal(&moves, &tmp, &[])?;
        for (a, b) in moves.iter().take(count) {
            fs::rename(a, b)?;
        }
        let args = (e.root.clone(), e.cfg.clone(), e.logs.clone());
        drop(e);
        let reopened = Engine::open(args.0, args.1, args.2)?;
        assert_eq!(jsonc::read(dst.join("manifest.json"))?["Version"], "1.0");
        assert_eq!(
            reopened.db.need::<JobRecord>("jobs", &job.job_id)?.status,
            "failed"
        );
        assert!(!tmp.exists());
    }
    Ok(())
}

#[test]
fn jsonc_accepts_utf16_bom_and_bare_keys_for_install() -> Result {
    let (t, mut e) = setup()?;
    let path = t.path().join("utf/A/i18n/zh.json");
    let bytes: Vec<_> = std::iter::once(0xfeff)
        .chain("{k:'你好', 'other':'it\\'s ok',}".encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    file(&path, bytes)?;
    let zip = t.path().join("legacy.zip");
    staging::zip_tree(&t.path().join("utf"), &zip)?;
    let i = e.stage(&zip, None, None)?;
    assert!(apply(&mut e, &i)?.results[0].message.contains("规范化"));
    let v = jsonc::read(e.mods().join("分类/A/i18n/zh.json"))?;
    assert_eq!(v, json!({"k":"你好","other":"it's ok"}));
    Ok(())
}
#[test]
fn settings_tolerate_missing_fields_and_corruption() -> Result {
    let (t, _e) = sandbox()?;
    let path = t.path().join("settings.json");
    file(&path, r#"{"watch_downloads":true}"#)?;
    let cfg = config::Config::load(&path, || panic!("不应重建"))?;
    assert!(cfg.public.watch_downloads && cfg.public.preserve_config_json);
    assert_eq!(cfg.public.default_i18n_strategy, "merge_missing");
    file(&path, "broken")?;
    let cfg = config::Config::load(&path, Default::default)?;
    assert_eq!(cfg.public.nexus_account_mode, "free");
    assert!(fs::read_dir(t.path())?
        .flatten()
        .any(|x| txt(x.file_name()).starts_with("settings.json.bad-")
            && fs::read(x.path()).unwrap() == b"broken"));
    Ok(())
}
#[test]
fn update_settings_trims_tokens() -> Result {
    let (_t, mut e) = sandbox()?;
    let fake = " synthetic \n";
    e.update_settings(UpdateSettingsRequest {
        github_token: Some(fake.into()),
        llm_api_key: Some(fake.into()),
        ..Default::default()
    })?;
    assert!(e.cfg.github_token == fake.trim() && e.cfg.llm_api_key == fake.trim());
    Ok(())
}
#[test]
fn llm_base_url_rejects_plain_http_remote() -> Result {
    let (_t, mut e) = sandbox()?;
    for url in [
        "http://example.invalid",
        "http://localhost.example.invalid",
        "http://10.0.0.1",
    ] {
        assert!(e
            .update_settings(UpdateSettingsRequest {
                llm_base_url: Some(url.into()),
                ..Default::default()
            })
            .is_err())
    }
    for url in [
        "http://127.0.0.1:1245",
        "http://[::1]",
        "http://localhost",
        "https://example.invalid",
    ] {
        config::validate_url(url)?;
    }
    Ok(())
}
#[test]
fn config_backup_keeps_original_after_two_saves() -> Result {
    let (_t, mut e) = setup()?;
    let path = e.mods().join("分类/A/config.json");
    let original = "{ // 字段说明\n \"z\":0, \"a\":true }";
    file(&path, original)?;
    for value in [1, 2] {
        e.save_mod_config(SaveModConfigRequest {
            unique_id: "A".into(),
            entries: Some(HashMap::from([("z".into(), json!(value))])),
            ..Default::default()
        })?;
    }
    assert!(fs::read_to_string(path)?.contains("// 字段说明"));
    assert!(staging::files(&e.root.join("backups/configs"))?
        .iter()
        .any(|p| fs::read_to_string(p).unwrap() == original));
    e.restore_mod_config_backup(UniqueIdPayload {
        unique_id: "A".into(),
    })?;
    assert_eq!(jsonc::read(e.mods().join("分类/A/config.json"))?["z"], 1);
    Ok(())
}
#[test]
fn write_json_preserves_key_order() -> Result {
    let (t, _e) = sandbox()?;
    let path = t.path().join("output.json");
    write_json(&path, &jsonc::parse(br#"{"z":1,"a":2}"#.to_vec())?)?;
    let s = fs::read_to_string(path)?;
    assert!(s.find('z') < s.find('a'));
    Ok(())
}

#[test]
fn offline_nexus_validation_keeps_other_settings() -> Result {
    let (_t, mut e) = sandbox()?;
    let local = std::net::TcpListener::bind("127.0.0.1:0")?;
    let proxy = reqwest::Proxy::all(format!("http://{}", local.local_addr()?))?;
    let reject = std::thread::spawn(move || {
        drop(local.accept().unwrap());
    });
    e.http = nexus_client::Client::new(
        reqwest::Client::builder()
            .proxy(proxy)
            .timeout(std::time::Duration::from_secs(2))
            .build()?,
        &e.root,
    );
    let saved = e.update_settings(UpdateSettingsRequest {
        nexus_api_key: Some(" synthetic ".into()),
        watch_downloads: Some(true),
        ..Default::default()
    })?;
    reject.join().unwrap();
    assert!(saved.watch_downloads && saved.has_nexus_api_key);
    assert_eq!(saved.nexus_account_mode, "free");
    assert!(e.events.lock().unwrap().iter().any(|(_, d)| d
        .as_ref()
        .is_some_and(|v| v["warning"] == "NEXUS_VALIDATION_FAILED")));
    Ok(())
}

#[test]
fn edit_entries_rolls_back_all_even_if_one_restore_fails() -> Result {
    let (t, _e) = sandbox()?;
    let temp = tempfile::tempdir_in(t.path())?;
    let first = t.path().join("first");
    let last = t.path().join("last");
    file(&first, "new")?;
    file(&last, "new")?;
    let good = temp.path().join("good");
    file(&good, "old")?;
    let old = vec![
        (&first, good, true),
        (&last, temp.path().join("missing"), true),
    ];
    let err = i18n_engine::rollback_entries(old, 2, AppError::new("WRITE", "写入失败"), temp);
    assert_eq!(err.error, "WRITE");
    assert_eq!(
        err.details.unwrap()["rollback_errors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(fs::read(first)?, b"old");
    Ok(())
}
#[test]
fn vault_snapshot_failure_leaves_no_dir() -> Result {
    let (_t, mut e) = setup()?;
    e.lib()?;
    e.library
        .as_mut()
        .unwrap()
        .suites
        .last_mut()
        .unwrap()
        .components[0]
        .rel_path = "../invalid".into();
    assert!(e.create_vault_snapshot(Default::default()).is_err());
    assert_eq!(fs::read_dir(e.root.join("vault"))?.count(), 0);
    e.invalidate_library();
    e.db.0.execute_batch("CREATE TRIGGER fail BEFORE INSERT ON vault_snapshots BEGIN SELECT RAISE(ABORT,'test'); END")?;
    assert!(e.create_vault_snapshot(Default::default()).is_err());
    assert_eq!(fs::read_dir(e.root.join("vault"))?.count(), 0);
    Ok(())
}
#[test]
fn trash_restore_after_moving_portable_root() -> Result {
    for legacy in [false, true] {
        let (t, mut e) = setup()?;
        let trash_id = trash_a(&mut e)?;
        let entry = e.list_trash()?[0].clone();
        if legacy {
            let undo: ops::Undo = e.db.need("undo", &entry.job_id)?;
            e.db.0.execute(
                "UPDATE undo SET body=? WHERE id=?",
                [serde_json::to_string(&undo)?, entry.job_id],
            )?;
        }
        let zip = package(&t, &[("B/i18n/zh.json", "{}")])?;
        let item = e.stage(&zip, None, None)?;
        let report = apply(&mut e, &item)?;
        let snapshot = e.create_vault_snapshot(Default::default())?;
        file(t.path().join("Saves/X/SaveGameInfo"), "old")?;
        file(t.path().join("Saves/X/X"), "old-main")?;
        let b = e.backup_save(BackupSaveRequest {
            save_folder: "X".into(),
            label: None,
        })?;
        let (root, cfg, logs) = (e.root.clone(), e.cfg.clone(), e.logs.clone());
        drop(e);
        let moved = t.path().join("moved");
        fs::rename(root, &moved)?;
        let mut e = Engine::open(moved.clone(), cfg, logs)?;
        e.game_running = || false;
        e.restore_trash(TrashIdPayload { trash_id })?;
        assert!(e.mods().join("分类/A/manifest.json").is_file());
        undo(&mut e, Some(report.job_id))?;
        assert!(!e.mods().join("分类/B/i18n/zh.json").exists());
        let v = e
            .list_vault_snapshots()?
            .into_iter()
            .find(|v| v.snapshot_id == snapshot.snapshot_id)
            .unwrap();
        assert!(Path::new(&v.path).starts_with(&moved) && Path::new(&v.path).is_dir());
        file(t.path().join("Saves/X/SaveGameInfo"), "new")?;
        e.restore_save_backup(SaveBackupIdPayload {
            backup_id: b.backup_id,
        })?;
        assert_eq!(fs::read(t.path().join("Saves/X/SaveGameInfo"))?, b"old");
    }
    Ok(())
}

#[test]
fn second_identical_batch_rejected_while_running() -> Result {
    use std::{sync::mpsc, time::Duration};
    let (_t, mut e) = setup()?;
    e.lib()?;
    let state = scheduler::Runtime::shared(e);
    let (entered, wait) = mpsc::channel();
    let (finish, resume) = tokio::sync::oneshot::channel();
    let other = state.clone();
    let first = std::thread::spawn(move || {
        block(dispatch(
            other,
            "download_nexus_premium".into(),
            move |engine| {
                let _reservation = engine.reserve_nexus("28436", 111)?;
                engine.network(async move {
                    entered.send(()).unwrap();
                    tokio::time::timeout(Duration::from_secs(5), resume)
                        .await
                        .unwrap()
                        .unwrap();
                });
                engine.db.put("meta", "finished", &true)
            },
        ))
    });
    wait.recv_timeout(Duration::from_secs(5)).unwrap();
    let start = Instant::now();
    let duplicate = block(dispatch(
        state.clone(),
        "download_nexus_premium".into(),
        |_| ok(),
    ))
    .unwrap_err();
    assert_eq!(duplicate.error, "JOB_RUNNING");
    assert!(start.elapsed() < Duration::from_millis(100));
    let start = Instant::now();
    let health = block(dispatch(state.clone(), "get_health".into(), |e| {
        e.get_health()
    }))?;
    assert_eq!(health.status, "ok");
    assert!(start.elapsed() < Duration::from_millis(100));
    block(dispatch(state.clone(), "get_overview".into(), |e| {
        e.get_overview()
    }))?;
    let race = block(dispatch(
        state.clone(),
        "ingest_nxm_url:28436:111".into(),
        |e| {
            let _reservation = e.reserve_nexus("28436", 111)?;
            ok()
        },
    ))
    .unwrap_err();
    assert_eq!(race.error, "JOB_RUNNING");
    block(dispatch(
        state.clone(),
        "ingest_nxm_url:28436:112".into(),
        |e| {
            let _reservation = e.reserve_nexus("28436", 112)?;
            ok()
        },
    ))?;
    finish.send(()).unwrap();
    first.join().unwrap()?;
    assert!(block(dispatch(
        state,
        "download_nexus_premium".into(),
        |e| e.db.need::<bool>("meta", "finished")
    ))?);
    Ok(())
}

#[test]
fn github_download_releases_engine_and_publishes_stage() -> Result {
    use std::{io::BufRead, sync::mpsc, time::Duration};
    let (t, mut e) = setup()?;
    let bytes = fs::read(package(&t, &[("A/i18n/zh.json", "{}")])?)?;
    let server = std::net::TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/farm.zip", server.local_addr()?);
    e.db.put("remote", "A", &json!({"asset":url,"version":"9"}))?;
    e.lib()?;
    let state = scheduler::Runtime::shared(e);
    let (ready, wait) = mpsc::channel();
    let (send, release) = mpsc::channel();
    let server = std::thread::spawn(move || -> Result {
        let (mut stream, _) = server.accept()?;
        let mut reader = std::io::BufReader::new(&stream);
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 || line == "\r\n" {
                break;
            }
        }
        ready.send(()).unwrap();
        release.recv_timeout(Duration::from_secs(5)).unwrap();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )?;
        stream.write_all(&bytes)?;
        Ok(())
    });
    let download = |state| {
        block(dispatch(state, "download_auto_github".into(), |e| {
            e.download_auto_github(AutoGithubDownloadRequest {
                suite_keys: None,
                auto_stage: true,
            })
        }))
    };
    let shared = state.clone();
    let batch = std::thread::spawn(move || download(shared));
    wait.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(download(state.clone()).unwrap_err().error, "JOB_RUNNING");
    assert_eq!(
        block(dispatch(state.clone(), "get_health".into(), |e| e.get_health()))?.status,
        "ok"
    );
    send.send(()).unwrap();
    let report = batch.join().unwrap()?;
    server.join().unwrap()?;
    assert_eq!(report.succeeded, 1);
    let again = download(state.clone())?;
    let stage = block(dispatch(state, "list_staging".into(), |e| e.list_staging()))?;
    assert_eq!(stage.items.len(), 1);
    assert_eq!(again.staged_items[0].stage_id, stage.items[0].stage_id);
    Ok(())
}

// ── V1.3 写盘复审修复轮（B1 / Q3 / Q4 / I1–I5 / M1 / M3–M5 及实机补充）──

fn v13_manifest(e: &Engine, rel: &str, m: Value) -> Result {
    file(e.mods().join(rel).join("manifest.json"), m.to_string())
}

/// B1：旧 default.json 是中文、新包是英文 → 旧中文并入 zh.json，default.json 用新包英文。
/// 扫描阶段仍是直改候选；V1.3.1 起暂存时核实合并会保住中文，自动安装路径不再拦（keep_new 见 v131 测试）
#[test]
fn v13_b1_chinese_default_json_survives_base_update() -> Result {
    let (t, mut e) = sandbox()?;
    v13_manifest(
        &e,
        "分类/A",
        json!({"Name":"A","Author":"Dev","UniqueID":"A","Version":"1.0"}),
    )?;
    file(e.mods().join("分类/A/content.json"), "{}")?;
    file(
        e.mods().join("分类/A/i18n/default.json"),
        r#"{"k1":"酿酒桶","k2":"木桶"}"#,
    )?;
    e.invalidate_library();
    let s = e.suite("uid:A")?;
    assert_eq!(s.localization_mode, "direct_content_cn");
    assert!(s.direct_cn_risk);
    let zip = package(
        &t,
        &[
            (
                "A/manifest.json",
                r#"{"Name":"A","Author":"Dev","UniqueID":"A","Version":"2.0"}"#,
            ),
            ("A/content.json", "{}"),
            (
                "A/i18n/default.json",
                r#"{"k1":"Keg","k2":"Cask","k3":"New"}"#,
            ),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:A".into()))?;
    assert!(!item.direct_cn_warning);
    assert!(update_flow::auto_install_block_reason(&item).is_none());
    // 不勾“允许覆盖”也能装：中文进 zh.json，英文 default.json 用新包
    let r = apply(&mut e, &item)?;
    let i18n = e.mods().join("分类/A/i18n");
    assert_eq!(
        jsonc::read(i18n.join("default.json"))?,
        json!({"k1":"Keg","k2":"Cask","k3":"New"})
    );
    // 新增的 k3 没有中文，SMAPI 会回落到英文 default.json
    assert_eq!(
        jsonc::read(i18n.join("zh.json"))?,
        json!({"k1":"酿酒桶","k2":"木桶"})
    );
    assert!(r.results[0].message.contains("default.json 里的中文已并入"));
    Ok(())
}

/// B1：国人原创模组（新旧 default.json 都是中文）直接用新包，不生成 zh.json，作者新文本不被旧文本盖住
#[test]
fn v13_b1_native_chinese_mod_uses_new_package_text() -> Result {
    let (t, mut e) = sandbox()?;
    v13_manifest(
        &e,
        "分类/L",
        json!({"Name":"洛天依","Author":"奇异兔","UniqueID":"LuoTianYiMod.Qiyitu","Version":"1.0"}),
    )?;
    file(e.mods().join("分类/L/content.json"), "{}")?;
    file(
        e.mods().join("分类/L/i18n/default.json"),
        r#"{"k":"旧文本"}"#,
    )?;
    e.invalidate_library();
    let s = e.suite("uid:LuoTianYiMod.Qiyitu")?;
    assert!(!s.direct_cn_risk, "国人原创按 native 规则不拦");
    let zip = package(
        &t,
        &[
            (
                "L/manifest.json",
                r#"{"Name":"洛天依","Author":"奇异兔","UniqueID":"LuoTianYiMod.Qiyitu","Version":"2.0"}"#,
            ),
            ("L/content.json", "{}"),
            ("L/i18n/default.json", r#"{"k":"作者新文本","k2":"新增"}"#),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:LuoTianYiMod.Qiyitu".into()))?;
    assert!(update_flow::auto_install_block_reason(&item).is_none());
    apply(&mut e, &item)?;
    let i18n = e.mods().join("分类/L/i18n");
    assert_eq!(
        jsonc::read(i18n.join("default.json"))?,
        json!({"k":"作者新文本","k2":"新增"})
    );
    assert!(!i18n.join("zh.json").exists());
    Ok(())
}

/// B1：旧目录同时有 zh.json 和中文 default.json，新包带英文 default.json 和自己的 zh.json → 三方合并
#[test]
fn v13_b1_three_way_merge_with_existing_zh() -> Result {
    let (t, mut e) = sandbox()?;
    v13_manifest(
        &e,
        "分类/F",
        json!({"Name":"F","UniqueID":"F","Version":"1.0"}),
    )?;
    file(e.mods().join("分类/F/content.json"), "{}")?;
    file(
        e.mods().join("分类/F/i18n/default.json"),
        r#"{"k1":"默认一","k2":"默认二"}"#,
    )?;
    file(e.mods().join("分类/F/i18n/zh.json"), r#"{"k1":"本地一"}"#)?;
    e.invalidate_library();
    let zip = package(
        &t,
        &[
            (
                "F/manifest.json",
                r#"{"Name":"F","UniqueID":"F","Version":"2.0"}"#,
            ),
            ("F/content.json", "{}"),
            (
                "F/i18n/default.json",
                r#"{"k1":"One","k2":"Two","k3":"Three"}"#,
            ),
            ("F/i18n/zh.json", r#"{"k1":"新一","k3":"新三"}"#),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:F".into()))?;
    apply(&mut e, &item)?;
    let zh = jsonc::read(e.mods().join("分类/F/i18n/zh.json"))?;
    assert_eq!(zh, json!({"k1":"本地一","k2":"默认二","k3":"新三"}));
    Ok(())
}

/// Q4：default.json 本身是中文时不能当英文参照——本地 zh 与它相同也不算“未翻译”
#[test]
fn v13_q4_chinese_default_is_not_an_english_reference() -> Result {
    let (t, mut e) = sandbox()?;
    v13_manifest(
        &e,
        "分类/W",
        json!({"Name":"W","UniqueID":"W","Version":"1.0"}),
    )?;
    file(
        e.mods().join("分类/W/i18n/default.json"),
        r#"{"k":"四季农场"}"#,
    )?;
    file(e.mods().join("分类/W/i18n/zh.json"), r#"{"k":"四季农场"}"#)?;
    e.invalidate_library();
    let zip = package(&t, &[("W/i18n/zh.json", r#"{"k":"合集新译名"}"#)])?;
    let item = e.stage(&zip, None, Some("uid:W".into()))?;
    let r = apply(&mut e, &item)?;
    assert_eq!(
        jsonc::read(e.mods().join("分类/W/i18n/zh.json"))?["k"],
        "四季农场"
    );
    assert_eq!(r.skipped_wording_diff_count, 1);
    Ok(())
}

/// Q3：有 zh.json 但 content.json 或 assets/Data 子 JSON 里直写了玩家可见中文 → 直改风险；LogName、ConfigSchema、注释不算
#[test]
fn v13_q3_visible_chinese_outside_i18n_is_direct_risk() -> Result {
    let (_t, mut e) = sandbox()?;
    let cases = [
        (
            "Content",
            "content.json",
            r#"{"Changes":[{"Action":"EditData","Entries":{"x":"直写中文"}}]}"#,
            true,
        ),
        (
            "Asset",
            "assets/dialogue.json",
            r#"{"Intro":"你好呀"}"#,
            true,
        ),
        ("Data", "Data/Shops.json", r#"[{"Name":"商店"}]"#, true),
        (
            "LogOnly",
            "content.json",
            r#"{"Changes":[{"LogName":"中文日志名","Action":"Load"}]}"#,
            false,
        ),
        (
            "Schema",
            "content.json",
            r#"{"ConfigSchema":{"A":{"Description":"中文说明"}},"Changes":[]}"#,
            false,
        ),
        (
            "Comment",
            "content.json",
            "{\n// 译者：中文注释\n\"Changes\":[]}",
            false,
        ),
    ];
    for (name, rel, body, _) in &cases {
        v13_manifest(
            &e,
            &format!("分类/{name}"),
            json!({"Name":name,"Author":"Dev","UniqueID":name,"Version":"1.0"}),
        )?;
        file(
            e.mods().join(format!("分类/{name}/i18n/zh.json")),
            r#"{"k":"中文"}"#,
        )?;
        file(e.mods().join(format!("分类/{name}/{rel}")), body)?;
    }
    e.invalidate_library();
    for (name, _, _, risky) in cases {
        assert_eq!(
            e.suite(&format!("uid:{name}"))?.direct_cn_risk,
            risky,
            "{name}"
        );
    }
    Ok(())
}

fn v13_collection_with_local_translation(e: &Engine, local: &str) -> Result {
    v13_manifest(
        e,
        "分类/Base",
        json!({"Name":"Base","UniqueID":"x.Base","Version":"1.0","EntryDll":"Base.dll"}),
    )?;
    file(e.mods().join("分类/Base/Base.dll"), "dll")?;
    v13_manifest(
        e,
        "汉化/BaseZH",
        json!({"Name":"Base ZH","Author":"T","UniqueID":"x.BaseZH","Version":local,
        "ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"},"Dependencies":[{"UniqueID":"x.Base"}]}),
    )?;
    file(
        e.mods().join("汉化/BaseZH/content.json"),
        r#"{"Changes":[{"LogName":"本地精校"}]}"#,
    )?;
    for m in ["M1", "M2"] {
        v13_manifest(
            e,
            &format!("分类/{m}"),
            json!({"Name":m,"UniqueID":format!("x.{m}"),"Version":"1.0"}),
        )?;
        file(
            e.mods().join(format!("分类/{m}/i18n/default.json")),
            r#"{"a":"Apple"}"#,
        )?;
    }
    Ok(())
}
const V13_PACK_ZH: &str = r#"{"Name":"Base ZH","Author":"T","UniqueID":"x.BaseZH","Version":"1.0","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"},"Dependencies":[{"UniqueID":"x.Base"}]}"#;

/// I1：合集里的独立汉化比本地旧 → skipped_older、默认不勾、拦下自动安装，装勾选项也不会降级
#[test]
fn v13_i1_collection_never_downgrades_newer_local_translation() -> Result {
    let (t, mut e) = sandbox()?;
    v13_collection_with_local_translation(&e, "3.0")?;
    let zip = package(
        &t,
        &[
            ("Pack/BaseZH/manifest.json", V13_PACK_ZH),
            (
                "Pack/BaseZH/content.json",
                r#"{"Changes":[{"LogName":"合集旧版"}]}"#,
            ),
            ("Pack/M1/i18n/zh.json", r#"{"a":"苹果"}"#),
            ("Pack/M2/i18n/zh.json", r#"{"a":"苹果"}"#),
        ],
    )?;
    let item = e.stage_source(&zip, None, None, None, "nexus:999:1")?;
    let st = item
        .sub_targets
        .iter()
        .find(|s| s.kind == "standalone_mod")
        .unwrap();
    assert_eq!(st.match_status, "skipped_older");
    assert!(!st.selected);
    assert!(st.note.as_deref().unwrap().contains("你本地的版本更新"));
    assert_eq!(
        update_flow::auto_install_block_reason(&item).unwrap().0,
        "sub_target_conflict"
    );
    apply(&mut e, &item)?;
    let v = scanner::manifest(&e.mods().join("汉化/BaseZH/manifest.json"))?.installed_version;
    assert_eq!(v, "3.0");
    Ok(())
}

/// I2：本地没有、只写 ContentPackFor 的新增独立汉化默认不勾；声明了本体依赖且本体已装的才默认勾选
#[test]
fn v13_i2_new_standalone_translation_needs_player_choice() -> Result {
    let (t, mut e) = sandbox()?;
    for m in ["M1", "M2", "Owned"] {
        v13_manifest(
            &e,
            &format!("分类/{m}"),
            json!({"Name":m,"UniqueID":format!("x.{m}"),"Version":"1.0"}),
        )?;
    }
    let zip = package(
        &t,
        &[
            (
                "Pack/[CP] NotInstalled 汉化/manifest.json",
                r#"{"Name":"NI ZH","UniqueID":"x.NIZH","Version":"1.0","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}}"#,
            ),
            (
                "Pack/[CP] NotInstalled 汉化/content.json",
                r#"{"Changes":[]}"#,
            ),
            (
                "Pack/[CP] Owned 汉化/manifest.json",
                r#"{"Name":"Owned ZH","UniqueID":"x.OwnedZH","Version":"1.0","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"},"Dependencies":[{"UniqueID":"x.Owned"}]}"#,
            ),
            ("Pack/[CP] Owned 汉化/content.json", r#"{"Changes":[]}"#),
            ("Pack/M1/i18n/zh.json", r#"{"a":"苹果"}"#),
            ("Pack/M2/i18n/zh.json", r#"{"a":"苹果"}"#),
        ],
    )?;
    let item = e.stage_source(&zip, None, None, None, "nexus:998:1")?;
    let ni = item
        .sub_targets
        .iter()
        .find(|s| s.label.contains("NotInstalled"))
        .unwrap();
    assert_eq!(ni.match_status, "new_standalone");
    assert!(!ni.selected);
    let owned = item
        .sub_targets
        .iter()
        .find(|s| s.label.contains("Owned"))
        .unwrap();
    assert_eq!(owned.match_status, "matched");
    assert!(owned.selected);
    assert!(update_flow::auto_install_block_reason(&item).is_some());
    let r = apply(&mut e, &item)?;
    assert!(!r.results[0]
        .target_dirs
        .iter()
        .any(|d| d.contains("NotInstalled")));
    assert!(r.results[0]
        .target_dirs
        .iter()
        .any(|d| d.contains("Owned 汉化")));
    Ok(())
}

fn v13_history(e: &Engine, source_key: &str, detected: &str, suite: &str) -> Result {
    e.db.put(
        "staging_items",
        "old",
        &StagingItem {
            stage_id: "old".into(),
            filename: "old.zip".into(),
            role: "overlay_translation".into(),
            matched_suite_key: Some(suite.into()),
            status: "installed".into(),
            source_key: Some(source_key.into()),
            detected_version: Some(detected.into()),
            ..Default::default()
        },
    )
}

/// I3：迁移只在装的正是最新文件时写最新版本；GitHub / 无 latest_file_id 用暂存时的版本；v1 写错的行退回
#[test]
fn v13_i3_pairing_migration_uses_detected_version() -> Result {
    let pairing = |id: i64,
                   suite: &str,
                   st: &str,
                   sid: &str,
                   inst: &str,
                   latest_fid: Option<i64>,
                   inst_fid: Option<i64>| TranslationPairing {
        id,
        suite_key: suite.into(),
        translation_kind: "nexus_overlay".into(),
        source_type: st.into(),
        source_id: sid.into(),
        translation_name: "汉化".into(),
        installed_version: Some(inst.into()),
        latest_version: Some("2.0".into()),
        latest_file_id: latest_fid,
        installed_file_id: inst_fid,
        ..Default::default()
    };
    // GitHub 来源（没有 file_id）
    let (_t, e) = sandbox()?;
    e.db.put(
        "translation_pairings",
        "1",
        &pairing(1, "uid:G", "github", "zh/g", "1.0", None, None),
    )?;
    v13_history(
        &e,
        "github:https://github.com/zh/g/releases/download/v1.0/g.zip",
        "1.0",
        "uid:G",
    )?;
    e.db.del("meta", "migration_pairing_installed_v2")?;
    e.migrate_installed_pairings_once()?;
    assert_eq!(
        e.list_pairings()?[0].installed_version.as_deref(),
        Some("1.0")
    );
    // N 网但 latest_file_id 为空
    let (_t, e) = sandbox()?;
    e.db.put(
        "translation_pairings",
        "2",
        &pairing(2, "nexus:100", "nexus", "200", "0.9", None, None),
    )?;
    v13_history(&e, "nexus:200:111", "1.0", "nexus:100")?;
    e.db.del("meta", "migration_pairing_installed_v2")?;
    e.migrate_installed_pairings_once()?;
    let p = &e.list_pairings()?[0];
    assert_eq!(
        (p.installed_version.as_deref(), p.installed_file_id),
        (Some("1.0"), Some(111))
    );
    // 装的正是最新文件：写最新版本
    let (_t, e) = sandbox()?;
    e.db.put(
        "translation_pairings",
        "3",
        &pairing(3, "nexus:100", "nexus", "200", "0.9", Some(111), None),
    )?;
    v13_history(&e, "nexus:200:111", "1.0", "nexus:100")?;
    e.db.del("meta", "migration_pairing_installed_v2")?;
    e.migrate_installed_pairings_once()?;
    assert_eq!(
        e.list_pairings()?[0].installed_version.as_deref(),
        Some("2.0")
    );
    // v1 已跑过、把旧安装写成了最新：v2 退回暂存时的版本
    let (_t, e) = sandbox()?;
    e.db.put(
        "translation_pairings",
        "4",
        &pairing(4, "nexus:100", "nexus", "200", "2.0", None, Some(111)),
    )?;
    v13_history(&e, "nexus:200:111", "1.0", "nexus:100")?;
    e.db.put("meta", "migration_pairing_installed_v1", &true)?;
    e.db.del("meta", "migration_pairing_installed_v2")?;
    e.migrate_installed_pairings_once()?;
    assert_eq!(
        e.list_pairings()?[0].installed_version.as_deref(),
        Some("1.0")
    );
    // 重复执行不再改动
    e.db.put(
        "translation_pairings",
        "4",
        &pairing(4, "nexus:100", "nexus", "200", "2.0", None, Some(111)),
    )?;
    e.migrate_installed_pairings_once()?;
    assert_eq!(
        e.list_pairings()?[0].installed_version.as_deref(),
        Some("2.0")
    );
    Ok(())
}

/// I4：GitHub 前置包里的 UniqueID 对不上就不装
#[test]
fn v13_i4_github_dependency_must_contain_the_wanted_mod() -> Result {
    let (t, mut e) = sandbox()?;
    let zip = package(
        &t,
        &[
            (
                "Other/manifest.json",
                r#"{"Name":"Other Mod","UniqueID":"spacechase0.Other","Version":"1.0","EntryDll":"O.dll"}"#,
            ),
            ("Other/O.dll", "dll"),
        ],
    )?;
    let item = e.stage_source(
        &zip,
        Some("[1]前置".into()),
        None,
        None,
        "github:https://github.com/a/b/releases/download/v1/o.zip",
    )?;
    let reason = e
        .dep_mismatch(&item, "spacechase0.jsonassets", "a/b")?
        .expect("应判为不匹配");
    assert!(reason.contains("Other Mod") && reason.contains("已取消安装"));
    assert!(e.dep_mismatch(&item, "SPACECHASE0.OTHER", "a/b")?.is_none());
    Ok(())
}

/// I5：本体更新按白名单保留运行数据（data/ saves/ savedata/ *.save、Portraits/ 立绘），旧版资源和杂项不留
#[test]
fn v13_i5_base_update_keeps_runtime_data_by_whitelist() -> Result {
    let (t, mut e) = sandbox()?;
    v13_manifest(
        &e,
        "分类/D",
        json!({"Name":"D","UniqueID":"D","Version":"1.0","EntryDll":"D.dll"}),
    )?;
    for (rel, body) in [
        ("D.dll", "dll"),
        ("config.json", r#"{"a":1}"#),
        ("data/Farm_123456.json", r#"{"progress":42}"#),
        ("data/Farm_123456_SaveData.save", "save"),
        ("Saves/Farm_1.json", "{}"),
        ("savedata/seenrecipes/a.json", "{}"),
        ("Portraits/Sophia/Sophia.png", "png"),
        ("assets/removed.png", "old"),
        ("Objects/Old/object.json", "{}"),
        (".DS_Store", "x"),
        ("data/shared.json", r#"{"old":true}"#),
    ] {
        file(e.mods().join("分类/D").join(rel), body)?;
    }
    let zip = package(
        &t,
        &[
            (
                "D/manifest.json",
                r#"{"Name":"D","UniqueID":"D","Version":"1.1","EntryDll":"D.dll"}"#,
            ),
            ("D/D.dll", "dll2"),
            ("D/data/shared.json", r#"{"new":true}"#),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:D".into()))?;
    let r = apply(&mut e, &item)?;
    let d = e.mods().join("分类/D");
    for kept in [
        "config.json",
        "data/Farm_123456.json",
        "data/Farm_123456_SaveData.save",
        "Saves/Farm_1.json",
        "savedata/seenrecipes/a.json",
        "Portraits/Sophia/Sophia.png",
    ] {
        assert!(d.join(kept).is_file(), "{kept}");
    }
    for dropped in ["assets/removed.png", "Objects/Old/object.json", ".DS_Store"] {
        assert!(!d.join(dropped).exists(), "{dropped}");
    }
    assert_eq!(
        jsonc::read(d.join("data/shared.json"))?,
        json!({"new":true})
    );
    assert!(
        r.results[0].message.contains("保留了 5 个运行数据文件"),
        "{}",
        r.results[0].message
    );
    Ok(())
}

/// M1：「采用新版措辞」可撤销；采用后又被改过则拒绝撤销
#[test]
fn v13_m1_adopt_wording_can_be_rolled_back() -> Result {
    let (_t, mut e) = sandbox()?;
    v13_manifest(
        &e,
        "分类/A",
        json!({"Name":"A","UniqueID":"A","Version":"1.0"}),
    )?;
    let zh = e.mods().join("分类/A/i18n/zh.json");
    let original = "{\n // 译者注\n \"k1\": \"旧\",\n \"k2\": \"保留\",\n}\n";
    file(&zh, original)?;
    let entry = || AdoptWordingEntry {
        unique_id: "A".into(),
        file: "i18n/zh.json".into(),
        key: "k1".into(),
        new_zh: "新".into(),
    };
    let r = e.adopt_i18n_wording(AdoptI18nWordingRequest {
        entries: vec![entry()],
        ..Default::default()
    })?;
    assert_eq!(jsonc::read(&zh)?, json!({"k1":"新","k2":"保留"}));
    let job: JobRecord = e.db.need("jobs", &r.job_id)?;
    assert!(job.can_rollback);
    undo(&mut e, Some(r.job_id.clone()))?;
    assert_eq!(fs::read_to_string(&zh)?, original);
    // 采用后又手动改过：不能撤销，文件保持玩家后来的内容
    let r = e.adopt_i18n_wording(AdoptI18nWordingRequest {
        entries: vec![entry()],
        ..Default::default()
    })?;
    file(&zh, r#"{"k1":"玩家后来改的"}"#)?;
    assert!(e.rollback_job(JobIdPayload { job_id: r.job_id }).is_err());
    assert_eq!(jsonc::read(&zh)?["k1"], "玩家后来改的");
    Ok(())
}

/// M3：整批组装失败时逐项安装，出错的项单独返回，其余照常装好
#[test]
fn v13_m3_auto_install_falls_back_to_each_item() -> Result {
    let (t, mut e) = sandbox()?;
    add(&e, "A", "")?;
    add(&e, "B", "")?;
    let a = package(
        &t,
        &[(
            "A/manifest.json",
            r#"{"Name":"A","UniqueID":"A","Version":"2.0"}"#,
        )],
    )?;
    let b = package(
        &t,
        &[(
            "B/manifest.json",
            r#"{"Name":"B","UniqueID":"B","Version":"2.0"}"#,
        )],
    )?;
    let ia = e.stage(&a, None, Some("uid:A".into()))?;
    let ib = e.stage(&b, None, Some("uid:B".into()))?;
    // 让 B 的暂存目录丢失：整批组装会失败
    fs::remove_dir_all(e.stage_dir(&ib.stage_id)?)?;
    let out = e.install_auto_items(
        vec![ia.stage_id.clone(), ib.stage_id.clone()],
        "merge_missing",
    )?;
    assert_eq!(out.installed_count, 1);
    assert_eq!(out.job_ids.len(), 1);
    assert_eq!(out.failures.len(), 1);
    assert_eq!(out.failures[0].0.stage_id, ib.stage_id);
    assert_eq!(e.suite("uid:A")?.installed_version, "2.0");
    assert_eq!(e.suite("uid:B")?.installed_version, "1.0");
    Ok(())
}

/// M4：合集包已装过同一文件时，玩家没勾（保留现有、跳过、本地更新）的配对不再触发整包重下
#[test]
fn v13_m4_declined_sub_targets_do_not_force_redownload() -> Result {
    let (_t, mut e) = sandbox()?;
    let pairing = |id: i64, suite: &str, inst_fid: Option<i64>| TranslationPairing {
        id,
        suite_key: suite.into(),
        translation_kind: "nexus_overlay".into(),
        source_type: "nexus".into(),
        source_id: "500".into(),
        translation_name: "合集".into(),
        latest_version: Some("2.0".into()),
        latest_file_id: Some(9),
        installed_file_id: inst_fid,
        ..Default::default()
    };
    e.db.put("translation_pairings", "1", &pairing(1, "uid:A", Some(9)))?;
    e.db.put("translation_pairings", "2", &pairing(2, "uid:B", None))?;
    let st = |suite: &str, status: &str, selected: bool| StagingSubTarget {
        sub_id: format!("zh:{suite}"),
        matched_suite_key: Some(suite.into()),
        match_status: status.into(),
        selected,
        kind: "overlay_zh".into(),
        ..Default::default()
    };
    let stage = StagingItem {
        stage_id: "coll".into(),
        filename: "coll.zip".into(),
        role: "mixed_bundle".into(),
        status: "installed".into(),
        source_key: Some("nexus:500:9".into()),
        sub_targets: vec![
            st("uid:A", "matched", true),
            st("uid:B", "skipped_other_pairing", false),
        ],
        ..Default::default()
    };
    e.db.put("staging_items", "coll", &stage)?;
    e.db.put("staging_sources", "nexus:500:9", &"coll")?;
    let src = github_client::Source::Nexus("500".into(), 9);
    assert!(e.is_source_installed_and_latest(&[], &src)?);
    // 同一作者发了新文件（file 10）仍要下载
    let newer = github_client::Source::Nexus("500".into(), 10);
    assert!(!e.is_source_installed_and_latest(&[], &newer)?);
    Ok(())
}

/// M5：日志脱敏——短中文名只在路径里替换、UNC 路径、与角色名相同的用户名不做全文替换
#[test]
fn v13_m5_redaction_rules() {
    let out = smapi_log::redact(
        r"C:\Users\小明\AppData and Farmer 小明 joined",
        Some("小明"),
    );
    assert!(out.contains(r"C:\Users\<用户名>\AppData"));
    assert!(out.contains("Farmer 小明 joined"));
    let out = smapi_log::redact(r"saved at D:\Games\小明\Saves", Some("小明"));
    assert!(out.contains(r"D:\Games\<用户名>\Saves"));
    let out = smapi_log::redact(r"\\DESKTOP-XM\Users\xm\share", None);
    assert_eq!(out, r"\\DESKTOP-XM\Users\<用户名>\share");
    let out = smapi_log::redact(
        r"C:\Users\Abigail\AppData; Abigail gift taste loaded",
        Some("Abigail"),
    );
    assert!(out.contains(r"C:\Users\<用户名>\AppData"));
    assert!(out.contains("Abigail gift taste loaded"));
    let out = smapi_log::redact("player xiaoming here", Some("xiaoming"));
    assert_eq!(out, "player <用户名> here");
}

/// 实机补充：GBK 日志正常解码；内容包名里的所有格单引号不截断
#[test]
fn v13_log_gbk_and_possessive_pack_names() {
    let (gbk, _, _) = encoding_rs::GBK.encode("[SMAPI] 已加载 星露谷 模组");
    assert_eq!(smapi_log::decode_log(&gbk), "[SMAPI] 已加载 星露谷 模组");
    assert_eq!(smapi_log::decode_log("正常 UTF-8".as_bytes()), "正常 UTF-8");
    let hit = smapi_log::classify_entry(
        "error",
        "Content Patcher",
        "Ignored Bog's Swampy Fish Ponds > Load Ponds: file doesn't exist",
        "",
        false,
    )
    .unwrap();
    assert_eq!(hit.mods, ["Bog's Swampy Fish Ponds"]);
    let hit = smapi_log::classify_entry(
        "warn",
        "Content Patcher",
        "Can't apply patch \"Sharogg's Tilesheets > EditMap\": the token '{{Foo}}' is invalid",
        "",
        false,
    )
    .unwrap();
    assert_eq!(hit.mods, ["Sharogg's Tilesheets"]);
    let hit = smapi_log::classify_entry(
        "warn",
        "Content Patcher",
        "content pack 'Bog's Swampy Fish Ponds' has an invalid token '{{X}}'",
        "",
        false,
    )
    .unwrap();
    assert_eq!(hit.mods, ["Bog's Swampy Fish Ponds"]);
}

/// 实机补充：座位占位槽、Fake 假人、原版角色替身不单独成卡，真实模组 NPC 不受影响
#[test]
fn v13_npc_placeholders_fakes_and_vanilla_doubles_are_not_cards() -> Result {
    let (_t, mut e) = sandbox()?;
    v13_manifest(
        &e,
        "拓展/Pack",
        json!({"Name":"Pack","UniqueID":"Test.Pack","Version":"1.0","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}}),
    )?;
    let mut entries = serde_json::Map::new();
    for id in [
        "SEAT1",
        "SEAT17",
        "ScarlettFake",
        "rokugin.collectorcp_FakeDrone",
        "MarlonFay",
        "MorrisJoja",
        "GuntherSilvian",
        "SVE_Henchman",
        "AngelOfStars.Mrqifriendable_TheMrQi",
    ] {
        entries.insert(id.into(), json!({"DisplayName": id, "CanSocialize": false}));
    }
    for id in ["Lavril", "Samantha", "Fakhri"] {
        entries.insert(
            id.into(),
            json!({"DisplayName": id, "BirthSeason": "Spring", "CanSocialize": true}),
        );
    }
    file(
        e.mods().join("拓展/Pack/content.json"),
        json!({"Format":"2.0.0","Changes":[{"Action":"EditData","Target":"Data/Characters","Entries":entries}]}).to_string(),
    )?;
    e.invalidate_library();
    let list = e.list_npcs()?;
    let custom: Vec<&str> = list
        .items
        .iter()
        .filter(|i| i.source != "vanilla")
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(custom, ["Fakhri", "Lavril", "Samantha"], "{custom:?}");
    Ok(())
}
