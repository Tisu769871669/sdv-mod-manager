use super::*;
#[cfg(windows)]
use winreg::{enums::HKEY_CURRENT_USER, RegKey};
#[cfg(windows)]
const KEY: &str = r"Software\Classes\nxm";
#[cfg(windows)]
fn command() -> AppResult<String> {
    Ok(format!("\"{}\" \"%1\"", txt(std::env::current_exe()?)))
}
pub fn registered() -> bool {
    #[cfg(windows)]
    {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(format!(r"{KEY}\shell\open\command"))
            .and_then(|k| k.get_value::<String, _>(""))
            .is_ok_and(|c| command().is_ok_and(|v| v == c))
    }
    #[cfg(not(windows))]
    {
        false
    }
}
type ParsedLink = (String, i64, Vec<(String, String)>);
pub fn parse(s: &str) -> AppResult<ParsedLink> {
    let u = reqwest::Url::parse(s).map_err(|_| invalid())?;
    if u.scheme() != "nxm" || u.host_str() != Some("stardewvalley") {
        return Err(invalid());
    }
    let re = re!(r"^/mods/(\d+)/files/(\d+)/?$");
    let v = re.captures(u.path()).ok_or_else(invalid)?;
    let args = u
        .query_pairs()
        .filter(|(k, _)| matches!(&**k, "key" | "expires"))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    Ok((v[1].into(), v[2].parse().map_err(|_| invalid())?, args))
}
impl Engine {
    pub fn register_nxm_protocol(&self) -> AppResult<NxmStatus> {
        #[cfg(windows)]
        {
            let cmd = command()?;
            let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY)?;
            key.set_value("", &"URL:Nexus Mod Manager")?;
            key.set_value("URL Protocol", &"")?;
            key.create_subkey(r"shell\open\command")?
                .0
                .set_value("", &cmd)?;
            Ok(NxmStatus {
                registered: registered(),
                command: Some(cmd),
                message: "已注册 nxm 协议".into(),
            })
        }
        #[cfg(not(windows))]
        Err(AppError::new("UNSUPPORTED_PLATFORM", "需要 Windows"))
    }
    pub fn unregister_nxm_protocol(&self) -> AppResult<NxmStatus> {
        #[cfg(windows)]
        {
            if !registered() {
                return Err(AppError::invalid("当前协议不属于此程序"));
            }
            RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(KEY)?;
            Ok(NxmStatus {
                message: "已注销 nxm 协议".into(),
                ..Default::default()
            })
        }
        #[cfg(not(windows))]
        Err(AppError::new("UNSUPPORTED_PLATFORM", "需要 Windows"))
    }
    pub fn ingest_nxm_url(&mut self, p: NxmIngestRequest) -> AppResult<StagingItem> {
        let (n, f, q) = parse(&p.nxm_url)?;
        if q.is_empty() && self.cfg.public.nexus_account_mode != "premium" {
            return Err(AppError::new(
                "PREMIUM_REQUIRED",
                "免费账户需要带授权的官方链接",
            ));
        }
        if let Some(i) = self.existing_nexus(&n, f)? {
            let (i, _) = self.try_auto_install_nxm(i)?;
            return Ok(i);
        }
        let _reservation = self.reserve_nexus(&n, f)?;
        let src_key = format!("nexus:{n}:{f}");
        let manual_key = format!("nexus:{n}:manual");
        let _ = self.set_download_state(&src_key, Some("downloading"));
        let _ = self.set_download_state(&manual_key, None);
        let download_res = (|| {
            let url = self.network(nexus_client::link(
                &self.http,
                &self.cfg.nexus_api_key,
                &n,
                f,
                &q,
            ))?;
            self.network(github_client::download(
                &self.downloads,
                &url,
                &self.root.join("staging"),
            ))
        })();
        let _ = self.set_download_state(&src_key, None);
        let file = download_res?;
        self.invalidate_library();
        let item = self.stage_nxm_download(&n, f, &file).inspect_err(|_| {
            let _ = fs::remove_file(&file);
        })?;
        let (item, auto_job_id) = self.try_auto_install_nxm(item)?;
        let msg = if auto_job_id.is_some() {
            "已接收 Nexus 下载并自动安装完成"
        } else {
            "已接收 Nexus 下载"
        };
        let payload = if let Some(jid) = auto_job_id {
            json!({"item": item, "auto_installed": true, "job_id": jid})
        } else {
            json!(item)
        };
        self.emit("nxm_received", &item.stage_id, 1, 1, msg, Some(payload));
        Ok(item)
    }
    fn existing_nexus(&mut self, n: &str, f: i64) -> AppResult<Option<StagingItem>> {
        let Some(i) = self.staged_source(&format!("nexus:{n}:{f}"))? else {
            return Ok(None);
        };
        self.stage_nxm_download(n, f, Path::new(&i.source_path))
            .map(Some)
    }
    pub(super) fn stage_nxm_download(
        &mut self,
        n: &str,
        f: i64,
        file: &Path,
    ) -> AppResult<StagingItem> {
        let intent_id = format!("{n}:{f}");
        if let Some(intent) = self.db.get("pending_nexus_intents", &intent_id)? {
            return self.stage_bundle_file(file, &intent);
        }
        // 保留所有绑定该 Nexus 来源的套件键，支持免费账号接收多目标汉化合集包
        let keys: Vec<String> = self
            .list_pairings()?
            .into_iter()
            .filter(|p| p.source_type == "nexus" && p.source_id == n)
            .map(|t| t.suite_key)
            .collect();
        self.stage_source_with_suites(file, None, keys, None, &format!("nexus:{n}:{f}"))
    }
}
