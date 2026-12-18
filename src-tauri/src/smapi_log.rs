use super::*;

// ─────────────────────────── 日志医生规则库 ───────────────────────────
// 每条规则 = 匹配模式 + 中文说明（发生了什么 / 哪个模组导致 / 怎么修）+ 可执行修法类型 + 涉及模组。
// 匹配文本按 SMAPI 4.x 的原文句式编写（见 SMAPI ModResolver / LogManager / GameContentManager）。

/// 一次命中：规则编号、涉及的模组名（日志里的显示名）、目标（前置 ID、资源名、事件名等）。
#[derive(Debug, Clone)]
pub(super) struct Hit {
    pub rule: &'static str,
    pub mods: Vec<String>,
    pub targets: Vec<String>,
}
fn hit(rule: &'static str, mods: Vec<String>, targets: Vec<String>) -> Option<Hit> {
    Some(Hit {
        rule,
        mods: mods.into_iter().filter(|m| !m.trim().is_empty()).collect(),
        targets,
    })
}
fn list(s: &str) -> Vec<String> {
    s.split(", ")
        .map(|x| x.trim().trim_end_matches('.').trim().to_owned())
        .filter(|x| !x.is_empty())
        .collect()
}

/// `Skipped mods` 里每一条的原因（`because` 之后的部分）。
pub(super) fn classify_skipped(name: &str, reason: &str) -> Option<Hit> {
    let m = vec![name.to_owned()];
    let r = reason.trim();
    if let Some(c) = re!(r"(?i)requires mods which aren't installed \((.+)\)").captures(r) {
        return hit("missing_dependency", m, list(&c[1]));
    }
    if let Some(c) = re!(r"(?i)needs newer versions of some mods: (.+?)\.?$").captures(r) {
        let deps = re!(r"(.+?) \(needs ([^)]+?) or later\)(?:, |$)")
            .captures_iter(&c[1])
            .map(|d| format!("{}|{}", d[1].trim(), d[2].trim()))
            .collect();
        return hit("dependency_too_old", m, deps);
    }
    if let Some(c) = re!(r"(?i)needs the '(.+?)' mod, which couldn't be loaded").captures(r) {
        return hit("dependency_failed", m, vec![c[1].into()]);
    }
    if re!(r"(?i)circular reference").is_match(r) {
        return hit("circular_dependency", m, vec![]);
    }
    if let Some(c) = re!(r"(?i)needs SMAPI (\S+?) or later").captures(r) {
        return hit("smapi_too_old", m, vec![c[1].into()]);
    }
    if let Some(c) = re!(r"(?i)needs Stardew Valley (\S+?) or later").captures(r) {
        return hit("game_too_old", m, vec![c[1].into()]);
    }
    if re!(r"(?i)multiple copies of this mod").is_match(r) {
        let folders = r
            .split_once("reinstall the mod:")
            .map(|x| list(x.1))
            .unwrap_or_default();
        return hit("duplicate_mod", m, folders);
    }
    if re!(r"(?i)not a SMAPI mod|xnb").is_match(r) {
        return hit("xnb_mod", m, vec![]);
    }
    if re!(r"(?i)^it's obsolete").is_match(r) {
        return hit("obsolete_mod", m, vec![]);
    }
    if re!(r"(?i)malicious|blocked").is_match(r) {
        return hit("malicious_mod", m, vec![]);
    }
    if re!(r"(?i)no longer compatible|isn't compatible|not compatible").is_match(r) {
        return hit("incompatible_mod", m, vec![]);
    }
    if re!(r"(?i)manifest|DLL '.*' doesn't exist|folder is empty|empty folder|no files|couldn't be parsed")
        .is_match(r)
    {
        return hit("broken_manifest", m, vec![]);
    }
    hit("skipped_other", m, vec![])
}

/// 取 Content Patcher 报错里的内容包名。名字里可能带所有格单引号（`Bog's Swampy Fish Ponds`），
/// 所以 `content pack '…'` 只在后面跟空白、标点或行尾的单引号处结束。
fn content_pack(msg: &str) -> Option<String> {
    re!(r#"Ignored ([^>"\n]+?) > |patch "([^>"\n]+?) > |content pack '([^\n]+?)'(?:[\s:,.;)]|$)"#)
        .captures(msg)
        .and_then(|c| c.get(1).or_else(|| c.get(2)).or_else(|| c.get(3)))
        .map(|m| m.as_str().trim().to_owned())
}

/// 读日志原文：SMAPI 日志是 UTF-8；整份几乎都解不成 UTF-8 时（老系统的 GBK 日志）按 GBK 解码。
pub(super) fn decode_log(bytes: &[u8]) -> String {
    let lossy = String::from_utf8_lossy(bytes);
    let bad = lossy.matches('\u{FFFD}').count();
    let non_ascii = lossy.chars().filter(|c| !c.is_ascii()).count();
    if bad > 0 && bad * 2 > non_ascii {
        let (text, _, _) = encoding_rs::GBK.decode(bytes);
        return text.into_owned();
    }
    lossy.into_owned()
}

/// 运行期的报错 / 警告 / 提醒（`msg` 为首行，`detail` 为后续堆栈行）。
pub(super) fn classify_entry(
    level: &str,
    src: &str,
    msg: &str,
    detail: &str,
    in_update_list: bool,
) -> Option<Hit> {
    let all = format!("{msg}\n{detail}");
    let owner = if src == "SMAPI" {
        re!(r"^(.+?) \([^)]*\.dll\) failed")
            .captures(msg)
            .map(|c| c[1].to_owned())
            .unwrap_or_default()
    } else {
        src.to_owned()
    };
    if level == "alert" && src == "SMAPI" {
        if let Some(c) = re!(r"(?i)You can update SMAPI to (\S+?):").captures(msg) {
            return hit("smapi_update_available", vec![], vec![c[1].into()]);
        }
        if in_update_list {
            if let Some(c) = re!(r"^(.+?) (\S+): https?://").captures(msg) {
                return hit("mod_update_available", vec![c[1].into()], vec![c[2].into()]);
            }
        }
        return None;
    }
    if let Some(c) =
        re!(r"(?i)Multiple mods want to provide the '(.+?)' asset: (.+?)\. An asset").captures(msg)
    {
        let mods = list(&c[2])
            .into_iter()
            .map(|m| {
                re!(r"^.+? \(for the '(.+?)' content pack\)$")
                    .captures(&m)
                    .map(|x| x[1].to_owned())
                    .unwrap_or(m)
            })
            .collect();
        return hit("asset_conflict", mods, vec![c[1].into()]);
    }
    if let Some(c) =
        re!(r"(?i)The '(.+?)' mod wants to provide the '(.+?)' asset multiple times").captures(msg)
    {
        return hit("asset_conflict", vec![c[1].into()], vec![c[2].into()]);
    }
    if level == "alert" {
        return None;
    }
    if re!(r"(?i)MissingMethodException|MissingFieldException|TypeLoadException|EntryPointNotFoundException|BadImageFormatException|Method not found|Could not load type|Could not load file or assembly|no longer compatible")
        .is_match(&all)
    {
        return hit("mod_needs_update", vec![owner], vec![]);
    }
    if re!(r"(?i)HarmonyException|Patching exception|Failed to patch|harmony[^\n]*(?:error|fail)")
        .is_match(&all)
    {
        return hit("harmony_failed", vec![owner], vec![]);
    }
    let cp = src.eq_ignore_ascii_case("Content Patcher");
    if cp && re!(r"(?i)token").is_match(msg) {
        let token = re!(r"'\{\{([^}]+)\}\}'")
            .captures(msg)
            .map(|c| vec![c[1].to_owned()])
            .unwrap_or_default();
        return hit("cp_token", content_pack(msg).into_iter().collect(), token);
    }
    if cp && re!(r#"(?i)can't apply|patch ""#).is_match(msg) {
        return hit("cp_patch", content_pack(msg).into_iter().collect(), vec![]);
    }
    if re!(r"(?i)config\.json").is_match(msg)
        && re!(r"(?i)json|parse|invalid|couldn't|can't").is_match(&all)
    {
        return hit("config_error", vec![owner], vec![]);
    }
    if re!(r"(?i)JsonReaderException|JsonSerializationException|Unexpected character encountered|After parsing a value|Can't parse JSON|Invalid JSON|isn't valid JSON|doesn't seem to be valid JSON")
        .is_match(&all)
    {
        let owner = content_pack(msg).unwrap_or(owner);
        return hit("json_error", vec![owner], vec![]);
    }
    if cp && re!(r#"(?i)can't apply|^ignored |patch "|error loading|failed"#).is_match(msg) {
        return hit("cp_patch", content_pack(msg).into_iter().collect(), vec![]);
    }
    if let Some(c) = re!(r"(?i)failed in the ([\w.]+) event").captures(msg) {
        return hit("event_error", vec![owner], vec![c[1].into()]);
    }
    if re!(r"(?i)crashed on entry|failed on entry|failed loading").is_match(msg) {
        return hit("mod_crashed_entry", vec![owner], vec![]);
    }
    if level == "error" && !owner.is_empty() {
        return hit("mod_error", vec![owner], vec![]);
    }
    None
}

struct Text {
    severity: &'static str,
    title: String,
    what: String,
    cause: String,
    fix: String,
    fix_kind: &'static str,
}

fn quoted(xs: &[String]) -> String {
    let xs: Vec<_> = xs.iter().take(4).map(|x| format!("「{x}」")).collect();
    if xs.is_empty() {
        "某个模组".into()
    } else {
        xs.join("、")
    }
}

/// 规则的中文说明。`names` 是涉及模组（已尽量换成本地显示名），`targets` 为规则目标。
fn describe(rule: &str, names: &[String], targets: &[String], count: u64) -> Text {
    let m = quoted(names);
    let t = quoted(targets);
    let times = if count > 1 {
        format!("（出现了 {count} 次）")
    } else {
        String::new()
    };
    let (severity, title, what, cause, fix, fix_kind) = match rule {
        "missing_dependency" => (
            "error",
            "缺少前置模组".to_owned(),
            format!("{m} 没有加载，因为它需要的前置模组没装。"),
            format!("{m} 需要 {t}。"),
            format!("把 {t} 装上（或启用），再重新进游戏。"),
            "install_dependency",
        ),
        "dependency_too_old" => {
            let deps: Vec<String> = targets
                .iter()
                .map(|x| match x.split_once('|') {
                    Some((n, v)) => format!("「{n}」（至少 {v}）"),
                    None => format!("「{x}」"),
                })
                .collect();
            (
                "error",
                "前置模组版本太旧".to_owned(),
                format!("{m} 没有加载，因为它的前置版本太低。"),
                format!("{m} 需要更新版本的 {}。", deps.join("、")),
                "先把这个前置更新到要求的版本，再进游戏。".to_owned(),
                "update_mod",
            )
        }
        "dependency_failed" => (
            "error",
            "前置模组没能加载".to_owned(),
            format!("{m} 没有加载，因为它依赖的 {t} 自己就没加载成功。"),
            format!("问题出在 {t}。"),
            format!("先修好 {t}（看看它对应的那条问题），{m} 会跟着恢复。"),
            "open_mod",
        ),
        "circular_dependency" => (
            "error",
            "前置互相依赖成环".to_owned(),
            format!("{m} 的前置声明互相套成了一个圈，SMAPI 没法决定先加载谁。"),
            format!("{m} 的说明文件写法有误。"),
            "更新到最新版；如果还在，把日志发给作者。".to_owned(),
            "update_mod",
        ),
        "smapi_too_old" | "smapi_update_available" => (
            if rule == "smapi_too_old" {
                "error"
            } else {
                "info"
            },
            "SMAPI 版本太旧".to_owned(),
            if rule == "smapi_too_old" {
                format!(
                    "{m} 需要 SMAPI {} 或更新版本，当前的 SMAPI 太旧，所以没加载。",
                    targets.first().map(String::as_str).unwrap_or("新")
                )
            } else {
                format!(
                    "SMAPI 出了新版 {}。",
                    targets.first().map(String::as_str).unwrap_or_default()
                )
            },
            "SMAPI 本身版本落后。".to_owned(),
            "去 smapi.io 下载最新版 SMAPI，运行安装程序覆盖安装即可，模组不用动。".to_owned(),
            "update_smapi",
        ),
        "game_too_old" => (
            "error",
            "游戏版本太旧".to_owned(),
            format!(
                "{m} 需要星露谷 {} 或更新版本。",
                targets.first().map(String::as_str).unwrap_or_default()
            ),
            "游戏本体不是最新版。".to_owned(),
            "在 Steam 里把星露谷更新到最新版（不要选测试版以外的旧版本分支）。".to_owned(),
            "update_game",
        ),
        "duplicate_mod" => (
            "error",
            "同一个模组装了两份".to_owned(),
            format!("{m} 装了不止一份，SMAPI 一份都不加载。"),
            if targets.is_empty() {
                format!("{m} 有重复的文件夹。")
            } else {
                format!("重复的文件夹：{}。", targets.join("、"))
            },
            "只留一份（通常保留新的），把多余的那份停用或卸载。".to_owned(),
            "disable_duplicate",
        ),
        "broken_manifest" => (
            "error",
            "模组文件不完整".to_owned(),
            format!("{m} 的说明文件（manifest.json）或主程序文件缺失、损坏。"),
            format!("{m} 没装完整，常见于解压不完整或套了多层文件夹。"),
            "重新下载这个模组再装一次。".to_owned(),
            "reinstall_mod",
        ),
        "xnb_mod" => (
            "warning",
            "不是 SMAPI 模组".to_owned(),
            format!("{m} 是老式的 XNB 替换包，放在 Mods 里不会生效。"),
            format!("{m} 不能这样安装。"),
            "删掉它，改用同类的 Content Patcher 版本。".to_owned(),
            "remove_mod",
        ),
        "obsolete_mod" => (
            "warning",
            "模组已过时".to_owned(),
            format!("{m} 的功能游戏已经自带了，SMAPI 不再加载它。"),
            format!("{m} 已经没用了。"),
            "把它卸载即可。".to_owned(),
            "remove_mod",
        ),
        "malicious_mod" => (
            "error",
            "模组被 SMAPI 拦截".to_owned(),
            format!("{m} 被 SMAPI 列为有害或被屏蔽的模组。"),
            format!("{m} 不安全。"),
            "立刻卸载它。".to_owned(),
            "remove_mod",
        ),
        "incompatible_mod" => (
            "error",
            "模组和当前游戏不兼容".to_owned(),
            format!("{m} 已知和当前版本的游戏 / SMAPI 不兼容，没有加载。"),
            format!("{m} 需要作者更新。"),
            "看看兼容状态：有新版就更新，有非官方修复版或替代模组就换用。".to_owned(),
            "view_compat",
        ),
        "asset_conflict" => (
            "error",
            "两个模组抢着替换同一个资源".to_owned(),
            format!(
                "{m} 都想整个替换「{}」，SMAPI 只好两个都不用，改用原版。",
                targets.first().map(String::as_str).unwrap_or("同一资源")
            ),
            format!("{m} 互相冲突。"),
            "两个里只留一个：停用其中一个即可。".to_owned(),
            "disable_conflict",
        ),
        "mod_needs_update" => (
            "error",
            "模组需要更新适配".to_owned(),
            format!("{m} 调用了游戏里已经不存在的代码{times}，说明它是给旧版本游戏写的。"),
            format!("{m} 没跟上游戏更新。"),
            "更新这个模组；没有新版的话看看兼容状态里有没有修复版，或先停用它。".to_owned(),
            "update_mod",
        ),
        "harmony_failed" => (
            "error",
            "模组修改游戏代码失败".to_owned(),
            format!("{m} 用 Harmony 改游戏代码时失败了{times}，它的部分功能会失效。"),
            format!("{m} 和当前游戏版本不匹配，或者和别的模组改了同一处。"),
            "先更新这个模组；还不行就看兼容状态，或暂时停用它。".to_owned(),
            "update_mod",
        ),
        "cp_token" => (
            "warning",
            "内容包用了不存在的变量".to_owned(),
            format!("{m} 里用到的 {t} 找不到{times}，相关改动没有生效。"),
            format!("{m} 依赖的某个前置没装，或者内容包版本和前置不匹配。"),
            "检查这个内容包的前置是否齐全，再更新它到最新版。".to_owned(),
            "open_mod",
        ),
        "cp_patch" => (
            "warning",
            "内容包的修改没能生效".to_owned(),
            format!("{m} 有一条修改没能应用到游戏{times}。"),
            format!("{m} 的内容可能和当前游戏版本或别的模组不匹配。"),
            "更新这个内容包；如果一直出现，可以把原文发给作者。".to_owned(),
            "open_mod",
        ),
        "json_error" => (
            "error",
            "JSON 文件格式错误".to_owned(),
            format!("{m} 的某个 .json 文件格式有误（多了逗号、少了引号等），读不出来。"),
            format!("{m} 的文件被改坏或没下载完整。"),
            "重新下载安装这个模组；如果是你手动改过的文件，把改动撤销。".to_owned(),
            "reinstall_mod",
        ),
        "config_error" => (
            "error",
            "模组设置文件坏了".to_owned(),
            format!("{m} 的设置文件 config.json 格式有误，读不出来。"),
            format!("{m} 的 config.json 被改坏了。"),
            "打开它的设置页检查一下；改不好就把 config.json 删掉，进一次游戏会自动重建。"
                .to_owned(),
            "open_config",
        ),
        "event_error" => (
            "error",
            "模组在游戏里反复报错".to_owned(),
            format!(
                "{m} 在游戏运行时（{}）出错{times}。",
                targets.first().map(String::as_str).unwrap_or("游戏事件")
            ),
            format!("问题出在 {m}。"),
            "先更新这个模组；还在报错就暂时停用它，并把日志发给作者。".to_owned(),
            "update_mod",
        ),
        "mod_crashed_entry" => (
            "error",
            "模组启动时就出错了".to_owned(),
            format!("{m} 刚加载就出错，可能完全不工作。"),
            format!("问题出在 {m}。"),
            "更新这个模组到最新版，或看看兼容状态。".to_owned(),
            "update_mod",
        ),
        "mod_update_available" => (
            "info",
            "有模组出了新版".to_owned(),
            format!("SMAPI 提醒：{m} 有新版本。"),
            "这些模组有更新可用。".to_owned(),
            "到「更新」页一起更新。".to_owned(),
            "update_mod",
        ),
        "mod_error" => (
            "error",
            "模组报错".to_owned(),
            format!("{m} 记录了错误{times}。"),
            format!("问题出在 {m}。"),
            "先更新这个模组；常年报错就把原文复制给作者或群友看看。".to_owned(),
            "open_mod",
        ),
        _ => (
            "error",
            "模组没有加载".to_owned(),
            format!("{m} 没有被加载。"),
            format!("{m} 本身有问题。"),
            "打开这个模组看看详情，通常重新安装或更新就能解决。".to_owned(),
            "open_mod",
        ),
    };
    Text {
        severity,
        title,
        what,
        cause,
        fix,
        fix_kind,
    }
}

/// 没有规则命中时的兜底关键词提示。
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

struct Record {
    line: u64,
    time: String,
    level: String,
    src: String,
    msg: String,
    detail: String,
}

/// 把日志切成带续行（异常堆栈）的记录。
fn records(text: &str) -> Vec<Record> {
    let mut out: Vec<Record> = vec![];
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}');
        if let Some(c) = re!(r"^\[(\d+:\d+:\d+)\s+([A-Z]+)\s+(.+?)\]\s*(.*)").captures(line) {
            out.push(Record {
                line: i as u64 + 1,
                time: c[1].into(),
                level: c[2].into(),
                src: c[3].into(),
                msg: c[4].trim_end().into(),
                detail: String::new(),
            });
        } else if let Some(r) = out.last_mut() {
            if matches!(
                r.level.as_str(),
                "ERROR" | "FATAL" | "CRASH" | "CRITICAL" | "WARN"
            ) && !line.trim().is_empty()
                && r.detail.len() < 4000
            {
                if !r.detail.is_empty() {
                    r.detail.push('\n');
                }
                r.detail.push_str(line.trim_end());
            }
        }
    }
    out
}

pub fn parse(path: &Path, ss: &[ModSuite]) -> AppResult<SmapiLogReport> {
    let data = fs::read(path)?;
    let mut r = parse_text(&decode_log(&data), ss);
    r.log_path = txt(path);
    r.modified_at = Some(stamp(path)?);
    Ok(r)
}

pub(super) fn parse_text(text: &str, ss: &[ModSuite]) -> SmapiLogReport {
    let mut r = SmapiLogReport::default();
    let mut names = HashMap::new();
    for s in ss {
        names.insert(s.display_name.to_lowercase(), s);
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
    let mut update_list = false;
    let mut start = None;
    let mut date = None;
    let mut hits: Vec<(Hit, u64, String)> = vec![];
    for rec in records(text) {
        let (time, level, src, msg) = (
            rec.time.as_str(),
            rec.level.as_str(),
            rec.src.as_str(),
            rec.msg.as_str(),
        );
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
            // SMAPI 的致命错误（`Monitor.LogFatal`）记作 CRITICAL。
            "ERROR" | "FATAL" | "CRASH" | "CRITICAL" => ("error", &mut r.errors),
            "WARN" => ("warn", &mut r.warnings),
            "ALERT" => ("alert", &mut r.alerts),
            _ => {
                skipping = false;
                update_list = false;
                continue;
            }
        };
        skipping = level == "error" && (skipping || msg.starts_with("Skipped mods"));
        update_list = level == "alert"
            && src == "SMAPI"
            && (update_list || re!(r"(?i)^You can update \d+ mods?").is_match(msg));
        let s = find(src, msg);
        let matched_suite_key = s.map(|s| s.suite_key.clone());
        let mut found = None;
        if skipping {
            if let Some((name, reason)) = msg
                .strip_prefix("- ")
                .and_then(|x| x.split_once(" because "))
            {
                // 日志里是「名称 版本」，去掉末尾版本号再匹配本地模组。
                let bare = re!(r"^(.+?) v?\d+(?:\.\d+)+\S*$")
                    .captures(name)
                    .map(|c| c[1].to_owned())
                    .unwrap_or(name.to_owned());
                let skipped = names
                    .get(&bare.to_lowercase())
                    .or_else(|| names.get(&name.to_lowercase()))
                    .copied();
                found = classify_skipped(&bare, reason);
                r.skipped_mods.push(SmapiSkippedMod {
                    name: name.into(),
                    reason: reason.into(),
                    matched_suite_key: skipped.map(|s| s.suite_key.clone()),
                    zh_hint: found
                        .as_ref()
                        .map(|h| describe(h.rule, &h.mods, &h.targets, 1).title)
                        .or_else(|| hint(reason)),
                })
            }
        } else {
            found = classify_entry(level, src, msg, &rec.detail, update_list);
        }
        let timestamp = date.zip(start.zip(seconds(time))).map(|(d, (a, b))| {
            (d + chrono::Duration::seconds((b - a).rem_euclid(86400))).to_rfc3339()
        });
        let zh_hint = found
            .as_ref()
            .map(|h| describe(h.rule, &h.mods, &h.targets, 1).title)
            .or_else(|| hint(&format!("{msg}\n{}", rec.detail)));
        let sample = if rec.detail.is_empty() {
            msg.to_owned()
        } else {
            format!("{msg}\n{}", rec.detail.lines().next().unwrap_or_default())
        };
        if let Some(h) = found {
            hits.push((h, rec.line, sample));
        }
        let message = if rec.detail.is_empty() {
            msg.to_owned()
        } else {
            format!("{msg}\n{}", rec.detail)
        };
        entries.push(SmapiLogEntry {
            line_number: rec.line,
            timestamp,
            level: level.into(),
            source: src.into(),
            message,
            matched_suite_key,
            matched_suite_name: s.map(|s| s.display_name.clone()),
            zh_hint,
        });
    }
    r.issues = merge(hits, ss, &names);
    r.error_count = r.errors.len() as _;
    r.warn_count = r.warnings.len() as _;
    r.alert_count = r.alerts.len() as _;
    r.skipped_count = r.skipped_mods.len() as _;
    r.load_times_top
        .sort_by_key(|x| std::cmp::Reverse(x.load_ms));
    r.load_times_top.truncate(20);
    r.boot_timing = Some(boot_perf::analyze_smapi_boot_log(text, ss));
    r
}

/// 同一问题（规则 + 模组 + 目标）多次出现合并计数，再换成本地套件和可执行修法。
fn merge(
    hits: Vec<(Hit, u64, String)>,
    ss: &[ModSuite],
    names: &HashMap<String, &ModSuite>,
) -> Vec<SmapiLogIssue> {
    let mut out: Vec<SmapiLogIssue> = vec![];
    let mut keys: Vec<String> = vec![];
    let by_uid = |uid: &str| {
        ss.iter().find_map(|s| {
            s.components
                .iter()
                .find(|c| c.unique_id.eq_ignore_ascii_case(uid))
                .map(|c| (s, c))
        })
    };
    let lookup = |n: &str| names.get(&n.to_lowercase()).copied();
    for (h, line, sample) in hits {
        let rule = if h.rule == "mod_update_available" {
            // 更新提醒合并成一条，列出全部模组。
            "mod_update_available|".to_owned()
        } else {
            let mut ms: Vec<_> = h.mods.iter().map(|m| m.to_lowercase()).collect();
            ms.sort();
            let mut ts: Vec<_> = h.targets.iter().map(|t| t.to_lowercase()).collect();
            ts.sort();
            format!("{}|{}|{}", h.rule, ms.join(","), ts.join(","))
        };
        if let Some(i) = keys.iter().position(|k| *k == rule) {
            let issue = &mut out[i];
            issue.count += 1;
            if issue.line_numbers.len() < 20 {
                issue.line_numbers.push(line)
            }
            for m in &h.mods {
                if !issue.mod_names.contains(m) {
                    issue.mod_names.push(m.clone())
                }
            }
            continue;
        }
        keys.push(rule);
        out.push(SmapiLogIssue {
            rule_id: h.rule.into(),
            mod_names: h.mods.clone(),
            target_ids: h.targets.clone(),
            count: 1,
            line_numbers: vec![line],
            sample,
            ..Default::default()
        });
    }
    for issue in &mut out {
        let suites: Vec<&ModSuite> = issue.mod_names.iter().filter_map(|n| lookup(n)).collect();
        issue.suite_keys = suites.iter().map(|s| s.suite_key.clone()).collect();
        issue.suite_keys.dedup();
        let display: Vec<String> = issue
            .mod_names
            .iter()
            .map(|n| {
                lookup(n)
                    .map(|s| s.display_name.clone())
                    .unwrap_or(n.clone())
            })
            .collect();
        let mut targets = issue.target_ids.clone();
        let mut fix_keys = vec![];
        let mut text = describe(&issue.rule_id, &display, &targets, issue.count);
        match issue.rule_id.as_str() {
            "missing_dependency" => {
                // 前置其实装了只是被停用：改成「启用前置」。
                let mut disabled = vec![];
                for (i, uid) in issue.target_ids.iter().enumerate() {
                    if let Some((s, c)) = by_uid(uid) {
                        targets[i] = s.display_name.clone();
                        if !c.enabled {
                            disabled.push(s.suite_key.clone())
                        }
                    }
                }
                text = describe(&issue.rule_id, &display, &targets, issue.count);
                if !disabled.is_empty() && disabled.len() == issue.target_ids.len() {
                    text.fix_kind = "enable_dependency";
                    text.title = "前置模组被停用了".into();
                    text.fix = format!("把 {} 重新启用就好。", quoted(&targets));
                    fix_keys = disabled;
                }
            }
            "dependency_too_old" | "dependency_failed" => {
                for t in &issue.target_ids {
                    let name = t.split('|').next().unwrap_or(t);
                    if let Some(s) = lookup(name).or_else(|| by_uid(name).map(|x| x.0)) {
                        fix_keys.push(s.suite_key.clone())
                    }
                }
            }
            "mod_update_available" => fix_keys = issue.suite_keys.clone(),
            "asset_conflict" | "disable_duplicate" | "duplicate_mod" => {
                fix_keys = issue.suite_keys.clone()
            }
            "mod_needs_update" | "harmony_failed" | "event_error" | "mod_crashed_entry" => {
                fix_keys = issue.suite_keys.clone();
                // 没有新版时，引导去看兼容状态（可能有修复版或替代模组）。
                if !suites.iter().any(|s| s.has_base_update) && !suites.is_empty() {
                    text.fix_kind = "view_compat";
                }
            }
            _ => fix_keys = issue.suite_keys.clone(),
        }
        issue.severity = text.severity.into();
        issue.title_zh = text.title;
        issue.what_zh = text.what;
        issue.cause_zh = text.cause;
        issue.fix_zh = text.fix;
        issue.fix_kind = text.fix_kind.into();
        issue.fix_suite_keys = fix_keys;
    }
    let rank = |s: &str| match s {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    };
    out.sort_by(|a, b| {
        rank(&a.severity)
            .cmp(&rank(&b.severity))
            .then(b.count.cmp(&a.count))
    });
    out
}

/// 用户名和原版角色名或常见英文词相同时，全文替换会把日志里的正常内容也换掉，只在路径里替换。
fn common_word(name: &str) -> bool {
    const WORDS: &[&str] = &[
        "admin",
        "administrator",
        "user",
        "users",
        "player",
        "steam",
        "deck",
        "guest",
        "owner",
        "test",
        "home",
        "default",
        "public",
        "game",
        "farmer",
        "pc",
        "windows",
        "mod",
        "mods",
    ];
    WORDS.iter().any(|w| w.eq_ignore_ascii_case(name))
        || npc::VANILLA_NPCS
            .iter()
            .any(|n| n.name_en.eq_ignore_ascii_case(name) || n.id.eq_ignore_ascii_case(name))
}

/// 上传前隐藏日志里的电脑用户名（Windows `Users\名字`、UNC `\\电脑\Users\名字`、macOS/Linux `/Users/名字`、`/home/名字`）。
/// 已知的用户名不足 3 个字或与角色名、常见词相同时，只替换路径里的那一段，不做全文替换。
pub(super) fn redact(text: &str, extra: Option<&str>) -> String {
    let mut out = re!(
        r"(?i)((?:[A-Z]:|\\\\[^\\/\s]+)[\\/]+(?:Users|Documents and Settings)[\\/]+)([^\\/\r\n:*?<>|]+)"
    )
    .replace_all(text, "${1}<用户名>")
    .into_owned();
    out = re!(r"(/(?:Users|home)/)([^/\s]+)")
        .replace_all(&out, "${1}<用户名>")
        .into_owned();
    if let Some(name) = extra.map(str::trim).filter(|n| !n.is_empty()) {
        if name.chars().count() >= 3 && !common_word(name) {
            out = out.replace(name, "<用户名>");
        } else if let Ok(path_part) =
            regex::Regex::new(&format!(r"([\\/]){}([\\/\r\n]|$)", regex::escape(name)))
        {
            out = path_part.replace_all(&out, "${1}<用户名>${2}").into_owned();
        }
    }
    out
}

/// application/x-www-form-urlencoded 编码（与网页表单一致）。
pub(super) fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'*' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// smapi.io 上传成功后用 302 跳到 `/log/<id>`。
pub(super) fn share_url(location: &str) -> Option<String> {
    let id =
        re!(r"^(?:https://smapi\.io)?/log/([A-Za-z0-9]+)(?:[?#].*)?$").captures(location.trim())?;
    Some(format!("https://smapi.io/log/{}", &id[1]))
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
    fn find_log(&self, name: Option<String>) -> AppResult<SmapiLogFileSummary> {
        let name = name.unwrap_or_else(|| "SMAPI-latest.txt".into());
        self.list_smapi_logs()?
            .into_iter()
            .find(|x| x.path == name || x.filename == name)
            .ok_or_else(|| AppError::not_found(name))
    }
    pub fn parse_smapi_log(&mut self, p: SmapiLogRequest) -> AppResult<SmapiLogReport> {
        let log = self.find_log(p.log_path)?;
        let mods_root = self.mods().to_owned();
        let suites = self.lib().map(|l| l.suites.as_slice()).unwrap_or_default();
        let mut report = parse(Path::new(&log.path), suites)?;
        if let Some(bt) = report.boot_timing.as_mut() {
            boot_perf::refresh_advisory_actions(&mut bt.advisories, suites, Some(&mods_root));
        }
        if log.is_latest {
            if let Some(library) = &mut self.library {
                library.set_log(report.clone());
            }
        }
        Ok(report)
    }
    /// 只在玩家明确点击并二次确认后调用；把日志原文 POST 到 smapi.io/log（与网页上传表单相同）。
    pub fn upload_smapi_log(
        &mut self,
        p: UploadSmapiLogRequest,
    ) -> AppResult<UploadSmapiLogResponse> {
        if !p.confirmed {
            return Err(AppError::invalid("上传日志需要先确认"));
        }
        let log = self.find_log(p.log_path)?;
        const LIMIT: u64 = 30 * 1024 * 1024;
        if log.size_bytes > LIMIT {
            return Err(AppError::invalid("日志超过 30 MB，请改用网页手动上传"));
        }
        let raw = decode_log(&fs::read(&log.path)?);
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .ok();
        let text = if p.redact_username {
            redact(&raw, user.as_deref())
        } else {
            raw
        };
        if text.trim().is_empty() {
            return Err(AppError::invalid("日志是空的"));
        }
        let client = reqwest::Client::builder()
            .user_agent("SDV-Mod-Manager/1.0")
            .redirect(reqwest::redirect::Policy::none())
            .https_only(true)
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(120))
            .build()?;
        let size_bytes = text.len() as u64;
        let response = self.network(
            client
                .post("https://smapi.io/log")
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded",
                )
                .body(format!("input={}", form_encode(&text)))
                .send(),
        )?;
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .and_then(share_url);
        let url = location.ok_or_else(|| {
            AppError::new(
                "NETWORK_ERROR",
                format!(
                    "smapi.io 没有返回分享链接（HTTP {}），请稍后再试或在网页上手动上传",
                    response.status().as_u16()
                ),
            )
        })?;
        Ok(UploadSmapiLogResponse {
            url,
            redacted: p.redact_username,
            size_bytes,
            retention_note: "smapi.io 隐私说明：日志以混淆形式保存约 30 天（访问时可续期），拿到链接的人都能查看。".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn suite(key: &str, name: &str, uid: &str, enabled: bool, update: bool) -> ModSuite {
        ModSuite {
            suite_key: key.into(),
            display_name: name.into(),
            has_base_update: update,
            components: vec![ModComponent {
                unique_id: uid.into(),
                name: name.into(),
                enabled,
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    fn report() -> SmapiLogReport {
        let ss = vec![
            suite(
                "uid:better.crops",
                "Better Crops",
                "Better.Crops",
                true,
                false,
            ),
            suite(
                "uid:spacecore",
                "SpaceCore",
                "spacechase0.SpaceCore",
                false,
                false,
            ),
            suite(
                "uid:cp",
                "Content Patcher",
                "Pathoschild.ContentPatcher",
                true,
                true,
            ),
            suite(
                "uid:tractor",
                "Tractor Mod",
                "Pathoschild.TractorMod",
                true,
                true,
            ),
            suite(
                "uid:lookup",
                "Lookup Anything",
                "Pathoschild.LookupAnything",
                true,
                false,
            ),
            suite(
                "uid:gmcm",
                "Generic Mod Config Menu",
                "spacechase0.GenericModConfigMenu",
                true,
                false,
            ),
            suite("uid:spam", "Event Spam Mod", "Some.EventSpam", true, false),
            suite(
                "uid:portraits",
                "Pretty Portraits",
                "Some.PrettyPortraits",
                true,
                false,
            ),
            suite(
                "uid:pplus",
                "Portrait Plus",
                "Some.PortraitPlus",
                true,
                false,
            ),
            suite(
                "uid:cozy",
                "Cozy Farmhouse",
                "Some.CozyFarmhouse",
                true,
                false,
            ),
        ];
        parse_text(
            include_str!("../../tests/fixtures/smapi_logs/smapi-4x-problems.txt"),
            &ss,
        )
    }
    fn issue<'a>(r: &'a SmapiLogReport, rule: &str) -> &'a SmapiLogIssue {
        r.issues
            .iter()
            .find(|i| i.rule_id == rule)
            .unwrap_or_else(|| {
                panic!(
                    "缺少规则 {rule}: {:#?}",
                    r.issues.iter().map(|i| &i.rule_id).collect::<Vec<_>>()
                )
            })
    }

    #[test]
    fn rulebook_covers_smapi_4x_log() {
        let r = report();
        assert_eq!(r.smapi_version.as_deref(), Some("4.1.10"));
        assert_eq!(r.game_version.as_deref(), Some("1.6.15"));
        assert_eq!(r.skipped_count, 11);
        for rule in [
            "missing_dependency",
            "dependency_too_old",
            "smapi_too_old",
            "game_too_old",
            "duplicate_mod",
            "broken_manifest",
            "incompatible_mod",
            "obsolete_mod",
            "dependency_failed",
            "xnb_mod",
            "mod_needs_update",
            "harmony_failed",
            "cp_token",
            "cp_patch",
            "asset_conflict",
            "config_error",
            "event_error",
            "smapi_update_available",
            "mod_update_available",
        ] {
            let i = issue(&r, rule);
            assert!(!i.title_zh.is_empty() && !i.what_zh.is_empty() && !i.fix_zh.is_empty());
            assert!(!i.fix_kind.is_empty(), "{rule}");
            // 说明面向玩家，不出现内部规则编号
            assert!(
                !i.what_zh.contains('_') && !i.fix_zh.contains('_'),
                "{rule}"
            );
        }

        // 前置 SpaceCore 装了但被停用、EPU 没装：不能一概说「启用」。
        let missing = issue(&r, "missing_dependency");
        assert_eq!(missing.suite_keys, ["uid:better.crops"]);
        assert_eq!(missing.fix_kind, "install_dependency");
        assert_eq!(
            missing.target_ids,
            [
                "spacechase0.SpaceCore",
                "Cherry.ExpandedPreconditionsUtility"
            ]
        );
        assert!(missing.cause_zh.contains("「SpaceCore」"));

        let old = issue(&r, "dependency_too_old");
        assert_eq!(old.fix_kind, "update_mod");
        assert_eq!(old.fix_suite_keys, ["uid:cp"]);
        assert!(old.cause_zh.contains("至少 2.10.0"));

        let dup = issue(&r, "duplicate_mod");
        assert_eq!(dup.fix_kind, "disable_duplicate");
        assert_eq!(dup.suite_keys, ["uid:tractor"]);
        assert_eq!(dup.target_ids, ["Mods/TractorMod", "Mods/Tools/TractorMod"]);

        // 同一 token 报错出现两次，合并计数
        let token = issue(&r, "cp_token");
        assert_eq!(token.count, 2);
        assert_eq!(token.suite_keys, ["uid:cozy"]);
        assert_eq!(token.target_ids, ["SeasonalTheme"]);

        let spam = issue(&r, "event_error");
        assert_eq!(spam.count, 3);
        assert_eq!(spam.suite_keys, ["uid:spam"]);
        assert_eq!(spam.target_ids, ["GameLoop.UpdateTicked"]);
        assert_eq!(spam.line_numbers.len(), 3);
        assert_eq!(spam.fix_kind, "view_compat");
        assert!(spam.what_zh.contains("3 次"));

        // TypeLoadException 属于「需要更新适配」，Tractor Mod 有新版 → 去更新
        let outdated: Vec<_> = r
            .issues
            .iter()
            .filter(|i| i.rule_id == "mod_needs_update")
            .collect();
        assert_eq!(outdated.len(), 2);
        let tractor = outdated
            .iter()
            .find(|i| i.suite_keys == ["uid:tractor"])
            .unwrap();
        assert_eq!(tractor.fix_kind, "update_mod");
        assert!(outdated
            .iter()
            .any(|i| i.mod_names == ["Old Fishing Overhaul"]));

        let harmony = issue(&r, "harmony_failed");
        assert_eq!(harmony.suite_keys, ["uid:lookup"]);

        let conflict = issue(&r, "asset_conflict");
        assert_eq!(conflict.fix_kind, "disable_conflict");
        assert_eq!(conflict.fix_suite_keys, ["uid:portraits", "uid:pplus"]);
        assert_eq!(conflict.target_ids, ["Portraits/Abigail"]);

        let config = issue(&r, "config_error");
        assert_eq!(config.fix_kind, "open_config");
        assert_eq!(config.suite_keys, ["uid:gmcm"]);

        let cp = issue(&r, "cp_patch");
        assert_eq!(cp.mod_names, ["Seasonal Paths"]);

        let updates = issue(&r, "mod_update_available");
        assert_eq!(updates.count, 2);
        assert_eq!(updates.severity, "info");
        assert_eq!(updates.fix_suite_keys, ["uid:lookup", "uid:tractor"]);

        // 报错排在提醒之前
        assert_eq!(r.issues.last().unwrap().severity, "info");
        // 异常堆栈并入原文，方便复制求助
        assert!(r
            .errors
            .iter()
            .any(|e| e.message.contains("MissingMethodException")));
        assert!(r.skipped_mods.iter().all(|m| m.zh_hint.is_some()));
        assert_eq!(
            r.skipped_mods
                .iter()
                .find(|m| m.name.starts_with("Better Crops 1"))
                .unwrap()
                .matched_suite_key
                .as_deref(),
            Some("uid:better.crops")
        );
    }

    #[test]
    fn disabled_dependency_becomes_enable_fix() {
        let ss = vec![
            suite("uid:a", "Mod A", "A.Mod", true, false),
            suite(
                "uid:core",
                "SpaceCore",
                "spacechase0.SpaceCore",
                false,
                false,
            ),
        ];
        let r = parse_text(
            "[10:00:00 ERROR SMAPI]    Skipped mods\n[10:00:00 ERROR SMAPI]       - Mod A 1.0.0 because it requires mods which aren't installed (spacechase0.SpaceCore).",
            &ss,
        );
        let i = issue(&r, "missing_dependency");
        assert_eq!(i.fix_kind, "enable_dependency");
        assert_eq!(i.fix_suite_keys, ["uid:core"]);
        assert_eq!(i.title_zh, "前置模组被停用了");
    }

    #[test]
    fn skipped_reasons_map_to_rules() {
        for (reason, rule) in [
            (
                "its dependencies have a circular reference: A => B => A).",
                "circular_dependency",
            ),
            (
                "its manifest.json file couldn't be parsed.",
                "broken_manifest",
            ),
            ("its folder is empty.", "broken_manifest"),
            ("it's marked malicious", "malicious_mod"),
            ("something unexpected", "skipped_other"),
        ] {
            assert_eq!(
                classify_skipped("X", reason).unwrap().rule,
                rule,
                "{reason}"
            );
        }
        let json = classify_entry(
            "error",
            "Some Mod",
            "Failed loading content.json.",
            "Newtonsoft.Json.JsonReaderException: Invalid character after parsing property name.",
            false,
        )
        .unwrap();
        assert_eq!(json.rule, "json_error");
        let generic = classify_entry("error", "Some Mod", "Oops", "", false).unwrap();
        assert_eq!(generic.rule, "mod_error");
        assert!(classify_entry("warn", "SMAPI", "Something odd", "", false).is_none());
    }

    #[test]
    fn upload_helpers_hide_username_and_parse_location() {
        let log = "[10:00:00 TRACE SMAPI] Log is C:\\Users\\小明\\AppData\\Roaming\\StardewValley\\ErrorLogs\nsaves at /home/xiaoming/.config and /Users/xm/Library and C:/Users/Bob Smith/Desktop";
        let out = redact(log, Some("xiaoming"));
        assert!(!out.contains("小明") && !out.contains("xiaoming") && !out.contains("Bob Smith"));
        assert!(!out.contains("/Users/xm/"));
        assert!(out.contains("C:\\Users\\<用户名>\\AppData"));
        assert_eq!(
            share_url("/log/5d7c3b0e2f2a4a5c9b0e1f2a3b4c5d6e").as_deref(),
            Some("https://smapi.io/log/5d7c3b0e2f2a4a5c9b0e1f2a3b4c5d6e")
        );
        assert_eq!(
            share_url("https://smapi.io/log/abc123?renew=true").as_deref(),
            Some("https://smapi.io/log/abc123")
        );
        assert!(share_url("https://evil.example/log/abc").is_none());
        assert!(share_url("/log").is_none());
        assert_eq!(form_encode("a b&c=中"), "a+b%26c%3D%E4%B8%AD");
    }
}
