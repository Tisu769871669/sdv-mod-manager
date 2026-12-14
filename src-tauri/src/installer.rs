use super::*;
use crate::ops::Undo;
struct Action {
    src: PathBuf,
    rel: String,
    overlay: bool,
}
pub fn merge(old: &Value, new: &Value, strategy: &str) -> AppResult<Value> {
    let mut result = new.as_object().ok_or_else(invalid)?.clone();
    for (k, v) in old.as_object().ok_or_else(invalid)? {
        match strategy {
            "merge_missing" => {
                result.entry(k).or_insert_with(|| v.clone());
            }
            "prefer_vault" => {
                result.insert(k.clone(), v.clone());
            }
            "keep_new" => {}
            _ => return Err(invalid()),
        }
    }
    Ok(Value::Object(result))
}
fn preserve(
    old: &Path,
    dst: &Path,
    strategy: &str,
    config: bool,
    r: &mut InstallActionResult,
) -> AppResult<()> {
    if config && old.join("config.json").is_file() {
        fs::copy(old.join("config.json"), dst.join("config.json"))?;
        r.preserved_configs += 1
    }
    if strategy == "keep_new" || !old.join("i18n").is_dir() {
        return Ok(());
    }
    for e in fs::read_dir(old.join("i18n"))? {
        let e = e?;
        if !re!(r"(?i)^zh.*\.json$").is_match(&txt(e.file_name())) {
            continue;
        }
        let file = dst.join("i18n").join(e.file_name());
        fs::create_dir_all(dst.join("i18n"))?;
        let new = if file.is_file() {
            jsonc::read(&file)?
        } else {
            json!({})
        };
        let m = merge(&jsonc::read(e.path())?, &new, strategy)?;
        r.merged_i18n_keys += m
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, v)| new.get(*k) != Some(*v))
            .count() as u64;
        write_json(&file, &m)?
    }
    Ok(())
}
impl Engine {
    fn plan_item(&mut self, i: &StagingItem, allow: bool) -> AppResult<Vec<Action>> {
        if i.status != "ready" {
            return Err(AppError::invalid("暂存项目需要人工确认"));
        }
        let mut actions = vec![];
        let dir = self.stage_dir(&i.stage_id)?;
        let guard = |s: &ModSuite| {
            if s.direct_cn_risk && !allow {
                Err(AppError::new(
                    "DIRECT_CN_GUARD",
                    format!("{} 含直改中文内容", s.display_name),
                ))
            } else {
                Ok(())
            }
        };
        if i.role == "overlay_translation" {
            let s = self.suite(i.matched_suite_key.as_deref().ok_or_else(invalid)?)?;
            guard(&s)?;
            let mut dirs = HashSet::new();
            for path in &i.zh_files_found {
                let f = checked(&dir, path)?;
                let parent = f.parent().ok_or_else(invalid)?;
                if !dirs.insert(parent.to_path_buf()) {
                    continue;
                }
                let names = path.to_lowercase();
                let matches: Vec<_> = s
                    .components
                    .iter()
                    .filter(|c| {
                        names.contains(&format!(
                            "{}/",
                            c.folder_name.trim_start_matches('.').to_lowercase()
                        ))
                    })
                    .collect();
                let c = if matches.len() == 1 {
                    matches[0]
                } else if s.components.len() == 1 {
                    &s.components[0]
                } else {
                    return Err(AppError::invalid("无法唯一定位汉化目标组件"));
                };
                actions.push(Action {
                    src: parent.into(),
                    rel: c.rel_path.clone(),
                    overlay: true,
                })
            }
        } else {
            for path in &i.manifests_found {
                let m = checked(&dir, path)?;
                let src = m.parent().ok_or_else(invalid)?;
                let c = scanner::manifest(&m)?;
                let matches: Vec<_> = self
                    .lib()?
                    .suites
                    .iter()
                    .flat_map(|s| s.components.iter().map(move |c| (s, c)))
                    .filter(|(_, x)| x.unique_id.eq_ignore_ascii_case(&c.unique_id))
                    .collect();
                let rel = if matches.len() == 1 {
                    let (s, c) = matches[0];
                    guard(s)?;
                    if i.role == "base_update" && i.matched_suite_key.as_ref() != Some(&s.suite_key)
                    {
                        return Err(invalid());
                    }
                    c.rel_path.clone()
                } else if matches.is_empty() && i.role != "base_update" {
                    let category = i.target_category.as_deref().ok_or_else(invalid)?;
                    ops::category(self.mods(), category)?;
                    let name = if src == dir {
                        &c.unique_id
                    } else {
                        src.file_name()
                            .and_then(|s| s.to_str())
                            .ok_or_else(invalid)?
                    };
                    let rel = format!("{category}/{}", leaf(name)?);
                    if checked(self.mods(), &rel)?.exists() {
                        return Err(AppError::invalid("目标目录已经存在"));
                    }
                    rel
                } else {
                    return Err(AppError::invalid("目标组件缺失或重复"));
                };
                actions.push(Action {
                    src: src.to_owned(),
                    rel,
                    overlay: false,
                })
            }
        }
        if actions.is_empty() {
            return Err(invalid());
        }
        Ok(actions)
    }
    pub fn apply_staging(&mut self, p: ApplyStagingRequest) -> AppResult<InstallJobReport> {
        if !p.dry_run {
            self.guard()?
        }
        if p.stage_ids.is_empty()
            || !matches!(
                p.i18n_strategy.as_str(),
                "merge_missing" | "keep_new" | "prefer_vault"
            ) && !p.i18n_strategy.is_empty()
        {
            return Err(invalid());
        }
        let strategy = if p.i18n_strategy.is_empty() {
            &self.cfg.public.default_i18n_strategy
        } else {
            &p.i18n_strategy
        };
        let strategy = strategy.clone();
        let start = Instant::now();
        let job = id();
        self.library = None;
        let mut items: Vec<StagingItem> = p
            .stage_ids
            .iter()
            .map(|k| self.db.need("staging_items", k))
            .collect::<AppResult<_>>()?;
        items.sort_by_key(|i| staging::order(&i.role));
        let mut report = InstallJobReport {
            job_id: job.clone(),
            dry_run: p.dry_run,
            ..Default::default()
        };
        let mut plans = vec![];
        let mut bases = HashSet::new();
        for i in &items {
            let actions = self.plan_item(i, p.allow_direct_cn_overwrite)?;
            if actions
                .iter()
                .any(|a| !a.overlay && !bases.insert(a.rel.to_lowercase()))
            {
                return Err(AppError::invalid("多个压缩包将覆盖同一组件"));
            }
            report.results.push(InstallActionResult {
                stage_id: i.stage_id.clone(),
                filename: i.filename.clone(),
                role: i.role.clone(),
                target_dirs: actions.iter().map(|a| a.rel.clone()).collect(),
                status: if p.dry_run { "dry_run" } else { "installed" }.into(),
                ..Default::default()
            });
            plans.push(actions)
        }
        if p.dry_run {
            return Ok(report);
        }
        let backup = checked(&self.root, &format!("backups/{job}"))?;
        fs::create_dir(&backup)?;
        let tmp = tempfile::Builder::new()
            .prefix(".sdv-mm-")
            .tempdir_in(self.mods())?;
        let mut u = Undo {
            install_root: Some(self.mods().to_owned()),
            stages: items,
            ..Default::default()
        };
        let mut working = HashMap::new();
        let mut moves = vec![];
        for (index, actions) in plans.into_iter().enumerate() {
            self.emit(
                "install_progress",
                &job,
                index,
                report.results.len(),
                "备份并组装新版本",
                None,
            );
            for a in actions {
                let dst = checked(self.mods(), &a.rel)?;
                let w = if let Some(w) = working.get(&a.rel) {
                    PathBuf::clone(w)
                } else {
                    let n = working.len();
                    let w = tmp.path().join(format!("new{n}"));
                    let saved = if dst.exists() {
                        let zip = backup.join(format!("{n}.zip"));
                        staging::zip_tree(&dst, &zip)?;
                        if a.overlay {
                            staging::copy_tree(&dst, &w)?
                        }
                        moves.push((dst.clone(), tmp.path().join(format!("old{n}"))));
                        Some(zip)
                    } else {
                        None
                    };
                    moves.push((w.clone(), dst.clone()));
                    u.install.push((a.rel.clone(), saved));
                    working.insert(a.rel.clone(), w.clone());
                    w
                };
                let r = &mut report.results[index];
                if a.overlay {
                    fs::create_dir_all(w.join("i18n"))?;
                    for e in fs::read_dir(&a.src)? {
                        let e = e?;
                        if re!(r"(?i)^zh.*\.json$").is_match(&txt(e.file_name()))
                            && e.file_type()?.is_file()
                        {
                            let file = w.join("i18n").join(e.file_name());
                            let new = jsonc::read(e.path())?;
                            let old = if file.exists() {
                                jsonc::read(&file)?
                            } else {
                                json!({})
                            };
                            let merged = merge(&old, &new, &strategy)?;
                            r.merged_i18n_keys += merged.as_object().map_or(0, |v| v.len() as u64);
                            write_json(&file, &merged)?
                        }
                    }
                } else {
                    staging::copy_tree(&a.src, &w)?;
                    if dst.exists() {
                        preserve(&dst, &w, &strategy, self.cfg.public.preserve_config_json, r)?
                    }
                }
            }
        }
        for (rel, dir) in &working {
            let c = scanner::manifest(&dir.join("manifest.json"))?;
            u.installed_ids
                .insert(rel.clone(), (c.unique_id, c.installed_version));
        }
        self.execute(&moves, || {
            self.db.transaction(|| {
                for i in &u.stages {
                    let mut done = i.clone();
                    done.status = "installed".into();
                    self.db.put("staging_items", &i.stage_id, &done)?
                }
                self.record(&job, "install", u.install.len(), start, Some(&u))
            })
        })?;
        report.installed_count = report.results.len() as _;
        report.backup_path = Some(txt(backup));
        self.library = None;
        self.emit(
            "install_progress",
            &job,
            report.results.len(),
            report.results.len(),
            "安装完成",
            None,
        );
        Ok(report)
    }
    pub fn prepare_restore(
        &self,
        u: &Undo,
        moves: &mut Vec<(PathBuf, PathBuf)>,
    ) -> AppResult<tempfile::TempDir> {
        let tmp = tempfile::Builder::new()
            .prefix(".sdv-mm-")
            .tempdir_in(self.mods())?;
        if u.install_root.as_deref() != Some(self.mods()) {
            return Err(AppError::invalid("当前 Mods 路径与安装时不同"));
        }
        for (i, (rel, backup)) in u.install.iter().enumerate() {
            let dst = checked(self.mods(), rel)?;
            if !dst.is_dir() {
                return Err(AppError::not_found(rel));
            }
            let c = scanner::manifest(&checked(&dst, "manifest.json")?)?;
            if u.installed_ids.get(rel) != Some(&(c.unique_id, c.installed_version)) {
                return Err(AppError::invalid("安装后组件已换版，请先回滚较新的事务"));
            }
            moves.push((dst.clone(), tmp.path().join(format!("old{i}"))));
            if let Some(zip) = backup {
                let restored = tmp.path().join(format!("restore{i}"));
                staging::extract(zip, &restored, "")?;
                moves.push((restored, dst))
            }
        }
        Ok(tmp)
    }
}
