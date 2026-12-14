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
    Ok(q.send().await?.error_for_status()?.json().await?)
}
pub async fn download(h: &reqwest::Client, url: &str, root: &Path) -> AppResult<PathBuf> {
    if !url.starts_with("https://") {
        return Err(invalid());
    }
    let mut r = h.get(url).send().await?.error_for_status()?;
    let ext = [url, r.url().as_str()]
        .iter()
        .find_map(|s| {
            let x = staging::ext(Path::new(s.split('?').next()?));
            matches!(x.as_str(), "zip" | "rar" | "7z").then_some(x)
        })
        .unwrap_or_else(|| "zip".into());
    let file = root.join(format!("{}.{}", id(), ext));
    let tmp = tempfile::NamedTempFile::new_in(root)?;
    let mut out = tokio::fs::File::from_std(tmp.reopen()?);
    while let Some(chunk) = r.chunk().await? {
        out.write_all(&chunk).await?
    }
    out.flush().await?;
    drop(out);
    tmp.persist(&file).map_err(|e| e.error)?;
    Ok(file)
}
impl Engine {
    fn batch(
        &mut self,
        urls: Vec<(String, AppResult<String>)>,
        auto: bool,
    ) -> AppResult<DownloadBatchResult> {
        let mut r = DownloadBatchResult {
            job_id: id(),
            ..Default::default()
        };
        let total = urls.len();
        let h = &self.http;
        let root = &self.root.join("staging");
        let paths = block(
            stream::iter(urls.into_iter().map(|(s, url)| async move {
                let file = match url {
                    Ok(url) => download(h, &url, root).await,
                    Err(e) => Err(e),
                };
                (s, file)
            }))
            .buffer_unordered(4)
            .collect::<Vec<_>>(),
        );
        for (s, res) in paths {
            match res.and_then(|p| {
                if auto {
                    self.stage(&p, None, Some(s)).map(Some)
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
    pub fn download_auto_github(
        &mut self,
        p: AutoGithubDownloadRequest,
    ) -> AppResult<DownloadBatchResult> {
        let mut urls = vec![];
        for s in self.lib()?.suites.clone() {
            if p.suite_keys
                .as_ref()
                .map_or(s.auto_downloadable, |v| v.contains(&s.suite_key))
            {
                let Some(repo) = s.github_repo else { continue };
                let url = if let Some(url) = self.remote(&s.primary_unique_id)?.asset {
                    Ok(url)
                } else {
                    block(release(&self.http, &self.cfg.github_token, &repo)).and_then(|(_, u)| {
                        u.ok_or_else(|| AppError::invalid("没有唯一的 ZIP 发布包"))
                    })
                };
                urls.push((s.suite_key, url))
            }
        }
        self.batch(urls, p.auto_stage)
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
        let h = &self.http;
        let key = &self.cfg.nexus_api_key;
        let urls = block(
            stream::iter(p.items.into_iter().map(|t| async move {
                (
                    t.suite_key,
                    nexus_client::link(h, key, &t.nexus_mod_id, t.file_id, &[]).await,
                )
            }))
            .buffer_unordered(4)
            .collect(),
        );
        self.batch(urls, true)
    }
}
