# SDV Mod Manager (Rust + Tauri v2)

高性能、单文件绿色便携的《星露谷物语》全能 Mod 管理器（纯 Rust 核心引擎 + Tauri v2 原生桌面壳 + React/TypeScript 中文界面）。

## 核心定位

- **性能优先**：纯 Rust（`jwalk` + `rayon` + 容错 JSONC 解析 + SQLite WAL + `tokio` HTTP/2 并发），445+ Mod 毫秒～秒级扫描、依赖图构建与日志分析。
- **单文件绿色便携**：Windows 单文件 `SDV-Mod-Manager.exe`（约 10–15 MB，零 Python/Node 依赖），所有配置、SQLite 数据库、预设方案、Vault 快照与存档备份均保存在 `.exe` 同级 `./data/` 目录内。
- **尊重中文分类目录**：采用 SMAPI 原生 `.` 前缀原地禁用机制（如 `.Clear Glasses`），100% 保留现有中文分类文件夹树，零拷贝瞬间切换。
- **双轨汉化一等公民**：完整继承并加速本体 ↔ 独立汉化双轨更新、Nexus GraphQL v2 中文汉化自动发现、三路 `i18n/zh.json` 合并与直改 `content.json` 高危保护。

## V1.0 核心模块

1. **全量 Mod 资产管理**：单/批量/整套套件/整分类目录启停、原生拖拽 `.zip/.7z/.rar` 与 `nxm://` 接管安装（自动拆平嵌套目录与选分类目录）、回收站安全卸载、中文分类树与自定义标签。
2. **依赖图谱与 SMAPI 日志医生**：缺失/低版本/重复 UniqueID 体检、禁用前置级联预警、`SMAPI-latest.txt` 红字/黄字/跳过/耗时 Top 20 一键定位到 Mod 卡片。
3. **预设方案（Profiles）+ 存档保护 + 一键启动 SMAPI**：多套 Mod 组合瞬间切换、预设绑定存档防点错、启动前自动备份存档、启动后实时回显加载耗时与报错摘要。
4. **双轨更新 + 汉化工坊 + 时光机回滚**：SMAPI v3.0 / GitHub / Nexus 并发查更新、本体与独立汉化同事务更新、汉化覆盖率与缺键编辑、Vault 里程碑快照与单步原子回滚。

> V1.1 规划：可视化 `config.json` 编辑器 + 445 Mod 性能与空间体检中心（含 `StreamedVorbis` 音频体检与加载耗时趋势）。

## 开发与打包

- **架构文档**：[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- **前后端共享 IPC 契约**：[docs/IPC_CONTRACT.md](docs/IPC_CONTRACT.md)
- **前端开发（云端或本机）**：`npm install && npm run build`
- **Windows 便携单 `.exe` 打包（`tisu` 本机）**：`.\scripts\build-portable.ps1`
