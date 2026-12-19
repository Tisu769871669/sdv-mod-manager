use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use futures_util::{stream, StreamExt};
const MAX: u64 = 2 * 1024 * 1024;
pub fn safe(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.') {
                (b as char).to_string()
            } else {
                format!("_{b:02x}")
            }
        })
        .collect()
}
/// 判断原子替换（persist）错误是否为 Windows 上杀软或游戏读取瞬间的可重试占用（ACCESS_DENIED / SHARING_VIOLATION）
fn is_transient_persist_err(e: &std::io::Error) -> bool {
    // Windows：5 = ACCESS_DENIED，32 = SHARING_VIOLATION，33 = LOCK_VIOLATION；其他平台只看 PermissionDenied
    e.kind() == std::io::ErrorKind::PermissionDenied
        || cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

pub fn atomic(path: &Path, data: &[u8]) -> AppResult<()> {
    use std::io::Write;
    let lp = long_path(path);
    let mut file = tempfile::NamedTempFile::new_in(lp.parent().ok_or_else(invalid)?)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    const MAX_ATTEMPTS: usize = 5;
    for attempt in 0..MAX_ATTEMPTS {
        match file.persist(&lp) {
            Ok(_) => return Ok(()),
            Err(err) => {
                if !is_transient_persist_err(&err.error) || attempt + 1 == MAX_ATTEMPTS {
                    return Err(err.error.into());
                }
                file = err.file;
                std::thread::sleep(std::time::Duration::from_millis(60 * (attempt as u64 + 1)));
            }
        }
    }
    Ok(())
}
fn mime(bytes: &[u8]) -> AppResult<&'static str> {
    if bytes.len() > MAX as usize {
        return Err(invalid());
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("png")
    } else if bytes.starts_with(&[255, 216, 255]) {
        Ok("jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Ok("webp")
    } else {
        Err(AppError::invalid("需要 PNG、JPEG 或 WebP 图片"))
    }
}
fn image(path: &Path) -> AppResult<Vec<u8>> {
    let m = path.symlink_metadata()?;
    if link(&m)
        || !m.is_file()
        || m.len() > MAX
        || !matches!(staging::ext(path).as_str(), "png" | "jpg" | "jpeg" | "webp")
    {
        return Err(invalid());
    }
    let data = fs::read(path)?;
    mime(&data)?;
    Ok(data)
}
fn label(dict: &[Value], key: &str, suffixes: &[&str]) -> Option<String> {
    for d in dict {
        for prefix in ["config.", "gmcm.", ""] {
            for s in suffixes {
                if let Some(v) = scanner::field(d, &format!("{prefix}{key}.{s}")).as_str() {
                    return Some(v.into());
                }
            }
        }
    }
    None
}
impl Engine {
    fn thumb_file(&self, name: &str) -> AppResult<PathBuf> {
        checked(&self.root, &format!("thumbnails/{}", leaf(name)?))
    }
    pub fn avatar_path(&self, s: &ModSuite) -> AppResult<Option<(PathBuf, &'static str)>> {
        let find = |prefix: &str| -> AppResult<Option<PathBuf>> {
            for ext in ["png", "jpeg", "jpg", "webp"] {
                let p = self.thumb_file(&format!("{prefix}.{ext}"))?;
                if p.is_file() && p.metadata()?.len() <= MAX {
                    return Ok(Some(p));
                }
            }
            Ok(None)
        };
        if let Some(p) = find(&format!("custom_{}", safe(&s.suite_key)))? {
            return Ok(Some((p, "custom")));
        }
        for c in &s.components {
            for name in [
                "preview.png",
                "thumbnail.png",
                "icon.png",
                "assets/icon.png",
            ] {
                let p = self.mods().join(&c.rel_path).join(name);
                if p.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX) {
                    return Ok(Some((
                        checked(self.mods(), &format!("{}/{name}", c.rel_path))?,
                        "local_mod_image",
                    )));
                }
            }
        }
        if let Some(n) = &s.nexus_mod_id {
            if let Some(p) = find(&format!("nexus_{}", safe(n)))? {
                return Ok(Some((p, "cached_nexus")));
            }
        }
        Ok(None)
    }
    fn avatar(&self, s: &ModSuite) -> AppResult<AvatarResult> {
        let (source, data_url) = if let Some((p, src)) = self.avatar_path(s)? {
            let b = image(&p)?;
            (
                src,
                Some(format!(
                    "data:image/{};base64,{}",
                    mime(&b)?,
                    STANDARD.encode(b)
                )),
            )
        } else {
            ("none", None)
        };
        Ok(AvatarResult {
            suite_key: s.suite_key.clone(),
            source: source.into(),
            data_url,
        })
    }
    pub fn get_avatar_batch(&mut self, p: SuiteKeysPayload) -> AppResult<HashMap<String, String>> {
        let mut out = HashMap::new();
        for k in p.suite_keys {
            if let Ok(s) = self.suite(&k) {
                if let Ok(AvatarResult {
                    data_url: Some(u), ..
                }) = self.avatar(&s)
                {
                    out.insert(k, u);
                }
            }
        }
        Ok(out)
    }
    pub fn set_suite_avatar(&mut self, p: SetSuiteAvatarRequest) -> AppResult<AvatarResult> {
        let s = self.suite(&p.suite_key)?;
        let key = safe(&s.suite_key);
        let mut keep = None;
        if let Some(src) = p.source_path {
            let data = image(Path::new(&src))?;
            let dst = self.thumb_file(&format!("custom_{key}.{}", mime(&data)?))?;
            atomic(&dst, &data)?;
            keep = Some(dst)
        }
        for x in ["png", "jpg", "jpeg", "webp"] {
            let path = self.thumb_file(&format!("custom_{key}.{x}"))?;
            if path.exists() && Some(&path) != keep.as_ref() {
                fs::remove_file(path)?
            }
        }
        self.invalidate_library();
        self.avatar(&s)
    }
    pub fn sync_nexus_thumbnails(
        &mut self,
        p: SyncThumbnailsRequest,
    ) -> AppResult<SyncThumbnailsResult> {
        let ids: Vec<_> = self
            .lib()?
            .suites
            .iter()
            .filter(|s| {
                p.suite_keys
                    .as_ref()
                    .is_none_or(|v| v.contains(&s.suite_key))
            })
            .filter_map(|s| s.nexus_mod_id.clone())
            .collect();
        let mut r = SyncThumbnailsResult {
            job_id: id(),
            ..Default::default()
        };
        let mut urls = vec![];
        for chunk in ids.chunks(20) {
            let m = match self.fetch_metadata(chunk.to_vec(), false) {
                Ok(m) => m,
                Err(_) => {
                    r.failed += chunk.len() as u64;
                    continue;
                }
            };
            for n in chunk {
                if let Some(url) = m.get(n).and_then(nexus_client::thumb) {
                    self.db.put("thumbnails", n, &url)?;
                    r.fetched_urls += 1;
                    urls.push((n.clone(), url))
                } else {
                    r.failed += 1
                }
            }
        }
        self.invalidate_library();
        if p.download_local_cache {
            let (downloaded, failed) = self.cache_thumbnails(urls, Some(&r.job_id))?;
            r.downloaded_files = downloaded;
            r.failed += failed;
        }
        Ok(r)
    }
    pub(super) fn cache_thumbnails(
        &self,
        urls: Vec<(String, String)>,
        job: Option<&str>,
    ) -> AppResult<(u64, u64)> {
        let (mut downloaded, mut failed) = (0, 0);
        // 公共图片不携带凭据，允许跳转至 HTTPS CDN，保留原有的总超时。
        let h = &self.images;
        let total = urls.len();
        let mut results = stream::iter(urls.into_iter().map(|(n, url)| async move {
            let mut resp = h.get(url).send_checked().await?.error_for_status()?;
            let mut b = vec![];
            while let Some(chunk) = resp.chunk().await? {
                if b.len() + chunk.len() > MAX as usize {
                    return Err(invalid());
                }
                b.extend_from_slice(&chunk)
            }
            let ext = mime(&b)?;
            Ok::<_, AppError>((format!("nexus_{n}.{ext}"), b))
        }))
        .buffer_unordered(6);
        let mut i = 0;
        while let Some(result) = self.network(results.next()) {
            i += 1;
            match result {
                Ok((name, b)) => match self.thumb_file(&name).and_then(|path| atomic(&path, &b)) {
                    Ok(()) => downloaded += 1,
                    Err(err) if job.is_some() => return Err(err),
                    Err(_) => failed += 1,
                },
                Err(_) => failed += 1,
            }
            if let Some(job) = job {
                self.emit("download_progress", job, i, total, "缓存封面", None)
            }
        }
        Ok((downloaded, failed))
    }
    fn backup_config(&self, c: &ModComponent) -> AppResult<PathBuf> {
        checked(
            &self.root,
            &format!("backups/configs/{}.json.bak", safe(&c.unique_id)),
        )
    }
    fn archive_config(&self, c: &ModComponent, path: &Path) -> AppResult<()> {
        if path.try_exists()? {
            let history = checked(
                &self.root,
                &format!("backups/configs/{}.history", safe(&c.unique_id)),
            )?;
            fs::create_dir_all(&history)?;
            let stamp = chrono::Utc::now().format("%Y%m%d%H%M%S%9f");
            atomic(
                &history.join(format!("{stamp}-{}.bak", id())),
                &fs::read(path)?,
            )?;
            let files: Vec<_> = staging::files(&history)?
                .into_iter()
                .filter(|p| {
                    p.parent() == Some(history.as_path())
                        && p.file_name().and_then(|n| n.to_str()).is_some_and(|name| {
                            re!(r"^[0-9]{23}-[a-f0-9-]{32,36}\.bak$").is_match(name)
                        })
                })
                .collect();
            let excess = files.len().saturating_sub(4);
            for old in files.into_iter().take(excess) {
                fs::remove_file(old)?
            }
        }
        Ok(())
    }
    fn rotate_config(&self, c: &ModComponent, path: &Path) -> AppResult<()> {
        let latest = self.backup_config(c)?;
        self.archive_config(c, &latest)?;
        atomic(&latest, &fs::read(path)?)
    }
    fn config_file(&self, c: &ModComponent) -> AppResult<ModConfigFile> {
        let dir = checked(self.mods(), &c.rel_path)?;
        let path = checked(&dir, "config.json")?;
        let raw_json = if path.is_file() {
            fs::read_to_string(&path)?
        } else {
            "{}".into()
        };
        let v = jsonc::parse(raw_json.as_bytes().to_vec())?;
        let dict: Vec<_> = ["i18n/zh.json", "i18n/default.json"]
            .iter()
            .filter_map(|k| jsonc::read(checked(&dir, k).ok()?).ok())
            .collect();
        let fields = v
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| ConfigFieldItem {
                key: k.clone(),
                value: v.clone(),
                value_type: match v {
                    Value::Bool(_) => "boolean",
                    Value::Number(_) => "number",
                    Value::String(_) => "string",
                    Value::Array(_) => "array",
                    Value::Object(_) => "object",
                    Value::Null => "null",
                }
                .into(),
                label_zh: label(&dict, k, &["name", "title", "label"]),
                desc_zh: label(&dict, k, &["tooltip", "description", "desc", "help"]),
            })
            .collect();
        Ok(ModConfigFile {
            unique_id: c.unique_id.clone(),
            component_name: c.name.clone(),
            rel_path: c.rel_path.clone(),
            config_path: txt(&path),
            exists: path.is_file(),
            has_backup: self.backup_config(c)?.is_file(),
            raw_json,
            fields,
        })
    }
    pub fn get_mod_configs(&mut self, p: SuiteKeyPayload) -> AppResult<SuiteConfigsResponse> {
        let s = self.suite(&p.suite_key)?;
        let configs = s
            .components
            .iter()
            .map(|c| self.config_file(c))
            .collect::<AppResult<_>>()?;
        Ok(SuiteConfigsResponse {
            suite_key: p.suite_key,
            display_name: s.display_name,
            configs,
        })
    }
    pub fn save_mod_config(&mut self, p: SaveModConfigRequest) -> AppResult<ModConfigFile> {
        self.guard()?;
        let start = Instant::now();
        let c = self.component(&p.unique_id)?;
        let path = checked(self.mods(), &format!("{}/config.json", c.rel_path))?;
        let v = match (p.entries, p.raw_json) {
            (Some(map), None) => {
                let mut obj = if path.exists() {
                    jsonc::read(&path)?
                } else {
                    json!({})
                };
                obj.as_object_mut().ok_or_else(invalid)?.extend(map);
                obj
            }
            (None, Some(raw)) => jsonc::parse(raw.into_bytes())?,
            _ => return Err(invalid()),
        };
        if !v.is_object() {
            return Err(invalid());
        }
        if path.is_file() {
            self.rotate_config(&c, &path)?
        }
        jsonc::write(&path, &v)?;
        self.invalidate_library();
        let _ = self.sync_npc_looks_if_installed();
        self.record(&id(), "save_config", 1, start, None)?;
        self.config_file(&c)
    }
    pub fn restore_mod_config_backup(&mut self, p: UniqueIdPayload) -> AppResult<ModConfigFile> {
        self.guard()?;
        let c = self.component(&p.unique_id)?;
        let bytes = fs::read(self.backup_config(&c)?)?;
        if !jsonc::parse(bytes.clone())?.is_object() {
            return Err(AppError::invalid("配置备份格式无效，当前配置未改动"));
        }
        let path = checked(self.mods(), &format!("{}/config.json", c.rel_path))?;
        self.archive_config(&c, &path)?;
        atomic(&path, &bytes)?;
        self.invalidate_library();
        let _ = self.sync_npc_looks_if_installed();
        self.config_file(&c)
    }
}
