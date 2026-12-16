# SDV Mod Manager — 系统架构设计 (Rust + Tauri v2)

> 本文最初写于 M0 阶段，设计原则至今有效；目录与模块清单已同步到 V1.3.1。各版本的功能变化见 [CHANGELOG.md](../CHANGELOG.md)。

## 1. 设计原则与硬红线

面向重度 445+ Mod《星露谷物语》（1.6.15 / SMAPI 4.5.2）中文玩家，全面替代 Stardrop、SDVModTool 与手工翻 SMAPI 日志：

1. **性能优先（Pure Rust Core）**：
   - 废弃本地 HTTP Web 服务与 Python 解释器；使用 `jwalk` + `rayon` 多线程并行遍历 `Mods/`，零拷贝容错 JSONC 剥离解析 `manifest.json` / `i18n/*.json`，配合 `(path, mtime, size)` 增量指纹缓存实现百毫秒～秒级扫描。
   - 使用 `tokio` + `reqwest`（Windows 原生 SChannel `native-tls` + `system-proxy` + HTTP/2 连接复用）并发查询 SMAPI v3.0、GitHub Releases 与 Nexus GraphQL v2。
2. **真·单文件绿色便携（Portable First）**：
   - 运行时通过 `std::env::current_exe()` 解析便携根目录：
     - 生产运行（便携 `.exe`）：数据目录固定为 `<exe_dir>/data/`（若存在同级 `portable.mode` 或非 `target/debug` 路径）。
     - 开发调试（`cargo run` / `tauri dev`，位于 `src-tauri/target/...`）：自动落至仓库根 `./data/`（可通过环境变量 `SDV_MM_DATA_DIR` 覆盖，方便单测与沙箱测试隔离！）。
   - 目录结构：
     ```text
     SDV-Mod-Manager/
     ├── SDV-Mod-Manager.exe     # 单文件便携可执行程序
     └── data/
         ├── settings.json       # 本地配置与凭据（明文 JSON，不入库、前端绝不回显明文 Key）
         ├── manager.db          # SQLite WAL（扫描缓存、配对、标签、Profiles、事务日志）
         ├── staging/            # 暂存压缩包与拆解分析区
         ├── backups/            # 安装/更新前的旧文件备份与 config.json 轮转备份（backups/configs/）
         ├── vault/              # 命名里程碑快照（全量 i18n + config + manifest）
         ├── trash/              # 软卸载回收站（支持一键还原）
         ├── save_backups/       # 星露谷存档备份（含启动前自动备份）
         ├── thumbnails/         # N 网封面缩略图离线缓存
         └── glossary.json       # （可选）玩家自定义的星露谷术语表
     ```
   - 管家自身数据零 `%AppData%` 写入（WebView2 运行时会在 `%LOCALAPPDATA%\<identifier>` 下保存浏览器缓存）；唯一可选注册表动作是用户主动触发的 `HKCU\Software\Classes\nxm` 协议注册（指向当前 `.exe` 路径），并支持一键完整卸载。
3. **SMAPI 原生 `.` 前缀原地禁用（铁律）**：
   - 禁用某个 Mod 组件目录时，仅对**该组件目录自身 basename** 加前缀 `.`（如 `[1]前置/Clear Glasses` → `[1]前置/.Clear Glasses`）；启用时去掉前缀 `.`。
   - **绝不移动父级中文分类文件夹**，绝不使用跨盘符号链接，100% 保持原目录可读性与零拷贝瞬时切换。
   - **扫描器必须同时扫描启用与 `.`-前缀禁用的 Mod 目录**（跳过 `Mods/.cache` 等非 Mod 内部目录），在模型中准确标记 `enabled: bool` 与 `enabled_state: "enabled" | "disabled" | "partial"`。
4. **安全与可回滚红线**：
   - 任何写 `Mods/` 或恢复存档的操作前，必须检测 `StardewModdingAPI.exe` / `Stardew Valley.exe` 进程，运行中拒绝写入并返回 `GAME_RUNNING` 错误。
   - 任何归档解压（`.zip` / `.7z` / `.rar`）强制执行路径穿越（Zip Slip）校验与禁符号链接逃逸；自动拆平单层嵌套包裹目录（如 `Better Junimos/Better Junimos/manifest.json`）。
   - 所有对外 API 严守合规（SMAPI v3.0 / Nexus GraphQL v2 公开接口 / Nexus REST v1 官方 Key 或 `nxm://` / GitHub Releases API），零反爬绕过。
   - 所有时间戳统一存 ISO-8601 UTC，前端统一按**北京时间（Asia/Shanghai, UTC+8）**格式化展示。

---

## 2. 仓库目录

```text
sdv-mod-manager/
├── README.md / CHANGELOG.md / LICENSE
├── docs/
│   ├── ARCHITECTURE.md            # 架构设计（本文）
│   ├── IPC_CONTRACT.md            # 前后端 IPC 契约唯一真相源（112 个命令）
│   └── screenshots/               # README 用截图（演示数据）
├── tests/
│   ├── e2e/                       # Playwright：flows（关键流程）/ smoke（功能清单）/ layout（多分辨率布局回归）
│   └── fixtures/                  # 脱敏模组边界样本、录制的 smapi.io / Nexus 响应、SMAPI 4.x 日志样本
├── scripts/
│   ├── build-portable.ps1         # Windows 便携单 exe 构建脚本
│   └── build-npclook.ps1          # 编译内置 SMAPI 模组并把 dll / manifest 复制到 src-tauri/resources/npc-look/
├── smapi-mod/                     # 内置 SMAPI 模组「NPC 外观选择」（C#，net6.0）：读 looks.json / choices.json，往 Data/Characters 插 Appearance，F6 热切换
├── package.json / tsconfig.json / vite.config.ts / index.html
├── src/                           # React 19 + TS + Tailwind v4 桌面 UI
│   ├── next/                      # 外壳（侧栏 / 顶栏 / 状态栏）、首页、我的模组、Ctrl+K 命令面板、新手引导
│   ├── pages/                     # 角色图鉴 / 发现新模组 / 更新与安装 / 问题修复 / 玩法方案与存档 / 汉化中心 / 后悔药 / 设置
│   ├── components/                # 详情抽屉、日志医生、前置安装、更新流组件（update-flow/）等
│   ├── lib/
│   │   ├── ipc-types.ts           # 强类型 IPC 类型（严格对齐 IPC_CONTRACT.md）
│   │   ├── tauri-bridge.ts        # Tauri v2 invoke/listen 桥接 + 纯浏览器 Mock 回退
│   │   └── mock-*.ts              # 浏览器预览用 mock 后端与演示数据（仅 DEV 构建包含）
│   └── styles/                    # 设计令牌
└── src-tauri/                     # 纯 Rust + Tauri v2 引擎
    ├── Cargo.toml / tauri.conf.json / build.rs / capabilities/ / icons/
    └── src/
        ├── main.rs                # Windows 子系统入口（零黑框）
        ├── lib.rs                 # Tauri Builder、插件注册、single-instance nxm:// 路由、全部 invoke 绑定
        ├── scheduler.rs           # IPC 任务调度：只读 / 网络 / 写 Mods 分类、互斥与快照合并
        ├── models.rs              # 全部 Serde IPC 模型（与 src/lib/ipc-types.ts 1:1 严格对齐）
        ├── error.rs               # 结构化 AppError（序列化为 { error, message, details }）
        ├── config.rs              # 便携路径解析、Steam/VDF/Saves/SMAPI/Stardrop 自动探测、脱敏设置
        ├── db.rs                  # SQLite WAL 建表、扫描缓存、标签、配对、Profiles、任务/回收站持久化
        ├── http.rs                # reqwest 客户端与按来源限制的重定向策略
        ├── jsonc.rs               # 容错 JSONC 解析（去注释与尾逗号、兼容 BOM、GBK 兜底）
        ├── scanner.rs             # jwalk + rayon 并发扫描启用+禁用 Mod、UpdateKeys 归一化、Suite 分组、汉化识别
        ├── catalog.rs             # 资产库查询、筛选与总览计数
        ├── deps.rs                # 依赖图、缺失/版本不足/重复 UniqueID/孤儿汉化检测、禁用级联影响
        ├── smapi_log.rs           # SMAPI 日志解析、日志医生规则库、日志脱敏与上传
        ├── compat.rs              # SMAPI 官方兼容状态规范化与中文大白话说明
        ├── prereq.rs              # 缺前置解析（smapi.io + Nexus modRequirements 递归）与一键安装
        ├── ops.rs                 # 游戏进程锁、`.` 前缀原子启停、目录移动、软卸载/回收站、事务回滚
        ├── recovery.rs            # 安装 / 撤销移动记录预写与启动恢复
        ├── profiles.rs            # Profiles 最小差分切换、Saves 扫描与备份还原、一键启动 SMAPI
        ├── options.rs             # 互斥单选组与 Content Patcher 互斥候选识别、建档向导
        ├── smapi_client.rs        # SMAPI v3.0 批量查更新 + 扩展元数据
        ├── nexus_client.rs        # Nexus GraphQL v2（元数据/文件列表/汉化发现）+ REST v1
        ├── nexus_bundle.rs        # N 网搜索、本体 + 汉化组合下载
        ├── github_client.rs       # GitHub Releases 查更新与资产下载
        ├── nxm.rs                 # nxm:// 解析、Windows HKCU 注册表开关、单实例接管入队
        ├── staging.rs             # 压缩包导入、自动拆平、角色识别、直改中文丢失比对
        ├── installer.rs           # 事务安装引擎（备份、保留 config.json 与运行数据、i18n 合并、回滚）
        ├── update_flow.rs         # 一键下载并更新、合集汉化包拆分、措辞差异采用、免费账号队列追踪
        ├── i18n_engine.rs         # Vault 里程碑快照、i18n 差异与编辑、占位符保护的增量机翻
        ├── sdv_glossary.rs        # 星露谷术语检索（内置 + 本地已有汉化 + data/glossary.json）
        ├── summaries.rs           # 模组简介批量同步与翻译
        ├── changelog.rs           # 三源更新内容聚合与翻译
        ├── preview.rs / visual.rs # 美化素材预览、画风对比、模组简介页、封面头像、config.json 编辑
        ├── npc.rs                 # 角色图鉴：NPC 识别、7 类改动归类、冲突与生效推测、XNB 原版立绘解码
        ├── npc_look.rs            # 角色换装：生成内置模组读的 looks.json、维护 choices.json、内置模组事务安装/更新/停用
        ├── crash.rs               # 闪退识别：退出码 + ErrorLogs/SMAPI-crash.txt + SMAPI-latest.txt 结尾 + 运行时长 → 正常/闪退/说不准（纯函数）
        └── bisect.rs              # 闪退二分排查：状态机（第一半/第二半/确认）+ 依赖闭包 + SQLite 快照可续 + 存档备份与改动检测
```

---

## 3. 核心算法继承清单（来自 445 Mod 实机验证）

1. **脏 `UpdateKeys` 归一化**：
   - `Nexus:-1` / `-1` / `Nexus:null` / `""` → `is_subordinate = true`，继承所属 Suite 主组件更新状态。
   - `Nexus: 20599` → `Nexus:20599`；裸数字 `"35049"` 或 JSON 整型 `27560` → `Nexus:35049` / `Nexus:27560`。
   - `Nexus:???` / `Nexus:????` → 查内置权威映射表（含 `FlashShifter.StardewValleyExpandedCP -> Nexus:3753`、`LemurKat.EastScarpe.CP -> Nexus:5787`、`Rafseazz.RSVCP -> Nexus:7286` 等），再由 SMAPI v3.0 扩展元数据与 Nexus GraphQL 补全。
2. **ModSuite 分组**：
   - 共享同一规范 `Nexus:<id>` 的多个 manifest 合并为同一 Suite；
   - 或位于同一二级业务父目录下（如 `[1]SVE/Stardew Valley Expanded/*`）且含从属组件/相同作者前缀的 manifest 合并为同一 Suite；
   - 启用状态聚合：全部组件启用 → `enabled`；全部禁用 → `disabled`；混合 → `partial`。
3. **五类汉化识别 & 双轨状态**：完整继承 `builtin_i18n` / `overlay_translation` / `standalone_translation_mod` / `direct_content_cn` / `native_cn` / `untranslated` 与 7 种 `dual_track_status`。
4. **SMAPI v3.0 协议要点**：请求必须包含 `Id`、`InstalledVersion`、`UpdateKeys`、`IncludeExtendedMetadata: true`；每批 ≤ 100 个，并发分批请求。
5. **Nexus 中文汉化发现红线**：严格校验候选标题或 `notes` 命中中文正则 `chinese|汉化|中文|简中|繁中|\b(?:zh|cn|chs|cht)\b`，防止误召回俄语/西语/韩语翻译包。
6. **嵌套压缩包自动拆平**：解压时若归档顶层仅含单一包装文件夹且真正的 `manifest.json` 位于其子层（且非多组件套件顶层），自动拆平后安装到目标目录，避免类似 `Better Junimos` 嵌套套娃。

---

## 4. 版本演进

各版本的功能与修复见 [CHANGELOG.md](../CHANGELOG.md)。
