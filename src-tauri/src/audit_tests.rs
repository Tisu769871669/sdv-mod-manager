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
fn multi_mod_zh_collection_is_not_partially_installed() -> Result {
    let (t, mut e) = setup()?;
    let entries = [
        ("A/i18n/zh.json", "{}"),
        ("B/i18n/zh.json", "{}"),
        ("C/i18n/zh.json", "{}"),
        ("Cauldron Chinese/manifest.json", OPTIONAL),
    ];
    let i = e.stage(&package(&t, &entries)?, None, Some("uid:A".into()))?;
    let before = mods_snapshot(e.mods())?;
    assert_eq!(i.status, "needs_review");
    assert!(apply(&mut e, &i).is_err());
    assert_eq!(before, mods_snapshot(e.mods())?);
    let i = e.stage(&package(&t, &entries)?, None, None)?;
    apply(&mut e, &i)?;
    for (path, _) in &entries[..3] {
        assert!(e.mods().join("分类").join(path).is_file())
    }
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
