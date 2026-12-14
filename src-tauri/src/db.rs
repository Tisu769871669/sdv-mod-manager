use super::*;
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

pub struct Db(pub Connection);
impl Db {
    pub fn open(root: &Path) -> AppResult<Self> {
        let db = Connection::open(root.join("manager.db"))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS fingerprints(path TEXT PRIMARY KEY,mtime TEXT,size INTEGER,body TEXT);")?;
        for t in [
            "remote",
            "translation_pairings",
            "suite_tags",
            "suite_notes",
            "suite_summaries_zh",
            "suite_changelogs",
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
            "undo",
            "exclusive_groups",
            "thumbnails",
        ] {
            db.execute_batch(&format!(
                "CREATE TABLE IF NOT EXISTS {t}(id TEXT PRIMARY KEY,body TEXT NOT NULL)"
            ))?;
        }
        Ok(Self(db))
    }
    pub fn put(&self, t: &'static str, k: &str, v: &impl Serialize) -> AppResult<()> {
        self.0.execute(
            &format!("INSERT OR REPLACE INTO {t} VALUES (?1,?2)"),
            [k, &serde_json::to_string(v)?],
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
        Ok(s.map(|v| serde_json::from_str(&v)).transpose()?)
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
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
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
