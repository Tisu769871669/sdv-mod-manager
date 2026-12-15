use super::*;
use futures_util::{stream, StreamExt};
use scanner::field;
#[derive(Default, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Remote {
    pub nexus: Option<String>,
    pub github: Option<String>,
    pub version: Option<String>,
    pub status: Option<String>,
    pub message: Option<String>,
    pub file: Option<i64>,
    pub file_version: Option<String>,
    pub files_checked: bool,
    pub asset: Option<String>,
    pub name: Option<String>,
    pub broke_in: Option<String>,
    pub unofficial_version: Option<String>,
    pub unofficial_url: Option<String>,
    pub suggested_unofficial: bool,
}
pub(super) fn decode(row: &Value) -> Remote {
    let m = field(row, "metadata");
    let u = field(row, "suggestedUpdate");
    let main = field(m, "main");
    let unofficial = field(m, "unofficial");
    let text = |v: &Value| {
        v.as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };
    let unofficial_url = text(field(unofficial, "url"));
    // 兼容列表给出的非官方修复版不是作者发布的新版，不能当作本体更新去 N 网下载。
    let suggested_unofficial = text(field(u, "url")).is_some_and(|url| {
        unofficial_url.as_ref() == Some(&url) || url.starts_with("https://smapi.io/mods")
    });
    let search = format!(
        "{} {} {} {}",
        if suggested_unofficial {
            &Value::Null
        } else {
            field(u, "url")
        },
        field(m, "modPageUrl"),
        field(main, "url"),
        field(m, "updateKeys")
    );
    let nexus = field(m, "nexusId")
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| field(m, "nexusId").as_str().map(String::from))
        .or_else(|| {
            re!(r"(?i)(?:mods/|nexus:)\s*(\d+)")
                .captures(&search)
                .map(|c| c[1].into())
        });
    let github = field(m, "githubRepo")
        .as_str()
        .map(String::from)
        .or_else(|| {
            re!(r"(?i)github\.com/([\w.-]+/[\w.-]+)")
                .captures(field(m, "sourceUrl").as_str()?)
                .map(|c| c[1].trim_end_matches(".git").into())
        });
    let official = if suggested_unofficial {
        &Value::Null
    } else {
        field(u, "version")
    };
    Remote {
        nexus,
        github,
        version: official
            .as_str()
            .or_else(|| field(main, "version").as_str())
            .map(String::from),
        status: Some(compat::normalize(field(m, "compatibilityStatus").as_str()).into()),
        message: text(field(m, "compatibilitySummary")),
        name: text(field(m, "name")),
        broke_in: text(field(m, "brokeIn")),
        unofficial_version: text(field(unofficial, "version")).or_else(|| {
            suggested_unofficial
                .then(|| text(field(u, "version")))
                .flatten()
        }),
        unofficial_url: unofficial_url.or_else(|| {
            suggested_unofficial
                .then(|| text(field(u, "url")))
                .flatten()
        }),
        suggested_unofficial,
        ..Default::default()
    }
}
pub fn payload(cs: &[&mut ModComponent], v: &(Option<String>, Option<String>)) -> Value {
    let mods:Vec<_>=cs.iter().map(|c|json!({
        "Id": c.unique_id, "InstalledVersion": c.installed_version, "UpdateKeys": c.normalized_update_keys
    })).collect();
    json!({"Mods":mods, "GameVersion":v.0, "ApiVersion":v.1, "IncludeExtendedMetadata":true})
}
impl Engine {
    pub fn remote(&self, k: &str) -> AppResult<Remote> {
        Ok(self.db.get("remote", k)?.unwrap_or_default())
    }
    pub fn check_updates(
        &self,
        p: &ScanRequest,
        job: &str,
        mut cs: Vec<&mut ModComponent>,
        v: &(Option<String>, Option<String>),
    ) -> AppResult<HashMap<String, Value>> {
        let h = &self.http;
        let token = &self.cfg.github_token;
        let mut errors = vec![];
        if p.check_smapi {
            match self.network(github_client::release(h, token, "Pathoschild/SMAPI")) {
                Ok((ver, _)) => self.db.put("meta", "smapi", &ver)?,
                Err(e) => errors.push(e),
            }
        }
        let mut remotes = HashMap::new();
        let mut repos = HashSet::new();
        let mut ids = vec![];
        if p.check_remote {
            let rows = self.network(
                stream::iter(cs.chunks(100).map(|batch| async move {
                    Ok::<_, AppError>(
                        h.post("https://smapi.io/api/v3.0/mods")
                            .json(&payload(batch, v))
                            .send_checked()
                            .await?
                            .error_for_status()?
                            .json::<Vec<Value>>()
                            .await?,
                    )
                }))
                .buffer_unordered(5)
                .collect::<Vec<_>>(),
            );
            for chunk in rows {
                match chunk {
                    Ok(batch) => {
                        for row in batch {
                            if let Some(k) = field(&row, "id").as_str() {
                                remotes.insert(k.to_owned(), decode(&row));
                            }
                        }
                    }
                    Err(e) => errors.push(e),
                }
            }
            for c in &mut cs {
                let r = remotes
                    .entry(c.unique_id.clone())
                    .or_insert(self.remote(&c.unique_id)?);
                (c.normalized_update_keys, c.is_subordinate) =
                    scanner::normalize(&c.raw_update_keys, &c.unique_id, r.nexus.as_deref());
                for k in &c.normalized_update_keys {
                    if let Some(n) = k.strip_prefix("Nexus:") {
                        r.nexus = Some(n.into());
                        ids.push(n.into())
                    }
                    if let Some((_, repo)) = k
                        .split_once(':')
                        .filter(|x| x.0.eq_ignore_ascii_case("github"))
                    {
                        r.github = Some(repo.into())
                    }
                }
                if let Some(repo) = &r.github {
                    repos.insert(repo.clone());
                }
            }
        }
        let mut ps = if p.check_paired_translations {
            self.list_pairings()?
        } else {
            vec![]
        };
        for t in &ps {
            if t.source_type == "nexus" {
                ids.push(t.source_id.clone())
            } else if t.source_type == "github" {
                repos.insert(t.source_id.clone());
            }
        }
        let (meta, gh) = self.network(async {
            tokio::join!(
                nexus_client::metadata_partial(h, ids, true),
                stream::iter(repos.into_iter().map(|repo| async move {
                    let x = github_client::release(h, token, &repo).await;
                    (repo, x)
                }))
                .buffer_unordered(5)
                .collect::<HashMap<_, _>>()
            )
        });
        let (meta, mut failures) = meta?;
        self.http.cache_metadata(&meta)?;
        errors.append(&mut failures);
        errors.extend(gh.values().filter_map(|r| r.as_ref().err().cloned()));
        for error in &errors {
            self.emit(
                "scan_progress",
                job,
                0,
                cs.len(),
                "部分远端更新检查失败，保留缓存",
                Some(json!({"error":error.error,"message":error.message})),
            );
        }
        self.db.transaction(|| {
            for (k, mut r) in remotes {
                if !errors.is_empty() {
                    let old = self.remote(&k)?;
                    if r.nexus.as_ref().is_some_and(|n| !meta.contains_key(n)) {
                        r.file = old.file;
                        r.file_version = old.file_version;
                        r.files_checked = old.files_checked;
                        r.version = old.version.clone().or(r.version);
                    }
                    if r.github
                        .as_ref()
                        .is_some_and(|g| gh.get(g).is_some_and(Result::is_err))
                    {
                        r.asset = old.asset;
                        r.version = old.version.or(r.version);
                    }
                }
                if let Some(m) = r.nexus.as_ref().and_then(|n| meta.get(n)) {
                    if let Some(files) = m["files"].as_array() {
                        r.files_checked = true;
                        let installed = cs
                            .iter()
                            .find(|c| c.unique_id == k)
                            .map(|c| c.installed_version.as_str());
                        let file = nexus_client::newest_file(files, installed);
                        r.file = file.and_then(|f| nexus_client::int(&f["fileId"]));
                        r.file_version = file.and_then(|f| f["version"].as_str()).map(String::from);
                        r.version = r.file_version.clone();
                    }
                    if let Some(url) = nexus_client::thumb(m) {
                        self.db
                            .put("thumbnails", r.nexus.as_deref().unwrap_or_default(), &url)?
                    }
                    if let Some(v) = m["version"].as_str().filter(|v| {
                        !r.files_checked
                            && r.version.as_deref().is_none_or(|old| deps::newer(v, old))
                    }) {
                        r.version = Some(v.into())
                    }
                }
                if let Some(Ok((v, url))) = r.github.as_ref().and_then(|k| gh.get(k)) {
                    if r.version.as_deref().is_none_or(|old| !deps::newer(old, v)) {
                        r.version = Some(v.clone());
                        r.asset = url.clone()
                    }
                }
                self.db.put("remote", &k, &r)?
            }
            for t in &mut ps {
                if t.source_type == "nexus" {
                    if let Some(m) = meta.get(&t.source_id) {
                        nexus_client::fill(t, m)
                    }
                } else if let Some(Ok((v, _))) = gh.get(&t.source_id) {
                    t.latest_version = Some(v.clone())
                }
                self.db.put("translation_pairings", &t.id.to_string(), t)?
            }
            if errors.is_empty() {
                self.db.put("meta", "checked", &now())?;
            }
            Ok(())
        })?;
        Ok(meta)
    }
}
