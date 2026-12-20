use super::*;
use serde::{Deserialize, Serialize};

/// 判断一对路径是否属于同一父目录下的加/去 `.` 前缀原地改名（用于停用/启用切换）。
pub(super) fn is_inplace_dot_toggle(a: &Path, b: &Path) -> bool {
    if a.parent().is_none() || a.parent() != b.parent() {
        return false;
    }
    let (Some(na), Some(nb)) = (
        a.file_name().and_then(|s| s.to_str()),
        b.file_name().and_then(|s| s.to_str()),
    ) else {
        return false;
    };
    na.strip_prefix('.') == Some(nb) && !nb.starts_with('.')
        || nb.strip_prefix('.') == Some(na) && !na.starts_with('.')
}

/// 沿着移动链向前追溯：若第 `idx` 步的源目录原本应由前面某步搬过来，而那条前驱链的原始源仍在原位，
/// 说明第 `idx` 步根本未执行（兼容两跳中转与多步回滚链），可安全跳过。
fn step_source_never_produced(paths: &[(PathBuf, PathBuf)], idx: usize) -> AppResult<bool> {
    let mut cur_idx = idx;
    let mut cur_src = &paths[idx].0;
    while let Some((prev_idx, (prev_a, _))) = paths[..cur_idx]
        .iter()
        .enumerate()
        .rev()
        .find(|(_, (_, prev_b))| prev_b == cur_src)
    {
        if long_path(prev_a).try_exists()? {
            return Ok(true);
        }
        cur_idx = prev_idx;
        cur_src = prev_a;
    }
    Ok(false)
}

#[derive(Serialize, Deserialize)]
struct Pending {
    #[serde(default)]
    recovery_required: bool,
    mods: PathBuf,
    temp: String,
    moves: Vec<(String, String)>,
    backups: Vec<String>,
}

impl Engine {
    pub(super) fn journal(
        &self,
        moves: &[(PathBuf, PathBuf)],
        temp: &Path,
        install: &[(String, Option<PathBuf>)],
    ) -> AppResult<JobRecord> {
        let relative = |p: &Path| -> AppResult<String> {
            Ok(txt(p
                .strip_prefix(self.mods())
                .map_err(|_| unsafe_path())?))
        };
        let plan = Pending {
            recovery_required: true,
            mods: self.mods().into(),
            temp: relative(temp)?,
            moves: moves
                .iter()
                .map(|(a, b)| Ok((relative(a)?, relative(b)?)))
                .collect::<AppResult<_>>()?,
            backups: install
                .iter()
                .filter_map(|(_, p)| p.as_ref())
                .filter_map(|p| p.strip_prefix(&self.root).ok().map(txt))
                .collect(),
        };
        // 组合安装的第二步不能覆盖第一步已提交的撤销记录。
        let job = JobRecord {
            job_id: id(),
            job_type: "install".into(),
            status: "failed".into(),
            created_at: now(),
            summary: "待恢复：正在切换组件目录".into(),
            details_json: Some(serde_json::to_string(&plan)?),
            ..Default::default()
        };
        self.db.put("jobs", &job.job_id, &job)?;
        Ok(job)
    }

    pub(super) fn execute_install<T>(
        &self,
        moves: &[(PathBuf, PathBuf)],
        temp: Option<LongTempDir>,
        install: &[(String, Option<PathBuf>)],
        commit: impl FnOnce() -> AppResult<T>,
    ) -> AppResult<T> {
        let Some(temp) = temp else {
            return self.execute(moves, commit);
        };
        self.guard()?;
        self.check_pending_moves(
            &moves
                .iter()
                .flat_map(|(a, b)| [a.as_path(), b.as_path()])
                .collect::<Vec<_>>(),
        )?;
        let job = self.journal(moves, temp.path(), install)?;
        let dir = temp.keep();
        // 安装已单独记录完整计划，切换均在同一个 Mods 卷内；失败由 recover_one 逆序恢复。
        let result = (|| {
            save_guard::cancel_background_warm()?;
            for (from, to) in moves {
                if !long_path(from).is_dir() || long_path(to).try_exists()? {
                    return Err(AppError::invalid(format!(
                        "源目录缺失或目标已存在：{}",
                        txt(to)
                    )));
                }
                fs::create_dir_all(long_path(to.parent().ok_or_else(invalid)?))?;
                fs::rename(long_path(from), long_path(to))?;
            }
            self.db.transaction(|| {
                let value = commit()?;
                self.db.del("jobs", &job.job_id)?;
                Ok(value)
            })
        })();
        if result.is_ok() {
            // 已提交后清理失败不能把安装误报成未提交。启动时会单独报告残留目录；使用 long_path 删除含尾随点/空格的旧目录。
            let _ = fs::remove_dir_all(long_path(&dir));
        } else if let Err(e) = self.recover_one(job) {
            return Err(AppError::with_details(
                "IO_ERROR",
                "安装中断，自动恢复未完成，请保留临时目录和备份",
                json!({"reason":e.message,"original":result.as_ref().err()}),
            ));
        }
        result
    }

    fn recover_one(&self, job: JobRecord) -> AppResult<()> {
        let plan: Pending = serde_json::from_str(job.details_json.as_deref().ok_or_else(invalid)?)?;
        if plan.mods != self.mods() || !leaf(&plan.temp)?.starts_with(".sdv-mm-") {
            return Err(unsafe_path());
        }
        let temp = checked(self.mods(), &plan.temp)?;
        let archive = checked(
            &self.root,
            &format!("backups/recovered-{}", leaf(&job.job_id)?),
        )?;
        if !temp.is_dir() {
            if !temp.try_exists()? && archive.is_dir() {
                return self.finish_recovery(job);
            }
            return Err(AppError::not_found(&plan.temp));
        }
        let mut paths = vec![];
        for (from, to) in &plan.moves {
            let a = checked_existing(self.mods(), from)?;
            let b = checked_existing(self.mods(), to)?;
            let one_in_temp = (a.parent() == Some(&temp)) != (b.parent() == Some(&temp));
            let inplace_toggle = a.parent() != Some(&temp)
                && b.parent() != Some(&temp)
                && is_inplace_dot_toggle(&a, &b);
            if (!one_in_temp && !inplace_toggle) || a == temp || b == temp {
                return Err(unsafe_path());
            }
            paths.push((a, b));
        }
        // 未执行的 new→dst 或原地改名仍有源目录；两跳/多步链中若前驱源仍在原位说明该步未执行。
        // 只反转源消失、目标存在的步骤，可重复恢复。
        for idx in (0..paths.len()).rev() {
            let (a, b) = &paths[idx];
            let la = long_path(a);
            let lb = long_path(b);
            if !la.try_exists()? {
                if step_source_never_produced(&paths, idx)? {
                    if lb.try_exists()? {
                        return Err(AppError::invalid(
                            "中转源未生成但目标已存在，保留原目录待核对",
                        ));
                    }
                    continue;
                }
                if !lb.is_dir() {
                    return Err(AppError::invalid("缺少中断事务的源和目标目录"));
                }
                fs::rename(&lb, &la)?;
            } else if (b.parent() == Some(&temp) || is_inplace_dot_toggle(a, b))
                && lb.try_exists()?
            {
                return Err(AppError::invalid("目标已由其他程序重建，保留原目录待核对"));
            }
        }
        self.execute(&[(temp, archive)], ok)?;
        self.finish_recovery(job)
    }
    fn finish_recovery(&self, mut job: JobRecord) -> AppResult<()> {
        job.details_json = None;
        job.status = "failed".into();
        job.summary = "安装或回滚中断，已恢复原目录".into();
        self.db.put("jobs", &job.job_id, &job)
    }
    pub(super) fn recover_installs(&self) -> AppResult<()> {
        let mut residues = vec![];
        for mut job in self
            .db
            .all::<JobRecord>("jobs")?
            .into_iter()
            .filter(|j| j.job_type == "install")
        {
            if let Some(name) = job
                .job_id
                .strip_prefix("residue-")
                .filter(|name| name.starts_with(".sdv-mm-"))
            {
                residues.push((name.to_owned(), job.job_id));
                continue;
            }
            let plan = job
                .details_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Pending>(raw).ok());
            if job.status == "pending" {
                job.status = "failed".into();
                if let Some(mut plan) = plan {
                    plan.recovery_required = true;
                    job.details_json = Some(serde_json::to_string(&plan)?);
                }
            } else if !plan.is_some_and(|p| p.recovery_required) {
                continue;
            }
            // 管家可能晚于游戏启动。保持日志可重试，避免 SMAPI 加载过程中移动组件。
            if let Err(error) = self.guard().and_then(|()| self.recover_one(job.clone())) {
                job.status = "failed".into();
                job.summary = format!("待恢复：保留备份和临时目录。{}", error.message);
                self.db.put("jobs", &job.job_id, &job)?;
            }
        }
        if !self.mods().is_absolute() {
            return Ok(());
        }
        if let Ok(entries) = fs::read_dir(self.mods()) {
            for (name, key) in residues {
                if checked(self.mods(), &name)
                    .is_ok_and(|path| matches!(path.try_exists(), Ok(false)))
                {
                    self.db.del("jobs", &key)?;
                }
            }
            for e in entries.flatten().filter(|e| {
                txt(e.file_name()).starts_with(".sdv-mm-")
                    && e.file_type().is_ok_and(|t| t.is_dir())
            }) {
                let name = txt(e.file_name());
                let key = format!("residue-{name}");
                if self.db.get::<JobRecord>("jobs", &key)?.is_none() {
                    let job = JobRecord {
                        job_id: key.clone(),
                        job_type: "install".into(),
                        status: "failed".into(),
                        created_at: now(),
                        summary: format!("发现未清理的安装目录 {name}，请核对备份"),
                        ..Default::default()
                    };
                    self.db.put("jobs", &key, &job)?;
                }
            }
        }
        Ok(())
    }
}
