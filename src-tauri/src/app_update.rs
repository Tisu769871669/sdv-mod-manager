//! SDV Mod Manager — V1.6 管家自更新后端模块（对应 `docs/IPC_CONTRACT.md` S 节）
//!
//! 职责涵盖：
//! 1. 基于 `sha2::Sha256` 的流式文件与下载完整性校验（`sha256_finalize_hex` 与 `sha256_file`）；
//! 2. GitHub Releases 最新版本匿名检查、启动自动检查开关、6 小时自动检查节流缓存、语义化版本比较与跳过指定版本；
//! 3. 目录写权限前置探测、流式下载进度推送、非阻塞即时取消与强制 SHA-256 摘要核验；
//! 4. SQLite WAL 安全快照备份（`VACUUM INTO`）、便携版 `.exe` -> `.exe.old` 原地改名替换与失败自愈；
//! 5. 单事务 `ATTACH DATABASE` 全库对齐还原、`settings.json` 原子恢复与释放单实例锁重启。

use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::io::AsyncWriteExt;

/// 官方 GitHub Releases 页面地址（网络/权限/校验错误统一附于 `details.releases_url`）
pub(crate) const RELEASES_PAGE_URL: &str =
    "https://github.com/Tisu769871669/sdv-mod-manager/releases";

/// 默认的 GitHub 最新正式版查询接口（匿名访问，严禁附带用户 `github_token`）
const DEFAULT_LATEST_API_URL: &str =
    "https://api.github.com/repos/Tisu769871669/sdv-mod-manager/releases/latest";

/// 自动检查节流窗口：6 小时（21,600 秒）
const CHECK_THROTTLE_SECS: i64 = 21_600;

/// SQLite `meta` 表中的自更新状态持久化键
const META_KEY: &str = "app_update";

/// 下载完成并通过 SHA-256 校验的待替换安装包文件名（位于 exe 同目录）
const READY_EXE_NAME: &str = ".sdv-app-update-ready.exe";

/// 流式下载过程中的临时文件名前缀与后缀
const PART_PREFIX: &str = ".sdv-app-update-";
const PART_SUFFIX: &str = ".part";

/// 升级前核心数据库与设置备份目录名（位于 `data/` 下）
const BACKUP_DIR_NAME: &str = "app_update_backup";
const BACKUP_TMP_DIR_NAME: &str = ".app_update_backup_tmp";
const BACKUP_PREV_DIR_NAME: &str = ".app_update_backup_prev";
/// 回退操作期间暂存当前数据库与设置的保护快照目录（位于 `data/` 下，回退落稳后自动删除）
const ROLLBACK_RESCUE_PREFIX: &str = "app_update_rollback_rescue-";
const BACKUP_META_FILE: &str = "backup_meta.json";

/// exe 改名遇到杀毒软件临时占用时的最大重试次数与退避间隔（每次 150ms，共 5 次重试）
const EXE_RENAME_MAX_RETRIES: usize = 5;
const EXE_RENAME_RETRY_INTERVAL: Duration = Duration::from_millis(150);

// ─────────────────────── 1. 基于 sha2::Sha256 的流式完整性校验 ───────────────────────

/// 将 `sha2::Sha256` 计算结果格式化为 64 位小写十六进制摘要
pub(crate) fn sha256_finalize_hex(hasher: Sha256) -> String {
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// 带退避重试的流式 SHA-256 校验：若杀软短暂独占锁定 `ready.exe`（Windows os error 32/33），自动退避重试并在持续锁定时归类为 `APP_UPDATE_FILE_LOCKED`
fn sha256_file_with_retry(path: &Path, exe_dir: &Path) -> AppResult<String> {
    let lp = long_path(path);
    for retry in 0..=EXE_RENAME_MAX_RETRIES {
        match fs::File::open(&lp) {
            Ok(mut file) => {
                let mut buf = vec![0u8; 64 * 1024];
                let mut hasher = Sha256::new();
                loop {
                    match file.read(&mut buf) {
                        Ok(0) => return Ok(sha256_finalize_hex(hasher)),
                        Ok(n) => hasher.update(&buf[..n]),
                        Err(e) => {
                            if is_retryable_exe_rename_error(&e) && retry < EXE_RENAME_MAX_RETRIES {
                                std::thread::sleep(EXE_RENAME_RETRY_INTERVAL);
                                break;
                            }
                            return Err(classify_exe_fs_err(
                                exe_dir,
                                &e,
                                Some("尚未改动当前管家程序"),
                                format!("读取待替换安装包校验失败（{e}），尚未改动当前管家程序。"),
                            ));
                        }
                    }
                }
            }
            Err(e) => {
                if is_retryable_exe_rename_error(&e) && retry < EXE_RENAME_MAX_RETRIES {
                    std::thread::sleep(EXE_RENAME_RETRY_INTERVAL);
                    continue;
                }
                return Err(classify_exe_fs_err(
                    exe_dir,
                    &e,
                    Some("尚未改动当前管家程序"),
                    format!("读取待替换安装包校验失败（{e}），尚未改动当前管家程序。"),
                ));
            }
        }
    }
    unreachable!()
}

/// 按 64KB 缓冲流式读取磁盘文件并用 `sha2::Sha256` 计算十六进制小写摘要
pub(crate) fn sha256_file(path: &Path) -> AppResult<String> {
    let mut file = fs::File::open(long_path(path))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut hasher = Sha256::new();
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(sha256_finalize_hex(hasher))
}

// ─────────────────────── 2. 运行时控制器与持久化状态模型 ───────────────────────

/// 跨 `Engine::session` 共享的自更新并发控制与状态容器
#[derive(Default)]
pub(crate) struct AppUpdateController {
    /// 当前是否正在后台流式下载新版安装包
    pub(crate) downloading: AtomicBool,
    /// 用户是否已请求取消当前流式下载
    pub(crate) cancelled: AtomicBool,
    /// 异步通知：立即唤醒阻塞在网络流上的 `tokio::select!` 下载循环
    pub(crate) cancel_notify: tokio::sync::Notify,
    /// 已完成替换或回退、等待重启生效的 `(target_version, reason)`
    pub(crate) pending_restart: Mutex<Option<(String, String)>>,
    /// 单元测试或 `update-sandbox` 测试构建覆盖 GitHub `/releases/latest` 地址（正式包不编译，固定走 GitHub）
    #[cfg(any(test, feature = "update-sandbox"))]
    pub(crate) api_url_override: Mutex<Option<String>>,
    /// 单元测试或 `update-sandbox` 测试构建覆盖当前管家运行版本号（正式包不编译，固定取 `CARGO_PKG_VERSION`）
    #[cfg(any(test, feature = "update-sandbox"))]
    pub(crate) current_version_override: Mutex<Option<String>>,
    /// 单元测试失败注入：在 `apply_app_update` 把 `.exe` 移到 `.old` 后、移入 `ready.exe` 前触发
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    pub(crate) test_hook_before_ready_swap: Mutex<Option<Box<dyn Fn(&Path, &Path) + Send>>>,
    /// 单元测试失败注入：在 `rollback_app_update` 数据库还原后、写 `settings.json` 前触发
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    pub(crate) test_hook_before_rollback_settings:
        Mutex<Option<Box<dyn Fn(&Path, &Path) -> AppResult<()> + Send>>>,
    /// 单元测试失败注入：在 `rollback_app_update` 失败触发 exe 还原前触发
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    pub(crate) test_hook_before_rollback_exe_revert:
        Mutex<Option<Box<dyn Fn(&Path, &Path) + Send>>>,
}

/// 仅 `update-sandbox` 测试构建：启动时读两个环境变量，把自更新指向本地假 Release、并假装成旧版本。
/// - `SDV_MM_UPDATE_API_URL`：替代 GitHub `/releases/latest` 地址（有 override 时才允许 `http://127.0.0.1:` / `http://localhost:` 下载地址）
/// - `SDV_MM_UPDATE_CURRENT_VERSION`：覆盖当前版本号（如 `1.5.99`）
///
/// 正式包不开这个 feature，这个函数和上面的版本覆盖字段都不会编译进去。
#[cfg(feature = "update-sandbox")]
pub(crate) fn apply_update_sandbox_env(ctl: &AppUpdateController) {
    let read = |key: &str| {
        std::env::var(key)
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    if let Some(url) = read("SDV_MM_UPDATE_API_URL") {
        *ctl.api_url_override
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(url);
    }
    if let Some(ver) = read("SDV_MM_UPDATE_CURRENT_VERSION") {
        *ctl.current_version_override
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(normalize_version(&ver));
    }
}

impl AppUpdateController {
    /// 测试 / `update-sandbox` 构建下的 `/releases/latest` 覆盖地址；正式包里恒为 `None`（字段都不编译）
    pub(crate) fn api_url_override_value(&self) -> Option<String> {
        #[cfg(any(test, feature = "update-sandbox"))]
        {
            self.api_url_override
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        }
        #[cfg(not(any(test, feature = "update-sandbox")))]
        {
            None
        }
    }
}

#[cfg(feature = "update-sandbox")]
enum SandboxRequest {
    Check,
    Download,
}

#[cfg(feature = "update-sandbox")]
impl AppUpdateController {
    // 只为显式指定的本地假 Release 绕过代理，禁止跳转；其余请求复用原客户端。
    fn sandbox_client(
        &self,
        url: &str,
        request: SandboxRequest,
    ) -> AppResult<Option<reqwest::Client>> {
        if self.api_url_override_value().is_none()
            || !(url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:"))
        {
            return Ok(None);
        }
        // 单看前缀会把 127.0.0.1:端口@其他主机 误判为回环地址。
        let parsed = reqwest::Url::parse(url).map_err(|_| invalid())?;
        if !matches!(parsed.host_str(), Some("127.0.0.1" | "localhost"))
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(invalid());
        }
        let builder = reqwest::Client::builder()
            .user_agent("SDV-Mod-Manager/1.0")
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15));
        let builder = match request {
            SandboxRequest::Check => builder.timeout(Duration::from_secs(90)),
            SandboxRequest::Download => builder.read_timeout(Duration::from_secs(60)),
        };
        Ok(Some(builder.build()?))
    }
}

/// 下载进行态 RAII 守卫，保证任何正常返回、错误分支或 panic 均复位 `downloading`
struct DownloadingGuard<'a>(&'a AppUpdateController);

impl Drop for DownloadingGuard<'_> {
    fn drop(&mut self) {
        self.0.downloading.store(false, Ordering::SeqCst);
    }
}

/// SQLite `meta` 表 `"app_update"` 键持久化记录
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct PersistedAppUpdateMeta {
    last_checked_at: Option<String>,
    skipped_version: Option<String>,
    latest: Option<AppUpdateReleaseInfo>,
    downloaded_version: Option<String>,
    downloaded_sha256: Option<String>,
}

/// `data/app_update_backup/backup_meta.json` 备份元信息
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct AppUpdateBackupMeta {
    previous_version: String,
    target_version: String,
    backed_up_at: String,
    // V1.6.0 的备份没有摘要，仍检查数据库结构和文件类型。
    hashes: Option<BackupHashes>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct BackupHashes {
    exe: String,
    database: String,
    settings: Option<String>,
}

impl BackupHashes {
    fn capture(exe: &Path, dir: &Path) -> AppResult<Self> {
        let settings = checked(dir, "settings.json")?;
        Ok(Self {
            exe: sha256_file(exe)?,
            database: sha256_file(&checked(dir, "manager.db")?)?,
            settings: long_path(&settings)
                .try_exists()?
                .then(|| sha256_file(&settings))
                .transpose()?,
        })
    }
}

// ─────────────────────── 3. 路径、版本与摘要校验辅助函数 ───────────────────────

/// 规范化真实运行 exe 路径：转为绝对路径，并在意外以 `.old` 或 `.rolled-back` 启动时还原到 `.exe`
pub(crate) fn normalize_runtime_exe_path(raw_exe: &Path) -> PathBuf {
    let mut p = std::path::absolute(raw_exe).unwrap_or_else(|_| raw_exe.to_path_buf());
    let replacement = p.file_name().and_then(|n| n.to_str()).and_then(|name| {
        let mut clean = name;
        loop {
            let lower = clean.to_ascii_lowercase();
            if lower.ends_with(".old") {
                clean = &clean[..clean.len() - 4];
            } else if lower.ends_with(".rolled-back") {
                clean = &clean[..clean.len() - ".rolled-back".len()];
            } else {
                break;
            }
        }
        (clean != name && !clean.is_empty()).then(|| clean.to_owned())
    });
    if let Some(clean_name) = replacement {
        p.set_file_name(clean_name);
    }
    p
}

/// 拼接 `<exe_path>.old` 备份路径
fn old_exe_path(exe_path: &Path) -> PathBuf {
    let mut os = exe_path.as_os_str().to_os_string();
    os.push(".old");
    PathBuf::from(os)
}

/// 拼接 `<exe_path>.old.prev` 暂存旧备份路径（新替换完全成功后才删除，避免先删旧 `.old` 后中途失败丢失回退能力）
fn old_exe_prev_path(exe_path: &Path) -> PathBuf {
    let mut os = exe_path.as_os_str().to_os_string();
    os.push(".old.prev");
    PathBuf::from(os)
}

/// 拼接 `<exe_path>.rolled-back` 临时回退路径
fn rolled_back_exe_path(exe_path: &Path) -> PathBuf {
    let mut os = exe_path.as_os_str().to_os_string();
    os.push(".rolled-back");
    PathBuf::from(os)
}

/// 从启动命令行参数解析 `--wait-pid <pid>` 或 `--wait-pid=<pid>`（忽略 0 与自身 PID）
pub(crate) fn parse_wait_pid_arg(args: &[String]) -> Option<u32> {
    let self_pid = std::process::id();
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        let raw = if arg == "--wait-pid" {
            iter.next().map(String::as_str)
        } else {
            arg.strip_prefix("--wait-pid=")
        };
        if let Some(pid_str) = raw {
            if let Ok(pid) = pid_str.trim().parse::<u32>() {
                if pid > 0 && pid != self_pid {
                    return Some(pid);
                }
            }
        }
    }
    None
}

/// 等待指定 PID 的旧进程完全退出，最多等待 `timeout`；返回 `true` 表示旧进程已退出，`false` 表示超时。
pub(crate) fn wait_for_pid_exit(pid: u32, timeout: Duration) -> bool {
    wait_for_process(pid, timeout, true)
}

fn wait_for_process(pid: u32, timeout: Duration, _require_older: bool) -> bool {
    if pid == 0 || pid == std::process::id() {
        return true;
    }

    #[cfg(windows)]
    {
        const SYNCHRONIZE: u32 = 0x0010_0000;
        const WAIT_OBJECT_0: u32 = 0x0000_0000;
        const ERROR_INVALID_PARAMETER: i32 = 87;

        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> isize;
            fn GetCurrentProcess() -> isize;
            fn GetProcessTimes(
                process: isize,
                created: *mut u64,
                exit: *mut u64,
                kernel: *mut u64,
                user: *mut u64,
            ) -> i32;
            fn WaitForSingleObject(handle: isize, milliseconds: u32) -> u32;
            fn CloseHandle(handle: isize) -> i32;
        }

        // SAFETY: OpenProcess/WaitForSingleObject/CloseHandle 为标准 Win32 kernel32 API，句柄在当前作用域内立即关闭
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let handle =
            unsafe { OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle != 0 {
            // FILETIME 为两个连续的 32 位字。旧进程一定早于新管家创建，较新的同号进程已复用 PID。
            let created = |process| {
                let (mut start, mut end, mut kernel, mut user) = (0, 0, 0, 0);
                let ok = unsafe {
                    GetProcessTimes(process, &mut start, &mut end, &mut kernel, &mut user)
                };
                (ok != 0).then_some(start)
            };
            if _require_older
                && created(handle)
                    .zip(created(unsafe { GetCurrentProcess() }))
                    .is_some_and(|(target, this)| target > this)
            {
                unsafe {
                    CloseHandle(handle);
                }
                return true;
            }
            let wait_ms = timeout.as_millis().min(u32::MAX as u128 - 1) as u32;
            let rc = unsafe { WaitForSingleObject(handle, wait_ms) };
            unsafe {
                CloseHandle(handle);
            }
            return rc == WAIT_OBJECT_0;
        }
        if std::io::Error::last_os_error().raw_os_error() == Some(ERROR_INVALID_PARAMETER) {
            // 进程号已不存在，说明旧进程在进入本函数前已完全退出
            return true;
        }
    }

    // 非 Windows 或 OpenProcess 受限时回退到 sysinfo 轮询检测
    let target = sysinfo::Pid::from_u32(pid);
    let mut sys = sysinfo::System::new();
    let deadline = Instant::now() + timeout;
    loop {
        sys.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&[target]),
            true,
            sysinfo::ProcessRefreshKind::nothing(),
        );
        if sys.process(target).is_none() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// 启动时自动清理上次异常中断或回退遗留的临时文件（`.exe.rolled-back`、`.exe.old.prev`、`.sdv-app-update-*.part`、临时备份目录）。
/// 注意：严格保留 `.exe.old` 与 `data/app_update_backup/`，以便升级重启后玩家仍可一键回到上一版！
pub(crate) fn cleanup_app_update_remnants(exe_path: &Path, data_root: &Path) {
    // 断电可能发生在旧备份改名和新备份就位之间。此时 prev 是唯一可回退的快照。
    let prior = data_root.join(BACKUP_PREV_DIR_NAME);
    let live = data_root.join(BACKUP_DIR_NAME);
    if matches!(long_path(&live).try_exists(), Ok(false))
        && long_path(&prior)
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir() && !link(&m))
    {
        let _ = fs::rename(long_path(&prior), long_path(&live));
    }
    let rolled_back = rolled_back_exe_path(exe_path);
    // 若回退尚未收尾而正式文件或 .old 缺位，.rolled-back 可能是唯一的新版可执行文件。
    let interrupted = long_path(&data_root.join(BACKUP_DIR_NAME)).is_dir()
        && (!long_path(exe_path).is_file() || !long_path(&old_exe_path(exe_path)).is_file());
    if !interrupted
        && long_path(&rolled_back)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && !link(&m))
    {
        let _ = fs::remove_file(long_path(&rolled_back));
    }

    // 仅当主 exe 与 `.exe.old` 均在位时，才清理历史暂存的 `.exe.old.prev`
    let old_exe = old_exe_path(exe_path);
    let old_prev = old_exe_prev_path(exe_path);
    if long_path(exe_path).is_file()
        && long_path(&old_exe).is_file()
        && matches!(long_path(&prior).try_exists(), Ok(false))
        && long_path(&old_prev)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && !link(&m))
    {
        let _ = fs::remove_file(long_path(&old_prev));
    }

    if let Some(exe_dir) = exe_path.parent() {
        if let Ok(entries) = fs::read_dir(long_path(exe_dir)) {
            for entry in entries.flatten() {
                let name = txt(entry.file_name());
                if name.starts_with(PART_PREFIX)
                    && name.ends_with(PART_SUFFIX)
                    && entry
                        .path()
                        .symlink_metadata()
                        .is_ok_and(|m| m.is_file() && !link(&m))
                {
                    let _ = fs::remove_file(long_path(&entry.path()));
                }
            }
        }
    }

    // 旧版遗留的 .app_update_rollback_guard 和新版救援目录都可能是唯一副本。
    if matches!(long_path(&prior).try_exists(), Ok(false)) {
        let p = data_root.join(BACKUP_TMP_DIR_NAME);
        if long_path(&p)
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir() && !link(&m))
        {
            let _ = fs::remove_dir_all(long_path(&p));
        }
    }
}

/// 剥离首尾空白与前导 `v` / `V`，保留预发布后缀用于规范化展示
pub(crate) fn normalize_version(raw: &str) -> String {
    let raw = raw.trim();
    raw.strip_prefix(['v', 'V']).unwrap_or(raw).to_owned()
}

// 管家标签遵循 SemVer。模组版本允许的非标准后缀不能用于决定替换管家程序。
fn compare_versions(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let a = semver::Version::parse(&normalize_version(a)).ok()?;
    let b = semver::Version::parse(&normalize_version(b)).ok()?;
    Some(a.cmp_precedence(&b))
}

pub(crate) fn is_newer_version(candidate: &str, current: &str) -> bool {
    compare_versions(candidate, current) == Some(std::cmp::Ordering::Greater)
}

pub(crate) fn same_version(a: &str, b: &str) -> bool {
    compare_versions(a, b) == Some(std::cmp::Ordering::Equal)
}

/// 解析并校验 GitHub Asset `digest` 字段（必须形如 `"sha256:<64位十六进制>"`），返回全小写 64 位摘要
pub(crate) fn parse_sha256_digest(digest: &str) -> Option<String> {
    let trimmed = digest.trim();
    let hex = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))?;
    let hex = hex.trim();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

/// 构造附带官方下载页地址的 `NETWORK_ERROR`
fn app_update_network_err(message: impl Into<String>) -> AppError {
    AppError::with_details(
        "NETWORK_ERROR",
        message,
        json!({ "releases_url": RELEASES_PAGE_URL }),
    )
}

/// 构造附带 `exe_dir` 与官方下载页地址的 `APP_UPDATE_DIR_NOT_WRITABLE`
fn dir_not_writable_err(exe_dir: &Path, detail: &dyn std::fmt::Display) -> AppError {
    AppError::with_details(
        "APP_UPDATE_DIR_NOT_WRITABLE",
        format!(
            "管家所在文件夹无法写入（{detail}）。如果管家放在了 Program Files 等受保护目录，请把管家整个文件夹移到普通盘符目录后再试，或打开下载页手动下载。"
        ),
        json!({
            "exe_dir": txt(exe_dir),
            "releases_url": RELEASES_PAGE_URL,
        }),
    )
}

/// 判断 IO 错误是否属于杀毒软件或其他进程临时独占文件（Windows ERROR_SHARING_VIOLATION=32 / ERROR_LOCK_VIOLATION=33）
fn is_file_locked_error(err: &std::io::Error) -> bool {
    #[cfg(windows)]
    {
        matches!(err.raw_os_error(), Some(32 | 33))
    }
    #[cfg(not(windows))]
    {
        let _ = err;
        false
    }
}

/// 判断改名错误是否值得短暂退避重试（Windows 杀软扫描常见 os error 32/33 或短暂 PermissionDenied）
fn is_retryable_exe_rename_error(err: &std::io::Error) -> bool {
    is_file_locked_error(err) || err.kind() == std::io::ErrorKind::PermissionDenied
}

/// 带固定退避重试的原地改名：用于对抗 Windows Defender 等杀软对新写入 `.exe` 的短暂扫描锁（共尝试 1 + 5 次，每次间隔 150ms）
fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let from_lp = long_path(from);
    let to_lp = long_path(to);
    for retry in 0..=EXE_RENAME_MAX_RETRIES {
        match fs::rename(&from_lp, &to_lp) {
            Ok(()) => return Ok(()),
            Err(err) => {
                if !is_retryable_exe_rename_error(&err) || retry == EXE_RENAME_MAX_RETRIES {
                    return Err(err);
                }
                std::thread::sleep(EXE_RENAME_RETRY_INTERVAL);
            }
        }
    }
    unreachable!()
}

/// 构造附带 `exe_dir` 与官方下载页地址的 `APP_UPDATE_FILE_LOCKED`（单独区分杀软占用，避免误报「目录不可写」）
fn file_locked_err(
    exe_dir: &Path,
    detail: &dyn std::fmt::Display,
    suffix: Option<&str>,
) -> AppError {
    let msg = match suffix {
        Some(extra) if !extra.is_empty() => format!(
            "文件被杀毒软件或其他程序临时占用（{detail}），{extra}。请稍后重试，或打开下载页手动更新。"
        ),
        _ => format!(
            "文件被杀毒软件或其他程序临时占用（{detail}），请稍后重试，或打开下载页手动更新。"
        ),
    };
    AppError::with_details(
        "APP_UPDATE_FILE_LOCKED",
        msg,
        json!({
            "exe_dir": txt(exe_dir),
            "releases_url": RELEASES_PAGE_URL,
        }),
    )
}

/// 统一将 exe 目录文件操作错误归类为 `APP_UPDATE_FILE_LOCKED`、`APP_UPDATE_DIR_NOT_WRITABLE` 或 `IO_ERROR`
fn classify_exe_fs_err(
    exe_dir: &Path,
    err: &std::io::Error,
    locked_suffix: Option<&str>,
    fallback_msg: String,
) -> AppError {
    if is_file_locked_error(err) {
        file_locked_err(exe_dir, err, locked_suffix)
    } else if err.kind() == std::io::ErrorKind::PermissionDenied {
        dir_not_writable_err(exe_dir, err)
    } else {
        AppError::with_details(
            "IO_ERROR",
            fallback_msg,
            json!({
                "exe_dir": txt(exe_dir),
                "releases_url": RELEASES_PAGE_URL,
            }),
        )
    }
}

/// 提取路径末尾文件名（无文件名时回退完整路径文本）
fn path_filename(path: &Path) -> String {
    path.file_name()
        .map(txt)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| txt(path))
}

/// 构造替换或回退中途自愈也失败时的 `APP_UPDATE_SWAP_BROKEN`（绝不谎称「已自动恢复」，明确给出需手动改回的两个完整文件名）
fn swap_broken_err(
    from_path: &Path,
    to_path: &Path,
    exe_dir: &Path,
    action_label: &str,
    orig_err: &dyn std::fmt::Display,
    heal_err: &dyn std::fmt::Display,
    extra_note: Option<&str>,
) -> AppError {
    let from_filename = path_filename(from_path);
    let to_filename = path_filename(to_path);
    let extra = extra_note
        .filter(|s| !s.is_empty())
        .map(|s| format!("；{s}"))
        .unwrap_or_default();
    // 第一次换回失败时旧版仍占着正式文件名，先移走它，不能直接覆盖。
    let mut steps = Vec::new();
    let mut instructions = String::new();
    if long_path(to_path).exists() {
        let displaced = format!("{to_filename}.saved-{}", id());
        instructions = format!("先将「{to_filename}」改名为「{displaced}」，再");
        steps.push(AppUpdateRenameStep {
            from_filename: to_filename.clone(),
            to_filename: displaced,
        });
    }
    steps.push(AppUpdateRenameStep {
        from_filename: from_filename.clone(),
        to_filename: to_filename.clone(),
    });
    AppError::with_details(
        "APP_UPDATE_SWAP_BROKEN",
        format!(
            "{action_label}失败（{orig_err}），且自动恢复原有程序文件也失败（{heal_err}）{extra}。请保留备份，关闭管家后打开管家所在目录（{}），{instructions}把「{from_filename}」改回「{to_filename}」，或打开下载页重新下载覆盖。",
            txt(exe_dir)
        ),
        json!({
            "rename_steps": steps,
            "from_filename": from_filename,
            "to_filename": to_filename,
            "from_path": txt(from_path),
            "to_path": txt(to_path),
            "exe_dir": txt(exe_dir),
            "swap_error": orig_err.to_string(),
            "heal_error": heal_err.to_string(),
            "releases_url": RELEASES_PAGE_URL,
        }),
    )
}

fn restart_lock_error() -> AppError {
    AppError::new(
        "APP_UPDATE_RESTART_FAILED",
        "未能确认单实例锁已释放，尚未启动新进程。请稍后重试，或关闭管家再重新打开。",
    )
}

fn restart_after_unlock<T>(
    rx: std::sync::mpsc::Receiver<()>,
    deadline: Instant,
    spawn: impl FnOnce() -> AppResult<T>,
) -> AppResult<T> {
    rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|_| restart_lock_error())?;
    // 插件没有单独重获互斥锁和隐藏窗口的接口，重新初始化插件可能直接退出本进程。
    spawn().map_err(|mut err| {
        err.message = format!(
            "启动管家失败，单实例锁已释放。请先关闭当前管家，再重新打开。{}",
            err.message
        );
        err
    })
}

/// 拉起新管家进程（附加 `--wait-pid <旧pid>` 参数）
fn spawn_restarted_process(exe_path: &Path, parent_pid: u32) -> AppResult<std::process::Child> {
    if !long_path(exe_path).is_file() {
        return Err(AppError::with_details(
            "APP_UPDATE_RESTART_FAILED",
            format!(
                "未找到可启动的管家程序文件（{}），程序可能被杀毒软件隔离。当前管家保持运行，请检查杀软隔离区或打开下载页手动下载。",
                txt(exe_path)
            ),
            json!({
                "exe_path": txt(exe_path),
                "releases_url": RELEASES_PAGE_URL,
            }),
        ));
    }
    let exe_dir = exe_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    std::process::Command::new(exe_path)
        .current_dir(&exe_dir)
        .arg("--wait-pid")
        .arg(parent_pid.to_string())
        .spawn()
        .map_err(|e| {
            AppError::with_details(
                "APP_UPDATE_RESTART_FAILED",
                format!(
                    "启动新版管家失败（{e}），程序可能被杀毒软件拦截或隔离。请检查杀软提示和程序文件 {}。",
                    txt(exe_path)
                ),
                json!({
                    "exe_path": txt(exe_path),
                    "releases_url": RELEASES_PAGE_URL,
                }),
            )
        })
}

/// 真实探测 `exe` 所在目录当前是否可创建并删除临时文件（避免误判 Windows 文件夹 `FILE_ATTRIBUTE_READONLY` 装饰位）
fn probe_dir_writable(dir: &Path) -> bool {
    if !long_path(dir).is_dir() {
        return false;
    }
    tempfile::Builder::new()
        .prefix(".sdv-write-probe-")
        .tempfile_in(long_path(dir))
        .is_ok()
}

/// 读取 `data/app_update_backup/backup_meta.json`
fn read_backup_meta(backup_dir: &Path) -> Option<AppUpdateBackupMeta> {
    let bytes = fs::read(long_path(&backup_dir.join(BACKUP_META_FILE))).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// 从 GitHub `/releases/latest` JSON 解析 `AppUpdateReleaseInfo`
/// 挑选规则：优先匹配 `SDV-Mod-Manager.exe`（忽略大小写）；若无同名资产，则回退唯一的 `.exe` 资产。
fn parse_latest_release(v: &Value) -> AppResult<AppUpdateReleaseInfo> {
    let tag_name = v["tag_name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            app_update_network_err(
                "GitHub 返回的版本信息缺少 tag_name，请稍后重试或打开下载页查看。",
            )
        })?;
    let version = normalize_version(tag_name);
    if semver::Version::parse(&version).is_err() {
        return Err(app_update_network_err(
            "GitHub 返回的版本号格式无效，请打开下载页手动查看。",
        ));
    }

    let name = v["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(tag_name)
        .to_owned();
    let published_at = v["published_at"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let body = v["body"].as_str().unwrap_or_default().to_owned();
    let html_url = v["html_url"]
        .as_str()
        .map(str::trim)
        .filter(|s| s.starts_with("https://github.com/"))
        .unwrap_or(RELEASES_PAGE_URL)
        .to_owned();

    // 发布页可能还包含安装器或诊断工具，只允许使用正式便携版文件。
    let chosen = v["assets"].as_array().into_iter().flatten().find(|asset| {
        asset["name"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case("SDV-Mod-Manager.exe"))
    });

    let (asset_name, asset_size, download_url, digest, sha256) = if let Some(asset) = chosen {
        let a_name = asset["name"].as_str().unwrap_or_default().trim().to_owned();
        let a_size = asset["size"].as_u64().unwrap_or(0);
        let a_url = asset["browser_download_url"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned();
        let raw_digest = asset["digest"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned();
        let parsed_sha = parse_sha256_digest(&raw_digest).unwrap_or_default();
        (a_name, a_size, a_url, raw_digest, parsed_sha)
    } else {
        (
            String::new(),
            0,
            String::new(),
            String::new(),
            String::new(),
        )
    };

    Ok(AppUpdateReleaseInfo {
        version,
        tag_name: tag_name.to_owned(),
        name,
        published_at,
        body,
        html_url,
        asset_name,
        asset_size,
        download_url,
        digest,
        sha256,
    })
}

/// SQLite 标识符双引号安全转义
fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

/// 通过 `ATTACH DATABASE` 在单笔事务内将当前 `main` 数据库完整对齐还原到升级前备份库，并截断 WAL
fn restore_db_from_backup(conn: &rusqlite::Connection, backup_db_path: &Path) -> AppResult<()> {
    conn.execute(
        "ATTACH DATABASE ?1 AS app_rollback_src;",
        [txt(backup_db_path)],
    )?;

    let tx_result = (|| -> AppResult<()> {
        let src_tables: Vec<(String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT name, sql FROM app_rollback_src.sqlite_master \
                 WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND sql IS NOT NULL \
                 ORDER BY rootpage ASC",
            )?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let src_extras: Vec<String> = {
            let mut stmt = conn.prepare(
                "SELECT sql FROM app_rollback_src.sqlite_master \
                 WHERE type IN ('index', 'trigger', 'view') \
                   AND name NOT LIKE 'sqlite_%' \
                   AND sql IS NOT NULL",
            )?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let main_objects: Vec<(String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT type, name FROM main.sqlite_master \
                 WHERE type IN ('view', 'trigger', 'index', 'table') \
                   AND name NOT LIKE 'sqlite_%' \
                   AND (type = 'table' OR sql IS NOT NULL)",
            )?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        conn.execute_batch("BEGIN IMMEDIATE;")?;
        let inner = (|| -> AppResult<()> {
            // 先移除自定义视图、触发器与二级索引，再删除全部用户表（包含升级后新增的表）
            for kind in ["view", "trigger", "index", "table"] {
                for (obj_type, obj_name) in &main_objects {
                    if obj_type == kind {
                        let kw = kind.to_ascii_uppercase();
                        conn.execute_batch(&format!(
                            "DROP {kw} IF EXISTS main.{};",
                            quote_ident(obj_name)
                        ))?;
                    }
                }
            }

            // 按备份库 DDL 原样重建每张表并还原全部数据（保留原始 rowid 排序）
            for (table_name, create_sql) in &src_tables {
                conn.execute_batch(create_sql)?;
                let q_table = quote_ident(table_name);

                let cols: Vec<String> = {
                    let mut stmt = conn.prepare(&format!("PRAGMA main.table_info({q_table});"))?;
                    let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
                    rows.collect::<Result<Vec<_>, _>>()?
                };

                let has_explicit_rowid_alias = cols.iter().any(|c| {
                    matches!(c.to_ascii_lowercase().as_str(), "rowid" | "oid" | "_rowid_")
                });
                let without_rowid = create_sql.to_ascii_uppercase().contains("WITHOUT ROWID");

                let copied_with_rowid =
                    if !cols.is_empty() && !has_explicit_rowid_alias && !without_rowid {
                        let col_list = cols
                            .iter()
                            .map(|c| quote_ident(c))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let sql = format!(
                            "INSERT INTO main.{q_table} (rowid, {col_list}) \
                         SELECT rowid, {col_list} FROM app_rollback_src.{q_table};"
                        );
                        conn.execute_batch(&sql).is_ok()
                    } else {
                        false
                    };

                if !copied_with_rowid {
                    conn.execute_batch(&format!(
                        "INSERT INTO main.{q_table} SELECT * FROM app_rollback_src.{q_table};"
                    ))?;
                }
            }

            // 重建备份库中的自定义索引、触发器与视图
            for extra_sql in &src_extras {
                conn.execute_batch(extra_sql)?;
            }

            Ok(())
        })();

        match inner {
            Ok(()) => {
                conn.execute_batch("COMMIT;")?;
                Ok(())
            }
            Err(err) => {
                let _ = conn.execute_batch("ROLLBACK;");
                Err(err)
            }
        }
    })();

    let detach_res = conn.execute_batch("DETACH DATABASE app_rollback_src;");
    tx_result?;
    detach_res?;
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    Ok(())
}

// ─────────────────────── 4. Engine 8 个自更新 IPC 命令实现 ───────────────────────

impl Engine {
    /// 获取当前运行的管家版本号（单测支持通过 `current_version_override` 模拟任意起始版本）
    pub(crate) fn current_app_version(&self) -> String {
        #[cfg(any(test, feature = "update-sandbox"))]
        if let Some(v) = self
            .app_update_ctl
            .current_version_override
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return v;
        }
        env!("CARGO_PKG_VERSION").to_owned()
    }

    /// 读取 SQLite `meta["app_update"]` 持久化状态
    fn load_app_update_meta(&self) -> AppResult<PersistedAppUpdateMeta> {
        Ok(self.db.get("meta", META_KEY)?.unwrap_or_default())
    }

    /// 保存 SQLite `meta["app_update"]` 持久化状态
    fn save_app_update_meta(&self, meta: &PersistedAppUpdateMeta) -> AppResult<()> {
        self.db.put("meta", META_KEY, meta)
    }

    /// 组装完整的 `AppUpdateStatus` 本地快照（零网络请求）
    pub(crate) fn build_app_update_status(&self, from_cache: bool) -> AppResult<AppUpdateStatus> {
        let current_version = self.current_app_version();
        let meta = self.load_app_update_meta()?;
        let latest = meta.latest.clone();
        let has_update = latest
            .as_ref()
            .is_some_and(|rel| is_newer_version(&rel.version, &current_version));

        let skipped_version = meta
            .skipped_version
            .clone()
            .map(|s| normalize_version(&s))
            .filter(|s| !s.is_empty());
        let is_skipped = match (&latest, &skipped_version) {
            (Some(rel), Some(skip)) => same_version(&rel.version, skip),
            _ => false,
        };

        let pending_pair = self
            .app_update_ctl
            .pending_restart
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let (pending_restart, pending_restart_version, restart_reason) = match pending_pair {
            Some((ver, reason)) => (true, (!ver.trim().is_empty()).then_some(ver), Some(reason)),
            None => (false, None, None),
        };

        let should_prompt = has_update && !is_skipped && !pending_restart;
        let downloading = self.app_update_ctl.downloading.load(Ordering::SeqCst);

        let exe_dir = self.exe_path.parent().unwrap_or(Path::new("."));
        let ready_path = exe_dir.join(READY_EXE_NAME);
        let (downloaded_version, downloaded_path) = if long_path(&ready_path).is_file() {
            match meta
                .downloaded_version
                .as_ref()
                .filter(|v| is_newer_version(v, &current_version))
            {
                Some(ver) => (Some(ver.clone()), Some(txt(&ready_path))),
                None => (None, None),
            }
        } else {
            (None, None)
        };

        let old_exe = old_exe_path(&self.exe_path);
        let backup_dir = self.root.join(BACKUP_DIR_NAME);
        let backup_db = backup_dir.join("manager.db");
        let can_rollback = long_path(&old_exe).is_file() && long_path(&backup_db).is_file();
        let (rollback_version, rollback_backed_up_at) = if can_rollback {
            match read_backup_meta(&backup_dir) {
                Some(bm) => (
                    (!bm.previous_version.trim().is_empty()).then_some(bm.previous_version),
                    (!bm.backed_up_at.trim().is_empty()).then_some(bm.backed_up_at),
                ),
                None => (None, None),
            }
        } else {
            (None, None)
        };

        let exe_dir_writable = probe_dir_writable(exe_dir);
        let game_running = (self.game_running)();
        let bisect_active = self.bisect_in_progress();
        let must_restart_immediately =
            pending_restart && restart_reason.as_deref() == Some("rollback");

        Ok(AppUpdateStatus {
            current_version,
            has_update,
            is_skipped,
            should_prompt,
            skipped_version,
            last_checked_at: meta.last_checked_at,
            from_cache,
            latest,
            downloading,
            downloaded_version,
            downloaded_path,
            pending_restart,
            pending_restart_version,
            restart_reason,
            can_rollback,
            rollback_version,
            rollback_backed_up_at,
            exe_path: txt(&self.exe_path),
            exe_dir_writable,
            game_running,
            bisect_active,
            must_restart_immediately,
            releases_page_url: RELEASES_PAGE_URL.to_owned(),
        })
    }

    /// 1) `get_app_update_status`：纯本地零网络读取管家当前自更新状态
    pub fn get_app_update_status(&self) -> AppResult<AppUpdateStatus> {
        let has_cached_check = self.load_app_update_meta()?.last_checked_at.is_some();
        self.build_app_update_status(has_cached_check)
    }

    /// 2) `check_app_update`：匿名查询 GitHub Releases `/latest`（支持启动自动检查开关、6 小时节流与强制刷新）
    pub fn check_app_update(
        &mut self,
        payload: CheckAppUpdateRequest,
    ) -> AppResult<AppUpdateStatus> {
        let mut meta = self.load_app_update_meta()?;
        if !payload.force {
            // 关闭「启动时自动检查管家更新」开关时，非强制自动检查直接返回本地状态，不联网也不推送事件
            if !self.cfg.public.auto_check_app_update {
                return self.build_app_update_status(meta.last_checked_at.is_some());
            }
            if let Some(last_ts) = meta.last_checked_at.as_deref() {
                if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(last_ts) {
                    let elapsed = chrono::Utc::now()
                        .signed_duration_since(parsed.with_timezone(&chrono::Utc))
                        .num_seconds();
                    if (0..CHECK_THROTTLE_SECS).contains(&elapsed) {
                        return self.build_app_update_status(true);
                    }
                }
            }
        }

        let api_url = self
            .app_update_ctl
            .api_url_override_value()
            .unwrap_or_else(|| DEFAULT_LATEST_API_URL.to_owned());

        self.emit(
            "app_update_progress",
            "",
            0,
            0,
            "正在连接 GitHub 检查管家新版本…",
            Some(json!({ "phase": "checking" })),
        );

        // 严禁携带用户配置的 github_token，复用 Redirects::Api 客户端策略并在释放 Engine 锁期间请求
        let http = reqwest::Client::clone(&self.http);
        #[cfg(feature = "update-sandbox")]
        let http = self
            .app_update_ctl
            .sandbox_client(&api_url, SandboxRequest::Check)?
            .unwrap_or(http);
        let release_json: Value = self.network(async move {
            let resp = http
                .get(&api_url)
                .header(reqwest::header::ACCEPT, "application/vnd.github+json")
                .send_checked()
                .await
                .map_err(|e| {
                    app_update_network_err(format!(
                        "无法连接 GitHub 检查管家更新（{}）。请检查网络或代理设置，也可直接打开下载页查看。",
                        e.message
                    ))
                })?;

            let code = resp.status().as_u16();
            if matches!(code, 403 | 429) {
                return Err(AppError::with_details(
                    "APP_UPDATE_RATE_LIMITED",
                    "GitHub 公开接口访问过于频繁，暂时触发限流。请稍后再试，或点击打开下载页直接查看最新版本。",
                    json!({ "releases_url": RELEASES_PAGE_URL }),
                ));
            }
            if !resp.status().is_success() {
                return Err(app_update_network_err(format!(
                    "检查管家更新失败（GitHub 返回 HTTP {code}），请稍后重试或打开下载页手动查看。"
                )));
            }
            resp.json::<Value>().await.map_err(|_| {
                app_update_network_err(
                    "GitHub 返回的版本信息格式异常，请稍后重试或打开下载页手动查看。",
                )
            })
        })?;

        let latest_info = parse_latest_release(&release_json)?;
        meta.last_checked_at = Some(now());
        meta.latest = Some(latest_info);
        self.save_app_update_meta(&meta)?;

        let status = self.build_app_update_status(false)?;
        if status.should_prompt {
            if let Some(rel) = &status.latest {
                self.emit(
                    "app_update_progress",
                    "",
                    0,
                    0,
                    &format!("发现管家新版本 v{}", rel.version),
                    Some(json!({
                        "phase": "available",
                        "version": rel.version,
                    })),
                );
            }
        }
        Ok(status)
    }

    /// 3) `download_app_update`：流式下载新版单文件 exe，支持实时进度、即时取消与强制 SHA-256 核验
    pub fn download_app_update(
        &mut self,
        payload: DownloadAppUpdateRequest,
    ) -> AppResult<AppUpdateDownloadResult> {
        let mut meta = self.load_app_update_meta()?;
        let latest = meta.latest.clone().ok_or_else(|| {
            AppError::new(
                "APP_UPDATE_NOT_AVAILABLE",
                "尚未获取到可下载的新版本信息，请先点击检查管家更新。",
            )
        })?;

        let current_version = self.current_app_version();
        if !is_newer_version(&latest.version, &current_version) {
            return Err(AppError::new(
                "APP_UPDATE_NOT_AVAILABLE",
                format!("当前管家 v{current_version} 已是最新版本，无需下载更新。"),
            ));
        }

        if let Some(req_ver) = payload
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !same_version(req_ver, &latest.version) {
                return Err(AppError::invalid(format!(
                    "请求下载的版本 v{} 与最新检测到的版本 v{} 不一致，请先重新检查更新。",
                    normalize_version(req_ver),
                    latest.version
                )));
            }
        }

        let expected_sha256 = parse_sha256_digest(&latest.digest).ok_or_else(|| {
            AppError::with_details(
                "APP_UPDATE_DIGEST_MISSING",
                "该版本发布包缺少可执行文件资源或官方 SHA-256 摘要，为确保安全已拒绝自动下载，请打开下载页手动查看。",
                json!({ "releases_url": RELEASES_PAGE_URL }),
            )
        })?;

        let allow_local_http = self.app_update_ctl.api_url_override_value().is_some() || cfg!(test);
        let url_ok = latest.download_url.starts_with("https://")
            || allow_local_http
                && (latest.download_url.starts_with("http://127.0.0.1:")
                    || latest.download_url.starts_with("http://localhost:"));
        if latest.download_url.is_empty() || !url_ok {
            return Err(AppError::with_details(
                "APP_UPDATE_DIGEST_MISSING",
                "该版本发布包缺少有效的安全下载地址，请打开下载页手动查看。",
                json!({ "releases_url": RELEASES_PAGE_URL }),
            ));
        }

        let exe_dir = self.exe_path.parent().ok_or_else(invalid)?.to_path_buf();
        let ready_path = exe_dir.join(READY_EXE_NAME);
        let job_id = format!("app_upd_{}", &id()[..8]);

        // 若磁盘上已存在待替换包且实际 SHA-256 与官方 digest 完全一致，直接复用免重复下载
        if long_path(&ready_path).is_file() {
            if let Ok(existing_sha) = sha256_file(&ready_path) {
                if existing_sha == expected_sha256 {
                    let size_bytes = long_path(&ready_path).metadata()?.len();
                    meta.downloaded_version = Some(latest.version.clone());
                    meta.downloaded_sha256 = Some(expected_sha256.clone());
                    self.save_app_update_meta(&meta)?;
                    self.emit(
                        "app_update_progress",
                        &job_id,
                        size_bytes as usize,
                        size_bytes as usize,
                        &format!("新版管家 v{} 已在本地校验就绪", latest.version),
                        Some(json!({
                            "phase": "verified",
                            "version": latest.version,
                            "downloaded_bytes": size_bytes,
                            "total_bytes": size_bytes,
                            "percent": 100.0,
                        })),
                    );
                    let status = self.build_app_update_status(meta.last_checked_at.is_some())?;
                    return Ok(AppUpdateDownloadResult {
                        version: latest.version.clone(),
                        temp_path: txt(&ready_path),
                        size_bytes,
                        sha256: expected_sha256,
                        reused_existing: true,
                        message: format!(
                            "新版管家 v{} 安装包已通过 SHA-256 校验，随时可替换。",
                            latest.version
                        ),
                        status,
                    });
                }
            }
            let _ = fs::remove_file(long_path(&ready_path));
        }

        let client = self.downloads.clone();
        #[cfg(feature = "update-sandbox")]
        let client = self
            .app_update_ctl
            .sandbox_client(&latest.download_url, SandboxRequest::Download)?
            .unwrap_or(client);

        // 在发起 35MB 网络下载前，直接创建 `.part` 文件完成 exe_dir 真实写权限探测
        let part_path = exe_dir.join(format!("{PART_PREFIX}{}{PART_SUFFIX}", id()));
        let std_part_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(long_path(&part_path))
            .map_err(|e| {
                if is_file_locked_error(&e) {
                    file_locked_err(&exe_dir, &e, None)
                } else {
                    dir_not_writable_err(&exe_dir, &e)
                }
            })?;

        // 持锁期间复位取消状态并清空 Notify 上可能残留的旧许可，再标记进入下载态
        let ctl = self.app_update_ctl.clone();
        ctl.cancelled.store(false, Ordering::SeqCst);
        let _ = futures_util::FutureExt::now_or_never(ctl.cancel_notify.notified());
        ctl.downloading.store(true, Ordering::SeqCst);
        let dl_guard = DownloadingGuard(&ctl);

        let download_url = latest.download_url.clone();
        let target_ver = latest.version.clone();
        let fallback_total = latest.asset_size;

        enum StreamOutcome {
            Completed {
                downloaded_bytes: u64,
                actual_sha256: String,
            },
            Cancelled {
                downloaded_bytes: u64,
                total_bytes: u64,
            },
            RateLimited,
            NetworkFailed(String),
            IoFailed(std::io::Error),
        }

        let outcome = self.network(async {
            let mut out_file = tokio::fs::File::from_std(std_part_file);
            let mut hasher = Sha256::new();
            let mut downloaded_bytes = 0u64;
            let mut total_bytes = fallback_total;

            if ctl.cancelled.load(Ordering::SeqCst) {
                drop(out_file);
                return StreamOutcome::Cancelled {
                    downloaded_bytes,
                    total_bytes,
                };
            }

            let send_res = tokio::select! {
                biased;
                _ = ctl.cancel_notify.notified() => {
                    drop(out_file);
                    return StreamOutcome::Cancelled { downloaded_bytes, total_bytes };
                }
                r = client.get(&download_url).send_checked() => r,
            };

            let mut resp = match send_res {
                Ok(r) => r,
                Err(e) => {
                    drop(out_file);
                    return StreamOutcome::NetworkFailed(format!(
                        "下载新版管家失败，无法连接下载源（{}）。请重试或打开下载页手动下载。",
                        e.message
                    ));
                }
            };

            let code = resp.status().as_u16();
            if matches!(code, 403 | 429) {
                drop(out_file);
                return StreamOutcome::RateLimited;
            }
            if !resp.status().is_success() {
                drop(out_file);
                return StreamOutcome::NetworkFailed(format!(
                    "下载新版管家失败（服务器返回 HTTP {code}），请稍后重试或打开下载页手动下载。"
                ));
            }

            if let Some(len) = resp.content_length().filter(|&n| n > 0) {
                total_bytes = len;
            }

            self.emit(
                "app_update_progress",
                &job_id,
                0,
                total_bytes as usize,
                &format!("正在开始下载新版管家 v{target_ver}…"),
                Some(json!({
                    "phase": "downloading",
                    "version": target_ver,
                    "downloaded_bytes": 0,
                    "total_bytes": total_bytes,
                    "percent": 0.0,
                })),
            );

            let mut last_emit_bytes = 0u64;
            let mut last_emit_at = Instant::now();

            loop {
                if ctl.cancelled.load(Ordering::SeqCst) {
                    drop(out_file);
                    return StreamOutcome::Cancelled {
                        downloaded_bytes,
                        total_bytes,
                    };
                }

                let next_chunk = tokio::select! {
                    biased;
                    _ = ctl.cancel_notify.notified() => {
                        drop(out_file);
                        return StreamOutcome::Cancelled { downloaded_bytes, total_bytes };
                    }
                    c = resp.chunk() => c,
                };

                match next_chunk {
                    Ok(Some(chunk)) => {
                        if let Err(e) = out_file.write_all(&chunk).await {
                            drop(out_file);
                            return StreamOutcome::IoFailed(e);
                        }
                        hasher.update(&chunk);
                        downloaded_bytes += chunk.len() as u64;

                        let should_emit = downloaded_bytes - last_emit_bytes >= 256 * 1024
                            || last_emit_at.elapsed() >= Duration::from_millis(100)
                            || (total_bytes > 0 && downloaded_bytes >= total_bytes);
                        if should_emit {
                            last_emit_bytes = downloaded_bytes;
                            last_emit_at = Instant::now();
                            let percent = if total_bytes > 0 {
                                ((downloaded_bytes as f64 / total_bytes as f64) * 1000.0)
                                    .round()
                                    .clamp(0.0, 1000.0)
                                    / 10.0
                            } else {
                                0.0
                            };
                            let mb_done = downloaded_bytes as f64 / (1024.0 * 1024.0);
                            let msg = if total_bytes > 0 {
                                let mb_total = total_bytes as f64 / (1024.0 * 1024.0);
                                format!(
                                    "正在下载新版管家 v{target_ver}（{mb_done:.1} / {mb_total:.1} MB）…"
                                )
                            } else {
                                format!("正在下载新版管家 v{target_ver}（已下载 {mb_done:.1} MB）…")
                            };
                            self.emit(
                                "app_update_progress",
                                &job_id,
                                downloaded_bytes as usize,
                                total_bytes as usize,
                                &msg,
                                Some(json!({
                                    "phase": "downloading",
                                    "version": target_ver,
                                    "downloaded_bytes": downloaded_bytes,
                                    "total_bytes": total_bytes,
                                    "percent": percent,
                                })),
                            );
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        drop(out_file);
                        return StreamOutcome::NetworkFailed(format!(
                            "下载新版管家中途断流（{}），临时文件已自动清理。请点击重试或打开下载页手动下载。",
                            AppError::from(e).message
                        ));
                    }
                }
            }

            if let Err(e) = out_file.flush().await {
                drop(out_file);
                return StreamOutcome::IoFailed(e);
            }
            if let Err(e) = out_file.sync_all().await {
                drop(out_file);
                return StreamOutcome::IoFailed(e);
            }
            drop(out_file);

            StreamOutcome::Completed {
                downloaded_bytes,
                actual_sha256: sha256_finalize_hex(hasher),
            }
        });

        // 提前复位 downloading 标志，使后续事件回调和 status 快照立即呈现 downloading == false
        drop(dl_guard);

        match outcome {
            StreamOutcome::Cancelled {
                downloaded_bytes,
                total_bytes,
            } => {
                let _ = fs::remove_file(long_path(&part_path));
                self.emit(
                    "app_update_progress",
                    &job_id,
                    downloaded_bytes as usize,
                    total_bytes as usize,
                    "已取消下载新版管家",
                    Some(json!({
                        "phase": "cancelled",
                        "version": latest.version,
                        "downloaded_bytes": downloaded_bytes,
                        "total_bytes": total_bytes,
                    })),
                );
                Err(AppError::new(
                    "APP_UPDATE_CANCELLED",
                    "已取消下载新版管家，临时文件已自动清理。",
                ))
            }
            StreamOutcome::RateLimited => {
                let _ = fs::remove_file(long_path(&part_path));
                self.emit(
                    "app_update_progress",
                    &job_id,
                    0,
                    0,
                    "GitHub 下载触发限流",
                    Some(json!({
                        "phase": "failed",
                        "version": latest.version,
                    })),
                );
                Err(AppError::with_details(
                    "APP_UPDATE_RATE_LIMITED",
                    "GitHub 下载访问过于频繁触发限流，请稍后再试或打开下载页手动下载。",
                    json!({ "releases_url": RELEASES_PAGE_URL }),
                ))
            }
            StreamOutcome::NetworkFailed(msg) => {
                let _ = fs::remove_file(long_path(&part_path));
                self.emit(
                    "app_update_progress",
                    &job_id,
                    0,
                    0,
                    &msg,
                    Some(json!({
                        "phase": "failed",
                        "version": latest.version,
                    })),
                );
                Err(app_update_network_err(msg))
            }
            StreamOutcome::IoFailed(err) => {
                let _ = fs::remove_file(long_path(&part_path));
                self.emit(
                    "app_update_progress",
                    &job_id,
                    0,
                    0,
                    "写入新版安装包失败",
                    Some(json!({
                        "phase": "failed",
                        "version": latest.version,
                    })),
                );
                if is_file_locked_error(&err) {
                    Err(file_locked_err(&exe_dir, &err, None))
                } else if err.kind() == std::io::ErrorKind::PermissionDenied {
                    Err(dir_not_writable_err(&exe_dir, &err))
                } else {
                    Err(AppError::with_details(
                        "IO_ERROR",
                        format!("写入新版管家临时文件失败（{err}），请检查磁盘空间与目录权限。"),
                        json!({
                            "exe_dir": txt(&exe_dir),
                            "releases_url": RELEASES_PAGE_URL,
                        }),
                    ))
                }
            }
            StreamOutcome::Completed {
                downloaded_bytes,
                actual_sha256,
            } => {
                self.emit(
                    "app_update_progress",
                    &job_id,
                    downloaded_bytes as usize,
                    downloaded_bytes as usize,
                    "正在核对安装包 SHA-256 安全校验…",
                    Some(json!({
                        "phase": "verifying",
                        "version": latest.version,
                        "downloaded_bytes": downloaded_bytes,
                        "total_bytes": downloaded_bytes,
                        "percent": 100.0,
                    })),
                );

                if actual_sha256 != expected_sha256 {
                    let _ = fs::remove_file(long_path(&part_path));
                    self.emit(
                        "app_update_progress",
                        &job_id,
                        downloaded_bytes as usize,
                        downloaded_bytes as usize,
                        "安装包 SHA-256 校验未通过，已自动删除临时文件",
                        Some(json!({
                            "phase": "failed",
                            "version": latest.version,
                        })),
                    );
                    return Err(AppError::with_details(
                        "APP_UPDATE_CHECKSUM_MISMATCH",
                        "下载的安装包校验未通过（文件可能不完整或损坏），已自动删掉临时文件。请重新下载，或打开下载页手动下载。",
                        json!({
                            "expected_sha256": expected_sha256,
                            "actual_sha256": actual_sha256,
                            "releases_url": RELEASES_PAGE_URL,
                        }),
                    ));
                }

                if long_path(&ready_path).exists() {
                    let _ = fs::remove_file(long_path(&ready_path));
                }
                if let Err(e) = rename_with_retry(&part_path, &ready_path) {
                    let _ = fs::remove_file(long_path(&part_path));
                    return Err(classify_exe_fs_err(
                        &exe_dir,
                        &e,
                        None,
                        format!(
                            "保存已校验的新版安装包失败（{e}），请稍后重试或打开下载页手动下载。"
                        ),
                    ));
                }

                // 重新读取最新 meta 以保留下载期间用户可能修改的 skipped_version 等字段
                let mut fresh_meta = self.load_app_update_meta()?;
                fresh_meta.downloaded_version = Some(latest.version.clone());
                fresh_meta.downloaded_sha256 = Some(expected_sha256.clone());
                self.save_app_update_meta(&fresh_meta)?;

                self.emit(
                    "app_update_progress",
                    &job_id,
                    downloaded_bytes as usize,
                    downloaded_bytes as usize,
                    &format!("新版管家 v{} 下载并校验通过", latest.version),
                    Some(json!({
                        "phase": "verified",
                        "version": latest.version,
                        "downloaded_bytes": downloaded_bytes,
                        "total_bytes": downloaded_bytes,
                        "percent": 100.0,
                    })),
                );

                let status = self.build_app_update_status(fresh_meta.last_checked_at.is_some())?;
                Ok(AppUpdateDownloadResult {
                    version: latest.version,
                    temp_path: txt(&ready_path),
                    size_bytes: downloaded_bytes,
                    sha256: expected_sha256,
                    reused_existing: false,
                    message: "新版安装包下载完成并通过 SHA-256 安全校验。".to_owned(),
                    status,
                })
            }
        }
    }

    /// 4) `cancel_app_update_download`：非阻塞中断正在进行的下载；若无进行中下载则清理待替换临时包
    pub fn cancel_app_update_download(&mut self) -> AppResult<SimpleOk> {
        if self.app_update_ctl.downloading.load(Ordering::SeqCst) {
            self.app_update_ctl.cancelled.store(true, Ordering::SeqCst);
            self.app_update_ctl.cancel_notify.notify_one();
            return Ok(SimpleOk {
                ok: true,
                message: Some("已发出取消下载指令。".to_owned()),
            });
        }

        if let Some(exe_dir) = self.exe_path.parent() {
            let ready_path = exe_dir.join(READY_EXE_NAME);
            if long_path(&ready_path).is_file() {
                let _ = fs::remove_file(long_path(&ready_path));
            }
            cleanup_app_update_remnants(&self.exe_path, &self.root);
        }

        let mut meta = self.load_app_update_meta()?;
        if meta.downloaded_version.is_some() || meta.downloaded_sha256.is_some() {
            meta.downloaded_version = None;
            meta.downloaded_sha256 = None;
            self.save_app_update_meta(&meta)?;
        }

        Ok(SimpleOk {
            ok: true,
            message: Some("已清理尚未替换的安装包临时文件。".to_owned()),
        })
    }

    /// 5) `apply_app_update`：校验就绪包 -> `VACUUM INTO` WAL 安全备份 -> `.exe` 改名 `.exe.old` 替换
    pub fn apply_app_update(&mut self) -> AppResult<AppUpdateApplyResult> {
        if (self.game_running)() {
            return Err(AppError::new(
                "GAME_RUNNING",
                "检测到星露谷物语或 SMAPI 正在运行，请先退出游戏后再替换管家新版本。",
            ));
        }

        let exe_dir = self.exe_path.parent().ok_or_else(invalid)?.to_path_buf();
        let ready_path = checked(&exe_dir, READY_EXE_NAME)?;
        if !long_path(&ready_path).is_file() {
            return Err(AppError::new(
                "APP_UPDATE_NOT_AVAILABLE",
                "未找到已下载就绪的新版安装包，请先下载新版管家。",
            ));
        }
        if !long_path(&self.exe_path).is_file() {
            return Err(AppError::with_details(
                "IO_ERROR",
                format!(
                    "未找到当前管家程序文件（{}），无法执行原地备份与替换，请打开下载页手动下载覆盖。",
                    txt(&self.exe_path)
                ),
                json!({
                    "exe_dir": txt(&exe_dir),
                    "releases_url": RELEASES_PAGE_URL,
                }),
            ));
        }

        let mut meta = self.load_app_update_meta()?;
        let (target_version, expected_sha256) = if let Some(rel) = &meta.latest {
            let sha = parse_sha256_digest(&rel.digest).ok_or_else(|| {
                AppError::with_details(
                    "APP_UPDATE_DIGEST_MISSING",
                    "目标版本缺少有效的官方 SHA-256 校验摘要，为确保安全已阻止替换。",
                    json!({ "releases_url": RELEASES_PAGE_URL }),
                )
            })?;
            (rel.version.clone(), sha)
        } else if let (Some(ver), Some(sha)) = (
            meta.downloaded_version.clone(),
            meta.downloaded_sha256
                .as_deref()
                .and_then(|h| parse_sha256_digest(&format!("sha256:{h}"))),
        ) {
            (ver, sha)
        } else {
            return Err(AppError::new(
                "APP_UPDATE_NOT_AVAILABLE",
                "缺少目标版本的校验信息，请重新检查并下载更新。",
            ));
        };

        let previous_version = self.current_app_version();
        if !is_newer_version(&target_version, &previous_version) {
            return Err(AppError::new(
                "APP_UPDATE_NOT_AVAILABLE",
                format!(
                    "当前管家 v{previous_version} 已不低于目标版本 v{target_version}，无需替换。"
                ),
            ));
        }

        self.emit(
            "app_update_progress",
            "",
            0,
            1,
            &format!("正在复核安装包并备份数据，准备替换至 v{target_version}…"),
            Some(json!({
                "phase": "applying",
                "version": target_version,
            })),
        );

        // 1) 替换前二次复核磁盘上 `.sdv-app-update-ready.exe` 的 SHA-256，防下载后被损坏或篡改（内置杀软锁退避重试）
        let actual_sha256 = sha256_file_with_retry(&ready_path, &exe_dir)?;
        if actual_sha256 != expected_sha256 {
            let _ = fs::remove_file(long_path(&ready_path));
            meta.downloaded_version = None;
            meta.downloaded_sha256 = None;
            let _ = self.save_app_update_meta(&meta);
            self.emit(
                "app_update_progress",
                "",
                0,
                1,
                "待替换安装包二次 SHA-256 校验未通过，已自动清理",
                Some(json!({
                    "phase": "failed",
                    "version": target_version,
                })),
            );
            return Err(AppError::with_details(
                "APP_UPDATE_CHECKSUM_MISMATCH",
                "待替换的新版安装包校验未通过（可能已被修改或损坏），已自动删掉临时文件，请重新下载。",
                json!({
                    "expected_sha256": expected_sha256,
                    "actual_sha256": actual_sha256,
                    "releases_url": RELEASES_PAGE_URL,
                }),
            ));
        }

        // 2) 在 data/.app_update_backup_tmp/ 中用 VACUUM INTO 生成完整合并 WAL 帧后的 manager.db 快照
        let tmp_backup_dir = checked(&self.root, BACKUP_TMP_DIR_NAME)?;
        let prev_backup_dir = checked(&self.root, BACKUP_PREV_DIR_NAME)?;
        let backup_dir = checked(&self.root, BACKUP_DIR_NAME)?;
        if long_path(&prev_backup_dir).try_exists()? {
            return Err(AppError::new("IO_ERROR", "上次更新的备份尚未处理，请先保留并核对 data 下的 .app_update_backup_prev 和 app_update_backup 文件夹。"));
        }

        if long_path(&tmp_backup_dir).exists() {
            fs::remove_dir_all(long_path(&tmp_backup_dir))?;
        }
        fs::create_dir_all(long_path(&tmp_backup_dir))?;

        let vacuum_target = tmp_backup_dir.join("manager.db");
        if let Err(e) = self.db.0.execute("VACUUM INTO ?1;", [txt(&vacuum_target)]) {
            let _ = fs::remove_dir_all(long_path(&tmp_backup_dir));
            return Err(AppError::db(e));
        }

        let settings_src = checked(&self.root, "settings.json")?;
        if long_path(&settings_src).try_exists()? {
            if let Err(e) = fs::copy(
                long_path(&settings_src),
                long_path(&tmp_backup_dir.join("settings.json")),
            ) {
                let _ = fs::remove_dir_all(long_path(&tmp_backup_dir));
                return Err(e.into());
            }
        }

        let backup_meta = AppUpdateBackupMeta {
            previous_version: previous_version.clone(),
            target_version: target_version.clone(),
            backed_up_at: now(),
            hashes: Some(BackupHashes::capture(&self.exe_path, &tmp_backup_dir)?),
        };
        if let Err(e) = write_json(&tmp_backup_dir.join(BACKUP_META_FILE), &backup_meta) {
            let _ = fs::remove_dir_all(long_path(&tmp_backup_dir));
            return Err(e);
        }

        let had_prev_backup = long_path(&backup_dir).exists();
        if had_prev_backup {
            fs::rename(long_path(&backup_dir), long_path(&prev_backup_dir))?;
        }
        if let Err(e) = fs::rename(long_path(&tmp_backup_dir), long_path(&backup_dir)) {
            let _ = fs::remove_dir_all(long_path(&tmp_backup_dir));
            if had_prev_backup {
                let _ = fs::rename(long_path(&prev_backup_dir), long_path(&backup_dir));
            }
            return Err(e.into());
        }

        let restore_prev_backup = || {
            let _ = fs::remove_dir_all(long_path(&backup_dir));
            if had_prev_backup {
                let _ = fs::rename(long_path(&prev_backup_dir), long_path(&backup_dir));
            }
        };

        // 3) 原地改名替换：先暂存旧 `.exe.old` 到 `.exe.old.prev`（绝不提前删除），再执行带退避重试的两次 rename
        let old_exe = old_exe_path(&self.exe_path);
        let old_exe_prev = old_exe_prev_path(&self.exe_path);
        if long_path(&old_exe_prev).exists() {
            if let Err(e) = fs::remove_file(long_path(&old_exe_prev)) {
                restore_prev_backup();
                return Err(classify_exe_fs_err(
                    &exe_dir,
                    &e,
                    Some("尚未改动当前管家程序"),
                    format!(
                        "无法清理上次遗留的旧备份暂存文件 {}（{e}），尚未改动当前管家程序。",
                        txt(&old_exe_prev)
                    ),
                ));
            }
        }

        let had_prev_old_exe = long_path(&old_exe).exists();
        if had_prev_old_exe {
            if let Err(e) = rename_with_retry(&old_exe, &old_exe_prev) {
                restore_prev_backup();
                return Err(classify_exe_fs_err(
                    &exe_dir,
                    &e,
                    Some("尚未改动当前管家程序"),
                    format!(
                        "无法暂存旧版备份程序 {}（{e}）。可能有上一版管家进程仍在后台驻留，请关闭后重试，或打开下载页手动更新。",
                        txt(&old_exe)
                    ),
                ));
            }
        }

        if let Err(e) = rename_with_retry(&self.exe_path, &old_exe) {
            if had_prev_old_exe {
                let _ = rename_with_retry(&old_exe_prev, &old_exe);
            }
            restore_prev_backup();
            return Err(classify_exe_fs_err(
                &exe_dir,
                &e,
                Some("未做任何改动"),
                format!("将当前管家程序改名为备份文件失败（{e}），未做任何改动。"),
            ));
        }

        #[cfg(test)]
        if let Some(hook) = self
            .app_update_ctl
            .test_hook_before_ready_swap
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            hook(&self.exe_path, &old_exe);
        }

        if let Err(swap_err) = rename_with_retry(&ready_path, &self.exe_path) {
            // 自愈：检查将 `.old` 改回主 `.exe` 的返回值；绝不吞错误，失败时如实回报并给出需手动改回的完整文件名
            match rename_with_retry(&old_exe, &self.exe_path) {
                Ok(()) => {
                    if had_prev_old_exe {
                        let _ = rename_with_retry(&old_exe_prev, &old_exe);
                    }
                    restore_prev_backup();
                    self.emit(
                        "app_update_progress",
                        "",
                        0,
                        1,
                        "移入新版管家失败，已自动恢复原程序",
                        Some(json!({
                            "phase": "failed",
                            "version": target_version,
                        })),
                    );
                    return Err(classify_exe_fs_err(
                        &exe_dir,
                        &swap_err,
                        Some("已自动恢复原有程序文件"),
                        format!("移入新版管家程序失败（{swap_err}），已自动恢复原有程序文件。"),
                    ));
                }
                Err(heal_err) => {
                    // 自愈也失败时严禁用 `.old.prev` 覆盖正保存着当前主程序的 `.old`
                    restore_prev_backup();
                    self.emit(
                        "app_update_progress",
                        "",
                        0,
                        1,
                        "替换新版失败且自动恢复程序文件也失败，需要手动改名恢复",
                        Some(json!({
                            "phase": "failed",
                            "version": target_version,
                        })),
                    );
                    return Err(swap_broken_err(
                        &old_exe,
                        &self.exe_path,
                        &exe_dir,
                        "移入新版管家程序",
                        &swap_err,
                        &heal_err,
                        None,
                    ));
                }
            }
        }

        if had_prev_old_exe {
            let _ = fs::remove_file(long_path(&old_exe_prev));
        }
        if had_prev_backup {
            let _ = fs::remove_dir_all(long_path(&prev_backup_dir));
        }

        // 4) 清理已消费的下载标记并置 pending_restart = (target_version, "upgrade")
        meta.downloaded_version = None;
        meta.downloaded_sha256 = None;
        let _ = self.save_app_update_meta(&meta);

        *self
            .app_update_ctl
            .pending_restart
            .lock()
            .unwrap_or_else(|e| e.into_inner()) =
            Some((target_version.clone(), "upgrade".to_owned()));

        self.emit(
            "app_update_progress",
            "",
            1,
            1,
            &format!("新版 v{target_version} 已替换就绪，重启管家完成更新"),
            Some(json!({
                "phase": "applied",
                "version": target_version,
            })),
        );

        let status = self.build_app_update_status(meta.last_checked_at.is_some())?;
        Ok(AppUpdateApplyResult {
            previous_version,
            target_version: target_version.clone(),
            exe_path: txt(&self.exe_path),
            old_exe_path: txt(&old_exe),
            backup_dir: txt(&backup_dir),
            message: format!(
                "新版 v{target_version} 已替换就绪（上一版程序与数据已自动备份），重启管家完成更新。"
            ),
            status,
        })
    }

    /// 6) `rollback_app_update`：将 `.exe.old`、`manager.db` 与 `settings.json` 一并原子还原至升级前状态
    pub fn rollback_app_update(&mut self) -> AppResult<AppUpdateRollbackResult> {
        save_guard::cancel_background_warm()?;
        if (self.game_running)() {
            return Err(AppError::new(
                "GAME_RUNNING",
                "检测到星露谷物语或 SMAPI 正在运行，请先退出游戏后再回退管家版本。",
            ));
        }

        // M4/S7：闪退排查进行中禁止回退，避免数据库整体回滚破坏正在进行的排查会话与模组快照
        if self.bisect_in_progress() {
            return Err(AppError::new(
                "APP_UPDATE_ROLLBACK_BISECT_ACTIVE",
                "当前正在进行闪退排查，无法回退管家版本。请先在「问题修复」页完成或取消本次闪退排查后再试。",
            ));
        }

        let old_exe = old_exe_path(&self.exe_path);
        let rolled_back_exe = rolled_back_exe_path(&self.exe_path);
        let backup_dir = checked(&self.root, BACKUP_DIR_NAME)?;
        let backup_db_path = checked(&backup_dir, "manager.db")?;
        checked(&backup_dir, BACKUP_META_FILE)?;
        checked(&backup_dir, "settings.json")?;

        // 1) 校验 `.exe.old` 与 `data/app_update_backup/manager.db` 均存在并通过 `PRAGMA integrity_check`
        if !long_path(&old_exe)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && !link(&m) && m.len() > 0)
            || !long_path(&backup_db_path).is_file()
        {
            return Err(AppError::new(
                "APP_UPDATE_BACKUP_MISSING",
                "未找到升级前的程序备份（.exe.old）或数据库备份，为保护你的数据不执行回退。",
            ));
        }
        if !long_path(&self.exe_path).is_file() {
            return Err(AppError::new(
                "APP_UPDATE_BACKUP_MISSING",
                "未找到当前管家程序文件，无法安全执行版本换回。",
            ));
        }

        let meta = read_backup_meta(&backup_dir)
            .filter(|m| !m.previous_version.is_empty() && !m.target_version.is_empty())
            .ok_or_else(|| {
                AppError::new(
                    "APP_UPDATE_BACKUP_MISSING",
                    "升级备份的版本记录缺失或损坏，已停止回退。",
                )
            })?;
        if let Some(expected) = &meta.hashes {
            if !BackupHashes::capture(&old_exe, &backup_dir).is_ok_and(|actual| &actual == expected)
            {
                return Err(AppError::new(
                    "APP_UPDATE_BACKUP_MISSING",
                    "旧版程序、数据库或设置与升级前备份不匹配，已停止回退。",
                ));
            }
        }
        {
            let check_conn = rusqlite::Connection::open_with_flags(
                &backup_db_path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .map_err(|e| {
                AppError::new(
                    "APP_UPDATE_BACKUP_MISSING",
                    format!("升级前数据库备份无法读取（{e}），为保护当前数据已中止回退。"),
                )
            })?;
            // 空库也能通过 integrity_check，必须确认关键表可读，再允许替换当前数据库。
            for table in ["meta", "jobs", "profiles", "save_backups", "undo"] {
                check_conn
                    .prepare(&format!("SELECT id, body FROM {table} LIMIT 0"))
                    .map_err(|_| {
                        AppError::new(
                            "APP_UPDATE_BACKUP_MISSING",
                            "数据库备份缺少管家数据表，已停止回退，当前数据未改动。",
                        )
                    })?;
            }
            let verdict: String = check_conn
                .query_row("PRAGMA integrity_check;", [], |r| r.get(0))
                .map_err(|e| {
                    AppError::new(
                        "APP_UPDATE_BACKUP_MISSING",
                        format!("升级前数据库备份校验出错（{e}），为保护当前数据已中止回退。"),
                    )
                })?;
            if !verdict.eq_ignore_ascii_case("ok") {
                return Err(AppError::new(
                    "APP_UPDATE_BACKUP_MISSING",
                    format!("升级前数据库备份已损坏（{verdict}），为保护当前数据已中止回退。"),
                ));
            }
        }

        // 1.5) M4：在触碰任何文件之前，先严格校验备份中的 settings.json 能否正常解析
        let backup_settings = backup_dir.join("settings.json");
        let validated_backup_settings: Option<Vec<u8>> = if long_path(&backup_settings).is_file() {
            let raw_bytes = fs::read(long_path(&backup_settings)).map_err(|e| {
                AppError::new(
                    "APP_UPDATE_BACKUP_MISSING",
                    format!(
                        "升级前的 settings.json 备份无法读取（{e}），为保护当前数据已中止回退。"
                    ),
                )
            })?;
            if let Err(e) = config::Config::parse_bytes(&raw_bytes) {
                return Err(AppError::new(
                    "APP_UPDATE_BACKUP_MISSING",
                    format!("升级前的 settings.json 备份已损坏或格式无效（{e}），为保护当前数据已中止回退。"),
                ));
            }
            Some(raw_bytes)
        } else {
            None
        };

        let restored_version = Some(meta.previous_version);

        // 1.8) M4：回退开始前为当前运行中的 manager.db 与 settings.json 留一份临时保护副本，
        //      确保后续任意一步失败都能把 exe、数据库与 settings.json 一并完整恢复，绝不留下新旧混搭状态。
        // 直接使用唯一救援目录，故障时无需再依赖一次可能失败的改名。
        let guard_dir = self.root.join(format!("{ROLLBACK_RESCUE_PREFIX}{}", id()));
        fs::create_dir(long_path(&guard_dir))?;
        let guard_db_path = guard_dir.join("manager.db");
        if let Err(e) = self.db.0.execute("VACUUM INTO ?1;", [txt(&guard_db_path)]) {
            let _ = fs::remove_dir_all(long_path(&guard_dir));
            return Err(AppError::db(e));
        }
        let live_settings = self.root.join("settings.json");
        let live_settings_backup: Option<Vec<u8>> = if long_path(&live_settings).is_file() {
            let bytes = match fs::read(long_path(&live_settings)) {
                Ok(b) => b,
                Err(e) => {
                    let _ = fs::remove_dir_all(long_path(&guard_dir));
                    return Err(e.into());
                }
            };
            if let Err(e) = fs::write(long_path(&guard_dir.join("settings.json")), &bytes) {
                let _ = fs::remove_dir_all(long_path(&guard_dir));
                return Err(e.into());
            }
            Some(bytes)
        } else {
            None
        };

        // 2) 将当前 exe 移至 `.exe.rolled-back`，再将 `.exe.old` 换回 `.exe`（两步均带退避重试）
        let exe_dir = self.exe_path.parent().ok_or_else(invalid)?.to_path_buf();
        if long_path(&rolled_back_exe).exists() {
            if let Err(e) = fs::remove_file(long_path(&rolled_back_exe)) {
                let _ = fs::remove_dir_all(long_path(&guard_dir));
                return Err(classify_exe_fs_err(
                    &exe_dir,
                    &e,
                    Some("尚未改动当前管家程序与数据"),
                    format!(
                        "无法清理上次遗留的回退临时文件 {}（{e}），请先重启管家后再试。",
                        txt(&rolled_back_exe)
                    ),
                ));
            }
        }

        if let Err(e) = rename_with_retry(&self.exe_path, &rolled_back_exe) {
            let _ = fs::remove_dir_all(long_path(&guard_dir));
            return Err(classify_exe_fs_err(
                &exe_dir,
                &e,
                Some("尚未改动当前管家程序与数据"),
                format!("将当前管家程序移至临时回退名失败（{e}），未做任何改动。"),
            ));
        }

        if let Err(swap_err) = rename_with_retry(&old_exe, &self.exe_path) {
            let heal_res = rename_with_retry(&rolled_back_exe, &self.exe_path);
            let _ = fs::remove_dir_all(long_path(&guard_dir));
            return match heal_res {
                Ok(()) => Err(classify_exe_fs_err(
                    &exe_dir,
                    &swap_err,
                    Some("已自动恢复当前程序文件"),
                    format!("换回上一版管家程序失败（{swap_err}），已自动恢复当前程序文件。"),
                )),
                Err(heal_err) => Err(swap_broken_err(
                    &rolled_back_exe,
                    &self.exe_path,
                    &exe_dir,
                    "换回上一版管家程序",
                    &swap_err,
                    &heal_err,
                    None,
                )),
            };
        }

        // 统一失败恢复逻辑：将数据库、settings.json 与 exe 整体恢复到回退前；绝不吞掉任何 rename 或恢复错误
        let recover_rollback_failure = |engine: &mut Self,
                                        orig_err: AppError,
                                        restore_db: bool,
                                        restore_settings: bool|
         -> AppError {
            let mut data_restore_errors: Vec<String> = Vec::new();
            if restore_db {
                if let Err(db_err) = restore_db_from_backup(&engine.db.0, &guard_db_path) {
                    data_restore_errors.push(format!("数据库恢复失败：{}", db_err.message));
                }
            }
            if restore_settings {
                let s_res: AppResult<()> = match &live_settings_backup {
                    Some(orig_bytes) => visual::atomic(&live_settings, orig_bytes).and_then(|()| {
                        let parsed = config::Config::parse_bytes(orig_bytes).map_err(|e| {
                            AppError::new(
                                "IO_ERROR",
                                format!("恢复后的 settings.json 校验失败：{e}"),
                            )
                        })?;
                        engine.cfg = parsed;
                        Ok(())
                    }),
                    None => {
                        if long_path(&live_settings).exists() {
                            fs::remove_file(long_path(&live_settings)).map_err(Into::into)
                        } else {
                            Ok(())
                        }
                    }
                };
                if let Err(s_err) = s_res {
                    data_restore_errors.push(format!("settings.json 恢复失败：{}", s_err.message));
                }
            }

            #[cfg(test)]
            if let Some(hook) = engine
                .app_update_ctl
                .test_hook_before_rollback_exe_revert
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
            {
                hook(&engine.exe_path, &rolled_back_exe);
            }

            let revert_step1 = rename_with_retry(&engine.exe_path, &old_exe);
            if let Err(heal_err) =
                revert_step1.and_then(|()| rename_with_retry(&rolled_back_exe, &engine.exe_path))
            {
                let extra = if data_restore_errors.is_empty() {
                    None
                } else {
                    Some(format!(
                        "且数据恢复也出现异常（{}；保护副本保留在 {}）",
                        data_restore_errors.join("；"),
                        txt(&guard_dir)
                    ))
                };
                let mut err = swap_broken_err(
                    &rolled_back_exe,
                    &engine.exe_path,
                    &exe_dir,
                    "回退管家数据与配置",
                    &orig_err.message,
                    &heal_err,
                    extra.as_deref(),
                );
                if data_restore_errors.is_empty() {
                    let _ = fs::remove_dir_all(long_path(&guard_dir));
                } else if let Some(details) = &mut err.details {
                    details["guard_dir"] = json!(txt(&guard_dir));
                }
                return err;
            }

            if !data_restore_errors.is_empty() {
                return AppError::with_details(
                    "IO_ERROR",
                    format!(
                        "回退失败（{}），程序文件已换回但部分数据恢复未完成（{}）。回退前保护副本已保留在 {}，请勿删除并检查后重试。",
                        orig_err.message,
                        data_restore_errors.join("；"),
                        txt(&guard_dir)
                    ),
                    json!({
                        "guard_dir": txt(&guard_dir),
                        "exe_dir": txt(&exe_dir),
                        "releases_url": RELEASES_PAGE_URL,
                    }),
                );
            }

            let _ = fs::remove_dir_all(long_path(&guard_dir));
            orig_err
        };

        // 3) 单事务 ATTACH DATABASE 将 main 库全部表与行还原到升级前快照，失败则将 exe 一并换回
        if let Err(e) = restore_db_from_backup(&self.db.0, &backup_db_path) {
            return Err(recover_rollback_failure(self, e, false, false));
        }

        // 4) 原子写回备份中的 settings.json（若存在）并严格重新解析校验；失败则连同数据库与 exe 一并恢复
        let restored_settings = if let Some(raw_bytes) = validated_backup_settings {
            #[cfg(test)]
            {
                let hook_res = self
                    .app_update_ctl
                    .test_hook_before_rollback_settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                    .map(|h| h(&live_settings, &guard_dir));
                if let Some(Err(e)) = hook_res {
                    return Err(recover_rollback_failure(self, e, true, false));
                }
            }

            if let Err(e) = visual::atomic(&live_settings, &raw_bytes) {
                return Err(recover_rollback_failure(self, e, true, false));
            }

            let disk_bytes = match fs::read(long_path(&live_settings)) {
                Ok(b) => b,
                Err(e) => return Err(recover_rollback_failure(self, e.into(), true, true)),
            };
            let reloaded_cfg = match config::Config::parse_bytes(&disk_bytes) {
                Ok(cfg) => cfg,
                Err(e) => {
                    return Err(recover_rollback_failure(
                        self,
                        AppError::new(
                            "IO_ERROR",
                            format!(
                                "写入后的 settings.json 校验失败（{e}），已还原数据库与原程序。"
                            ),
                        ),
                        true,
                        true,
                    ));
                }
            };
            self.cfg = reloaded_cfg;
            true
        } else {
            false
        };

        self.invalidate_library();

        // 全部还原落稳后：清理临时保护副本、尽力删除 `.exe.rolled-back`（Windows 当前进程锁定时忽略）并移除已消费的备份目录
        let _ = fs::remove_dir_all(long_path(&guard_dir));
        let _ = fs::remove_file(long_path(&rolled_back_exe));
        let _ = fs::remove_dir_all(long_path(&backup_dir));

        *self
            .app_update_ctl
            .pending_restart
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some((
            restored_version.clone().unwrap_or_default(),
            "rollback".to_owned(),
        ));

        let has_cached_check = self
            .load_app_update_meta()
            .ok()
            .and_then(|m| m.last_checked_at)
            .is_some();
        let status = self.build_app_update_status(has_cached_check)?;
        let ver_text = restored_version
            .as_deref()
            .map(|v| format!(" v{v}"))
            .unwrap_or_default();

        Ok(AppUpdateRollbackResult {
            restored_version,
            exe_path: txt(&self.exe_path),
            restored_db: true,
            restored_settings,
            must_restart_immediately: true,
            message: format!(
                "已换回上一版管家{ver_text}，数据库与设置均已恢复到升级前备份。由于数据库结构已回到旧版，必须立即重启管家生效。"
            ),
            status,
        })
    }

    /// 7) `skip_app_update_version`：记录或清除玩家选择跳过的更新版本号
    pub fn skip_app_update_version(
        &mut self,
        payload: SkipAppUpdateRequest,
    ) -> AppResult<AppUpdateStatus> {
        let mut meta = self.load_app_update_meta()?;
        meta.skipped_version = payload
            .version
            .as_deref()
            .map(normalize_version)
            .filter(|s| !s.is_empty());
        self.save_app_update_meta(&meta)?;
        self.build_app_update_status(meta.last_checked_at.is_some())
    }

    /// 8) `restart_app`：截断刷盘 SQLite WAL，在主线程释放单实例互斥锁并同步拉起新进程；拉起失败时不退出当前管家
    pub fn restart_app(&mut self) -> AppResult<SimpleOk> {
        let _ = self.db.0.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        if !long_path(&self.exe_path).is_file() {
            return Err(AppError::with_details(
                "APP_UPDATE_RESTART_FAILED",
                format!(
                    "未找到可启动的管家程序文件（{}），程序可能被杀毒软件隔离。当前管家保持运行，请检查杀软隔离区或打开下载页手动下载。",
                    txt(&self.exe_path)
                ),
                json!({
                    "exe_path": txt(&self.exe_path),
                    "releases_url": RELEASES_PAGE_URL,
                }),
            ));
        }

        if let Some(handle) = self.app.clone() {
            // M4/S6：单实例互斥锁和隐藏 IPC 窗口是在主线程创建的，必须在主线程同步调用 destroy，
            //       确保锁与窗口在拉起新进程（包括不识别 --wait-pid 的 v1.5.0）之前已彻底释放。
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let destroy_handle = handle.clone();
            // 若主线程在超时后才处理排队的任务，保持原实例锁。
            let deadline = Instant::now() + Duration::from_secs(5);
            handle
                .run_on_main_thread(move || {
                    if Instant::now() < deadline {
                        tauri_plugin_single_instance::destroy(&destroy_handle);
                        let _ = tx.send(());
                    }
                })
                .map_err(|_| restart_lock_error())?;
            restart_after_unlock(rx, deadline, || {
                spawn_restarted_process(&self.exe_path, std::process::id())
            })?;

            // 仅在新进程成功拉起后，短暂延迟让本次 IPC 响应顺利返回前端，随后退出旧进程
            let exit_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(80)).await;
                exit_handle.exit(0);
            });
        }

        Ok(SimpleOk {
            ok: true,
            message: Some("正在重启管家…".to_owned()),
        })
    }
}

// ─────────────────────── 5. 单元测试（覆盖 S 节全部核心链路与异常防护） ───────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::{
            atomic::{AtomicUsize, Ordering},
            mpsc,
        },
        thread,
    };

    /// 创建带模拟当前版本号与初始便携版 `SDV-Mod-Manager.exe` 文件的独立沙盒
    fn app_update_sandbox(current_ver: &str) -> AppResult<(tempfile::TempDir, Engine)> {
        let (tmp, e) = crate::tests::sandbox()?;
        *e.app_update_ctl.current_version_override.lock().unwrap() = Some(current_ver.to_owned());
        if let Some(parent) = e.exe_path.parent() {
            fs::create_dir_all(long_path(parent))?;
        }
        fs::write(
            long_path(&e.exe_path),
            format!("SDV-MOD-MANAGER-PORTABLE-EXE-{current_ver}").as_bytes(),
        )?;
        Ok((tmp, e))
    }

    /// 构造 GitHub `/releases/latest` 模拟 JSON 响应体
    fn release_json(
        tag: &str,
        body: &str,
        download_url: &str,
        size: usize,
        digest: Option<&str>,
    ) -> String {
        let asset = match digest {
            Some(d) => json!({
                "name": "SDV-Mod-Manager.exe",
                "size": size,
                "browser_download_url": download_url,
                "digest": d,
            }),
            None => json!({
                "name": "SDV-Mod-Manager.exe",
                "size": size,
                "browser_download_url": download_url,
                "digest": Value::Null,
            }),
        };
        json!({
            "tag_name": tag,
            "name": format!("星露谷模组管家 {tag}"),
            "published_at": "2026-12-17T02:30:00Z",
            "body": body,
            "html_url": format!("https://github.com/Tisu769871669/sdv-mod-manager/releases/tag/{tag}"),
            "assets": [asset],
        })
        .to_string()
    }

    /// 启动按队列顺序返回 HTTP 响应的本地回环桩服务，并校验绝不附带 `Authorization` 头
    fn spawn_mock_http_sequence(
        responses: Vec<(&'static str, &'static str, Vec<u8>)>,
    ) -> AppResult<(String, Arc<AtomicUsize>, thread::JoinHandle<AppResult<()>>)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let base_url = format!("http://{}", listener.local_addr()?);
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = hits.clone();
        let handle = thread::spawn(move || -> AppResult<()> {
            for (status, content_type, body) in responses {
                let (mut socket, _) = listener.accept()?;
                socket.set_read_timeout(Some(Duration::from_secs(5)))?;
                let mut reader = BufReader::new(&socket);
                let mut saw_auth = false;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line)? == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some((k, _)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("authorization") {
                            saw_auth = true;
                        }
                    }
                }
                assert!(
                    !saw_auth,
                    "自更新公开接口严禁携带 Authorization / github_token"
                );
                hits_clone.fetch_add(1, Ordering::SeqCst);
                write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                )?;
                socket.write_all(&body)?;
                socket.flush()?;
            }
            Ok(())
        });
        Ok((base_url, hits, handle))
    }

    #[cfg(feature = "update-sandbox")]
    #[tokio::test]
    async fn update_sandbox_download_uses_local_client_only_with_override() -> AppResult<()> {
        let ctl = AppUpdateController::default();
        let (base, hits, server) = spawn_mock_http_sequence(vec![(
            "200 OK",
            "application/octet-stream",
            b"sandbox exe".to_vec(),
        )])?;
        let url = format!("{base}/SDV-Mod-Manager.exe");
        assert!(ctl
            .sandbox_client(&url, SandboxRequest::Download)?
            .is_none());
        *ctl.api_url_override.lock().unwrap() = Some(format!("{base}/latest"));
        for remote in [
            "https://github.com/release.exe",
            "http://example.com:80/file",
        ] {
            assert!(ctl
                .sandbox_client(remote, SandboxRequest::Download)?
                .is_none());
        }
        assert!(ctl
            .sandbox_client(
                "http://localhost:80@example.com/file",
                SandboxRequest::Download
            )
            .is_err());
        let client = ctl
            .sandbox_client(&url, SandboxRequest::Download)?
            .expect("本地下载必须使用沙盒客户端");
        let bytes = client
            .get(url)
            .send_checked()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        assert_eq!(&bytes[..], b"sandbox exe");
        server.join().unwrap()?;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        Ok(())
    }

    #[test]
    fn health_reports_current_app_version() -> AppResult<()> {
        let (_tmp, engine) = app_update_sandbox("1.5.99")?;
        assert_eq!(engine.get_health()?.version, "1.5.99");
        Ok(())
    }

    #[test]
    fn sha256_streaming_matches_fips_vectors_and_npc_look() -> AppResult<()> {
        // 1) NIST FIPS 180-4 标准向量（含空串、单块、56 字节跨双块填充边界），走 sha2::Sha256 流式与文件校验路径
        let vectors = [
            (
                &b""[..],
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                &b"abc"[..],
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                &b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"[..],
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ];
        let tmp = tempfile::tempdir()?;
        for (idx, (input, expected)) in vectors.iter().enumerate() {
            let mut h = Sha256::new();
            h.update(input);
            assert_eq!(sha256_finalize_hex(h), *expected);

            let vec_path = tmp.path().join(format!("nist_{idx}.bin"));
            fs::write(&vec_path, input)?;
            assert_eq!(sha256_file(&vec_path)?, *expected);
            assert_eq!(crate::npc_look::sha256_hex(input), *expected);
        }

        // 2) 不同块切分粒度（1B / 7B / 63B / 64B / 4096B）与 >64KB 磁盘文件流式摘要交叉验证
        let large: Vec<u8> = (0..180_333u32)
            .map(|i| ((i.wrapping_mul(31) ^ (i >> 3)) & 0xff) as u8)
            .collect();
        let expected_large = crate::npc_look::sha256_hex(&large);

        for step in [1usize, 7, 55, 63, 64, 65, 1023, 4096, 65536] {
            let mut h = Sha256::new();
            for chunk in large.chunks(step) {
                h.update(chunk);
            }
            assert_eq!(sha256_finalize_hex(h), expected_large, "step={step}");
        }

        let p = tmp.path().join("sample.bin");
        fs::write(&p, &large)?;
        assert_eq!(sha256_file(&p)?, expected_large);

        // 3) 内置 SdvModManager.NpcLook.dll 真实文件哈希比对（sha2 流式与文件路径对齐 npc_look::sha256_hex）
        let dll_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources/npc-look/SdvModManager.NpcLook.dll");
        let dll_bytes = fs::read(&dll_path)?;
        assert!(!dll_bytes.is_empty(), "内置 NpcLook DLL 不应为空");
        let expected_dll_sha = crate::npc_look::sha256_hex(&dll_bytes);
        assert_eq!(sha256_file(&dll_path)?, expected_dll_sha);
        let mut dll_stream = Sha256::new();
        for chunk in dll_bytes.chunks(8192) {
            dll_stream.update(chunk);
        }
        assert_eq!(sha256_finalize_hex(dll_stream), expected_dll_sha);
        Ok(())
    }

    #[test]
    fn semver_comparison_covers_prefixes_prereleases_and_build_metadata() {
        for malformed in ["vv9.0.0", "v9.0.0oops", "v2.3", "v2.03.0", "v2.0.0.1"] {
            assert!(!is_newer_version(malformed, "1.6.0"));
            assert!(parse_latest_release(&json!({"tag_name": malformed})).is_err());
        }
        let unrelated = parse_latest_release(&json!({
            "tag_name":"v1.6.1","assets":[{"name":"Diagnostics.exe","size":42}]
        }))
        .unwrap();
        assert!(unrelated.asset_name.is_empty());
        assert!(is_newer_version("1.6.0-rc.10", "1.6.0-rc.2"));
        assert!(is_newer_version("1.6.0", "1.5.0"));
        assert!(is_newer_version("v1.6.0", "1.5.0"));
        assert!(is_newer_version("V1.6.0", "v1.5.9"));
        assert!(!is_newer_version("1.5.0", "1.5.0"));
        assert!(!is_newer_version("v1.5.0", "1.5.0"));
        assert!(!is_newer_version("1.4.9", "1.5.0"));

        // 预发布版本低于同号正式版，但高于更低主/次版本
        assert!(is_newer_version("1.6.0", "1.6.0-rc.1"));
        assert!(is_newer_version("1.6.0-rc.2", "1.6.0-rc.1"));
        assert!(is_newer_version("1.6.0-rc.1", "1.6.0-beta.2"));
        assert!(is_newer_version("1.6.0-beta.1", "1.5.0"));
        assert!(!is_newer_version("1.5.0-rc.1", "1.5.0"));

        // +build 元数据不影响版本先后
        assert!(same_version("1.6.0+20261217", "v1.6.0+20260101"));
        assert!(!is_newer_version("1.6.0+20261217", "1.6.0"));

        // 运行 exe 路径后缀剥离还原
        let tmp = std::env::temp_dir();
        assert_eq!(
            normalize_runtime_exe_path(&tmp.join("SDV-Mod-Manager.exe.old"))
                .file_name()
                .and_then(|s| s.to_str()),
            Some("SDV-Mod-Manager.exe")
        );
        assert_eq!(
            normalize_runtime_exe_path(&tmp.join("SDV-Mod-Manager.exe.rolled-back"))
                .file_name()
                .and_then(|s| s.to_str()),
            Some("SDV-Mod-Manager.exe")
        );
    }

    #[test]
    fn check_update_six_hour_throttle_cache_and_force_refresh() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
        // 故意配置一个 github_token，验证自更新检查绝不附带 Authorization 头
        e.cfg.github_token = "ghp_synthetic_token_must_not_be_sent".to_owned();

        let dummy_sha = "3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168";
        let body_v160 = release_json(
            "v1.6.0",
            "### Added\n- 管家自更新",
            "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.0/SDV-Mod-Manager.exe",
            1024,
            Some(&format!("sha256:{dummy_sha}")),
        );
        let body_v161 = release_json(
            "v1.6.1",
            "### Fixed\n- 热修复",
            "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.1/SDV-Mod-Manager.exe",
            2048,
            Some(&format!("sha256:{dummy_sha}")),
        );
        let body_v162 = release_json(
            "v1.6.2",
            "### Fixed\n- 强制刷新发现新版",
            "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.2/SDV-Mod-Manager.exe",
            4096,
            Some(&format!("sha256:{dummy_sha}")),
        );

        let (base_url, hits, server) = spawn_mock_http_sequence(vec![
            ("200 OK", "application/json", body_v160.into_bytes()),
            ("200 OK", "application/json", body_v161.into_bytes()),
            ("200 OK", "application/json", body_v162.into_bytes()),
            (
                "429 Too Many Requests",
                "application/json",
                br#"{"message":"rate limit"}"#.to_vec(),
            ),
        ])?;
        *e.app_update_ctl.api_url_override.lock().unwrap() =
            Some(format!("{base_url}/releases/latest"));

        // 1) 首次自动检查（force: false）：发起网络请求，推送 available 事件
        let s1 = e.check_app_update(CheckAppUpdateRequest { force: false })?;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!s1.from_cache);
        assert!(s1.has_update && s1.should_prompt && !s1.is_skipped);
        assert_eq!(s1.latest.as_ref().unwrap().version, "1.6.0");
        assert!(e.full_events.lock().unwrap().iter().any(|ev| {
            ev.event_type == "app_update_progress"
                && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("available")
        }));

        // 2) 6 小时窗口内再次自动检查（force: false）：直接命中本地缓存，不发网络请求
        let s2 = e.check_app_update(CheckAppUpdateRequest { force: false })?;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(s2.from_cache);
        assert_eq!(s2.latest.as_ref().unwrap().version, "1.6.0");

        // 3) 将上次检查时间拨回 6 小时 2 分钟前：再次 force=false 自动触发联网刷新
        let mut meta = e.load_app_update_meta()?;
        meta.last_checked_at = Some(
            (chrono::Utc::now() - chrono::Duration::seconds(CHECK_THROTTLE_SECS + 120))
                .to_rfc3339(),
        );
        e.save_app_update_meta(&meta)?;
        let s3 = e.check_app_update(CheckAppUpdateRequest { force: false })?;
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        assert!(!s3.from_cache);
        assert_eq!(s3.latest.as_ref().unwrap().version, "1.6.1");

        // 4) 刚检查完立即点击手动检查（force: true）：绕过 6 小时缓存立即请求 GitHub
        let s4 = e.check_app_update(CheckAppUpdateRequest { force: true })?;
        assert_eq!(hits.load(Ordering::SeqCst), 3);
        assert!(!s4.from_cache);
        assert_eq!(s4.latest.as_ref().unwrap().version, "1.6.2");

        // 5) GitHub 限流 429 映射为 APP_UPDATE_RATE_LIMITED 并附带 releases_url
        let err = e
            .check_app_update(CheckAppUpdateRequest { force: true })
            .unwrap_err();
        assert_eq!(err.error, "APP_UPDATE_RATE_LIMITED");
        assert_eq!(
            err.details
                .as_ref()
                .and_then(|d| d["releases_url"].as_str()),
            Some(RELEASES_PAGE_URL)
        );

        server.join().unwrap()?;
        Ok(())
    }

    #[test]
    fn auto_check_app_update_setting_defaults_true_and_disables_only_auto_check() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;

        // 1) 新配置默认开启 auto_check_app_update；缺省该字段的旧版 settings.json 也按 true 向后兼容加载
        assert!(e.get_settings()?.auto_check_app_update);
        let from_empty: SettingsPublic = serde_json::from_str("{}")?;
        assert!(from_empty.auto_check_app_update);

        let legacy_settings_path = e.root.join("settings.json");
        fs::write(
            &legacy_settings_path,
            r#"{"default_new_mod_category":"[1]旧版配置","preserve_config_json":true}"#,
        )?;
        let legacy_cfg = config::Config::load(&legacy_settings_path, config::detect)?;
        assert!(legacy_cfg.public.auto_check_app_update);

        // 2) 关闭开关并校验已持久化到 settings.json
        let updated = e.update_settings(UpdateSettingsRequest {
            auto_check_app_update: Some(false),
            ..Default::default()
        })?;
        assert!(!updated.auto_check_app_update);
        let reloaded = config::Config::load(&legacy_settings_path, config::detect)?;
        assert!(!reloaded.public.auto_check_app_update);

        let dummy_sha = "3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168";
        let body_v160 = release_json(
            "v1.6.0",
            "### Added\n- 手动检查仍可用",
            "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.0/SDV-Mod-Manager.exe",
            1024,
            Some(&format!("sha256:{dummy_sha}")),
        );
        let body_v161 = release_json(
            "v1.6.1",
            "### Fixed\n- 重新开启自动检查后命中",
            "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.1/SDV-Mod-Manager.exe",
            2048,
            Some(&format!("sha256:{dummy_sha}")),
        );
        let (base_url, hits, server) = spawn_mock_http_sequence(vec![
            ("200 OK", "application/json", body_v160.into_bytes()),
            ("200 OK", "application/json", body_v161.into_bytes()),
        ])?;
        *e.app_update_ctl.api_url_override.lock().unwrap() =
            Some(format!("{base_url}/releases/latest"));

        // 3) 开关关闭时：force=false 自动检查零网络请求、不广播检查/发现事件
        e.full_events.lock().unwrap().clear();
        let skipped_auto = e.check_app_update(CheckAppUpdateRequest { force: false })?;
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        assert!(!skipped_auto.from_cache);
        assert!(skipped_auto.latest.is_none());
        assert!(skipped_auto.last_checked_at.is_none());
        assert!(e.full_events.lock().unwrap().is_empty());

        // 4) 开关关闭时：手动检查（force=true）照常联网并正常识别新版本
        let manual = e.check_app_update(CheckAppUpdateRequest { force: true })?;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!manual.from_cache);
        assert!(manual.has_update && manual.should_prompt);
        assert_eq!(manual.latest.as_ref().unwrap().version, "1.6.0");

        // 5) 即使上次检查时间已超过 6 小时窗口，开关仍关闭时 force=false 依然绝不联网
        let mut meta = e.load_app_update_meta()?;
        meta.last_checked_at = Some(
            (chrono::Utc::now() - chrono::Duration::seconds(CHECK_THROTTLE_SECS + 120))
                .to_rfc3339(),
        );
        e.save_app_update_meta(&meta)?;
        let still_off = e.check_app_update(CheckAppUpdateRequest { force: false })?;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(still_off.from_cache);
        assert_eq!(still_off.latest.as_ref().unwrap().version, "1.6.0");

        // 6) 重新开启开关后，超过 6 小时窗口的 force=false 恢复自动联网检查
        let reenabled = e.update_settings(UpdateSettingsRequest {
            auto_check_app_update: Some(true),
            ..Default::default()
        })?;
        assert!(reenabled.auto_check_app_update);
        let auto_again = e.check_app_update(CheckAppUpdateRequest { force: false })?;
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        assert!(!auto_again.from_cache);
        assert_eq!(auto_again.latest.as_ref().unwrap().version, "1.6.1");

        server.join().unwrap()?;
        Ok(())
    }

    #[test]
    fn skip_version_suppresses_prompt_until_cleared_or_newer_release() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
        let dummy_sha = "3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168";
        let (base_url, _hits, server) = spawn_mock_http_sequence(vec![
            (
                "200 OK",
                "application/json",
                release_json(
                    "v1.6.0",
                    "1.6.0 说明",
                    "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.0/SDV-Mod-Manager.exe",
                    1024,
                    Some(&format!("sha256:{dummy_sha}")),
                )
                .into_bytes(),
            ),
            (
                "200 OK",
                "application/json",
                release_json(
                    "v1.7.0",
                    "1.7.0 说明",
                    "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.7.0/SDV-Mod-Manager.exe",
                    2048,
                    Some(&format!("sha256:{dummy_sha}")),
                )
                .into_bytes(),
            ),
        ])?;
        *e.app_update_ctl.api_url_override.lock().unwrap() =
            Some(format!("{base_url}/releases/latest"));

        let initial = e.check_app_update(CheckAppUpdateRequest { force: true })?;
        assert!(initial.has_update && !initial.is_skipped && initial.should_prompt);

        // 跳过 v1.6.0 -> is_skipped=true, should_prompt=false（但设置页仍可见 has_update=true）
        let skipped = e.skip_app_update_version(SkipAppUpdateRequest {
            version: Some("v1.6.0".to_owned()),
        })?;
        assert!(skipped.has_update);
        assert!(skipped.is_skipped);
        assert!(!skipped.should_prompt);
        assert_eq!(skipped.skipped_version.as_deref(), Some("1.6.0"));

        // 取消跳过（传 None） -> 立即恢复提醒
        let cleared = e.skip_app_update_version(SkipAppUpdateRequest { version: None })?;
        assert!(!cleared.is_skipped && cleared.should_prompt && cleared.skipped_version.is_none());

        // 再次跳过 1.6.0，随后远端发布更高版本 1.7.0 -> 自动恢复提醒
        e.skip_app_update_version(SkipAppUpdateRequest {
            version: Some("1.6.0".to_owned()),
        })?;
        let newer = e.check_app_update(CheckAppUpdateRequest { force: true })?;
        assert_eq!(newer.latest.as_ref().unwrap().version, "1.7.0");
        assert!(newer.has_update && !newer.is_skipped && newer.should_prompt);

        server.join().unwrap()?;
        Ok(())
    }

    #[test]
    fn download_rejects_missing_digest_and_checksum_mismatch_cleans_temp_file() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
        let tampered_bytes = b"corrupted-or-tampered-exe-payload".to_vec();
        let expected_sha = crate::npc_look::sha256_hex(b"authentic-official-exe-payload");
        let actual_tampered_sha = crate::npc_look::sha256_hex(&tampered_bytes);

        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let dl_url = format!("http://{addr}/SDV-Mod-Manager.exe");
        let json_no_digest = release_json("v1.6.0", "无摘要发布包", &dl_url, 128, None);
        let json_with_digest = release_json(
            "v1.6.0",
            "正常摘要但返回篡改内容",
            &dl_url,
            tampered_bytes.len(),
            Some(&format!("sha256:{expected_sha}")),
        );

        let server = thread::spawn(move || -> AppResult<()> {
            for (content_type, body) in [
                ("application/json", json_no_digest.into_bytes()),
                ("application/json", json_with_digest.into_bytes()),
                ("application/octet-stream", tampered_bytes),
            ] {
                let (mut socket, _) = listener.accept()?;
                let mut reader = BufReader::new(&socket);
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line)? == 0 || line == "\r\n" {
                        break;
                    }
                }
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                )?;
                socket.write_all(&body)?;
            }
            Ok(())
        });

        *e.app_update_ctl.api_url_override.lock().unwrap() =
            Some(format!("http://{addr}/releases/latest"));

        // 1) 缺失 digest 时直接拒绝下载，返回 APP_UPDATE_DIGEST_MISSING
        e.check_app_update(CheckAppUpdateRequest { force: true })?;
        let missing_err = e
            .download_app_update(DownloadAppUpdateRequest::default())
            .unwrap_err();
        assert_eq!(missing_err.error, "APP_UPDATE_DIGEST_MISSING");
        assert_eq!(
            missing_err
                .details
                .as_ref()
                .and_then(|d| d["releases_url"].as_str()),
            Some(RELEASES_PAGE_URL)
        );

        // 2) 下载文件 SHA-256 与官方 digest 不一致时，自动删干净临时文件并返回 APP_UPDATE_CHECKSUM_MISMATCH
        e.check_app_update(CheckAppUpdateRequest { force: true })?;
        let mismatch_err = e
            .download_app_update(DownloadAppUpdateRequest::default())
            .unwrap_err();
        assert_eq!(mismatch_err.error, "APP_UPDATE_CHECKSUM_MISMATCH");
        let details = mismatch_err.details.expect("校验错误详情");
        assert_eq!(
            details["expected_sha256"].as_str(),
            Some(expected_sha.as_str())
        );
        assert_eq!(
            details["actual_sha256"].as_str(),
            Some(actual_tampered_sha.as_str())
        );
        assert_eq!(details["releases_url"].as_str(), Some(RELEASES_PAGE_URL));

        let exe_dir = e.exe_path.parent().unwrap();
        assert!(!exe_dir.join(READY_EXE_NAME).exists());
        for entry in fs::read_dir(exe_dir)? {
            let name = txt(entry?.file_name());
            assert!(
                !name.starts_with(PART_PREFIX),
                "校验失败后不得残留任何 .part 临时文件: {name}"
            );
        }

        server.join().unwrap()?;
        Ok(())
    }

    #[test]
    fn streaming_download_emits_progress_and_cancels_cleanly_mid_flight() -> AppResult<()> {
        // 第一部分：验证完整多块流式下载的进度事件链（downloading -> verifying -> verified）与二次复用
        {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            let new_exe: Vec<u8> = (0..600_000u32).map(|i| (i % 251) as u8).collect();
            let sha = crate::npc_look::sha256_hex(&new_exe);

            let listener = TcpListener::bind("127.0.0.1:0")?;
            let addr = listener.local_addr()?;
            let dl_url = format!("http://{addr}/SDV-Mod-Manager.exe");
            let rel_body = release_json(
                "v1.6.0",
                "流式下载测试",
                &dl_url,
                new_exe.len(),
                Some(&format!("sha256:{sha}")),
            );
            let payload_copy = new_exe.clone();
            let server = thread::spawn(move || -> AppResult<()> {
                // 请求 1：releases/latest
                let (mut s1, _) = listener.accept()?;
                let mut r1 = BufReader::new(&s1);
                loop {
                    let mut line = String::new();
                    if r1.read_line(&mut line)? == 0 || line == "\r\n" {
                        break;
                    }
                }
                write!(
                    s1,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    rel_body.len()
                )?;
                s1.write_all(rel_body.as_bytes())?;

                // 请求 2：分块流式发送 600KB 二进制
                let (mut s2, _) = listener.accept()?;
                let mut r2 = BufReader::new(&s2);
                loop {
                    let mut line = String::new();
                    if r2.read_line(&mut line)? == 0 || line == "\r\n" {
                        break;
                    }
                }
                write!(
                    s2,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    payload_copy.len()
                )?;
                for chunk in payload_copy.chunks(64 * 1024) {
                    s2.write_all(chunk)?;
                    s2.flush()?;
                }
                Ok(())
            });

            *e.app_update_ctl.api_url_override.lock().unwrap() =
                Some(format!("http://{addr}/releases/latest"));
            e.check_app_update(CheckAppUpdateRequest { force: true })?;
            e.full_events.lock().unwrap().clear();

            let res = e.download_app_update(DownloadAppUpdateRequest {
                version: Some("1.6.0".to_owned()),
            })?;
            assert!(!res.reused_existing);
            assert_eq!(res.sha256, sha);
            assert_eq!(res.size_bytes, new_exe.len() as u64);
            assert_eq!(res.status.downloaded_version.as_deref(), Some("1.6.0"));

            let phases: Vec<String> = e
                .full_events
                .lock()
                .unwrap()
                .iter()
                .filter(|ev| ev.event_type == "app_update_progress")
                .filter_map(|ev| {
                    ev.data
                        .as_ref()
                        .and_then(|d| d["phase"].as_str())
                        .map(str::to_owned)
                })
                .collect();
            assert!(phases.contains(&"downloading".to_owned()));
            assert!(phases.contains(&"verifying".to_owned()));
            assert_eq!(phases.last().map(String::as_str), Some("verified"));

            // 再次调用 download_app_update 直接校验复用已有包，无需再请求服务端
            let reused = e.download_app_update(DownloadAppUpdateRequest::default())?;
            assert!(reused.reused_existing);
            assert_eq!(reused.sha256, sha);
            server.join().unwrap()?;
        }

        // 第二部分：通过 scheduler::dispatch 并发流式下载，中途调用 cancel_app_update_download 零阻塞中断并清理 .part
        {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            let exe_dir = e.exe_path.parent().unwrap().to_path_buf();
            let total_len = 1_024 * 1_024usize;
            let fake_sha = "3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168";

            let listener = TcpListener::bind("127.0.0.1:0")?;
            let addr = listener.local_addr()?;
            let dl_url = format!("http://{addr}/SDV-Mod-Manager.exe");
            let rel_body = release_json(
                "v1.6.0",
                "中途取消下载测试",
                &dl_url,
                total_len,
                Some(&format!("sha256:{fake_sha}")),
            );

            let (first_chunk_tx, first_chunk_rx) = mpsc::channel();
            let (release_srv_tx, release_srv_rx) = mpsc::channel();

            let server = thread::spawn(move || -> AppResult<()> {
                let (mut s1, _) = listener.accept()?;
                let mut r1 = BufReader::new(&s1);
                loop {
                    let mut line = String::new();
                    if r1.read_line(&mut line)? == 0 || line == "\r\n" {
                        break;
                    }
                }
                write!(
                    s1,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    rel_body.len()
                )?;
                s1.write_all(rel_body.as_bytes())?;

                let (mut s2, _) = listener.accept()?;
                let mut r2 = BufReader::new(&s2);
                loop {
                    let mut line = String::new();
                    if r2.read_line(&mut line)? == 0 || line == "\r\n" {
                        break;
                    }
                }
                write!(
                    s2,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\nContent-Length: {total_len}\r\n\r\n"
                )?;
                // 发送前 300KB 触发一次进度推送，然后挂起等待客户端取消
                s2.write_all(&vec![0x42u8; 300 * 1024])?;
                s2.flush()?;
                first_chunk_tx.send(()).unwrap();
                let _ = release_srv_rx.recv_timeout(Duration::from_secs(5));
                Ok(())
            });

            *e.app_update_ctl.api_url_override.lock().unwrap() =
                Some(format!("http://{addr}/releases/latest"));
            e.check_app_update(CheckAppUpdateRequest { force: true })?;
            e.full_events.lock().unwrap().clear();
            let events_sink = e.full_events.clone();

            let state = scheduler::Runtime::shared(e);
            let dl_state = state.clone();
            let dl_worker = thread::spawn(move || {
                block(dispatch(dl_state, "download_app_update".into(), |eng| {
                    eng.download_app_update(DownloadAppUpdateRequest::default())
                }))
            });

            // 等待流式下载已经写入首块并至少推送了一条 downloading 进度事件
            first_chunk_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let wait_deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < wait_deadline {
                let has_dl_event = events_sink.lock().unwrap().iter().any(|ev| {
                    ev.event_type == "app_update_progress"
                        && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("downloading")
                        && ev.current > 0
                });
                if has_dl_event {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }

            // 在下载仍挂起在网络流期间，验证只读状态可见 downloading == true，并立即派发 local 取消命令
            let mid_status = block(dispatch(
                state.clone(),
                "get_app_update_status".into(),
                |eng| eng.get_app_update_status(),
            ))?;
            assert!(mid_status.downloading);

            let cancel_ok = block(dispatch(
                state.clone(),
                "cancel_app_update_download".into(),
                |eng| eng.cancel_app_update_download(),
            ))?;
            assert!(cancel_ok.ok);

            let dl_err = dl_worker.join().unwrap().unwrap_err();
            let _ = release_srv_tx.send(());
            assert_eq!(dl_err.error, "APP_UPDATE_CANCELLED");

            assert!(events_sink.lock().unwrap().iter().any(|ev| {
                ev.event_type == "app_update_progress"
                    && ev.data.as_ref().and_then(|d| d["phase"].as_str()) == Some("cancelled")
            }));

            for entry in fs::read_dir(&exe_dir)? {
                let name = txt(entry?.file_name());
                assert!(
                    !name.starts_with(PART_PREFIX) && name != READY_EXE_NAME,
                    "取消下载后不得残留任何临时文件: {name}"
                );
            }

            server.join().unwrap()?;
        }

        Ok(())
    }

    #[test]
    fn game_running_blocks_apply_and_rollback() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
        let new_exe = b"NEW-EXE-V1.6.0-GUARD-TEST";
        let sha = crate::npc_look::sha256_hex(new_exe);
        let ready_path = e.exe_path.parent().unwrap().join(READY_EXE_NAME);
        fs::write(&ready_path, new_exe)?;

        e.save_app_update_meta(&PersistedAppUpdateMeta {
            last_checked_at: Some(now()),
            skipped_version: None,
            latest: Some(AppUpdateReleaseInfo {
                version: "1.6.0".to_owned(),
                tag_name: "v1.6.0".to_owned(),
                name: "v1.6.0".to_owned(),
                published_at: None,
                body: String::new(),
                html_url: RELEASES_PAGE_URL.to_owned(),
                asset_name: "SDV-Mod-Manager.exe".to_owned(),
                asset_size: new_exe.len() as u64,
                download_url: "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.0/SDV-Mod-Manager.exe".to_owned(),
                digest: format!("sha256:{sha}"),
                sha256: sha.clone(),
            }),
            downloaded_version: Some("1.6.0".to_owned()),
            downloaded_sha256: Some(sha),
        })?;

        // 1) 游戏运行中拒绝替换新版
        e.game_running = || true;
        let apply_err = e.apply_app_update().unwrap_err();
        assert_eq!(apply_err.error, "GAME_RUNNING");
        assert!(!old_exe_path(&e.exe_path).exists());

        // 2) 游戏关闭后成功替换，随后再次打开游戏时拒绝回退
        e.game_running = || false;
        let applied = e.apply_app_update()?;
        assert!(applied.status.can_rollback);

        e.game_running = || true;
        let rb_err = e.rollback_app_update().unwrap_err();
        assert_eq!(rb_err.error, "GAME_RUNNING");
        assert_eq!(fs::read(&e.exe_path)?, new_exe);
        Ok(())
    }

    #[test]
    fn portable_apply_with_wal_backup_and_full_rollback_restores_exe_db_and_settings(
    ) -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
        let v15_exe_bytes = b"PORTABLE-EXE-BINARY-V1.5.0-ORIGINAL".to_vec();
        let v16_exe_bytes = b"PORTABLE-EXE-BINARY-V1.6.0-UPGRADED".to_vec();
        fs::write(&e.exe_path, &v15_exe_bytes)?;

        // 1) 构造升级前的初始 settings.json 与尚未 checkpoint 落盘的 SQLite WAL 数据
        e.update_settings(UpdateSettingsRequest {
            default_new_mod_category: Some("[1]升级前原分类".to_owned()),
            launch_args: Some("--before-upgrade".to_owned()),
            preserve_config_json: Some(true),
            ..Default::default()
        })?;
        e.db.put(
            "suite_notes",
            "uid:StardewExpanded",
            &"升级前的重要中文笔记".to_owned(),
        )?;
        e.db.put(
            "suite_tags",
            "uid:StardewExpanded",
            &vec!["大型扩展".to_owned(), "必装".to_owned()],
        )?;
        // 确认当前确实处于 WAL 模式且未手动执行 checkpoint（模拟实机未刷盘的 manager.db-wal 帧）
        let wal_path = e.root.join("manager.db-wal");
        assert!(wal_path.exists() && wal_path.metadata()?.len() > 0);

        // 2) 准备校验通过的 v1.6.0 就绪包并调用 apply_app_update
        let v16_sha = crate::npc_look::sha256_hex(&v16_exe_bytes);
        let ready_path = e.exe_path.parent().unwrap().join(READY_EXE_NAME);
        fs::write(&ready_path, &v16_exe_bytes)?;
        e.save_app_update_meta(&PersistedAppUpdateMeta {
            last_checked_at: Some(now()),
            skipped_version: None,
            latest: Some(AppUpdateReleaseInfo {
                version: "1.6.0".to_owned(),
                tag_name: "v1.6.0".to_owned(),
                name: "v1.6.0".to_owned(),
                published_at: Some("2026-12-17T02:30:00Z".to_owned()),
                body: "### Added\n- 自更新与一键回到上一版".to_owned(),
                html_url: RELEASES_PAGE_URL.to_owned(),
                asset_name: "SDV-Mod-Manager.exe".to_owned(),
                asset_size: v16_exe_bytes.len() as u64,
                download_url: "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.0/SDV-Mod-Manager.exe".to_owned(),
                digest: format!("sha256:{v16_sha}"),
                sha256: v16_sha.clone(),
            }),
            downloaded_version: Some("1.6.0".to_owned()),
            downloaded_sha256: Some(v16_sha),
        })?;

        let apply_res = e.apply_app_update()?;
        assert_eq!(apply_res.previous_version, "1.5.0");
        assert_eq!(apply_res.target_version, "1.6.0");
        assert!(apply_res.status.pending_restart);
        assert_eq!(
            apply_res.status.pending_restart_version.as_deref(),
            Some("1.6.0")
        );
        assert_eq!(apply_res.status.restart_reason.as_deref(), Some("upgrade"));
        assert!(apply_res.status.can_rollback);
        assert_eq!(apply_res.status.rollback_version.as_deref(), Some("1.5.0"));
        assert_eq!(fs::read(&e.exe_path)?, v16_exe_bytes);
        assert_eq!(fs::read(old_exe_path(&e.exe_path))?, v15_exe_bytes);
        assert!(!ready_path.exists());

        // 3) 模拟重启进入新版 v1.6.0：验证 Engine::open 清理 .rolled-back 与残留 .part，但保留 .exe.old 与备份目录！
        let exe_dir = e.exe_path.parent().unwrap().to_path_buf();
        let stale_rolled = rolled_back_exe_path(&e.exe_path);
        let stale_part = exe_dir.join(".sdv-app-update-stale123.part");
        fs::write(&stale_rolled, b"stale-rolled-back")?;
        fs::write(&stale_part, b"stale-part")?;

        let root_copy = e.root.clone();
        let logs_copy = e.logs.clone();
        let cfg_reloaded = config::Config::load(&root_copy.join("settings.json"), config::detect)?;
        drop(e);

        let mut e_v16 = Engine::open(root_copy.clone(), cfg_reloaded, logs_copy)?;
        e_v16.game_running = || false;
        *e_v16
            .app_update_ctl
            .current_version_override
            .lock()
            .unwrap() = Some("1.6.0".to_owned());

        assert!(!stale_rolled.exists(), "启动时应自动清理 .exe.rolled-back");
        assert!(!stale_part.exists(), "启动时应自动清理残留 .part");
        assert!(
            old_exe_path(&e_v16.exe_path).is_file()
                && root_copy.join(BACKUP_DIR_NAME).join("manager.db").is_file(),
            "重启后必须保留 .exe.old 与 app_update_backup 以支持回退"
        );
        assert!(e_v16.get_app_update_status()?.can_rollback);

        // 4) 模拟升级到 v1.6.0 后发生的数据变更：新建表、改写原有笔记与标签、修改 settings.json
        e_v16.db.0.execute_batch(
            "CREATE TABLE v16_new_feature_table(id TEXT PRIMARY KEY, payload TEXT NOT NULL); \
             INSERT INTO v16_new_feature_table VALUES ('k1', 'only-in-v1.6');",
        )?;
        e_v16.db.put(
            "suite_notes",
            "uid:StardewExpanded",
            &"v1.6 改坏的笔记".to_owned(),
        )?;
        e_v16.db.put(
            "suite_notes",
            "uid:OnlyInV16",
            &"升级后新增的另一条记录".to_owned(),
        )?;
        e_v16.db.del("suite_tags", "uid:StardewExpanded")?;
        e_v16.update_settings(UpdateSettingsRequest {
            default_new_mod_category: Some("[9]v1.6改过的分类".to_owned()),
            launch_args: Some("--mutated-in-v16".to_owned()),
            preserve_config_json: Some(false),
            ..Default::default()
        })?;

        // 5) 调用 rollback_app_update 并全方位验证 100% 还原到升级前状态
        let rb = e_v16.rollback_app_update()?;
        assert_eq!(rb.restored_version.as_deref(), Some("1.5.0"));
        assert!(rb.restored_db && rb.restored_settings);
        assert!(rb.status.pending_restart);
        assert_eq!(rb.status.restart_reason.as_deref(), Some("rollback"));
        assert_eq!(rb.status.pending_restart_version.as_deref(), Some("1.5.0"));
        assert!(!rb.status.can_rollback);

        // 验证 .exe 二进制 100% 还原
        assert_eq!(fs::read(&e_v16.exe_path)?, v15_exe_bytes);
        assert!(!old_exe_path(&e_v16.exe_path).exists());
        assert!(!root_copy.join(BACKUP_DIR_NAME).exists());

        // 验证 manager.db：升级后新建的表已不存在，升级前未刷盘 WAL 中的笔记和标签 100% 还原
        let v16_table_count: i64 = e_v16.db.0.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='v16_new_feature_table'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(v16_table_count, 0, "升级后新增的表在回退后必须彻底移除");
        assert_eq!(
            e_v16
                .db
                .get::<String>("suite_notes", "uid:StardewExpanded")?
                .as_deref(),
            Some("升级前的重要中文笔记")
        );
        assert_eq!(
            e_v16.db.get::<String>("suite_notes", "uid:OnlyInV16")?,
            None
        );
        assert_eq!(
            e_v16
                .db
                .get::<Vec<String>>("suite_tags", "uid:StardewExpanded")?,
            Some(vec!["大型扩展".to_owned(), "必装".to_owned()])
        );

        // 验证内存与磁盘 settings.json 100% 还原
        let restored_mem_cfg = e_v16.get_settings()?;
        assert_eq!(restored_mem_cfg.default_new_mod_category, "[1]升级前原分类");
        assert_eq!(restored_mem_cfg.launch_args, "--before-upgrade");
        assert!(restored_mem_cfg.preserve_config_json);

        let disk_cfg = config::Config::load(&root_copy.join("settings.json"), config::detect)?;
        assert_eq!(disk_cfg.public.default_new_mod_category, "[1]升级前原分类");
        assert_eq!(disk_cfg.public.launch_args, "--before-upgrade");
        assert!(disk_cfg.public.preserve_config_json);

        // 验证无 AppHandle 时调用 restart_app 安全执行 WAL checkpoint 并返回成功
        assert!(e_v16.restart_app()?.ok);
        Ok(())
    }

    #[test]
    fn dir_not_writable_tampered_ready_exe_and_corrupted_backup_guards() -> AppResult<()> {
        let (tmp, mut e) = app_update_sandbox("1.5.0")?;

        // 1) 未检查或已是最新时下载返回 APP_UPDATE_NOT_AVAILABLE
        assert_eq!(
            e.download_app_update(DownloadAppUpdateRequest::default())
                .unwrap_err()
                .error,
            "APP_UPDATE_NOT_AVAILABLE"
        );

        let auth_bytes = b"VALID-PORTABLE-BINARY-1.6.0";
        let auth_sha = crate::npc_look::sha256_hex(auth_bytes);
        e.save_app_update_meta(&PersistedAppUpdateMeta {
            last_checked_at: Some(now()),
            skipped_version: None,
            latest: Some(AppUpdateReleaseInfo {
                version: "1.6.0".to_owned(),
                tag_name: "v1.6.0".to_owned(),
                name: "v1.6.0".to_owned(),
                published_at: None,
                body: String::new(),
                html_url: RELEASES_PAGE_URL.to_owned(),
                asset_name: "SDV-Mod-Manager.exe".to_owned(),
                asset_size: auth_bytes.len() as u64,
                download_url: "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v1.6.0/SDV-Mod-Manager.exe".to_owned(),
                digest: format!("sha256:{auth_sha}"),
                sha256: auth_sha.clone(),
            }),
            downloaded_version: None,
            downloaded_sha256: None,
        })?;

        // 2) exe 所在路径不可写（父路径指向普通文件而非可写目录）时前置探测立即拦截返回 APP_UPDATE_DIR_NOT_WRITABLE
        let original_exe_path = e.exe_path.clone();
        let blocker_file = tmp.path().join("readonly_blocker");
        fs::write(&blocker_file, b"not-a-directory")?;
        e.exe_path = blocker_file.join("SDV-Mod-Manager.exe");
        assert!(!e.get_app_update_status()?.exe_dir_writable);
        let dir_err = e
            .download_app_update(DownloadAppUpdateRequest::default())
            .unwrap_err();
        assert_eq!(dir_err.error, "APP_UPDATE_DIR_NOT_WRITABLE");
        assert_eq!(
            dir_err
                .details
                .as_ref()
                .and_then(|d| d["releases_url"].as_str()),
            Some(RELEASES_PAGE_URL)
        );
        e.exe_path = original_exe_path;

        // 3) apply_app_update 二次校验发现 .sdv-app-update-ready.exe 被篡改时立即删除并报错
        let ready_path = e.exe_path.parent().unwrap().join(READY_EXE_NAME);
        fs::write(&ready_path, b"TAMPERED-AFTER-DOWNLOAD")?;
        let apply_err = e.apply_app_update().unwrap_err();
        assert_eq!(apply_err.error, "APP_UPDATE_CHECKSUM_MISMATCH");
        assert!(!ready_path.exists(), "篡改的就绪包必须被立即清理");

        // 4) rollback_app_update 缺少备份或备份数据库损坏时返回 APP_UPDATE_BACKUP_MISSING
        assert_eq!(
            e.rollback_app_update().unwrap_err().error,
            "APP_UPDATE_BACKUP_MISSING"
        );
        fs::write(old_exe_path(&e.exe_path), b"OLD-EXE")?;
        let backup_dir = e.root.join(BACKUP_DIR_NAME);
        fs::create_dir_all(&backup_dir)?;
        fs::write(
            backup_dir.join("manager.db"),
            b"NOT-A-VALID-SQLITE-DATABASE",
        )?;
        let corrupt_err = e.rollback_app_update().unwrap_err();
        assert_eq!(corrupt_err.error, "APP_UPDATE_BACKUP_MISSING");
        Ok(())
    }

    #[test]
    fn scheduler_conflicts_block_apply_and_rollback_during_download() -> AppResult<()> {
        let (_tmp, e) = app_update_sandbox("1.5.0")?;
        let state = scheduler::Runtime::shared(e);

        let (entered_tx, entered_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = tokio::sync::oneshot::channel();
        let dl_state = state.clone();
        let worker = thread::spawn(move || {
            block(dispatch(
                dl_state,
                "download_app_update".into(),
                move |eng| {
                    eng.network(async move {
                        entered_tx.send(()).unwrap();
                        let _ = resume_rx.await;
                    });
                    Ok(())
                },
            ))
        });

        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        // 下载进行中：重复下载、替换与回退均被 Running::start 拦截返回 JOB_RUNNING
        for blocked_cmd in [
            "download_app_update",
            "apply_app_update",
            "rollback_app_update",
        ] {
            let err = block(dispatch(state.clone(), blocked_cmd.into(), |_| Ok(()))).unwrap_err();
            assert_eq!(err.error, "JOB_RUNNING", "cmd={blocked_cmd}");
        }

        // 只读状态与取消下载不进 Running::start，零阻塞穿透执行
        assert!(block(dispatch(
            state.clone(),
            "get_app_update_status".into(),
            |eng| eng.get_app_update_status()
        ))
        .is_ok());
        assert!(
            block(dispatch(
                state.clone(),
                "cancel_app_update_download".into(),
                |eng| eng.cancel_app_update_download()
            ))?
            .ok
        );

        let _ = resume_tx.send(());
        worker.join().unwrap()?;
        Ok(())
    }

    /// update-sandbox 测试构建：启动时读环境变量写进 api_url_override / current_version_override
    #[cfg(feature = "update-sandbox")]
    #[test]
    fn update_sandbox_env_sets_overrides() {
        let ctl = AppUpdateController::default();
        std::env::remove_var("SDV_MM_UPDATE_API_URL");
        std::env::remove_var("SDV_MM_UPDATE_CURRENT_VERSION");
        apply_update_sandbox_env(&ctl);
        assert!(ctl.api_url_override.lock().unwrap().is_none());
        assert!(ctl.current_version_override.lock().unwrap().is_none());

        std::env::set_var(
            "SDV_MM_UPDATE_API_URL",
            " http://127.0.0.1:8765/releases/latest ",
        );
        std::env::set_var("SDV_MM_UPDATE_CURRENT_VERSION", "v1.5.99");
        apply_update_sandbox_env(&ctl);
        std::env::remove_var("SDV_MM_UPDATE_API_URL");
        std::env::remove_var("SDV_MM_UPDATE_CURRENT_VERSION");
        assert_eq!(
            ctl.api_url_override.lock().unwrap().as_deref(),
            Some("http://127.0.0.1:8765/releases/latest")
        );
        assert_eq!(
            ctl.current_version_override.lock().unwrap().as_deref(),
            Some("1.5.99")
        );
    }

    /// 辅助：在沙盒里快速准备一份校验通过的 ready.exe 与对应 meta
    fn stage_ready_release(e: &mut Engine, version: &str, bytes: &[u8]) -> AppResult<PathBuf> {
        let sha = crate::npc_look::sha256_hex(bytes);
        let ready_path = e.exe_path.parent().unwrap().join(READY_EXE_NAME);
        fs::write(&ready_path, bytes)?;
        e.save_app_update_meta(&PersistedAppUpdateMeta {
            last_checked_at: Some(now()),
            skipped_version: None,
            latest: Some(AppUpdateReleaseInfo {
                version: version.to_owned(),
                tag_name: format!("v{version}"),
                name: format!("v{version}"),
                published_at: Some("2026-12-18T00:00:00Z".to_owned()),
                body: "测试发布说明".to_owned(),
                html_url: format!(
                    "https://github.com/Tisu769871669/sdv-mod-manager/releases/tag/v{version}"
                ),
                asset_name: "SDV-Mod-Manager.exe".to_owned(),
                asset_size: bytes.len() as u64,
                download_url: format!(
                    "https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v{version}/SDV-Mod-Manager.exe"
                ),
                digest: format!("sha256:{sha}"),
                sha256: sha.clone(),
            }),
            downloaded_version: Some(version.to_owned()),
            downloaded_sha256: Some(sha),
        })?;
        Ok(ready_path)
    }

    /// 小问题 #2：`parse_latest_release` 严格校验 `html_url` 必须以 `https://github.com/` 开头，否则回退 `RELEASES_PAGE_URL`
    #[test]
    fn audit_rollback_rejects_swapped_exe_missing_settings_and_empty_legacy_db() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.6.0")?;
        e.update_settings(UpdateSettingsRequest::default())?;
        stage_ready_release(&mut e, "1.6.1", b"new")?;
        e.apply_app_update()?;
        e.db.put("suite_notes", "live", &"保留")?;
        let dir = e.root.join(BACKUP_DIR_NAME);
        let old = old_exe_path(&e.exe_path);
        let settings = dir.join("settings.json");
        let db = dir.join("manager.db");
        for path in [&old, &settings, &db] {
            let bytes = fs::read(path)?;
            if path == &settings {
                fs::remove_file(path)?;
            } else {
                fs::write(path, b"wrong")?;
            }
            assert_eq!(
                e.rollback_app_update().unwrap_err().error,
                "APP_UPDATE_BACKUP_MISSING"
            );
            assert_eq!(fs::read(&e.exe_path)?, b"new");
            fs::write(path, bytes)?;
        }
        let mut meta = read_backup_meta(&dir).unwrap();
        meta.hashes = None;
        write_json(&dir.join(BACKUP_META_FILE), &meta)?;
        let bytes = fs::read(&db)?;
        fs::write(&db, b"")?;
        let err = e.rollback_app_update().unwrap_err();
        assert!(err.message.contains("数据表"));
        assert_eq!(e.db.need::<String>("suite_notes", "live")?, "保留");
        assert_eq!(fs::read(&e.exe_path)?, b"new");
        fs::write(&db, bytes)?;
        e.rollback_app_update()?;
        Ok(())
    }

    #[test]
    fn audit_cleanup_keeps_previous_generation_when_update_interrupted() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.6.0")?;
        let prev = e.root.join(BACKUP_PREV_DIR_NAME);
        let live = e.root.join(BACKUP_DIR_NAME);
        fs::create_dir(&prev)?;
        fs::write(prev.join("manager.db"), b"original")?;
        cleanup_app_update_remnants(&e.exe_path, &e.root);
        assert_eq!(fs::read(live.join("manager.db"))?, b"original");
        fs::rename(&live, &prev)?;
        fs::create_dir(&live)?;
        fs::write(live.join("manager.db"), b"next")?;
        let old_prev = old_exe_prev_path(&e.exe_path);
        fs::write(&old_prev, b"paired")?;
        fs::write(old_exe_path(&e.exe_path), b"other")?;
        cleanup_app_update_remnants(&e.exe_path, &e.root);
        stage_ready_release(&mut e, "1.6.1", b"new")?;
        assert!(e
            .apply_app_update()
            .unwrap_err()
            .message
            .contains("上次更新"));
        assert_eq!(fs::read(prev.join("manager.db"))?, b"original");
        assert_eq!(fs::read(live.join("manager.db"))?, b"next");
        assert_eq!(fs::read(old_prev)?, b"paired");
        Ok(())
    }

    #[test]
    fn m4_parse_latest_release_validates_github_html_url() -> AppResult<()> {
        let good = json!({
            "tag_name": "v1.6.0",
            "html_url": "https://github.com/Tisu769871669/sdv-mod-manager/releases/tag/v1.6.0",
            "assets": []
        });
        assert_eq!(
            parse_latest_release(&good)?.html_url,
            "https://github.com/Tisu769871669/sdv-mod-manager/releases/tag/v1.6.0"
        );

        for bad_url in [
            "javascript:alert(1)",
            "http://github.com/Tisu769871669/sdv-mod-manager/releases",
            "https://evil.com/releases/v1.6.0",
            "https://github.com.evil.com/fake",
            "   ",
            "",
        ] {
            let v = json!({
                "tag_name": "v1.6.0",
                "html_url": bad_url,
                "assets": []
            });
            assert_eq!(
                parse_latest_release(&v)?.html_url,
                RELEASES_PAGE_URL,
                "非法 html_url 应回退到 RELEASES_PAGE_URL: {bad_url}"
            );
        }
        Ok(())
    }

    /// M4/S6：`--wait-pid` 参数解析与真实子进程退出等待验证
    #[test]
    fn m4_wait_pid_arg_parsing_and_real_child_exit() -> AppResult<()> {
        let self_pid = std::process::id();
        assert_eq!(
            parse_wait_pid_arg(&[
                "app.exe".into(),
                "--wait-pid".into(),
                (self_pid + 1000).to_string()
            ]),
            Some(self_pid + 1000)
        );
        assert_eq!(
            parse_wait_pid_arg(&["app.exe".into(), format!("--wait-pid={}", self_pid + 2000)]),
            Some(self_pid + 2000)
        );
        assert_eq!(
            parse_wait_pid_arg(&["app.exe".into(), "--wait-pid".into(), "0".into()]),
            None
        );
        assert_eq!(
            parse_wait_pid_arg(&["app.exe".into(), "--wait-pid".into(), self_pid.to_string()]),
            None
        );
        assert_eq!(
            parse_wait_pid_arg(&["app.exe".into(), "--wait-pid".into(), "not-a-pid".into()]),
            None
        );

        // 启动一个短暂运行的真实子进程（约 150ms 后退出），验证 wait_for_pid_exit 正常等待并返回 true
        #[cfg(windows)]
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "ping -n 2 127.0.0.1 >nul"])
            .spawn()?;
        #[cfg(not(windows))]
        let mut child = std::process::Command::new("sh")
            .args(["-c", "sleep 0.2"])
            .spawn()?;
        let child_pid = child.id();
        // Linux 上已退出但没被 wait() 的子进程会变成僵尸，sysinfo 仍能查到它；
        // 用后台线程把它收掉，模拟 Windows 上旧进程退出后进程号立即消失的情况
        #[cfg(not(windows))]
        let reaper = thread::spawn(move || {
            let _ = child.wait();
        });
        assert!(wait_for_process(child_pid, Duration::from_secs(5), false));
        #[cfg(windows)]
        let _ = child.wait();
        #[cfg(not(windows))]
        reaper.join().unwrap();
        // 已退出进程再次等待立即返回 true
        assert!(wait_for_pid_exit(child_pid, Duration::from_millis(200)));

        // 超时边界：启动一个存活较久的进程，极短超时应返回 false（随后立即清理）
        #[cfg(windows)]
        let mut long_child = std::process::Command::new("cmd")
            .args(["/C", "ping -n 10 127.0.0.1 >nul"])
            .spawn()?;
        #[cfg(not(windows))]
        let mut long_child = std::process::Command::new("sh")
            .args(["-c", "sleep 10"])
            .spawn()?;
        #[cfg(windows)]
        assert!(
            wait_for_pid_exit(long_child.id(), Duration::from_millis(80)),
            "复用旧 PID 的新进程无需等待"
        );
        let timed_out = !wait_for_process(long_child.id(), Duration::from_millis(80), false);
        let _ = long_child.kill();
        let _ = long_child.wait();
        assert!(
            timed_out,
            "旧进程未在超时内退出时 wait_for_pid_exit 应返回 false"
        );
        Ok(())
    }

    #[test]
    fn m4_restart_requires_confirmed_unlock() {
        let (_tx, rx) = mpsc::channel();
        let err =
            restart_after_unlock::<()>(rx, Instant::now(), || panic!("超时不得启动")).unwrap_err();
        assert_eq!(err.error, "APP_UPDATE_RESTART_FAILED");
        assert!(err.message.contains("重试"));
        let (tx, rx) = mpsc::channel();
        tx.send(()).unwrap();
        let err = restart_after_unlock::<()>(rx, Instant::now() + Duration::from_secs(1), || {
            Err(restart_lock_error())
        })
        .unwrap_err();
        assert!(err.message.contains("先关闭当前管家"));
    }

    /// M4：`restart_app` 目标缺失或 `spawn` 失败时返回 `APP_UPDATE_RESTART_FAILED`（不退出当前进程）
    #[test]
    fn m4_restart_app_spawn_failure_returns_error_without_exiting() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.6.0")?;
        // 1) 目标 exe 不存在时返回 APP_UPDATE_RESTART_FAILED
        fs::remove_file(&e.exe_path)?;
        let err = e.restart_app().unwrap_err();
        assert_eq!(err.error, "APP_UPDATE_RESTART_FAILED");
        assert_eq!(
            err.details
                .as_ref()
                .and_then(|d| d["releases_url"].as_str()),
            Some(RELEASES_PAGE_URL)
        );

        // 2) spawn_restarted_process 面对非法可执行文件时失败并返回 APP_UPDATE_RESTART_FAILED
        fs::write(&e.exe_path, b"NOT-A-VALID-PE-BINARY")?;
        let spawn_err = spawn_restarted_process(&e.exe_path, std::process::id()).unwrap_err();
        assert_eq!(spawn_err.error, "APP_UPDATE_RESTART_FAILED");
        assert!(spawn_err
            .details
            .as_ref()
            .and_then(|d| d["exe_path"].as_str())
            .is_some());
        Ok(())
    }

    /// M4/S7：闪退排查进行中禁止回退、损坏的备份 `settings.json` 前置拦截、成功后标记 `must_restart_immediately`
    #[test]
    fn m4_rollback_blocked_by_bisect_and_corrupt_backup_settings() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
        let v15 = b"EXE-V1.5.0".to_vec();
        let v16 = b"EXE-V1.6.0".to_vec();
        fs::write(&e.exe_path, &v15)?;
        e.update_settings(UpdateSettingsRequest {
            default_new_mod_category: Some("[1]原分类".to_owned()),
            ..Default::default()
        })?;
        stage_ready_release(&mut e, "1.6.0", &v16)?;
        e.apply_app_update()?;

        // 1) 写入活跃闪退排查会话 -> bisect_active=true，rollback_app_update 返回 APP_UPDATE_ROLLBACK_BISECT_ACTIVE
        e.db.put("bisect", "current", &json!({ "id": "bisect_1" }))?;
        let st = e.get_app_update_status()?;
        assert!(st.bisect_active);
        assert!(!st.must_restart_immediately);
        let bisect_err = e.rollback_app_update().unwrap_err();
        assert_eq!(bisect_err.error, "APP_UPDATE_ROLLBACK_BISECT_ACTIVE");
        assert_eq!(fs::read(&e.exe_path)?, v16, "被闪退排查拦住后不得改动 exe");

        // 2) 结束闪退排查，破坏备份里的 settings.json -> 前置校验直接拦截返回 APP_UPDATE_BACKUP_MISSING
        e.db.del("bisect", "current")?;
        let backup_settings = e.root.join(BACKUP_DIR_NAME).join("settings.json");
        let valid_backup_settings = fs::read(&backup_settings)?;
        fs::write(&backup_settings, b"{not valid json!!!")?;
        let bad_settings_err = e.rollback_app_update().unwrap_err();
        assert_eq!(bad_settings_err.error, "APP_UPDATE_BACKUP_MISSING");
        assert_eq!(
            fs::read(&e.exe_path)?,
            v16,
            "备份 settings 损坏时不得动 exe"
        );
        assert!(old_exe_path(&e.exe_path).is_file());

        // 3) 恢复有效备份 settings.json 后回退成功，返回 must_restart_immediately=true
        fs::write(&backup_settings, &valid_backup_settings)?;
        let rb = e.rollback_app_update()?;
        assert!(rb.must_restart_immediately);
        assert!(rb.status.must_restart_immediately);
        assert_eq!(rb.status.restart_reason.as_deref(), Some("rollback"));
        assert!(!fs::read_dir(&e.root)?
            .flatten()
            .any(|p| txt(p.file_name()).starts_with(ROLLBACK_RESCUE_PREFIX)));
        assert_eq!(fs::read(&e.exe_path)?, v15);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn m4_rollback_locked_first_step_and_rescue_survives_cleanup() -> AppResult<()> {
        use std::os::windows::fs::OpenOptionsExt;
        for lock_exe in [false, true] {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            fs::write(&e.exe_path, b"v15")?;
            e.update_settings(UpdateSettingsRequest {
                default_new_mod_category: Some("[1]旧".into()),
                ..Default::default()
            })?;
            stage_ready_release(&mut e, "1.6.0", b"v16")?;
            e.apply_app_update()?;
            e.db.put("suite_notes", "uid:Rescue", &"回退前")?;
            let held = Arc::new(Mutex::new(Vec::new()));
            let db_lock = held.clone();
            *e.app_update_ctl
                .test_hook_before_rollback_settings
                .lock()
                .unwrap() = Some(Box::new(move |_, dir| {
                let f = fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(dir.join("manager.db"))?;
                db_lock.lock().unwrap().push(f);
                Err(AppError::new("IO_ERROR", "模拟回退设置写入失败"))
            }));
            if lock_exe {
                let exe_lock = held.clone();
                *e.app_update_ctl
                    .test_hook_before_rollback_exe_revert
                    .lock()
                    .unwrap() = Some(Box::new(move |exe, _| {
                    let f = fs::OpenOptions::new()
                        .read(true)
                        .share_mode(0)
                        .open(exe)
                        .unwrap();
                    exe_lock.lock().unwrap().push(f);
                }));
            }
            let err = e.rollback_app_update().unwrap_err();
            held.lock().unwrap().clear();
            let details = err.details.unwrap();
            if lock_exe {
                assert_eq!(err.error, "APP_UPDATE_SWAP_BROKEN");
                let steps = details["rename_steps"].as_array().unwrap();
                assert_eq!(steps.len(), 2);
                assert_eq!(steps[0]["from_filename"], path_filename(&e.exe_path));
                assert_eq!(
                    steps[1]["from_filename"],
                    path_filename(&rolled_back_exe_path(&e.exe_path))
                );
                assert_eq!(steps[1]["to_filename"], path_filename(&e.exe_path));
                assert_eq!(fs::read(&e.exe_path)?, b"v15");
                assert_eq!(fs::read(rolled_back_exe_path(&e.exe_path))?, b"v16");
                cleanup_app_update_remnants(&e.exe_path, &e.root);
                // 按提示实际操作，两步均不得覆盖已有文件。
                for step in steps {
                    let from = step["from_filename"].as_str().unwrap();
                    let to = step["to_filename"].as_str().unwrap();
                    assert!(err.message.contains(from) && err.message.contains(to));
                    let dir = e.exe_path.parent().unwrap();
                    assert!(!dir.join(to).exists());
                    fs::rename(dir.join(from), dir.join(to))?;
                }
            } else {
                assert_eq!(err.error, "IO_ERROR");
            }
            assert_eq!(fs::read(&e.exe_path)?, b"v16");
            let path = details["guard_dir"].as_str().unwrap();
            assert!(err.message.contains(path));
            let rescue = Path::new(path);
            assert!(path_filename(rescue).starts_with(ROLLBACK_RESCUE_PREFIX));
            cleanup_app_update_remnants(&e.exe_path, &e.root);
            assert!(rescue.join("settings.json").is_file());
            let db = rusqlite::Connection::open_with_flags(
                rescue.join("manager.db"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let note: String = db.query_row(
                "SELECT body FROM suite_notes WHERE id='uid:Rescue'",
                [],
                |row| row.get(0),
            )?;
            assert!(note.contains("回退前"));
        }
        Ok(())
    }

    /// M4 失败注入：`rollback_app_update` 在数据库已还原、写 `settings.json` 失败时，exe + 数据库 + settings.json 三者一并恢复
    #[test]
    fn m4_rollback_mid_failure_restores_exe_db_and_settings_together() -> AppResult<()> {
        let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
        let v15 = b"EXE-V1.5-ORIG".to_vec();
        let v16 = b"EXE-V1.6-NEW".to_vec();
        fs::write(&e.exe_path, &v15)?;
        e.update_settings(UpdateSettingsRequest {
            default_new_mod_category: Some("[1]v15旧分类".to_owned()),
            ..Default::default()
        })?;
        e.db.put("suite_notes", "uid:Test", &"v15旧笔记".to_owned())?;

        stage_ready_release(&mut e, "1.6.0", &v16)?;
        e.apply_app_update()?;

        // 在 v1.6 状态写入新表、新笔记与新设置
        e.db.0.execute_batch(
            "CREATE TABLE v16_guard_check(id TEXT PRIMARY KEY, val TEXT NOT NULL); \
             INSERT INTO v16_guard_check VALUES ('k', 'must-survive');",
        )?;
        e.db.put("suite_notes", "uid:Test", &"v16新笔记".to_owned())?;
        e.update_settings(UpdateSettingsRequest {
            default_new_mod_category: Some("[9]v16新分类".to_owned()),
            ..Default::default()
        })?;

        // 注入 settings 写入前的故障（此时 restore_db_from_backup 已经把 v16_guard_check 删掉了）
        *e.app_update_ctl
            .test_hook_before_rollback_settings
            .lock()
            .unwrap() = Some(Box::new(|_live_settings, _guard_dir| {
            Err(AppError::new("IO_ERROR", "模拟写入 settings.json 失败"))
        }));

        let err = e.rollback_app_update().unwrap_err();
        assert_eq!(err.error, "IO_ERROR");

        // 核验：exe 恢复成 v1.6、.exe.old 仍为 v1.5、.rolled-back 不存在
        assert_eq!(fs::read(&e.exe_path)?, v16);
        assert_eq!(fs::read(old_exe_path(&e.exe_path))?, v15);
        assert!(!rolled_back_exe_path(&e.exe_path).exists());
        assert!(!fs::read_dir(&e.root)?
            .flatten()
            .any(|p| txt(p.file_name()).starts_with(ROLLBACK_RESCUE_PREFIX)));

        // 核验：数据库完整恢复回 v1.6（新建表与新笔记都在！）
        let val: String =
            e.db.0
                .query_row("SELECT val FROM v16_guard_check WHERE id = 'k'", [], |r| {
                    r.get(0)
                })?;
        assert_eq!(val, "must-survive");
        assert_eq!(
            e.db.get::<String>("suite_notes", "uid:Test")?.as_deref(),
            Some("v16新笔记")
        );

        // 核验：settings.json 与内存配置完整保持在 v1.6
        assert_eq!(e.get_settings()?.default_new_mod_category, "[9]v16新分类");
        let disk_cfg = config::Config::parse_bytes(&fs::read(e.root.join("settings.json"))?)
            .expect("settings.json 应可正常解析");
        assert_eq!(disk_cfg.public.default_new_mod_category, "[9]v16新分类");
        Ok(())
    }

    /// M4 & 小问题 #3（Windows 实机独占句柄测试）：
    /// 1) 杀软短暂锁住 ready.exe -> 退避重试自动恢复成功，清理 .exe.old.prev；
    /// 2) 杀软持续锁住 ready.exe -> 自愈成功，恢复原 .exe 与旧 .exe.old（不丢旧备份），返回 APP_UPDATE_FILE_LOCKED（绝不报目录不可写）；
    /// 3) 自愈阶段 .exe.old 也被锁住 -> 返回 APP_UPDATE_SWAP_BROKEN 并给出需手动改回的两个完整文件名，文案绝不说「已自动恢复」；
    /// 4) 回退失败且 revert_exe_swap 被锁住 -> 不吞错误，返回 APP_UPDATE_SWAP_BROKEN 且数据库已恢复。
    #[cfg(windows)]
    #[test]
    fn m4_windows_av_lock_retry_self_heal_and_swap_broken_injection() -> AppResult<()> {
        use std::os::windows::fs::OpenOptionsExt;

        // 子场景 1：ready.exe 被杀软以 FILE_SHARE_READ(1)（无 FILE_SHARE_DELETE）锁住 260ms 后释放 ->
        //           SHA-256 校验通过后 rename(ready -> exe) 命中 os error 32，经 5×150ms 重试自动成功并清理 .exe.old.prev
        {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            let v14_old = b"OLD-V1.4-BACKUP".to_vec();
            let v15_cur = b"CUR-V1.5-EXE".to_vec();
            let v16_new = b"NEW-V1.6-EXE".to_vec();
            fs::write(&e.exe_path, &v15_cur)?;
            fs::write(old_exe_path(&e.exe_path), &v14_old)?;
            let ready_path = stage_ready_release(&mut e, "1.6.0", &v16_new)?;

            let lock_file = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&ready_path)?;
            let releaser = thread::spawn(move || {
                thread::sleep(Duration::from_millis(260));
                drop(lock_file);
            });

            let applied = e.apply_app_update()?;
            releaser.join().unwrap();
            assert_eq!(applied.target_version, "1.6.0");
            assert_eq!(fs::read(&e.exe_path)?, v16_new);
            assert_eq!(fs::read(old_exe_path(&e.exe_path))?, v15_cur);
            assert!(!old_exe_prev_path(&e.exe_path).exists());
        }

        // 子场景 2：ready.exe 持续被杀软只读共享锁（禁止改名，os error 32）->
        //           exe -> .old 已执行后 ready -> exe 失败，自愈把 .old 改回 .exe、把 .old.prev 还原为 .old，返回 APP_UPDATE_FILE_LOCKED
        {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            let v14_old = b"OLD-V1.4-MUST-KEEP".to_vec();
            let v15_cur = b"CUR-V1.5-MUST-HEAL".to_vec();
            let v16_new = b"NEW-V1.6-LOCKED".to_vec();
            fs::write(&e.exe_path, &v15_cur)?;
            fs::write(old_exe_path(&e.exe_path), &v14_old)?;
            let ready_path = stage_ready_release(&mut e, "1.6.0", &v16_new)?;

            let _av_lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&ready_path)?;

            let err = e.apply_app_update().unwrap_err();
            assert_eq!(
                err.error, "APP_UPDATE_FILE_LOCKED",
                "Windows 改名共享冲突（os error 32）必须返回 APP_UPDATE_FILE_LOCKED，不能误报目录不可写"
            );
            assert_eq!(fs::read(&e.exe_path)?, v15_cur);
            assert_eq!(
                fs::read(old_exe_path(&e.exe_path))?,
                v14_old,
                "中途失败后旧 .exe.old 必须从 .exe.old.prev 完整还原"
            );
            assert!(!old_exe_prev_path(&e.exe_path).exists());
        }

        // 子场景 2b：ready.exe 持续被完全独占锁（share_mode=0，连前置 SHA-256 读取都命中 os error 32）-> 同样归类为 APP_UPDATE_FILE_LOCKED
        {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            let v15_cur = b"CUR-V1.5-UNTOUCHED".to_vec();
            let v16_new = b"NEW-V1.6-EXCL".to_vec();
            fs::write(&e.exe_path, &v15_cur)?;
            let ready_path = stage_ready_release(&mut e, "1.6.0", &v16_new)?;

            let _excl_lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&ready_path)?;

            let err = e.apply_app_update().unwrap_err();
            assert_eq!(err.error, "APP_UPDATE_FILE_LOCKED");
            assert_eq!(fs::read(&e.exe_path)?, v15_cur);
        }

        // 子场景 3：ready.exe（share_mode=1）与自愈目标 .exe.old（share_mode=0）同时被锁 -> 返回 APP_UPDATE_SWAP_BROKEN，给出两个完整文件名且绝不谎称已恢复
        {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            let v14_old = b"OLD-V1.4-PREV".to_vec();
            let v15_cur = b"CUR-V1.5-NOW-IN-OLD".to_vec();
            let v16_new = b"NEW-V1.6-LOCKED".to_vec();
            fs::write(&e.exe_path, &v15_cur)?;
            fs::write(old_exe_path(&e.exe_path), &v14_old)?;
            let ready_path = stage_ready_release(&mut e, "1.6.0", &v16_new)?;

            let _ready_lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&ready_path)?;
            let held_old_lock: Arc<Mutex<Option<fs::File>>> = Arc::new(Mutex::new(None));
            let holder = held_old_lock.clone();
            *e.app_update_ctl.test_hook_before_ready_swap.lock().unwrap() =
                Some(Box::new(move |_exe, old_p| {
                    let f = fs::OpenOptions::new()
                        .read(true)
                        .share_mode(0)
                        .open(old_p)
                        .expect("锁住刚改名好的 .exe.old");
                    *holder.lock().unwrap() = Some(f);
                }));

            let err = e.apply_app_update().unwrap_err();
            // 先释放句柄再做文件读取核验
            drop(held_old_lock.lock().unwrap().take());

            assert_eq!(err.error, "APP_UPDATE_SWAP_BROKEN");
            assert!(
                !err.message.contains("已自动恢复"),
                "自愈失败时绝不能说已自动恢复: {}",
                err.message
            );
            let details = err
                .details
                .expect("APP_UPDATE_SWAP_BROKEN 必须携带 details");
            let expected_from = path_filename(&old_exe_path(&e.exe_path));
            let expected_to = path_filename(&e.exe_path);
            assert_eq!(
                details["from_filename"].as_str(),
                Some(expected_from.as_str())
            );
            assert_eq!(details["to_filename"].as_str(), Some(expected_to.as_str()));
            assert!(details["from_path"].as_str().is_some());
            assert!(details["to_path"].as_str().is_some());
            assert!(err.message.contains(&expected_from) && err.message.contains(&expected_to));
            assert_eq!(
                fs::read(old_exe_path(&e.exe_path))?,
                v15_cur,
                "自愈失败时绝不能用 .old.prev 覆盖正保存着当前主程序的 .old"
            );
        }

        // 子场景 4：回退中途 settings 失败，且 revert_exe_swap 换回 .rolled-back 时也被 Windows 独占锁 -> 返回 APP_UPDATE_SWAP_BROKEN
        {
            let (_tmp, mut e) = app_update_sandbox("1.5.0")?;
            let v15 = b"EXE-V1.5".to_vec();
            let v16 = b"EXE-V1.6".to_vec();
            fs::write(&e.exe_path, &v15)?;
            e.update_settings(UpdateSettingsRequest {
                default_new_mod_category: Some("[1]旧".to_owned()),
                ..Default::default()
            })?;
            stage_ready_release(&mut e, "1.6.0", &v16)?;
            e.apply_app_update()?;
            e.db.put("suite_notes", "uid:RB", &"v16保留".to_owned())?;

            *e.app_update_ctl
                .test_hook_before_rollback_settings
                .lock()
                .unwrap() = Some(Box::new(|_, _| {
                Err(AppError::new("IO_ERROR", "模拟回退写 settings 失败"))
            }));

            let held_rb_lock: Arc<Mutex<Option<fs::File>>> = Arc::new(Mutex::new(None));
            let holder = held_rb_lock.clone();
            *e.app_update_ctl
                .test_hook_before_rollback_exe_revert
                .lock()
                .unwrap() = Some(Box::new(move |_exe, rb_p| {
                let f = fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(rb_p)
                    .expect("锁住 .exe.rolled-back");
                *holder.lock().unwrap() = Some(f);
            }));

            let err = e.rollback_app_update().unwrap_err();
            drop(held_rb_lock.lock().unwrap().take());

            assert_eq!(err.error, "APP_UPDATE_SWAP_BROKEN");
            let details = err.details.expect("rollback revert 失败必须携带 details");
            let expected_from = path_filename(&rolled_back_exe_path(&e.exe_path));
            let expected_to = path_filename(&e.exe_path);
            assert_eq!(
                details["from_filename"].as_str(),
                Some(expected_from.as_str())
            );
            assert_eq!(details["to_filename"].as_str(), Some(expected_to.as_str()));
            // 数据库仍已被成功恢复到 v1.6 状态
            assert_eq!(
                e.db.get::<String>("suite_notes", "uid:RB")?.as_deref(),
                Some("v16保留")
            );
        }

        Ok(())
    }
}
