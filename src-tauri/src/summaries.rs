use super::*;
use std::time::Duration;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct SavedSummary {
    pub summary_zh: String,
    pub source: String,
}

pub(super) fn chinese(s: &str) -> bool {
    let s = s.trim();
    let count = re!(r"\p{Han}").find_iter(s).take(4).count();
    count >= 4 || (count > 0 && count * 10 >= s.chars().count() * 3)
}
fn summary(meta: &Value) -> Option<&str> {
    meta["summary"]
        .as_str()
        .map(str::trim)
        .filter(|x| !x.is_empty())
}
pub(super) struct Target {
    pub(super) key: String,
    pub(super) name: String,
    pub(super) text: String,
    pub(super) untranslated: bool,
}

pub(super) fn parse_translations(output: &str, keys: &[&str]) -> HashMap<String, String> {
    let mut result = HashMap::new();
    let clean = output
        .lines()
        .filter(|s| !s.trim().starts_with("```"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut add = |row: &Value| {
        if let (Some(key), Some(zh)) = (row["id"].as_str(), row["zh"].as_str().map(str::trim)) {
            if keys.contains(&key) && !zh.is_empty() {
                result.insert(key.to_owned(), zh.to_owned());
            }
        }
    };
    if let Ok(value) = serde_json::from_str::<Value>(&clean) {
        for row in value
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&value))
        {
            add(row)
        }
    } else {
        for line in clean.lines() {
            if let Ok(row) = serde_json::from_str::<Value>(line.trim().trim_end_matches(',')) {
                add(&row)
            }
        }
    }
    if result.is_empty() {
        for line in clean.lines() {
            let line = line.trim().trim_start_matches("- ");
            for key in keys {
                if let Some(zh) = line
                    .strip_prefix(key)
                    .and_then(|s| s.trim_start().strip_prefix([':', '：', '|']))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    result.insert(key.to_string(), zh.into());
                }
            }
        }
    }
    if result.is_empty() && keys.len() == 1 && !clean.contains(['{', '[']) && chinese(&clean) {
        result.insert(keys[0].into(), clean.trim().into());
    }
    result
}

impl Engine {
    pub(super) fn saved_summary(&self, key: &str) -> AppResult<Option<SavedSummary>> {
        self.db.get("suite_summaries_zh", key)
    }
    fn set_summary(&mut self, key: &str, text: &str, source: &str) -> AppResult<()> {
        let text = text.trim();
        let displayed = if text.is_empty() {
            let s = self.suite(key)?;
            let manifest = self.manifest_description(&s)?;
            self.db
                .0
                .execute("DELETE FROM suite_summaries_zh WHERE id=?", [key])?;
            chinese(&manifest).then_some(manifest)
        } else {
            self.db.put(
                "suite_summaries_zh",
                key,
                &SavedSummary {
                    summary_zh: text.into(),
                    source: source.into(),
                },
            )?;
            Some(text.into())
        };
        if let Some(s) = self
            .library
            .as_mut()
            .and_then(|l| l.suites.iter_mut().find(|s| s.suite_key == key))
        {
            s.summary_zh = displayed;
        }
        Ok(())
    }
    pub fn save_suite_summary_zh(&mut self, p: SaveSuiteSummaryZhRequest) -> AppResult<SimpleOk> {
        self.suite(&p.suite_key)?;
        self.set_summary(&p.suite_key, &p.summary_zh, "user")?;
        ok()
    }
    fn summary_targets(&mut self, keys: Option<Vec<String>>) -> AppResult<Vec<ModSuite>> {
        let selected = keys.map(|ks| ks.into_iter().collect::<HashSet<_>>());
        Ok(self
            .lib()?
            .suites
            .iter()
            .filter(|s| {
                !s.is_builtin && selected.as_ref().is_none_or(|ks| ks.contains(&s.suite_key))
            })
            .cloned()
            .collect())
    }
    pub fn sync_suite_summaries(
        &mut self,
        p: SyncSummariesRequest,
    ) -> AppResult<SyncSummariesResult> {
        let mut r = SyncSummariesResult {
            job_id: id(),
            total_targets: 0,
            fetched_count: 0,
            skipped_cached: 0,
            failed: 0,
        };
        let mut ids = vec![];
        for s in self.summary_targets(p.suite_keys)? {
            if let Some(n) = &s.nexus_mod_id {
                r.total_targets += 1;
                if !p.force && summary(&self.cached_nexus(&s)?).is_some() {
                    r.skipped_cached += 1
                } else {
                    ids.push(n.clone())
                }
            }
        }
        for chunk in ids.chunks(20) {
            match self.fetch_metadata(chunk.to_vec(), false) {
                Ok(rows) => {
                    let mut urls = vec![];
                    for n in chunk {
                        if rows.get(n).and_then(summary).is_some() {
                            r.fetched_count += 1
                        } else {
                            r.failed += 1
                        }
                        if p.include_thumbnails {
                            if let Some(url) = rows.get(n).and_then(nexus_client::thumb) {
                                self.db.put("thumbnails", n, &url)?;
                                urls.push((n.clone(), url));
                            }
                        }
                    }
                    if !urls.is_empty() {
                        self.cache_thumbnails(urls, None)?;
                        self.invalidate_library();
                    }
                }
                Err(e) if e.error == "DB_ERROR" => return Err(e),
                Err(_) => r.failed += chunk.len() as u64,
            }
            self.emit(
                "download_progress",
                &r.job_id,
                (r.fetched_count + r.failed) as usize,
                ids.len(),
                "同步 Nexus 简介与封面",
                None,
            );
        }
        Ok(r)
    }
    pub(super) fn resolve_engine(&self, engine: &str) -> AppResult<String> {
        let p = &self.cfg.public;
        let configured = |fields: &[&str]| fields.iter().all(|s| !s.trim().is_empty());
        let llm = configured(&[&p.llm_base_url, &p.llm_model, &self.cfg.llm_api_key]);
        let ollama = configured(&[&p.ollama_base_url, &p.ollama_model])
            && config::validate_url(&p.ollama_base_url).is_ok();
        match engine {
            "auto" if llm => Ok("openai_compatible".into()),
            "auto" => {
                let online = ollama
                    && self
                        .network(
                            self.http
                                .get(format!(
                                    "{}/api/tags",
                                    p.ollama_base_url.trim_end_matches('/')
                                ))
                                .timeout(Duration::from_secs(2))
                                .send_checked(),
                        )
                        .is_ok_and(|r| r.status().is_success());
                Ok(if online { "ollama" } else { "mymemory" }.into())
            }
            "mymemory" => Ok(engine.into()),
            "openai_compatible" if llm => Ok(engine.into()),
            "ollama" if ollama => Ok(engine.into()),
            _ => Err(AppError::invalid("翻译引擎未知或配置不完整")),
        }
    }
    pub(super) fn memory_translate(&self, mut text: &str) -> AppResult<String> {
        // MyMemory 单次最多 500 字节，优先在换行处分割。
        let mut parts = vec![];
        while !text.trim().is_empty() {
            let mut end = text.floor_char_boundary(500);
            if end < text.len() {
                if let Some(i) = text[..end].rfind('\n').or_else(|| text[..end].rfind(' ')) {
                    end = i + 1
                }
            }
            let (part, rest) = text.split_at(end);
            text = rest.trim_start();
            let translated = self.network(i18n_engine::send(
                &self.http, &self.cfg, "mymemory", "", part,
            ));
            self.network(async { tokio::time::sleep(Duration::from_millis(350)).await });
            parts.push(translated?);
        }
        Ok(parts.join("\n"))
    }
    pub(super) fn translate_batch(
        &mut self,
        batch: &[Target],
        engine: &str,
    ) -> AppResult<HashMap<String, String>> {
        if engine == "mymemory" {
            return Ok(HashMap::from([(
                batch[0].key.clone(),
                self.memory_translate(&batch[0].text)?,
            )]));
        }
        let query = batch
            .iter()
            .flat_map(|t| [t.name.as_str(), t.text.as_str()])
            .collect::<Vec<_>>()
            .join("\n");
        let system = sdv_glossary::system_prompt_summary(&self.matched_terms(&query, &[])?);
        let rows = batch
            .iter()
            .map(|t| json!({"id":t.key,"name":t.name,"text":t.text}))
            .collect::<Vec<_>>();
        let output = self.network(i18n_engine::send_chat(
            &self.http,
            &self.cfg,
            engine,
            Some(&system),
            &Value::Array(rows).to_string(),
            "",
        ))?;
        let keys = batch.iter().map(|t| t.key.as_str()).collect::<Vec<_>>();
        Ok(parse_translations(&output, &keys))
    }
    pub fn translate_suite_summaries(
        &mut self,
        p: TranslateSummariesRequest,
    ) -> AppResult<TranslateSummariesResult> {
        let mut r = TranslateSummariesResult {
            job_id: id(),
            engine_used: self.resolve_engine(&p.engine)?,
            translated_count: 0,
            skipped_already_cn: 0,
            remaining_untranslated: 0,
            failed: 0,
            errors: vec![],
        };
        let mut targets = vec![];
        for s in self.summary_targets(p.suite_keys)? {
            let saved = self.saved_summary(&s.suite_key)?.is_some();
            if saved && !p.force {
                continue;
            }
            let text = match summary(&self.cached_nexus(&s)?) {
                Some(t) => t.to_owned(),
                None => self.manifest_description(&s)?,
            };
            if text.is_empty() {
                continue;
            }
            let cn = chinese(&text);
            if cn && !p.force {
                r.skipped_already_cn += 1;
                continue;
            }
            let untranslated = !saved && !cn;
            r.remaining_untranslated += u64::from(untranslated);
            if p.limit.is_none_or(|limit| (targets.len() as u64) < limit) {
                targets.push(Target {
                    key: s.suite_key,
                    name: s.display_name,
                    text,
                    untranslated,
                })
            }
        }
        let batch_size = if r.engine_used == "mymemory" { 1 } else { 12 };
        for batch in targets.chunks(batch_size) {
            let output = self.translate_batch(batch, &r.engine_used);
            for t in batch {
                match output
                    .as_ref()
                    .map_err(|e| e.message.as_str())
                    .and_then(|rows| rows.get(&t.key).ok_or("未返回该模组的译文"))
                {
                    Ok(zh) => {
                        self.set_summary(&t.key, zh, "translated")?;
                        r.translated_count += 1;
                        r.remaining_untranslated -= u64::from(t.untranslated);
                    }
                    Err(e) => {
                        r.failed += 1;
                        r.errors.push(format!("{}: {e}", t.key))
                    }
                }
                self.emit(
                    "translate_progress",
                    &r.job_id,
                    (r.translated_count + r.failed) as usize,
                    targets.len(),
                    "翻译模组简介",
                    None,
                );
            }
        }
        Ok(r)
    }
}
