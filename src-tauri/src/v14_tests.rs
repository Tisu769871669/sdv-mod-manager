//! V1.4：遗留问题（M2/M6/M7/M8/Q5、批量撤销、计数口径）+ 闪退二分排查。
use super::*;

fn put(dir: &Path, entries: &[(&str, &str)]) -> Result {
    for (rel, body) in entries {
        file(dir.join(rel), body)?;
    }
    Ok(())
}
fn pkg(t: &tempfile::TempDir, entries: &[(&str, &str)]) -> AppResult<PathBuf> {
    let name = id();
    put(&t.path().join(&name), entries)?;
    let zip = t.path().join(format!("{name}.zip"));
    staging::zip_tree(&t.path().join(&name), &zip)?;
    Ok(zip)
}
fn apply(e: &mut Engine, i: &StagingItem) -> AppResult<InstallJobReport> {
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![i.stage_id.clone()],
        ..Default::default()
    })
}
fn manifest(e: &Engine, rel: &str, m: Value) -> Result {
    file(e.mods().join(rel).join("manifest.json"), m.to_string())
}

// ─────────────────────────── M2 ───────────────────────────

/// M2：写回带注释的词典，行内注释和紧贴 key 上方的注释跟着 key 走；key 删掉了的注释放到文件头
#[test]
fn v14_m2_comments_stay_with_their_keys() -> Result {
    let t = tempfile::tempdir()?;
    let p = t.path().join("zh.json");
    fs::write(
        &p,
        "// 文件说明\n{\n  // 译者注：k1 是标题\n  \"k1\": \"旧\", // 行内：别改\n  /* 块注释给 k2 */\n  \"k2\": \"保留\",\n  // 这条要删掉\n  \"gone\": \"x\",\n  nested: {\n    // 给 inner\n    'inner': 1, // inner 行内\n  },\n  \"list\": [\n    // 第一项\n    \"a\",\n    \"b\" // b 行内\n  ],\n  // 结尾说明\n}\n",
    )?;
    let v = json!({"k1":"新","k2":"保留","nested":{"inner":2},"list":["a","b"],"k3":"加的"});
    jsonc::write(&p, &v)?;
    let out = fs::read_to_string(&p)?;
    assert_eq!(jsonc::parse(out.clone().into_bytes())?, v, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    let at = |needle: &str| {
        lines
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("缺少 {needle}：\n{out}"))
    };
    // 紧贴 key 上方
    assert_eq!(at("// 译者注：k1 是标题") + 1, at("\"k1\""));
    assert_eq!(at("/* 块注释给 k2 */") + 1, at("\"k2\""));
    assert_eq!(at("// 给 inner") + 1, at("\"inner\""));
    assert_eq!(at("// 第一项") + 1, at("\"a\""));
    // 行内注释在同一行，且在逗号之后
    assert!(
        lines[at("\"k1\"")].ends_with("\"新\", // 行内：别改"),
        "{out}"
    );
    assert!(lines[at("\"inner\"")].contains("2 // inner 行内"), "{out}");
    assert!(lines[at("\"b\"")].contains("// b 行内"), "{out}");
    // 文件头注释仍在开头；删掉的 key 的注释也放到文件头；容器末尾注释留在右括号前
    assert!(at("// 文件说明") < at("{"));
    assert!(at("// 这条要删掉") < at("{"), "{out}");
    let close = lines.iter().rposition(|l| *l == "}").unwrap();
    assert_eq!(at("// 结尾说明") + 1, close);
    // 没有注释的文件仍按原样排版
    let plain = t.path().join("plain.json");
    fs::write(&plain, "{\"a\":1}")?;
    jsonc::write(&plain, &json!({"a":2}))?;
    assert_eq!(
        fs::read_to_string(&plain)?,
        serde_json::to_string_pretty(&json!({"a":2}))?
    );
    Ok(())
}

/// M2：走一键更新的词典合并路径（overlay 汉化覆盖）时注释也不挪位置
#[test]
fn v14_m2_overlay_install_keeps_comment_positions() -> Result {
    let (t, mut e) = sandbox()?;
    let a = e.mods().join("分类/A");
    manifest(
        &e,
        "分类/A",
        json!({"Name":"A","UniqueID":"A","Version":"1.0"}),
    )?;
    put(
        &a,
        &[
            ("i18n/default.json", r#"{"k1":"Hello","k2":"World"}"#),
            (
                "i18n/zh.json",
                "{\n  // 译者：保留这个说法\n  \"k1\": \"你好\", // 别动\n  \"k2\": \"World\"\n}",
            ),
        ],
    )?;
    let i = e.stage(
        &pkg(&t, &[("A/i18n/zh.json", r#"{"k1":"您好","k2":"世界"}"#)])?,
        None,
        Some("uid:A".into()),
    )?;
    apply(&mut e, &i)?;
    let out = fs::read_to_string(a.join("i18n/zh.json"))?;
    let lines: Vec<&str> = out.lines().collect();
    let k1 = lines.iter().position(|l| l.contains("\"k1\"")).unwrap();
    assert!(lines[k1 - 1].contains("// 译者：保留这个说法"), "{out}");
    assert!(lines[k1].contains("// 别动"), "{out}");
    assert_eq!(jsonc::read(a.join("i18n/zh.json"))?["k2"], "世界");
    Ok(())
}

// ─────────────────────────── M6 ───────────────────────────

/// M6：同版本两次覆盖汉化后乱序撤销——先撤较早那次会被拦下，不会抹掉较晚那次写的内容
#[test]
fn v14_m6_out_of_order_rollback_is_refused() -> Result {
    let (t, mut e) = sandbox()?;
    let a = e.mods().join("分类/A");
    manifest(
        &e,
        "分类/A",
        json!({"Name":"A","UniqueID":"A","Version":"1.0"}),
    )?;
    put(
        &a,
        &[("i18n/default.json", r#"{"k1":"Hello","k2":"World"}"#)],
    )?;
    let first = e.stage(
        &pkg(&t, &[("A/i18n/zh.json", r#"{"k1":"你好"}"#)])?,
        None,
        Some("uid:A".into()),
    )?;
    let job1 = apply(&mut e, &first)?.job_id;
    let second = e.stage(
        &pkg(&t, &[("A/i18n/zh.json", r#"{"k2":"世界"}"#)])?,
        None,
        Some("uid:A".into()),
    )?;
    let job2 = apply(&mut e, &second)?.job_id;
    let zh = a.join("i18n/zh.json");
    assert_eq!(jsonc::read(&zh)?, json!({"k1":"你好","k2":"世界"}));
    // 先撤较早那次：拒绝，内容不动
    let err = e
        .rollback_job(JobIdPayload {
            job_id: job1.clone(),
        })
        .expect_err("应拒绝乱序撤销");
    assert_eq!(err.error, "ROLLBACK_ORDER");
    assert!(
        err.message.contains("先在「后悔药」里撤销那一次"),
        "{}",
        err.message
    );
    assert_eq!(jsonc::read(&zh)?["k2"], "世界");
    // 按顺序撤：先较晚、再较早
    e.rollback_job(JobIdPayload { job_id: job2 })?;
    assert_eq!(jsonc::read(&zh)?, json!({"k1":"你好"}));
    e.rollback_job(JobIdPayload { job_id: job1 })?;
    assert!(!zh.exists());
    Ok(())
}

// ─────────────────────────── M7 ───────────────────────────

/// M7：uid→nexus 键迁移只迁主组件；非主组件旧键上的暂缓不会让整套被暂缓
#[test]
fn v14_m7_only_primary_uid_key_migrates() -> Result {
    let (_t, mut e) = sandbox()?;
    for (name, uid) in [("Main", "Main"), ("Extra", "Main.Extra")] {
        manifest(
            &e,
            &format!("分类/Pack/{name}"),
            json!({"Name":name,"UniqueID":uid,"Version":"1.0","UpdateKeys":["Nexus:123"]}),
        )?;
    }
    let s = e.suite("nexus:123")?;
    assert_eq!(s.component_count, 2);
    let primary = s.primary_unique_id.clone();
    let other = s
        .components
        .iter()
        .find(|c| c.unique_id != primary)
        .unwrap()
        .unique_id
        .clone();
    // 非主组件以前单独成套时留下的暂缓、标签、备注
    e.db.put("deferred_suites", &format!("uid:{other}"), &true)?;
    e.db.put("suite_tags", &format!("uid:{other}"), &vec!["汉化"])?;
    e.db.put("suite_notes", &format!("uid:{other}"), &"独立汉化的备注")?;
    // 主组件的旧标签
    e.db.put("suite_tags", &format!("uid:{primary}"), &vec!["主"])?;
    e.invalidate_library();
    let s = e.suite("nexus:123")?;
    assert!(
        !s.deferred_until_translation,
        "不该因为非主组件旧键整套暂缓"
    );
    assert_eq!(s.tags, vec!["主".to_string()]);
    assert!(e
        .db
        .get::<bool>("deferred_suites", &format!("uid:{other}"))?
        .is_some());
    assert!(e
        .db
        .get::<Vec<String>>("suite_tags", &format!("uid:{primary}"))?
        .is_none());
    Ok(())
}

// ─────────────────────────── M8 + 批量撤销 ───────────────────────────

fn dep_item(i: usize, s: &StagingItem) -> (usize, StagingItem, &'static str) {
    (i, s.clone(), "已下载并装好")
}
fn dep_results(n: usize) -> InstallMissingDepsResponse {
    InstallMissingDepsResponse {
        results: (0..n)
            .map(|i| MissingDepInstallResult {
                key: format!("k{i}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

/// M8：一批前置装成一个事务，整体撤销能把这一批都撤掉
#[test]
fn v14_m8_missing_deps_install_as_one_job() -> Result {
    let (t, mut e) = sandbox()?;
    fs::create_dir_all(e.mods().join("前置"))?;
    let x = e.stage(
        &pkg(
            &t,
            &[(
                "X/manifest.json",
                r#"{"Name":"X","UniqueID":"X","Version":"1.0"}"#,
            )],
        )?,
        Some("前置".into()),
        None,
    )?;
    let y = e.stage(
        &pkg(
            &t,
            &[(
                "Y/manifest.json",
                r#"{"Name":"Y","UniqueID":"Y","Version":"1.0"}"#,
            )],
        )?,
        Some("前置".into()),
        None,
    )?;
    let mut r = dep_results(2);
    e.install_staged_deps(&[dep_item(0, &x), dep_item(1, &y)], &mut r)?;
    assert_eq!(r.installed_count, 2);
    assert_eq!(r.job_ids.len(), 1, "一批前置应是一个事务");
    assert_eq!(r.job_id, r.job_ids.first().cloned());
    assert!(r.results.iter().all(|x| x.status == "installed"));
    assert!(e.mods().join("前置/X/manifest.json").is_file());
    assert!(e.mods().join("前置/Y/manifest.json").is_file());
    let out = e.rollback_jobs(RollbackJobsRequest {
        job_ids: r.job_ids.clone(),
    })?;
    assert_eq!(out.rolled_back.len(), 1);
    assert!(out.failed_job_id.is_none());
    assert!(!e.mods().join("前置/X").exists());
    assert!(!e.mods().join("前置/Y").exists());
    Ok(())
}

/// M8：整批组装失败退回逐项装时会有多个事务；`rollback_jobs` 从晚到早一起撤掉（同一组件也不乱序）
#[test]
fn v14_m8_fallback_jobs_roll_back_together() -> Result {
    let (t, mut e) = sandbox()?;
    fs::create_dir_all(e.mods().join("前置"))?;
    // 两个包都装到同一组件：整批会因“多个压缩包将覆盖同一组件”失败，退回逐项
    let a = e.stage(
        &pkg(
            &t,
            &[(
                "Z/manifest.json",
                r#"{"Name":"Z","UniqueID":"Z","Version":"1.0"}"#,
            )],
        )?,
        Some("前置".into()),
        None,
    )?;
    let b = e.stage(
        &pkg(
            &t,
            &[(
                "Z/manifest.json",
                r#"{"Name":"Z","UniqueID":"Z","Version":"1.1"}"#,
            )],
        )?,
        Some("前置".into()),
        None,
    )?;
    let mut r = dep_results(2);
    e.install_staged_deps(&[dep_item(0, &a), dep_item(1, &b)], &mut r)?;
    assert_eq!(r.job_ids.len(), 2, "{:?}", r.results);
    assert!(r.job_id.is_none());
    assert!(e.mods().join("前置/Z/manifest.json").is_file());
    // 按传入顺序（先早后晚）也能撤：内部会从最晚的开始
    let out = e.rollback_jobs(RollbackJobsRequest {
        job_ids: r.job_ids.clone(),
    })?;
    assert_eq!(out.rolled_back.len(), 2, "{}", out.message);
    assert!(!e.mods().join("前置/Z").exists());
    // 再撤一次：都已撤销，跳过
    let again = e.rollback_jobs(RollbackJobsRequest {
        job_ids: r.job_ids.clone(),
    })?;
    assert_eq!(again.already_undone.len(), 2);
    Ok(())
}

/// 游戏开着时这一批一个都不装，都标成失败、留在暂存区
#[test]
fn v14_m8_game_running_installs_nothing() -> Result {
    let (t, mut e) = sandbox()?;
    fs::create_dir_all(e.mods().join("前置"))?;
    let x = e.stage(
        &pkg(
            &t,
            &[(
                "X/manifest.json",
                r#"{"Name":"X","UniqueID":"X","Version":"1.0"}"#,
            )],
        )?,
        Some("前置".into()),
        None,
    )?;
    e.game_running = || true;
    let mut r = dep_results(1);
    e.install_staged_deps(&[dep_item(0, &x)], &mut r)?;
    assert_eq!(r.failed_count, 1);
    assert!(r.job_ids.is_empty());
    assert!(!e.mods().join("前置/X").exists());
    Ok(())
}

// ─────────────────────────── Q5 ───────────────────────────

#[test]
fn v14_q5_verbatim_paths() {
    assert_eq!(
        verbatim(r"C:\Games\Mods\A\notes.").as_deref(),
        Some(r"\\?\C:\Games\Mods\A\notes.")
    );
    assert_eq!(
        verbatim("D:/steam/Mods/x/data /a.json").as_deref(),
        Some(r"\\?\D:\steam\Mods\x\data \a.json")
    );
    assert_eq!(
        verbatim(r"\\nas\share\Mods\a.").as_deref(),
        Some(r"\\?\UNC\nas\share\Mods\a.")
    );
    assert_eq!(verbatim(r"C:\a\\b\").as_deref(), Some(r"\\?\C:\a\b"));
    assert!(verbatim(r"\\?\C:\a").is_none());
    assert!(verbatim(r"relative\a").is_none());
    assert!(verbatim(r"C:\a\..\b").is_none());
    assert!(verbatim(r"\\nas").is_none());
    // 本机已有文件名：结尾的点和空格放行，其余规则不变
    assert!(leaf_existing("notes.").is_ok());
    assert!(leaf_existing("data ").is_ok());
    assert!(leaf("notes.").is_err());
    for bad in [
        "", ".", "..", "...", " . ", "a/b", "a:b", "con", "CON.txt", "nul ",
    ] {
        assert!(leaf_existing(bad).is_err(), "{bad:?}");
    }
}

/// Q5：组件里有以 `.` 或空格结尾的历史文件名时，覆盖安装的备份和撤销都能处理，文件原样找回
#[test]
fn v14_q5_trailing_dot_files_survive_backup_and_rollback() -> Result {
    let (t, mut e) = sandbox()?;
    let a = e.mods().join("分类/A");
    manifest(
        &e,
        "分类/A",
        json!({"Name":"A","UniqueID":"A","Version":"1.0"}),
    )?;
    put(
        &a,
        &[
            ("assets/old name.", "旧文件"),
            ("data /save.json", "{\"x\":1}"),
            ("i18n/default.json", r#"{"k":"Hello"}"#),
        ],
    )?;
    // 覆盖汉化：会复制整个旧目录（copy_tree）再备份（zip_tree）
    let i = e.stage(
        &pkg(&t, &[("A/i18n/zh.json", r#"{"k":"你好"}"#)])?,
        None,
        Some("uid:A".into()),
    )?;
    let job = apply(&mut e, &i)?.job_id;
    assert_eq!(
        fs::read_to_string(long_path(&a.join("assets/old name.")))?,
        "旧文件"
    );
    // 本体更新：新包没有这些文件，备份里有；撤销时从备份还原（extract_backup）
    let j = e.stage(
        &pkg(
            &t,
            &[
                (
                    "A/manifest.json",
                    r#"{"Name":"A","UniqueID":"A","Version":"2.0"}"#,
                ),
                ("A/assets/new.png", "新图"),
            ],
        )?,
        None,
        Some("uid:A".into()),
    )?;
    let job2 = apply(&mut e, &j)?.job_id;
    e.rollback_job(JobIdPayload { job_id: job2 })?;
    assert_eq!(
        fs::read_to_string(long_path(&a.join("assets/old name.")))?,
        "旧文件"
    );
    assert_eq!(
        fs::read_to_string(long_path(&a.join("data /save.json")))?,
        "{\"x\":1}"
    );
    e.rollback_job(JobIdPayload { job_id: job })?;
    assert!(!long_path(&a.join("i18n/zh.json")).exists());
    assert_eq!(
        fs::read_to_string(long_path(&a.join("assets/old name.")))?,
        "旧文件"
    );
    // 校验 Mods 根下未残留 .sdv-mm-* 临时目录
    let residues: Vec<_> = fs::read_dir(long_path(e.mods()))?
        .flatten()
        .map(|x| txt(x.file_name()))
        .filter(|n| n.starts_with(".sdv-mm-"))
        .collect();
    assert!(residues.is_empty(), "存在残留临时目录: {residues:?}");
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

/// Q5：真处理不了的文件名（设备名）明确点名是哪个文件，且不影响别的组件
#[test]
fn v14_q5_unhandled_name_is_reported_by_file() -> Result {
    let t = tempfile::tempdir()?;
    let src = t.path().join("src");
    put(&src, &[("ok.txt", "1"), ("sub/aux.txt", "2")])?;
    let err = staging::copy_tree(&src, &t.path().join("dst")).expect_err("设备名应拒绝");
    assert!(err.message.contains("sub/aux.txt"), "{}", err.message);
    assert_eq!(err.details.as_ref().unwrap()["file"], "sub/aux.txt");
    // zip_tree 与 copy_tree / extract_backup 对称：同样按文件点名拒绝设备名，避免本体更新写入无法回滚的备份
    let zerr =
        staging::zip_tree(&src, &t.path().join("bad.zip")).expect_err("zip_tree 应拒绝设备名");
    assert_eq!(zerr.error, "PATH_TRAVERSAL");
    assert!(zerr.message.contains("sub/aux.txt"), "{}", zerr.message);
    assert_eq!(zerr.details.as_ref().unwrap()["file"], "sub/aux.txt");
    assert!(!t.path().join("bad.zip").exists());
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

/// Q5：模组目录内含 `notes.` 和 `data \x.json` 时扫描不报错，两个文件都计入磁盘大小，尾随空格目录未被跳过
#[test]
fn v14_q5_scan_counts_trailing_dot_and_space_entries() -> Result {
    let (t, mut e) = sandbox()?;
    let a = e.mods().join("分类/A");
    let m_body = json!({"Name":"A","UniqueID":"A","Version":"1.0"}).to_string();
    let notes_body = "player-notes";
    let x_body = r#"{"msg":"直改可见中文"}"#;
    file(a.join("manifest.json"), &m_body)?;
    put(&a, &[("notes.", notes_body), ("data /x.json", x_body)])?;

    // 验证磁盘上确为原始名称（尾随点和尾随空格未被截断）
    let top_names: Vec<String> = fs::read_dir(long_path(&a))?
        .flatten()
        .map(|d| txt(d.file_name()))
        .collect();
    assert!(top_names.iter().any(|n| n == "notes."), "{top_names:?}");
    assert!(top_names.iter().any(|n| n == "data "), "{top_names:?}");

    let resp = e.scan_mods(Default::default())?;
    assert_eq!(resp.overview.counts.total_suites, 1);
    let s = e.suite("uid:A")?;
    let expected_bytes = (m_body.len() + notes_body.len() + x_body.len()) as u64;
    assert_eq!(
        s.disk_bytes, expected_bytes,
        "两个特殊文件名均应计入组件体积"
    );
    assert!(
        s.components[0].cjk_visible_json && s.direct_cn_risk,
        "尾随空格目录 data /x.json 内的可见中文应被扫描识别"
    );

    // 验证 direct_cn_loss 遍历含尾随点和空格目录时不报错，并准确指出将被冲掉的中文文件
    let new_dir = t.path().join("new_pkg");
    put(
        &new_dir,
        &[(
            "manifest.json",
            r#"{"Name":"A","UniqueID":"A","Version":"2.0"}"#,
        )],
    )?;
    let lost = staging::direct_cn_loss(&a, &new_dir, "merge_missing")?;
    assert_eq!(lost, vec!["data /x.json".to_string()]);
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

/// Q5：旧模组顶层有 `notes.` 和 `data ` 时，同版本替换暂存与内容守卫不报 PATH_TRAVERSAL
#[test]
fn v14_q5_same_version_replace_with_trailing_top_level_no_traversal() -> Result {
    let (t, mut e) = sandbox()?;
    let a = e.mods().join("分类/A");
    manifest(
        &e,
        "分类/A",
        json!({"Name":"A","UniqueID":"A","Version":"1.0"}),
    )?;
    put(
        &a,
        &[
            ("content.json", r#"{"Format":"2.0","Changes":[]}"#),
            ("assets/pic.png", "png"),
            ("notes.", "顶层尾随点文件"),
            ("data /x.json", r#"{"a":1}"#),
        ],
    )?;

    // missing_top_level 自身遇到同构目录应返回 None，不报 PATH_TRAVERSAL
    assert_eq!(staging::missing_top_level(&a, &a)?, None);

    // 同版本（1.0）多文件新包缺少旧顶层 notes. / data 时，暂存应进入 needs_review，而非报 PATH_TRAVERSAL
    let same_ver_zip = pkg(
        &t,
        &[
            (
                "A/manifest.json",
                r#"{"Name":"A","UniqueID":"A","Version":"1.0"}"#,
            ),
            ("A/content.json", r#"{"Format":"2.0","Changes":[]}"#),
            ("A/assets/pic.png", "png2"),
        ],
    )?;
    let staged = e.stage(&same_ver_zip, None, None)?;
    assert_eq!(staged.status, "needs_review");
    let note = staged.conflict_note.as_deref().unwrap_or_default();
    assert!(
        note.contains("新包缺少原组件的"),
        "应提示缺少原组件顶层项而非越界报错: {note}"
    );

    // 同版本双文件直改覆盖包（manifest.json + content.json）可正常安装并保留 notes. 与 data /x.json
    let direct_zip = pkg(
        &t,
        &[
            (
                "A/manifest.json",
                r#"{"Name":"A","UniqueID":"A","Version":"1.0"}"#,
            ),
            ("A/content.json", r#"{"Format":"2.0","Changes":[]}"#),
        ],
    )?;
    let direct_item = e.stage(&direct_zip, None, None)?;
    assert_eq!(direct_item.role, "overlay_translation");
    assert_eq!(direct_item.status, "ready");
    apply(&mut e, &direct_item)?;
    assert_eq!(
        fs::read_to_string(long_path(&a.join("notes.")))?,
        "顶层尾随点文件"
    );
    assert_eq!(
        fs::read_to_string(long_path(&a.join("data /x.json")))?,
        r#"{"a":1}"#
    );
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

/// Q5（排查项 5）：卸载到回收站、从回收站找回、永久清除（含组件内与组件目录名自身的尾随点/空格）均不报错
#[test]
fn v14_q5_trash_uninstall_restore_and_purge() -> Result {
    let (t, mut e) = sandbox()?;
    let a = e.mods().join("分类/A");
    manifest(
        &e,
        "分类/A",
        json!({"Name":"A","UniqueID":"A","Version":"1.0"}),
    )?;
    put(&a, &[("notes.", "备注"), ("data /x.json", r#"{"v":1}"#)])?;

    // 组件目录自身带尾随空格
    let b = e.mods().join("分类/B ");
    manifest(
        &e,
        "分类/B ",
        json!({"Name":"B","UniqueID":"B","Version":"1.0"}),
    )?;
    put(&b, &[("readme.", "说明")])?;

    // 1. 卸载到回收站
    e.uninstall_suites(UninstallRequest {
        suite_keys: vec!["uid:A".into(), "uid:B".into()],
        include_orphan_translations: false,
        ..Default::default()
    })?;
    assert!(!long_path(&a).exists());
    assert!(!long_path(&b).exists());
    let trash = e.list_trash()?;
    assert_eq!(trash.len(), 2);

    // 2. 从回收站找回 A，核对特殊文件原样还在
    let ta = trash.iter().find(|x| x.suite_key == "uid:A").unwrap();
    e.restore_trash(TrashIdPayload {
        trash_id: ta.trash_id.clone(),
    })?;
    assert_eq!(fs::read_to_string(long_path(&a.join("notes.")))?, "备注");
    assert_eq!(
        fs::read_to_string(long_path(&a.join("data /x.json")))?,
        r#"{"v":1}"#
    );

    // 3. 再次卸载 A，并永久清除 A 与 B（验证 purge_trash 的长路径递归删除不报 os error 2/3，且被清除目录不残留）
    e.uninstall_suites(UninstallRequest {
        suite_keys: vec!["uid:A".into()],
        include_orphan_translations: false,
        ..Default::default()
    })?;
    let to_purge = e.list_trash()?;
    assert_eq!(to_purge.len(), 2);
    for item in &to_purge {
        e.purge_trash(TrashIdPayload {
            trash_id: item.trash_id.clone(),
        })?;
        assert!(
            !long_path(&e.root.join("trash").join(&item.trash_id)).exists(),
            "已永久清除的回收站目录不应残留: {}",
            item.trash_id
        );
    }
    assert!(e.list_trash()?.is_empty());
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

/// Q5（排查项 5）：启停切换与闪退二分排查在含尾随点/空格文件及目录名时正常运作
#[test]
fn v14_q5_toggle_and_bisect_with_trailing_names() -> Result {
    let (t, mut e) = sandbox()?;
    let a = e.mods().join("分类/A ");
    manifest(
        &e,
        "分类/A ",
        json!({"Name":"A","UniqueID":"A","Version":"1.0"}),
    )?;
    put(&a, &[("notes.", "留存"), ("data /x.json", "{}")])?;
    manifest(
        &e,
        "分类/B",
        json!({"Name":"B","UniqueID":"B","Version":"1.0"}),
    )?;

    // 启停切换：分类/A  -> 分类/.A  -> 分类/A
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["uid:A".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert!(!long_path(&a).exists());
    assert!(long_path(&e.mods().join("分类/.A ")).is_dir());

    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["uid:A".into()],
        enable: true,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert_eq!(fs::read_to_string(long_path(&a.join("notes.")))?, "留存");

    // 闪退二分排查：启动、回答一轮、收尾恢复
    let st = e.bisect_start(BisectStartRequest {
        symptom: "launch_crash".into(),
        scope: "all".into(),
        recent_days: None,
    })?;
    assert_eq!(st.total_units, 2);
    e.bisect_answer(BisectAnswerRequest {
        answer: "bad".into(),
    })?;
    let fin = e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    assert!(fin.skipped_paths.is_empty());
    assert_eq!(fs::read_to_string(long_path(&a.join("notes.")))?, "留存");
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

/// Q5（排查项 5）：批量自动安装遇到设备名 `aux.txt` 时明确点名报错、不残留临时目录，同一批其他模组照常装上
#[test]
fn v14_q5_batch_auto_install_names_aux_and_installs_others() -> Result {
    let (t, mut e) = sandbox()?;
    let bad = e.mods().join("分类/Bad");
    manifest(
        &e,
        "分类/Bad",
        json!({"Name":"Bad","UniqueID":"Bad","Version":"1.0"}),
    )?;
    put(
        &bad,
        &[
            ("i18n/default.json", r#"{"k":"Hi"}"#),
            ("sub/aux.txt", "device"),
        ],
    )?;

    let good = e.mods().join("分类/Good");
    manifest(
        &e,
        "分类/Good",
        json!({"Name":"Good","UniqueID":"Good","Version":"1.0"}),
    )?;
    put(
        &good,
        &[
            ("i18n/default.json", r#"{"k":"Hi"}"#),
            ("notes.", "保留"),
            ("data /x.json", r#"{"n":1}"#),
        ],
    )?;

    // Bad 做本体更新（走 zip_tree 备份），Good 做覆盖汉化（走 zip_tree + copy_tree）
    let s_bad = e.stage(
        &pkg(
            &t,
            &[
                (
                    "Bad/manifest.json",
                    r#"{"Name":"Bad","UniqueID":"Bad","Version":"2.0"}"#,
                ),
                ("Bad/assets/a.png", "img"),
            ],
        )?,
        None,
        Some("uid:Bad".into()),
    )?;
    let s_good = e.stage(
        &pkg(&t, &[("Good/i18n/zh.json", r#"{"k":"你好"}"#)])?,
        None,
        Some("uid:Good".into()),
    )?;

    let out = e.install_auto_items(
        vec![s_good.stage_id.clone(), s_bad.stage_id.clone()],
        "merge_missing",
    )?;
    assert_eq!(out.installed_count, 1);
    assert_eq!(out.failures.len(), 1);
    let (failed_item, err) = &out.failures[0];
    assert_eq!(failed_item.stage_id, s_bad.stage_id);
    assert!(err.message.contains("sub/aux.txt"), "{}", err.message);
    assert_eq!(jsonc::read(good.join("i18n/zh.json"))?["k"], "你好");
    assert_eq!(fs::read_to_string(long_path(&good.join("notes.")))?, "保留");

    // 整批失败回退时创建的 .sdv-mm-* 临时目录（内含 Good 的 notes. 与 data ）必须已被彻底清掉
    let residues: Vec<_> = fs::read_dir(long_path(e.mods()))?
        .flatten()
        .map(|x| txt(x.file_name()))
        .filter(|n| n.starts_with(".sdv-mm-"))
        .collect();
    assert!(residues.is_empty(), "回退后不应残留临时目录: {residues:?}");
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

/// Q5（排查项 5）：翻译金库快照与 NPC 换装列表遇到尾随点/空格文件时不报错，坏贴图跳过、正常候选照常生成
#[test]
fn v14_q5_vault_snapshot_and_npc_look_skip_trailing_files_cleanly() -> Result {
    let (t, mut e) = sandbox()?;
    let png = crate::npc::encode_rgba_png(128, 192, &vec![200u8; 128 * 192 * 4])?;

    // 美化包 1：含正常贴图 + 尾随点文件 + 尾随空格目录 + 指向尾随点贴图的无效补丁，以及 i18n/notes.
    let p1 = e.mods().join("美化/Pack1");
    manifest(
        &e,
        "美化/Pack1",
        json!({
            "Name": "美化包一",
            "UniqueID": "Test.Pack1",
            "Version": "1.0",
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        }),
    )?;
    file(p1.join("assets/Abigail.png"), &png)?;
    file(p1.join("assets/Haley.png."), &png)?;
    put(
        &p1,
        &[
            ("notes.", "说明"),
            ("data /x.json", r#"{"a":1}"#),
            ("i18n/zh.json", r#"{"title":"一"}"#),
            ("i18n/notes.", "词典目录杂项"),
            (
                "content.json",
                r#"{
                    "Format": "2.0.0",
                    "Changes": [
                        { "Action": "Load", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail.png" },
                        { "Action": "Load", "Target": "Portraits/Haley", "FromFile": "assets/Haley.png." }
                    ]
                }"#,
            ),
        ],
    )?;

    // 美化包 2：给 Abigail 提供第二套候选，使其成为可切换角色
    let p2 = e.mods().join("美化/Pack2");
    manifest(
        &e,
        "美化/Pack2",
        json!({
            "Name": "美化包二",
            "UniqueID": "Test.Pack2",
            "Version": "1.0",
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        }),
    )?;
    file(p2.join("assets/Abigail.png"), &png)?;
    put(
        &p2,
        &[(
            "content.json",
            r#"{
                "Format": "2.0.0",
                "Changes": [
                    { "Action": "Load", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail.png" }
                ]
            }"#,
        )],
    )?;

    // 1. 翻译金库快照：i18n/ 下含 notes. 时复制与统计体积不报错
    let snap = e.create_vault_snapshot(VaultSnapshotRequest {
        label: "Q5金库快照".into(),
    })?;
    assert!(snap.file_count >= 3);

    // 2. NPC 外观换装：安装内置模组、汇总与候选查询均不报错，Haley 的坏贴图被安全跳过，Abigail 两套正常列出
    e.install_npc_look_mod()?;
    let summary = e.get_npc_look_summary()?;
    assert_eq!(summary.switchable_npc_count, 1);
    let cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Abigail".into(),
    })?;
    assert_eq!(cand.portrait.options.len(), 2);
    let _ = fs::remove_dir_all(long_path(t.path()));
    Ok(())
}

// ─────────────────────────── 计数口径与直改标记 ───────────────────────────

/// 「只看有问题的」不再包含扫描阶段的直改中文候选
#[test]
fn v14_direct_cn_candidates_are_not_issues() -> Result {
    let (_t, mut e) = sandbox()?;
    manifest(
        &e,
        "分类/LBX",
        json!({"Name":"LBX","Author":"Dev","UniqueID":"LBX","Version":"1.0"}),
    )?;
    put(
        &e.mods().join("分类/LBX"),
        &[("i18n/default.json", r#"{"k":"你好呀，这是中文"}"#)],
    )?;
    let s = e.suite("uid:LBX")?;
    assert!(s.direct_cn_risk);
    let issues = e.list_suites(SuiteQuery {
        has_issues_only: Some(true),
        ..Default::default()
    })?;
    assert!(issues.items.iter().all(|x| x.suite_key != "uid:LBX"));
    let o = e.get_overview()?;
    assert_eq!(
        o.categories
            .iter()
            .find(|c| c.name == "分类")
            .unwrap()
            .issues,
        0
    );
    Ok(())
}

// ─────────────────────────── 二分排查 ───────────────────────────

const CP: &str = "Pathoschild.ContentPatcher";
/// 框架 CP + 两个内容包 + 依赖 Lib 的 Tool + 独立的 Solo、Bad；SMAPI 自带组件；用户本来就停着的 Off
fn bisect_mods(e: &Engine) -> Result {
    manifest(
        e,
        "框架/ContentPatcher",
        json!({"Name":"Content Patcher","UniqueID":CP,"Version":"2.9"}),
    )?;
    for name in ["PackA", "PackB"] {
        manifest(
            e,
            &format!("内容/{name}"),
            json!({"Name":name,"UniqueID":name,"Version":"1.0","ContentPackFor":{"UniqueID":CP}}),
        )?;
    }
    manifest(
        e,
        "前置/Lib",
        json!({"Name":"Lib","UniqueID":"Lib","Version":"1.0"}),
    )?;
    manifest(
        e,
        "功能/Tool",
        json!({"Name":"Tool","UniqueID":"Tool","Version":"1.0","Dependencies":[{"UniqueID":"Lib"}]}),
    )?;
    for name in ["Solo", "Bad"] {
        manifest(
            e,
            &format!("功能/{name}"),
            json!({"Name":name,"UniqueID":name,"Version":"1.0"}),
        )?;
    }
    manifest(
        e,
        "功能/.Off",
        json!({"Name":"Off","UniqueID":"Off","Version":"1.0"}),
    )?;
    manifest(
        e,
        "ConsoleCommands",
        json!({"Name":"Console Commands","UniqueID":"SMAPI.ConsoleCommands","Version":"4.1"}),
    )
}
fn save(e: &Engine, folder: &str, body: &str) -> Result {
    let dir = Path::new(&e.cfg.public.saves_dir).join(folder);
    file(
        dir.join("SaveGameInfo"),
        "<Farmer><name>阿明</name><farmName>星露</farmName></Farmer>",
    )?;
    file(dir.join(folder), body)
}
/// 当前每个组件的启用状态（UniqueID → 是否启用）
fn states(e: &mut Engine) -> AppResult<BTreeMap<String, bool>> {
    e.invalidate_library();
    Ok(e.lib()?
        .suites
        .iter()
        .flat_map(|s| &s.components)
        .map(|c| (c.unique_id.clone(), c.enabled))
        .collect())
}
fn assert_deps_consistent(st: &BTreeMap<String, bool>) {
    for (pack, dep) in [("PackA", CP), ("PackB", CP), ("Tool", "Lib")] {
        assert!(!st[pack] || st[dep], "{pack} 开着但 {dep} 停了：{st:?}");
    }
}
fn answer(e: &mut Engine, a: &str) -> AppResult<BisectState> {
    e.bisect_answer(BisectAnswerRequest { answer: a.into() })
}
fn start_all(e: &mut Engine) -> AppResult<BisectState> {
    e.bisect_start(BisectStartRequest {
        symptom: "launch_crash".into(),
        scope: "all".into(),
        recent_days: None,
    })
}

/// 二分排查：开始前备份存档；每轮依赖一致、SMAPI 自带组件和本来停着的不动；找出嫌疑；保持嫌疑停用收尾
#[test]
fn v14_bisect_finds_culprit_with_dependency_closure() -> Result {
    let (_t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    save(&e, "Farm_1", "day 1")?;
    let before = states(&mut e)?;
    let p = e.bisect_preview(Default::default())?;
    assert_eq!(p.all_count, 7, "SMAPI 自带和停用的不算");
    assert_eq!(p.default_scope, "all");
    assert_eq!(p.saves_count, 1);
    assert_eq!(p.builtin_names, vec!["Console Commands".to_string()]);
    let mut st = start_all(&mut e)?;
    assert_eq!(st.save_backups.len(), 1);
    assert_eq!(e.list_save_backups(Default::default())?.len(), 1);
    assert_eq!(st.round_kind.as_deref(), Some("first_half"));
    assert!(st.remaining_rounds_max >= st.remaining_rounds_min);
    let mut rounds = 0;
    while st.status == "testing" {
        let now = states(&mut e)?;
        assert_deps_consistent(&now);
        assert!(now["SMAPI.ConsoleCommands"]);
        assert!(!now["Off"]);
        st = answer(&mut e, if now["Bad"] { "bad" } else { "good" })?;
        rounds += 1;
        assert!(rounds <= 6);
    }
    assert_eq!(st.status, "found");
    assert_eq!(st.suspects[0].suite_key, "uid:Bad");
    assert_eq!(st.history.len(), rounds);
    let report = e.bisect_report()?;
    assert_eq!(report.suspects[0].unit.display_name, "Bad");
    let done = e.bisect_finish(BisectFinishRequest {
        mode: "keep_suspects_disabled".into(),
    })?;
    assert_eq!(done.kept_disabled.len(), 1);
    let after = states(&mut e)?;
    for (k, v) in &before {
        let expect = if k == "Bad" { false } else { *v };
        assert_eq!(after[k], expect, "{k}");
    }
    assert!(e.bisect_status()?.is_none());
    Ok(())
}

/// 保持嫌疑停用时，依赖它的模组一起停，不会留下“前置停了、内容包还开着”
#[test]
fn v14_bisect_keep_suspect_disables_its_dependents() -> Result {
    let (_t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    let mut st = start_all(&mut e)?;
    while st.status == "testing" {
        let now = states(&mut e)?;
        st = answer(&mut e, if now["Lib"] { "bad" } else { "good" })?;
    }
    assert_eq!(st.suspects[0].suite_key, "uid:Lib");
    let done = e.bisect_finish(BisectFinishRequest {
        mode: "keep_suspects_disabled".into(),
    })?;
    let names: Vec<_> = done
        .kept_disabled
        .iter()
        .map(|x| x.display_name.as_str())
        .collect();
    assert_eq!(names, ["Lib", "Tool"]);
    let after = states(&mut e)?;
    assert!(!after["Lib"] && !after["Tool"] && after["Solo"]);
    Ok(())
}

/// 中止并恢复原样：哪怕在半路，也恢复到开始时的启用状态（本来停着的仍停着）
#[test]
fn v14_bisect_abort_restores_exact_state() -> Result {
    let (_t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    let before = states(&mut e)?;
    start_all(&mut e)?;
    answer(&mut e, "good")?;
    assert_ne!(states(&mut e)?, before);
    let done = e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    assert!(done.restored_count > 0);
    assert!(done.job_id.is_some());
    assert_eq!(states(&mut e)?, before);
    assert!(e.bisect_status()?.is_none());
    // 没结果时不能“保持嫌疑停用”
    start_all(&mut e)?;
    assert!(e
        .bisect_finish(BisectFinishRequest {
            mode: "keep_suspects_disabled".into()
        })
        .is_err());
    Ok(())
}

/// 管家重启后能接着排查；启用状态被打乱时提示并能重新应用
#[test]
fn v14_bisect_resumes_after_restart() -> Result {
    let (_t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    let before = states(&mut e)?;
    start_all(&mut e)?;
    let st = answer(&mut e, "good")?;
    assert_eq!(st.round_kind.as_deref(), Some("second_half"));
    let expected = states(&mut e)?;
    let (root, cfg, logs) = (e.root.clone(), e.cfg.clone(), e.logs.clone());
    drop(e);
    let mut e = Engine::open(root, cfg, logs)?;
    e.game_running = || false;
    let st = e.bisect_status()?.expect("重启后应能读到进行中的排查");
    assert_eq!(st.round_number, 2);
    assert_eq!(st.round_kind.as_deref(), Some("second_half"));
    assert!(!st.state_mismatch);
    assert_eq!(states(&mut e)?, expected);
    // 有人在排查途中手动启用了模组：提示不一致，“重新应用”恢复本轮该有的状态
    let off = expected
        .iter()
        .find(|(k, on)| !**on && k.as_str() != "Off")
        .unwrap()
        .0
        .clone();
    let c = e.component(&off)?;
    e.perform(&[ops::toggle_path(&c, true)?], false, "toggle", None)?;
    assert!(e.bisect_status()?.unwrap().state_mismatch);
    let st = answer(&mut e, "reapply")?;
    assert!(!st.state_mismatch);
    assert_eq!(states(&mut e)?, expected);
    e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    assert_eq!(states(&mut e)?, before);
    Ok(())
}

/// 「说不准」这轮不算；本轮之后的游戏退出判断会带进状态和历史
#[test]
fn v14_bisect_skip_and_exit_verdict() -> Result {
    let (_t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    let st = start_all(&mut e)?;
    assert!(st.last_exit.is_none());
    let mid = states(&mut e)?;
    let st = answer(&mut e, "skip")?;
    assert_eq!(st.round_number, 1);
    assert_eq!(states(&mut e)?, mid);
    // 模拟这轮启动后闪退
    let v = GameExitVerdict {
        exit_id: "x".into(),
        kind: "crash".into(),
        title_zh: "游戏闪退了".into(),
        launched_at: now(),
        ..Default::default()
    };
    write_json(&e.root.join("last_game_exit.json"), &v)?;
    let st = e.bisect_status()?.unwrap();
    assert_eq!(st.last_exit.as_ref().unwrap().kind, "crash");
    let st = answer(&mut e, "bad")?;
    assert_eq!(st.history.len(), 2);
    assert_eq!(st.history[0].answer, "skip");
    assert_eq!(st.history[1].verdict_kind.as_deref(), Some("crash"));
    // 新的一轮还没启动过：不再带上一轮的判断
    assert!(st.last_exit.is_none());
    Ok(())
}

/// 排查期间存档被改：提示，并能恢复到排查前的备份
#[test]
fn bisect_before_first_save_does_not_create_saves_directory() -> Result {
    let (tmp, mut e) = sandbox()?;
    bisect_mods(&e)?;
    let missing = tmp.path().join("first-launch/Saves");
    e.cfg.public.saves_dir = txt(&missing);
    assert_eq!(e.bisect_preview(Default::default())?.saves_count, 0);
    start_all(&mut e)?;
    assert!(!missing.exists());
    Ok(())
}

#[test]
fn v14_bisect_detects_and_restores_changed_saves() -> Result {
    let (_t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    save(&e, "Farm_1", "day 1")?;
    // 非 UTF-8 元数据无法展示，仍需在排查前备份，且能识别后续变化。
    file(
        e.save_path("Farm_1")?.join("SaveGameInfo"),
        [0xff, 0xfe, 0xff],
    )?;
    assert!(e.list_saves()?.is_empty());
    assert_eq!(e.bisect_preview(Default::default())?.saves_count, 1);
    start_all(&mut e)?;
    assert!(e.bisect_status()?.unwrap().saves_changed.is_empty());
    let f = Path::new(&e.cfg.public.saves_dir).join("Farm_1/Farm_1");
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(&f, "day 2 —— 排查时在游戏里睡觉了")?;
    let st = e.bisect_status()?.unwrap();
    assert_eq!(st.saves_changed, vec!["Farm_1".to_string()]);
    let st = e.bisect_restore_saves()?;
    assert!(st.saves_changed.is_empty());
    assert_eq!(fs::read_to_string(&f)?, "day 1");
    Ok(())
}

/// 两半单独都正常：如实报告两组
#[test]
fn v14_bisect_reports_conflict_between_halves() -> Result {
    let (_t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    let mut st = start_all(&mut e)?;
    let first: Vec<String> = st.testing.iter().map(|x| x.display_name.clone()).collect();
    let second: Vec<String> = st.paused.iter().map(|x| x.display_name.clone()).collect();
    // 第一半里挑一个、第二半里挑一个，同时开着才出问题
    let (x, y) = (first[0].clone(), second[0].clone());
    while st.status == "testing" {
        let now = states(&mut e)?;
        let on =
            |n: &str| now.get(n).copied().unwrap_or(false) || (n == "Content Patcher" && now[CP]);
        st = answer(&mut e, if on(&x) && on(&y) { "bad" } else { "good" })?;
    }
    assert_eq!(st.status, "conflict");
    assert!(!st.conflict_a.is_empty() && !st.conflict_b.is_empty());
    Ok(())
}

/// 「最近 N 天新装或更新的」：有安装记录时默认选它，范围只含这些
#[test]
fn v14_bisect_recent_scope_uses_install_records() -> Result {
    let (t, mut e) = sandbox()?;
    bisect_mods(&e)?;
    assert_eq!(e.bisect_preview(Default::default())?.recent_count, 0);
    assert!(e
        .bisect_start(BisectStartRequest {
            symptom: "save_crash".into(),
            scope: "recent".into(),
            recent_days: Some(7),
        })
        .is_err());
    let i = e.stage(
        &pkg(
            &t,
            &[(
                "New/manifest.json",
                r#"{"Name":"New","UniqueID":"New","Version":"1.0"}"#,
            )],
        )?,
        Some("功能".into()),
        None,
    )?;
    apply(&mut e, &i)?;
    let p = e.bisect_preview(Default::default())?;
    assert_eq!(p.recent_count, 1);
    assert_eq!(p.default_scope, "recent");
    assert_eq!(p.recent_names, vec!["New".to_string()]);
    let st = e.bisect_start(BisectStartRequest {
        symptom: "save_crash".into(),
        scope: "recent".into(),
        recent_days: Some(7),
    })?;
    assert_eq!(st.candidate_count, 1);
    assert_eq!(st.round_kind.as_deref(), Some("confirm"));
    // 只停 New 也还出问题：如实说范围里找不到
    let st = answer(&mut e, "bad")?;
    assert_eq!(st.status, "not_in_scope");
    Ok(())
}

/// 解压外部压缩包遇到 `sub/aux.txt` 等非法文件名时明确点名该文件；同一批暂存的正常压缩包照常暂存并安装
#[test]
fn v14_q5_stage_archive_names_aux_and_installs_sibling() -> Result {
    let (t, mut e) = sandbox()?;
    fs::create_dir_all(e.mods().join("功能"))?;

    let raw_zip = |name: &str, entries: &[(&str, &str)]| -> AppResult<PathBuf> {
        let p = t.path().join(name);
        let mut z = zip::ZipWriter::new(fs::File::create_new(&p)?);
        let opts = zip::write::SimpleFileOptions::default();
        for (rel, body) in entries {
            z.start_file(*rel, opts).map_err(staging::archive)?;
            z.write_all(body.as_bytes())?;
        }
        z.finish().map_err(staging::archive)?;
        Ok(p)
    };

    let bad1 = raw_zip(
        "bad1.zip",
        &[
            (
                "BadMod/manifest.json",
                r#"{"Name":"BadMod","UniqueID":"BadMod","Version":"1.0"}"#,
            ),
            ("BadMod/sub/aux.txt", "device"),
        ],
    )?;
    // 单独暂存坏包：报错应为 PATH_TRAVERSAL 且明确点名 BadMod/sub/aux.txt
    let err = e
        .stage_archive_paths(StagePathsRequest {
            paths: vec![txt(&bad1)],
            default_category: Some("功能".into()),
        })
        .expect_err("含设备名的压缩包应拒绝解压");
    assert_eq!(err.error, "PATH_TRAVERSAL");
    assert!(
        err.message.contains("BadMod/sub/aux.txt"),
        "{}",
        err.message
    );
    assert_eq!(err.details.as_ref().unwrap()["file"], "BadMod/sub/aux.txt");

    // 同一批暂存坏包与正常包：坏包发送点名事件，正常包照常暂存并装上
    let bad2 = raw_zip(
        "bad2.zip",
        &[
            (
                "BadMod2/manifest.json",
                r#"{"Name":"BadMod2","UniqueID":"BadMod2","Version":"1.0"}"#,
            ),
            ("BadMod2/sub/aux.txt", "device"),
        ],
    )?;
    let good = raw_zip(
        "good.zip",
        &[(
            "GoodMod/manifest.json",
            r#"{"Name":"GoodMod","UniqueID":"GoodMod","Version":"1.0"}"#,
        )],
    )?;
    e.events.lock().unwrap().clear();
    let staged = e.stage_archive_paths(StagePathsRequest {
        paths: vec![txt(&bad2), txt(&good)],
        default_category: Some("功能".into()),
    })?;
    assert_eq!(staged.len(), 1);
    assert_eq!(staged[0].filename, "good.zip");
    assert!(e.events.lock().unwrap().iter().any(|(k, d)| {
        k == "staging_updated"
            && d.as_ref()
                .is_some_and(|v| v["filename"] == "bad2.zip" && v["error"] == "PATH_TRAVERSAL")
    }));
    apply(&mut e, &staged[0])?;
    assert!(e.mods().join("功能/GoodMod/manifest.json").is_file());
    assert!(!e.mods().join("功能/BadMod2").exists());
    Ok(())
}

/// 父子嵌套 manifest（同套件与跨套件）的批量启停与二分排查：
/// 覆盖同轮一起停用/一起启用、只停父目录、父目录停着时启用子目录、中止排查后精确恢复原样
#[test]
fn v14_nested_manifests_toggle_and_bisect() -> Result {
    let (_t, mut e) = sandbox()?;
    // 1) 同套件父子嵌套：[1]东斯卡普/BusLocations 与 [1]东斯卡普/BusLocations/[BL] Desert
    manifest(
        &e,
        "[1]东斯卡普/BusLocations",
        json!({"Name":"BusLocations","UniqueID":"Esca.BusLocations","Version":"1.0","UpdateKeys":["Nexus:5787"]}),
    )?;
    manifest(
        &e,
        "[1]东斯卡普/BusLocations/[BL] Desert",
        json!({"Name":"[BL] Desert","UniqueID":"Esca.BLDesert","Version":"1.0","UpdateKeys":["Nexus:5787"]}),
    )?;
    // 2) 跨套件父子嵌套：[1]功能性/BetterJunimos 与其子目录下的独立配置向导包
    manifest(
        &e,
        "[1]功能性/BetterJunimos",
        json!({"Name":"BetterJunimos","UniqueID":"HawkFalcon.BetterJunimos","Version":"1.0","UpdateKeys":["Nexus:2221"]}),
    )?;
    manifest(
        &e,
        "[1]功能性/BetterJunimos/[CP] Better Junimos Config Wizard",
        json!({"Name":"[CP] Better Junimos Config Wizard","UniqueID":"HawkFalcon.BJWizard","Version":"1.0"}),
    )?;
    manifest(
        &e,
        "[1]功能性/Solo",
        json!({"Name":"Solo","UniqueID":"Test.Solo","Version":"1.0"}),
    )?;

    // A. 同一轮父子一起停用、一起启用（含同套件与跨套件）
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec![
            "nexus:5787".into(),
            "nexus:2221".into(),
            "uid:HawkFalcon.BJWizard".into(),
        ],
        enable: false,
        cascade_dependents: true,
        dry_run: false,
    })?;
    assert!(e
        .mods()
        .join("[1]东斯卡普/.BusLocations/.[BL] Desert/manifest.json")
        .is_file());
    assert!(e
        .mods()
        .join("[1]功能性/.BetterJunimos/.[CP] Better Junimos Config Wizard/manifest.json")
        .is_file());

    // B. 父目录停着时启用子目录：.BetterJunimos 保持停用，子目录去掉前缀后成功改名，不报错
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["uid:HawkFalcon.BJWizard".into()],
        enable: true,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert!(e
        .mods()
        .join("[1]功能性/.BetterJunimos/[CP] Better Junimos Config Wizard/manifest.json")
        .is_file());

    // 再把其余父子一起恢复启用
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:5787".into(), "nexus:2221".into()],
        enable: true,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert!(e
        .mods()
        .join("[1]东斯卡普/BusLocations/[BL] Desert/manifest.json")
        .is_file());
    assert!(e
        .mods()
        .join("[1]功能性/BetterJunimos/[CP] Better Junimos Config Wizard/manifest.json")
        .is_file());

    // C. 二分排查全流程：父子同轮停用、同轮启用，且能定位到嵌套子组件或中止恢复原样
    let before_all_on = states(&mut e)?;
    let st0 = start_all(&mut e)?;
    assert!(st0.skipped_paths.is_empty(), "{:?}", st0.skipped_paths);
    // 第一轮回答 good 切换到 second_half，强制经历一次一半停用→启用、另一半启用→停用的双向翻转
    let st = answer(&mut e, "good")?;
    assert!(st.skipped_paths.is_empty(), "{:?}", st.skipped_paths);
    let done = e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    assert!(done.skipped_paths.is_empty(), "{:?}", done.skipped_paths);
    assert_eq!(states(&mut e)?, before_all_on);

    // D. 只停父目录后启动二分排查，再中止并恢复原样：子组件不误入候选，且恢复后与开始前完全一致
    e.toggle_mods(ToggleModsRequest {
        target_type: "component".into(),
        targets: vec!["HawkFalcon.BetterJunimos".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert!(e
        .mods()
        .join("[1]功能性/.BetterJunimos/[CP] Better Junimos Config Wizard/manifest.json")
        .is_file());
    let before_parent_off = states(&mut e)?;
    let preview = e.bisect_preview(Default::default())?;
    // 只有 nexus:5787 与 uid:Test.Solo 实际会被 SMAPI 加载；.BetterJunimos 及其子目录均不入候选
    assert_eq!(preview.all_count, 2);
    start_all(&mut e)?;
    answer(&mut e, "good")?;
    let done2 = e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    assert!(done2.skipped_paths.is_empty(), "{:?}", done2.skipped_paths);
    assert_eq!(states(&mut e)?, before_parent_off);
    assert!(e
        .mods()
        .join("[1]功能性/.BetterJunimos/[CP] Better Junimos Config Wizard/manifest.json")
        .is_file());

    // E. 嵌套子组件本身是闪退真凶（两个均启用时）能被二分排查唯一定位，且方案切换与互斥组切换也不报错
    e.toggle_mods(ToggleModsRequest {
        target_type: "component".into(),
        targets: vec!["HawkFalcon.BetterJunimos".into()],
        enable: true,
        cascade_dependents: false,
        dry_run: false,
    })?;
    let prof_on = e.create_profile(CreateProfileRequest {
        name: "全开方案".into(),
        ..Default::default()
    })?;
    let grp = e.save_exclusive_group(SaveExclusiveGroupRequest {
        name: "测试互斥".into(),
        allow_none: true,
        member_suite_keys: vec!["nexus:5787".into(), "uid:Test.Solo".into()],
        ..Default::default()
    })?;
    e.select_exclusive_option(SelectExclusiveOptionRequest {
        group_id: grp.id,
        selected_suite_key: Some("uid:Test.Solo".into()),
        dry_run: false,
    })?;
    assert!(e
        .mods()
        .join("[1]东斯卡普/.BusLocations/.[BL] Desert/manifest.json")
        .is_file());
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_on.id,
        dry_run: false,
    })?;
    assert!(e
        .mods()
        .join("[1]东斯卡普/BusLocations/[BL] Desert/manifest.json")
        .is_file());

    let mut st = start_all(&mut e)?;
    while st.status == "testing" {
        let now = states(&mut e)?;
        let crash = now["HawkFalcon.BetterJunimos"] && now["HawkFalcon.BJWizard"];
        st = answer(&mut e, if crash { "bad" } else { "good" })?;
    }
    assert_eq!(st.status, "found");
    assert_eq!(st.suspects[0].suite_key, "uid:HawkFalcon.BJWizard");
    e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    Ok(())
}
