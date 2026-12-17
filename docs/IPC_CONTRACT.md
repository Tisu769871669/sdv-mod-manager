# SDV Mod Manager — 前后端共享 Tauri v2 IPC 契约（同步至 V1.6 Q 节，共 120 个命令）

本文档是 `src-tauri/`（Rust 后端）与 `src/`（React/TypeScript 前端）之间的**唯一契约真相源**。
所有 TypeScript 类型定义在 `src/lib/ipc-types.ts`，Rust Serde 结构定义在 `src-tauri/src/models.rs`，两边必须 1:1 严格一致。

---

## 1. 调用与序列化规范（零坑约定）

1. **命令参数统一包装**：
   - 无参数命令：`invoke<R>("command_name")`
   - 有参数命令：统一采用单参数 `payload`，Rust 侧签名固定为 `pub async fn cmd(state: State<'_, AppState>, payload: SomeRequest) -> AppResult<SomeResponse>`（或同步 `pub fn`），前端固定调用 `invoke<R>("command_name", { payload })`。
   - **禁止使用多位置参数**，彻底规避 Tauri camelCase / snake_case 参数名自动转换踩坑。
2. **字段命名统一 `snake_case`**：
   - 所有 Request / Response / Event 结构体字段在 Rust 与 TypeScript 中均使用 `snake_case`。
3. **统一结构化错误（`AppError`）**：
   - Rust 命令返回 `Result<T, AppError>`，`AppError` 序列化为 JSON 对象：
     ```json
     {
       "error": "GAME_RUNNING",
       "message": "检测到星露谷物语或 SMAPI 正在运行，已阻止修改 Mods 目录。",
       "details": null
     }
     ```
   - 标准错误码：
     - `GAME_RUNNING`：星露谷或 SMAPI 运行中，拒绝修改 `Mods/` 或恢复存档
     - `JOB_RUNNING`：同类任务或冲突写入正在进行，本次请求未执行，待任务结束后可重试。只读网络查询允许重叠，极速扫描与本地写入排队执行。
     - `CONTENT_LOSS_GUARD`：新包缺少声明的入口 DLL、原组件核心内容，或版本未提高却缺少原有顶层文件或目录，已阻止整包替换。顶层检查排除 `config.json` 和 `i18n/`。
     - `NOT_FOUND`：目标 Suite / Pairing / Profile / Stage / Job / Trash 不存在
     - `INVALID_INPUT`：参数校验失败或路径非法
     - `PATH_TRAVERSAL`：归档含非法路径穿越或符号链接逃逸
     - `DIRECT_CN_GUARD`：高危直改 `content.json` 汉化被保护拦截（需用户勾选允许覆盖）
     - `NEXUS_KEY_REQUIRED` / `NEXUS_DENIED` / `PREMIUM_REQUIRED`：Nexus API 权限限制
     - `NEXUS_VALIDATION_FAILED`：保存设置时 Nexus 密钥未通过联网验证，账户模式降为 `free`，其余设置仍保存。此警告通过 `scan_progress` 的 `data.warning` 发送。
     - `UNSUPPORTED_PLATFORM`：非 Windows 平台无法执行 Windows 专属操作，例如注册或注销 nxm 协议。
     - `ROLLBACK_ORDER`（V1.4）：要撤销的安装之后，同一组件又被另一次还没撤销的安装或词典改动写过；必须先撤销较晚的那次（`details.job_id` 为被拒的事务）。
     - `PATH_TRAVERSAL` 在备份/回滚/覆盖安装搬动本机已有文件时，`details.file` 给出是哪个文件（V1.4，Q5）。
     - `NOT_IMPLEMENTED`（V1.5 第一阶段契约占位）：命令签名与数据结构已注册，尚未进入完整逻辑实现阶段。
     - `ARCHIVE_ERROR` / `NETWORK_ERROR` / `IO_ERROR` / `DB_ERROR` / `INTERNAL_ERROR`
4. **时间格式**：所有时间戳均为 ISO-8601 UTC 字符串（如 `"2026-12-14T09:00:00Z"`）；前端统一按**北京时间（Asia/Shanghai, UTC+8）**展示。

---

## 2. Tauri 实时事件规范

- **事件通道名**：`"app_event"`（前端通过 `@tauri-apps/api/event` 的 `listen<AppEvent>("app_event", ...)` 订阅）。
- **Payload 结构 (`AppEvent`)**：
  ```json
  {
    "event_type": "scan_progress",
    "job_id": "job_xxx",
    "current": 120,
    "total": 445,
    "message": "正在并发解析 manifest 与依赖图...",
    "data": null,
    "timestamp": "2026-12-14T09:15:00Z"
  }
  ```
- **`event_type` 枚举**：
  `"scan_progress" | "discover_progress" | "download_progress" | "staging_updated" | "install_progress" | "translate_progress" | "nxm_received" | "profile_switched" | "smapi_launch_update" | "game_status_changed" | "npc_looks_updated"`

- **`game_status_changed` 的 `data`**（V1.4 / V1.5）：启动时 `{ "game_running": true, "running": true, "pid": 1234 }`；退出时（含关闭 SMAPI 黑窗口 `0xC000013A`）后端确认进程已清理完毕后立即推送 `{ "game_running": false, "running": false, "exit": GameExitVerdict }`，`message` 为判断标题（如「游戏闪退了」「你关掉了游戏」），并紧随推送一条 `smapi_launch_update`（`current: 0, total: 0, data: { "phase": "exited" }`）使前端加载卡片与状态条立即复位。`smapi_launch_update` 的 `data.phase` 取值为 `"loading" | "ready" | "exited"`；V1.6 Q 节起 `smapi_launch_update.data` 向后兼容新增可选字段 `sub_phase`、`sub_phase_zh`、`elapsed_ms`、`mods_ready_ms`、`title_ready_ms` 与 `boot_run_id`（详见 Q.2）。

- **原生文件拖拽**：
  - 使用 Tauri v2 窗口拖拽事件 `getCurrentWebview().onDragDropEvent(...)`，收到本地压缩包路径数组（`.zip` / `.7z` / `.rar`）后直接调用 `stage_archive_paths({ payload: { paths, default_category } })`。

---

## 3. 全量 Tauri Commands 清单（共 120 个：M0 59 + M0.1 12 + V1.1 9 + V1.2 5 + V1.3 4 + V1.2.3 更新流修复 4 + V1.3 NPC 图鉴 2 + V1.4 9 + NPC 外观选择 8 + V1.5 3 + V1.6 Q 节启动加速 5）

### A. 健康状态、总览与环境探测（4 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `get_health` | *(无)* | `HealthStatus` | 健康检查、便携数据目录、游戏运行状态、当前激活 Profile |
| `get_overview` | *(无)* | `OverviewResponse` | 仪表盘总览：路径、版本、上次扫描毫秒耗时、各类统计数、中文分类目录汇总、Stardrop 漂移提醒 |
| `scan_mods` | `ScanRequest` | `ScanResponse` | Rust 多线程并发扫描 `Mods/`（含 `.` 禁用目录），构建 Suite + 依赖图 + 汉化态；可选触发远程 SMAPI/Nexus/GitHub 检查 |
| `detect_game_paths` | *(无)* | `DetectedPaths` | 自动探测 Steam / Stardew Valley / Mods / Saves / SMAPI 日志 / 7-Zip / Stardrop 漂移 |

### B. 模块 1：全量 Mod 资产管理（13 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `list_suites` | `SuiteQuery` | `SuiteListResponse` | 多维筛选（搜索/分类/启停态/双轨态/汉化态/梯队/标签/仅问题/仅可更新/兼容状态/排序）返回 Suite 列表。V1.3：`compat_status` 取具体状态，或 `problem`（broken/obsolete/abandoned）、`unofficial`（有非官方修复版）、`attention`；`has_issues_only` 也把 broken/obsolete/abandoned 算作有问题 |
| `get_suite_detail` | `SuiteKeyPayload` | `ModSuiteDetail` | 获取单个 Suite 完整详情（全部组件、依赖、被依赖、SMAPI 日志命中项、标签、汉化配对、i18n 摘要） |
| `preview_disable_impact` | `DisableImpactRequest` | `DisableImpactResponse` | 只读预览：禁用指定 Suite/组件/分类时，将连带失效的所有当前已启用下游 Mod |
| `toggle_mods` | `ToggleModsRequest` | `ToggleModsResult` | 执行 `.` 前缀原地启用/禁用（支持按 `suite`/`component`/`category`、可选级联禁用下游，记录可回滚事务） |
| `list_all_tags` | *(无)* | `TagCount[]` | 获取全库自定义标签及计数 |
| `set_suite_tags` | `SetTagsRequest` | `string[]` | 覆盖设置某 Suite 的自定义标签列表 |
| `create_category_folder` | `CreateCategoryRequest` | `CategoryNode` | 在 `Mods/` 顶层新建中文分类文件夹 |
| `move_suite_category` | `MoveCategoryRequest` | `ModSuite` | 将某 Suite 的组件原子移动到目标中文分类目录下（保留启停 `.` 状态，记录事务） |
| `uninstall_suites` | `UninstallRequest` | `JobReport` | 软卸载：移入 `./data/trash/<job_id>/` + 检测并报告孤儿独立汉化 Mod，可一键还原 |
| `list_trash` | *(无)* | `TrashEntry[]` | 列出回收站中的已卸载记录 |
| `restore_trash` | `TrashIdPayload` | `JobReport` | 从回收站原样还原至原分类目录 |
| `purge_trash` | `TrashIdPayload` | `SimpleOk` | 永久清空某条回收站记录释放磁盘空间 |
| `open_path_in_explorer` | `PathPayload` | `SimpleOk` | 用 Windows 资源管理器打开指定 Mod 目录 / `Mods/` / `./data/` / 日志目录 |

### C. 模块 2：依赖图谱与 SMAPI 日志医生（3 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `get_dependency_graph` | *(无)* | `DependencyGraphResponse` | 返回全量依赖节点、边，以及缺失前置、版本过低、重复 UniqueID、损坏 manifest、SMAPI 版本不足、孤儿汉化清单 |
| `list_smapi_logs` | *(无)* | `SmapiLogFileSummary[]` | 列出 `%AppData%\StardewValley\ErrorLogs` 下可用日志（最新与历史） |
| `parse_smapi_log` | `SmapiLogRequest` | `SmapiLogReport` | 解析报错、警告、提醒、跳过的 Mod 和加载耗时 Top 20，并反查 `suite_key`。省略 `log_path` 或指定 `SMAPI-latest.txt` 时同步更新概览和套件统计，历史日志仅返回报告。 |

V1.3 起报告新增 `issues: SmapiLogIssue[]`：日志医生规则库把报错、警告、提醒和 `Skipped mods` 各条原因归并成问题清单，同一问题（规则 + 模组 + 目标）多次出现合并计数（`count`、`line_numbers` 最多 20 个）。每条含 `title_zh` / `what_zh`（发生了什么）/ `cause_zh`（哪个模组导致）/ `fix_zh`（怎么修）、`fix_kind`（`enable_dependency` 启用前置 / `install_dependency` 安装前置 / `update_mod` 更新某模组 / `update_smapi` / `update_game` / `disable_duplicate` 停用重复项 / `disable_conflict` 停用冲突的其中一个 / `open_config` 打开模组配置 / `view_compat` 查看兼容状态 / `reinstall_mod` / `remove_mod` / `open_mod`）、`fix_suite_keys`（修法作用的套件）与 `suite_keys`（涉及的套件）。规则覆盖：缺前置（前置已装但停用时改为启用前置）、前置版本太旧、前置自身没加载、前置循环依赖、SMAPI 太旧 / 有新版、游戏太旧、重复安装、manifest 或 DLL 缺失、XNB 旧式模组、已过时 / 被拦截 / 不兼容的模组、Harmony 补丁失败、两个模组同时 Load 同一资源、Content Patcher token 与补丁错误、`MissingMethodException` / `TypeLoadException` 等需要更新适配的报错、某模组在游戏事件里反复报错、JSON 格式错误、`config.json` 损坏、启动时崩溃、模组更新提醒。`errors` / `warnings` 的 `message` 会附带紧随其后的异常堆栈行。

报告中的 `error_count`、`warn_count`、`alert_count`、`skipped_count` 分别对应 `errors`、`warnings`、`alerts`、`skipped_mods` 的长度。红标只统计 `ERROR`、`FATAL` 和 `CRASH`。`ALERT` 包含更新提示及其明细，按日志行计数，不纳入套件问题筛选。

### D. 模块 3：预设方案（Profiles）、存档保护与一键启动（10 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `list_profiles` | *(无)* | `ModProfile[]` | 列出全部 Mod 组合预设 |
| `create_profile` | `CreateProfileRequest` | `ModProfile` | 新建预设（默认快照当前全部组件启停态，或克隆现有预设，可选绑定存档） |
| `update_profile` | `UpdateProfileRequest` | `ModProfile` | 修改预设名称/备注/绑定存档，或重新捕获当前 `Mods/` 启停态覆盖该预设 |
| `delete_profile` | `ProfileIdPayload` | `SimpleOk` | 删除预设（不删除任何 Mod 文件） |
| `switch_profile` | `SwitchProfileRequest` | `ProfileSwitchReport` | 计算最小差分并原地切换 `.` 前缀启停态，记录可回滚事务 |
| `list_saves` | *(无)* | `SaveGameInfo[]` | 扫描 `%AppData%\StardewValley\Saves\` 获取全部星露谷存档（农场名、角色名、时间、体积、已绑定预设） |
| `backup_save` | `BackupSaveRequest` | `SaveBackupRecord` | 打包备份指定存档到 `./data/save_backups/` |
| `list_save_backups` | `OptionalSaveFolderPayload` | `SaveBackupRecord[]` | 列出指定或全部存档的历史备份 |
| `restore_save_backup` | `SaveBackupIdPayload` | `SimpleOk` | 还原存档备份（先自动备份当前存档，游戏运行中拒绝） |
| `launch_game` | `LaunchGameRequest` | `LaunchGameResult` | 一键启动 `StardewModdingAPI.exe`（可选先自动备份绑定存档 + 后台追踪 `SMAPI-latest.txt` 推送加载结果事件） |

### E. 模块 5：双轨更新、`nxm://`、暂存安装、汉化工坊与时光机（13 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `set_suite_defer` | `DeferSuiteRequest` | `ModSuite` | 标记/取消「暂缓更新本体等汉化」 |
| `get_update_queue` | *(无)* | `UpdateQueueResponse` | 按 `framework → expansion → normal → cosmetic` 分组输出待更新队列与双轨直达链接。V1.3：`QueueItem.update_kind` 区分 `official`（作者新版）与 `unofficial`（只有兼容列表给出的非官方修复版，不自动下载，`base_url`/`unofficial_url` 指向修复版页面） |
| `list_pairings` | *(无)* | `TranslationPairing[]` | 列出所有已绑定独立/覆盖汉化配对 |
| `discover_pairings` | `SuiteKeyPayload` | `DiscoverPairingsResponse` | 为单个 Suite 自动发现 Nexus 中文汉化候选（关键词 + 反向依赖 + 本地独立汉化） |
| `discover_pairings_batch` | `BatchDiscoverRequest` | `BatchDiscoverResponse` | 批量为未配对覆盖汉化 Mod 自动发现候选 |
| `save_pairing` | `SavePairingRequest` | `TranslationPairing` | 新增或更新双轨汉化配对并即时拉取最新版本与主文件 ID |
| `delete_pairing` | `PairingIdPayload` | `SimpleOk` | 删除汉化配对 |
| `export_pairings` | *(无)* | `string` | 导出配对库 JSON |
| `import_pairings` | `ImportPairingsRequest` | `ImportPairingsResponse` | 导入配对库 JSON |
| `download_auto_github` | `AutoGithubDownloadRequest` | `DownloadBatchResult` | 并发自动下载 GitHub Release zip 资产至暂存区 |
| `download_nexus_premium` | `NexusPremiumDownloadRequest` | `DownloadBatchResult` | Nexus Premium 批量直链下载至暂存区（非 Premium 返回 `PREMIUM_REQUIRED`） |
| `ingest_nxm_url` | `NxmIngestRequest` | `StagingItem` | 解析官方 `nxm://` 链接并后台下载到暂存区 |
| `register_nxm_protocol` / `unregister_nxm_protocol` | *(无)* | `NxmStatus` | Windows `HKCU\Software\Classes\nxm` 便携注册/卸载 |
| `list_staging` | *(无)* | `StagingListResponse` | 列出暂存区所有待安装归档（含识别角色、目标分类、嵌套拆平预览、直改风险） |
| `stage_archive_paths` | `StagePathsRequest` | `StagingItem[]` | **原生桌面入口**：直接导入拖拽或文件弹窗选中的 `.zip/.7z/.rar` 路径 |
| `scan_downloads_folder` | `ScanFolderRequest` | `StagingItem[]` | 扫描下载目录导入近期压缩包 |
| `update_staging_item` | `UpdateStagingRequest` | `StagingItem` | 手动修正暂存项角色、匹配 Suite、新 Mod 目标中文分类或启用态 |
| `remove_staging_item` | `StageIdPayload` | `SimpleOk` | 移除暂存项 |
| `apply_staging` | `ApplyStagingRequest` | `InstallJobReport` | 事务安装（支持更新与全新安装：自动拆平、Vault 备份、`base→standalone_zh→overlay_zh`、保 `config.json`、三路合并 `i18n/zh.json`） |
| `create_vault_snapshot` | `VaultSnapshotRequest` | `VaultSnapshotSummary` | 打命名里程碑 Vault 快照 |
| `list_vault_snapshots` | *(无)* | `VaultSnapshotSummary[]` | 列出所有 Vault 快照（含只读识别历史 `SDVModTool/vault/`） |
| `get_i18n_diff` | `SuiteKeyPayload` | `I18nDiffResponse` | 获取 Suite 的 `default.json` vs `zh*.json` 词条覆盖与缺键明细 |
| `update_i18n_entry` | `UpdateI18nEntryRequest` | `SimpleOk` | 在汉化工坊内手动编辑单条中文译文并写回 `i18n/zh.json` |
| `translate_i18n` | `TranslateI18nRequest` | `TranslateI18nResponse` | 控制符保护增量翻译（支持 `dry_run` 预览与写回） |
| `list_jobs` | *(无)* | `JobRecord[]` | 列出安装、启停、移动、卸载、切预设、回滚等全部历史事务 |
| `rollback_job` | `JobIdPayload` | `JobReport` | 按事务 ID 一键完整回滚 |

### F. 便携设置（2 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `get_settings` | *(无)* | `SettingsPublic` | 读取便携 `./data/settings.json`（仅返回 `has_*` 布尔值，绝不回传明文 Key） |
| `update_settings` | `UpdateSettingsRequest` | `SettingsPublic` | 保存配置（`nexus_api_key` 非空时自动校验 Premium；`null` 保持不变；`""` 清除） |

### G. M0.1 扩展：互斥单选组与建档向导、Mod 封面头像、模组 `config.json` 配置中心（12 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `list_exclusive_groups` | *(无)* | `ExclusiveGroup[]` | 列出全部互斥单选组（首次初始化默认预置「农场地图 `farm_maps`」「温室地图 `greenhouses`」「UI 美化 `ui_themes`」，实时计算当前启用项与多选冲突） |
| `save_exclusive_group` | `SaveExclusiveGroupRequest` | `ExclusiveGroup` | 新建或更新互斥单选组名称、图标、允许原版默认及成员列表 |
| `delete_exclusive_group` | `ExclusiveGroupIdPayload` | `SimpleOk` | 删除互斥单选组（不删除任何 Mod 文件） |
| `select_exclusive_option` | `SelectExclusiveOptionRequest` | `ExclusiveSelectResult` | 组内严格 N 选 1（或全禁回原版），原子切换 `.` 前缀并记录可回滚事务 |
| `suggest_exclusive_candidates` | `SuggestExclusiveRequest` | `ExclusiveCandidate[]` | 基于 Content Patcher 真实 `Action / Target`（含 1 级 `Include`）精准识别 7 类互斥候选（`farm_map`/`greenhouse`/`interior`/`ui_theme`/`recolor`/`portrait`/`building`），自动排除前置框架、纯汉化包与 AT 不冲突包 |
| `create_playthrough_profile` | `CreatePlaythroughRequest` | `PlaythroughCreateResult` | 新建存档/游玩方案向导：将全部互斥组单选结果写入新 Profile 并可选立即切换 |
| `get_avatar_batch` | `SuiteKeysPayload` | `Record<string, string>` | 批量返回本地自定义头像/Mod 目录预览图/本地缓存 Nexus 缩略图 Data URL |
| `set_suite_avatar` | `SetSuiteAvatarRequest` | `AvatarResult` | 导入自定义本地图片至便携 `./data/thumbnails/` 或清除自定义恢复自动 |
| `sync_nexus_thumbnails` | `SyncThumbnailsRequest` | `SyncThumbnailsResult` | 免 Key 批量拉取 Nexus GraphQL v2 `thumbnailUrl` 并可选并发缓存到本地 |
| `get_mod_configs` | `SuiteKeyPayload` | `SuiteConfigsResponse` | 读取 Suite 下各组件 `config.json` 并从 `i18n/zh.json` 自动匹配 GMCM 中文标签 |
| `save_mod_config` | `SaveModConfigRequest` | `ModConfigFile` | 修改前自动备份至 `./data/backups/configs/`，原子写回格式化 JSON 并记事务 |
| `restore_mod_config_backup` | `UniqueIdPayload` | `ModConfigFile` | 一键恢复该组件修改前的 `config.json` 备份 |

### H. V1.1 扩展：美化素材本地预览、互斥画风并排对比、小白功能简介、全局快捷键雷达与双模式搜索下载（9 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `list_suite_preview_assets` | `PreviewAssetsRequest` | `SuitePreviewResponse` | 毫秒级读取 Suite 下所有本地 PNG 尺寸与立绘网格/像素图属性并分组 |
| `read_preview_images` | `ReadPreviewImagesRequest` | `Record<string, string>` | 批量安全读取预览图 Data URL（单批 ≤ 32 张，严防路径穿越） |
| `get_exclusive_comparison` | `ExclusiveGroupIdPayload` | `ExclusiveComparisonResponse` | 互斥单选组并排画风 PK 对比（共享 NPC 立绘矩阵 `portrait_matrix` 或封面对比 `cover_cards`） |
| `get_suite_guide` | `SuiteGuideRequest` | `SuiteGuideResponse` | Mod 小白百科：manifest 简介、可选免 Key 拉取 Nexus 简介、README 摘录、个人笔记、类型上手提示与该 Mod 快捷键列表 |
| `save_suite_note` | `SaveSuiteNoteRequest` | `SimpleOk` | 保存或清除用户对该 Mod 的中文备忘笔记 |
| `list_all_hotkeys` | *(无)* | `GlobalHotkeysResponse` | 并发扫描全库 `config.json` 提取全部 SMAPI 快捷键并检测已启用 Mod 抢键冲突 |
| `search_nexus_mods` | `NexusSearchRequest` | `NexusSearchResponse` | 免 API Key 公开 Nexus GraphQL v2 检索（支持关键词排序分页与 N 网尾号/URL 直查，并标记本地已安装状态） |
| `get_nexus_mod_bundle` | `NexusModIdPayload` | `NexusModBundleResponse` | 拉取 N 网 Mod 文件列表（推荐主文件）并自动联动检索适配中文汉化 Mod 及其最新文件 |
| `install_nexus_bundle` | `InstallNexusBundleRequest` | `InstallNexusBundleResponse` | Premium 一键并发下载并按本体→汉化同事务解压进所选中文分类+绑定配对；Free 合规持久化目标分类并返回官方直达页经 `nxm://` 接管 |

### I. V1.2 扩展：批量拉取与汉化 Mod 简介 + 三源更新内容标注（5 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `sync_suite_summaries` | `SyncSummariesRequest` | `SyncSummariesResult` | 免 API Key 批量拉取全库 Nexus 简介与封面图并缓存至 SQLite |
| `translate_suite_summaries` | `TranslateSummariesRequest` | `TranslateSummariesResult` | 单条/批量可断点续翻汉化英文 Mod 简介（自动跳过原版中文、复用 LLM/Ollama/MyMemory 并纳入本地中文检索） |
| `save_suite_summary_zh` | `SaveSuiteSummaryZhRequest` | `SimpleOk` | 手动编辑或清除指定 Suite 的中文简介 |
| `fetch_suite_changelog` | `FetchChangelogRequest` | `SuiteChangelogResponse` | 三源聚合更新内容（Nexus GraphQL `changelogText`/`description` + GitHub Releases + 有 Key 时补查 `changelogs.json`），清洗 BBCode 后缓存 |
| `translate_suite_changelog` | `TranslateChangelogRequest` | `SuiteChangelogResponse` | 将更新日志条目一键译为中文并按版本缓存 |

### J. V1.3 扩展：SMAPI 官方兼容状态、缺前置一键装、日志分享（4 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `translate_compat_summaries` | `TranslateCompatRequest` | `TranslateCompatResult` | 把 smapi.io 兼容说明原文译成中文并按原文缓存（复用简介翻译引擎；列表默认句式由本地 `explain_zh` 覆盖，不再翻译） |
| `resolve_missing_deps` | *(无)* | `MissingDepsResponse` | 把全部 `missing_required` / `outdated_dep` 目标 UniqueID 发给 smapi.io `/api/v3.0/mods`（`IncludeExtendedMetadata`），得到准确名字、N 网 ID / GitHub / 其他页面与最新版本；N 网模组再用 GraphQL 查主文件与 `modRequirements`，把前置的前置递归算进来（最多 3 层，按 Nexus ID 与 UniqueID 去重，跳过 SMAPI 本体和已安装的）；查不到的 `found=false` 并给出 `not_found_reason` |
| `install_missing_deps` | `InstallMissingDepsRequest` | `InstallMissingDepsResponse` | 批量安装前置。V1.4（M8）起分两步：先把这一批全部下载进暂存区（N 网条目复用 `install_nexus_bundle` 只下载不装；免费账号登记分类并返回官方文件页，经 `nxm://` 接管；GitHub 条目下载唯一 ZIP 发布包），再把已下载的**装成一个事务**（`job_id`）；整批组装失败时退回逐项装（`job_ids` 有多个）。用 `rollback_jobs` 可把这一批一起撤掉。逐条返回 `installed` / `open_page` / `failed` |
| `upload_smapi_log` | `UploadSmapiLogRequest` | `UploadSmapiLogResponse` | 仅在 `confirmed=true`（前端明确点击并二次确认）时，把日志以表单字段 `input` POST 到 `https://smapi.io/log`，从 302 跳转的 `/log/<id>` 得到分享链接；`redact_username` 默认开启，上传前把 `Users\<名字>`、`/home/<名字>` 等路径里的电脑用户名替换为 `<用户名>`。绝不自动上传 |

V1.3 数据字段：`ModSuite.compat: SmapiCompat`（`status` 规范为 `ok` / `optional` / `workaround` / `unofficial` / `broken` / `abandoned` / `obsolete` / `unknown`，以 SMAPI 源码 `ModCompatibilityStatus` 为准；`summary` 原文、`summary_zh` 缓存译文、`explain_zh` 大白话说明、`broke_in`、`links: CompatLink[]`（`unofficial` 非官方修复版 / `alternative` 替代模组 / `page`），`unofficial_version` / `unofficial_url`、`suggested_is_unofficial`（smapi.io 的 suggestedUpdate 指向非官方修复版，不再当作作者新版）、`has_unofficial_update`、`is_problem`）；`ModSuite.smapi_status` 与 `compat.status` 相同；`OverviewCounts.compat_broken_count`（broken + obsolete + abandoned）与 `compat_unofficial_count`。

### K. 更新流修复、多目标汉化合集、词条措辞采用与免费队列追踪（4 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `apply_updates_batch` | `ApplyUpdatesBatchRequest` | `ApplyUpdatesBatchResponse` | 一键下载所有未暂缓更新（本体 + 汉化 + 合集拆分，跳过同源已装最新）→ 自动安装确定项（`ready`、无直改风险、无冲突）→ 拿不准与缺文件 ID 项留待确认 → 自动刷新状态并返回一句话摘要与可撤销 `install_job_id`；游戏运行中仅下载不安装 |
| `mark_staging_pairings_up_to_date` | `MarkStagingPairingsRequest` | `MarkStagingPairingsResult` | 不安装暂存汉化包（例如玩家在合集确认卡上选择「保留现有汉化」），仅把该来源关联的全部汉化配对回写为已是最新，默认同时移除暂存项 |
| `adopt_i18n_wording` | `AdoptI18nWordingRequest` | `AdoptI18nWordingResult` | 在 `merge_missing` 保留本地已有中文后，按条（`entries`）或按安装任务整体（`job_id` + 可选 `unique_id`/`keys`）采用新版汉化包里的不同措辞 |
| `mark_queue_download_waiting` | `QueueDownloadTrackRequest` | `SimpleOk` | 免费账号点击「去 N 网下载 / 下载汉化」后标记队列行状态为 `waiting_browser`（或传入 `status: "idle"` 清除），配合 `get_update_queue` 输出每行 `idle / waiting_browser / downloading / ready / installed` 进度态 |

**新增字段摘要（均向后兼容，Rust 侧带 `#[serde(default)]`）**：
- `OverviewCounts`：新增 `active_updatable`（未暂缓可更新主计数）、`deferred_updatable`（已暂缓但有更新数）；`base_updatable` / `both_updatable_synced` / `translation_lagging` / `translation_only_update` / `direct_cn_warning` 仅统计未暂缓项。
- `TranslationPairing`：新增 `installed_file_id`；`SavePairingRequest`：新增 `installed_file_id`、`confirm_installed_version`。
- `QueueTranslationLink`：新增 `installed_file_id`、`has_update`、`needs_manual_file_selection`、`manual_selection_reason`、`download_status`；`QueueItem`：新增 `download_status`、`base_download_status`；`UpdateQueueResponse`：新增 `active_total`、`deferred_total`（`active_total` 不含只有非官方修复版的条目；`apply_updates_batch` 也跳过 `update_kind=unofficial` 的条目，不计入待处理）。
- `StagingItem`：新增 `source_key`、`linked_suite_keys`、`sub_targets: StagingSubTarget[]`；`UpdateStagingRequest`：新增 `sub_target_selections`、`sub_target_overrides`。拿不准（`ambiguous`）的子项在 `sub_target_selections` 里设为 `false` 时改为 `skipped_by_user`，不再挡住其余子项安装；要装它需先用 `sub_target_overrides` 指定目标组件 `rel_path`。
- `merge_missing`：本地已有中文默认保留并记为措辞差异；但本地那条为空、或与该模组 `i18n/default.json`（新旧包任一）的英文原文相同（即其实没翻译）时，直接采用新版中文，不记为措辞差异。
- `DownloadBatchResult`：新增 `skipped`（同源已装且仍最新跳过计数）。
- `InstallActionResult`：新增 `skipped_wording_diff_count`、`wording_diffs: I18nWordingDiffItem[]`；`InstallJobReport`：新增 `skipped_wording_diff_count`。
- `SettingsPublic` / `UpdateSettingsRequest`：新增 `auto_install_nxm_ready`（收到 N 网 `nxm://` 下载后确定项自动安装，默认 `false`）。

### L. V1.3 扩展：NPC 图鉴与美化改动透视（2 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `list_npcs` | *(无)* | `NpcListResponse` | 返回当前模组库识别到的全部 NPC 卡片（46 位统一原版角色 + Content Patcher `Data/Characters` / `Data/NPCDispositions` / `Load` 新增角色），含中英文名、来源、可送礼标记、立绘头像引用（优先推测生效立绘模组，无立绘模组的原版角色纯 Rust 解码 `Content/Portraits/*.xnb`）、7 类改动计数、Load 冲突标记及扫描指纹缓存信息 |
| `get_npc_detail` | `NpcDetailRequest` | `NpcDetailResponse` | 返回单个 NPC 按 7 大类别（`portrait` 立绘 / `appearance` 外观行走图 / `dialogue` 对话 / `schedule` 日程 / `character_data` 角色数据 / `gift_tastes` 礼物喜好 / `events` 事件粗略提及）分组的模组改动明细（含已停用模组、`When`/动态 Token 按条件生效标记、同目标重复 `Load` 冲突、`EditImage` Priority+拓扑加载序最终生效推测，以及可直接传给 `read_preview_images` 的美化预览资源引用与原版默认立绘对照） |

### M. V1.4：批量撤销、闪退识别、闪退二分排查（9 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `rollback_jobs` | `RollbackJobsRequest` | `RollbackJobsResult` | 一次撤销一批事务（一键更新的 `install_job_ids`、缺前置的 `job_ids`）：按创建时间从晚到早逐个撤，遇到撤不了的就停，返回已撤 / 已撤过跳过 / 失败的那个和原因 / 剩下没撤的 |
| `get_last_game_exit` | *(无)* | `GameExitVerdict \| null` | 最近一次由管家启动的游戏退出时的判断（存于数据目录 `last_game_exit.json`） |
| `bisect_preview` | `BisectPreviewRequest` | `BisectPreview` | 开始排查前的预览：全部启用的模组数（按套件计，不含 SMAPI 自带组件）、最近 N 天（默认 7）有管家安装记录的模组数与名字、默认范围（有记录选 `recent`）、两种范围的预计轮数（约 ⌈log2 n⌉+1，最多 2⌈log2 n⌉）、存档数 |
| `bisect_start` | `BisectStartRequest` | `BisectState` | 游戏须已关闭。快照全部组件的启用状态存进 SQLite（`bisect` 表）→ 用 `backup_save` 给每个存档备份一次 → 切换到第 1 轮。同时只能有一次排查 |
| `bisect_status` | *(无)* | `BisectState \| null` | 进行中（或已出结果、待收尾）的排查；管家重启后照样能读到。含本轮之后的游戏退出判断 `last_exit`、存档是否被改（`saves_changed`）、模组目录是否和本轮应有的状态一致（`state_mismatch`） |
| `bisect_answer` | `BisectAnswerRequest` | `BisectState` | 玩家对本轮的回答：`bad` 还出问题 / `good` 正常 / `skip` 这轮不算（模组不变）/ `reapply` 重新应用本轮开关状态。推进状态机并通过事务切换（`.` 前缀改名，`perform`，事务类型 `bisect`）切到下一轮 |
| `bisect_restore_saves` | *(无)* | `BisectState` | 把排查期间被改过的存档恢复到排查前的备份（复用 `restore_save_backup`，恢复前另备份一次） |
| `bisect_report` | *(无)* | `BisectReport` | 结果页：嫌疑模组的版本、是否有新版、smapi.io 兼容状态与非官方修复版、出问题那一轮日志里提到它的行、能对上的日志医生规则（`SmapiLogIssue`） |
| `bisect_finish` | `BisectFinishRequest` | `BisectFinishResult` | 收尾：`restore` 恢复到开始时的启用状态；`keep_suspects_disabled` 恢复但嫌疑模组和依赖它的模组保持停用。随时可调用（即“中止并恢复原样”）。事务类型 `bisect_restore` |

**V1.4 新增 / 变更字段**：
- `InstallMissingDepsResponse`：新增 `job_ids: string[]`、`job_id: string | null`。
- `JobRecord.job_type`：新增 `bisect`、`bisect_restore`。
- `GameExitVerdict`：`kind`（`normal` / `crash` / `uncertain`）、`title_zh`、`reasons`、`exit_code` / `exit_code_text`（大数字显示 0xC0000005）、`run_secs`、`launched_at` / `exited_at`、`crash_log_found`（本次运行期间写了 `ErrorLogs/SMAPI-crash.txt`）、`mods_loaded`、`excerpt`（日志最后几条报错）、`log_snapshot`（数据目录下 `exit_logs/` 里的日志副本）。
- 二分排查的单位是套件（一个模组的组件一起开关）；SMAPI 自带组件（UniqueID 以 `SMAPI.` 开头）不参与；开着的模组，它必需的前置（`Dependencies` 里 `IsRequired` 的和 `ContentPackFor`）一定开着；前置被停时依赖它的模组一起停。
- `OverviewCounts.active_updatable` 是「可更新」的唯一口径：侧栏「更新与安装」、顶栏「检查更新」、首页待办、更新页标题都用它（未暂缓、有本体或配对汉化新版）。
- 资产库「有问题」（`SuiteQuery.has_issues_only`、`CategoryNode.issues`）不再包含扫描阶段的直改中文候选（`direct_cn_risk`）。
- `smapi_log`：SMAPI 的致命错误级别 `CRITICAL` 计入报错。

*(启停模组直接复用现有 `toggle_mods` 命令，切换后扫描指纹自动失效重算；`scan_mods`、`toggle_mods` 等本地改 Mods 命令，以及 `install_nexus_bundle` / `install_missing_deps` / `apply_updates_batch` / `ingest_nxm_url` 等后台安装命令完成后都会随模组库快照一起清空 NPC 缓存。)*

### N. NPC 外观选择与内置 SMAPI 模组联动（8 个）
| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `get_npc_look_status` | *(无)* | `NpcLookStatus` | 查询内置 SMAPI 模组 `SdvModManager.NpcLook` 是否已安装、是否启用、已装版本与管家内置版本、`looks.json` 最近生成时间、可切换 NPC 数量、已自定义数量及最近清理的失效选择 |
| `install_npc_look_mod` | *(无)* | `NpcLookModActionResult` | 安装、启用或更新内置 SMAPI 模组（走现有事务机制可从后悔药撤销；更新时保留 `config.json`、`choices.json` 与 `cache/`；完成后自动生成 `looks.json` 并清理失效 `choices.json`；游戏运行中拒绝） |
| `disable_npc_look_mod` | *(无)* | `NpcLookModActionResult` | 通过 `.` 前缀原子停用内置 SMAPI 模组（走现有事务机制可从后悔药撤销；游戏运行中拒绝） |
| `get_npc_look_summary` | *(无)* | `NpcLookSummaryResponse` | 汇总全部可切换外观的 NPC（供图鉴卡片打角标）：含每个 NPC 的立绘/行走图候选数、当前选择、`portraiture_managed`、`has_partial_option` 以及按 `id` 并集合并后的候选套列表 `sets: [{ id, name, has_portrait, has_sprite }]` |
| `get_npc_look_candidates` | `NpcDetailRequest` | `NpcLookCandidatesResponse` | 获取指定 NPC 的立绘与行走图候选列表：每个 Option 含 `preview`（复用现有 `NpcAvatarRef` 与 `read_preview_images` 预览链路）、`partial` 与中文 `notes`、变体标签列表、默认与当前选中态，以及按套合并列表 `sets` |
| `set_npc_look_choice` | `SetNpcLookChoiceRequest` | `SetNpcLookChoiceResult` | 设置指定 NPC 的外观选择，支持 `kind: "portrait" | "sprite" | "both"`（`both` 把同一 `option_id` 写入立绘与行走图，对某类型不存在该套时写 `null`/默认；`option_id: null` 恢复默认）。原子写 `choices.json`，**游戏运行中也可调用**，内置模组每 2 秒轮询热切换 |
| `reset_npc_look_choices` | `ResetNpcLookChoicesRequest` | `ResetNpcLookChoicesResult` | 批量将全部或指定 `npc_ids` 的外观选择（可选 `kind: "both" | "portrait" | "sprite"`）重置为默认，原子写回 `choices.json`，游戏运行中也可调用 |
| `apply_npc_look_set_to_all` | `ApplyNpcLookSetToAllRequest` | `ApplyNpcLookSetToAllResult` | 「全员换成…」：把候选里有 `set_id` 这一套的 NPC 都设成它，没有这一套的 NPC 保持不变。`kind`（默认 `both`）：`both` 与单个 NPC 的整套切换一致（这一套缺某一类时那一类回到默认），`portrait` / `sprite` 只看并只改这一类。一次原子写 `choices.json`，游戏运行中也可调用。返回 `applied_count`（设成它的，含原本就是它的）、`changed_count`（选择真的变了的）、`skipped_count`（没有这一套、保持不变的）、`applied_npc_ids`；没有任何 NPC 有这一套时报 `NOT_FOUND`，内置模组未安装或参数不对时报 `INVALID_INPUT` |

**新增字段与自动同步说明（向后兼容）**：
- `ModComponent.is_builtin` / `ModSuite.is_builtin`：扫描器把 `UniqueID == "SdvModManager.NpcLook"` 标为内置组件，自动跳过远端更新检查、更新队列、汉化配对与词典工坊、互斥组建议及 NPC 改动统计。
- 自动重建 `looks.json`：在 `scan_mods`、`toggle_mods`、`select_exclusive_option`、`switch_profile`、`apply_staging`、`uninstall_suites`、`restore_trash`、`rollback_job`、`save_mod_config`、`restore_mod_config_backup` 完成后，若内置模组已安装则自动重算 `looks.json`（原子写，内容忽略 `generatedAt` 未变时不写盘），同时清理 `choices.json` 中已失效的选项回退默认，并通过对应响应的 `npc_look_cleaned_choices` 字段及 `app_event` 事件 `"npc_looks_updated"` 通知前端。

- 二分排查（M 节）期间同步 `looks.json` 不清理 `choices.json`（被临时停掉的美化模组上的选择先留着，内置模组遇到找不到的方案会回退默认）；`bisect_finish` 恢复启用状态后再同步一次，这时才清理真正失效的选择。内置模组不参与二分排查，不进候选和快照。

```ts
interface ApplyNpcLookSetToAllRequest { set_id: string; kind?: "both" | "portrait" | "sprite" | "hd" | null }
interface ApplyNpcLookSetToAllResult {
  set_id: string; set_name: string; kind: string;
  applied_count: number; changed_count: number; skipped_count: number;
  applied_npc_ids: string[]; message: string;
}
```

### O. V1.5：存档安全提醒、版本变更拦截、从存档启动、汉化总览与嵌套停用（新增 3 个命令）

| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `launch_for_save` | `LaunchForSaveRequest` | `LaunchForSaveResponse` | **F3 按存档启动**：根据指定存档文件夹查找已绑定玩法方案。未绑定任何方案时直接启动并返回 `launched_unbound`（附当前方案供前端提示绑定）；绑定多个方案且未传 `chosen_profile_id` 时返回 `choose_profile` 与候选方案；绑定单个（或已选定）方案时先预检 F1 停用存档内容风险（有风险且 `confirm_save_risk=false` 时返回 `needs_save_risk_confirm`）与 F2 游戏/SMAPI 版本变化（未确认时返回 `needs_version_confirm`），通过后原子切换到目标方案、自动备份该存档并启动游戏 |
| `resolve_save_profile_mismatch` | `ResolveSaveProfileMismatchRequest` | `SimpleOk` | **F3 处理存档-方案不一致提醒**：`action="dismiss"` 仅关闭提醒；`action="rebind_to_played"` 在单事务内将该存档从原绑定方案解绑并改绑到上次实际游玩的方案（`played_profile_id`），同时清除不一致提醒 |
| `get_localization_overview` | *(无)* | `LocalizationOverviewResponse` | **F4 汉化总览**：排除管家内置模组与 `SMAPI.*` 自带组件后，将全库套件按中文情况归入固定 1..=8 类（作者自带中文 / 国人原创或本来就是中文 / 外部覆盖已登记来源 / 外部覆盖未登记来源 / 独立汉化模组 / 直接改了中文 / 没有文字的模组 / 有文字但没有中文），返回每类计数、套件名单与面向玩家的一句话说明 |

*(第一阶段契约落地期间，上述 3 个新增命令在后端暂返回错误码 `NOT_IMPLEMENTED`，第二阶段填入完整实现。)*

---

#### O.1 F1 存档安全 A：停用/卸载/切换方案前提醒「会往存档里加东西」的模组

不新增独立命令，统一复用现有套件查询与 `dry_run` 预览命令，遵循 **「预览返回风险 → 前端弹窗确认（可先备份存档）→ 执行」** 模式（闪退二分排查开始前已全量备份全部存档并跟踪存档改动，不额外拦截）：

- **套件新增字段（`ModSuite`，随 `list_suites` 与 `get_suite_detail` 自动返回）**：
  - `adds_to_save: boolean`（默认 `false`）：该套件是否会往存档里新增持久化内容（纯美化、改数值、汉化包均为 `false`）。
  - `save_content: SaveContentEntry[]`（默认 `[]`）：按类别汇总的依据列表。每项含：
    - `category`: `"items"`（物品）| `"locations"`（地点）| `"npcs"`（角色，直接复用角色图鉴已算好的非幕后新增角色）| `"buildings"`（建筑）| `"crops"`（作物或果树）| `"farms"`（农场类型）| `"other"`（其他，如自定义农场动物等）
    - `label_zh`: 面向玩家的类别名（如 `"物品"`、`"地点"`、`"角色"`）
    - `count`: 新增数量（整数）
    - `summary_zh`: 面向玩家的大白话短句（如 `"新增 129 种物品"`、`"新增地点 86 处"`、`"新增角色：艾莉莎、科琳 等 58 人"`）
    - `examples`: 代表性条目中文名或名称样例（最多 5 项，默认 `[]`）
- **筛选参数扩展（`SuiteQuery`）**：
  - `adds_to_save_only?: boolean | null`（默认 `null`）：为 `true` 时仅返回 `adds_to_save == true` 的套件。
- **四个预览/执行入口新增风险字段**：
  1. **停用预览 `preview_disable_impact`**（`DisableImpactResponse`）与 **`toggle_mods`**（`ToggleModsResult`，`enable=false` 时计算）：
     - `save_content_risks: SaveContentRiskItem[]`（默认 `[]`）：本次要停用的目标套件（`reason_kind: "direct"`）及连带失效的已启用下游套件（`reason_kind: "cascade"`，`via_suite_name` 给出前置名）中所有 `adds_to_save == true` 的套件。
     - `DisableImpactResponse` 同时附带 `active_bound_save_folder: string | null` 与 `active_bound_save_farm_name: string | null`（当前激活方案绑定的存档，无绑定时为 `null`，供前端点「先备份存档再停用」时自动定位或弹窗让玩家选存档，调用现有 `backup_save` 后再调 `toggle_mods`）。
  2. **卸载预览与执行 `uninstall_suites`**：
     - `UninstallRequest` 新增 `dry_run?: boolean`（默认 `false`）：`dry_run=true` 时不搬移任何目录、不写事务，仅计算 `orphan_translations` 与 `save_content_risks`。
     - `JobReport` 新增 `dry_run: boolean`（默认 `false`）与 `save_content_risks: SaveContentRiskItem[]`（默认 `[]`）。
  3. **玩法方案切换预览 `switch_profile`**（`ProfileSwitchReport`，前端在 `ProfileSwitchDialog` 打开时已固定调用 `dry_run: true`）：
     - 新增 `save_content_risks: SaveContentRiskItem[]`（默认 `[]`）：切换到目标方案时**从启用变为停用**的组件所属套件中 `adds_to_save == true` 的列表。
     - 新增 `active_bound_save_folder: string | null`、`active_bound_save_farm_name: string | null`（切换前原激活方案绑定的存档）。
  4. **互斥单选组切换 `select_exclusive_option`**（`ExclusiveSelectResult`）：
     - 新增 `save_content_risks: SaveContentRiskItem[]`（默认 `[]`），`dry_run: true` 时返回将被换下的模组存档风险。
- **错误码**：沿用原命令错误码（`GAME_RUNNING`、`NOT_FOUND`、`INVALID_INPUT`、`JOB_RUNNING`、`IO_ERROR`）。
- **示例 JSON（`DisableImpactResponse` / `ProfileSwitchReport` 中的风险片段）**：
  ```json
  {
    "target_component_count": 5,
    "affected_dependents": [],
    "active_bound_save_folder": "太阳_413137557",
    "active_bound_save_farm_name": "太阳",
    "save_content_risks": [
      {
        "suite_key": "nexus:7286",
        "display_name": "Ridgeside Village",
        "category": "[1]里村",
        "reason_kind": "direct",
        "via_suite_name": null,
        "save_content": [
          {
            "category": "npcs",
            "label_zh": "角色",
            "count": 58,
            "summary_zh": "新增角色：弗洛尔、科琳、吉奥 等 58 人",
            "examples": ["弗洛尔", "科琳", "吉奥", "凯希", "崔妮"]
          },
          {
            "category": "items",
            "label_zh": "物品",
            "count": 232,
            "summary_zh": "新增 232 种物品",
            "examples": []
          },
          {
            "category": "locations",
            "label_zh": "地点",
            "count": 86,
            "summary_zh": "新增地点 86 处",
            "examples": []
          }
        ]
      }
    ]
  }
  ```

---

#### O.2 F2 存档安全 B：游戏或 SMAPI 更新后，启动前拦截一次

不新增独立命令，直接扩展现有 `launch_game`（以及内部复用它的 `launch_for_save`）：

- **触发时机与状态持久化**：
  1. 每次从管家启动游戏并成功运行（以及读到 `SMAPI-latest.txt` 日志头）时，在便携数据库中记录基线：`Stardew Valley.dll` 与 `StardewModdingAPI.dll` 的文件指纹（大小 + 修改时间）及版本号（优先直接读取 PE DLL `VS_VERSIONINFO` 版本资源，回退 `deps.json` / 日志头）。
  2. **首次启动**（数据库尚无历史指纹记录）：**不拦截**，直接正常启动并记录首份基线。
  3. **后续启动前**：比对两份 DLL 当前指纹与上次确认基线。若任一指纹变化且 `payload.acknowledge_version_change == false`：
     - **不启动游戏进程**，返回 `launched: false, pid: null, version_change: VersionChangeCheck`；
     - 前端弹出版本变化检查框（「先备份全部存档再启动」→ 传 `acknowledge_version_change: true, backup_all_saves: true` 重新调用 `launch_game`；「仍然启动」→ 传 `acknowledge_version_change: true` 重新调用；「去检查更新」→ 跳至更新页）；
     - 玩家确认启动后，后端立即将新指纹写入基线，**同一版本变化此后不再重复拦截**。
- **扩展字段**：
  - `ModComponent`：新增 `minimum_game_version: string | null`（默认 `null`，解析自 `manifest.json` 的 `MinimumGameVersion`）。
  - `LaunchGameRequest`：
    - `acknowledge_version_change?: boolean`（默认 `false`）
    - `backup_all_saves?: boolean`（默认 `false`）
  - `LaunchGameResult`：
    - `backups_created?: SaveBackupRecord[]`（默认 `[]`，`backup_all_saves=true` 时创建的全量存档备份）
    - `version_change?: VersionChangeCheck | null`（默认 `null`）
- **错误码**：`GAME_RUNNING`（游戏已在运行）、`NOT_FOUND`（找不到 `StardewModdingAPI.exe`）、`INVALID_INPUT`、`IO_ERROR`。
- **示例 JSON（`launch_game` 检测到游戏更新而 SMAPI 未更新、返回拦截结果）**：
  ```json
  {
    "launched": false,
    "pid": null,
    "backup_created": null,
    "backups_created": [],
    "warning": null,
    "version_change": {
      "game_changed": true,
      "smapi_changed": false,
      "old_game_version": "1.6.14",
      "new_game_version": "1.6.15",
      "old_smapi_version": "4.5.2",
      "new_smapi_version": "4.5.2",
      "smapi_lagging_behind_game": true,
      "summary_zh": "星露谷从 1.6.14 更新到了 1.6.15，但 SMAPI 还是 4.5.2",
      "advice_zh": [
        "游戏本体刚更新过，SMAPI 还没跟着更新，直接开玩可能会闪退或进不去。",
        "建议先去检查 SMAPI 和模组更新，或者先备份全部存档再试着启动。"
      ],
      "unmet_api_mods": [],
      "unmet_game_mods": [],
      "compat_problem_mods": [
        {
          "suite_key": "nexus:20599",
          "display_name": "多角恋甜蜜的床",
          "installed_version": "1.4.2",
          "enabled_state": "enabled",
          "reason_kind": "compat_unofficial",
          "required_version": null,
          "reason_zh": "兼容列表提示当前版本有问题，可前往更新页获取非官方修复版",
          "has_update": true
        }
      ]
    }
  }
  ```

---

#### O.3 F3 从存档启动与存档-方案不一致提醒

1. **现有结构扩展**：
   - `SaveGameInfo`（`list_saves` 返回项）：新增 `bound_profile_names: string[]`（默认 `[]`，与 `bound_profile_ids` 一一对应的方案名称）。
   - `OverviewResponse`（`get_overview`）：新增 `save_profile_mismatch: SaveProfileMismatchNotice | null`（默认 `null`）。打开管家首页或游戏退出触发总览刷新时自动携带。
   - `GameExitVerdict`（`get_last_game_exit` 与 `game_status_changed` 退出事件 `data.exit`）：
     - `loaded_save_folders: string[]`（默认 `[]`）：游戏退出时流式扫描本次 `SMAPI-latest.txt` 中的 `[HH:MM:SS TRACE SMAPI] Context: loaded save '<SaveFolderName>', starting ...` 行提取本次实际读过的存档（若日志缺失则以运行期间 `SaveGameInfo` 文件修改时间变化兜底）。
     - `save_profile_mismatch: SaveProfileMismatchNotice | null`（默认 `null`）：若本次读过的存档绑定了方案，且当时的激活方案不在该存档的 `bound_profile_ids` 中，则持久化记录一条不一致提醒（未绑定任何方案的存档绝不提醒）。
     - 当玩家后续通过 `switch_profile` 切到该存档绑定的方案，或调用 `resolve_save_profile_mismatch` 处理后，提醒自动清除。

2. **新命令 `launch_for_save`**：
   - **参数 `LaunchForSaveRequest`**：`{ save_folder, chosen_profile_id?, dry_run?, confirm_save_risk?, extra_backup_save_folder?, acknowledge_version_change?, backup_all_saves?, backup_save?, extra_args? }`
   - **返回值 `LaunchForSaveResponse.status` 分支**：
     - `"choose_profile"`（`binding_state: "multiple"`）：该存档绑定了多个方案且未传 `chosen_profile_id`，返回 `candidate_profiles` 供前端弹窗让玩家挑一个。
     - `"needs_save_risk_confirm"`：需要切换到目标方案，且切换会停用 `adds_to_save == true` 的已启用模组，而 `confirm_save_risk == false`。`switch_report` 内含完整差分与 `save_content_risks`，前端复用 F1 风险弹窗确认后带 `confirm_save_risk: true` 重调。
     - `"needs_version_confirm"`：F2 检测到游戏或 SMAPI 版本变化且 `acknowledge_version_change == false`，返回 `version_change` 供前端复用 F2 检查框。
     - `"launched"`（`binding_state: "single"` 或 `"multiple"` 已选定）：已完成方案切换（若原本就处于目标方案且目录无漂移则跳过重命名）、自动备份了 `save_folder` 并启动 SMAPI，`launch_result` 非空。
     - `"launched_unbound"`（`binding_state: "unbound"`）：该存档没有绑定任何方案，已照常启动游戏，并返回当前 `active_profile` 供前端提示「要把当前方案绑定给这个存档吗？」。
     - `"dry_run"`：`dry_run == true` 且无多方案/风险拦截时的只读预检结果。
   - **错误码**：`GAME_RUNNING`、`NOT_FOUND`（存档或指定的 `chosen_profile_id` 不存在）、`INVALID_INPUT`（路径越界或 `chosen_profile_id` 不合法）、`JOB_RUNNING`、`IO_ERROR`、`NOT_IMPLEMENTED`（第一阶段占位）。
   - **示例 JSON（`launch_for_save` 成功切方案并启动 & `SaveProfileMismatchNotice`）**：
     ```json
     {
       "status": "launched",
       "binding_state": "single",
       "save_folder": "太阳_413137557",
       "farm_name": "太阳",
       "candidate_profiles": [],
       "applied_profile": {
         "id": "prof_sve",
         "name": "SVE 大型扩展档",
         "description": "",
         "color": "#507A5A",
         "bound_save_folder": "太阳_413137557",
         "enabled_count": 364,
         "disabled_count": 120,
         "is_active": true,
         "created_at": "2026-12-10T08:00:00Z",
         "updated_at": "2026-12-16T10:00:00Z"
       },
       "active_profile": null,
       "switch_report": {
         "profile_id": "prof_sve",
         "profile_name": "SVE 大型扩展档",
         "job_id": "9f12c3a4b5d647e890123456789abcde",
         "enabled_count": 12,
         "disabled_count": 0,
         "unchanged_count": 472,
         "missing_components": [],
         "save_content_risks": [],
         "active_bound_save_folder": null,
         "active_bound_save_farm_name": null
       },
       "extra_backup_created": null,
       "version_change": null,
       "launch_result": {
         "launched": true,
         "pid": 24680,
         "backup_created": {
           "backup_id": "bkp_001",
           "save_folder": "太阳_413137557",
           "farm_name": "太阳",
           "label": "按存档启动前自动备份",
           "archive_path": "D:\\SDV-Mod-Manager\\data\\save_backups\\bkp_001.zip",
           "size_bytes": 18452011,
           "created_at": "2026-12-16T10:30:00Z"
         },
         "warning": null,
         "version_change": null
       },
       "message": "已切换到方案「SVE 大型扩展档」、备份存档「太阳」并启动游戏"
     }
     ```
     `OverviewResponse.save_profile_mismatch` 示例：
     ```json
     {
       "save_folder": "太阳_413137557",
       "farm_name": "太阳",
       "farmer_name": "阿太阳",
       "played_profile_id": "prof_light",
       "played_profile_name": "轻量美化方案",
       "bound_profile_ids": ["prof_sve"],
       "bound_profile_names": ["SVE 大型扩展档"],
       "detected_via": "smapi_log",
       "recorded_at": "2026-12-16T10:45:12Z",
       "message_zh": "上次你用「轻量美化方案」玩了绑定「SVE 大型扩展档」的存档「太阳」"
     }
     ```

3. **新命令 `resolve_save_profile_mismatch`**：
   - **参数 `ResolveSaveProfileMismatchRequest`**：`{ "action": "dismiss" | "rebind_to_played" }`
   - **触发时机**：玩家在不一致提醒条上点击「知道了」（`dismiss`）或「改成绑定方案 A」（`rebind_to_played`，要求提醒里的 `played_profile_id` 非空且仍存在，将该存档原有的其他方案绑定清空并绑定到 `played_profile_id`）；点击「切到方案 B」则直接走现有 `switch_profile` 流程，切换成功后后端自动清除该提醒。
   - **错误码**：`INVALID_INPUT`（`action` 非法，或 `played_profile_id` 为空时请求 `rebind_to_played`）、`NOT_FOUND`（目标方案已删除）、`DB_ERROR`、`NOT_IMPLEMENTED`（第一阶段占位）。

---

#### O.4 F4 汉化总览：`get_localization_overview`

- **参数**：无。
- **排除范围**：管家内置组件（`is_builtin == true`，如 `SdvModManager.NpcLook`）及 SMAPI 自带组件（`UniqueID` 以 `SMAPI.` 开头，如 `Console Commands`、`Save Backup`）不计入 `total_suites` 与 8 类列表，单独统计在 `excluded_builtin_count`。
- **返回值 `LocalizationOverviewResponse`**：固定按 `order: 1..=8` 返回 8 个分组（数量为 0 的分类也保留空数组）：
  1. `builtin_i18n` — 作者自带中文
  2. `native_cn` — 国人原创或本来就是中文
  3. `overlay_paired` — 外部覆盖汉化，已登记来源
  4. `overlay_unpaired` — 外部覆盖汉化，还没登记来源（前端提供「自动识别汉化来源」按钮）
  5. `standalone_translation_mod` — 独立的汉化模组
  6. `direct_content_cn` — 直接把中文写进了模组内容文件
  7. `no_text` — 没有文字的模组（前置框架、纯功能、纯贴图美化）
  8. `untranslated_with_text` — 有文字但还没有中文（前端提供「去补翻」按钮，`has_i18n_default == true` 时跳到「补翻缺的中文」并自动选中该模组）
- **错误码**：`NOT_FOUND`（`Mods/` 目录未配置或不存在）、`IO_ERROR`、`DB_ERROR`、`NOT_IMPLEMENTED`（第一阶段占位）。
- **示例 JSON**：
  ```json
  {
    "total_suites": 389,
    "excluded_builtin_count": 3,
    "total_pairings": 113,
    "hint_zh": "只有第 3、4 类外部覆盖安装的汉化需要登记来源，这样模组更新后管家才能提醒你重装汉化。",
    "groups": [
      {
        "kind": "builtin_i18n",
        "order": 1,
        "title_zh": "作者自带中文",
        "description_zh": "模组包里本来就带了中文词典，更新模组时会自动带上中文。",
        "count": 108,
        "items": [
          {
            "suite_key": "nexus:11115",
            "display_name": "Better Crafting",
            "category": "[1]功能性",
            "enabled_state": "enabled",
            "installed_version": "2.17.0",
            "nexus_mod_id": "11115",
            "pairing_count": 0,
            "pairing_names": [],
            "missing_zh_keys": 0,
            "has_i18n_default": true,
            "note_zh": "自带完整中文"
          }
        ]
      },
      {
        "kind": "untranslated_with_text",
        "order": 8,
        "title_zh": "有文字但没有中文",
        "description_zh": "含有英文词典或面向玩家的英文文本，可以用管家的补翻功能翻成中文。",
        "count": 24,
        "items": [
          {
            "suite_key": "nexus:18202",
            "display_name": "Ridgeside Village Seasonal Outfits",
            "category": "[1]里村",
            "enabled_state": "enabled",
            "installed_version": "1.5.0",
            "nexus_mod_id": "18202",
            "pairing_count": 0,
            "pairing_names": [],
            "missing_zh_keys": 157,
            "has_i18n_default": true,
            "note_zh": "含 157 条英文词条，可直接去补翻"
          }
        ]
      }
    ]
  }
  ```

---

#### O.5 F5 小修：退出状态立即复位与嵌套父子组件「随父模组停用」

1. **F5-1 关掉 SMAPI 黑窗口后加载状态立即复位**：
   - 根因与后端契约保证：原先后台进程轮询间隔 2 秒，且 `child` 退出瞬间立即发 `game_status_changed(running: false)` 时，前端触发 `get_health` / `get_overview` 可能撞上 Windows 进程表尚未回收完子进程的百毫秒窗口，把 `gameRunning` 重新刷回 `true`，叠加 `launch.phase="exited"`（`current=1, total=1`）导致首页卡片残留「正在加载模组 100%」、底栏残留「游戏加载中」。
   - V1.5 行为：后端改为事件驱动立即捕获 `StardewModdingAPI.exe` 退出，确认进程表不再残留本次退出的进程后再依次发送 `game_status_changed`（`data: { "game_running": false, "running": false, "exit": GameExitVerdict }`）与 `smapi_launch_update`（`current: 0, total: 0, data: { "phase": "exited" }`），期间 `get_health` / `get_overview` 保证返回 `game_running: false`。

2. **F5-2 嵌套子组件「随父模组停用」展示、计数与单独启用提醒**：
   - **不改 `ModComponent.enabled` 原口径**（仍为 `!folder_name.starts_with('.')`，保证预设快照、二分排查与事务改名语义完全兼容）。
   - **`ModComponent` 新增展示字段**：
     - `parent_disabled: boolean`（默认 `false`）：`rel_path` 中除自身目录名外的任意外层祖先目录以 `.` 开头时为 `true`（同时覆盖「父模组停用后其目录内的嵌套子模组」以及「外层 `.` 包装文件夹停用后其内部的模组」）。
     - `disabled_parent_name: string | null`（默认 `null`）：导致停用的外层父模组显示名（如 `"Better Junimos"`）或外层目录名。
   - **`ModSuite` 新增展示字段与停用计数口径**：
     - `parent_disabled: boolean`（默认 `false`）：套件内不存在任何实际可被 SMAPI 加载的组件（`enabled && !parent_disabled`），但存在至少一个 `enabled && parent_disabled` 的组件时为 `true`。界面展示「随父模组停用」。
     - `disabled_parent_name: string | null`（默认 `null`）。
     - `OverviewCounts` 与 `CategoryNode` 统计：凡 `s.enabled_state == "disabled" || s.parent_disabled` 的套件，统一计入 `disabled_suites` 与分类 `disabled`（不再误计入 `enabled_suites` 导致首页「这次会加载 N 个模组」虚高）。
   - **单独启用提醒（`ToggleModsResult.parent_disabled_warning`）**：
     - 当玩家调用 `toggle_mods`（`enable: true`）单独启用某个 `parent_disabled == true` 的子模组或子套件，而其外层停用的父模组并未在本次操作中一并启用时，`ToggleModsResult.parent_disabled_warning` 返回大白话提示（如 `"父模组「Better Junimos」正在停用中，单独启用它也不会被游戏加载。"`）。
   - **示例 JSON（`ToggleModsResult` 单独启用子模组提醒）**：
     ```json
     {
       "job_id": "8a91b2c3d4e546f7890123456789abcd",
       "changed_count": 1,
       "skipped_count": 0,
       "affected_dependents": [],
       "renamed_paths": [
         {
           "from": "[1]功能性/.BetterJunimos/.[CP] Better Junimos Config Wizard",
           "to": "[1]功能性/.BetterJunimos/[CP] Better Junimos Config Wizard"
         }
       ],
       "save_content_risks": [],
       "parent_disabled_warning": "父模组「Better Junimos」停用中，单独启用它也不会被游戏加载。"
     }
     ```

---

### P. 高清立绘：Portraiture 按角色选与无清单立绘包识别（V1.5）

本节定义内置模组 `SdvModManager.NpcLook` 与模组管家协同控制 `Portraiture`（`Platonymous.Portraiture`，并兼容 `Arborsm.PortraiturePlus`）按角色选择高清立绘，以及暂存区识别与确认安装无 `manifest.json` 散图立绘包的数据与 IPC 契约。**本节不新增独立 Tauri 命令，全部通过向后兼容字段扩展现有命令完成。**

#### P.1 `Mods/SdvModManager.NpcLook/looks.json` 高清槽位契约

- 顶层 `version` 保持 `1`（通过增量可选字段 `hd` 向后兼容扩展，管家与内置模组读写均兼容 `version: 1 | 2`；V1.4 旧版模组读取时自动忽略新增的 `hd` 属性，不崩溃）。
- `npcs.<NpcId>.portraitureManaged`：保留布尔字段，语义规范为「`Portraiture` 本体已启用，且该角色至少存在 1 个实际可用的高清立绘文件夹（不含固定项 `"vanilla"`）」。
- `npcs.<NpcId>.hd`（`HdLooksSlot`，JSON 为 `camelCase`）：新增高清立绘候选槽位：
  - `options: HdLookOption[]`：当该 NPC 没有任何可用的 Portraiture 高清文件夹时为空数组 `[]`；当至少有 1 个实际高清文件夹时，**第 1 项固定为 `"vanilla"`（不用高清，回退显示所选普通立绘）**，其后按直放文件夹 → 内容包 → `HDP` 聚合槽 → 侧载 HDP 包的稳定顺序排列各可用项。每项包含：
    - `id: string`：与写入 `choices.json` `hd` 字段的取值严格 1:1 一致——不用高清固定为 `"vanilla"`，其余项直接取对应的 Portraiture 运行时 `folder` 名；
    - `folder: string`：传给 Portraiture `TextureLoader.setPreset(npcName, folder)` 的精确运行时文件夹名（不用高清固定为 `"Vanilla"`；直放文件夹为 `Mods/Portraiture/Portraits/<目录名>` 的 `<目录名>`；`ContentPackFor` 为 `Platonymous.Portraiture` 或 `Arborsm.PortraiturePlus` 的内容包为该组件 `manifest.json` 的 `UniqueID`；HD Portraits 聚合槽为 `"HDP"`；开启 `SideLoadHDP*` 侧载的 HDP 格式 CP 包为该组件 `UniqueID`）；
    - `name: string`：面向玩家展示的友好名称（`"vanilla"` 为 `"不用高清（显示普通立绘）"`；直放文件夹为目录名；内容包与侧载包优先取所属套件显示名或组件 `Name`；`HDP` 为 `"HD Portraits 整合 (HDP)"`）；
    - `sourceKind: "vanilla" | "direct_folder" | "content_pack" | "hdp_aggregate" | "hdp_sideload"`：来源类别；
    - `sourceUniqueId: string | null`：当 `sourceKind` 为 `"content_pack"` 或 `"hdp_sideload"` 时记录该内容包组件的 `UniqueID`（兼容区分 `Platonymous.Portraiture` 与 `Arborsm.PortraiturePlus` 内容包），直放文件夹与固定项为 `null`；
    - `suiteKey: string | null`：关联的模组套件 `suite_key`（直放文件夹指向 Portraiture 本体套件，内容包指向其所属套件），供前端缩略图预览与同套件识别使用；
    - `relPath: string | null`：相对于 `Mods/` 的目录路径（如 `"Portraiture/Portraits/Sophia"`）；
    - `variants: HdLookVariant[]`：扫描到的季节、地点或扩展条件变体明细，每项含 `season`（`"Spring" | "Summer" | "Fall" | "Winter" | null`）、`location`（如 `"Beach"` 或地图名，无则 `null`）、`extraTokens`（`PortraiturePlus` 扩展条件后缀数组，如 `["Indoor", "Makeup"]`、`["FlowerDance"]`）、`isAnimated`（是否带 `_anim_` 动态帧后缀）、`requiresPortraiturePlus`（是否依赖 `PortraiturePlus` 才能按条件命中，如大写季节后缀或室内外/节日后缀）、`label`（面向玩家的中文变体标签，如 `"常服"`、`"春"`、`"冬（室内·妆容）"`、`"海滩"`）；
    - `requiresPortraiturePlus: boolean`：该文件夹下该角色是否包含需启用 `PortraiturePlus` 才能命中的文件（本机未启用 `PortraiturePlus` 时在 `notes` 中附中文提醒）；
    - `notes: string[]`：面向玩家的中文补充说明；
    - `thumbnail: HdThumbnailSource | null`：缩略图来源元数据（`"vanilla"` 项为 `null`，前端直接展示该角色当前选中的普通立绘缩略图）。非空时含：
      - `kind: "mod_asset" | "cache_png"`：`.png` 原图直接标记 `"mod_asset"` 并通过 `suiteKey` + `assetId` 走 `read_preview_images`；`.xnb` 贴图由管家解码至 `Mods/SdvModManager.NpcLook/cache/<sha256>.png` 并标记 `"cache_png"`；
      - `file: string`：PNG 文件绝对路径；
      - `suiteKey: string | null` 与 `assetId: string | null`：相对于 `Mods/` 的安全资源路径（正斜杠）；
      - `width: number`、`height: number`、`tileSize: number`：贴图总宽高及 Portraiture 单格裁剪边长 `max(width / 2, 64)`（前端按左上角 `tileSize × tileSize` 正方形裁出默认第一格表情）。代表图挑选优先级：无后缀常服 `Name` → `Spring` → `Summer` → `Fall` → `Winter` → 按文件名字典序首张有效图。
  - `warnings: HdScanWarning[]`：扫描时发现的 Portraiture 不可读或会导致异常的文件告警（每项含 `relPath` 与中文 `reason`，如大写扩展名 `.PNG`/`.XNB`、`ContentPackFor: Platonymous.Portraiture` 内容包内含子目录图片或非精确 NPC 名文件会导致 `SaveLoaded` 加载中断、同一文件夹下同名不同大小写文件会导致 `PortraiturePlus` 抛异常等），警告项不混入可用 `options`。

#### P.2 `Mods/SdvModManager.NpcLook/choices.json` 新增 `hd` 字段与 V1.4 兼容规则

- 单个 NPC 条目结构扩展为（顶层 `version` 保持 `1`，读写兼容 `1 | 2`）：
  ```json
  {
    "version": 1,
    "npcs": {
      "Abigail": {
        "portrait": "nexus:21356",
        "sprite": null,
        "hd": "vanilla"
      },
      "Sophia": {
        "portrait": null,
        "sprite": null,
        "hd": "Sophia"
      }
    }
  }
  ```
- **`hd` 字段取值语义**：
  - `null` 或字段缺省：**未干预（跟随 Portraiture）**。内置模组不改写该 NPC 在 Portraiture 中的行为；若该 NPC 此前曾由内置模组写入过托管 preset，且当前 Portraiture preset 仍等于内置模组上次写入的值，则清理移除该托管 preset（玩家自己按 `O` 键手设的其他 preset 原样保留不删）。
  - `"vanilla"`：**不用高清（显示所选普通立绘）**。内置模组通过反射调用 `TextureLoader.setPreset(npcName, "Vanilla")`，使 Portraiture 对该 NPC 返回 `null`，对话、资料页与送礼界面当帧回退显示 `NpcLook` 选中的普通立绘（或原版立绘）。
  - `"<folder>"`（任意非空且非 `"vanilla"` 的文件夹名字符串，如 `"Sophia"`、`"Author.PackUid"`、`"HDP"`）：**指定高清文件夹**。内置模组调用 `TextureLoader.setPreset(npcName, folder)` 将该角色固定到对应文件夹。
- **对 V1.4 文件的完全兼容**：
  - **老文件直读**：V1.4 生成的 `choices.json`（`version: 1`，无 `hd` 字段）在 Rust 管家与 C# 内置模组中反序列化时 `hd` 自动缺省为 `null`（不干预 Portraiture），原有 `portrait` 与 `sprite` 选择照常生效。
  - **防误删与联合清理**：仅当某个 NPC 的 `portrait`、`sprite`、`hd` **三者全部为 `null`** 时才从 `npcs` 字典中移除该键；重置 `kind: "portrait" | "sprite" | "both"` 时必须原样保留已有的 `hd` 字段；内置模组 `ChoicesDocument` 的 `Clone()` / `SetChoice()` 与 `[JsonExtensionData]` 完整保留 `hd` 与未知扩展字段。
  - **失效自动回退**：在 `sync_npc_looks_if_installed`（非二分排查期间）执行 `clean_choices_file` 时，若某个 NPC 已选的 `hd`（非 `"vanilla"`）不在最新 `looks.json` 的 `hd.options` 中，或 Portraiture 本体已被停用/卸载，则将 `hd` 回退为 `null`，并记入 `NpcLookCleanedChoice`（`kind: "hd"`）通知前端。
  - **离线退路（方案 A 兜底）**：当游戏未运行且 `Mods/Portraiture/config.json` 已存在时，管家在更新或清理 `choices.json` 的 `hd` 字段后，同步将管家托管的 `hd` 选择离线镜像至 `Portraiture/config.json` 的 `presets.Presets`（仅增改/清理管家托管记录，保留玩家手设的其他角色 preset），确保即使 Portraiture 未来内部改名导致反射降级，重启进档依然生效。

#### P.3 扩展的现有 IPC 命令与类型定义

1. **`get_npc_look_candidates`**（请求不变：`NpcDetailRequest`；响应 `NpcLookCandidatesResponse` 新增字段）：
   - `portraiture_installed: boolean`：本机是否已安装 `Portraiture` 本体；
   - `portraiture_enabled: boolean`：`Portraiture` 本体当前是否已启用；
   - `portraiture_plus_enabled: boolean`：`PortraiturePlus` 当前是否已启用；
   - `portraiture_active_folder: string | null`：从 `Portraiture/config.json` 读取的当前全局 `active` 文件夹名（供前端展示「跟随 Portraiture（当前全局：XXX）」）；
   - `hd: NpcLookHdSlotCandidates`：该角色的高清立绘候选列表、当前选中值 `selected_option_id` 与扫描警告 `warnings`。前端明确展示优先级：**对话与资料页中高清立绘优先于普通立绘**；仅当高清选为「不用高清」（`"vanilla"`）或当前生效高清文件夹不含该角色时，普通立绘才会在对话中显示；行走图始终不受影响。
2. **`set_npc_look_choice`**（扩展 `SetNpcLookChoiceRequest.kind` 与 `SetNpcLookChoiceResult`）：
   - `kind` 取值扩展为 `"portrait" | "sprite" | "both" | "hd"`：
     - `kind = "hd"` 时：`option_id` 传 `null`（恢复跟随 Portraiture）、`"vanilla"`（不用高清，显示普通立绘）或 `hd.options` 中的某个 `id`（即 `folder` 名）；若传入不存在的文件夹名返回 `NOT_FOUND`；
     - `kind = "both"` 时：保持整套切换普通立绘与行走图的既有语义不变（默认不强绑不同作者的高清包；仅当所选 `option_id` 对应的同一套件 `suite_key` 在该角色 `hd.options` 中也恰好提供了唯一的高清文件夹时，一并同步 `hd` 到该文件夹）；
   - `SetNpcLookChoiceResult` 新增：
     - `selected_hd_id: string | null`：本次保存后该角色当前的 `hd` 选择；
     - `applied_hd: boolean`：本次调用是否实际修改或应用了 `hd` 槽位；
     - `hd_occluding_portrait: boolean`：当玩家修改了普通立绘（`applied_portrait == true`），但该角色 `portraiture_managed == true` 且当前 `selected_hd_id !== "vanilla"` 时为 `true`，供前端顺手提示「当前高清立绘会盖住普通立绘，是否改为不用高清？」（不自动暗改）。
3. **`apply_npc_look_set_to_all`**（扩展 `ApplyNpcLookSetToAllRequest.kind`）：
   - `kind` 取值扩展为 `"both"`（默认）| `"portrait"` | `"sprite"` | `"hd"`：
     - `kind = "hd"` 时：`set_id` 传 `"vanilla"`（将所有拥有高清选项的角色一键设为「不用高清」）或某个高清文件夹名 `<folder>`（将所有 `hd.options` 中含该文件夹的角色一键设为它，不含的角色跳过保持不变；没有任何角色含该项时返回 `NOT_FOUND`）。
4. **`reset_npc_look_choices`**（扩展 `ResetNpcLookChoicesRequest.kind`）：
   - `kind` 取值扩展为 `"both"`（默认，重置普通立绘 + 行走图，保留 `hd` 不变以兼容 V1.4）| `"portrait"` | `"sprite"` | `"hd"`（仅重置高清立绘回 `null` 跟随 Portraiture）| `"all"`（同时重置普通立绘、行走图与高清立绘）。
5. **`get_npc_look_summary` 与 `get_npc_look_status`**：
   - `customized_npc_count` 与 `NpcLookNpcSummary.has_custom_choice` 将 `selected_hd_id != null` 一并计入「已自定义外观」；`switchable_npc_count` 将 `hd_option_count >= 1`（可在高清文件夹与不用高清之间切换）的角色一并计入可换装角色；
   - `NpcLookNpcSummary` 新增 `hd_option_count: number`（实际高清文件夹数，不含固定项 `"vanilla"`）与 `selected_hd_id: string | null`；
   - `NpcLookSummaryResponse` 新增 `hd_switchable_count: number`、`portraiture_installed: boolean`、`portraiture_enabled: boolean`、`portraiture_plus_enabled: boolean`、`portraiture_active_folder: string | null` 及全库可用的高清文件夹汇总 `hd_folders: NpcLookHdFolderSummary[]`（供顶部工具栏「全员高清换成…」直接渲染列表与覆盖人数）。

#### P.4 暂存区「Portraiture 立绘包」（无 manifest 散图包）识别与确认安装契约

1. **特征打分识别规则**：
   - **前置必要条件**：归档解压后**不含**任何 `manifest.json`、`content.json` 与 `.dll` 文件，且未被识别为已知模组的纯中文词典覆盖包；
   - **文件名匹配（核心必要条件）**：图片文件（`.png` / `.xnb`，不区分扩展名大小写；排除 `preview`、`icon`、`cover`、`thumbnail`、`avatar`、`screenshot` 及 `.` / `(` 开头备份图）剥离 `_anim_...` 与季节/地点/节日后缀后，精确或忽略大小写匹配已知 NPC 内部名（46 位原版角色 + 当前模组库已扫描到的自定义 NPC 内部名）的覆盖率 ≥ 60%；
   - **PNG 尺寸与目录形态加减分**：读取 PNG `IHDR` 头，宽 ≥ 128 且为偶数、`height % (width / 2) == 0` 加分，宽 > 128（真高清）额外加分；路径形如根散图、`<包名>/`、`Portraits/<包名>/`、`Mods/Portraiture/Portraits/<包名>/` 加分；若同时含 `Characters/`、`Maps/`、`TileSheets/` 等原版 `Content` 直替目录结构则大幅扣分排除；归档名或附带说明文本提及 `Portraiture` 加分；
   - **综合得分 `confidence_score >= 60`** 时：将 `StagingItem.role` 设为 `"portraiture_pack"`，填充 `StagingItem.portraiture_pack: StagingPortraiturePack`，预览 `target_dirs` 设为 `["Portraiture/Portraits/<target_folder>"]`，**并将 `StagingItem.status` 固定初始化为 `"needs_review"`（严禁未经玩家确认静默安装）**。
2. **识别结果结构（`StagingItem.portraiture_pack`）**：
   - `confidence_score: number`（0~100 综合置信度分）、`reasons: string[]`（命中特征中文说明）、`warnings: string[]`（如未装 Portraiture、128px 普通分辨率需留意是否为老式 Content 直替包等提醒）；
   - `portraiture_installed: boolean`、`portraiture_enabled: boolean`、`portraiture_rel_path: string`（已装 Portraiture 本体在 `Mods/` 下的实际相对路径，如 `"[0]前置框架/Portraiture"` 或 `"Portraiture"`；未装时默认 `"Portraiture"`）；
   - `confirmed: boolean`、`allow_without_portraiture: boolean`；
   - `folders: PortraitureSubFolderPlan[]`：支持单文件夹包（默认文件夹名取唯一子目录名，根目录散图取压缩包名剥离版本号与 Nexus 尾号，并按 Q5 规则清理尾随点与空格）以及包含多个并列候选子目录（如 `Option A` / `Option B`）的多文件夹包。每项含 `sub_id`、`source_subdir`、`target_folder`、`selected`、`already_exists`、`valid_image_count`、`matched_npcs`、`sample_tile_size`、`planned_renames: PortraitureRenamePreview[]`（列出安装时将自动修正为小写 `.png`/`.xnb` 扩展名及标准 NPC 内部名大小写的文件对照表）与 `ignored_file_count`。
3. **确认与安装流程（复用 `update_staging_item` + `apply_staging`）**：
   - 玩家在暂存区审阅识别卡片（可修改目标文件夹名、勾选并列子包；若未装 Portraiture 可选择先一键安装前置，或勾选仍然直接放入）后点击确认，调用 `update_staging_item` 传入 `UpdateStagingRequest` 的扩展字段：
     - `confirm_portraiture_pack?: boolean | null`（传 `true` 确认；传 `false` 撤销确认退回 `needs_review`）；
     - `portraiture_folder_names?: Record<string, string> | null`（按 `sub_id` 覆盖 `target_folder`，后端校验合法单层目录名并拒绝 `"Vanilla"` / `"HDP"` 保留名）；
     - `portraiture_folder_selections?: Record<string, boolean> | null`（按 `sub_id` 切换并列子包勾选态）；
     - `allow_without_portraiture?: boolean | null`（未装 Portraiture 时允许直接写入 `Mods/Portraiture/Portraits/<target_folder>/`）。
   - 确认通过后 `StagingItem.status` 变为 `"ready"`，前端调用现有 `apply_staging` 执行原子事务安装：仅拷入有效立绘图片并执行 `planned_renames` 大小写规范化（跳过说明文档与预览杂图，避免污染 Portraiture 顶层扫描）；若目标文件夹已存在则先备份至 Vault，支持 `rollback_job` 一键完整撤销，并在安装完成后自动重建 `looks.json` 的高清候选。

```ts
// P 节核心新增 / 扩展 TypeScript 类型摘要
export type StagingRole =
  | "base_update"
  | "standalone_translation"
  | "overlay_translation"
  | "mixed_bundle"
  | "new_mod"
  | "portraiture_pack"
  | "unknown";

export type NpcLookKind = "portrait" | "sprite" | "both" | "hd";
export type NpcLookResetKind = NpcLookKind | "all";
export type HdPortraitSourceKind =
  | "vanilla"
  | "direct_folder"
  | "content_pack"
  | "hdp_aggregate"
  | "hdp_sideload";

export interface NpcLookHdOptionView {
  id: string;
  folder: string;
  name: string;
  source_kind: HdPortraitSourceKind;
  source_unique_id: string | null;
  suite_key: string | null;
  is_selected: boolean;
  requires_portraiture_plus: boolean;
  notes: string[];
  variant_count: number;
  variant_labels: string[];
  tile_size: number | null;
  preview: NpcAvatarRef | null;
}

export interface NpcLookHdWarning {
  rel_path: string;
  reason: string;
}

export interface NpcLookHdSlotCandidates {
  selected_option_id: string | null;
  options: NpcLookHdOptionView[];
  warnings: NpcLookHdWarning[];
}

export interface NpcLookHdFolderSummary {
  id: string;
  folder: string;
  name: string;
  source_kind: HdPortraitSourceKind;
  source_unique_id: string | null;
  suite_key: string | null;
  npc_count: number;
}

export interface PortraitureRenamePreview {
  from_rel_path: string;
  to_filename: string;
  reason: string;
}

export interface PortraitureSubFolderPlan {
  sub_id: string;
  source_subdir: string;
  target_folder: string;
  selected: boolean;
  already_exists: boolean;
  valid_image_count: number;
  matched_npcs: string[];
  sample_tile_size: number | null;
  planned_renames: PortraitureRenamePreview[];
  ignored_file_count: number;
}

export interface StagingPortraiturePack {
  confidence_score: number;
  reasons: string[];
  warnings: string[];
  portraiture_installed: boolean;
  portraiture_enabled: boolean;
  portraiture_rel_path: string;
  confirmed: boolean;
  allow_without_portraiture: boolean;
  folders: PortraitureSubFolderPlan[];
}
```

---

### Q. V1.6 启动加速与耗时体检（新增 5 个命令）

| Command | Request (`payload`) | Response | 说明 |
| :--- | :--- | :--- | :--- |
| `list_boot_runs` | `ListBootRunsRequest` | `BootRunListResponse` | 读取从管家启动游戏的历史耗时记录（按启动时间倒序，最多保留 50 条），同时返回最近一次已完成启动与上一次的耗时/模组变动对比 `latest_diff`、历史最快与中位耗时 |
| `get_boot_run_detail` | `BootRunDetailRequest` | `BootRunDetailResponse` | 读取某次启动记录（`run_id`）或只读剖析指定 SMAPI 日志（`log_path`，两者均省略时取最新记录或回退 `SMAPI-latest.txt`）的完整 8 阶段耗时拆分、高置信度慢模组归因、运行环境体检建议，以及与对比基准（默认紧邻上一次，或指定 `compare_with_run_id`）的模组增删改启停差异 |
| `preview_boot_optimizations` | *(无)* | `BootOptimizationPreviewResponse` | 只读扫描当前 `Mods/` 库，预览所有零玩法影响的加载加速项（核心项 `music_stream_vorbis`「`[管家] 音乐边播边读`」：命中内容包明细、符合条件的 `Category: Music` 长 OGG 曲目数与总字节数、不触碰的安全边界统计及补充环境体检建议） |
| `apply_boot_optimization` | `ApplyBootOptimizationRequest` | `BootOptimizationActionResult` | 生成（或按当前模组库重新生成更新）并启用指定加载加速项（支持 `dry_run`；游戏运行中拒绝 `GAME_RUNNING`；走管家现有安装/启用事务写入 `jobs` + `undo` 并返回 `job_id`，支持 `rollback_job` 后悔药一键撤销） |
| `revert_boot_optimization` | `RevertBootOptimizationRequest` | `BootOptimizationActionResult` | 撤销或停用指定加载加速项：`mode="trash"`（默认）软卸载移入 `./data/trash/<trash_id>/` 并记 `uninstall` 事务（可在回收站一键还原或永久清空）；`mode="disable"` 通过 `.` 前缀原地停用并记 `toggle` 事务；支持 `dry_run`，游戏运行中拒绝 `GAME_RUNNING` |

*(第二阶段后端完整实现已落地：上述 5 个命令、`SmapiLogReport.boot_timing`、增量启动实时追踪与 `boot_runs`/`boot_logs` 持久化均已正式生效，前端 Mock 后端与之 1:1 保持结构与行为一致。)*

---

#### Q.1 启动耗时 8 阶段拆分口径与防误判归因契约

1. **「标题画面真正就绪」总耗时校准（修复旧 `Mods loaded and ready!` 早报偏差）**：
   - SMAPI 的 `Mods loaded and ready!` 仅标志 C# 模组 `Entry()` 调用完毕，此时尚未执行 `Instance_LoadContent()`、各框架 `GameLaunched`、Content Patcher 首帧解析与失效传播以及中文界面二次贴图合成（450 模组实测 `Mods loaded and ready!` 仅占真正到标题画面总耗时的 20%~35%）。
   - 新契约同时保留 `mods_ready_ms`（旧节点参考）与 **`total_to_title_ms`**（真正到达标题画面可点击锚点：`Context: locale set to <locale>` 及紧随 2 秒内的 `Window_ClientSizeChanged()`；英文原版无语言切换时回退为 `Type 'help' for help` 之后的首帧核心资源 `Propagated ... core assets` 完成点；一旦遇到 `Context: loaded save` / `Context: before save` / `$>` / `Disposing...` 立即截止，绝不混入游玩期耗时）。
   - **精度标注**：SMAPI 日志行头 `[HH:mm:ss LEVEL Source]` 仅为整秒（`precision_ms: 1000`，`timing_source: "log_seconds"`）；由管家实时启动监控时结合进程 `Instant` 与 500ms 轮询补齐 `process_spawn_ms` 与亚秒级里程碑（`precision_ms: 500`，`timing_source: "live_watch"`）。

2. **固定 8 个首尾衔接阶段（`BootStageTiming.order = 1..=8`）**：
   1. `smapi_init` — **SMAPI 与游戏底层启动**：首行日志 → `Loading mod metadata...`（含 .NET 运行时、`Instance_Initialize` 与安全扫描）。
   2. `mod_metadata_scan` — **扫描模组清单与依赖排序**：`Loading mod metadata...` → `Loading mods...`。
   3. `dll_load_and_entry` — **加载 C# 模组与初始化**：`Loading mods...` → `Mods loaded and ready!`（整段归属全体 C# 模组；**严禁把 `No update keys` 列表末尾模组误判为慢模组**）。
   4. `game_load_content` — **游戏核心资源初始化**：`Mods loaded and ready!` → `Instance_LoadContent() finished` / `Type 'help' for help`（游戏自报 `elapsed = 'HH:MM:SS.fffffff'` 单独填入 `internal_elapsed_ms`，不与阶段 3 并发重叠时间重复累加）。
   5. `game_launched_event` — **框架启动钩子（FS / AT 等）**：阶段 4 终点 → Content Patcher 首帧开始（自定义 Token 注册 / 迁移检查 / 首轮 `Requested cache invalidation`）。
   6. `cp_first_tick_parse` — **内容补丁首帧解析**：CP 首帧开始 → 首轮 `[Content Patcher] Requested cache invalidation for all assets matching a predicate.`（全体 CP 内容包联合解析与条件求值；**严禁把静默期碰巧打印 `Ignored ... token` 警告的单个包误判为慢模组**）。
   7. `first_tick_asset_propagation` — **首帧资源与音频生效**：首轮 `Requested cache invalidation` → 语言切换 `CurrentLanguageCode CHANGING`（或二轮 CP 失效）前的最后一次 `Propagated ... core assets`（当检测到 `Data/AudioChanges` 同步阻塞 $\ge 5\text{s}$ 时，在 `explain_zh` 中用人话说明「这一段 X 秒，主要是首帧应用核心资源与解压音乐类改动」，不强扣给单个音乐包）。
   8. `locale_switch_propagation` — **中文界面与大贴图就绪**：语言切换开始 → 标题画面就绪锚点（未发生语言切换时 `duration_ms = 0`）。

3. **高置信度单模组归因（`BootModTimingAttribution`，拿不准的绝不入榜）**：
   - `self_reported`（`confidence: "exact"`）：框架自报 `Stopwatch`（如 `Alternative Textures` 的 `[<包名>] finished loading in X.XX seconds`），收录累计 $\ge 500\text{ ms}$ 的条目。
   - `smapi_asset_edit`（`confidence: "high"`）：SMAPI 在某模组或 CP 内容包完成 `edited` / `loaded asset` 返回后打印的时间戳与紧邻前一条资源加载链记录之差；为过滤 `HH:mm:ss` 跨秒截断噪声，仅收录**单次 $\ge 2000\text{ ms}$** 或**同次启动多次累计 $\ge 3000\text{ ms}$** 的条目（如多套 UI 包 4 次合成 `LooseSprites/Cursors`）；若前一行是 `edited Data/AudioChanges` 而当前行是其他资源，则跳过归因以防把音频同步解压停顿冤枉给下一个贴图包。
   - `exclusive_log_block`（`confidence: "high"`）：`GameLaunched` 阶段如 `Fashion Sense` 连续按包加载块且单包跨度 $\ge 2000\text{ ms}$。
   - **只读体检建议规则（`BootHealthAdvisory.advisory_id`）**：内置 `unstreamed_music_ogg`、`duplicate_ui_themes`、`integrated_gpu_detected`、`speedy_audio_file_lock_race`、`stardropium_sinz_cache_conflict`（`Stardropium` 避让 `SinZ` 图片缓存而后者未开缓存导致阶段 8 重算暴涨）。
   - **结构化建议操作（`BootHealthAdvisory.suggested_action?: BootAdvisorySuggestedAction | null`）**：
     - 当命中 `stardropium_sinz_cache_conflict` 且**本地模组库中 `SinZational Speedy Solutions` 与 `Stardropium` 两者均处于实际启用态**时，`action_kind` 为 `"toggle_mods"`，`action_target` 为 `SinZ` 的 `suite_key`，并在 `suggested_action` 中返回前端调用既有 `toggle_mods` 所需的全部字段：`{ kind: "toggle_mods", target_type: "suite", suite_key, display_name, enable: false, currently_enabled: true, consequence_zh }`（其中 `consequence_zh` 用大白话说明预计省下约 14~18 秒、修好并发音频丢音效、其附带的游戏内切地图加速未做长玩实测，以及可经后悔药撤销）。
     - 若 `SinZ` 或 `Stardropium` 任一方已停用或缺失，`stardropium_sinz_cache_conflict` 在历史日志剖析中仍可正常展示，但 `suggested_action` 必为 `null`。后端**不新增**停用 `SinZ` 的专用命令，亦**绝不修改**任何第三方模组的 `config.json`。

4. **向后兼容扩展字段**：
   - `SmapiLogReport`（`parse_smapi_log` 返回值）：新增 `boot_timing?: BootTimingBreakdown | null`（Rust 侧 `#[serde(default)]`）。

---

#### Q.2 实时启动事件 `smapi_launch_update` 扩展与启动历史存储规范

1. **`smapi_launch_update` 事件 `data` 扩展（全部可选，100% 兼容现有前端）**：
   - 保留原有字段：`mods`、`packs`、`errors`、`warnings`、`load_ms`、`phase`（`"loading" | "ready" | "exited"`）。
   - 新增可选字段：
     - `sub_phase`: 当前所处的 `BootStageKey` 或 `"title_ready"`；
     - `sub_phase_zh`: 面向玩家的实时人话提示（如 `"内容补丁正在解析 273 个内容包..."`、`"正在切换中文界面与合成贴图..."`）；
     - `elapsed_ms`: 自点击启动起算的实时已耗时毫秒数；
     - `mods_ready_ms`: 到达 `Mods loaded and ready!` 的毫秒数；
     - `title_ready_ms`: 真正到达标题画面就绪锚点时的总毫秒数；`phase: "ready"` 已正式校准至标题画面真正就绪锚点（附 600 秒安全上限与极简环境 `Type 'help' for help` 后静默 5 秒兜底，且采用增量字节追加追踪，避免加载期间每 500 ms 整份重解析日志抢占 CPU）；
     - `boot_run_id`: 写入启动历史后的 `run_id`。
   - **启动记录状态（`BootRunSummary.status`）**：
     - `"completed"`：已到达标题画面就绪锚点；
     - `"exited_before_title"`：到达标题画面前正常退出或关闭窗口；
     - `"crashed"`：到达标题画面前发生闪退（与现有 `last_game_exit` 闪退判定及闪退排查完全独立、互不干扰）；
     - `"timeout"`：达到 600 秒安全上限仍未命中标题画面锚点而停止实时追踪；
     - `"aborted"`：兼容旧值保留。

2. **持久化位置、保留策略与前后模组差异对比（`./data/`）**：
   - **结构化记录表**：存于便携数据库 `./data/manager.db` 的 `boot_runs` 表（主键 `run_id`，JSON 载荷含 `BootRunSummary` 及当次全库套件轻量快照 `{ suite_key, display_name, category, installed_version, effective_enabled }[]`），**按 `launched_at` 最多保留最近 `50` 条**，超出自动淘汰最旧记录。
   - **启动日志快照**：存于 `./data/boot_logs/<run_id>.txt`（仅截取启动至标题画面就绪段，单文件上限 `2 MiB`），**最多保留最近 `20` 份**；第 21~50 条记录的原始 `.txt` 淘汰后，`has_log_snapshot` 置为 `false`，但结构化 8 阶段拆分与模组对比摘要仍可从 `boot_runs` 秒读。
   - **与上次启动对比（`BootRunDiff`）**：通过比对两次启动记录携带的全库套件快照与 `applied_optimizations`，精确输出期间 **新装（`installed`）、卸载（`uninstalled`）、更新（`updated`，带新旧版本号）、启用（`enabled`）、停用（`disabled`）** 的模组名单，并生成面向玩家的一句话 `summary_zh`（如 `"这次比上次慢了 41 秒，期间新装了「星洛谷音乐包 V1.1」等 2 个模组"`）。

---

#### Q.3 零玩法影响加载加速项：`[管家] 音乐边播边读`（`music_stream_vorbis`）与示例 JSON

1. **生成与安全边界规则（`SdvModManager.MusicStream`）**：
   - 内置组件标识：`UniqueID = "SdvModManager.MusicStream"`，安装路径 `Mods/[管家] 音乐边播边读/`，由 `scanner::is_builtin_uid` 识别为 `is_builtin = true`（自动跳过远端更新检查、汉化配对、汉化总览与二分排查）。
   - 只读扫描已启用的 Content Patcher 内容包中针对 `Data/AudioChanges` 的无动态配置条件 `EditData` `Entries`：
     - 仅挑选 **`Category == "Music"`（忽略大小写）**、关联音频文件**全部为 `.ogg`**、原始 `StreamedVorbis` 为 `false` 或缺省、且关联 OGG 总大小 **$\ge 128\text{ KiB}$（`131,072` 字节）** 的长音轨；
     - **绝不触碰** `Sound` 音效、`Footsteps`、`Ambient` 环境音及 `.wav` 文件；**绝不修改**音量、循环（`Looped`）、分类或文件路径；
     - 生成 `Action: "EditData", Target: "Data/AudioChanges", Priority: "Late", When: { "HasMod": "<源包 UniqueID>" }, Fields: { "<字典键>": { "StreamedVorbis": true } }`。
   - 事务、旧手工包接管与回收站闭环：
     - 扫描当前模组库时若检测到旧版手工包 `Tisu.StreamedVorbisMusicOptimizer` 处于启用状态，`preview_boot_optimizations` 在 `notes_zh` 明确提示「检测到旧版手工包，启用后由管家接管」；
     - `apply_boot_optimization` 在**同一个安装事务**里生成/更新并启用 `Mods/[管家] 音乐边播边读`，同时将已启用的旧手工包原地加 `.` 前缀停用（不移入回收站），写入 `backups/` + `jobs` + `undo` 返回 `job_id`，通过 `rollback_job` 后悔药撤销时两者一并原子还原；
     - 模组库增删改启停导致当前已生成的 `content.json` 与最新扫描结果不一致时，`preview_boot_optimizations` 返回 `status: "outdated"` 提示刷新；
     - `revert_boot_optimization` 仅处理管家自己的 `[管家] 音乐边播边读` 包（默认 `mode="trash"` 软卸载移入 `./data/trash/<trash_id>/` 并记 `uninstall` 事务；`mode="disable"` 原地加 `.` 前缀停用并记 `toggle` 事务），**绝不自动重新启用旧手工包**，并在返回 `message` 中明确说明。

2. **错误码**：`GAME_RUNNING`（应用或撤销优化时游戏正在运行）、`NOT_FOUND`（指定的 `run_id` / `log_path` / `optimization_id` 不存在）、`INVALID_INPUT`（参数非法）、`JOB_RUNNING`、`IO_ERROR`、`DB_ERROR`。

3. **示例 JSON**：

   **`list_boot_runs` 响应示例**：
   ```json
   {
     "runs": [
       {
         "run_id": "boot_20261217_1053",
         "launched_at": "2026-12-17T02:53:10Z",
         "ready_at": "2026-12-17T02:54:29Z",
         "status": "completed",
         "profile_id": "prof_full",
         "profile_name": "SVE 全扩展主档",
         "target_save_folder": null,
         "game_version": "1.6.15",
         "smapi_version": "4.5.2",
         "enabled_suite_count": 389,
         "enabled_component_count": 448,
         "loaded_mod_count": 175,
         "content_pack_count": 273,
         "mods_fingerprint": "8c24f9b103e7d64a",
         "timing_source": "live_watch",
         "mods_ready_ms": 20220,
         "total_to_title_ms": 78800,
         "delta_vs_prev_ms": -38700,
         "diff_summary_zh": "比上次快了 39 秒，期间启用了「[管家] 音乐边播边读」",
         "top_stages": [
           {
             "stage_key": "locale_switch_propagation",
             "order": 8,
             "title_zh": "中文界面与大贴图就绪",
             "duration_ms": 18000,
             "share_pct": 23.1,
             "start_offset_ms": 60000,
             "end_offset_ms": 78000,
             "start_line": 6020,
             "end_line": 6961,
             "explain_zh": "切换到中文界面后重新加载本地化文本与界面大贴图",
             "internal_elapsed_ms": null
           }
         ],
         "top_slow_mods": [
           {
             "mod_name": "DBB's Victorian Gothic UI",
             "matched_suite_key": "nexus:35996",
             "display_name": "DBB's Victorian Gothic UI",
             "category": "[1]美化包",
             "duration_ms": 13000,
             "hit_count": 4,
             "stage_key": "locale_switch_propagation",
             "evidence_kind": "smapi_asset_edit",
             "confidence": "high",
             "target_assets": ["LooseSprites/Cursors"],
             "line_numbers": [4858, 6310, 6321, 6332],
             "summary_zh": "4 次加载或合成 LooseSprites/Cursors，累计约 13 秒"
           }
         ],
         "applied_optimizations": ["music_stream_vorbis"],
         "has_log_snapshot": true
       }
     ],
     "total_recorded": 2,
     "retention_limit": 50,
     "log_snapshot_retention_limit": 20,
     "latest_completed": {
       "run_id": "boot_20261217_1053",
       "launched_at": "2026-12-17T02:53:10Z",
       "ready_at": "2026-12-17T02:54:29Z",
       "status": "completed",
       "profile_id": "prof_full",
       "profile_name": "SVE 全扩展主档",
       "target_save_folder": null,
       "game_version": "1.6.15",
       "smapi_version": "4.5.2",
       "enabled_suite_count": 389,
       "enabled_component_count": 448,
       "loaded_mod_count": 175,
       "content_pack_count": 273,
       "mods_fingerprint": "8c24f9b103e7d64a",
       "timing_source": "live_watch",
       "mods_ready_ms": 20220,
       "total_to_title_ms": 78800,
       "delta_vs_prev_ms": -38700,
       "diff_summary_zh": "比上次快了 39 秒，期间启用了「[管家] 音乐边播边读」",
       "top_stages": [],
       "top_slow_mods": [],
       "applied_optimizations": ["music_stream_vorbis"],
       "has_log_snapshot": true
     },
     "latest_diff": {
       "previous_run_id": "boot_20261217_1050",
       "previous_launched_at": "2026-12-17T02:50:38Z",
       "previous_profile_name": "SVE 全扩展主档",
       "previous_total_ms": 117500,
       "delta_ms": -38700,
       "fingerprint_changed": true,
       "installed": [],
       "uninstalled": [],
       "updated": [],
       "enabled": [],
       "disabled": [],
       "optimization_changes": ["启用了「[管家] 音乐边播边读」"],
       "summary_zh": "比上次快了 39 秒，期间启用了「[管家] 音乐边播边读」"
     },
     "fastest_total_ms": 78800,
     "median_total_ms": 98150
   }
   ```

   **`preview_boot_optimizations` 响应示例**：
   ```json
   {
     "items": [
       {
         "optimization_id": "music_stream_vorbis",
         "title_zh": "[管家] 音乐边播边读",
         "builtin_unique_id": "SdvModManager.MusicStream",
         "target_rel_path": "[管家] 音乐边播边读",
         "status": "not_applied",
         "zero_gameplay_impact": true,
         "what_it_does_zh": "自动把大型音乐包里未开启流式读取的 Music 类长 OGG 曲目设为边播边读（StreamedVorbis: true），免除启动时一次性把整首歌解压进内存。",
         "safety_boundaries_zh": [
           "只处理 Category 为 Music 且体积 ≥ 128 KB 的无动态条件长 OGG 音轨",
           "绝不改音量、循环与分类，绝不触碰 Sound 音效与 .wav 文件",
           "生成、停用与移入回收站全部走管家事务，可随时一键撤销"
         ],
         "eligible_mod_count": 6,
         "eligible_track_count": 52,
         "eligible_ogg_bytes": 63163481,
         "already_streamed_track_count": 92,
         "untouched_sound_or_wav_count": 148,
         "external_accelerator_detected": null,
         "expected_benefit_zh": "原版音频管线下预计可省下数十秒启动解压等待及超 1 GB 内存占用；已装多线程音频加速模组时仍可显著降低内存峰值。",
         "notes_zh": [],
         "affected_mods": [
           {
             "suite_key": "nexus:7286",
             "unique_id": "Rafseazz.RSVCP",
             "display_name": "Ridgeside Village",
             "category": "[1]里村",
             "eligible_music_track_count": 37,
             "eligible_ogg_bytes": 33072128,
             "already_streamed_count": 0,
             "untouched_sound_count": 0,
             "untouched_ambient_count": 0,
             "sample_cue_ids": ["SincereSteps", "FallInRidgeside", "AlissaConcert", "JunePiano", "WinterMountain"]
           }
         ]
       }
     ],
     "advisories": [
       {
         "advisory_id": "duplicate_ui_themes",
         "severity": "recommend",
         "title_zh": "同时开启了多套界面美化包，重复合成超大界面贴图",
         "detail_zh": "「DBB's Victorian Gothic UI」（约 13s）与「猫露谷物语Cat Valley UI」（约 8s）同时反复编辑了 LooseSprites/Cursors。",
         "estimated_saving_zh": "在「界面美化」单选组里只留一套，预计可省下约 8 秒",
         "action_kind": "open_exclusive_group",
         "action_target": "ui_themes",
         "related_suite_keys": ["nexus:35996", "nexus:39379"],
         "suggested_action": null
       },
       {
         "advisory_id": "stardropium_sinz_cache_conflict",
         "severity": "recommend",
         "title_zh": "Stardropium 与 SinZational Speedy Solutions 发生图片缓存避让冲突",
         "detail_zh": "同时启用了 Stardropium 与 SinZational Speedy Solutions，Stardropium 会主动关闭图片缓存，而 SinZ 默认未开启 EnableImageCache，导致界面大贴图无缓存重复合成。",
         "estimated_saving_zh": "停用冲突的 SinZational Speedy Solutions 后，实测阶段 8 可省下约 14~18 秒",
         "action_kind": "toggle_mods",
         "action_target": "nexus:37301",
         "related_suite_keys": ["nexus:37301", "nexus:52803"],
         "suggested_action": {
           "kind": "toggle_mods",
           "target_type": "suite",
           "suite_key": "nexus:37301",
           "display_name": "SinZational Speedy Solutions",
           "enable": false,
           "currently_enabled": true,
           "consequence_zh": "停用 SinZational Speedy Solutions 后，改由 Stardropium 接管贴图缓存并配合「[管家] 音乐边播边读」，实测可省下约 14~18 秒启动时间，同时修好它的多线程音频竞争导致的丢音效报错；但它另外开启的游戏内切地图加速（EnableSlowGameLocationLoaderBypass）这部分尚未做长玩实测。停用走管家事务，可随时在「后悔药」里一键还原。"
         }
       }
     ]
   }
   ```

*(总计 120 个注册命令，均在 `src/lib/ipc-types.ts`、`src/lib/tauri-bridge.ts`、`src-tauri/src/models.rs` 与 `src-tauri/src/lib.rs` 中 1:1 强类型对齐。)*
