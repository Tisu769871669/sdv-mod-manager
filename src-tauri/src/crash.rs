//! V1.4 闪退识别：游戏退出时判断这次是正常退出、闪退还是说不准。
//!
//! 依据（SMAPI 4.x 源码核实过的行为，见 `SCore.Dispose` / `SCore.ExitGameImmediately` /
//! `LogManager.WriteCrashLog` / `LogManager.PressAnyKeyToExit`）：
//! - 正常退出：游戏触发 `OnGameExiting` → `Dispose(isError:false)`，日志写 `Disposing...`，退出码 0；
//! - SMAPI 发现无法恢复的错误：日志写一行 `CRITICAL`，把日志复制成 `ErrorLogs/SMAPI-crash.txt`，退出码 1；
//! - 未处理异常：`Dispose()` 走 `isError:true`，退出码 1；
//! - 启动失败：日志写 `The game failed to launch` 和 `Game has ended. Press any key to exit.`，
//!   等玩家按键后 `Environment.Exit(0)`——退出码是 0，但其实是没启动起来；
//! - 进程级崩溃（访问冲突、栈溢出、CLR 致命错误）：日志戛然而止，退出码是 0xC0000005 之类；
//! - 玩家关掉 SMAPI 黑窗口：退出码 0xC000013A。
//!
//! 判断写成纯函数，方便用样例日志测试。
use super::*;

/// 一次游戏退出能拿到的信号。日志内容只在“修改时间落在这次运行期间”时才传进来。
#[derive(Debug, Default, Clone)]
pub struct ExitSignals<'a> {
    pub exit_code: Option<i64>,
    pub run_secs: u64,
    /// 本次运行期间写出的 `SMAPI-crash.txt`
    pub crash_log: Option<&'a str>,
    /// 本次运行期间更新过的 `SMAPI-latest.txt`（结尾一段即可）
    pub log_tail: Option<&'a str>,
}

/// 判断结果（不含时间、编号等外部信息）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Classified {
    /// `normal` / `crash` / `uncertain`
    pub kind: &'static str,
    pub title: String,
    pub reasons: Vec<String>,
    pub mods_loaded: bool,
    /// 日志里和问题有关的几行（最多 8 行）
    pub excerpt: Vec<String>,
}

/// 玩家关掉控制台窗口 / Ctrl+C 时 Windows 给的退出码 STATUS_CONTROL_C_EXIT。
const CONSOLE_CLOSED: i64 = 0xC000_013A;
/// 启动后这么快就退出，多半是没启动起来。
const QUICK_EXIT_SECS: u64 = 20;

/// 退出码显示成玩家能拿去搜的样子：小数字原样，大数字/负数显示十六进制（0xC0000005）。
pub fn exit_code_text(code: i64) -> String {
    let unsigned = code as u32 as i64;
    if (0..=255).contains(&code) {
        code.to_string()
    } else {
        format!("0x{unsigned:08X}")
    }
}
fn known_code(code: i64) -> Option<&'static str> {
    match code as u32 {
        0xC000_0005 => Some("内存访问冲突（0xC0000005）"),
        0xC000_00FD => Some("栈溢出（0xC00000FD）"),
        0xC000_0409 => Some("程序检测到内部错误后自行终止（0xC0000409）"),
        0xE043_4352 => Some(".NET 未处理的异常（0xE0434352）"),
        0x8013_1506 => Some(".NET 运行时致命错误（0x80131506）"),
        0xC000_0017 | 0x8007_000E => Some("内存不足"),
        _ => None,
    }
}

/// 日志里和闪退有关的标记行。
fn fatal_lines(text: &str) -> Vec<String> {
    let fatal = re!(
        r"(?i)^\[[\d:]+\s+CRITICAL|The game crashed when|unable to recover the game|The game failed to launch|Critical app domain exception|SMAPI failed to initialize"
    );
    text.lines()
        .filter(|l| fatal.is_match(l))
        .map(|l| l.trim_end().to_owned())
        .collect()
}
/// 最后几条报错（含 CRITICAL），给玩家看“日志里相关的片段”。
fn error_excerpt(text: &str) -> Vec<String> {
    let level = re!(r"^\[[\d:]+\s+(ERROR|CRITICAL|FATAL)\s");
    let mut out: Vec<String> = text
        .lines()
        .filter(|l| level.is_match(l))
        .map(|l| {
            let l = l.trim_end();
            if l.chars().count() > 300 {
                format!("{}…", l.chars().take(300).collect::<String>())
            } else {
                l.to_owned()
            }
        })
        .collect();
    let n = out.len();
    if n > 8 {
        out.drain(..n - 8);
    }
    out
}

pub fn classify(s: &ExitSignals) -> Classified {
    let text = s.crash_log.or(s.log_tail).unwrap_or_default();
    let tail = s.log_tail.unwrap_or_default();
    let mods_loaded = re!(r"Mods loaded and ready|Type 'help' for help").is_match(text)
        || re!(r"Mods loaded and ready|Type 'help' for help").is_match(tail);
    let fatal = {
        let mut v = fatal_lines(text);
        if s.crash_log.is_some() {
            v.extend(fatal_lines(tail));
            v.dedup();
        }
        v
    };
    let disposed = tail.lines().any(|l| l.contains("] Disposing..."));
    let press_any_key = tail.contains("Game has ended. Press any key to exit");
    let mut c = Classified {
        mods_loaded,
        excerpt: error_excerpt(text),
        ..Default::default()
    };
    let mut reasons = vec![];
    let run = format!("这次运行了 {}", duration_text(s.run_secs));
    let code = s.exit_code;
    if let Some(code) = code {
        reasons.push(format!("退出码 {}", exit_code_text(code)));
    }
    reasons.push(run);

    // 1. SMAPI 自己写了崩溃记录：最可靠
    if s.crash_log.is_some() {
        reasons.insert(0, "SMAPI 写了这次的崩溃记录（SMAPI-crash.txt）".into());
        c.kind = "crash";
        c.title = "游戏闪退了".into();
        c.reasons = reasons;
        return c;
    }
    // 2. 日志里有致命错误
    if !fatal.is_empty() {
        let launch = fatal
            .iter()
            .any(|l| l.contains("failed to launch") || l.contains("failed to initialize"));
        reasons.insert(
            0,
            if launch {
                "日志显示游戏没能启动起来".into()
            } else {
                "日志里有 SMAPI 记下的致命错误".into()
            },
        );
        c.kind = "crash";
        c.title = if launch {
            "游戏没能启动".into()
        } else {
            "游戏闪退了".into()
        };
        c.reasons = reasons;
        return c;
    }
    if press_any_key {
        reasons.insert(0, "SMAPI 提示「Game has ended」后等你按键退出".into());
        c.kind = "crash";
        c.title = "游戏没能正常运行".into();
        c.reasons = reasons;
        return c;
    }
    match code {
        Some(0) if disposed => {
            reasons.insert(0, "游戏按正常流程关闭".into());
            c.kind = "normal";
            c.title = "游戏正常退出".into();
        }
        Some(0) if s.log_tail.is_some() && !mods_loaded && s.run_secs < QUICK_EXIT_SECS => {
            reasons.insert(0, "游戏启动后很快就退出了，模组还没加载完".into());
            c.kind = "uncertain";
            c.title = "说不准：游戏很快就退出了".into();
        }
        Some(0) => {
            reasons.insert(0, "退出码正常".into());
            c.kind = "normal";
            c.title = "游戏正常退出".into();
        }
        Some(CONSOLE_CLOSED) => {
            reasons.insert(0, "SMAPI 黑窗口被关掉了".into());
            c.kind = if s.log_tail.is_some() && !mods_loaded {
                "uncertain"
            } else {
                "normal"
            };
            c.title = if c.kind == "normal" {
                "你关掉了游戏".into()
            } else {
                "说不准：模组还没加载完窗口就被关掉了".into()
            };
        }
        Some(1) if disposed => {
            reasons.insert(0, "SMAPI 以出错状态关闭了游戏".into());
            c.kind = "crash";
            c.title = "游戏闪退了".into();
        }
        Some(1) => {
            reasons.insert(
                0,
                "进程被结束了（可能是闪退，也可能是卡住后在任务管理器里结束的）".into(),
            );
            c.kind = "uncertain";
            c.title = "说不准：游戏被强制结束了".into();
        }
        Some(other) => {
            reasons.insert(
                0,
                known_code(other)
                    .map(|k| format!("游戏异常终止：{k}"))
                    .unwrap_or_else(|| "游戏异常终止".into()),
            );
            c.kind = "crash";
            c.title = "游戏闪退了".into();
        }
        None => {
            reasons.insert(0, "拿不到退出码".into());
            c.kind = "uncertain";
            c.title = "说不准这次是不是闪退".into();
        }
    }
    if c.kind == "uncertain" && s.log_tail.is_some() && !disposed && mods_loaded {
        c.reasons
            .push("日志在游戏中途停了，没有正常关闭的记录".into());
    }
    c.reasons.splice(0..0, reasons);
    c
}

pub fn duration_text(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} 秒")
    } else if secs < 3600 {
        format!("{} 分 {} 秒", secs / 60, secs % 60)
    } else {
        format!("{} 小时 {} 分", secs / 3600, secs % 3600 / 60)
    }
}

/// 读一个文件的结尾（最多 `max` 字节），按 SMAPI 日志的编码解码。
pub(super) fn read_tail(path: &Path, max: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    if len > max {
        f.seek(SeekFrom::Start(len - max)).ok()?;
    }
    let mut buf = vec![];
    f.take(max).read_to_end(&mut buf).ok()?;
    let text = smapi_log::decode_log(&buf);
    // 从中间截断时丢掉第一行残句
    Some(if len > max {
        text.split_once('\n')
            .map(|x| x.1.to_owned())
            .unwrap_or(text)
    } else {
        text
    })
}

fn modified_since(path: &Path, since: std::time::SystemTime) -> bool {
    path.metadata()
        .and_then(|m| m.modified())
        // 文件系统时间精度不一，留 2 秒余量
        .is_ok_and(|t| t + std::time::Duration::from_secs(2) >= since)
}

/// 游戏退出后收集信号、判断、保存（`data/last_game_exit.json`，日志副本放 `data/exit_logs/`）。
/// 在启动游戏的后台任务里调用，不持有引擎锁。
pub(super) fn record_exit(
    root: &Path,
    logs: &Path,
    exit_code: Option<i64>,
    launched: std::time::SystemTime,
    run_secs: u64,
) -> GameExitVerdict {
    let latest = logs.join("SMAPI-latest.txt");
    let crash = logs.join("SMAPI-crash.txt");
    let crash_text = modified_since(&crash, launched)
        .then(|| read_tail(&crash, 512 << 10))
        .flatten();
    let tail = modified_since(&latest, launched)
        .then(|| read_tail(&latest, 512 << 10))
        .flatten();
    let c = classify(&ExitSignals {
        exit_code,
        run_secs,
        crash_log: crash_text.as_deref(),
        log_tail: tail.as_deref(),
    });
    let exit_id = id();
    // 留一份日志副本：二分排查结果页要引用“出问题那一轮”的日志，下次启动 SMAPI 会覆盖原文件。
    let mut log_snapshot = None;
    if let Some(text) = crash_text.as_ref().or(tail.as_ref()) {
        let dir = root.join("exit_logs");
        if fs::create_dir_all(&dir).is_ok() {
            let name = format!("{exit_id}.txt");
            if fs::write(dir.join(&name), text).is_ok() {
                log_snapshot = Some(format!("exit_logs/{name}"));
            }
            prune(&dir, 30);
        }
    }
    let v = GameExitVerdict {
        exit_id,
        kind: c.kind.into(),
        title_zh: c.title,
        reasons: c.reasons,
        exit_code,
        exit_code_text: exit_code.map(exit_code_text),
        run_secs,
        launched_at: chrono::DateTime::<chrono::Utc>::from(launched).to_rfc3339(),
        exited_at: now(),
        crash_log_found: crash_text.is_some(),
        mods_loaded: c.mods_loaded,
        excerpt: c.excerpt,
        log_snapshot,
    };
    let _ = write_json(&root.join("last_game_exit.json"), &v);
    v
}
/// 只留最近 `keep` 份日志副本。
fn prune(dir: &Path, keep: usize) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut files: Vec<_> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort();
    for (_, p) in &files[..files.len() - keep] {
        let _ = fs::remove_file(p);
    }
}

impl Engine {
    pub fn get_last_game_exit(&self) -> AppResult<Option<GameExitVerdict>> {
        let p = self.root.join("last_game_exit.json");
        if !p.is_file() {
            return Ok(None);
        }
        Ok(serde_json::from_slice(&fs::read(p)?).ok())
    }
    /// 读某次退出时留的日志副本
    pub(super) fn exit_log(&self, v: &GameExitVerdict) -> Option<String> {
        let rel = v.log_snapshot.as_deref()?;
        fs::read_to_string(checked(&self.root, rel).ok()?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str) -> String {
        fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../tests/fixtures/smapi_logs")
                .join(name),
        )
        .unwrap()
    }
    fn run(code: Option<i64>, secs: u64, crash: Option<&str>, tail: Option<&str>) -> Classified {
        classify(&ExitSignals {
            exit_code: code,
            run_secs: secs,
            crash_log: crash,
            log_tail: tail,
        })
    }

    #[test]
    fn normal_exit_with_dispose_is_normal() {
        let log = fixture("smapi-normal-exit.txt");
        let c = run(Some(0), 900, None, Some(&log));
        assert_eq!(c.kind, "normal");
        assert!(c.mods_loaded);
        assert!(c.excerpt.is_empty());
    }

    #[test]
    fn smapi_critical_and_crash_log_are_crash() {
        let log = fixture("smapi-crash-update-loop.txt");
        // SMAPI 把日志复制成 SMAPI-crash.txt，退出码 1
        let c = run(Some(1), 160, Some(&log), Some(&log));
        assert_eq!(c.kind, "crash");
        assert!(c.reasons[0].contains("SMAPI-crash.txt"), "{:?}", c.reasons);
        assert!(c.excerpt.iter().any(|l| l.contains("CRITICAL")));
        assert!(c.excerpt.iter().any(|l| l.contains("update loop")));
        // 崩溃记录没找到（比如路径不同），只靠日志里的 CRITICAL 也能判出来
        let c = run(Some(1), 160, None, Some(&log));
        assert_eq!(c.kind, "crash");
        assert!(c.reasons[0].contains("致命错误"));
    }

    #[test]
    fn launch_failure_exits_with_zero_but_is_crash() {
        let log = fixture("smapi-launch-failed.txt");
        let c = run(Some(0), 40, None, Some(&log));
        assert_eq!(c.kind, "crash");
        assert_eq!(c.title, "游戏没能启动");
        assert!(!c.mods_loaded);
    }

    #[test]
    fn process_level_crash_codes_are_crash() {
        let log = fixture("smapi-abrupt.txt");
        for code in [0xC000_0005_u32, 0xE043_4352, 0xC000_00FD] {
            let c = run(Some(code as i32 as i64), 200, None, Some(&log));
            assert_eq!(c.kind, "crash", "{code:x}");
            assert!(
                c.reasons.iter().any(|r| r.contains("0x")),
                "{:?}",
                c.reasons
            );
        }
        assert_eq!(exit_code_text(0xC000_0005_u32 as i32 as i64), "0xC0000005");
        assert_eq!(exit_code_text(1), "1");
    }

    #[test]
    fn ambiguous_exits_are_uncertain() {
        let log = fixture("smapi-abrupt.txt");
        // 退出码 1 但日志戛然而止：可能是任务管理器结束的
        let c = run(Some(1), 300, None, Some(&log));
        assert_eq!(c.kind, "uncertain");
        assert!(c.reasons.iter().any(|r| r.contains("中途停了")));
        // 拿不到退出码
        assert_eq!(run(None, 300, None, Some(&log)).kind, "uncertain");
        // 很快退出、模组没加载完
        let short = "[20:01:02 INFO  SMAPI] SMAPI 4.1.10 with Stardew Valley 1.6.15\n";
        assert_eq!(run(Some(0), 5, None, Some(short)).kind, "uncertain");
        // 关掉黑窗口：加载完了算正常，没加载完说不准
        assert_eq!(
            run(Some(CONSOLE_CLOSED), 600, None, Some(&log)).kind,
            "normal"
        );
        assert_eq!(
            run(Some(CONSOLE_CLOSED), 8, None, Some(short)).kind,
            "uncertain"
        );
    }

    #[test]
    fn exit_code_zero_without_log_is_normal() {
        let c = run(Some(0), 1200, None, None);
        assert_eq!(c.kind, "normal");
    }

    #[test]
    fn record_exit_uses_only_logs_written_during_this_run() -> AppResult<()> {
        let t = tempfile::tempdir()?;
        let logs = t.path().join("ErrorLogs");
        fs::create_dir_all(&logs)?;
        fs::write(
            logs.join("SMAPI-crash.txt"),
            fixture("smapi-crash-update-loop.txt"),
        )?;
        fs::write(
            logs.join("SMAPI-latest.txt"),
            fixture("smapi-normal-exit.txt"),
        )?;
        // 启动时间在两份日志之后很久：都不算这次的
        let launched = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        let v = record_exit(t.path(), &logs, Some(0), launched, 900);
        assert_eq!(v.kind, "normal");
        assert!(!v.crash_log_found);
        assert!(v.log_snapshot.is_none());
        // 启动时间在日志之前：崩溃记录算这次的
        let launched = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let v = record_exit(t.path(), &logs, Some(1), launched, 60);
        assert_eq!(v.kind, "crash");
        assert!(v.crash_log_found);
        let snap = v.log_snapshot.clone().unwrap();
        assert!(fs::read_to_string(t.path().join(snap))?.contains("CRITICAL"));
        let saved: GameExitVerdict =
            serde_json::from_slice(&fs::read(t.path().join("last_game_exit.json"))?)?;
        assert_eq!(saved.exit_id, v.exit_id);
        Ok(())
    }
}
