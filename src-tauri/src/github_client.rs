use super::*;
use futures_util::{stream, StreamExt};
use tokio::io::AsyncWriteExt;
pub async fn release(
    h: &reqwest::Client,
    token: &str,
    repo: &str,
) -> AppResult<(String, Option<String>)> {
    let v = releases(h, token, repo, "/latest").await?;
    let ver = v["tag_name"]
        .as_str()
        .ok_or_else(invalid)?
        .trim_start_matches('v')
        .into();
    let assets: Vec<_> = v["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["browser_download_url"].as_str())
        .filter(|s| s.starts_with("https://github.com/") && s.to_lowercase().ends_with(".zip"))
        .collect();
    Ok((ver, (assets.len() == 1).then(|| assets[0].to_owned())))
}
pub(super) async fn releases(
    h: &reqwest::Client,
    token: &str,
    repo: &str,
    suffix: &str,
) -> AppResult<Value> {
    if !re!(r"^[\w.-]+/[\w.-]+$").is_match(repo) {
        return Err(invalid());
    }
    let mut q = h.get(format!(
        "https://api.github.com/repos/{repo}/releases{suffix}"
    ));
    if !token.is_empty() {
        q = q.bearer_auth(token)
    }
    Ok(q.send_checked().await?.error_for_status()?.json().await?)
}
const DOWNLOAD_PREFIX: &str = ".sdv-dl-";

pub(super) fn clean_downloads(root: &Path) {
    if !root.is_absolute()
        || !root
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir() && !link(&m))
    {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if txt(entry.file_name()).starts_with(DOWNLOAD_PREFIX)
            && entry.metadata().is_ok_and(|m| m.is_file() && !link(&m))
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}
pub(super) fn download_client(idle: std::time::Duration) -> AppResult<reqwest::Client> {
    let client = reqwest::Client::builder()
        .user_agent("SDV-Mod-Manager/1.0")
        .redirect(Redirects::Public.policy(10))
        .https_only(!cfg!(test))
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(idle);
    #[cfg(test)]
    let client = client.no_proxy();
    Ok(client.build()?)
}
pub async fn download(h: &reqwest::Client, url: &str, root: &Path) -> AppResult<PathBuf> {
    if !(url.starts_with("https://") || cfg!(test) && url.starts_with("http://127.0.0.1:")) {
        return Err(invalid());
    }
    let mut r = h.get(url).send_checked().await?.error_for_status()?;
    let header = r
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|h| h.to_str().ok())
        .and_then(|v| re!(r#"(?i)filename\s*=\s*"?([^";]+)"#).captures(v))
        .map(|c| c[1].trim().to_owned());
    let original = reqwest::Url::parse(url).ok();
    let filename = [
        header.as_deref(),
        r.url().path_segments().and_then(|mut s| s.next_back()),
        original
            .as_ref()
            .and_then(|u| u.path_segments()?.next_back()),
    ]
    .into_iter()
    .flatten()
    .find(|name| {
        name.len() < 180
            && leaf(name).is_ok()
            && matches!(staging::ext(Path::new(name)).as_str(), "zip" | "rar" | "7z")
    })
    .unwrap_or("download.zip");
    let file = root.join(format!("{}-{filename}", id()));
    let tmp = tempfile::Builder::new()
        .prefix(DOWNLOAD_PREFIX)
        .tempfile_in(root)?;
    let mut out = tokio::fs::File::from_std(tmp.reopen()?);
    while let Some(chunk) = r.chunk().await? {
        out.write_all(&chunk).await?
    }
    out.flush().await?;
    drop(out);
    tmp.persist(&file).map_err(|e| e.error)?;
    Ok(file)
}

/// 按 (nexus_mod_id, file_id) 聚合的下载目标，保留同源关联的全部套件键
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GroupedNexusTarget {
    pub nexus_mod_id: String,
    pub file_id: i64,
    pub role: String,
    pub suite_keys: Vec<String>,
}

/// 聚合相同 (nexus_mod_id, file_id) 的下载项，保留全部同源 suite_key，避免合集包丢失其余绑定模组
pub(super) fn premium_target_groups(items: Vec<NexusDownloadTarget>) -> Vec<GroupedNexusTarget> {
    let mut index = HashMap::<(String, i64), usize>::new();
    let mut out: Vec<GroupedNexusTarget> = vec![];
    for t in items {
        let key = (t.nexus_mod_id.clone(), t.file_id);
        if let Some(&pos) = index.get(&key) {
            if !t.suite_key.is_empty() && !out[pos].suite_keys.contains(&t.suite_key) {
                out[pos].suite_keys.push(t.suite_key);
            }
        } else {
            let mut suite_keys = vec![];
            if !t.suite_key.is_empty() {
                suite_keys.push(t.suite_key);
            }
            index.insert(key, out.len());
            out.push(GroupedNexusTarget {
                nexus_mod_id: t.nexus_mod_id,
                file_id: t.file_id,
                role: t.role,
                suite_keys,
            });
        }
    }
    out
}

#[cfg(test)]
pub(super) fn premium_targets(items: Vec<NexusDownloadTarget>) -> Vec<NexusDownloadTarget> {
    premium_target_groups(items)
        .into_iter()
        .map(|g| NexusDownloadTarget {
            nexus_mod_id: g.nexus_mod_id,
            file_id: g.file_id,
            role: g.role,
            suite_key: g.suite_keys.into_iter().next().unwrap_or_default(),
        })
        .collect()
}
pub(super) enum Source {
    Github(String),
    Nexus(String, i64),
}
impl Source {
    pub(super) fn key(&self) -> String {
        match self {
            Self::Github(url) => format!("github:{url}"),
            Self::Nexus(n, f) => format!("nexus:{n}:{f}"),
        }
    }
}
impl Engine {
    pub(super) fn batch(
        &mut self,
        targets: Vec<(Vec<String>, AppResult<Source>)>,
        auto: bool,
    ) -> AppResult<DownloadBatchResult> {
        let mut r = DownloadBatchResult {
            job_id: id(),
            ..Default::default()
        };
        let mut seen = HashMap::<String, usize>::new();
        let mut deduped: Vec<(Vec<String>, AppResult<Source>)> = vec![];
        for (suites, source) in targets {
            if let Ok(src) = &source {
                let key = src.key();
                if let Some(&pos) = seen.get(&key) {
                    for sk in suites {
                        if !sk.is_empty() && !deduped[pos].0.contains(&sk) {
                            deduped[pos].0.push(sk);
                        }
                    }
                    continue;
                }
                seen.insert(key, deduped.len());
            }
            deduped.push((suites, source));
        }
        let mut reservations = vec![];
        let mut tasks = vec![];
        for (suites, source) in deduped {
            let key = source.as_ref().map(Source::key).unwrap_or_default();
            if let Ok(src) = &source {
                // 已装好且仍为最新的同一来源文件不再重复下载与安装
                if self.is_source_installed_and_latest(&suites, src)? {
                    r.skipped += 1;
                    continue;
                }
                if auto {
                    if let Some(i) = self.staged_source(&key)? {
                        r.staged_items.push(i);
                        r.succeeded += 1;
                        continue;
                    }
                }
            }
            if let Ok(Source::Nexus(n, f)) = &source {
                reservations.push(self.reserve_nexus(n, *f)?);
            }
            tasks.push((suites, key, source));
        }
        let root = if auto {
            self.root.join("staging")
        } else {
            PathBuf::from(&self.cfg.public.downloads_dir)
        };
        if !tasks.is_empty() && (!root.is_absolute() || !root.is_dir()) {
            return Err(AppError::invalid("下载目录不可用"));
        }
        let total = tasks.len() + r.succeeded as usize;
        let downloading_keys: Vec<String> = tasks
            .iter()
            .filter(|(_, key, src)| !key.is_empty() && src.is_ok())
            .map(|(_, key, _)| key.clone())
            .collect();
        for key in &downloading_keys {
            let _ = self.set_download_state(key, Some("downloading"));
        }
        let (api, client, token, dir) =
            (&self.http, &self.downloads, &self.cfg.nexus_api_key, &root);
        let paths = self.network(
            stream::iter(tasks.into_iter().map(|(suites, key, source)| async move {
                let file = async {
                    let url = match source? {
                        Source::Github(url) => url,
                        Source::Nexus(n, f) => nexus_client::link(api, token, &n, f, &[]).await?,
                    };
                    download(client, &url, dir).await
                }
                .await;
                (suites, key, file)
            }))
            .buffer_unordered(4)
            .collect::<Vec<_>>(),
        );
        for key in &downloading_keys {
            let _ = self.set_download_state(key, None);
        }
        self.invalidate_library();
        for (suites, key, file) in paths {
            match file.and_then(|p| {
                if auto {
                    self.stage_source_with_suites(&p, None, suites, None, &key)
                        .map(Some)
                        .inspect_err(|_| {
                            let _ = fs::remove_file(&p);
                        })
                } else {
                    Ok(None)
                }
            }) {
                Ok(item) => {
                    r.succeeded += 1;
                    r.staged_items.extend(item)
                }
                Err(e) => {
                    r.failed += 1;
                    r.errors.push(e.to_string())
                }
            }
            self.emit(
                "download_progress",
                &r.job_id,
                (r.failed + r.succeeded) as _,
                total,
                "下载处理完成",
                None,
            )
        }
        Ok(r)
    }
    pub(super) fn github_targets(
        &mut self,
        p: &AutoGithubDownloadRequest,
    ) -> AppResult<Vec<(String, AppResult<Source>)>> {
        let mut targets = vec![];
        for s in self.lib()?.suites.clone() {
            if !p
                .suite_keys
                .as_ref()
                .map_or(s.auto_downloadable, |keys| keys.contains(&s.suite_key))
            {
                continue;
            }
            let source = if s.deferred_until_translation {
                Err(AppError::invalid(format!("{} 已暂缓更新", s.display_name)))
            } else if let Some(url) = self.remote(&s.primary_unique_id)?.asset {
                Ok(url)
            } else if let Some(repo) = s.github_repo {
                self.network(release(&self.http, &self.cfg.github_token, &repo))
                    .and_then(|(_, u)| u.ok_or_else(|| AppError::invalid("没有唯一的 ZIP 发布包")))
            } else {
                continue;
            };
            targets.push((s.suite_key, source.map(Source::Github)));
        }
        Ok(targets)
    }
    pub fn download_auto_github(
        &mut self,
        p: AutoGithubDownloadRequest,
    ) -> AppResult<DownloadBatchResult> {
        let targets = self
            .github_targets(&p)?
            .into_iter()
            .map(|(sk, src)| (vec![sk], src))
            .collect();
        self.batch(targets, p.auto_stage)
    }
    pub fn download_nexus_premium(
        &mut self,
        p: NexusPremiumDownloadRequest,
    ) -> AppResult<DownloadBatchResult> {
        if self.cfg.public.nexus_account_mode != "premium" {
            return Err(AppError::new(
                "PREMIUM_REQUIRED",
                "免费账户请使用官方 nxm 链接",
            ));
        }
        let targets = premium_target_groups(p.items)
            .into_iter()
            .map(|g| (g.suite_keys, Ok(Source::Nexus(g.nexus_mod_id, g.file_id))))
            .collect();
        self.batch(targets, true)
    }
}
