//! 针对更新流 8 项修复（配对回写与历史迁移、重复下载跳过、暂缓计数与键迁移、
//! 29 子目录脱敏合集包拆分、无 file_id 汉化回落与提示、merge_missing 措辞保护与采用、
//! 批量一键更新、免费账号队列追踪与自动安装开关）的完整单元测试。

use super::*;

fn make_zip(t: &tempfile::TempDir, entries: &[(&str, &str)]) -> AppResult<PathBuf> {
    let name = id();
    let dir = t.path().join(&name);
    for (path, data) in entries {
        file(dir.join(path), data)?;
    }
    let zip = t.path().join(format!("{name}.zip"));
    staging::zip_tree(&dir, &zip)?;
    Ok(zip)
}

fn add_nexus_mod(
    e: &Engine,
    rel_dir: &str,
    uid: &str,
    name: &str,
    author: &str,
    version: &str,
    nexus_id: Option<&str>,
) -> Result {
    let mut m = json!({
        "Name": name,
        "Author": author,
        "UniqueID": uid,
        "Version": version
    });
    if let Some(n) = nexus_id {
        m["UpdateKeys"] = json!([format!("Nexus:{n}")]);
    }
    file(e.mods().join(rel_dir).join("manifest.json"), m.to_string())
}

// ── 1. 汉化配对回写、事务回滚、installed_file_id 判重、save_pairing 与一次性迁移 ──

#[test]
fn staged_translation_writes_back_pairing_and_rolls_back() -> Result {
    let (t, mut e) = sandbox()?;
    add_nexus_mod(
        &e,
        "分类/BearFamily",
        "test.BearFamily",
        "Bear Family",
        "Author",
        "1.1.1",
        Some("16197"),
    )?;
    // 本地英文有 2 键，汉化包只翻了 1 键（模拟 Bear Family 译文本身缺键但 file_id 已是最新）
    file(
        e.mods().join("分类/BearFamily/i18n/default.json"),
        r#"{"k1":"Hello","k2":"World"}"#,
    )?;
    let pair = TranslationPairing {
        id: 1,
        suite_key: "nexus:16197".into(),
        translation_kind: "nexus_overlay".into(),
        source_type: "nexus".into(),
        source_id: "33378".into(),
        translation_name: "Bear Family 汉化".into(),
        translation_url: nexus_client::page("33378"),
        installed_version: None,
        latest_version: Some("1.9".into()),
        latest_file_id: Some(178284),
        installed_file_id: None,
        ..Default::default()
    };
    e.db.put("translation_pairings", "1", &pair)?;
    e.invalidate_library();
    assert_eq!(e.get_update_queue()?.total, 1);

    let zip = make_zip(&t, &[("BearFamily/i18n/zh.json", r#"{"k1":"你好"}"#)])?;
    let staged = e.stage_source(
        &zip,
        None,
        Some("nexus:16197".into()),
        None,
        "nexus:33378:178284",
    )?;
    assert_eq!(staged.source_key.as_deref(), Some("nexus:33378:178284"));
    let report = e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![staged.stage_id],
        ..Default::default()
    })?;

    // 安装后即使仍缺 k2，因 installed_file_id == latest_file_id，队列应清零
    let saved = e.list_pairings()?.remove(0);
    assert_eq!(saved.installed_file_id, Some(178284));
    assert_eq!(saved.installed_version.as_deref(), Some("1.9"));
    assert_eq!(e.get_update_queue()?.total, 0);

    // 事务回滚后，配对已装版本与 installed_file_id 一并还原
    undo(&mut e, Some(report.job_id))?;
    let restored = e.list_pairings()?.remove(0);
    assert_eq!(restored.installed_file_id, None);
    assert_eq!(restored.installed_version, None);
    assert_eq!(e.get_update_queue()?.total, 1);
    Ok(())
}

#[test]
fn one_time_migration_backfills_installed_pairings_from_staging_history() -> Result {
    let (_t, e) = sandbox()?;
    add_nexus_mod(
        &e,
        "分类/EventLookup",
        "test.EventLookup",
        "Event Lookup",
        "Author",
        "0.2.9",
        Some("8505"),
    )?;
    // 模拟历史库：配对只存了模组页版本 "1"，latest 是主文件版本 "4" (file 184508)，暂存表已有 installed 记录
    let pair = TranslationPairing {
        id: 10,
        suite_key: "nexus:8505".into(),
        translation_kind: "nexus_overlay".into(),
        source_type: "nexus".into(),
        source_id: "53016".into(),
        translation_name: "Event Lookup 汉化".into(),
        installed_version: Some("1".into()),
        latest_version: Some("4".into()),
        latest_file_id: Some(184508),
        installed_file_id: None,
        ..Default::default()
    };
    e.db.put("translation_pairings", "10", &pair)?;
    let hist_stage = StagingItem {
        stage_id: "hist_stage_1".into(),
        filename: "EventLookup-53016.zip".into(),
        role: "overlay_translation".into(),
        matched_suite_key: Some("nexus:8505".into()),
        status: "installed".into(),
        ..Default::default()
    };
    e.db.put("staging_items", "hist_stage_1", &hist_stage)?;
    e.db.put("staging_sources", "nexus:53016:184508", &"hist_stage_1")?;
    // 清除迁移标记以模拟旧库首次升级打开
    e.db.0.execute(
        "DELETE FROM meta WHERE id='migration_pairing_installed_v2'",
        [],
    )?;

    let (root, cfg, logs) = (e.root.clone(), e.cfg.clone(), e.logs.clone());
    drop(e);
    let mut reopened = Engine::open(root, cfg, logs)?;
    reopened.game_running = || false;

    let migrated = reopened.list_pairings()?.remove(0);
    assert_eq!(migrated.installed_file_id, Some(184508));
    assert_eq!(migrated.installed_version.as_deref(), Some("4"));
    assert_eq!(reopened.get_update_queue()?.total, 0);
    assert_eq!(
        reopened
            .db
            .get::<bool>("meta", "migration_pairing_installed_v2")?,
        Some(true)
    );
    Ok(())
}

#[test]
fn save_pairing_does_not_treat_nexus_page_version_as_installed() -> Result {
    let (_t, mut e) = sandbox()?;
    add_nexus_mod(
        &e,
        "分类/FishAssist",
        "test.FishAssist",
        "Fishing Assistant 3",
        "Author",
        "3.4.1",
        Some("5815"),
    )?;
    file(
        e.mods().join("分类/FishAssist/i18n/default.json"),
        r#"{"a":"A"}"#,
    )?;
    file(
        e.mods().join("分类/FishAssist/i18n/zh.json"),
        r#"{"a":"甲"}"#,
    )?;

    // 验证：metadata 含模组页 version="1" 与主文件 version="3.4.1"，fill 取主文件版本 "3.4.1"
    let mut p = TranslationPairing {
        suite_key: "nexus:5815".into(),
        source_type: "nexus".into(),
        source_id: "51150".into(),
        installed_version: Some("1".into()),
        ..Default::default()
    };
    let meta = json!({
        "version": "1",
        "endorsements": 50,
        "updatedAt": "2026-12-01T00:00:00Z",
        "file": {"fileId": 184100, "name": "FishingAssistant-zh.zip", "version": "3.4.1"}
    });
    nexus_client::fill(&mut p, &meta);
    assert_eq!(p.latest_version.as_deref(), Some("3.4.1"));
    assert_eq!(p.latest_file_id, Some(184100));

    // 分支 1：未显式确认且无 installed_file_id 时，模组页版本 "1" 被清掉，交由 infer_version 统一按文件版本推断
    nexus_client::sanitize_pairing_installed_version(&mut p, &meta, false);
    assert_eq!(p.installed_version, None);
    let suite = e.suite("nexus:5815")?;
    catalog::infer_version(&mut p, &suite);
    assert_eq!(p.installed_version.as_deref(), Some("3.4.1"));

    // 分支 2：显式 confirm_installed_version = true 时保留用户确认值
    let mut p_confirmed = TranslationPairing {
        installed_version: Some("1".into()),
        ..Default::default()
    };
    nexus_client::sanitize_pairing_installed_version(&mut p_confirmed, &meta, true);
    assert_eq!(p_confirmed.installed_version.as_deref(), Some("1"));

    // 分支 3：已有 installed_file_id（曾由安装器回写）时不清空
    let mut p_installed = TranslationPairing {
        installed_version: Some("1".into()),
        installed_file_id: Some(184100),
        ..Default::default()
    };
    nexus_client::sanitize_pairing_installed_version(&mut p_installed, &meta, false);
    assert_eq!(p_installed.installed_version.as_deref(), Some("1"));
    Ok(())
}

// ── 2. 重复下载跳过（已装好且仍是最新的同 mod_id + file_id 不再下载与安装） ──

#[test]
fn already_installed_and_latest_source_is_skipped_in_batch_download() -> Result {
    let (t, mut e) = sandbox()?;
    add_nexus_mod(
        &e,
        "分类/MailSvc",
        "test.MailSvc",
        "Mail Services Mod",
        "Author",
        "1.6.2",
        Some("7842"),
    )?;
    e.db.put(
        "translation_pairings",
        "1",
        &TranslationPairing {
            id: 1,
            suite_key: "nexus:7842".into(),
            translation_kind: "nexus_overlay".into(),
            source_type: "nexus".into(),
            source_id: "32320".into(),
            translation_name: "Mail Services 汉化".into(),
            installed_version: Some("1.0.1".into()),
            latest_version: Some("1.0.1".into()),
            latest_file_id: Some(127899),
            installed_file_id: Some(127899),
            ..Default::default()
        },
    )?;
    let zip = make_zip(&t, &[("MailSvc/i18n/zh.json", r#"{"m":"邮件"}"#)])?;
    let st = e.stage_source(
        &zip,
        None,
        Some("nexus:7842".into()),
        None,
        "nexus:32320:127899",
    )?;
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![st.stage_id],
        ..Default::default()
    })?;

    // 开启 premium 模式（未配置真实 API Key，若发起网络请求必报错），再次一键下载同 mod_id+file_id 必须直接跳过
    e.cfg.public.nexus_account_mode = "premium".into();
    let res = e.download_nexus_premium(NexusPremiumDownloadRequest {
        items: vec![NexusDownloadTarget {
            nexus_mod_id: "32320".into(),
            file_id: 127899,
            role: "translation".into(),
            suite_key: "nexus:7842".into(),
        }],
    })?;
    assert_eq!(res.skipped, 1);
    assert_eq!(res.succeeded, 0);
    assert_eq!(res.failed, 0);
    assert!(res.staged_items.is_empty());
    // staging_items 中没有重复生成第二条记录
    assert_eq!(e.list_staging()?.items.len(), 1);
    Ok(())
}

// ── 3. 暂缓计数分离、Market Town status() 修复、uid:* -> nexus:* 键迁移 ──

#[test]
fn deferred_counts_market_town_status_and_uid_migration() -> Result {
    let (_t, mut e) = sandbox()?;
    // 1. Market Town：本体 6.6.0 -> 6.7.1，汉化已装 6.7.1 = 6.7.1，被标为暂缓
    add_nexus_mod(
        &e,
        "分类/MarketTown",
        "test.MarketTown",
        "Market Town",
        "Author",
        "6.6.0",
        Some("19309"),
    )?;
    e.db.put(
        "remote",
        "test.MarketTown",
        &json!({"version":"6.7.1","file":174091,"file_version":"6.7.1","files_checked":true}),
    )?;
    e.db.put(
        "translation_pairings",
        "1",
        &TranslationPairing {
            id: 1,
            suite_key: "nexus:19309".into(),
            translation_kind: "nexus_overlay".into(),
            source_type: "nexus".into(),
            source_id: "31580".into(),
            installed_version: Some("6.7.1".into()),
            latest_version: Some("6.7.1".into()),
            latest_file_id: Some(90001),
            installed_file_id: Some(90001),
            ..Default::default()
        },
    )?;
    e.db.put("deferred_suites", "nexus:19309", &true)?;

    // 2. 一个未暂缓的可更新模组
    add_nexus_mod(
        &e,
        "分类/ActiveMod",
        "test.ActiveMod",
        "Active Mod",
        "Author",
        "1.0.0",
        Some("20001"),
    )?;
    e.db.put(
        "remote",
        "test.ActiveMod",
        &json!({"version":"2.0.0","file":200010,"file_version":"2.0.0","files_checked":true}),
    )?;

    // 3. Farmer Portraits：旧键 uid:aedenthorn.FarmerPortraits 留在 deferred_suites / suite_tags / suite_notes，
    // 现已通过 UpdateKeys 升级为 nexus:11398
    add_nexus_mod(
        &e,
        "分类/FarmerPortraits",
        "aedenthorn.FarmerPortraits",
        "Farmer Portraits",
        "aedenthorn",
        "1.0.1",
        Some("11398"),
    )?;
    e.db.put("deferred_suites", "uid:aedenthorn.FarmerPortraits", &true)?;
    e.db.put(
        "suite_tags",
        "uid:aedenthorn.FarmerPortraits",
        &vec!["旧标签".to_string()],
    )?;
    e.db.put(
        "suite_notes",
        "uid:aedenthorn.FarmerPortraits",
        &"老笔记".to_string(),
    )?;

    e.invalidate_library();
    let overview = e.get_overview()?;
    // Market Town 不应误判为 translation_lagging，而应是 base_only_update
    let mt = e.suite("nexus:19309")?;
    assert_eq!(mt.dual_track_status, "base_only_update");
    assert!(mt.deferred_until_translation);

    // 概览主计数仅算未暂缓的 ActiveMod (1)，已暂缓可更新计数为 Market Town (1)，总暂缓数为 2（含 Farmer Portraits）
    assert_eq!(overview.counts.base_updatable, 1);
    assert_eq!(overview.counts.active_updatable, 1);
    assert_eq!(overview.counts.deferred_updatable, 1);
    assert_eq!(overview.counts.deferred_count, 2);

    let queue = e.get_update_queue()?;
    assert_eq!(queue.total, 2);
    assert_eq!(queue.active_total, 1);
    assert_eq!(queue.deferred_total, 1);

    // uid:* 旧键已迁移到 nexus:11398 并清理干净
    let fp = e.suite("nexus:11398")?;
    assert!(fp.deferred_until_translation);
    assert_eq!(fp.tags, vec!["旧标签"]);
    assert_eq!(
        e.db.get::<String>("suite_notes", "nexus:11398")?.as_deref(),
        Some("老笔记")
    );
    assert!(e
        .db
        .get::<bool>("deferred_suites", "uid:aedenthorn.FarmerPortraits")?
        .is_none());
    assert!(e
        .db
        .get::<Vec<String>>("suite_tags", "uid:aedenthorn.FarmerPortraits")?
        .is_none());
    assert!(e
        .db
        .get::<String>("suite_notes", "uid:aedenthorn.FarmerPortraits")?
        .is_none());
    Ok(())
}

// ── 4. 29 子目录脱敏合集包拆分、裸 Tab 兼容、全量配对回写与“仅标为最新”命令 ──

#[test]
fn sanitized_29_subdir_collection_pack_matching_install_and_mark_latest() -> Result {
    let (t, mut e) = sandbox()?;

    // 搭建脱敏版 29 子目录本地环境：
    // - 1 个独立汉化冲突（CAULDRON 独立汉化，本地译者 TranslatorA，本体独立配对 #36268）
    // - 2 个已有其他独立配对的覆盖汉化（PackOther01 绑 #36242，PackOther02 绑 #32598）
    // - 8 个本地未安装（含 1 个已被 All-in-One 替代的）
    // - 13 个与本地完全一致（其中 12 个绑合集 #28436，1 个未配对且包内含裸 Tab）
    // - 5 个 0 新增词条、仅措辞不同（全部绑合集 #28436）
    add_nexus_mod(
        &e,
        "扩展/CoreA/CoreBase",
        "demo.CoreBase",
        "Core Base",
        "Author",
        "2.2.1",
        Some("22926"),
    )?;
    add_nexus_mod(
        &e,
        "扩展/CoreA/Chinese translation-CoreBase",
        "demo.CoreChinese.CP",
        "CoreBase Chinese",
        "TranslatorA",
        "2.0",
        None,
    )?;
    file(
        e.mods()
            .join("扩展/CoreA/Chinese translation-CoreBase/content.json"),
        r#"{"Changes":[{"LogName":"本地精校"}]}"#,
    )?;
    let mut pid = 1i64;
    let mut add_pair = |e: &Engine,
                        sk: &str,
                        src: &str,
                        name: &str,
                        ver: &str,
                        latest: &str,
                        fid: i64|
     -> Result {
        e.db.put(
            "translation_pairings",
            &pid.to_string(),
            &TranslationPairing {
                id: pid,
                suite_key: sk.into(),
                translation_kind: "nexus_overlay".into(),
                source_type: "nexus".into(),
                source_id: src.into(),
                translation_name: name.into(),
                installed_version: Some(ver.into()),
                latest_version: Some(latest.into()),
                latest_file_id: Some(fid),
                ..Default::default()
            },
        )?;
        pid += 1;
        Ok(())
    };
    add_pair(
        &e,
        "nexus:22926",
        "36268",
        "CoreBase 独立精校",
        "2.2.1",
        "2.2.1",
        80001,
    )?;

    // 2 个有独立配对的覆盖模组
    for (idx, (nid, pair_src)) in [("27049", "36242"), ("27124", "32598")].iter().enumerate() {
        let folder = format!("[CP] DedicatedMod{idx}");
        add_nexus_mod(
            &e,
            &format!("美化/{folder}"),
            &format!("demo.Dedicated{idx}"),
            &folder,
            "Author",
            "1.0",
            Some(nid),
        )?;
        file(
            e.mods().join(format!("美化/{folder}/i18n/zh.json")),
            r#"{"k1":"本地专配译文"}"#,
        )?;
        add_pair(
            &e,
            &format!("nexus:{nid}"),
            pair_src,
            &format!("专配汉化{idx}"),
            "1.0",
            "1.0",
            80100 + idx as i64,
        )?;
    }

    // 13 个与本地完全一致（前 12 个绑合集 #28436，第 13 个未配对且含裸 Tab 测试）
    let mut zip_entries: Vec<(String, String)> = vec![
        (
            "TopPack/CoreA/Core Chinese/manifest.json".into(),
            r#"{"Name":"Core Chinese","Author":"TranslatorB","UniqueID":"demo.CoreChinese.CP","Version":"2.0","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}}"#.into(),
        ),
        (
            "TopPack/CoreA/Core Chinese/content.json".into(),
            r#"{"Changes":[{"LogName":"合集版译文"}]}"#.into(),
        ),
        (
            "TopPack/Nested/[CP] DedicatedMod0/i18n/zh.json".into(),
            r#"{"k1":"合集措辞0"}"#.into(),
        ),
        (
            "TopPack/[CP] DedicatedMod1/i18n/zh.json".into(),
            r#"{"k1":"合集措辞1"}"#.into(),
        ),
    ];
    // 8 个未安装子目录
    for idx in 0..8 {
        zip_entries.push((
            format!("TopPack/[CP] UninstalledMod{idx}/i18n/zh.json"),
            r#"{"u":"未装"}"#.into(),
        ));
    }
    let mut bundle_suite_keys = vec![];
    for idx in 0..13 {
        let folder = format!("[CP] IdenticalMod{idx:02}");
        let nid = format!("{}", 40000 + idx);
        add_nexus_mod(
            &e,
            &format!("美化/{folder}"),
            &format!("demo.Identical{idx:02}"),
            &folder,
            "Author",
            "1.0",
            Some(&nid),
        )?;
        let local_zh = if idx == 12 {
            // 本地已解析后的内容含真实制表符
            "{\"tab_key\":\"前缀\\t后缀\"}"
        } else {
            r#"{"same":"一字不差"}"#
        };
        file(
            e.mods().join(format!("美化/{folder}/i18n/zh.json")),
            local_zh,
        )?;
        let pack_zh = if idx == 12 {
            // 压缩包内故意写入裸 Tab（未转义的 \t），验证 read_index_dict 容错读取
            "{\"tab_key\":\"前缀\t后缀\"}"
        } else {
            r#"{"same":"一字不差"}"#
        };
        zip_entries.push((format!("TopPack/{folder}/i18n/zh.json"), pack_zh.into()));
        if idx < 12 {
            let sk = format!("nexus:{nid}");
            add_pair(&e, &sk, "28436", "合集汉化", "2.0.6", "2.0.8.3", 175890)?;
            bundle_suite_keys.push(sk);
        }
    }
    // 5 个 0 新增、仅措辞不同（全部绑合集 #28436）
    for idx in 0..5 {
        let folder = format!("[CP] WordingDiffMod{idx}");
        let nid = format!("{}", 41000 + idx);
        add_nexus_mod(
            &e,
            &format!("美化/{folder}"),
            &format!("demo.Wording{idx}"),
            &folder,
            "Author",
            "1.0",
            Some(&nid),
        )?;
        file(
            e.mods().join(format!("美化/{folder}/i18n/default.json")),
            r#"{"w":"Berry Forest"}"#,
        )?;
        file(
            e.mods().join(format!("美化/{folder}/i18n/zh.json")),
            r#"{"w":"旧版浆果林"}"#,
        )?;
        zip_entries.push((
            format!("TopPack/{folder}/i18n/zh.json"),
            r#"{"w":"新版莓果矮林"}"#.into(),
        ));
        let sk = format!("nexus:{nid}");
        add_pair(&e, &sk, "28436", "合集汉化", "2.0.6", "2.0.8.3", 175890)?;
        bundle_suite_keys.push(sk);
    }

    // 验证 premium_target_groups 不再丢弃其余 16 个 suite_key
    let raw_targets: Vec<NexusDownloadTarget> = bundle_suite_keys
        .iter()
        .map(|sk| NexusDownloadTarget {
            nexus_mod_id: "28436".into(),
            file_id: 175890,
            role: "translation".into(),
            suite_key: sk.clone(),
        })
        .collect();
    let grouped = github_client::premium_target_groups(raw_targets);
    assert_eq!(grouped.len(), 1);
    assert_eq!(grouped[0].suite_keys.len(), 17);

    let refs: Vec<(&str, &str)> = zip_entries
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let zip = make_zip(&t, &refs)?;
    let staged = e.stage_source_with_suites(
        &zip,
        None,
        grouped[0].suite_keys.clone(),
        None,
        "nexus:28436:175890",
    )?;

    // 验证 29 个子目录分类与报告 100% 对齐
    assert_eq!(staged.status, "ready");
    assert!(staged.matched_suite_key.is_none());
    assert_eq!(staged.linked_suite_keys.len(), 17);
    assert_eq!(staged.sub_targets.len(), 29);
    let count_status = |st: &str| {
        staged
            .sub_targets
            .iter()
            .filter(|x| x.match_status == st)
            .count()
    };
    assert_eq!(count_status("matched"), 5);
    assert_eq!(count_status("skipped_identical"), 13);
    assert_eq!(count_status("skipped_other_pairing"), 3);
    assert_eq!(count_status("skipped_not_installed"), 8);
    assert_eq!(count_status("ambiguous"), 0);
    assert_eq!(staged.sub_targets.iter().filter(|x| x.selected).count(), 5);

    // 路径 A：测试“不装、只标为已是最新”命令
    let mark = e.mark_staging_pairings_up_to_date(MarkStagingPairingsRequest {
        stage_id: staged.stage_id.clone(),
        remove_stage: true,
    })?;
    assert_eq!(mark.updated_count, 17);
    assert!(mark.removed_stage);
    assert_eq!(e.get_update_queue()?.total, 0);
    // 确认没有修改任何本地文件（独立汉化与 5 个措辞不同模组完好无损）
    assert_eq!(
        jsonc::read(e.mods().join("美化/[CP] WordingDiffMod0/i18n/zh.json"))?["w"],
        "旧版浆果林"
    );
    assert_eq!(
        jsonc::read(e.mods().join("美化/[CP] DedicatedMod0/i18n/zh.json"))?["k1"],
        "本地专配译文"
    );

    // 路径 B：重置 17 个配对为旧版，重新暂存并真实执行安装，验证保护独立汉化 + 保留旧中文 + 报告措辞差异 + 回写全部 17 配对 + 可回滚
    for mut p in e.list_pairings()? {
        if p.source_id == "28436" {
            p.installed_version = Some("2.0.6".into());
            p.installed_file_id = None;
            e.db.put("translation_pairings", &p.id.to_string(), &p)?;
        }
    }
    e.invalidate_library();
    assert_eq!(e.get_update_queue()?.total, 17);
    let staged2 = e.stage_source_with_suites(
        &zip,
        None,
        grouped[0].suite_keys.clone(),
        None,
        "nexus:28436:175890",
    )?;
    let report = e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![staged2.stage_id],
        i18n_strategy: "merge_missing".into(),
        ..Default::default()
    })?;
    assert_eq!(report.skipped_wording_diff_count, 5);
    assert_eq!(e.get_update_queue()?.total, 0);
    // 3 个已有独立汉化的模组毫发无损
    assert_eq!(
        jsonc::read(e.mods().join("美化/[CP] DedicatedMod0/i18n/zh.json"))?["k1"],
        "本地专配译文"
    );
    assert!(fs::read_to_string(
        e.mods()
            .join("扩展/CoreA/Chinese translation-CoreBase/content.json")
    )?
    .contains("本地精校"));
    // 5 个措辞不同模组保留本地中文
    assert_eq!(
        jsonc::read(e.mods().join("美化/[CP] WordingDiffMod0/i18n/zh.json"))?["w"],
        "旧版浆果林"
    );
    // 回滚后 17 个配对一并恢复到 2.0.6
    undo(&mut e, Some(report.job_id))?;
    assert_eq!(e.get_update_queue()?.total, 17);
    Ok(())
}

// ── 5. 没有 latest_file_id 的汉化回落与明确提示手动选文件 ──

#[test]
fn translation_file_fallback_and_manual_selection_flag() -> Result {
    // MAIN/UPDATE 里找不到时回落到最新的未删除 OPTIONAL/MISCELLANEOUS 文件，忽略 DELETED/REMOVED/HIDDEN
    let rows = vec![
        json!({"fileId": 100, "name": "deleted.zip", "version": "9.0", "category": "DELETED", "date": 999}),
        json!({"fileId": 101, "name": "hidden.zip", "version": "8.0", "category": "HIDDEN", "date": 998}),
        json!({"fileId": 102, "name": "opt_old.zip", "version": "1.0", "category": "OPTIONAL", "date": 100}),
        json!({"fileId": 103, "name": "opt_new.zip", "version": "CN", "category": "OPTIONAL", "date": 200}),
        json!({"fileId": 104, "name": "misc.zip", "version": "2.0", "category": "MISCELLANEOUS", "date": 300}),
    ];
    let picked = nexus_client::newest_translation_file(&rows).expect("应回落到最新未删除可选文件");
    assert_eq!(picked["fileId"], 103);

    // 全部文件均为已删除时返回 None
    let all_deleted = vec![
        json!({"fileId": 1, "category": "REMOVED"}),
        json!({"fileId": 2, "category": "DELETED"}),
    ];
    assert!(nexus_client::newest_translation_file(&all_deleted).is_none());

    // Rodney O'Brien 场景：latest_file_id 仍为 None 时，队列与一键更新必须明确标注“需要手动选文件”
    let (_t, mut e) = sandbox()?;
    add_nexus_mod(
        &e,
        "扩展/Rodney",
        "test.Rodney",
        "[NPC] Rodney O'Brien",
        "Author",
        "3.3.1",
        Some("13437"),
    )?;
    file(
        e.mods().join("扩展/Rodney/i18n/default.json"),
        r#"{"k1":"Hi","k2":"Bye"}"#,
    )?;
    e.db.put(
        "translation_pairings",
        "1",
        &TranslationPairing {
            id: 1,
            suite_key: "nexus:13437".into(),
            translation_kind: "nexus_overlay".into(),
            source_type: "nexus".into(),
            source_id: "15508".into(),
            translation_name: "Rodney 汉化".into(),
            translation_url: nexus_client::page("15508"),
            installed_version: None,
            latest_version: Some("3.3.1".into()),
            latest_file_id: None,
            ..Default::default()
        },
    )?;
    e.cfg.public.nexus_account_mode = "premium".into();
    e.invalidate_library();

    let queue = e.get_update_queue()?;
    assert_eq!(queue.total, 1);
    let link = &queue.items[0].translation_links[0];
    assert!(link.has_update);
    assert!(link.needs_manual_file_selection);
    assert!(link
        .manual_selection_reason
        .as_deref()
        .is_some_and(|s| s.contains("手动")));

    let batch = e.apply_updates_batch(ApplyUpdatesBatchRequest::default())?;
    assert_eq!(batch.pending_items.len(), 1);
    assert_eq!(batch.pending_items[0].reason_code, "manual_file_selection");
    assert_eq!(
        batch.pending_items[0].url.as_deref(),
        Some("https://www.nexusmods.com/stardewvalley/mods/15508")
    );
    Ok(())
}

// ── 6. merge_missing 语义修复 + 安装报告措辞差异明细 + 按条/整体采用新版措辞 ──

#[test]
fn merge_missing_preserves_local_zh_and_adopt_wording_works() -> Result {
    let (t, mut e) = setup()?;
    let a_i18n = e.mods().join("分类/A/i18n");
    file(
        a_i18n.join("default.json"),
        r#"{"k1":"Keg","k2":"Cask","k3":"New Item"}"#,
    )?;
    file(
        a_i18n.join("zh.json"),
        r#"{"k1":"本地小桶","k2":"本地木桶"}"#,
    )?;

    let zip = make_zip(
        &t,
        &[(
            "A/i18n/zh.json",
            r#"{"k1":"新版酿酒桶","k2":"新版陈酿桶","k3":"新增物品"}"#,
        )],
    )?;
    let st = e.stage(&zip, None, None)?;
    let report = e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![st.stage_id],
        i18n_strategy: "merge_missing".into(),
        ..Default::default()
    })?;

    // 本地已有中文保持不动，仅补入 k3
    let after = jsonc::read(a_i18n.join("zh.json"))?;
    assert_eq!(
        after,
        json!({"k1":"本地小桶","k2":"本地木桶","k3":"新增物品"})
    );
    assert_eq!(report.skipped_wording_diff_count, 2);
    assert_eq!(report.results[0].wording_diffs.len(), 2);

    // 1. 按条采用 k1
    let one = e.adopt_i18n_wording(AdoptI18nWordingRequest {
        job_id: Some(report.job_id.clone()),
        entries: vec![AdoptWordingEntry {
            unique_id: "A".into(),
            file: "i18n/zh.json".into(),
            key: "k1".into(),
            new_zh: "新版酿酒桶".into(),
        }],
        ..Default::default()
    })?;
    assert_eq!(one.adopted_count, 1);
    assert_eq!(jsonc::read(a_i18n.join("zh.json"))?["k1"], "新版酿酒桶");
    assert_eq!(jsonc::read(a_i18n.join("zh.json"))?["k2"], "本地木桶");

    // 2. 按 job_id 整体采用剩余项（k2）
    let rest = e.adopt_i18n_wording(AdoptI18nWordingRequest {
        job_id: Some(report.job_id),
        ..Default::default()
    })?;
    assert_eq!(rest.adopted_count, 1);
    assert_eq!(jsonc::read(a_i18n.join("zh.json"))?["k2"], "新版陈酿桶");
    Ok(())
}

// ── 7. 一键下载并更新 apply_updates_batch（含自动安装、待确认隔离、游戏运行中只下不装） ──

#[test]
fn apply_updates_batch_auto_installs_ready_holds_risky_and_respects_game_running() -> Result {
    use std::io::{BufRead, Write};
    let (t, mut e) = sandbox()?;
    // A：确定可自动更新的 GitHub 模组
    add(&e, "A", "")?;
    // B：直改 content.json 高危模组（必须留在待确认）
    add(&e, "B", "")?;
    file(
        e.mods().join("分类/B/content.json"),
        r#"{"Changes":[{"Entries":{"x":"直改中文"}}]}"#,
    )?;
    // C：已暂缓模组（必须跳过）
    add(&e, "C", "")?;
    e.db.put("deferred_suites", "uid:C", &true)?;

    let zip_a = fs::read(make_zip(
        &t,
        &[
            (
                "A/manifest.json",
                r#"{"Name":"A","UniqueID":"A","Version":"2.0"}"#,
            ),
            ("A/content.json", "{}"),
        ],
    )?)?;
    let zip_b = fs::read(make_zip(
        &t,
        &[
            (
                "B/manifest.json",
                r#"{"Name":"B","UniqueID":"B","Version":"2.0"}"#,
            ),
            ("B/content.json", "{}"),
        ],
    )?)?;

    // 本地 HTTP 服务同时提供 A.zip 和 B.zip（支持两次批量调用）
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let url_a = format!("http://{addr}/A.zip");
    let url_b = format!("http://{addr}/B.zip");
    e.db.put("remote", "A", &json!({"version":"2.0","asset":url_a}))?;
    e.db.put("remote", "B", &json!({"version":"2.0","asset":url_b}))?;
    e.db.put(
        "remote",
        "C",
        &json!({"version":"2.0","asset":format!("http://{addr}/C.zip")}),
    )?;

    let server = std::thread::spawn(move || -> Result {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept()?;
            let mut reader = std::io::BufReader::new(&stream);
            let mut first = String::new();
            reader.read_line(&mut first)?;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line)? == 0 || line == "\r\n" {
                    break;
                }
            }
            let body = if first.contains("/A.zip") {
                &zip_a
            } else {
                &zip_b
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )?;
            stream.write_all(body)?;
        }
        Ok(())
    });

    // 场景 1：游戏运行中 → 只下载不安装
    e.game_running = || true;
    let running_res = e.apply_updates_batch(ApplyUpdatesBatchRequest::default())?;
    server.join().unwrap()?;
    assert!(running_res.game_running_download_only);
    assert_eq!(running_res.downloaded_count, 2);
    assert_eq!(running_res.auto_installed_count, 0);
    assert!(running_res.install_job_id.is_none());
    assert!(running_res.summary.contains("正在运行"));
    assert_eq!(e.suite("uid:A")?.installed_version, "1.0");

    // 场景 2：游戏退出 → 复用已下载的 2 个暂存包，自动安装确定项 A，将直改高危 B 留在待确认，跳过暂缓项 C
    e.game_running = || false;
    let res = e.apply_updates_batch(ApplyUpdatesBatchRequest::default())?;
    assert!(!res.game_running_download_only);
    assert_eq!(res.auto_installed_count, 1);
    assert!(res.install_job_id.is_some());
    assert_eq!(e.suite("uid:A")?.installed_version, "2.0");
    assert_eq!(e.suite("uid:B")?.installed_version, "1.0");
    assert_eq!(res.pending_items.len(), 1);
    assert_eq!(res.pending_items[0].reason_code, "direct_cn_warning");
    assert_eq!(res.overview.counts.active_updatable, 1); // 仅剩 B
    assert_eq!(res.overview.counts.deferred_updatable, 1); // C

    // 撤销一键更新事务可完整回退 A 到 1.0
    undo(&mut e, res.install_job_id)?;
    assert_eq!(e.suite("uid:A")?.installed_version, "1.0");
    Ok(())
}

// ── 8. 免费账号：队列下载进度状态与 auto_install_nxm_ready 设置 ──

#[test]
fn free_account_queue_progress_and_auto_install_nxm_setting() -> Result {
    let (t, mut e) = sandbox()?;
    // 默认关闭 auto_install_nxm_ready
    assert!(!e.get_settings()?.auto_install_nxm_ready);

    add_nexus_mod(
        &e,
        "分类/FreeMod",
        "test.FreeMod",
        "Free Mod",
        "Author",
        "1.0",
        Some("9001"),
    )?;
    e.db.put(
        "remote",
        "test.FreeMod",
        &json!({"version":"2.0","file":90010,"file_version":"2.0","files_checked":true}),
    )?;
    e.invalidate_library();

    // 1. 初始状态：idle
    let q0 = e.get_update_queue()?;
    assert_eq!(q0.items[0].download_status, "idle");
    assert_eq!(q0.items[0].base_download_status, "idle");

    // 2. 点击去 N 网下载：waiting_browser
    e.mark_queue_download_waiting(QueueDownloadTrackRequest {
        source_type: "nexus".into(),
        source_id: "9001".into(),
        file_id: Some(90010),
        suite_key: Some("nexus:9001".into()),
        status: None,
    })?;
    let q1 = e.get_update_queue()?;
    assert_eq!(q1.items[0].download_status, "waiting_browser");

    // 3. 下载中：downloading
    e.set_download_state("nexus:9001:90010", Some("downloading"))?;
    let q2 = e.get_update_queue()?;
    assert_eq!(q2.items[0].download_status, "downloading");
    e.set_download_state("nexus:9001:90010", None)?;

    // 4. 收到压缩包但默认关闭自动安装：ready
    let zip = make_zip(
        &t,
        &[
            (
                "FreeMod/manifest.json",
                r#"{"Name":"Free Mod","UniqueID":"test.FreeMod","Version":"2.0","UpdateKeys":["Nexus:9001"]}"#,
            ),
            ("FreeMod/content.json", "{}"),
        ],
    )?;
    let staged = e.stage_nxm_download("9001", 90010, &zip)?;
    let (after_off, job_off) = e.try_auto_install_nxm(staged.clone())?;
    assert!(job_off.is_none());
    assert_eq!(after_off.status, "ready");
    let q3 = e.get_update_queue()?;
    assert_eq!(q3.items[0].download_status, "ready");

    // 5. 开启 auto_install_nxm_ready 后自动安装确定项 → installed
    let updated_cfg = e.update_settings(UpdateSettingsRequest {
        auto_install_nxm_ready: Some(true),
        ..Default::default()
    })?;
    assert!(updated_cfg.auto_install_nxm_ready);
    let (after_on, job_on) = e.try_auto_install_nxm(staged)?;
    assert!(job_on.is_some());
    assert_eq!(after_on.status, "installed");
    assert_eq!(e.suite("nexus:9001")?.installed_version, "2.0");
    assert_eq!(
        e.source_download_status(Some("nexus:9001:90010"), None, false)?,
        "installed"
    );
    Ok(())
}

/// 递归复制目录（仅用于只读回放时将真实数据拷贝到临时沙箱）
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// 仅显式调用：将真实 data（不含 settings.json 密钥）拷贝到临时目录，搭配真实 Mods 只读回放
#[test]
#[ignore = "仅显式调用（需 SDV_REAL_DATA_DIR、SDV_REAL_GAME_DIR），只读回放真实数据副本与真实 Mods"]
fn real_data_copy_read_only_replay() -> Result {
    let (Some(real_data_dir), Some(game_dir)) = (
        real_env_dir("SDV_REAL_DATA_DIR"),
        real_env_dir("SDV_REAL_GAME_DIR"),
    ) else {
        return Ok(());
    };
    let real_data = real_data_dir.as_path();
    let game = game_dir.as_path();
    let mods = game.join("Mods");
    assert!(real_data.is_dir(), "未找到真实 data 目录");
    assert!(mods.is_dir(), "未找到真实 Mods 目录");

    // 回放前后分别快照真实 Mods 与真实 data，确保 0 修改
    let mods_before = mods_snapshot(&mods)?;
    let data_before = mods_snapshot(real_data)?;

    let tmp = tempfile::tempdir()?;
    for name in ["manager.db", "manager.db-wal", "manager.db-shm"] {
        let src = real_data.join(name);
        if src.is_file() {
            fs::copy(&src, tmp.path().join(name))?;
        }
    }
    if real_data.join("staging").is_dir() {
        copy_dir_recursive(&real_data.join("staging"), &tmp.path().join("staging"))?;
    }
    // 绝不拷贝、绝不读取 settings.json；仅构造无密钥本地只读配置
    let mut cfg = config::Config::default();
    cfg.public.game_dir = txt(game);
    cfg.public.mods_dir = txt(&mods);
    cfg.public.nexus_account_mode = "premium".into();
    cfg.public.default_i18n_strategy = "merge_missing".into();
    cfg.public.preserve_config_json = true;

    // 读取迁移前原始基线（操作对象为 tmp 副本）
    {
        let raw_db = db::Db::open(tmp.path())?;
        let raw_pairings: Vec<TranslationPairing> = raw_db.all("translation_pairings")?;
        let raw_installed_fid = raw_pairings
            .iter()
            .filter(|p| p.installed_file_id.is_some())
            .count();
        let raw_deferred_farmer: Option<bool> =
            raw_db.get("deferred_suites", "uid:aedenthorn.FarmerPortraits")?;
        let raw_collection: Option<StagingItem> =
            raw_db.get("staging_items", "8399a8d424b444dca0238a05e954b318")?;
        let raw_rodney_cache: Option<Value> = raw_db.get("remote", "nexus:15508")?;
        println!("=== 迁移前副本基线 ===");
        println!(
            "pairings={} installed_file_id_count={} deferred_uid_farmer={:?}",
            raw_pairings.len(),
            raw_installed_fid,
            raw_deferred_farmer
        );
        if let Some(c) = raw_collection {
            println!(
                "collection_before: status={} role={} matched={:?} sub_targets={} note={:?}",
                c.status,
                c.role,
                c.matched_suite_key,
                c.sub_targets.len(),
                c.conflict_note
            );
        }
        if let Some(rc) = raw_rodney_cache {
            println!(
                "rodney_remote_cache_keys={:?} version={:?} file_id={:?} has_translation_file={}",
                rc.as_object()
                    .map(|m| m.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_default(),
                rc.get("version"),
                rc.get("file_id"),
                rc.get("translation_file").is_some()
            );
        }
    }

    // 用修好的 Engine 打开副本并执行纯本地只读扫描（不连外网、不安装、不改 Mods）
    let mut e = Engine::open(tmp.path().to_path_buf(), cfg, config::logs())?;
    e.game_running = || false;
    let scan = e.scan_mods(ScanRequest {
        check_remote: false,
        ..Default::default()
    })?;
    let ov = scan.overview;
    let q = e.get_update_queue()?;
    println!("\n=== 修复后回放计数 ===");
    println!(
        "suites={} manifests={} active_updatable={} deferred_updatable={}",
        ov.counts.total_suites,
        ov.counts.total_manifests,
        ov.counts.active_updatable,
        ov.counts.deferred_updatable
    );
    println!(
        "counts: base_updatable={} both_synced={} lagging={} trans_only={} direct_cn={}",
        ov.counts.base_updatable,
        ov.counts.both_updatable_synced,
        ov.counts.translation_lagging,
        ov.counts.translation_only_update,
        ov.counts.direct_cn_warning
    );
    println!(
        "queue: total={} active_total={} deferred_total={}",
        q.total, q.active_total, q.deferred_total
    );

    println!("\n=== 队列明细（共 {} 条） ===", q.items.len());
    for (idx, it) in q.items.iter().enumerate() {
        let links: Vec<String> = it
            .translation_links
            .iter()
            .map(|l| {
                format!(
                    "#{}({:?}->{:?} fid={:?} inst_fid={:?} upd={} manual={} reason={:?} dl={})",
                    l.source_id,
                    l.installed_version,
                    l.latest_version,
                    l.file_id,
                    l.installed_file_id,
                    l.has_update,
                    l.needs_manual_file_selection,
                    l.manual_selection_reason,
                    l.download_status
                )
            })
            .collect();
        println!(
            "  [{:2}] {} ({}) deferred={} status={} dl={} links={}",
            idx + 1,
            it.display_name,
            it.suite_key,
            it.deferred_until_translation,
            it.dual_track_status,
            it.download_status,
            links.join("; ")
        );
    }

    // 检查 7 个已装汉化配对回写与去重结果
    println!("\n=== 7 个已装汉化配对回写检查 ===");
    let seven = [
        ("nexus:16197", "33378", 178284i64),
        ("nexus:27047", "28003", 158950),
        ("nexus:31511", "32229", 145934),
        ("nexus:34810", "35294", 140114),
        ("nexus:5815", "51150", 184100),
        ("nexus:7842", "32320", 127899),
        ("nexus:8505", "53016", 184508),
    ];
    let pairings = e.list_pairings()?;
    for (sk, src_id, fid) in seven {
        let p = pairings
            .iter()
            .find(|p| p.suite_key == sk && p.source_id == src_id);
        let in_queue = q.items.iter().any(|it| it.suite_key == sk);
        let skipped = e.is_source_installed_and_latest(
            &[sk.into()],
            &github_client::Source::Nexus(src_id.into(), fid),
        )?;
        println!(
            "  {} #{} => installed_ver={:?} installed_fid={:?} latest_ver={:?} latest_fid={:?} in_queue={} dedup_skip={}",
            sk,
            src_id,
            p.and_then(|x| x.installed_version.clone()),
            p.and_then(|x| x.installed_file_id),
            p.and_then(|x| x.latest_version.clone()),
            p.and_then(|x| x.latest_file_id),
            in_queue,
            skipped
        );
    }

    // 检查旧键迁移与 Market Town 状态
    let old_key_exists: Option<bool> =
        e.db.get("deferred_suites", "uid:aedenthorn.FarmerPortraits")?;
    let new_key_exists: Option<bool> = e.db.get("deferred_suites", "nexus:11398")?;
    let market_town = e.suite("nexus:19309")?;
    println!("\n=== 旧键迁移与 Market Town ===");
    println!(
        "deferred_suites: uid:aedenthorn.FarmerPortraits={:?} -> nexus:11398={:?}",
        old_key_exists, new_key_exists
    );
    println!(
        "Market Town (nexus:19309): installed={} latest={:?} dual_track_status={} deferred={}",
        market_town.installed_version,
        market_town.latest_version,
        market_town.dual_track_status,
        market_town.deferred_until_translation
    );

    // 检查合集包 #28436 重解析结果（若副本库中仍残留 stage 8399a8d4 则直接核对；否则用报告 2.1 精确 29 子目录结构对真实 391 套件只读重演）
    let existing_col = e
        .list_staging()?
        .items
        .into_iter()
        .find(|s| s.stage_id == "8399a8d424b444dca0238a05e954b318");
    println!("\n=== 合集包 #28436 (29 子目录) 对真实 391 套件解析验证 ===");
    let collection = if let Some(c) = existing_col {
        println!("直接命中副本既有 stage 8399a8d424b444dca0238a05e954b318");
        c
    } else {
        println!(
            "说明：真实库中 stage 8399a8d4 已于回放前被用户按报告建议删除，以下在临时目录按报告 2.1 精确 29 子目录结构构造压缩包并对真实 391 套件解析"
        );
        let root_prefix = "SImplified Chinese of Wildflour and HXW mods";
        let mut zip_entries: Vec<(String, String)> = vec![
            // #1 CAULDRON 独立汉化（lala92876 版，与本地 Atouharuki 版同 UniqueID）
            (
                format!("{root_prefix}/CAULDRON/Cauldron Chinese/manifest.json"),
                r#"{"Name":"[CP] Atelier Cauldron Chinese Translation Pack","Author":"lala92876","Version":"2.0","UniqueID":"wildflour.AtelierChinese.CP","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"},"Dependencies":[{"UniqueID":"Atelier.Cauldron","IsRequired":true}]}"#.into(),
            ),
            (
                format!("{root_prefix}/CAULDRON/Cauldron Chinese/content.json"),
                r#"{"Format":"2.0.0","Changes":[]}"#.into(),
            ),
        ];
        // #2-#3 已有独立专配汉化的 2 个覆盖词典
        for (pkg_dir, local_rel) in [
            (
                "Wildflour's Atelier Goods/[CP] WAG 2.0",
                r"[1]阳莓村/[1]NPC/野面粉/Wildflour's Atelier Goods/[CP] WAG 2.0/i18n/zh.json",
            ),
            (
                "[CP] H&W Plant Lovers Furniture",
                r"[1]HXW/Furniture/[CP] H&W Plant Lovers Furniture/i18n/zh.json",
            ),
        ] {
            let local_dict = sdv_glossary::read_index_dict(&mods.join(local_rel))?;
            let local_obj = local_dict.as_object().ok_or_else(invalid)?;
            let mut altered = serde_json::Map::new();
            for (k, v) in local_obj {
                altered.insert(
                    k.clone(),
                    Value::String(format!("{}(合集版)", v.as_str().unwrap_or_default())),
                );
            }
            zip_entries.push((
                format!("{root_prefix}/{pkg_dir}/i18n/zh.json"),
                serde_json::to_string_pretty(&Value::Object(altered))?,
            ));
        }
        // #4-#11 本地未安装 / 已被整合版替代的 8 个子目录
        for uninstalled_dir in [
            "H&W Tea Shop Shed",
            "H&W Tea Conservatory Building Version",
            "[CP] H&W Bakery Shed",
            "[CP] H&W Farmers Market - Wildflour Set",
            "[CP] H&W Mixology 101",
            "[PIF] H&W Tea Conservatory",
            "[PIF] HxW Small Business Kitchen",
            "[SF] Romantic Fountains and Arches",
        ] {
            zip_entries.push((
                format!("{root_prefix}/{uninstalled_dir}/i18n/zh.json"),
                r#"{"sample.key":"示例中文"}"#.into(),
            ));
        }
        // #12-#24 与本地完全一致的 13 个（含 H&W Greenhouse Furniture 原样词典 + 裸 Tab 缩进与结构验证）
        let identical_items = [
            (
                "[CP] H&W Bathroom Furniture",
                r"[1]HXW/Furniture/[CP] H&W Bathroom Furniture/i18n/zh.json",
            ),
            (
                "[CP] H&W Boutique Bakery Furniture",
                r"[1]HXW/Furniture/[CP] H&W Boutique Bakery Furniture/i18n/zh.json",
            ),
            (
                "[CP] H&W Decorative Plants Furniture",
                r"[1]HXW/Furniture/[CP] H&W Decorative Plants Furniture/i18n/zh.json",
            ),
            (
                "[CP] H&W Fairy Fountains",
                r"[1]HXW/Furniture/[CP] H&W Fairy Fountains/i18n/zh.json",
            ),
            (
                "[CP] H&W Fairy Garden Furniture",
                r"[1]HXW/Furniture/[CP] H&W Fairy Garden Furniture/i18n/zh.json",
            ),
            (
                "[CP] H&W Fairy Garden Indoor Furniture",
                r"[1]HXW/Furniture/[CP] H&W Fairy Garden Indoor Furniture/i18n/zh.json",
            ),
            (
                "[CP] H&W Farmers Market",
                r"[1]HXW/FarmMarket/[CP] H&W Farmers Market/i18n/zh.json",
            ),
            (
                "[CP] H&W Farmers Market - Bakery Set",
                r"[1]HXW/FarmMarket/[CP] H&W Farmers Market - Bakery Set/i18n/zh.json",
            ),
            (
                "[CP] H&W Farmers Market - Fisher Butcher Set",
                r"[1]HXW/FarmMarket/[CP] H&W Farmers Market - Fisher Butcher Set/i18n/zh.json",
            ),
            (
                "[CP] H&W Greenhouse Furniture",
                r"[1]HXW/Furniture/H&W Greenhouse Furniture/[CP] H&W Greenhouse Furniture/i18n/zh.json",
            ),
            (
                "[CP] H&W Mega Furniture Catalogue",
                r"[1]HXW/Furniture/[CP] H&W Mega Furniture Catalogue/i18n/zh.json",
            ),
            (
                "[CP] H&W Outdoor Furniture",
                r"[1]HXW/Furniture/[CP] H&W Outdoor Furniture/i18n/zh.json",
            ),
            (
                "[CP] H&W Ripley's Country Kitchen Buildable",
                r"[1]HXW/H&W Ripley's Country Kitchen/[CP] H&W Ripley's Country Kitchen Buildable/i18n/zh.json",
            ),
        ];
        for (pkg_dir, local_rel) in identical_items {
            let raw_text = fs::read_to_string(mods.join(local_rel))?;
            zip_entries.push((format!("{root_prefix}/{pkg_dir}/i18n/zh.json"), raw_text));
        }
        // #25-#29 0 新增、仅措辞不同的 5 个绑定 #28436 的子目录（在第 1 项字符串值内注入真实未转义裸 Tab 验证容错）
        let wording_diff_items = [
            (
                "[CP] Forager's Nooks and Crannies",
                r"[1]阳莓村/[1]NPC/野面粉/Forager's Nooks and Crannies/[CP] Forager's Nooks and Crannies/i18n/zh.json",
                true,
            ),
            (
                "[CP] H&W Bakery Furniture",
                r"[1]HXW/Furniture/[CP] H&W Bakery Furniture/i18n/zh.json",
                false,
            ),
            (
                "[CP] H&W Romantic Furniture",
                r"[1]HXW/Furniture/[CP] H&W Romantic Furniture/i18n/zh.json",
                false,
            ),
            (
                "[PIF] HxW Cozy Outdoor Dining",
                r"[1]PIF/[PIF] HxW Cozy Outdoor Dining/i18n/zh.json",
                false,
            ),
            (
                "Wildflour's Four Seasons Farm Map",
                r"[1]农场地图/农场/新增/Wildflour's Four Seasons Farm Map/i18n/zh.json",
                false,
            ),
        ];
        for (pkg_dir, local_rel, inject_raw_tab_in_str) in wording_diff_items {
            let local_dict = sdv_glossary::read_index_dict(&mods.join(local_rel))?;
            let local_obj = local_dict.as_object().ok_or_else(invalid)?;
            let content = if inject_raw_tab_in_str {
                let mut lines = vec!["{".to_owned()];
                let total = local_obj.len();
                for (idx, (k, v)) in local_obj.iter().enumerate() {
                    let comma = if idx + 1 < total { "," } else { "" };
                    let k_json = serde_json::to_string(k)?;
                    let vs = v.as_str().unwrap_or_default();
                    if idx == 0 {
                        // 在 JSON 字符串值内部故意放入未转义裸 Tab \t，验证 read_index_dict 容错解析
                        let escaped = serde_json::to_string(&format!("{vs}·新版措辞"))?;
                        let with_raw_tab = escaped.replacen("·", "\t", 1);
                        lines.push(format!("  {k_json}: {with_raw_tab}{comma}"));
                    } else {
                        let v_json = serde_json::to_string(vs)?;
                        lines.push(format!("  {k_json}: {v_json}{comma}"));
                    }
                }
                lines.push("}".to_owned());
                lines.join("\n")
            } else {
                let mut altered = serde_json::Map::new();
                for (idx, (k, v)) in local_obj.iter().enumerate() {
                    let vs = v.as_str().unwrap_or_default();
                    if idx == 0 {
                        altered.insert(k.clone(), Value::String(format!("{vs}·新版措辞")));
                    } else {
                        altered.insert(k.clone(), v.clone());
                    }
                }
                serde_json::to_string_pretty(&Value::Object(altered))?
            };
            zip_entries.push((format!("{root_prefix}/{pkg_dir}/i18n/zh.json"), content));
        }
        let zip_refs: Vec<(&str, &str)> = zip_entries
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let col_zip = make_zip(&tmp, &zip_refs)?;
        // 模拟从旧流程只传第一个 suite_key = nexus:23468 的场景，验证自动补齐全部 17 个同源配对并逐目录拆分
        let staged = e.stage_source_with_suites(
            &col_zip,
            None,
            vec!["nexus:23468".into()],
            None,
            "nexus:28436:175890",
        )?;
        // 同时模拟历史旧记录（needs_review + sub_targets=[]）在 scan_mods 时通过 reanalyze_pending_collections 自动重解析
        let mut legacy = staged.clone();
        legacy.status = "needs_review".into();
        legacy.matched_suite_key = Some("nexus:23468".into());
        legacy.sub_targets.clear();
        legacy.linked_suite_keys.clear();
        legacy.source_key = None;
        e.db.put("staging_items", &legacy.stage_id, &legacy)?;
        e.scan_mods(ScanRequest {
            check_remote: false,
            ..Default::default()
        })?;
        e.list_staging()?
            .items
            .into_iter()
            .find(|s| s.stage_id == staged.stage_id)
            .ok_or_else(invalid)?
    };

    println!(
        "status={} role={} matched={:?} linked_count={} sub_targets={} note={:?}",
        collection.status,
        collection.role,
        collection.matched_suite_key,
        collection.linked_suite_keys.len(),
        collection.sub_targets.len(),
        collection.conflict_note
    );
    let mut by_status: HashMap<String, usize> = HashMap::new();
    for (i, st) in collection.sub_targets.iter().enumerate() {
        *by_status.entry(st.match_status.clone()).or_default() += 1;
        println!(
            "  [{:2}] {:22} sel={:<5} kind={:<14} suite={:<12} src={} | diff={:?} | note={:?}",
            i + 1,
            st.match_status,
            st.selected,
            st.kind,
            st.matched_suite_key.as_deref().unwrap_or("-"),
            st.source_rel,
            st.diff_summary,
            st.note
        );
    }
    println!("子目标按状态汇总: {by_status:?}");

    // 验证在副本中执行“不装、仅标这些配对为已是最新”后（仅改副本 DB，不碰真实 Mods），更新队列从 18 降到 1（仅剩 Rodney O'Brien）
    let mark = e.mark_staging_pairings_up_to_date(MarkStagingPairingsRequest {
        stage_id: collection.stage_id.clone(),
        remove_stage: true,
    })?;
    let q_after_mark = e.get_update_queue()?;
    let ov_after_mark = e.get_overview()?;
    println!("\n=== 合集包标为已是最新后（副本内只读 DB 推演） ===");
    println!(
        "marked_pairings={} active_updatable={} deferred_updatable={} queue_total={} active_total={} deferred_total={}",
        mark.updated_count,
        ov_after_mark.counts.active_updatable,
        ov_after_mark.counts.deferred_updatable,
        q_after_mark.total,
        q_after_mark.active_total,
        q_after_mark.deferred_total
    );

    // 关键硬断言
    assert_eq!(ov.counts.deferred_updatable, 9);
    assert_eq!(ov.counts.active_updatable, 18);
    assert_eq!(q.total, 27);
    assert_eq!(q.active_total, 18);
    assert_eq!(q.deferred_total, 9);
    assert_eq!(market_town.dual_track_status, "base_only_update");
    assert_eq!(old_key_exists, None);
    assert_eq!(new_key_exists, Some(true));
    assert_eq!(collection.status, "ready");
    assert_eq!(collection.sub_targets.len(), 29);
    assert_eq!(collection.linked_suite_keys.len(), 17);
    assert_eq!(by_status.get("matched").copied().unwrap_or(0), 5);
    assert_eq!(by_status.get("skipped_identical").copied().unwrap_or(0), 13);
    assert_eq!(
        by_status.get("skipped_other_pairing").copied().unwrap_or(0),
        3
    );
    assert_eq!(
        by_status.get("skipped_not_installed").copied().unwrap_or(0),
        8
    );
    assert_eq!(by_status.get("ambiguous").copied().unwrap_or(0), 0);
    assert_eq!(mark.updated_count, 17);
    assert_eq!(ov_after_mark.counts.active_updatable, 1);
    assert_eq!(ov_after_mark.counts.deferred_updatable, 9);

    // 硬断言：真实 Mods 与真实 data 零变动
    let mods_after = mods_snapshot(&mods)?;
    let data_after = mods_snapshot(real_data)?;
    assert!(mods_before == mods_after, "真实 Mods 发生意外改动！");
    assert!(data_before == data_after, "真实 data 目录发生意外改动！");
    println!(
        "\n=== 只读完整性校验通过 === Mods={} 项, real_data={} 项 均零修改",
        mods_after.len(),
        data_after.len()
    );
    Ok(())
}
