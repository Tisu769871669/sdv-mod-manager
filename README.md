# SDV Mod Manager (Rust + Tauri v2)

[![Version](https://img.shields.io/badge/version-1.2.0-2f6b4f)](CHANGELOG.md)
[![Stack](https://img.shields.io/badge/Rust_+_Tauri_v2-Portable_Single_EXE-c98324)](docs/ARCHITECTURE.md)

高性能、单文件绿色便携的《星露谷物语》全能 Mod 管理器（纯 Rust 核心引擎 + Tauri v2 原生桌面壳 + React 19 / TypeScript 中文界面）。

## 核心特性（v1.2.0）

- **性能优先**：纯 Rust（`jwalk` + `rayon` + 容错 JSONC 解析 + SQLite WAL + `tokio` HTTP/2 并发），480+ Mod 亚秒～秒级扫盘、依赖图与日志分析。
- **真·单文件绿色便携**：Windows 单文件 `SDV-Mod-Manager.exe`（约 21.6 MiB，零 Python/Node 依赖），所有配置、数据库、封面缓存、预设方案、回收站、Vault 快照与存档备份均位于 `.exe` 同级 `./data/` 目录。
- **尊重中文分类目录**：采用 SMAPI 原生 `.` 前缀原地禁用机制（如 `.Clear Glasses`），100% 保留原有中文分类文件夹树，零拷贝瞬间切换并支持前置禁用级联预警。
- **全量资产、双模式搜装与双轨汉化**：
  - 原生拖拽 `.zip/.7z/.rar` 与 `nxm://` 接管安装（自动拆平嵌套目录、选中文分类）；
  - **搜索与发现**：本地秒搜（支持中英文名、中文简介、N 网尾号、UniqueID、标签、笔记）+ 免 API Key N 网在线检索，支持本体与适配中文汉化联动下载解压（Premium 一键自动落盘，Free 合规经 `nxm://` 引导）；
  - 本体 + 独立汉化双轨同事务更新、三路 `i18n/zh.json` 合并、高危直改 `content.json` 硬锁保护、汉化工坊与 Vault 时光机单步回滚。
- **中文百科、快捷键雷达与可视化配置**：
  - 免 Key 批量拉取全库 Nexus 简介与封面 + 单条/批量可断点续翻汉化简介（支持 OpenAI 兼容 API 如 DeepSeek、本地 Ollama 与免费 MyMemory）；
  - 详情页自动汇总简介、README、类型上手提示、持久化中文笔记，并支持游戏外直接可视化编辑 `config.json`（自动匹配 GMCM 中文标签）；
  - 并发扫描全库 `config.json` 提取 SMAPI 快捷键，详情页实体键盘帽展示 + 顶栏全局快捷键速查与抢键冲突雷达。
- **美化素材预览、互斥单选组与更新日志**：
  - 本地 PNG 素材图鉴（立绘 `2×3` 自动裁头、透明棋盘格、像素无损放大灯箱）与互斥组「画风并排对比」；
  - 基于 Content Patcher `Action + Target` 精准识别 7 类互斥 Mod（农场地图 / 温室地图 / 农舍洞穴酒窖 / UI 美化 / 重色调 / 人物立绘 / 建筑外观 CP），配「新建存档方案向导」与存档启动前自动备份；
  - 三源聚合更新内容（Nexus GraphQL `changelogText` + GitHub Releases + Nexus REST），在分级更新队列与时光机历史记录展示并支持一键译为中文。
- **依赖图谱与 SMAPI 日志医生**：缺前置 / 重复 ID / 孤儿汉化体检，自动解析 `SMAPI-latest.txt` 红字报错（与 `ALERT` 更新提醒严格分离）、警告、跳过项与加载耗时 Top 20 并一键定位到 Mod 卡片。

## 文档与版本记录

- **更新日志**：[CHANGELOG.md](CHANGELOG.md)
- **架构设计**：[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- **前后端共享 IPC 契约（85 命令）**：[docs/IPC_CONTRACT.md](docs/IPC_CONTRACT.md)

## 本地开发与绿色便携打包

- **前端检查与构建**：`npm ci && npm run build`
- **Rust 单测与静态检查**：`cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings`
- **Windows 单文件便携打包**：`.\scripts\build-portable.ps1`（产物落盘于 `dist-portable\SDV-Mod-Manager.exe`，升级保留 `dist-portable\data\`）
