# Changelog

All notable changes to **SDV Mod Manager** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/) and [Semantic Versioning](https://semver.org/lang/zh-CN/).

---

## [1.4.0-dev] - 2026-12-16

### Added
- **闪退识别**：游戏退出时按退出码、`ErrorLogs/SMAPI-crash.txt`、`SMAPI-latest.txt` 结尾和运行时长判断「正常退出 / 闪退 / 说不准」，闪退时弹出提示，可直接「看日志医生怎么说」或「开始二分排查」（`get_last_game_exit`）。
- **闪退二分排查向导**（问题修复 → 闪退排查）：选现象和范围（最近 N 天新装或更新的 / 全部），每轮停掉一半嫌疑模组、启动游戏、确认结果；依赖闭包保证前置和内容包一起开关；开始前快照全部启用状态并备份存档，管家重启可续，随时一键恢复；“两半都正常”如实报告两组冲突（`bisect_*` 7 个命令）。
- **一次撤销一批事务**（`rollback_jobs`）：一键更新结果条、缺前置一键装都能把这一批一起撤掉。

### Changed
- 带注释的词典写回后，行内注释和紧贴 key 上方的注释跟着 key 走（M2）。
- 撤销安装前检查之后有没有别的事务又改过同一组件，乱序撤销会被拦下（M6，错误码 `ROLLBACK_ORDER`）。
- uid→nexus 键迁移只迁主组件（M7）；缺前置一键装一批装成一个事务（M8）。
- 一键更新结果条离开页面后保留到手动关掉；侧栏和顶栏的更新数统一为「可更新、不含已暂缓」。
- 资产库「汉化易丢失」改为「可能直改了中文」，不再算进「有问题」。
- 备份 / 回滚 / 覆盖安装时，以 `.` 或空格结尾的历史文件名在 Windows 上走 `\\?\` 长路径；处理不了的文件点名报错（Q5）。

---

## [1.2.0] - 2026-12-14

### Added
- **批量拉取全库 Mod 简介与封面（`sync_suite_summaries`）**：免 API Key 走 Nexus GraphQL v2 每批 20 个并发同步全库简介与封面图并永久缓存到本地便携 SQLite。
- **单条 / 全库批量汉化简介（`translate_suite_summaries`、`save_suite_summary_zh`）**：
  - 自动跳过原版已是中文的 `manifest.json` 简介，避免重复翻译；
  - 复用便携设置中的 OpenAI 兼容 API（如 DeepSeek）、本地 Ollama 或免费 MyMemory 兜底，支持按批断点续翻与实时进度广播；
  - 支持在 Mod 详情页「简介」卡中手动微调中文简介与折叠对照英文原文；
  - **Mod 资产库**与**搜索与发现**每行下方展示一行中文简介副标题，且本地搜索可直接用中文功能词命中英文 Mod。
- **三源更新内容标注（`fetch_suite_changelog`、`translate_suite_changelog`）**：
  - 自动聚合 Nexus GraphQL 公开 `ModFile.changelogText / description`（免 Key）、GitHub Releases `body` 与 Nexus REST `changelogs.json`（配置任意 API Key 时兜底），清洗 BBCode/HTML 杂符号；
  - **分级更新队列**每张待更新 Mod 卡片内置可展开的「更新内容（v旧 → v新）」面板，支持一键「译为中文」并按版本缓存；配对独立汉化行同步展示作者兼容说明；
  - **时光机**安装事务自动留存当次更新内容快照，随时可回看历史升级改动。
- **动态版本徽标**：顶栏版本标签改为读取原生引擎 `get_health().version`，不再硬编码。

### Changed
- Tauri 原生 IPC 命令扩展至 **85 个**（文档同步至 `docs/IPC_CONTRACT.md`），后端单测增至 **44 项**（含 `public_v12_changelog` 公开接口验证）。

---

## [1.1.0] - 2026-12-14

### Added
- **双模式「搜索与发现」中心（`search_nexus_mods`、`get_nexus_mod_bundle`、`install_nexus_bundle`）**：
  - **本地检索**（同步强化资产库搜索框）：支持中英文名、N 网尾号（如 `3753`）、`Nexus:3753`、完整 N 网链接、UniqueID、作者、分类、标签与个人笔记瞬时检索，无命中可一键跳去 N 网搜；
  - **N 网在线检索（免 API Key）**：支持关键词搜索（最多点赞 / 最多下载 / 最近更新排序与分页）与 N 网尾号精确直查，自动标记本地已安装状态，点击结果同步拉取主文件与适配中文汉化 Mod；
  - **本体 + 适配汉化联动下载解压**：Nexus Premium 支持选定目标中文分类后一键并发下载、自动拆平嵌套目录、按本体 → 汉化顺序原子解压并写入双轨配对；Free 账号严守合规零绕过，持久化目标分类与配对意图并一键打开官方直达文件页经 `nxm://` 接管入暂存台。
- **美化素材本地预览与互斥画风并排 PK（`list_suite_preview_assets`、`read_preview_images`、`get_exclusive_comparison`）**：
  - 毫秒级 PNG IHDR 尺寸读取与分批懒加载，支持立绘 `2×3` 网格自动裁出默认正面头像、透明棋盘格底、无损像素锐利放大与缩放灯箱；
  - 互斥单选组新增「画风并排对比」弹窗，支持双 PNG 立绘包同角色矩阵对比及地图/UI/建筑封面并排挑选并一键启用。
- **小白友善 Mod 百科、快捷键提取与全局冲突雷达（`get_suite_guide`、`save_suite_note`、`list_all_hotkeys`）**：
  - 详情抽屉首 tab 升级为「简介」：汇总 `manifest.json` 简介、本地 `README/说明.txt`、Nexus 简介、按 Mod 类型生成的确定性中文上手提示（AT 油漆桶 / FS 手镜 / Portraiture `P` 键 / CP 自动生效）及持久化个人笔记；
  - 并发扫描全库 `config.json` 自动提取 SMAPI 快捷键（匹配 `i18n/zh.json` 中文名），详情页物理键盘帽 `<kbd>` 展示，顶栏新增「快捷键」速查与已启用抢键冲突雷达，点击「去改键」直达目标配置页。

### Changed
- Tauri 原生 IPC 命令扩展至 **80 个**，后端单测增至 **40 项**。

---

## [1.0.1] - 2026-12-14

### Fixed
- **SMAPI 日志医生两处体验缺陷**：重新解析 `SMAPI-latest.txt` 时实时刷新侧边栏与全局概览红标；将 SMAPI `ALERT` 更新提醒从红字报错拆出，避免误污染报错计数；侧边栏诊断红标同步计入缺失前置与重复 UniqueID。
- **互斥组智能识别全面升级为 Content Patcher `Action + Target`（含 1 级 `Include`）精准解析**：
  - 彻底排除 `Farm Type Manager (FTM)` 等核心前置框架、纯汉化包、DLL 工具与 `[AT]` 不冲突建筑贴图包，清除正文关键词 65% 误报噪声；
  - 细分为 **7 大互斥类别**（农场地图 / 温室地图 / 农舍·洞穴·酒窖 / UI 美化 / 重色调 / 人物立绘 / 建筑外观 CP），首次启动默认预置「农场地图」「温室地图」「UI 美化」三组，支持切换标签自动匹配目标组或一键新建同名组。
- **宽容解析 `manifest.json` 字符串布尔值**：修复 `"IsRequired": "false"` 等引号布尔值被误判为必需前置的问题，并自动失效旧扫描指纹缓存。

---

## [1.0.0] - 2026-12-14

### Added
- **纯 Rust + Tauri v2 单文件绿色便携架构**：零 Python / Node 运行时依赖，全部配置、SQLite WAL 数据库、封面缓存、预设、回收站、Vault 快照与存档备份均收拢于 `.exe` 同级 `./data/` 目录；支持 Windows 单实例 `nxm://` 接管与原生窗口文件拖拽。
- **毫秒～秒级并发扫盘引擎**：`jwalk` + `rayon` 多线程遍历 + 容错 JSONC 解析，480+ Mod 扫描冷/暖均在亚秒级，全面兼容脏 `UpdateKeys` 归一化与多组件 `ModSuite` 归并。
- **全量 Mod 资产管理**：采用 SMAPI 原生 `.` 前缀原地禁用（100% 保留中文分类目录树），支持单/批量/整套套件/整分类启停、禁用前置级联影响预警、拖拽 `.zip/.7z/.rar` 安装与嵌套目录自动拆平、移动分类、自定义标签及带回收站的安全卸载。
- **依赖图谱与 SMAPI 日志医生**：缺前置 / 低版本 / 重复 UniqueID / 孤儿汉化检测 + 交互式依赖邻域图；自动解析 `SMAPI-latest.txt` 及历史日志报错、警告、跳过项与加载耗时 Top 20 并关联定位到 Mod 卡片。
- **预设方案（Profiles）、互斥单选组、存档保护与一键启动**：多套 Mod 组合无损切换、新建存档方案向导、星露谷存档扫描与启动前自动增量备份、顶栏一键启动 SMAPI 并实时回显加载进度。
- **Mod 封面头像与内置 `config.json` 配置中心**：支持自定义图片 / 本地预览图 / Nexus 公开缩略图离线缓存 / 分类徽章四级零破图展示；详情抽屉内置可视化 `config.json` 编辑器（自动反查 `i18n/zh.json` GMCM 中文标签 + JSON 源码模式 + 自动备份与恢复）。
- **双轨更新、汉化工坊与时光机回滚**：1:1 继承并加速本体 + 独立汉化同事务更新、Nexus GraphQL v2 中文汉化发现、三路合并 `i18n/zh.json`、高危直改 `content.json` 硬锁保护、单条译文编辑、Vault 里程碑快照（只读兼容历史 `SDVModTool/vault/`）与全操作事务回滚（共 **71 个** 原生 IPC 命令）。
