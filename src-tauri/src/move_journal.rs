//! 普通目录操作的崩溃恢复。每次改名前独立提交意图，业务记录和提交标记共用 SQLite 事务。
//! 重开只做无覆盖的逆向改名，绝不根据持久化路径递归删除文件。
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Plan {
    id: String,
    operation: String,
    endpoints: Vec<Step>,
    scratch: Vec<PathBuf>,
    committed: bool,
}

type Step = (PathBuf, PathBuf);

#[cfg(test)]
pub(super) fn checkpoint(stage: &str) {
    // 仅供隔离测试子进程：通知父进程已到达指定落盘边界，再等待强杀。
    if std::env::var("SDV_AUDIT_CRASH_STAGE").as_deref() == Ok(stage) {
        if let Some(marker) = std::env::var_os("SDV_AUDIT_CRASH_MARKER") {
            fs::write(marker, stage).unwrap();
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
    }
}
#[cfg(not(test))]
fn checkpoint(_: &str) {}

/// 新复制、解包的文件必须先落盘，再切换唯一可见目录。
pub(super) fn sync_staged_files(dir: &Path) -> AppResult<()> {
    for file in staging::files(dir)? {
        fs::OpenOptions::new()
            .write(true)
            .open(long_path(&file))?
            .sync_all()?;
    }
    Ok(())
}

impl Engine {
    fn check_move_path(&self, path: &Path) -> AppResult<()> {
        for root in [
            self.mods(),
            Path::new(&self.cfg.public.saves_dir),
            &self.root,
        ] {
            if !root.is_absolute() {
                continue;
            }
            if let Ok(rel) = path.strip_prefix(root) {
                if root == self.root && !rel.starts_with("trash") && !rel.starts_with("backups") {
                    return Err(unsafe_path());
                }
                if checked_existing(root, &txt(rel))? == path {
                    return Ok(());
                }
            }
        }
        Err(unsafe_path())
    }

    fn save_plan(&self, plan: &Plan) -> AppResult<()> {
        self.db.put("move_journal", &plan.id, plan)
    }

    fn rename_step(
        &self,
        plan: &Plan,
        n: &mut usize,
        from: &Path,
        to: &Path,
        cross: bool,
    ) -> AppResult<bool> {
        self.check_move_path(from)?;
        self.check_move_path(to)?;
        let a = long_path(from);
        let b = long_path(to);
        if !a.is_dir() || b.try_exists()? {
            return Err(AppError::invalid(format!(
                "源目录缺失或目标冲突，未覆盖文件：{} → {}",
                txt(from),
                txt(to)
            )));
        }
        fs::create_dir_all(b.parent().ok_or_else(invalid)?)?;
        let key = format!("{}:{:08}", plan.id, n);
        self.db.put("move_steps", &key, &(from, to))?;
        checkpoint(&format!("intent-{n}"));
        #[cfg(test)]
        let simulate = cross && std::env::var_os("SDV_AUDIT_CROSS_VOLUME").is_some();
        #[cfg(not(test))]
        let simulate = false;
        let moved = if simulate {
            Err(std::io::Error::from(std::io::ErrorKind::CrossesDevices))
        } else {
            fs::rename(&a, &b)
        };
        match moved {
            Ok(()) => {
                checkpoint(&format!("renamed-{n}"));
                *n += 1;
                Ok(true)
            }
            Err(e) if cross && e.kind() == std::io::ErrorKind::CrossesDevices => {
                self.db.del("move_steps", &key)?;
                Ok(false)
            }
            Err(e) => Err(e.into()),
        }
    }

    fn move_one(&self, plan: &mut Plan, n: &mut usize, from: &Path, to: &Path) -> AppResult<()> {
        if self.rename_step(plan, n, from, to, true)? {
            return Ok(());
        }

        // 跨盘先复制到目标卷。原件暂存于源卷根下，不能藏在后续还要搬迁的父组件里。
        let source_parent = if from.starts_with(self.mods()) {
            self.mods().to_owned()
        } else {
            self.root.join("trash")
        };
        let old = LongTempDir::new_in(".sdv-mm-", &source_parent)?;
        let stage = LongTempDir::new_in(".sdv-mm-", to.parent().ok_or_else(invalid)?)?;
        let hidden = old.path().join("old");
        let copy = stage.path().join("new");
        plan.scratch
            .extend([old.path().to_owned(), stage.path().to_owned()]);
        self.save_plan(plan)?;
        old.keep();
        stage.keep();
        checkpoint("copying");
        staging::copy_tree(from, &copy)?;
        sync_staged_files(&copy)?;
        checkpoint("copied");
        self.rename_step(plan, n, from, &hidden, false)?;
        self.rename_step(plan, n, &copy, to, false)?;
        Ok(())
    }

    fn move_steps(&self, plan: &Plan) -> AppResult<Vec<(String, Step)>> {
        if plan.id.len() != 32 || !plan.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(unsafe_path());
        }
        let mut q = self
            .db
            .0
            .prepare("SELECT id,body FROM move_steps WHERE id GLOB ? ORDER BY id DESC")?;
        let rows = q.query_map([format!("{}:*", plan.id)], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        rows.map(|r| {
            let (k, v) = r?;
            Ok((k, serde_json::from_str(&v)?))
        })
        .collect()
    }

    fn undo_pending_steps(&self, plan: &Plan) -> AppResult<()> {
        for (key, (from, to)) in self.move_steps(plan)? {
            let reverse = || -> AppResult<()> {
                self.check_move_path(&from)?;
                self.check_move_path(&to)?;
                let a = long_path(&from);
                let b = long_path(&to);
                match (a.try_exists()?, b.try_exists()?) {
                    (true, false) if a.is_dir() => {} // 未执行，或上次已回退但未清除意图
                    (false, true) if b.is_dir() => fs::rename(&b, &a)?,
                    _ => return Err(AppError::invalid("两端同时存在、同时缺失或类型不符")),
                }
                checkpoint("reversed");
                self.db.del("move_steps", &key)?;
                Ok(())
            };
            reverse().map_err(|err| {
                AppError::new(
                    "IO_ERROR",
                    format!(
                        "{}。请核对原位置 {} 和目标位置 {}，已保留现场",
                        err.message,
                        txt(&from),
                        txt(&to)
                    ),
                )
            })?;
        }
        Ok(())
    }

    fn move_notice(&self, plan: &Plan, message: String, pending: bool) -> AppResult<()> {
        let record = JobRecord {
            job_id: format!("recovery-{}", plan.id),
            job_type: "rollback".into(),
            status: if pending { "failed" } else { "completed" }.into(),
            created_at: now(),
            summary: format!("{}：{message}", plan.operation),
            details_json: Some(serde_json::to_string(plan)?),
            ..Default::default()
        };
        self.db.put("jobs", &record.job_id, &record)
    }

    fn finish_moves(&self, plan: &Plan, startup: bool) -> AppResult<()> {
        let mut kept = Vec::new();
        for path in &plan.scratch {
            // 只有当前调用创建且业务已正常提交或已完整回退的暂存目录才允许清理。
            if !startup && self.check_move_path(path).is_ok() {
                let _ = fs::remove_dir_all(long_path(path));
            }
            if !matches!(long_path(path).try_exists(), Ok(false)) {
                kept.push(txt(path));
            }
        }
        self.db.transaction(|| {
            if startup || !kept.is_empty() {
                let state = if plan.committed {
                    "已提交，保留操作结果"
                } else {
                    "已回退未提交的改名"
                };
                let extra = if kept.is_empty() {
                    String::new()
                } else {
                    format!("。请核对保留的暂存目录 {}", kept.join("、"))
                };
                self.move_notice(plan, format!("{state}{extra}"), !kept.is_empty())?;
            }
            self.db.0.execute(
                "DELETE FROM move_steps WHERE id GLOB ?",
                [format!("{}:*", plan.id)],
            )?;
            self.db.del("move_journal", &plan.id)?;
            Ok(())
        })
    }

    pub(super) fn recover_moves(&self) -> AppResult<()> {
        for plan in self.db.all::<Plan>("move_journal")? {
            if plan.id.len() != 32 || !plan.id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(unsafe_path());
            }
            let result = if plan.committed {
                Ok(())
            } else {
                self.guard().and_then(|_| self.undo_pending_steps(&plan))
            };
            match result {
                Ok(()) => self.finish_moves(&plan, true)?,
                Err(err) => self.move_notice(
                    &plan,
                    format!(
                        "待恢复。{}。暂存位置 {}",
                        err.message,
                        plan.scratch.iter().map(txt).collect::<Vec<_>>().join("、")
                    ),
                    true,
                )?,
            }
        }
        Ok(())
    }

    // 保留冲突现场，不能让下一次操作复用未恢复目录，尤其不能把暂时缺席的回收站条目当作已清空。
    pub(super) fn check_pending_moves(&self, paths: &[&Path]) -> AppResult<()> {
        let normalized = |p: &Path| PathBuf::from(txt(p).to_lowercase());
        for plan in self.db.all::<Plan>("move_journal")? {
            if plan.committed {
                continue;
            }
            for (a, b) in &plan.endpoints {
                for dir in [a, b] {
                    let key = normalized(dir);
                    if paths.iter().any(|path| {
                        let path = normalized(path);
                        path.starts_with(&key) || key.starts_with(&path)
                    }) {
                        return Err(AppError::invalid(format!(
                            "上次{}仍待恢复，请先核对 {} 和 {}，然后重开管家",
                            plan.operation,
                            txt(a),
                            txt(b)
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn execute<T>(
        &self,
        moves: &[Step],
        commit: impl FnOnce() -> AppResult<T>,
    ) -> AppResult<T> {
        self.execute_staged("切换模组目录", moves, None, || Ok(()), commit)
    }

    pub(super) fn execute_staged<T>(
        &self,
        operation: &str,
        moves: &[Step],
        temp: Option<LongTempDir>,
        prepare: impl FnOnce() -> AppResult<()>,
        commit: impl FnOnce() -> AppResult<T>,
    ) -> AppResult<T> {
        self.guard()?;
        save_guard::cancel_background_warm()?;
        if moves.is_empty() {
            return self.db.transaction(commit);
        }
        self.check_pending_moves(
            &moves
                .iter()
                .flat_map(|(a, b)| [a.as_path(), b.as_path()])
                .collect::<Vec<_>>(),
        )?;
        let mut plan = Plan {
            id: id(),
            operation: operation.into(),
            endpoints: moves.to_vec(),
            scratch: temp.iter().map(|d| d.path().to_owned()).collect(),
            committed: false,
        };
        self.save_plan(&plan)?;
        if let Some(temp) = temp {
            temp.keep();
        }
        checkpoint("prepared");
        let result = (|| {
            prepare()?;
            checkpoint("staged");
            self.guard()?;
            let mut n = 0;
            for (a, b) in moves {
                self.move_one(&mut plan, &mut n, a, b)?;
            }
            self.db.transaction(|| {
                let value = commit()?;
                plan.committed = true;
                self.save_plan(&plan)?;
                checkpoint("before-commit");
                Ok(value)
            })
        })();
        if let Err(original) = result {
            plan.committed = false;
            if let Err(err) = self.undo_pending_steps(&plan) {
                self.move_notice(&plan, err.message.clone(), true)?;
                return Err(AppError::with_details(
                    "IO_ERROR",
                    err.message,
                    json!({"original":original,"scratch":plan.scratch}),
                ));
            }
            self.finish_moves(&plan, false)?;
            return Err(original);
        }
        checkpoint("committed");
        // 清理失败仍有已提交日志，下次启动只报告残留，不反转业务操作。
        let _ = self.finish_moves(&plan, false);
        result
    }
}
