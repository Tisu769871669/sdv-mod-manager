use super::*;
use std::{sync::mpsc, time::Duration};

fn during_network(state: &AppState, name: &'static str, run: impl FnOnce() -> Result) -> Result {
    let (entered, wait) = mpsc::channel();
    let (finish, resume) = tokio::sync::oneshot::channel();
    let other = state.clone();
    let worker = std::thread::spawn(move || {
        block(dispatch(other, name.into(), move |e| {
            if name == "scan_mods" {
                e.scan_mods(ScanRequest::default())?;
            } else {
                e.lib()?;
            }
            e.network(async move {
                entered.send(()).unwrap();
                tokio::time::timeout(Duration::from_secs(8), resume)
                    .await
                    .unwrap()
                    .unwrap();
            });
            Ok(())
        }))
    });
    wait.recv_timeout(Duration::from_secs(8)).unwrap();
    let result = run();
    finish.send(()).unwrap();
    worker.join().unwrap()?;
    result
}

#[test]
fn updater_waits_for_network_writers_that_release_the_engine_lock() -> Result {
    let (_t, e) = setup()?;
    let state = scheduler::Runtime::shared(e);
    for name in ["scan_mods", "translate_i18n", "check_app_update"] {
        during_network(&state, name, || {
            for update in ["apply_app_update", "rollback_app_update"] {
                let err = block(dispatch(state.clone(), update.into(), |_| ok())).unwrap_err();
                assert_eq!(err.error, "JOB_RUNNING");
            }
            Ok(())
        })?;
    }
    block(dispatch(state, "rollback_app_update".into(), |_| ok()))?;
    Ok(())
}

#[test]
fn scan_and_translation_block_profile_activation_and_category_creation() -> Result {
    for name in ["scan_mods", "translate_i18n", "install_nexus_bundle"] {
        let (_t, mut e) = setup()?;
        let p = e.create_profile(CreateProfileRequest {
            name: "off".into(),
            description: String::new(),
            color: None,
            bound_save_folder: None,
            clone_from_profile_id: None,
        })?;
        let mut states: profiles::States = e.db.need("profile_states", &p.id)?;
        for value in states.values_mut() {
            *value = false;
        }
        e.db.put("profile_states", &p.id, &states)?;
        let mods = e.mods().to_owned();
        let state = scheduler::Runtime::shared(e);
        during_network(&state, name, || {
            let profile = block(dispatch(
                state.clone(),
                "create_playthrough_profile".into(),
                move |e| {
                    e.create_playthrough_profile(CreatePlaythroughRequest {
                        name: "new".into(),
                        description: String::new(),
                        color: None,
                        bound_save_folder: None,
                        clone_from_profile_id: Some(p.id),
                        exclusive_selections: HashMap::new(),
                        activate_now: true,
                    })
                },
            ));
            let category = block(dispatch(
                state.clone(),
                "create_category_folder".into(),
                |e| e.create_category_folder(CreateCategoryRequest { name: "new".into() }),
            ));
            assert_eq!(profile.unwrap_err().error, "JOB_RUNNING");
            assert_eq!(category.unwrap_err().error, "JOB_RUNNING");
            Ok(())
        })?;
        assert!(mods.join("分类/A/manifest.json").is_file());
        assert!(!mods.join("new").exists());
        let suite = block(dispatch(state, "get_suite_detail".into(), |e| {
            e.suite("uid:A")
        }))?;
        assert_eq!(suite.components[0].rel_path, "分类/A");
    }
    Ok(())
}

#[test]
fn read_only_network_requests_overlap_and_release_lock() -> Result {
    let (_t, e) = setup()?;
    let state = scheduler::Runtime::shared(e);
    for name in [
        "get_suite_guide",
        "search_nexus_mods",
        "get_nexus_mod_bundle",
        "fetch_suite_changelog",
        "discover_pairings",
    ] {
        during_network(&state, name, || {
            block(dispatch(state.clone(), name.into(), |e| {
                assert!(e.session.is_some());
                Ok(())
            }))
        })?;
    }
    Ok(())
}

#[test]
fn local_scan_and_guide_use_shared_engine_without_job_conflicts() -> Result {
    let (_t, e) = setup()?;
    let state = scheduler::Runtime::shared(e);
    let scan = ScanRequest::default();
    let guide = SuiteGuideRequest {
        suite_key: "uid:A".into(),
        fetch_remote_summary: false,
    };
    let remote = ScanRequest {
        check_remote: true,
        ..Default::default()
    };
    assert_eq!(job_key!(scan_mods, remote), "scan_mods");
    let online = SuiteGuideRequest {
        fetch_remote_summary: true,
        ..guide.clone()
    };
    assert_eq!(job_key!(get_suite_guide, online), "get_suite_guide");
    for key in [job_key!(scan_mods, scan), job_key!(get_suite_guide, guide)] {
        block(dispatch(state.clone(), key, |e| {
            assert!(e.session.is_none());
            Ok(())
        }))?;
    }
    block(dispatch(
        state.clone(),
        job_key!(scan_mods, scan),
        move |e| {
            let other = state.clone();
            let (sender, receiver) = mpsc::channel();
            let write = std::thread::spawn(move || {
                sender
                    .send(block(dispatch(other, "toggle_mods".into(), |e| {
                        e.toggle_mods(toggle())
                    })))
                    .unwrap()
            });
            assert!(matches!(
                receiver.recv_timeout(Duration::from_millis(100)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ));
            e.scan_mods(scan)?;
            Ok((write, receiver))
        },
    ))
    .and_then(|(writer, receiver)| {
        writer.join().unwrap();
        receiver.recv().unwrap()?;
        Ok(())
    })
}

#[test]
fn panic_releases_jobs_and_discards_cached_library() -> Result {
    for name in ["apply_staging", "scan_mods"] {
        let (_t, mut e) = setup()?;
        e.lib()?;
        let state = scheduler::Runtime::shared(e);
        let result = block(dispatch(state.clone(), name.into(), move |e| -> Result {
            if name == "scan_mods" {
                e.network(async { panic!("network") });
            }
            panic!("local")
        }));
        assert_eq!(result.unwrap_err().error, "INTERNAL_ERROR");
        block(dispatch(state, name.into(), |e| {
            assert!(e.library.is_none());
            Ok(())
        }))?;
    }
    Ok(())
}
