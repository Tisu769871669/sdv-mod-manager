# SDV Mod Manager — 系统架构设计 (M0 · Rust + Tauri v2)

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
     ├── SDV-Mod-Manager.exe     # 单文件便携可执行程序 (~10-15 MB)
     └── data/
         ├── settings.json       # 本地配置与凭据（不入库、前端绝不回显明文 Key）
         ├── manager.db          # SQLite WAL（扫描缓存、配对、标签、Profiles、事务日志）
         ├── staging/            # 暂存压缩包与拆解分析区
         ├── backups/            # 每次安装/卸载/切预设的原子回滚 zip 备份
         ├── vault/              # 命名里程碑快照（全量 i18n + config + manifest）
         ├── trash/              # 软卸载回收站（支持一键还原）
         └── save_backups/       # 星露谷存档启动前备份
     ```
   - 零 `%AppData%` 垃圾写入；唯一可选注册表动作是用户主动触发的 `HKCU\Software\Classes\nxm` 协议注册（指向当前 `.exe` 路径），并支持一键完整卸载。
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

## 2. 仓库目录与双轨文件所有权边界

```text
sdv-mod-manager/
├── README.md
├── docs/
│   ├── ARCHITECTURE.md            # M0 架构设计 (Architect)
│   └── IPC_CONTRACT.md            # M0 唯一 IPC 契约真相源 (Architect)
├── tests/fixtures/
│   └── real_mod_edge_cases.json   # 445 Mod 脱敏边界样本 (Architect)
├── scripts/
│   └── build-portable.ps1         # Windows 便携单 exe 构建脚本 (Backend)
├── package.json / tsconfig.json / vite.config.ts / index.html  # (Frontend)
├── src/                           # React 19 + TS + Tailwind v4 原生桌面 UI (Frontend Track · 小克)
│   ├── index.css                  # Warm Botanical Studio 设计令牌
│   ├── lib/
│   │   ├── ipc-types.ts           # M0 强类型 IPC 类型（严格对齐 IPC_CONTRACT.md）
│   │   ├── tauri-bridge.ts        # Tauri v2 invoke/listen 桥接 + 纯浏览器 Mock 回退
│   │   └── format.ts              # 北京时间格式化、字节/耗时格式化
│   ├── components/                # 桌面标题栏/侧边栏/拖拽蒙层/Mod详情抽屉/级联确认弹窗等
│   └── pages/                     # 7大桌面视图（总览/Mod资产库/依赖与日志医生/双轨更新与暂存/汉化工坊/预设与存档/时光机与设置）
└── src-tauri/                     # 纯 Rust + Tauri v2 引擎 (Backend Track · 阿砚)
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── build.rs
    ├── capabilities/default.json
    ├── icons/
    └── src/
        ├── main.rs                # Windows 子系统入口（零黑框）
        ├── lib.rs                 # Tauri Builder、插件注册、single-instance nxm:// 路由、全部 invoke 绑定
        ├── models.rs              # 全部 Serde IPC 模型（与 src/lib/ipc-types.ts 1:1 严格对齐）
        ├── error.rs               # 结构化 AppError（序列化为 { error, message, details }）
        ├── config.rs              # 便携路径解析、Windows Steam/VDF/Saves/SMAPI/Stardrop 自动探测、脱敏设置
        ├── db.rs                  # SQLite WAL 建表、扫描缓存、标签、配对、Profiles、任务/回收站持久化
        ├── jsonc.rs               # 高速零拷贝容错 JSONC 解析（去 // /* */ 注释与尾逗号、兼容 BOM）
        ├── scanner.rs             # jwalk + rayon 并发扫描启用+禁用 Mod、脏 UpdateKeys 归一化、Suite 分组、5类汉化识别
        ├── deps.rs                # 依赖图构建、缺失/版本不足/重复 UniqueID/孤儿汉化检测、禁用级联影响计算
        ├── smapi_log.rs           # SMAPI-latest.txt 及历史日志解析（报错/警告/跳过/耗时Top20 + Suite 映射）
        ├── ops.rs                 # 游戏进程锁、`.` 前缀原子启停、目录移动、安全软卸载/回收站还原
        ├── profiles.rs            # Profiles 增删改与最小差分无损切换、Saves 扫描、增量 zip 备份还原、一键启动 SMAPI + 日志监听
        ├── smapi_client.rs        # SMAPI v3.0 批量查更新（InstalledVersion + IncludeExtendedMetadata）+ SMAPI 最新版
        ├── nexus_client.rs        # Nexus GraphQL v2（元数据/文件列表/中文关键词+反向依赖发现）+ REST v1
        ├── github_client.rs       # GitHub Releases 查更新与 zip 资产流式下载
        ├── nxm.rs                 # nxm:// 解析、Windows HKCU 注册表开关、单实例接管入队
        ├── staging.rs             # 本地路径直导入(.zip/.7z/.rar)、下载目录扫描、自动拆平与角色识别
        ├── installer.rs           # 事务安装引擎（Vault 备份、base→standalone_zh→overlay_zh、保留 config.json、三路 i18n 合并、回滚）
        ├── i18n_engine.rs         # Vault 里程碑快照、i18n 差异对比、单条编辑、占位符保护增量机翻
        ├── crash.rs               # V1.4 闪退识别：退出码 + ErrorLogs/SMAPI-crash.txt + SMAPI-latest.txt 结尾 + 运行时长 → 正常/闪退/说不准（纯函数）
        └── bisect.rs              # V1.4 闪退二分排查：状态机（第一半/第二半/确认）+ 依赖闭包 + SQLite 快照可续 + 存档备份与改动检测
```

**并行开发零冲突约定**：
- **Backend Track（阿砚 · Codex on `tisu`）**：仅修改 `src-tauri/**` 与 `scripts/build-portable.ps1`；严禁修改 `src/**`、`package.json`、`vite.config.ts`；严禁修改 `D:\steam\steamapps\common\Stardew Valley\Mods` 或 `%AppData%\StardewValley\Saves`。
- **Frontend Track（小克 · Claude Opus High on `lab-us-west`）**：仅修改 `src/**`、`index.html`、`package.json`、`vite.config.ts`、`tsconfig.json`；严禁修改 `src-tauri/**` 与 `scripts/**`；必须严格遵守 `docs/IPC_CONTRACT.md` 与 `src/lib/ipc-types.ts` 中定义的 command 名称与字段名。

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

## 4. 版本演进规划

- **V1.0（当前交付）**：纯 Rust + Tauri v2 便携单 `.exe` + 模块 1（资产管理与中文目录树）+ 模块 2（依赖图与 SMAPI 日志医生）+ 模块 3（Profiles + 存档保护 + 一键启动）+ 模块 5（双轨更新 + 汉化工坊 + Vault 时光机）。
- **V1.1（下一期）**：模块 4（可视化 `config.json` 编辑器）+ 模块 6（445 Mod 性能与空间体检中心，含 `StreamedVorbis` OGG 扫描与历史耗时曲线）。
