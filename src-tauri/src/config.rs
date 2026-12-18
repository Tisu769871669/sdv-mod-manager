use super::*;
use serde::{Deserialize, Serialize};
pub fn data_dir(exe: &Path, custom: Option<PathBuf>) -> PathBuf {
    if let Some(p) = custom.filter(|p| !p.as_os_str().is_empty()) {
        return std::path::absolute(&p).unwrap_or(p);
    }
    let mut dir = exe.parent().unwrap_or(Path::new("."));
    if !dir.join("portable.mode").exists() {
        if dir.ends_with("deps") {
            dir = dir.parent().unwrap_or(dir)
        }
        for mode in ["debug", "release"] {
            if dir.ends_with(format!("src-tauri/target/{mode}")) {
                dir = dir.ancestors().nth(3).unwrap_or(dir);
                break;
            }
        }
    }
    dir.join("data")
}
pub fn logs() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_default()
        .join("StardewValley/ErrorLogs")
}
fn find_game() -> Option<PathBuf> {
    let mut roots = vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"D:\Steam"),
    ];
    #[cfg(windows)]
    if let Ok(reg) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
    {
        if let Ok(s) = reg.get_value::<String, _>("SteamPath") {
            roots.insert(0, s.into())
        }
    }
    let re = re!(r#""(?:path|\d+)"\s+"([^"]+)""#);
    for root in roots.clone() {
        if let Ok(v) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            roots.extend(
                re.captures_iter(&v)
                    .map(|m| PathBuf::from(m[1].replace("\\\\", "\\"))),
            )
        }
    }
    roots
        .into_iter()
        .map(|r| r.join("steamapps/common/Stardew Valley"))
        .find(|p| {
            p.join("Stardew Valley.exe").is_file() || p.join("StardewModdingAPI.exe").is_file()
        })
}
pub fn drift(game: &str, mods: &str) -> StardropDriftInfo {
    let mut d = StardropDriftInfo {
        active_path: Some(game.into()),
        ..Default::default()
    };
    #[cfg(test)]
    let roots = [Some(PathBuf::from(game))];
    #[cfg(not(test))]
    let roots = [dirs::data_dir(), dirs::document_dir(), Some(game.into())];
    for root in roots.into_iter().flatten() {
        let Ok(s) = fs::read_to_string(root.join("Stardrop/Data/Settings.json")) else {
            continue;
        };
        for m in
            re!(r#""(SMAPIFolderPath|ModFolderPath)"\s*:\s*("(?:\\.|[^"\\])*")"#).captures_iter(&s)
        {
            let Ok(mut p) = serde_json::from_str::<PathBuf>(&m[2]) else {
                continue;
            };
            if p.as_os_str().is_empty() {
                continue;
            }
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
                p.pop();
            }
            let current = if &m[1] == "ModFolderPath" { mods } else { game };
            if !txt(&p)
                .replace('/', "\\")
                .trim_end_matches('\\')
                .eq_ignore_ascii_case(current.replace('/', "\\").trim_end_matches('\\'))
            {
                d.detected = true;
                d.stardrop_path = Some(txt(p));
                return d;
            }
        }
    }
    d
}
/// 从 `<name>.deps.json` 提取三段式版本号（回退辅助）
pub(super) fn deps_json_version(game_dir: &Path, name: &str) -> Option<String> {
    let s = fs::read_to_string(game_dir.join(format!("{name}.deps.json"))).ok()?;
    let v = s.split_once(&format!("\"{name}/"))?.1.split('"').next()?;
    Some(v.split('.').take(3).collect::<Vec<_>>().join("."))
}

/// 从 `smapi-internal` 目录下的配置文件提取 SMAPI 版本号（回退辅助）
pub(super) fn smapi_internal_version(game_dir: &Path) -> Option<String> {
    for name in [
        "SMAPI.deps.json",
        "SMAPI.Toolkit.deps.json",
        "SMAPI.runtimeconfig.json",
    ] {
        let p = game_dir.join("smapi-internal").join(name);
        if let Ok(text) = fs::read_to_string(p) {
            if let Some(c) =
                re!(r"(?:SMAPI(?:\.Toolkit)?|StardewModdingAPI)/(\d+\.\d+\.\d+)").captures(&text)
            {
                return Some(c[1].into());
            }
        }
    }
    None
}

pub fn versions(game: &str, log: &Path) -> (Option<String>, Option<String>) {
    let game_dir = Path::new(game);
    // V1.5 F2：优先直接读取两份核心 DLL 的 PE 版本资源，避免被未更新的旧日志头或复制自游戏的 deps.json 误导
    let mut g = pe_version::read_normalized_version(&game_dir.join("Stardew Valley.dll"))
        .or_else(|| deps_json_version(game_dir, "Stardew Valley"));
    let mut a = pe_version::read_normalized_version(&game_dir.join("StardewModdingAPI.dll"))
        .or_else(|| deps_json_version(game_dir, "StardewModdingAPI"))
        .or_else(|| smapi_internal_version(game_dir));
    if g.is_none() || a.is_none() {
        use std::io::BufRead;
        if let Ok(f) = fs::File::open(log.join("SMAPI-latest.txt")) {
            if let Some(Ok(s)) = std::io::BufReader::new(f).lines().next() {
                if let Some(c) = re!(r"SMAPI ([\w.-]+) with Stardew Valley ([\d.]+)").captures(&s) {
                    a.get_or_insert(c[1].into());
                    g.get_or_insert(c[2].into());
                }
            }
        }
    }
    (g, a)
}
pub fn detect() -> DetectedPaths {
    let g = find_game();
    let l = logs();
    let m = g.as_ref().map(|p| txt(p.join("Mods")));
    let game = g.map(txt);
    let path = game.as_deref().unwrap_or_default();
    let (game_version, smapi_version) = versions(path, &l);
    DetectedPaths {
        stardrop_path_mismatch: drift(path, m.as_deref().unwrap_or_default()),
        game_dir: game,
        mods_dir: m,
        saves_dir: dirs::data_dir().map(|p| txt(p.join("StardewValley/Saves"))),
        smapi_log_dir: Some(txt(l)),
        seven_zip_path: [
            r"C:\Program Files\7-Zip\7z.exe",
            r"D:\Program Files\7-Zip\7z.exe",
            r"C:\Program Files (x86)\7-Zip\7z.exe",
        ]
        .into_iter()
        .map(PathBuf::from)
        .chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .map(|d| d.join("7z.exe")),
        )
        .find(|p| p.is_file())
        .map(txt),
        game_version,
        smapi_version,
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(flatten)]
    pub public: SettingsPublic,
    #[serde(default)]
    pub nexus_api_key: String,
    #[serde(default)]
    pub github_token: String,
    #[serde(default)]
    pub llm_api_key: String,
}
impl Default for Config {
    fn default() -> Self {
        Self::new(Default::default())
    }
}
pub(super) fn validate_url(raw: &str) -> AppResult<()> {
    let u = reqwest::Url::parse(raw).map_err(|_| invalid())?;
    let local = u.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    if !(u.scheme() == "https" || u.scheme() == "http" && local)
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err(AppError::invalid(
            "远程服务须使用 HTTPS，地址不得包含凭据、查询参数或片段",
        ));
    }
    Ok(())
}
impl Config {
    /// 严格解析 `settings.json` 字节流（合并默认字段并清洗密钥空白），失败时返回解析错误而不改名原文件。
    pub(super) fn parse_bytes(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let saved = serde_json::from_slice::<Value>(bytes)?;
        let mut defaults = serde_json::to_value(Self::default())?;
        let mut cfg = if let Value::Object(fields) = saved {
            defaults.as_object_mut().expect("配置对象").extend(fields);
            serde_json::from_value::<Self>(defaults)?
        } else {
            serde_json::from_value::<Self>(saved)?
        };
        cfg.github_token = cfg.github_token.trim().into();
        cfg.llm_api_key = cfg.llm_api_key.trim().into();
        cfg.nexus_api_key = cfg.nexus_api_key.trim().into();
        cfg.flags();
        Ok(cfg)
    }
    pub(super) fn load(path: &Path, detect: impl FnOnce() -> DetectedPaths) -> AppResult<Self> {
        if !path.try_exists()? {
            return Ok(Self::new(detect()));
        }
        let bytes = fs::read(path)?;
        match Self::parse_bytes(&bytes) {
            Ok(cfg) => Ok(cfg),
            Err(_) => {
                fs::rename(
                    path,
                    path.with_file_name(format!(
                        "settings.json.bad-{}-{}",
                        chrono::Utc::now().timestamp_millis(),
                        id()
                    )),
                )?;
                Ok(Self::new(detect()))
            }
        }
    }
    pub fn new(p: DetectedPaths) -> Self {
        Self {
            public: SettingsPublic {
                game_dir: p.game_dir.unwrap_or_default(),
                mods_dir: p.mods_dir.unwrap_or_default(),
                saves_dir: p.saves_dir.unwrap_or_default(),
                downloads_dir: dirs::download_dir().map(txt).unwrap_or_default(),
                seven_zip_path: p.seven_zip_path.unwrap_or_default(),
                nexus_account_mode: "free".into(),
                ollama_base_url: "http://127.0.0.1:11434".into(),
                default_i18n_strategy: "merge_missing".into(),
                preserve_config_json: true,
                default_new_mod_category: "[1]未分类".into(),
                auto_install_nxm_ready: false,
                auto_check_app_update: true,
                ..Default::default()
            },
            nexus_api_key: String::new(),
            github_token: String::new(),
            llm_api_key: String::new(),
        }
    }
    pub fn flags(&mut self) {
        self.public.has_github_token = !self.github_token.is_empty();
        self.public.has_llm_api_key = !self.llm_api_key.is_empty();
        self.public.has_nexus_api_key = !self.nexus_api_key.is_empty();
    }
}
impl Engine {
    pub fn update_settings(&mut self, p: UpdateSettingsRequest) -> AppResult<SettingsPublic> {
        let mut c = self.cfg.clone();
        if let Some(k) = p.nexus_api_key {
            c.nexus_api_key = k.trim().into();
            c.public.nexus_account_mode = if c.nexus_api_key.is_empty() {
                "free".into()
            } else {
                self.network(nexus_client::validate(&self.http, &c.nexus_api_key))
                    .unwrap_or_else(|_| {
                        self.emit(
                            "scan_progress",
                            "",
                            0,
                            1,
                            "Nexus 验证失败，暂按免费账户保存设置",
                            Some(json!({"warning":"NEXUS_VALIDATION_FAILED"})),
                        );
                        "free".into()
                    })
            }
        }
        if let Some(k) = p.github_token {
            c.github_token = k.trim().into()
        }
        if let Some(k) = p.llm_api_key {
            c.llm_api_key = k.trim().into()
        }
        if let Some(n) = &p.default_new_mod_category {
            leaf(n)?;
        }
        if p.mods_dir.is_none() {
            if let Some(game) = &p.game_dir {
                c.public.mods_dir = txt(Path::new(game).join("Mods"))
            }
        }
        for raw in [&p.llm_base_url, &p.ollama_base_url]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
        {
            validate_url(raw)?;
        }
        macro_rules! set{($($k:ident),*)=>{$(if let Some(v)=p.$k{c.public.$k=v;})*}}
        set!(
            game_dir,
            mods_dir,
            saves_dir,
            downloads_dir,
            watch_downloads,
            seven_zip_path,
            llm_base_url,
            llm_model,
            ollama_base_url,
            ollama_model,
            default_i18n_strategy,
            preserve_config_json,
            auto_backup_save_on_launch,
            launch_args,
            default_new_mod_category,
            auto_install_nxm_ready,
            auto_check_app_update
        );
        c.flags();
        write_json(&self.root.join("settings.json"), &c)?;
        if self.cfg.public.mods_dir != c.public.mods_dir
            || self.cfg.public.game_dir != c.public.game_dir
        {
            self.invalidate_library()
        }
        self.cfg = c;
        Ok(self.cfg.public.clone())
    }
}
