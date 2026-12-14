use super::*;
pub fn protect(s: &str) -> (String, Vec<String>) {
    let mut tokens = vec![];
    let text =
        re!(r"#\$b#|\$[a-zA-Z0-9_]+|%[a-zA-Z0-9_]+|\{\{.*?\}\}|\[LocalizedText[^\]]*\]|[\^#@]")
            .replace_all(s, |c: &regex::Captures| {
                let i = tokens.len();
                tokens.push(c[0].to_string());
                format!("__SDV{i}__")
            });
    (text.into_owned(), tokens)
}
pub fn restore(mut text: String, tokens: &[String]) -> AppResult<String> {
    for (i, t) in tokens.iter().enumerate() {
        let k = format!("__SDV{i}__");
        if text.matches(&k).count() != 1 {
            return Err(AppError::invalid("翻译破坏控制符，取消写入"));
        }
        text = text.replace(&k, t)
    }
    if protect(&text).1 != tokens {
        return Err(AppError::invalid("控制符顺序发生变化"));
    }
    Ok(text)
}
async fn request(
    http: &reqwest::Client,
    c: &config::Config,
    engine: &str,
    text: &str,
) -> AppResult<String> {
    let (masked, tokens) = protect(text);
    let prompt = format!(
        "将以下星露谷游戏文本翻译成简体中文，完整保留所有 __SDV数字__ 标记，仅返回译文。\n{masked}"
    );
    restore(send(http, c, engine, &prompt, &masked).await?, &tokens)
}
pub(super) async fn send(
    http: &reqwest::Client,
    c: &config::Config,
    engine: &str,
    prompt: &str,
    masked: &str,
) -> AppResult<String> {
    let p = &c.public;
    let (req, key) = match engine {
        "openai_compatible" => (
            http.post(format!(
                "{}/chat/completions",
                p.llm_base_url.trim_end_matches('/')
            ))
            .bearer_auth(&c.llm_api_key)
            .json(&json!({"model":p.llm_model,"messages":[{"role":"user","content":prompt}]})),
            "/choices/0/message/content",
        ),
        "ollama" => (
            http.post(format!(
                "{}/api/generate",
                p.ollama_base_url.trim_end_matches('/')
            ))
            .json(&json!({"model":p.ollama_model,"prompt":prompt,"stream":false})),
            "/response",
        ),
        "mymemory" => (
            http.get("https://api.mymemory.translated.net/get")
                .query(&[("q", masked), ("langpair", "en|zh-CN")]),
            "/responseData/translatedText",
        ),
        _ => return Err(invalid()),
    };
    let v: Value = req.send().await?.error_for_status()?.json().await?;
    if engine == "mymemory"
        && (v["quotaFinished"] == true
            || v.get("responseStatus")
                .is_some_and(|status| nexus_client::int(status) != Some(200)))
    {
        return Err(nexus_client::network("MyMemory 额度不足或翻译失败"));
    }
    v.pointer(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .ok_or_else(|| nexus_client::network("未返回译文"))
}
fn dict(p: &Path) -> AppResult<Value> {
    if !p.try_exists()? {
        return Ok(json!({}));
    }
    let v = jsonc::read(p)?;
    if !v.is_object() {
        return Err(invalid());
    }
    Ok(v)
}
impl Engine {
    pub fn create_vault_snapshot(
        &mut self,
        p: VaultSnapshotRequest,
    ) -> AppResult<VaultSnapshotSummary> {
        let snapshot_id = id();
        let root = checked(&self.root, &format!("vault/{snapshot_id}"))?;
        let mut r = VaultSnapshotSummary {
            snapshot_id,
            label: p.label,
            source: "manager_vault".into(),
            created_at: now(),
            path: txt(&root),
            ..Default::default()
        };
        let mods = self.mods().to_path_buf();
        for c in self.lib()?.suites.iter().flat_map(|s| &s.components) {
            let src = checked(&mods, &c.rel_path)?;
            let dst = checked(&root, &c.rel_path)?;
            for name in ["manifest.json", "config.json", "i18n"] {
                let p = checked(&src, name)?;
                if p.is_dir() {
                    staging::copy_tree(&p, &dst.join(name))?
                } else if p.is_file() {
                    fs::create_dir_all(&dst)?;
                    fs::copy(p, dst.join(name))?;
                }
            }
            r.mod_count += 1;
        }
        fs::create_dir_all(&root)?;
        for f in staging::files(&root)? {
            r.file_count += 1;
            r.size_bytes += f.metadata()?.len()
        }
        self.db.put("vault_snapshots", &r.snapshot_id, &r)?;
        self.library = None;
        Ok(r)
    }
    pub fn list_vault_snapshots(&self) -> AppResult<Vec<VaultSnapshotSummary>> {
        let mut out = self.db.all("vault_snapshots")?;
        let root = Path::new(&self.cfg.public.game_dir).join("SDVModTool/vault");
        if root.is_dir() {
            for e in fs::read_dir(root)? {
                let e = e?;
                if !e.file_type()?.is_dir() {
                    continue;
                }
                let files = staging::files(&e.path())?;
                out.push(VaultSnapshotSummary {
                    snapshot_id: format!("legacy_{}", txt(e.file_name())),
                    label: txt(e.file_name()),
                    source: "sdvmodtool_legacy".into(),
                    created_at: stamp(&e.path())?,
                    path: txt(e.path()),
                    file_count: files.len() as _,
                    mod_count: files
                        .iter()
                        .filter(|p| p.ends_with("manifest.json"))
                        .count() as _,
                    size_bytes: files
                        .iter()
                        .map(|p| p.metadata().map(|m| m.len()).unwrap_or_default())
                        .sum(),
                })
            }
        }
        Ok(out)
    }
    pub fn diff(&self, s: &ModSuite, base: Option<&Path>) -> AppResult<I18nDiffResponse> {
        let mut r = I18nDiffResponse {
            suite_key: s.suite_key.clone(),
            display_name: s.display_name.clone(),
            components: vec![],
        };
        for c in s
            .components
            .iter()
            .filter(|c| c.has_i18n_default || c.has_i18n_zh)
        {
            let dir = checked(self.mods(), &format!("{}/i18n", c.rel_path))?;
            let en = dict(&checked(&dir, "default.json")?)?;
            let old = if let Some(root) = base {
                dict(&checked(
                    root,
                    &format!("{}/i18n/default.json", c.rel_path),
                )?)?
            } else {
                json!({})
            };
            let mut paths = c.zh_files.clone();
            if paths.is_empty() {
                paths.push("i18n/zh.json".into())
            }
            for file in paths {
                let zh = dict(&checked(self.mods(), &format!("{}/{file}", c.rel_path))?)?;
                let mut d = I18nComponentDiff {
                    unique_id: c.unique_id.clone(),
                    component_name: c.name.clone(),
                    rel_path: c.rel_path.clone(),
                    file: file.clone(),
                    zh_file: file,
                    ..Default::default()
                };
                for (k, v) in en.as_object().into_iter().flatten() {
                    let Some(text) = v.as_str() else { continue };
                    let zh_value = zh[k].as_str().filter(|x| !x.is_empty()).map(String::from);
                    let status = if zh_value.is_none() {
                        d.missing_keys += 1;
                        "missing"
                    } else if old.get(k).is_some_and(|x| x != v) {
                        d.changed_en_keys += 1;
                        "changed_en"
                    } else {
                        d.preserved_keys += 1;
                        "translated"
                    };
                    d.entries.push(I18nEntryDiff {
                        key: k.clone(),
                        en_value: text.into(),
                        zh_value,
                        status: status.into(),
                    })
                }
                d.total_keys = d.entries.len() as _;
                d.coverage_pct = if d.total_keys > 0 {
                    100.0 * (d.total_keys - d.missing_keys) as f64 / d.total_keys as f64
                } else {
                    100.0
                };
                r.components.push(d)
            }
        }
        Ok(r)
    }
    pub fn get_i18n_diff(&mut self, p: SuiteKeyPayload) -> AppResult<I18nDiffResponse> {
        let s = self.suite(&p.suite_key)?;
        let snapshots = self.db.all::<VaultSnapshotSummary>("vault_snapshots")?;
        self.diff(&s, snapshots.first().map(|v| Path::new(&v.path)))
    }
    fn edit_entries(&mut self, rows: Vec<UpdateI18nEntryRequest>) -> AppResult<SimpleOk> {
        self.guard()?;
        let start = Instant::now();
        let mut changes = BTreeMap::new();
        for row in rows {
            let c = self.component(&row.unique_id)?;
            let file = if matches!(
                row.file.as_str(),
                "default.json" | "i18n/default.json" | "zh.json"
            ) {
                "i18n/zh.json"
            } else {
                &row.file
            };
            if !re!(r"(?i)^i18n/zh[\w.-]*\.json$").is_match(file) {
                return Err(unsafe_path());
            }
            let path = checked(self.mods(), &format!("{}/{file}", c.rel_path))?;
            if !changes.contains_key(&path) {
                changes.insert(path.clone(), dict(&path)?);
            }
            if let Some(v) = changes.get_mut(&path) {
                v[row.key] = json!(row.value)
            }
        }
        let job = id();
        let tmp = tempfile::tempdir_in(self.mods())?;
        let mut old = vec![];
        for (i, (path, value)) in changes.iter().enumerate() {
            let backup = tmp.path().join(i.to_string());
            let exists = path.is_file();
            if exists {
                fs::copy(path, &backup)?;
            }
            fs::create_dir_all(path.parent().ok_or_else(invalid)?)?;
            old.push((path, backup, exists));
            if let Err(e) = write_json(path, value) {
                for (p, b, had) in old.into_iter().rev() {
                    if had {
                        fs::copy(b, p)?;
                    } else if p.exists() {
                        fs::remove_file(p)?
                    }
                }
                return Err(e);
            }
        }
        self.record(&job, "translate", changes.len(), start, None)?;
        self.library = None;
        ok()
    }
    pub fn update_i18n_entry(&mut self, p: UpdateI18nEntryRequest) -> AppResult<SimpleOk> {
        self.edit_entries(vec![p])
    }
    pub fn translate_i18n(&mut self, p: TranslateI18nRequest) -> AppResult<TranslateI18nResponse> {
        if !p.dry_run {
            self.guard()?
        }
        let engine = if p.engine == "auto" {
            if !self.cfg.public.llm_model.is_empty() {
                "openai_compatible"
            } else if !self.cfg.public.ollama_model.is_empty() {
                "ollama"
            } else {
                "mymemory"
            }
        } else {
            &p.engine
        };
        let mut r = TranslateI18nResponse {
            engine_used: engine.into(),
            dry_run: p.dry_run,
            job_id: id(),
            ..Default::default()
        };
        let status = match p.mode.as_str() {
            "fill_missing" => "missing",
            "refresh_changed" => "changed_en",
            _ => return Err(invalid()),
        };
        'outer: for suite_key in p.suite_keys {
            for c in self
                .get_i18n_diff(SuiteKeyPayload { suite_key })?
                .components
            {
                for e in c.entries.into_iter().filter(|x| x.status == status) {
                    if r.translated_count >= p.max_keys {
                        break 'outer;
                    }
                    let new_zh = block(request(&self.http, &self.cfg, engine, &e.en_value))?;
                    r.items.push(TranslatedPreviewItem {
                        unique_id: c.unique_id.clone(),
                        file: c.zh_file.clone(),
                        key: e.key,
                        en_value: e.en_value,
                        old_zh: e.zh_value,
                        new_zh,
                    });
                    r.translated_count += 1;
                    self.emit(
                        "translate_progress",
                        &r.job_id,
                        r.items.len(),
                        p.max_keys as _,
                        "翻译词条",
                        None,
                    )
                }
            }
        }
        if !p.dry_run && !r.items.is_empty() {
            self.edit_entries(
                r.items
                    .iter()
                    .map(|x| UpdateI18nEntryRequest {
                        unique_id: x.unique_id.clone(),
                        file: x.file.clone(),
                        key: x.key.clone(),
                        value: x.new_zh.clone(),
                    })
                    .collect(),
            )?;
        }
        Ok(r)
    }
}
