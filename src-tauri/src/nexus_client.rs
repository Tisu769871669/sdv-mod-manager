use super::*;
use futures_util::{stream, StreamExt, TryStreamExt};

// 批量更新与缩略图同步共用同一个客户端。按 Nexus ID 单独缓存，
// 避免 SMAPI 刷新按 UniqueID 保存的版本记录时覆盖简介。
pub struct Client {
    http: reqwest::Client,
    cache: PathBuf,
}
impl std::ops::Deref for Client {
    type Target = reqwest::Client;
    fn deref(&self) -> &Self::Target {
        &self.http
    }
}
impl Client {
    pub fn new(http: reqwest::Client, root: &Path) -> Self {
        Self {
            http,
            cache: root.join("manager.db"),
        }
    }
    pub(super) fn cache_metadata(&self, rows: &HashMap<String, Value>) -> AppResult<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let db = db::Db(rusqlite::Connection::open_with_flags(
            &self.cache,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?);
        db.transaction(|| {
            for (n, row) in rows {
                let key = format!("nexus:{n}");
                let mut info = db
                    .get::<Value>("remote", &key)?
                    .unwrap_or_else(|| json!({}));
                merge_metadata(&mut info, row);
                db.put("remote", &key, &info)?;
            }
            Ok(())
        })
    }
}

pub(super) fn merge_metadata(info: &mut Value, row: &Value) {
    for field in [
        "modId",
        "name",
        "summary",
        "version",
        "updatedAt",
        "endorsements",
        "thumbnailUrl",
        "pictureUrl",
    ] {
        let v = &row[field];
        if !v.is_null() && !v.as_str().is_some_and(|s| s.trim().is_empty()) {
            info[field] = v.clone();
        }
    }
    if let Some(files) = row["files"].as_array() {
        info["changelog_note"] = json!(changelog::latest_note(files));
    }
}
pub(super) fn files_query(n: &str) -> AppResult<String> {
    numeric(n)?;
    Ok(format!(
        r#"modFiles(gameId:"1303",modId:"{n}"){{fileId name version category date changelogText description}}"#
    ))
}
pub(super) fn file_rows(v: &Value) -> Option<&Vec<Value>> {
    v.as_array().or_else(|| v["nodes"].as_array())
}
pub async fn summary(http: &reqwest::Client, n: &str) -> AppResult<Value> {
    // 指南与本地 IPC 共用串行调度器，离线时应尽快返回本地内容。
    let query = by_id(n, "modId summary pictureUrl thumbnailUrl")?;
    let data = tokio::time::timeout(std::time::Duration::from_secs(8), graphql(http, query))
        .await
        .map_err(|_| network("Nexus 简介读取超时"))??;
    let node = &data["mods"]["nodes"][0];
    if !node.is_object() {
        return Err(network("Nexus 未返回该模组"));
    }
    Ok(node.clone())
}
pub fn chinese(s: &str) -> bool {
    re!(r"(?i)chinese|汉化|中文|简中|繁中|\b(?:zh|cn|chs|cht)\b").is_match(s)
}
pub fn page(n: &str) -> String {
    format!("https://www.nexusmods.com/stardewvalley/mods/{n}")
}
pub fn direct(n: &str, f: i64) -> String {
    format!("{}?tab=files&file_id={f}&nmm=1", page(n))
}
pub fn numeric(n: &str) -> AppResult<&str> {
    if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
        Ok(n)
    } else {
        Err(invalid())
    }
}
pub fn network(msg: &str) -> AppError {
    AppError::new("NETWORK_ERROR", msg)
}
pub(super) async fn rest(
    http: &reqwest::Client,
    key: &str,
    path: &str,
    query: &[(String, String)],
) -> AppResult<Value> {
    if key.is_empty() {
        return Err(AppError::new(
            "NEXUS_KEY_REQUIRED",
            "请先配置 Nexus API Key",
        ));
    }
    let r = http
        .get(format!("https://api.nexusmods.com/v1/{path}.json"))
        .header("apikey", key)
        .query(query)
        .send()
        .await?;
    if matches!(r.status().as_u16(), 401 | 403) {
        return Err(AppError::new(
            "NEXUS_DENIED",
            "请检查 Nexus 授权或重新获取链接",
        ));
    }
    Ok(r.error_for_status()?.json().await?)
}
pub async fn validate(http: &reqwest::Client, key: &str) -> AppResult<String> {
    let v = rest(http, key, "users/validate", &[]).await?;
    Ok(if v["is_premium"] == true {
        "premium"
    } else {
        "free"
    }
    .into())
}
pub async fn link(
    http: &reqwest::Client,
    key: &str,
    n: &str,
    f: i64,
    q: &[(String, String)],
) -> AppResult<String> {
    let x = rest(
        http,
        key,
        &format!(
            "games/stardewvalley/mods/{}/files/{f}/download_link",
            numeric(n)?
        ),
        q,
    )
    .await?;
    x[0]["URI"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| network("缺少下载链接"))
}
pub(super) async fn graphql(http: &reqwest::Client, q: String) -> AppResult<Value> {
    let mut v: Value = http
        .post("https://api.nexusmods.com/v2/graphql")
        .json(&json!({"query":format!("query {{ {q} }}")}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if !v["data"].is_object() {
        return Err(network("Nexus GraphQL 未返回数据"));
    }
    Ok(v["data"].take())
}
pub(super) fn by_id(n: &str, fields: &str) -> AppResult<String> {
    numeric(n)?;
    Ok(format!(
        r#"mods(filter:{{gameId:[{{value:"1303",op:EQUALS}}],modId:[{{value:"{n}",op:EQUALS}}]}}){{totalCount nodes{{{fields}}}}}"#
    ))
}
pub(super) fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok())
}
pub fn thumb(v: &Value) -> Option<String> {
    v["thumbnailUrl"]
        .as_str()
        .or_else(|| v["pictureUrl"].as_str())
        .filter(|s| s.starts_with("https://"))
        .map(String::from)
}
pub async fn metadata(
    http: &Client,
    mut ids: Vec<String>,
    files: bool,
) -> AppResult<HashMap<String, Value>> {
    ids.sort();
    ids.dedup();
    let chunks = stream::iter(
        ids.chunks(20)
            .map(|batch| metadata_chunk(http, batch, files)),
    )
    .buffer_unordered(4)
    .try_collect::<Vec<_>>()
    .await?;
    let rows = chunks.into_iter().flatten().collect();
    http.cache_metadata(&rows)?;
    Ok(rows)
}
async fn metadata_chunk(
    http: &reqwest::Client,
    batch: &[String],
    files: bool,
) -> AppResult<HashMap<String, Value>> {
    let mut q = String::new();
    for n in batch {
        const FIELDS: &str =
            "modId name version updatedAt endorsements thumbnailUrl pictureUrl summary";
        q.push_str(&format!(" m{n}: {}", by_id(n, FIELDS)?));
        if files {
            q.push_str(&format!(" f{n}: {}", files_query(n)?))
        }
    }
    let v = graphql(http, q).await?;
    let mut out = HashMap::new();
    for n in batch {
        let mut m = v[format!("m{n}")]["nodes"][0].clone();
        if m.is_null() {
            continue;
        }
        let f = &v[format!("f{n}")];
        if let Some(rows) = file_rows(f) {
            // 不保留历史归档、可选包等无关文件的长篇日志。
            let active: Vec<_> = rows
                .iter()
                .filter(|f| changelog::relevant(f))
                .cloned()
                .collect();
            if let Some(file) = active.iter().max_by_key(|x| int(&x["fileId"])) {
                m["file"] = file.clone();
            }
            m["files"] = Value::Array(active);
        }
        out.insert(n.clone(), m);
    }
    Ok(out)
}
pub fn fill(t: &mut TranslationPairing, v: &Value) {
    t.latest_version = v["version"].as_str().map(String::from);
    t.latest_file_id = int(&v["file"]["fileId"]);
    t.latest_file_name = v["file"]["name"].as_str().map(String::from);
    t.endorsements = int(&v["endorsements"]).unwrap_or_default();
    t.updated_at = v["updatedAt"].as_str().map(String::from);
}
pub(super) async fn discover(
    http: &reqwest::Client,
    s: &ModSuite,
) -> AppResult<Vec<PairingCandidate>> {
    let name = re!(r"^(?:[\[(][A-Za-z0-9#+\- ]{1,8}[\])]\s*)+").replace(&s.display_name, "");
    let mut q = String::new();
    for (i, w) in ["Chinese", "汉化", "中文", "CN"].iter().enumerate() {
        q.push_str(&format!(r#" s{i}: mods(filter:{{gameDomainName:[{{value:"stardewvalley",op:EQUALS}}],name:[{{value:{},op:WILDCARD}},{{value:"{w}",op:WILDCARD}}]}},sort:[{{endorsements:{{direction:DESC}}}}],count:8){{nodes{{modId name version updatedAt endorsements author summary}}}}"#,json!(name)))
    }
    if let Some(n) = &s.nexus_mod_id {
        q.push_str(" reverse: ");
        q.push_str(&by_id(
            n,
            "modRequirements{modsRequiringThisMod(count:100){nodes{modId modName notes}}}",
        )?)
    }
    let v = graphql(http, q).await?;
    let mut found = HashMap::new();
    for key in ["s0", "s1", "s2", "s3", "reverse"] {
        let reverse = key == "reverse";
        let rows = if reverse {
            &v[key]["nodes"][0]["modRequirements"]["modsRequiringThisMod"]["nodes"]
        } else {
            &v[key]["nodes"]
        };
        for x in rows.as_array().into_iter().flatten() {
            let Some(n) = int(&x["modId"]).map(|x| x.to_string()) else {
                continue;
            };
            let title = x["name"]
                .as_str()
                .or_else(|| x["modName"].as_str())
                .unwrap_or_default();
            let notes = x["notes"].as_str().unwrap_or_default();
            if Some(&n) == s.nexus_mod_id.as_ref() || !chinese(&format!("{title} {notes}")) {
                continue;
            }
            found.entry(n.clone()).or_insert_with(|| PairingCandidate {
                source_type: "nexus".into(),
                source_id: n.clone(),
                translation_kind: "nexus_overlay".into(),
                name: title.into(),
                version: x["version"].as_str().map(String::from),
                author: x["author"].as_str().unwrap_or_default().into(),
                summary: x["summary"].as_str().unwrap_or(notes).into(),
                endorsements: int(&x["endorsements"]).unwrap_or_default(),
                updated_at: x["updatedAt"].as_str().map(String::from),
                url: page(&n),
                match_reason: if reverse {
                    "reverse_dependency_cn"
                } else {
                    "nexus_search_cn"
                }
                .into(),
                confidence: if reverse { 0.95 } else { 0.85 },
            });
        }
    }
    Ok(found.into_values().collect())
}
impl Engine {
    pub fn list_pairings(&self) -> AppResult<Vec<TranslationPairing>> {
        self.db.all("translation_pairings")
    }
    pub fn discover_pairings(&mut self, p: SuiteKeyPayload) -> AppResult<DiscoverPairingsResponse> {
        let s = self.suite(&p.suite_key)?;
        let mut candidates = vec![];
        for t in &self.lib()?.suites {
            if t.localization_mode == "standalone_translation_mod"
                && t.components.iter().flat_map(|c| &c.dependencies).any(|d| {
                    !d.is_content_pack_for
                        && s.components
                            .iter()
                            .any(|c| c.unique_id.eq_ignore_ascii_case(&d.unique_id))
                })
            {
                candidates.push(PairingCandidate {
                    source_type: if t.nexus_mod_id.is_some() {
                        "nexus"
                    } else {
                        "custom"
                    }
                    .into(),
                    source_id: t
                        .nexus_mod_id
                        .clone()
                        .unwrap_or_else(|| t.primary_unique_id.clone()),
                    translation_kind: "standalone_mod".into(),
                    name: t.display_name.clone(),
                    author: t.author.clone(),
                    version: Some(t.installed_version.clone()),
                    url: t.base_url.clone().unwrap_or_default(),
                    match_reason: "本地依赖".into(),
                    confidence: 1.0,
                    ..Default::default()
                })
            }
        }
        match block(discover(&self.http, &s)) {
            Ok(v) => candidates.extend(v),
            Err(e) if candidates.is_empty() => return Err(e),
            _ => {}
        }
        candidates.sort_by(|a, b| {
            b.confidence
                .total_cmp(&a.confidence)
                .then(b.endorsements.cmp(&a.endorsements))
        });
        Ok(DiscoverPairingsResponse {
            suite_key: p.suite_key,
            candidates,
        })
    }
    pub fn discover_pairings_batch(
        &mut self,
        p: BatchDiscoverRequest,
    ) -> AppResult<BatchDiscoverResponse> {
        let targets: Vec<_> = self
            .lib()?
            .suites
            .iter()
            .filter(|s| {
                p.suite_keys
                    .as_ref()
                    .is_none_or(|v| v.contains(&s.suite_key))
                    && (!p.only_unpaired_overlay
                        || s.translation_pairings.is_empty()
                            && s.localization_mode == "overlay_translation")
            })
            .take(p.limit as usize)
            .map(|s| (s.suite_key.clone(), s.display_name.clone()))
            .collect();
        let n = targets.len();
        let mut r = BatchDiscoverResponse {
            job_id: id(),
            ..Default::default()
        };
        for (suite_key, display_name) in targets {
            let cs = self
                .discover_pairings(SuiteKeyPayload {
                    suite_key: suite_key.clone(),
                })?
                .candidates;
            r.processed += 1;
            r.discovered += !cs.is_empty() as u64;
            self.emit(
                "discover_progress",
                &r.job_id,
                r.processed as _,
                n,
                &display_name,
                None,
            );
            r.items.push(BatchDiscoverItem {
                suite_key,
                display_name,
                candidates_count: cs.len() as _,
                top_candidate: cs.into_iter().next(),
            })
        }
        Ok(r)
    }
    pub(super) fn upsert(
        &self,
        mut t: TranslationPairing,
    ) -> AppResult<(TranslationPairing, bool)> {
        if t.source_type == "nexus" {
            numeric(&t.source_id)?;
        }
        let ps = self.list_pairings()?;
        let existing = ps.iter().find(|x| {
            x.suite_key == t.suite_key
                && x.source_type == t.source_type
                && x.source_id == t.source_id
        });
        t.id = existing
            .map(|p| p.id)
            .unwrap_or_else(|| ps.iter().map(|p| p.id).max().unwrap_or(0) + 1);
        self.db.put("translation_pairings", &t.id.to_string(), &t)?;
        Ok((t, existing.is_some()))
    }
    pub fn save_pairing(&mut self, p: SavePairingRequest) -> AppResult<TranslationPairing> {
        self.suite(&p.suite_key)?;
        let mut t = TranslationPairing {
            suite_key: p.suite_key,
            translation_kind: p.translation_kind,
            source_type: p.source_type,
            source_id: p.source_id,
            translation_unique_id: p.translation_unique_id,
            translation_name: p.translation_name,
            translation_url: p.translation_url,
            installed_version: p.installed_version,
            notes: p.notes.unwrap_or_default(),
            verified_by_user: true,
            ..Default::default()
        };
        if t.source_type == "nexus" {
            let m = block(metadata(&self.http, vec![t.source_id.clone()], true))?;
            if let Some(v) = m.get(&t.source_id) {
                fill(&mut t, v)
            }
        }
        if t.source_type == "github" {
            let r = block(github_client::release(
                &self.http,
                &self.cfg.github_token,
                &t.source_id,
            ))?;
            t.latest_version = Some(r.0);
            t.latest_file_name = r.1.and_then(|x| x.rsplit('/').next().map(String::from))
        }
        self.invalidate_library();
        Ok(self.upsert(t)?.0)
    }
    pub fn delete_pairing(&mut self, p: PairingIdPayload) -> AppResult<SimpleOk> {
        self.invalidate_library();
        self.db
            .del("translation_pairings", &p.pairing_id.to_string())
    }
    pub fn export_pairings(&self) -> AppResult<String> {
        Ok(serde_json::to_string_pretty(&self.list_pairings()?)?)
    }
    pub fn import_pairings(
        &mut self,
        p: ImportPairingsRequest,
    ) -> AppResult<ImportPairingsResponse> {
        let ps: Vec<TranslationPairing> = serde_json::from_str(&p.json_content)?;
        self.invalidate_library();
        self.db.transaction(|| {
            let mut r = ImportPairingsResponse::default();
            for t in ps {
                if self.upsert(t)?.1 {
                    r.updated += 1
                } else {
                    r.imported += 1
                }
            }
            Ok(r)
        })
    }
}
