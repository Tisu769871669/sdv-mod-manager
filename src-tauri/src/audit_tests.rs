use super::*;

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
