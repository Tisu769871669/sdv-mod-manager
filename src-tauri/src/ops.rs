use super::*;
use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

/// V1.5 F5-1：刚通过进程句柄确认退出的 SMAPI PID 及其退出时刻（抑制 Windows 进程表百毫秒回收窗口内的残留误判）
static RECENTLY_EXITED_PID: std::sync::LazyLock<Mutex<Option<(u32, Instant)>>> =
    std::sync::LazyLock::new(|| Mutex::new(None));

/// 登记刚确认退出的游戏启动器 PID
pub fn mark_pid_exited(pid: u32) {
    if let Ok(mut g) = RECENTLY_EXITED_PID.lock() {
        *g = Some((pid, Instant::now()));
    }
}

/// 在推送 `game_status_changed(running: false)` 前等待系统进程表排空游戏残留子进程（50ms 步进，上限 `timeout`）
pub async fn wait_until_stopped(exited_pid: Option<u32>, timeout: std::time::Duration) {
    if let Some(pid) = exited_pid {
        mark_pid_exited(pid);
    }
    let deadline = Instant::now() + timeout;
    while running() && Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

pub fn running() -> bool {
    let suppressed_pid = RECENTLY_EXITED_PID
        .lock()
        .ok()
        .and_then(|g| g.filter(|(_, t)| t.elapsed() < std::time::Duration::from_secs(3)))
        .map(|(pid, _)| pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes().values().any(|p| {
        suppressed_pid != Some(p.pid().as_u32())
            && matches!(
                p.name().to_string_lossy().to_ascii_lowercase().as_str(),
                "stardew valley.exe"
                    | "stardewmoddingapi.exe"
                    | "stardew valley"
                    | "stardewmoddingapi"
            )
    })
}
impl Engine {
    pub fn guard(&self) -> AppResult<()> {
        if (self.game_running)() {
            Err(AppError::game_running())
        } else {
            Ok(())
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Undo {
    pub moves: Vec<(PathBuf, PathBuf)>,
    pub trash: Vec<TrashEntry>,
    pub previous_profile: Option<String>,
    pub install: Vec<(String, Option<PathBuf>)>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub backup_sha256: HashMap<String, String>,
    pub stages: Vec<StagingItem>,
    pub install_root: Option<PathBuf>,
    pub installed_ids: HashMap<String, (String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelogs: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bundle_pairings: Vec<(TranslationPairing, Option<TranslationPairing>)>,
    /// 「采用新版措辞」改过的词典：撤销时核对内容后换回备份
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub i18n_files: Vec<I18nFileUndo>,
}
impl Undo {
    // 在切换目录之前绑定备份内容。按相对路径索引，随便携版移动仍可核对。
    pub(super) fn track_install(&mut self, rel: String, backup: Option<PathBuf>) -> AppResult<()> {
        if let Some(zip) = &backup {
            self.backup_sha256
                .insert(rel.clone(), app_update::sha256_file(zip)?);
        }
        self.install.push((rel, backup));
        Ok(())
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct I18nFileUndo {
    /// 相对 Mods 目录的词典路径
    pub rel: String,
    /// 相对数据目录的改动前备份；原本没有这个文件时为空
    pub backup: Option<String>,
    /// 采用后写入的内容
    pub written: String,
}
pub fn toggle_path(c: &ModComponent, on: bool) -> AppResult<RenamedPathPair> {
    let name = if on {
        c.folder_name.trim_start_matches('.').to_string()
    } else {
        format!(".{}", c.folder_name)
    };
    // 本机已装组件允许目录名带尾随点或空格，仍拒绝设备名与控制字符
    leaf_existing(&name)?;
    Ok(RenamedPathPair {
        from: c.rel_path.clone(),
        to: txt(Path::new(&c.rel_path).with_file_name(name)).replace('\\', "/"),
    })
}
impl Engine {
    pub fn record(
        &self,
        job: &str,
        kind: &str,
        count: usize,
        start: Instant,
        undo: Option<&Undo>,
    ) -> AppResult<JobReport> {
        let summary = if kind == "save_config" {
            "保存模组配置".into()
        } else if kind == "save_portraiture_config" {
            "同步 Portraiture 高清立绘配置".into()
        } else if kind == "apply_boot_optimization" {
            format!("应用启动加速：[管家] 音乐边播边读（{count} 项）")
        } else if kind == "bisect" {
            format!("闪退排查：切换 {count} 个组件")
        } else if kind == "bisect_restore" {
            format!("闪退排查结束：恢复 {count} 个组件")
        } else {
            format!("{kind} · {count} 项")
        };
        let r = JobRecord {
            job_id: job.into(),
            // 配置写入归入契约已有的安装事务，独立使用配置备份恢复。
            job_type: if matches!(
                kind,
                "save_config" | "save_portraiture_config" | "apply_boot_optimization"
            ) {
                "install"
            } else {
                kind
            }
            .into(),
            summary: summary.clone(),
            affected_count: count as _,
            status: "completed".into(),
            can_rollback: undo.is_some(),
            duration_ms: start.elapsed().as_millis() as _,
            created_at: now(),
            details_json: undo.map(serde_json::to_string).transpose()?,
        };
        if let Some(u) = undo {
            self.db.put("undo", job, u)?
        }
        self.db.put("jobs", job, &r)?;
        Ok(JobReport {
            job_id: job.into(),
            status: r.status,
            affected_count: r.affected_count,
            message: summary,
            orphan_translations: None,
            npc_look_cleaned_choices: Vec::new(),
            ..Default::default()
        })
    }
    pub fn list_jobs(&self) -> AppResult<Vec<JobRecord>> {
        let mut jobs = self.db.all("jobs")?;
        // 只向历史页面附加本次核对结果，不把清单写回会参与索引判断的 jobs。
        match self.unindexed_backups() {
            Ok(entries) => jobs.extend(entries),
            Err(err) => jobs.push(JobRecord {
                job_id: "backup-inventory-incomplete".into(),
                job_type: "rollback".into(),
                status: "partial".into(),
                created_at: now(),
                summary: format!("备份清单未能完整核对，未改动文件。{}", err.message),
                ..Default::default()
            }),
        }
        Ok(jobs)
    }

    fn unindexed_backups(&self) -> AppResult<Vec<JobRecord>> {
        // 先按管家生成的 32 位编号做保守排除。任务历史、撤销、排查或恢复计划
        // 中只要提到编号就不列为残留；忽略配置历史、恢复目录和玩家自己的文件。
        let mut referenced = HashSet::new();
        for table in [
            "jobs",
            "undo",
            "save_backups",
            "bisect",
            "move_journal",
            "move_steps",
        ] {
            let mut stmt = self
                .db
                .0
                .prepare(&format!("SELECT id, body FROM {table}"))?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                for col in 0..2 {
                    for m in re!(r"(?i)[0-9a-f]{32}")
                        .find_iter(row.get_ref(col)?.as_str().map_err(|_| invalid())?)
                    {
                        referenced.insert(m.as_str().to_ascii_lowercase());
                    }
                }
            }
        }
        let mut report = Vec::new();
        for area in ["save_backups", "backups"] {
            for entry in fs::read_dir(long_path(&checked(&self.root, area)?))? {
                let entry = entry?;
                let name = txt(entry.file_name());
                let key = if area == "save_backups" {
                    let Some(stem) = name.strip_suffix(".zip") else {
                        continue;
                    };
                    stem
                } else {
                    &name
                };
                if key.len() != 32
                    || !key.bytes().all(|b| b.is_ascii_hexdigit())
                    || referenced.contains(&key.to_ascii_lowercase())
                {
                    continue;
                }
                let dir = checked(&self.root, &format!("{area}/{name}"))?;
                if (area == "backups" && !long_path(&dir).is_dir())
                    || (area == "save_backups" && !long_path(&dir).is_file())
                {
                    continue;
                }
                for path in staging::files(&dir)? {
                    let rel = txt(path.strip_prefix(&self.root).map_err(|_| unsafe_path())?)
                        .replace('\\', "/");
                    let size = long_path(&path).metadata()?.len();
                    report.push(JobRecord {
                        job_id: format!(
                            "unindexed-{}",
                            &npc_look::sha256_hex(rel.as_bytes())[..24]
                        ),
                        job_type: "rollback".into(),
                        status: "partial".into(),
                        created_at: stamp(&path)?,
                        summary: format!(
                            "待核对备份，未找到登记记录：{rel}（{size} 字节）。请先保留文件"
                        ),
                        affected_count: 1,
                        details_json: Some(
                            json!({"relative_path":rel,"size_bytes":size,"indexed":false})
                                .to_string(),
                        ),
                        ..Default::default()
                    });
                }
            }
        }
        Ok(report)
    }
    pub fn perform(
        &mut self,
        pairs: &[RenamedPathPair],
        dry: bool,
        kind: &str,
        profile: Option<&str>,
    ) -> AppResult<Option<String>> {
        let start = Instant::now();
        // 按源路径层级深度降序排列（深层子目录先于外层父目录改名）：
        // 批量停用、批量启用或混合切换时，每对 from/to 均基于改名前的当前父路径构造，
        // 先改子目录不会使父目录路径失效，逆序回滚则是先恢复父目录再恢复子目录。
        let mut ordered: Vec<&RenamedPathPair> = pairs.iter().collect();
        ordered.sort_by_key(|p| std::cmp::Reverse(p.from.split(['/', '\\']).count()));
        let mut moves = vec![];
        let mut targets = HashSet::new();
        for p in ordered {
            let a = checked_existing(self.mods(), &p.from)?;
            let b = checked_existing(self.mods(), &p.to)?;
            if !long_path(&a).is_dir()
                || long_path(&b).try_exists()?
                || !targets.insert(txt(&b).to_lowercase())
            {
                return Err(AppError::invalid(format!("目录冲突：{}", p.to)));
            }
            moves.push((a, b))
        }
        if dry || moves.is_empty() && profile.is_none() {
            return Ok(None);
        }
        let job = id();
        let undo = Undo {
            moves,
            previous_profile: self.active()?,
            ..Default::default()
        };
        self.execute(&undo.moves, || {
            if let Some(k) = profile {
                self.db.put("meta", "active", &k)?
            }
            self.record(&job, kind, pairs.len(), start, Some(&undo))
        })?;
        self.invalidate_library();
        Ok(Some(job))
    }
    pub fn toggle_mods(&mut self, p: ToggleModsRequest) -> AppResult<ToggleModsResult> {
        if !p.dry_run {
            self.guard()?;
        }
        let ss = &self.lib()?.suites;
        let mut cs = deps::select(ss, &p.target_type, &p.targets)?;
        let (affected, save_content_risks) = if p.enable {
            (vec![], vec![])
        } else {
            let enabled_targets: Vec<ModComponent> =
                cs.iter().filter(|c| c.enabled).cloned().collect();
            (
                deps::impact(ss, &cs, true),
                save_content::risks_for_disabling(ss, &enabled_targets),
            )
        };
        if p.cascade_dependents && !affected.is_empty() {
            cs.extend(
                deps::select(
                    ss,
                    "component",
                    &affected
                        .iter()
                        .map(|x| x.unique_id.clone())
                        .collect::<Vec<_>>(),
                )?
                .into_iter()
                .filter(|c| c.enabled),
            )
        }
        let pairs: Vec<_> = cs
            .iter()
            .filter(|c| c.enabled != p.enable)
            .map(|c| toggle_path(c, p.enable))
            .collect::<AppResult<_>>()?;
        // V1.5 F5-2：单独启用嵌套子组件但外层父模组未一并启用时给出中文提醒
        let parent_disabled_warning = if p.enable {
            scanner::parent_disabled_enable_warning(ss, &cs, &pairs)
        } else {
            None
        };
        let job_id = self.perform(&pairs, p.dry_run, "toggle", None)?;
        let cleaned = if !p.dry_run && !pairs.is_empty() {
            let c = self.sync_npc_looks_if_installed().unwrap_or_default();
            let _ = self.sync_save_guard_after_mutation();
            c
        } else {
            Vec::new()
        };
        Ok(ToggleModsResult {
            job_id,
            changed_count: pairs.len() as _,
            skipped_count: (cs.len() - pairs.len()) as _,
            affected_dependents: affected,
            renamed_paths: pairs,
            npc_look_cleaned_choices: cleaned,
            save_content_risks,
            parent_disabled_warning,
        })
    }
    pub fn list_all_tags(&self) -> AppResult<Vec<TagCount>> {
        let mut tags = BTreeMap::new();
        for tag in self
            .db
            .all::<Vec<String>>("suite_tags")?
            .into_iter()
            .flatten()
        {
            *tags.entry(tag).or_default() += 1
        }
        Ok(tags
            .into_iter()
            .map(|(tag, count)| TagCount { tag, count })
            .collect())
    }
    pub fn set_suite_tags(&mut self, p: SetTagsRequest) -> AppResult<Vec<String>> {
        self.suite(&p.suite_key)?;
        let mut tags: Vec<_> = p
            .tags
            .iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        tags.sort();
        tags.dedup();
        self.db.put("suite_tags", &p.suite_key, &tags)?;
        self.invalidate_library();
        Ok(tags)
    }
    pub fn create_category_folder(&mut self, p: CreateCategoryRequest) -> AppResult<CategoryNode> {
        self.guard()?;
        let dir = category(self.mods(), &p.name)?;
        fs::create_dir(dir)?;
        self.invalidate_library();
        Ok(CategoryNode {
            name: p.name,
            ..Default::default()
        })
    }
    pub fn move_suite_category(&mut self, p: MoveCategoryRequest) -> AppResult<ModSuite> {
        self.guard()?;
        let s = self.suite(&p.suite_key)?;
        category(self.mods(), &p.target_category)?;
        let roots: Vec<&str> = s
            .components
            .iter()
            .filter(|c| c.category != p.target_category)
            .map(|c| c.rel_path.as_str())
            .collect();
        let pairs: Vec<_> = s
            .components
            .iter()
            .filter(|c| {
                c.category != p.target_category
                    && !roots
                        .iter()
                        .any(|r| *r != c.rel_path && c.rel_path.starts_with(&format!("{r}/")))
            })
            .map(|c| {
                let suffix = c
                    .rel_path
                    .split_once('/')
                    .map(|x| x.1)
                    .unwrap_or(&c.rel_path);
                RenamedPathPair {
                    from: c.rel_path.clone(),
                    to: format!("{}/{suffix}", p.target_category),
                }
            })
            .collect();
        self.perform(&pairs, false, "move_category", None)?;
        self.suite(&p.suite_key)
    }
    pub fn uninstall_suites(&mut self, p: UninstallRequest) -> AppResult<JobReport> {
        if !p.dry_run {
            self.guard()?;
        }
        let start = Instant::now();
        let job = id();
        let suites = &self.lib()?.suites;
        let cs = deps::select(suites, "suite", &p.suite_keys)?;
        let save_content_risks = save_content::risks_for_uninstalling(suites, &p.suite_keys, &cs);
        let deps = deps::impact(suites, &cs, false);
        let paired: HashSet<_> = suites
            .iter()
            .filter(|s| p.suite_keys.contains(&s.suite_key))
            .flat_map(|s| &s.translation_pairings)
            .filter_map(|x| x.translation_unique_id.as_ref())
            .collect();
        let orphans: Vec<_> = suites
            .iter()
            .filter(|s| {
                !p.suite_keys.contains(&s.suite_key)
                    && (s.components.iter().any(|c| paired.contains(&c.unique_id))
                        || s.localization_mode == "standalone_translation_mod"
                            && deps.iter().any(|d| d.suite_key == s.suite_key))
            })
            .cloned()
            .collect();
        let targets: Vec<_> = suites
            .iter()
            .filter(|s| {
                p.suite_keys.contains(&s.suite_key)
                    || p.include_orphan_translations
                        && orphans.iter().any(|o| o.suite_key == s.suite_key)
            })
            .cloned()
            .collect();
        if p.dry_run {
            return Ok(JobReport {
                job_id: String::new(),
                status: "dry_run".into(),
                affected_count: targets.len() as u64,
                message: format!("预览卸载 {} 个模组", targets.len()),
                orphan_translations: Some(orphans),
                npc_look_cleaned_choices: Vec::new(),
                dry_run: true,
                save_content_risks,
            });
        }
        let mut u = Undo::default();
        for s in targets {
            let tid = id();
            let comp_paths: Vec<&str> = s.components.iter().map(|c| c.rel_path.as_str()).collect();
            for c in &s.components {
                // 父组件整目录移入同一个回收站条目时，嵌套在其内部的子组件会随父目录一并迁移与还原
                if comp_paths
                    .iter()
                    .any(|r| *r != c.rel_path && c.rel_path.starts_with(&format!("{r}/")))
                {
                    continue;
                }
                u.moves.push((
                    checked_existing(self.mods(), &c.rel_path)?,
                    checked_existing(&self.root, &format!("trash/{tid}/{}", c.rel_path))?,
                ))
            }
            u.trash.push(TrashEntry {
                trash_id: tid,
                job_id: job.clone(),
                suite_key: s.suite_key,
                display_name: s.display_name,
                original_category: s.category,
                original_paths: s.components.into_iter().map(|c| c.rel_path).collect(),
                size_bytes: s.disk_bytes,
                deleted_at: now(),
            })
        }
        // 不同套件存在父子目录嵌套且同时卸载时，子目录先移入各自回收站目录，再移父目录
        u.moves
            .sort_by_key(|(a, _)| std::cmp::Reverse(a.components().count()));
        let mut report = self.execute(&u.moves, || {
            for t in &u.trash {
                self.db.put("trash_entries", &t.trash_id, t)?
            }
            self.record(&job, "uninstall", u.moves.len(), start, Some(&u))
        })?;
        report.orphan_translations = Some(orphans);
        report.save_content_risks = save_content_risks;
        self.invalidate_library();
        report.npc_look_cleaned_choices = self.sync_npc_looks_if_installed().unwrap_or_default();
        let _ = self.sync_save_guard_after_mutation();
        Ok(report)
    }
    pub fn list_trash(&self) -> AppResult<Vec<TrashEntry>> {
        self.db.all("trash_entries")
    }
    pub fn restore_trash(&mut self, p: TrashIdPayload) -> AppResult<JobReport> {
        let t: TrashEntry = self.db.need("trash_entries", &p.trash_id)?;
        self.reverse(&t.job_id, Some(&p.trash_id))
    }
    pub fn purge_trash(&self, p: TrashIdPayload) -> AppResult<SimpleOk> {
        let t: TrashEntry = self.db.need("trash_entries", &p.trash_id)?;
        let dir = checked(&self.root, &format!("trash/{}", leaf(&t.trash_id)?))?;
        self.check_pending_moves(&[&dir])?;
        // 通过 LongTempDir 以 \\?\ 长路径递归删除，避免回收站目录内含尾随点或空格文件时清理失败
        if !long_path(&dir).try_exists()? {
            self.db
                .transaction(|| self.consume(&t.job_id, Some(&t.trash_id)))?;
            return ok();
        }
        let pending = LongTempDir::new_in(".purge-", &self.root.join("trash"))?;
        let old = pending.path().join("purge");
        self.execute_staged(
            "永久清空回收站",
            &[(dir, old)],
            Some(pending),
            || Ok(()),
            || {
                self.consume(&t.job_id, Some(&t.trash_id))?;
                ok()
            },
        )
    }
    fn consume(&self, job: &str, tid: Option<&str>) -> AppResult<()> {
        let mut rec: JobRecord = self.db.need("jobs", job)?;
        let mut u: Undo = self.db.need("undo", job)?;
        for t in &u.trash {
            if tid.is_none_or(|k| k == t.trash_id) {
                self.db.del("trash_entries", &t.trash_id)?;
            }
        }
        if let Some(t) = tid {
            u.trash.retain(|x| x.trash_id != t);
            u.moves
                .retain(|(_, b)| !b.starts_with(self.root.join("trash").join(t)))
        }
        rec.can_rollback = tid.is_some() && !u.trash.is_empty();
        if rec.can_rollback {
            rec.status = "partial".into();
            self.db.put("undo", job, &u)?
        } else {
            rec.status = "rolled_back".into();
            self.db.del("undo", job)?;
        }
        self.db.put("jobs", job, &rec)
    }
    pub fn rollback_job(&mut self, p: JobIdPayload) -> AppResult<JobReport> {
        self.reverse(&p.job_id, None)
    }
    /// 一次撤销一批事务（一键更新、一键装前置）：从最晚的一次往前撤，遇到撤不了的就停下，
    /// 已撤的保持撤销，没撤的原样留在「后悔药」里。
    pub fn rollback_jobs(&mut self, p: RollbackJobsRequest) -> AppResult<RollbackJobsResult> {
        if p.job_ids.is_empty() {
            return Err(invalid());
        }
        let mut recs = vec![];
        let mut seen = HashSet::new();
        for k in &p.job_ids {
            if seen.insert(k.clone()) {
                recs.push(self.db.need::<JobRecord>("jobs", k)?);
            }
        }
        recs.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        let mut r = RollbackJobsResult::default();
        for (i, rec) in recs.iter().enumerate() {
            if !rec.can_rollback {
                r.already_undone.push(rec.job_id.clone());
                continue;
            }
            match self.reverse(&rec.job_id, None) {
                Ok(_) => r.rolled_back.push(rec.job_id.clone()),
                Err(e) => {
                    r.failed_job_id = Some(rec.job_id.clone());
                    r.message = e.message;
                    r.remaining = recs[i..].iter().map(|x| x.job_id.clone()).collect();
                    break;
                }
            }
        }
        Ok(r)
    }
    fn reverse(&mut self, job: &str, tid: Option<&str>) -> AppResult<JobReport> {
        self.guard()?;
        let start = Instant::now();
        let rec: JobRecord = self.db.need("jobs", job)?;
        if !rec.can_rollback {
            return Err(invalid());
        }
        let u: Undo = self.db.need("undo", job)?;
        if rec.job_type == "install" && tid.is_none() {
            if let Some(msg) = self.later_writer(job, &rec, &u)? {
                return Err(AppError::with_details(
                    "ROLLBACK_ORDER",
                    msg,
                    json!({"job_id":job}),
                ));
            }
        }
        let mut moves = vec![];
        let temp = if rec.job_type == "install" {
            Some(self.prepare_restore(&u, &mut moves)?)
        } else {
            None
        };
        for (rev_idx, (a, b)) in u.moves.iter().rev().enumerate() {
            if tid.is_some_and(|t| !b.starts_with(self.root.join("trash").join(t))) {
                continue;
            }
            for path in [a, b] {
                let root = if path.starts_with(self.mods()) {
                    self.mods()
                } else {
                    &self.root
                };
                checked_existing(
                    root,
                    &txt(path.strip_prefix(root).map_err(|_| unsafe_path())?),
                )?;
            }
            if let Some(ref tmp_dir) = temp {
                // 同目录加/去 `.` 前缀改名已由崩溃恢复器正式支持，直接原地改名；其余特殊改名仍经临时目录中转
                if recovery::is_inplace_dot_toggle(b, a) {
                    moves.push((b.clone(), a.clone()));
                } else {
                    let stage = tmp_dir.path().join(format!("rev{rev_idx}"));
                    moves.push((b.clone(), stage.clone()));
                    moves.push((stage, a.clone()));
                }
            } else {
                moves.push((b.clone(), a.clone()))
            }
        }
        let files = tid.is_none() && !u.i18n_files.is_empty();
        if files {
            self.restore_i18n_files(&u)?;
        }
        let result = self.execute_install(&moves, temp, &u.install, || {
            if rec.job_type == "switch_profile" {
                self.db.put("meta", "active", &u.previous_profile)?
            }
            for s in &u.stages {
                if self.stage_dir(&s.stage_id)?.is_dir() {
                    self.db.put("staging_items", &s.stage_id, s)?;
                }
            }
            // 安装后用户另行编辑的配对保留原样。
            for (saved, old) in u.bundle_pairings.iter().rev() {
                let k = saved.id.to_string();
                if self.db.get::<Value>("translation_pairings", &k)? == Some(json!(saved)) {
                    if let Some(previous) = old {
                        self.db.put("translation_pairings", &k, previous)?;
                    } else {
                        self.db.del("translation_pairings", &k)?;
                    }
                }
            }
            self.consume(job, tid)?;
            self.record(
                &id(),
                if tid.is_some() {
                    "restore_trash"
                } else {
                    "rollback"
                },
                moves.len() + u.i18n_files.len(),
                start,
                None,
            )
        });
        let mut report = result.map_err(|err| {
            if files {
                self.reapply_i18n_files(&u.i18n_files, err)
            } else {
                err
            }
        })?;
        self.invalidate_library();
        report.npc_look_cleaned_choices = self.sync_npc_looks_if_installed().unwrap_or_default();
        let _ = self.sync_save_guard_after_mutation();
        Ok(report)
    }
    pub fn open_path_in_explorer(&self, p: PathPayload) -> AppResult<SimpleOk> {
        let path = Path::new(&p.path);
        let lp = long_path(path);
        if !path.is_absolute() || !lp.exists() {
            return Err(invalid());
        }
        if !cfg!(windows) {
            return Err(AppError::new("UNSUPPORTED_PLATFORM", "需要 Windows"));
        }
        let mut cmd = std::process::Command::new("explorer.exe");
        if lp.is_file() {
            cmd.arg("/select,");
        }
        cmd.arg(path).spawn()?;
        ok()
    }
}
pub fn category(root: &Path, name: &str) -> AppResult<PathBuf> {
    let p = checked(root, leaf(name)?)?;
    if name.starts_with('.') || p.join("manifest.json").exists() {
        return Err(invalid());
    }
    Ok(p)
}
