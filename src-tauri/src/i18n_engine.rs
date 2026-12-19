use super::*;

const I18N_BATCH_SIZE: usize = 15;
const I18N_BATCH_CHARS: usize = 4500;

pub fn protect(s: &str) -> (String, Vec<String>) {
    let mut tokens = vec![];
    let text = re!(r"\{\{[^}]*\}\}|\[LocalizedText[^\]]*\]|#\$[be]#|#\$[qrc1pdtfy]\b|\$[a-zA-Z0-9_]+|%[a-zA-Z0-9_]+|\{[0-9]+(?::[^{}]+)?\}|\\[nrt]|[\^#@]")
        .replace_all(s, |c: &regex::Captures| {
            let i = tokens.len();
            tokens.push(c[0].to_string());
            format!("__SDV{i}__")
        });
    (text.into_owned(), tokens)
}

pub fn restore(text: String, tokens: &[String]) -> AppResult<String> {
    let broken = || AppError::invalid("翻译破坏控制符，取消写入");
    let mut seen = vec![false; tokens.len()];
    let mut restored = String::new();
    let mut end = 0;
    for m in re!(r"__SDV[0-9]+__").find_iter(&text) {
        let index = &m.as_str()[5..m.len() - 2];
        let i = index.parse::<usize>().map_err(|_| broken())?;
        if i >= tokens.len() || seen[i] || i.to_string() != index {
            return Err(broken());
        }
        seen[i] = true;
        restored.push_str(&text[end..m.start()]);
        restored.push_str(&tokens[i]);
        end = m.end();
    }
    if seen.contains(&false) {
        return Err(broken());
    }
    restored.push_str(&text[end..]);
    // 允许格式参数和双花括号变量按中文语序移动，其他指令的相对顺序必须保留。
    let mut actual = protect(&restored).1;
    let mut expected = tokens.to_vec();
    let fixed = |s: &&String| !s.starts_with('{');
    if !actual
        .iter()
        .filter(fixed)
        .eq(expected.iter().filter(fixed))
    {
        return Err(AppError::invalid("控制符顺序发生变化"));
    }
    actual.sort_unstable();
    expected.sort_unstable();
    if actual != expected {
        return Err(broken());
    }
    Ok(restored)
}

pub(super) async fn send(
    http: &reqwest::Client,
    c: &config::Config,
    engine: &str,
    prompt: &str,
    masked: &str,
) -> AppResult<String> {
    send_chat(http, c, engine, None, prompt, masked).await
}

fn is_content_filtered(status: reqwest::StatusCode, body: &str) -> bool {
    if !matches!(status.as_u16(), 400 | 422 | 451) {
        return false;
    }
    let body = body.to_ascii_lowercase();
    [
        "content exists risk",
        "content_filter",
        "content_policy",
        "content_management_policy",
        "safety",
        "sensitive",
        "moderated",
        "inappropriate",
        "violates",
        "nsfw",
    ]
    .iter()
    .any(|s| body.contains(s))
}

pub(super) async fn send_chat(
    http: &reqwest::Client,
    c: &config::Config,
    engine: &str,
    system: Option<&str>,
    user: &str,
    masked: &str,
) -> AppResult<String> {
    let p = &c.public;
    let system = system.filter(|s| !s.trim().is_empty());
    let (response, key) = match engine {
        "openai_compatible" => {
            let mut messages = vec![];
            if let Some(sys) = system {
                messages.push(json!({"role":"system","content":sys}));
            }
            messages.push(json!({"role":"user","content":user}));
            let mut body = json!({"model":p.llm_model,"messages":messages,"temperature":0.2});
            let model = p.llm_model.to_ascii_lowercase();
            let flash = ["deepseek-flash", "deepseek-v4-flash", "deepseek-v4.1-flash"]
                .iter()
                .any(|name| model.contains(name));
            if flash {
                body["thinking"] = json!({"type":"disabled"});
            }
            config::validate_url(&p.llm_base_url)?;
            let url = format!("{}/chat/completions", p.llm_base_url.trim_end_matches('/'));
            let post = |body: &Value| {
                http.post(&url)
                    .bearer_auth(&c.llm_api_key)
                    .json(body)
                    .send_checked()
            };
            let response = loop {
                let response = post(&body).await?;
                let status = response.status();
                if status.is_success() {
                    break response;
                }
                if is_content_filtered(status, &response.text().await?) {
                    return Err(AppError::new(
                        "CONTENT_FILTERED",
                        "翻译接口触发内容安全审核，已拦截该内容",
                    ));
                }
                // 仅首次 Flash 参数不兼容时重试。错误正文可能含密钥，不向外传递。
                if status == reqwest::StatusCode::BAD_REQUEST
                    && body
                        .as_object_mut()
                        .and_then(|b| b.remove("thinking"))
                        .is_some()
                {
                    continue;
                }
                return Err(nexus_client::network(&format!(
                    "翻译接口返回 HTTP {status}"
                )));
            };
            (response, "/choices/0/message/content")
        }
        "ollama" => {
            config::validate_url(&p.ollama_base_url)?;
            let mut body = json!({"model":p.ollama_model,"prompt":user,"stream":false});
            if let Some(sys) = system {
                body["system"] = json!(sys);
            }
            let response = http
                .post(format!(
                    "{}/api/generate",
                    p.ollama_base_url.trim_end_matches('/')
                ))
                .json(&body)
                .send_checked()
                .await?;
            (response, "/response")
        }
        "mymemory" => (
            http.get("https://api.mymemory.translated.net/get")
                .query(&[("q", masked), ("langpair", "en|zh-CN")])
                .send_checked()
                .await?,
            "/responseData/translatedText",
        ),
        _ => return Err(invalid()),
    };
    let v: Value = response.error_for_status()?.json().await?;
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
    let v = sdv_glossary::read_index_dict(p)?;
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
        let destination = checked(&self.root, &format!("vault/{snapshot_id}"))?;
        let temp = LongTempDir::new_in(".vault-", &checked(&self.root, "vault")?)?;
        let root = temp.path();
        let mut r = VaultSnapshotSummary {
            snapshot_id,
            label: p.label,
            source: "manager_vault".into(),
            created_at: now(),
            path: txt(&destination),
            ..Default::default()
        };
        let mods = self.mods().to_path_buf();
        for c in self.lib()?.suites.iter().flat_map(|s| &s.components) {
            let src = checked_existing(&mods, &c.rel_path)?;
            let dst = checked_existing(root, &c.rel_path)?;
            for name in ["manifest.json", "config.json", "i18n"] {
                let p = checked_existing(&src, name)?;
                if long_path(&p).is_dir() {
                    staging::copy_tree(&p, &dst.join(name))?
                } else if long_path(&p).is_file() {
                    fs::create_dir_all(long_path(&dst))?;
                    fs::copy(long_path(&p), long_path(&dst.join(name)))?;
                }
            }
            r.mod_count += 1;
        }
        for f in staging::files(root)? {
            r.file_count += 1;
            r.size_bytes += long_path(&f).metadata()?.len()
        }
        let keep = temp.keep();
        if let Err(error) = fs::rename(long_path(&keep), long_path(&destination)) {
            // 重命名失败时尽力删掉已脱离自动清理的临时目录，避免在 vault 下留下残留
            let _ = fs::remove_dir_all(long_path(&keep));
            return Err(error.into());
        }
        if let Err(error) = self.db.put("vault_snapshots", &r.snapshot_id, &r) {
            fs::remove_dir_all(long_path(&destination))?;
            return Err(error);
        }
        self.invalidate_library();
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
        if s.is_builtin {
            return Ok(I18nDiffResponse {
                suite_key: s.suite_key,
                display_name: s.display_name,
                components: vec![],
            });
        }
        let snapshots = self.db.all::<VaultSnapshotSummary>("vault_snapshots")?;
        self.diff(&s, snapshots.first().map(|v| Path::new(&v.path)))
    }
    pub(super) fn edit_entries(
        &mut self,
        rows: Vec<UpdateI18nEntryRequest>,
    ) -> AppResult<SimpleOk> {
        self.write_entries(rows, false)?;
        ok()
    }
    /// 写入 i18n 词条并记一笔 `translate` 事务；`undoable` 时把改动前的文件备份进事务，可整体撤销。
    pub(super) fn write_entries(
        &mut self,
        rows: Vec<UpdateI18nEntryRequest>,
        undoable: bool,
    ) -> AppResult<String> {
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
            if !re!(r"(?i)^i18n/(?:zh(?:[-_][a-z]+)?\.json|zh/[^/\\]+\.json)$").is_match(file) {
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
        // 先完成全部备份，再逐文件原子替换。任务记录失败也要回滚。
        for (i, path) in changes.keys().enumerate() {
            let backup = tmp.path().join(i.to_string());
            let exists = path.is_file();
            if exists {
                fs::copy(path, &backup)?;
            }
            fs::create_dir_all(path.parent().ok_or_else(invalid)?)?;
            old.push((path, backup, exists));
        }
        let mut written = 0;
        let result = changes
            .iter()
            .try_for_each(|(path, value)| {
                jsonc::write(path, value)?;
                written += 1;
                Ok(())
            })
            .and_then(|()| {
                let undo = if undoable {
                    Some(self.i18n_undo(&job, &old)?)
                } else {
                    None
                };
                self.db.transaction(|| {
                    self.record(&job, "translate", changes.len(), start, undo.as_ref())
                })
            });
        if let Err(error) = result {
            let error = rollback_entries(old, written, error, tmp);
            self.invalidate_library();
            return Err(error);
        }
        self.invalidate_library();
        Ok(job)
    }
    /// 把改动前的词典存进 `backups/<job>/i18n/`，记下改动后的内容用于撤销前核对。
    fn i18n_undo(&self, job: &str, old: &[(&PathBuf, PathBuf, bool)]) -> AppResult<ops::Undo> {
        let dir = checked(&self.root, &format!("backups/{job}/i18n"))?;
        fs::create_dir_all(&dir)?;
        let mut files = vec![];
        for (i, (path, backup, existed)) in old.iter().enumerate() {
            let rel =
                txt(path.strip_prefix(self.mods()).map_err(|_| unsafe_path())?).replace('\\', "/");
            let saved = if *existed {
                let keep = dir.join(format!("{i}.json"));
                fs::copy(backup, &keep)?;
                Some(
                    txt(keep.strip_prefix(&self.root).map_err(|_| unsafe_path())?)
                        .replace('\\', "/"),
                )
            } else {
                None
            };
            files.push(ops::I18nFileUndo {
                rel,
                backup: saved,
                written: fs::read_to_string(path)?,
            });
        }
        Ok(ops::Undo {
            install_root: Some(self.mods().to_owned()),
            i18n_files: files,
            ..Default::default()
        })
    }
    /// 撤销「采用新版措辞」：先核对文件仍是当时写入的内容，再换回备份（原本没有的文件删除）。
    pub(super) fn restore_i18n_files(&self, u: &ops::Undo) -> AppResult<()> {
        if u.install_root.as_deref() != Some(self.mods()) {
            return Err(AppError::invalid("当前 Mods 路径与写入时不同"));
        }
        let mut plan = vec![];
        for f in &u.i18n_files {
            let path = checked(self.mods(), &f.rel)?;
            if fs::read_to_string(&path).ok().as_deref() != Some(f.written.as_str()) {
                return Err(AppError::invalid(format!(
                    "{} 在采用之后又被改过，为免丢掉后来的改动，不能直接撤销",
                    f.rel
                )));
            }
            let backup = match &f.backup {
                Some(b) => Some(fs::read(checked(&self.root, b)?)?),
                None => None,
            };
            plan.push((path, backup));
        }
        for (i, (path, backup)) in plan.into_iter().enumerate() {
            let result = match backup {
                Some(bytes) => visual::atomic(&path, &bytes),
                None => fs::remove_file(&path).map_err(AppError::from),
            };
            if let Err(err) = result {
                let error = AppError::new(
                    err.error,
                    format!(
                        "无法撤销「{}」，请关闭占用该文件的程序后重试。{}",
                        u.i18n_files[i].rel, err.message
                    ),
                );
                return Err(self.reapply_i18n_files(&u.i18n_files[..i], error));
            }
        }
        Ok(())
    }
    /// 撤销的数据库部分失败时，把文件改回采用后的内容。
    pub(super) fn reapply_i18n_files(
        &self,
        files: &[ops::I18nFileUndo],
        err: AppError,
    ) -> AppError {
        let mut failures = vec![];
        for f in files.iter().rev() {
            let result = checked(self.mods(), &f.rel).and_then(|path| {
                // 仅覆盖本次撤销刚恢复的内容，保留期间由外部程序重建或修改的文件。
                let unchanged = match &f.backup {
                    Some(b) => fs::read(&path)? == fs::read(checked(&self.root, b)?)?,
                    None => !path.try_exists()?,
                };
                if !unchanged {
                    return Err(AppError::invalid("文件已被其他程序修改"));
                }
                visual::atomic(&path, f.written.as_bytes())
            });
            if let Err(e) = result {
                failures.push(format!("{}：{}", f.rel, e.message));
            }
        }
        if failures.is_empty() {
            err
        } else {
            AppError::with_details(
                "IO_ERROR",
                format!(
                    "撤销中断，部分文件未恢复，请保留备份并核对：{}",
                    failures.join("、")
                ),
                json!({"original":err,"rollback_errors":failures}),
            )
        }
    }
    pub fn update_i18n_entry(&mut self, p: UpdateI18nEntryRequest) -> AppResult<SimpleOk> {
        self.edit_entries(vec![p])
    }
    fn translate_rows(
        &self,
        engine: &str,
        prompt: &str,
        rows: &[Value],
    ) -> AppResult<HashMap<String, String>> {
        let input = serde_json::to_string(rows)?;
        let output = self.network(send_chat(
            &self.http,
            &self.cfg,
            engine,
            Some(prompt),
            &input,
            "",
        ))?;
        let ids = rows
            .iter()
            .filter_map(|r| r["id"].as_str())
            .collect::<Vec<_>>();
        Ok(summaries::parse_translations(&output, &ids))
    }

    fn translate_component_batch(
        &mut self,
        engine: &str,
        name: &str,
        component: &str,
        batch: &[&I18nEntryDiff],
        same_mod: &[(String, String)],
    ) -> AppResult<Vec<Option<String>>> {
        let mut query = format!("{name}\n{component}");
        let mut rows = vec![];
        let mut tokens = vec![];
        for (i, e) in batch.iter().enumerate() {
            query.push_str(&format!("\n{}\n{}", e.key, e.en_value));
            let (masked, marks) = protect(&e.en_value);
            rows.push(json!({"id":i.to_string(),"key":e.key,"text":masked}));
            tokens.push(marks);
        }
        let terms = self.matched_terms(&query, same_mod)?;
        let system = sdv_glossary::system_prompt_i18n(name, component, &terms);
        let mut results = match self.translate_rows(engine, &system, &rows) {
            Ok(results) => Some(results),
            Err(e) if e.error == "CONTENT_FILTERED" => {
                if rows.len() == 1 {
                    return Ok(vec![None]);
                }
                None
            }
            Err(e) => return Err(e),
        };
        let mut translated = Vec::with_capacity(rows.len());
        for (i, (mut row, marks)) in rows.into_iter().zip(tokens).enumerate() {
            if let Some(zh) = results
                .as_mut()
                .and_then(|r| r.remove(&i.to_string()))
                .and_then(|zh| restore(zh, &marks).ok())
            {
                translated.push(Some(zh));
                continue;
            }
            row["id"] = json!("0");
            let prompt = if results.is_none() {
                // 审核拦截后连术语也按单条重新检索，避免把其他词条的上下文带入请求。
                let e = batch[i];
                let query = format!("{name}\n{component}\n{}\n{}", e.key, e.en_value);
                let terms = self.matched_terms(&query, same_mod)?;
                sdv_glossary::system_prompt_i18n(name, component, &terms)
            } else {
                format!("{system}\n只返回这一项，id 必须为字符串 0。逐一核对标记，每个 __SDV数字__ 必须原样出现且仅出现一次。")
            };
            let mut single = match self.translate_rows(engine, &prompt, &[row]) {
                Ok(single) => single,
                Err(e) if e.error == "CONTENT_FILTERED" => {
                    translated.push(None);
                    continue;
                }
                Err(e) => return Err(e),
            };
            let zh = single
                .remove("0")
                .and_then(|zh| restore(zh, &marks).ok())
                .ok_or_else(|| {
                    AppError::invalid(format!(
                        "词条 {} 重试后仍缺少有效译文，取消写入",
                        batch[i].key
                    ))
                })?;
            translated.push(Some(zh));
        }
        Ok(translated)
    }

    pub fn translate_i18n(&mut self, p: TranslateI18nRequest) -> AppResult<TranslateI18nResponse> {
        if !p.dry_run {
            self.guard()?
        }
        let engine = self.resolve_engine(&p.engine)?;
        let mut r = TranslateI18nResponse {
            engine_used: engine.clone(),
            dry_run: p.dry_run,
            job_id: id(),
            ..Default::default()
        };
        let status = match p.mode.as_str() {
            "fill_missing" => "missing",
            "refresh_changed" => "changed_en",
            _ => return Err(invalid()),
        };
        let mut attempted = 0;
        for suite_key in p.suite_keys {
            if attempted >= p.max_keys {
                break;
            }
            let diff = self.get_i18n_diff(SuiteKeyPayload { suite_key })?;
            for c in diff.components {
                let remaining = (p.max_keys - attempted) as usize;
                if remaining == 0 {
                    break;
                }
                let pending = c
                    .entries
                    .iter()
                    .filter(|e| e.status == status)
                    .take(remaining)
                    .collect::<Vec<_>>();
                if pending.is_empty() {
                    continue;
                }
                let memory = engine == "mymemory";
                let same_mod = if memory {
                    vec![]
                } else {
                    sdv_glossary::same_mod_terms(&c.entries)
                };
                let mut rest = pending.as_slice();
                while !rest.is_empty() {
                    let mut size = 1;
                    let mut chars = rest[0].en_value.chars().count();
                    if !memory {
                        for e in rest.iter().take(I18N_BATCH_SIZE).skip(1) {
                            chars += e.en_value.chars().count();
                            if chars > I18N_BATCH_CHARS {
                                break;
                            }
                            size += 1;
                        }
                    }
                    let batch;
                    (batch, rest) = rest.split_at(size);
                    let translations = if memory {
                        let (masked, tokens) = protect(&batch[0].en_value);
                        vec![Some(restore(
                            self.network(send(&self.http, &self.cfg, &engine, "", &masked))?,
                            &tokens,
                        )?)]
                    } else {
                        self.translate_component_batch(
                            &engine,
                            &diff.display_name,
                            &c.component_name,
                            batch,
                            &same_mod,
                        )?
                    };
                    for (e, new_zh) in batch.iter().zip(translations) {
                        attempted += 1;
                        let Some(new_zh) = new_zh else {
                            self.emit(
                                "translate_progress",
                                &r.job_id,
                                attempted as _,
                                p.max_keys as _,
                                &format!("内容安全审核跳过词条：{}", e.key),
                                None,
                            );
                            continue;
                        };
                        r.items.push(TranslatedPreviewItem {
                            unique_id: c.unique_id.clone(),
                            file: c.zh_file.clone(),
                            key: e.key.clone(),
                            en_value: e.en_value.clone(),
                            old_zh: e.zh_value.clone(),
                            new_zh,
                        });
                    }
                    r.translated_count = r.items.len() as u64;
                    self.emit(
                        "translate_progress",
                        &r.job_id,
                        attempted as _,
                        p.max_keys as _,
                        "翻译词条",
                        None,
                    );
                }
            }
        }
        if !p.dry_run && !r.items.is_empty() {
            self.invalidate_library();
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

pub(super) fn rollback_entries(
    old: Vec<(&PathBuf, PathBuf, bool)>,
    written: usize,
    mut error: AppError,
    tmp: tempfile::TempDir,
) -> AppError {
    let mut failures = vec![];
    for (path, backup, existed) in old.into_iter().take(written).rev() {
        let result = if existed {
            fs::rename(&backup, path)
        } else {
            fs::remove_file(path)
        };
        if let Err(e) = result {
            failures.push(json!({"path":path,"backup":backup,"error":e.to_string()}));
        }
    }
    if !failures.is_empty() {
        error.details = Some(
            json!({"original":error.details,"rollback_errors":failures,"backup_dir":tmp.keep()}),
        );
    }
    error
}
