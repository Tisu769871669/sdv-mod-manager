# 星露谷模组管家 V1.6 · 管家自更新 + GitHub 自动构建完成报告

- **分支**：`Tisu769871669/sdv-v16-selfupdate`（基于 `origin/main` @ `eeecdf5d36b5b1d12acf8355fed6b6760598630f`）
- **交付范围**：GitHub CI 门禁工作流、GitHub 自动发版与分支试跑工作流、管家自更新 Rust 后端（8 个新增 IPC 命令 + 10 项专项单测）、`docs/IPC_CONTRACT.md` 第 S 节契约与前端交互建议、TypeScript 类型/桥接/有状态 Mock，以及云端真跑验证与本机隔离沙盒实测（前端界面按分工另派）。

---

## 1. GitHub Actions 运行链接、结果与试跑产物摘要

| 工作流 | 触发分支 / 提交 | 运行链接 | 结果与耗时 | 说明 |
| :--- | :--- | :--- | :--- | :--- |
| `CI`（首次试跑） | `Tisu769871669/sdv-v16-selfupdate` @ `c4ec9fa` | https://github.com/Tisu769871669/sdv-mod-manager/actions/runs/49965670240 | 失败（9m26s） | 前端构建、`e2e:smoke`、`cargo fmt`、`clippy`、`cargo test` 全部一次通过；末尾 C# 目录探测脚本在无 `E:` 盘的云端 Runner 上调用 `Join-Path "E:\..."` 抛驱动器不存在异常 |
| `CI`（修复后全绿） | `Tisu769871669/sdv-v16-selfupdate` @ `47d09a1` | https://github.com/Tisu769871669/sdv-mod-manager/actions/runs/49967160983 | **成功（全绿，10m30s）** | 改用 `[System.IO.Path]::Combine` 与 `[System.IO.File]::Exists` 后全步骤通过，无游戏 DLL 自动输出中文 `::notice::` 跳过说明并完成 Rust/npm 缓存归档 |
| `Release`（分支试跑模式） | `ci-release-dry-run/sdv-v16-selfupdate` @ `c4ec9fa` | https://github.com/Tisu769871669/sdv-mod-manager/actions/runs/49965671638 | **成功（全绿，9m16s）** | `build` 任务以 `contents: read` 只读权限编出单文件便携版并上传 `SDV-Mod-Manager-portable` Artifact；`release` 任务因非 `v*` Tag 自动跳过，**未打 Tag、未创建 Release** |

### 试跑便携版单文件产物（`SDV-Mod-Manager.exe`）实测参数
- **来源 Artifact**：`SDV-Mod-Manager-portable`（来自 `Release` 试跑 Run `#49965671638`）
- **文件大小**：`35,929,088` 字节（`34.26 MB`）
- **SHA-256**：`d40cad7c1816902d5ae088bcfe23fc63f445313314a7ed3bda0cf910d883931e`
- **内置特性核验**：带 `--features custom-protocol`（生产协议 `http://tauri.localhost/`），编译前已强校验 `src-tauri/resources/npc-look/manifest.json`、`src-tauri/resources/npc-look/SdvModManager.NpcLook.dll` 与 `src-tauri/resources/vanilla_keys.json` 完整非空并通过 `include_bytes!` 内嵌。

---

## 2. 具体实现清单（含相对路径 `文件:行号`）

### 2.1 CI 门禁工作流（`.github/workflows/ci.yml`）与 C# 无游戏 DLL 核查结论
- **C# 测试无游戏 DLL 核查结论**：
  - 本地通过 `dotnet test smapi-mod/NpcLook.sln -p:GamePath="C:\__no_stardew_in_ci__"` 实测确认：虽然 `smapi-mod/NpcLook.Tests/SdvModManager.NpcLook.Tests.csproj:17` 对 `StardewValley.GameData.dll` 与 `MonoGame.Framework.dll` 做了 `Condition="Exists(...)"` 条件引用，但它引用的主工程 `smapi-mod/NpcLook/SdvModManager.NpcLook.csproj:26` 依赖 `Pathoschild.Stardew.ModBuildConfig`（4.4.0），该 NuGet 构建目标在 MSBuild 评估期找不到星露谷游戏目录与 SMAPI 核心程序集时会在 `Pathoschild.Stardew.ModBuildConfig.targets(74,5)` 直接报错中断编译，无法在无游戏环境下编译任何测试类。
  - 按要求绝不提交游戏本体 DLL：`.github/workflows/ci.yml:162-197` 动态探测 `$env:STARDEW_GAME_PATH` 及常见 Steam 路径下的 `Stardew Valley.dll` 与 `StardewModdingAPI.dll`；存在时执行 `dotnet test smapi-mod/NpcLook.sln -p:GamePath="$gamePath"`（本机实测 24 项全过），标准 GitHub Runner 不存在游戏目录时打印清晰的中文 `::notice::` 日志说明原因并安全跳过。
- **CI 工作流结构**：
  - `.github/workflows/ci.yml:6-20`：触发器覆盖 `push`（`branches: ['**']`）、`pull_request`、`workflow_dispatch`；最小权限 `contents: read`；非 `main` 分支支持同分支并发自动取消旧任务。
  - `.github/workflows/ci.yml:37-51`：`windows-latest` 环境配置 Node.js 24（`cache: 'npm'`）、Rust stable（`rustfmt, clippy`）与 `Swatinem/rust-cache@v2`（`workspaces: "src-tauri -> target"`）。
  - `.github/workflows/ci.yml:54-141`：执行 `npm ci`、`npm run typecheck`、`npm run build`，校验 `dist/index.html` 已生成（满足 `scripts/build-portable.ps1:23` 与 `src-tauri/tauri.conf.json:10` `frontendDist: "../dist"` 编译前提）；自动定位 Runner 预装 Chrome 写入 `CHROME_PATH` 并运行 `npm run e2e:smoke`（失败时自动打印 `tests/e2e/last-smoke.json` 摘要）。
  - `.github/workflows/ci.yml:143-160`：执行 `cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked`。

### 2.2 自动发版与试跑工作流（`.github/workflows/release.yml`）
- **触发与最小权限隔离**：
  - `.github/workflows/release.yml:9-20`：支持 `push.tags: ['v*']`（正式发版）、`push.branches: ['ci-release-dry-run/**']`（分支合并前试跑）、`workflow_dispatch`（合入默认分支后手动试跑）。顶层与 `build` Job 均为 `permissions: contents: read`；仅在 `v*` Tag 触发的独立 `release` Job（`.github/workflows/release.yml:204-212`）开启 `permissions: contents: write`，全程仅用内置 `GITHUB_TOKEN`。
- **构建、资源与三方版本一致性强校验**：
  - `.github/workflows/release.yml:61-82`：构建前校验 `src-tauri/resources/npc-look/manifest.json`、`SdvModManager.NpcLook.dll`、`vanilla_keys.json` 全部存在且字节数大于 0。
  - `.github/workflows/release.yml:83-138`：核对 `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`（精确解析 `[package]` 节）、`package.json` 三处版本号一致；当 `github.ref_type == 'tag'` 时强制要求剥离前导 `v` 后的 Tag 版本与 `tauri.conf.json` 完全一致，不一致立即报错退出。
  - `.github/workflows/release.yml:145-203`：调用 `./scripts/build-portable.ps1 -OutDir dist-portable` 编译带 `custom-protocol` 的单文件 `SDV-Mod-Manager.exe`，计算小写 SHA-256 与字节大小写入 Step Summary 并上传 `SDV-Mod-Manager-portable` Artifact。
- **CHANGELOG 章节提取与正式 Release 发布**：
  - `.github/workflows/release.yml:222-351`：下载 Artifact 后二次复核 SHA-256 与字节数；按 `^## \[<version>\](?:\s*-.*)?$` 从 `CHANGELOG.md` 提取对应版本正文（剔除首尾空行与末尾分隔线 `---`，缺失或为空立即失败），末尾附上 `SDV-Mod-Manager.exe` 的 SHA-256，调用 `gh release create --verify-tag --notes-file --latest` 创建正式版并设为 Latest。

### 2.3 数据库迁移/WAL 核查与管家自更新后端（`src-tauri/src/app_update.rs` 等）
- **`db.rs` 迁移机制与实机 WAL 关键发现**：
  - 核查 `src-tauri/src/db.rs:73-109` 与 `src-tauri/src/update_flow.rs:965`：`manager.db` 无破坏性 `ALTER TABLE` 迁移，除 `fingerprints` 外全部采用 `CREATE TABLE IF NOT EXISTS <t>(id TEXT PRIMARY KEY, body TEXT NOT NULL)` 键值 JSON 表结构，配合 `serde` 默认字段具备良好的向后可读性；但未来版本若新增业务枚举值、新增表或改写配置，回退旧版程序时仍需连同数据库与 `settings.json` 一并还原才最稳妥。
  - **实机真实库关键发现**：只读检查本机正式版便携目录时发现，`manager.db` 主文件为 `7,241,728` 字节（7.24 MB），而活跃的 **`manager.db-wal` 高达 `8,104,072` 字节（8.10 MB）**！若在连接打开状态下直接用 `fs::copy("manager.db")` 备份，会丢失全部未 checkpoint 的 WAL 数据甚至产生损坏快照。因此后端采用 SQLite 原生 `VACUUM INTO ?1` 在线生成完整合并 WAL 帧后的独立单文件快照，回退时通过 `ATTACH DATABASE` 在单笔 `IMMEDIATE` 事务内完成全表结构与行级还原并执行 `PRAGMA wal_checkpoint(TRUNCATE)`，彻底规避 Windows 文件句柄占用与 WAL 丢帧问题。
- **后端核心模块（`src-tauri/src/app_update.rs`）**：
  - `src-tauri/src/app_update.rs:67-209`：零外部依赖的 FIPS 180-4 增量流式 `Sha256Hasher` 与 64KB 缓冲 `sha256_file`（无需改动 `Cargo.toml` / `Cargo.lock`，完全兼容 `--locked` 构建）。
  - `src-tauri/src/app_update.rs:215-238`：`AppUpdateController`（跨 `Engine::session` 共享原子下载态、取消标志、`tokio::sync::Notify` 异步唤醒器与待重启态）。
  - `src-tauri/src/app_update.rs:263-369`：运行 exe 路径后缀规范化、启动残留清理 `cleanup_app_update_remnants`（自动清理 `.exe.rolled-back` 与中断的 `.part`，严格保留 `.exe.old` 与 `data/app_update_backup/` 供升级重启后回退）、基于 `deps::newer` 的 SemVer 2.0 比较及 `sha256:` 摘要校验。
  - `src-tauri/src/app_update.rs:759-857`：`get_app_update_status`（零网络本地快照）与 `check_app_update`（匿名请求 `https://api.github.com/repos/Tisu769871669/sdv-mod-manager/releases/latest`，严禁携带用户 `github_token`，复用 `self.http` / `Redirects::Api`；`force=false` 时执行 6 小时 = 21,600 秒 SQLite 节流；发现未跳过新版时广播 `app_update_progress` `phase="available"`；403/429 映射 `APP_UPDATE_RATE_LIMITED` 并附 `releases_url`）。
  - `src-tauri/src/app_update.rs:860-1364`：`download_app_update` 与 `cancel_app_update_download`（前置写权限探测拦截只读目录 `APP_UPDATE_DIR_NOT_WRITABLE`；`tokio::select!` 流式下载并按 100ms/256KB 推送 `app_update_progress`，支持零阻塞即时取消并删除 `.part`；下载完毕 `sync_all()` 后强制比对 SHA-256，不一致立即删除临时文件并返回 `APP_UPDATE_CHECKSUM_MISMATCH`）。
  - `src-tauri/src/app_update.rs:1367-1624`：`apply_app_update`（游戏运行中返回 `GAME_RUNNING`；替换前二次复核待替换包 SHA-256；`VACUUM INTO` 备份 `manager.db` + 备份 `settings.json` 与 `backup_meta.json` 至 `data/app_update_backup/`；运行中 `SDV-Mod-Manager.exe` 改名为 `SDV-Mod-Manager.exe.old`，新包移入原名，异常分支自动逆向回滚自愈）。
  - `src-tauri/src/app_update.rs:1627-1793`：`rollback_app_update`（游戏运行中拒绝；校验 `.exe.old` 与备份库 `PRAGMA integrity_check`；换回 `.exe.old` 并通过 `restore_db_from_backup` 单事务还原全库表/行与 `settings.json`）。
  - `src-tauri/src/app_update.rs:1796-1840`：`skip_app_update_version`（跳过或恢复版本提醒）与 `restart_app`（截断刷盘 WAL，延迟 120ms 调用 `tauri_plugin_single_instance::destroy` 释放单实例命名互斥锁后拉起新进程并退出）。
  - `src-tauri/src/app_update.rs:1845-2844`：10 项完整单元测试（覆盖 NIST 标准向量流式哈希、SemVer 预发布与元数据比较、6 小时节流与强制刷新、跳过版本生命周期、摘要缺失/不匹配自动删临时文件、并发流式下载中途取消、游戏运行拦截、`VACUUM INTO` 备份替换与跨表结构变更全量回退、只读目录拦截、调度互斥）。
- **引擎注册与并发调度**：
  - `src-tauri/src/lib.rs:20,248-249,283-291,318,540-547,575-600,717-725`：挂载 `app_update` 模块、注册 S 节 8 个 Tauri 命令，并在应用启动完成后延迟 3 秒后台静默执行一次 `check_app_update({ force: false })`（命中 6 小时缓存零网络开销，离线静默忽略错误）。
  - `src-tauri/src/scheduler.rs:32,76,101-103,150-151,225-226,294-301,325-326`：更新全量命令数校验至 `123`；将 `get_app_update_status` 设为只读、`cancel_app_update_download` / `skip_app_update_version` / `restart_app` 设为非追踪本地命令（确保流式下载释放 `Engine` 锁期间取消指令能零阻塞穿透执行）、`check_app_update` / `download_app_update` 设为网络任务、`apply_app_update` / `rollback_app_update` 设为独占追踪任务并与设置/模组变更冲突互斥。
  - `src-tauri/src/tests.rs:771-843`：同步契约注册测试至 `123` 个命令及 S 节专属错误码断言。

### 2.4 IPC 契约第 S 节、类型、桥接与 Mock
- `docs/IPC_CONTRACT.md:1,39,61,70,824-1091`：新增完整第 S 节（8 个命令签名、安全细则、`app_update_progress` 事件规范、10 个错误码约定、示例 JSON、TypeScript 类型定义，以及 `S.5 写给前端的界面与交互建议` 涵盖设置页版本与回退卡片、底部状态条胶囊提醒、更新说明弹窗、下载进度条与取消、游戏运行拦截与重启提示、异常「打开下载页」大白话兜底）。
- `src-tauri/src/models.rs:3072-3225` 与 `src/lib/ipc-types.ts:67,2607-2704`：1:1 `snake_case` 对齐新增 `AppUpdateReleaseInfo`、`AppUpdateStatus`、`CheckAppUpdateRequest`、`DownloadAppUpdateRequest`、`AppUpdateDownloadResult`、`AppUpdateApplyResult`、`AppUpdateRollbackResult`、`SkipAppUpdateRequest` 及 `"app_update_progress"` 事件类型。
- `src/lib/tauri-bridge.ts:165-171,515-531`：导出 `api.getAppUpdateStatus`、`api.checkAppUpdate`、`api.downloadAppUpdate`、`api.cancelAppUpdateDownload`、`api.applyAppUpdate`、`api.rollbackAppUpdate`、`api.skipAppUpdateVersion`、`api.restartApp`。
- `src/lib/labels.ts:178,197-203`：补齐 `EVENT_LABEL.app_update_progress` 与 S 节错误码中文默认提示。
- `src/lib/mock-backend.ts:392-415,782-819,4444-4746`：实现完整有状态自更新 Mock（支持 6 小时节流、分步流式进度推送、中途取消、游戏运行拦截、设置快照备份与回退、模拟重启版本切换，以及供后续前端 E2E 切换断网/限流/校验失败/目录只读场景的 `mock_v16_app_update` 辅助命令）。

---

## 3. 本机隔离沙盒两轮真实数据实测结果

严格遵守安全红线：全程在 `%TEMP%` 独立短路径沙盒内基于正式版 `data\` 的 `robocopy` 副本操作，未读取或打印 `settings.json` 中的任何密钥，未改动玩家真实 `Mods`、`Saves` 与正式版目录。

### 3.1 沙盒实测一：GitHub Actions 试跑产物只读启动核验
1. 将 Run `#49965671638` 下载的 `SDV-Mod-Manager.exe`（`35,929,088` 字节，SHA-256 `d40cad7c1816902d5ae088bcfe23fc63f445313314a7ed3bda0cf910d883931e`）放入临时沙盒目录，并用 `robocopy` 拷入正式版 `data\` 副本。
2. 启动该沙盒进程并通过 `orca computer` 按精确 PID 读取 WebView2 无障碍树：
   - 页面地址为 `http://tauri.localhost/`（确认 `custom-protocol` 内嵌前端资源生效）；
   - 展开侧栏后核验版本号文本为 **`1.5.0`**，与 `src-tauri/tauri.conf.json` 一致；
   - 首页完整打开并正常读取真实库副本统计：`可以开玩了，有 2 件事建议先处理。`、`我的农场：模组 392 · 已启用 360 · 已停用 32 · 占用空间 1.19 GB · 游戏 1.6.15 · SMAPI 4.5.2`。
3. 验证完毕立即关闭该沙盒进程并删除临时目录。

### 3.2 沙盒实测二：把试跑 exe 当作模拟「新版本」走完自更新与回退全流程
在全新临时沙盒中放入正式版 `SDV-Mod-Manager.exe` 副本（v1.5.0，`35,570,688` 字节，SHA-256 `3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168`）与正式版 `data\` 副本（含 `7,241,728` 字节 `manager.db` + `8,104,072` 字节 `manager.db-wal`，共 113 条汉化配对），启动本地回环 HTTP 服务（`127.0.0.1`）提供模拟 GitHub `/releases/latest` JSON（版本 `v1.6.0`，指向试跑编出的 `35,929,088` 字节 exe 及真实 `digest`），实测全链路数据如下：
1. **检查、节流与跳过**：
   - `check_app_update(force: true)`：耗时 **14 ms**，准确识别 `1.5.0 -> 1.6.0`（`has_update=true, should_prompt=true`），解析 `asset_size=35929088` 与 `sha256`；
   - `check_app_update(force: false)`：直接命中 6 小时 SQLite 缓存（`from_cache=true`，服务端请求计数保持为 1）；
   - `skip_app_update_version("1.6.0")`：`is_skipped=true, should_prompt=false`；清除跳过后立即恢复 `should_prompt=true`。
2. **流式下载与 SHA-256 核验**：
   - `download_app_update`：流式接收全部 `35,929,088` 字节并同步完成 FIPS 180-4 SHA-256 校验，总耗时 **919 ms**，期间推送 **89 条** `app_update_progress` 进度事件，摘要 `d40cad7c1816902d5ae088bcfe23fc63f445313314a7ed3bda0cf910d883931e` 完全匹配。
3. **游戏运行拦截、WAL 备份与原地替换**：
   - 模拟 `game_running = true` 时调用 `apply_app_update()` 被立即拦截并返回 `GAME_RUNNING`；
   - `game_running = false` 时执行 `apply_app_update()`：耗时 **3,126 ms**，`VACUUM INTO` 将 7.24 MB 主库与 8.10 MB 未落盘 WAL 帧完整合并为 **`7,462,912` 字节** 的一致性备份库 `data/app_update_backup/manager.db`，同时备份 `settings.json`，原 exe 改名为 `SDV-Mod-Manager.exe.old`（`35,570,688` 字节），新版试跑 exe 移入 `SDV-Mod-Manager.exe`（`35,929,088` 字节），返回 `pending_restart=true, can_rollback=true`。
4. **替换后启动验证**：
   - 实际拉起沙盒内替换后的新版 `SDV-Mod-Manager.exe`（PID 73892），通过 `orca computer` 核验首页与 `我的模组（392）` 正常渲染，且重启后磁盘上的 `SDV-Mod-Manager.exe.old` 与 `data/app_update_backup/manager.db` 完好保留。
5. **模拟新版写库后一键回退与回退后启动验证**：
   - 关闭新版进程，在沙盒 `manager.db` 中模拟新版写入新表 `v16_sandbox_mutation` 及临时笔记记录，随后调用 `rollback_app_update()`：耗时仅 **118 ms**，`SDV-Mod-Manager.exe` 精确换回 `35,570,688` 字节（SHA-256 恢复为 `3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168`），新表残留数 `0`，临时笔记残留 `None`，113 条汉化配对与 `settings.json` SHA-256 100% 恢复；
   - 再次实际拉起回退后的原版 `SDV-Mod-Manager.exe`（PID 81476），确认首页与 `我的模组（392）` 正常打开，随后关闭并彻底清理临时沙盒。
6. **正式版目录零改动校验**：
   - 实测前后对比正式版目录下 `SDV-Mod-Manager.exe`、`data/manager.db`、`data/manager.db-wal`、`data/settings.json` 的字节大小、`LastWriteTimeUtc`（精确到 100ns）与 SHA-256，四项指标 **100% 零变化**。

---

## 4. 本地质量门禁结果

- `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`：**通过**
- `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings`：**通过（0 警告）**
- `cargo test --manifest-path src-tauri/Cargo.toml --locked`：**通过（271 passed, 0 failed, 17 ignored）**
- `dotnet test smapi-mod/NpcLook.sln`（本机含游戏环境）：**通过（24 passed, 0 failed）**
- `npm run typecheck`：**通过**
- `npm run build`：**通过**
- `npm run e2e:smoke`：**通过（47 / 47 检查点全绿）**
- `npm run e2e`：**通过（44 / 44 业务流程全绿）**

---

## 5. `/swarm` 试点复盘与结论

1. **是否成功启用**：**成功启用**。当前 Orca 宿主下的 Antigravity 会话原生支持 `swarm` / `read_board` / `swarm_wait` 工具。
2. **拆分方式与文件防冲突效果**：
   - 按「先契约、后并行、再合流」拆为三步：
     1) **协调者（主 Agent）先行落地全部共享契约与类型文件**：`docs/IPC_CONTRACT.md`、`src-tauri/src/models.rs`、`src/lib/ipc-types.ts`、`src/lib/tauri-bridge.ts`、`src/lib/labels.ts`、`src/lib/mock-backend.ts`，并先跑通 `npm run build` 锁定类型真值；
     2) **并行派发两个 `workspace: "inherit"` 子 worker**（均运行在 `Gemini 4 Carbon (High)`）：
        - `ci-worker`：**只允许写** `.github/workflows/ci.yml` 与 `.github/workflows/release.yml`；
        - `backend-worker`：**只允许写** `src-tauri/src/app_update.rs`、`src-tauri/src/lib.rs`、`src-tauri/src/scheduler.rs`。
     3) **互相覆盖情况**：**0 次互相覆盖、0 次文件冲突**。甚至当 `backend-worker` 跑全量单测发现 `src-tauri/src/tests.rs:774` 有一处硬编码命令数断言 `115` 需要改到 `123` 时，也严格遵守了文件边界没有越界修改，而是在留言板请示协调者，由协调者在合流阶段统一更新。
3. **耗时与额度感受**：
   - **耗时**：`ci-worker` 约 **6.5 分钟**完成（含 YAML 解析与 17 段 PowerShell 脚本 AST 静态校验）；`backend-worker` 约 **17.5 分钟**完成（含 2,844 行 `app_update.rs` 编写、10 个异步/数据库单测与 `clippy`/`cargo test` 自测）。两者完全并行，相比单 Agent 串行写完工作流再写后端节省了约 6～7 分钟纯墙钟时间，且主 Agent 上下文保持极度清爽（省去了大量中间编译排错 token 堆积）。
   - **等待成本**：主 Agent 调用 `swarm_wait` 挂起期间不轮询、零 token 消耗，子 worker 发帖 `@coordinator` 即刻唤醒。
   - **额度消耗**：每个子 worker 拥有独立上下文，需各自读取一遍契约文件，总 token 消耗约为单 Agent 串行的 1.25～1.35 倍；在 Google AI Ultra 充裕额度下性价比很高。
4. **以后值不值得再用（明确建议）**：
   - **值得在「接口已定、文件集完全正交」的中大型任务中继续使用**（例如：先由主 Agent 写死 `IPC_CONTRACT.md` + `models.rs` + `ipc-types.ts`，再拆「纯后端新模块」「纯前端新页面」「CI/脚本/文档」并行推进）。
   - **不建议使用的场景**：小改动（1～2 个文件，写详尽 brief 的时间已超过直接改代码），或者多个子任务必须频繁修改同一批核心大文件（此时即使用 `workspace: "share"` 独立 worktree 也会在合流时付出额外的冲突解决成本）。

---

## 6. 拿不准与需要主人拍板的地方

1. **V1.6 首次正式自动发版的操作顺序**：
   - 本分支严守约束**未改 `1.5.0` 版本号、未打 Tag、未发 Release**。等 V1.6 四条线全部合入 `main` 并准备发版时，只需在一个发版提交里同步将 `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`package.json` 改为 `1.6.0`，并在 `CHANGELOG.md` 写好 `## [1.6.0] - YYYY-MM-DD` 章节，推送 `v1.6.0` Tag 即可由 `.github/workflows/release.yml` 全自动编出单文件 exe、校验版本、提取更新日志附 SHA-256 并发布 Latest Release。
   - 需要拍板：`release.yml` 目前将 Release 标题设为 Tag 名（如 `v1.6.0`，与现有 `v1.5.0` Release 风格完全一致）；若希望标题带中文前缀（如 `星露谷模组管家 v1.6.0`），只需改 `.github/workflows/release.yml:346` 一行参数即可。
2. **启动后自动检查的延迟秒数与开关**：
   - 目前在 `src-tauri/src/lib.rs:593` 设为窗口启动完成后延迟 **3 秒**后台静默调用 `check_app_update({ force: false })`（6 小时内最多联网 1 次，断网静默忽略不报错），确保不抢占启动冷扫盘 I/O。需确认是否需要在「设置」里额外提供一个「启动时自动检查管家更新」的关闭开关（默认开），还是保持当前每 6 小时静默检查 +「跳过这个版本」即可。
3. **「回到上一版」对升级后新装模组记录的边界提示**：
   - `rollback_app_update` 会将 `data/manager.db` 与 `data/settings.json` 完整还原到升级前 `VACUUM INTO` 快照（不动玩家 `Mods/` 目录和星露谷 `Saves/` 存档）。若玩家在升级新版后曾用新版管家卸载/安装过模组，再点「回到上一版」，`Mods/` 物理目录会保持最新状态（下次启动旧版重新扫描即可识别），但升级后新产生的「后悔药」记录与新建方案会回到升级前。已在 `docs/IPC_CONTRACT.md` S.5 建议前端在点击「回到上一版」前用一句大白话二次确认告知玩家；需确认是否满意这一交互口径。
