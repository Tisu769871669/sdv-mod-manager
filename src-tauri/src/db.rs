use super::*;
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

pub struct Db(pub Connection);

// 只重定位管理器自己持有的文件。外部游戏、存档和用户拖入的压缩包仍使用原路径。
fn portable_path(root: &Path, value: &mut Value, area: &str, store: bool) -> AppResult<()> {
    let Some(path) = value.as_str().map(Path::new) else {
        return Ok(());
    };
    let relative = if !path.is_absolute() {
        path.to_owned()
    } else if let Ok(p) = path.strip_prefix(root) {
        p.to_owned()
    } else if area == "staging" || store {
        return Ok(());
    } else {
        // 旧库没有保存旧根目录，按受管目录边界还原，绝不直接访问旧盘符。
        let anchor = path
            .ancestors()
            .find(|p| p.file_name().is_some_and(|n| n == area))
            .and_then(Path::parent)
            .ok_or_else(unsafe_path)?;
        path.strip_prefix(anchor)
            .map_err(|_| unsafe_path())?
            .to_owned()
    };
    if !relative.starts_with(area) {
        if area == "staging" {
            return Ok(());
        }
        return Err(unsafe_path());
    }
    // 回收站等受管目录内可能保存带尾随点或空格的本机已有组件目录，按 checked_existing 校验越界、链接与设备名
    let full = checked_existing(root, &txt(&relative))?;
    *value = json!(if store { relative } else { full });
    Ok(())
}
fn portable_fields(root: &Path, table: &str, v: &mut Value, store: bool) -> AppResult<()> {
    match table {
        "save_backups" => portable_path(root, &mut v["archive_path"], "save_backups", store)?,
        "vault_snapshots" => portable_path(root, &mut v["path"], "vault", store)?,
        "staging_items" => portable_path(root, &mut v["source_path"], "staging", store)?,
        "undo" => {
            if v["trash"].as_array().is_some_and(|a| !a.is_empty()) {
                for pair in v["moves"].as_array_mut().into_iter().flatten() {
                    portable_path(root, &mut pair[1], "trash", store)?
                }
            }
            for pair in v["install"].as_array_mut().into_iter().flatten() {
                portable_path(root, &mut pair[1], "backups", store)?
            }
            for item in v["stages"].as_array_mut().into_iter().flatten() {
                portable_fields(root, "staging_items", item, store)?
            }
        }
        "jobs" => {
            if let Some(raw) = v["details_json"].as_str() {
                if let Ok(mut details) = serde_json::from_str::<Value>(raw) {
                    if details.get("install").is_some() {
                        portable_fields(root, "undo", &mut details, store)?;
                        v["details_json"] = json!(serde_json::to_string(&details)?);
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

impl Db {
    pub fn open(root: &Path) -> AppResult<Self> {
        let db = Connection::open(root.join("manager.db"))?;
        db.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS fingerprints(path TEXT PRIMARY KEY,mtime TEXT,size INTEGER,body TEXT);")?;
        for t in [
            "remote",
            "translation_pairings",
            "suite_tags",
            "suite_notes",
            "suite_summaries_zh",
            "suite_changelogs",
            "compat_summaries_zh",
            "pending_nexus_intents",
            "nexus_bundle_stages",
            "deferred_suites",
            "profiles",
            "profile_states",
            "staging_items",
            "staging_sources",
            "trash_entries",
            "save_backups",
            "vault_snapshots",
            "jobs",
            "meta",
            "move_journal",
            "move_steps",
            "undo",
            "exclusive_groups",
            "thumbnails",
            "install_wording_diffs",
            "queue_download_states",
            "bisect",
            "save_guard_cache",
            "save_guard_history",
            "save_guard_mod_snapshots",
            "boot_runs",
        ] {
            db.execute_batch(&format!(
                "CREATE TABLE IF NOT EXISTS {t}(id TEXT PRIMARY KEY,body TEXT NOT NULL)"
            ))?;
        }
        Ok(Self(db))
    }
    fn portable(&self, table: &str, body: String, store: bool) -> AppResult<String> {
        if !matches!(
            table,
            "save_backups" | "vault_snapshots" | "staging_items" | "undo" | "jobs"
        ) {
            return Ok(body);
        }
        let root = self
            .0
            .path()
            .and_then(|p| Path::new(p).parent())
            .ok_or_else(invalid)?;
        let mut v: Value = serde_json::from_str(&body)?;
        portable_fields(root, table, &mut v, store)?;
        Ok(serde_json::to_string(&v)?)
    }
    pub fn put(&self, t: &'static str, k: &str, v: &impl Serialize) -> AppResult<()> {
        self.0.execute(
            &format!("INSERT OR REPLACE INTO {t} VALUES (?1,?2)"),
            [k, &self.portable(t, serde_json::to_string(v)?, true)?],
        )?;
        Ok(())
    }
    pub fn get<T: DeserializeOwned>(&self, t: &'static str, k: &str) -> AppResult<Option<T>> {
        let s: Option<String> = self
            .0
            .query_row(&format!("SELECT body FROM {t} WHERE id=?"), [k], |r| {
                r.get(0)
            })
            .optional()?;
        s.map(|v| Ok(serde_json::from_str(&self.portable(t, v, false)?)?))
            .transpose()
    }
    pub fn need<T: DeserializeOwned>(&self, t: &'static str, k: &str) -> AppResult<T> {
        self.get(t, k)?
            .ok_or_else(|| AppError::not_found(format!("{t} 中找不到 {k}")))
    }
    pub fn suite_notes(&self) -> AppResult<HashMap<String, String>> {
        let mut stmt = self.0.prepare("SELECT id, body FROM suite_notes")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        rows.map(|row| {
            let (k, v) = row?;
            Ok((k, serde_json::from_str(&v)?))
        })
        .collect()
    }
    pub fn all<T: DeserializeOwned>(&self, t: &'static str) -> AppResult<Vec<T>> {
        let mut q = self
            .0
            .prepare(&format!("SELECT body FROM {t} ORDER BY rowid DESC"))?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&self.portable(t, r?, false)?)?))
            .collect()
    }
    pub fn del(&self, t: &'static str, k: &str) -> AppResult<SimpleOk> {
        if self
            .0
            .execute(&format!("DELETE FROM {t} WHERE id=?"), [k])?
            == 0
        {
            return Err(AppError::not_found(k));
        }
        ok()
    }
    pub fn transaction<T>(&self, f: impl FnOnce() -> AppResult<T>) -> AppResult<T> {
        let tx = self.0.unchecked_transaction()?;
        let r = f()?;
        tx.commit()?;
        Ok(r)
    }
}
