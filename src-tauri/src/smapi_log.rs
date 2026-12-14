use super::*;
fn hint(s: &str) -> Option<String> {
    let s = s.to_lowercase();
    [
        ("not installed", "请安装缺失的前置组件"),
        ("aren't installed", "请安装缺失的前置组件"),
        ("requires", "检查前置和版本要求"),
        ("newer version", "请先更新前置组件"),
        ("compatible", "检查游戏与 SMAPI 兼容性"),
        ("multiple copies", "保留一个版本并禁用重复副本"),
        ("duplicate", "检查重复的组件或资源"),
        ("manifest", "检查 manifest.json 是否完整"),
        ("json", "检查 JSON 格式及编码"),
        ("couldn't load", "检查模组文件和依赖是否齐全"),
        ("exception", "查看异常堆栈并核对模组版本"),
        ("deprecated", "请检查模组更新"),
    ]
    .into_iter()
    .find(|(k, _)| s.contains(k))
    .map(|(_, v)| v.into())
}
fn seconds(s: &str) -> Option<i64> {
    let t = chrono::NaiveTime::parse_from_str(s, "%H:%M:%S").ok()?;
    Some(chrono::Timelike::num_seconds_from_midnight(&t) as _)
}
pub fn parse(path: &Path, ss: &[ModSuite]) -> AppResult<SmapiLogReport> {
    let mut r = SmapiLogReport {
        log_path: txt(path),
        modified_at: Some(stamp(path)?),
        ..Default::default()
    };
    let mut names = HashMap::new();
    for s in ss {
        for c in &s.components {
            for n in [&c.name, &c.unique_id] {
                names.insert(n.to_lowercase(), s);
            }
        }
    }
    let mut sorted: Vec<_> = names.keys().filter(|k| k.len() > 3).collect();
    sorted.sort_by_key(|k| std::cmp::Reverse(k.len()));
    let find = |src: &str, msg: &str| {
        names.get(&src.to_lowercase()).copied().or_else(|| {
            let m = msg.to_lowercase();
            sorted
                .iter()
                .find(|k| m.contains(k.as_str()))
                .and_then(|k| names.get(*k).copied())
        })
    };
    let mut skipping = false;
    let mut start = None;
    let mut date = None;
    let data = fs::read(path)?;
    for (i, line) in String::from_utf8_lossy(&data).lines().enumerate() {
        let Some(c) = re!(r"^\[(\d+:\d+:\d+)\s+([A-Z]+)\s+(.+?)\]\s*(.*)")
            .captures(line.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        let (time, level, src, msg) = (&c[1], &c[2], &c[3], &c[4]);
        if let Some(v) = re!(r"^SMAPI ([\w.-]+) with Stardew Valley (\d+(?:\.\d+)+)").captures(msg)
        {
            r.smapi_version = Some(v[1].into());
            r.game_version = Some(v[2].into());
            start = seconds(time)
        }
        if let Some(d) = msg
            .strip_prefix("Log started at ")
            .and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S UTC").ok())
        {
            date = Some(d.and_utc())
        }
        if let Some(v) = re!(r"(?i)^Loaded (\d+) (mods?|content packs?)").captures(msg) {
            let n = v[1].parse().unwrap_or(0);
            if v[2].starts_with('m') {
                r.loaded_mod_count = n
            } else {
                r.content_pack_count = n
            }
        }
        if msg.contains("Mods loaded and ready") {
            r.total_load_ms = start
                .zip(seconds(time))
                .map(|(a, b)| (b - a).rem_euclid(86400) as u64 * 1000)
        }
        let timing = re!(
            r"(?i)(?:took |loaded in |loading in |load time: |finished in )([\d,.]+)\s*(ms|milliseconds?|s(?:econds?)?)\b"
        );
        if let Some(v) = timing.captures(msg) {
            let n = v[1].replace(',', "").parse::<f64>().unwrap_or(0.0);
            let ms = (n * if v[2].starts_with('s') { 1000.0 } else { 1.0 }).round() as u64;
            let prefix = msg.split_once(&v[0]).map(|p| p.0.trim()).unwrap_or("");
            let name = if let Some(t) = re!(r"^(?:'([^']+)'|\[([^\]]+)\])").captures(prefix) {
                t.get(1)
                    .or_else(|| t.get(2))
                    .map(|m| m.as_str())
                    .unwrap_or(src)
            } else if prefix.is_empty() || prefix.starts_with("Finished") {
                src
            } else {
                prefix
            };
            let s = names.get(&name.to_lowercase());
            if src == "SMAPI"
                && (prefix.to_lowercase().contains("mods")
                    || msg.to_lowercase().starts_with("total load time"))
            {
                r.total_load_ms = Some(ms)
            }
            r.load_times_top.push(SmapiLoadTiming {
                mod_name: name.into(),
                load_ms: ms,
                matched_suite_key: s.map(|s| s.suite_key.clone()),
                category: s.map(|s| s.category.clone()),
            })
        }
        let (level, entries) = match level {
            "ERROR" | "FATAL" | "CRASH" => ("error", &mut r.errors),
            "WARN" => ("warn", &mut r.warnings),
            "ALERT" => ("alert", &mut r.alerts),
            _ => {
                skipping = false;
                continue;
            }
        };
        skipping = level == "error" && (skipping || msg.starts_with("Skipped mods"));
        let s = find(src, msg);
        let matched_suite_key = s.map(|s| s.suite_key.clone());
        if skipping {
            if let Some((name, reason)) = msg
                .strip_prefix("- ")
                .and_then(|x| x.split_once(" because "))
            {
                r.skipped_mods.push(SmapiSkippedMod {
                    name: name.into(),
                    reason: reason.into(),
                    matched_suite_key: matched_suite_key.clone(),
                    zh_hint: hint(reason),
                })
            }
        }
        let timestamp = date.zip(start.zip(seconds(time))).map(|(d, (a, b))| {
            (d + chrono::Duration::seconds((b - a).rem_euclid(86400))).to_rfc3339()
        });
        entries.push(SmapiLogEntry {
            line_number: i as u64 + 1,
            timestamp,
            level: level.into(),
            source: src.into(),
            message: msg.into(),
            matched_suite_key,
            matched_suite_name: s.map(|s| s.display_name.clone()),
            zh_hint: hint(msg),
        });
    }
    r.error_count = r.errors.len() as _;
    r.warn_count = r.warnings.len() as _;
    r.alert_count = r.alerts.len() as _;
    r.skipped_count = r.skipped_mods.len() as _;
    r.load_times_top
        .sort_by_key(|x| std::cmp::Reverse(x.load_ms));
    r.load_times_top.truncate(20);
    Ok(r)
}
impl Engine {
    pub fn list_smapi_logs(&self) -> AppResult<Vec<SmapiLogFileSummary>> {
        let mut logs = vec![];
        if !self.logs.is_dir() {
            return Ok(logs);
        }
        for e in fs::read_dir(&self.logs)? {
            let e = e?;
            let filename = txt(e.file_name());
            if filename.starts_with("SMAPI")
                && filename.ends_with(".txt")
                && e.file_type()?.is_file()
            {
                logs.push(SmapiLogFileSummary {
                    is_latest: filename == "SMAPI-latest.txt",
                    filename,
                    path: txt(e.path()),
                    modified_at: stamp(&e.path())?,
                    size_bytes: e.metadata()?.len(),
                })
            }
        }
        logs.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
        Ok(logs)
    }
    pub fn parse_smapi_log(&mut self, p: SmapiLogRequest) -> AppResult<SmapiLogReport> {
        let name = p.log_path.unwrap_or_else(|| "SMAPI-latest.txt".into());
        let log = self
            .list_smapi_logs()?
            .into_iter()
            .find(|x| x.path == name || x.filename == name)
            .ok_or_else(|| AppError::not_found(name))?;
        let suites = self.lib().map(|l| l.suites.as_slice()).unwrap_or_default();
        let report = parse(Path::new(&log.path), suites)?;
        if log.is_latest {
            if let Some(library) = &mut self.library {
                library.set_log(report.clone());
            }
        }
        Ok(report)
    }
}
