# 模组管家 V1.6 · 进存档时的保护（第一阶段验证报告）

> 分支：`Tisu769871669/sdv-v16-saveguard`（基线 `origin/main` @ `eeecdf5d36b5b1d12acf8355fed6b6760598630f`）  
> 目标：解决 V1.5 F3 只能在游戏退出后才发现「用错方案或少了存档模组玩了存档」的滞后问题，以及玩家在游戏标题画面直接换存档时管家无法介入的限制。

---

## 一、核心结论摘要

1. **存档用到哪些模组的识别路线：推荐「方案 B（管家侧预扫存档文件）为主，方案 A（管家读档记录）为补充」，游戏内读档时零扫大 XML**。
   - 拿主人本机两份真实大存档副本（`太阳_413137557` 主文件 `53.16 MB`、`猫咪_415343088` 主文件 `41.19 MB`）和真实 485 组件 / 126 个 `adds_to_save` 套件库实测：
     - **纯方案 A 对存量真存档召回率为 0%**（两份真存档均保存于 2025 年 8–9 月，尚未通过管家启动过，`manager.db` 中无读档历史）；且当前库内约 120 个存档内容套件处于启用态，而两份存档实际分别只用到 **51 个** 和 **73 个**，若按“读档时开着就算用到”全量记下，日后停用未实际写入该存档的模组会严重误报。
     - **方案 B 结合 `save_content.rs` + `npc.rs` 全库内容键索引**，在 `太阳_413137557` 精准识别出 **51 个**套件（47 个 `adds_to_save` + 4 个纯 C#/框架实体套件），在 `猫咪_415343088` 精准识别出 **73 个**套件（68 个 `adds_to_save` + 5 个纯 C#/动态 Include 套件，包括静态 CP 扫描未覆盖的纯 C# 建筑模组 `Fish Pond Aquaponics` 与 `Friendable Mr.Qi`）。
     - **若只扫 `{{ModId}}_` 前缀而不对 `save_content` 内容键**，在 `太阳` 会漏掉 **19 / 51（37.3%）** 个套件，在 `猫咪` 会漏掉 **32 / 73（43.8%）** 个套件（大量 `Custom_*` 地点、无前缀角色名与自定义短前缀物品靠内容键反查才能命中）。
     - **读档卡顿实测**：在 `.NET` 中用 `XmlReader` 现场扫 `53.16 MB` 的 `太阳_413137557` 耗时 **413.1 ms**（`猫咪` 耗时 **196.0 ms**），放在游戏主线程 `SaveLoaded` 会造成约 12～30 帧明显卡顿，且游戏内 SMAPI `ModRegistry` 根本读不到已被 `.` 前缀停用模组的 `content.json` 与中文名。因此必须由**管家在后台按存档 `mtime + size` 增量扫描并缓存到 SQLite，写出 `save-guard.json`；游戏内读档只读 `save-guard.json` 并核对 `ModRegistry.IsLoaded`，实测耗时 < 2.4 ms（单存档 < 0.5 ms），完全零卡顿**。
     - **方案 A 的补充价值**：游戏退出解析日志读档行时，将当次加载的纯 C# 静态兜底模组（如尚未写特征键的扩容箱子）以及已识别模组的中文名/简介快照记入历史表，确保玩家**彻底卸载**某模组后进档依然能报出它的中文名和加了什么。
2. **放在哪个内置模组：强烈推荐扩展现有 `SdvModManager.NpcLook` 至 `v1.2.0`（保持 `UniqueID` 不变，显示名升级为「模组管家·换装与存档保护」）**。
   - 主人本机 `Mods/SdvModManager.NpcLook` 已安装 v1.1.0，扩展它只需一键更新，不在玩家 `Mods/` 新增第二个内置文件夹；且现有后端 20 余处 `is_builtin` 逻辑（尤其 `src-tauri/src/npc_look.rs:4433-4439` `.find(|c| c.is_builtin)` 与 `src-tauri/src/scanner.rs:93-95`）均按单内置模组设计，复用同一 `UniqueID` 零破坏既有事务与后悔药回滚，同时通过 `config.json` 独立 `EnableSaveGuard` 开关与双侧独立 `try/catch` 彻底隔离故障边界。
3. **游戏内原型与隔离沙盒实测全部跑通**：
   - 已在 `smapi-mod/NpcLook/` 完成 v1.2.0 原型与 **36 项 xUnit 单测**（新增 12 项覆盖纯逻辑评估器、容错读取器与睡前提醒状态机）。
   - 在 `--mods-path` 隔离沙盒中基于含真实 SVE 地点与角色（`Custom_AndyHouse`、`Custom_BlueMoonVineyard`、`Sophia` 等）的测试存档完成三项实机验证：正常态零弹窗；停用 SVE + 错方案时立即弹出中文保护框；点击「返回标题画面（不存档）」调 `Game1.ExitToTitle()` 后退回标题，**主存档文件与 `SaveGameInfo` 的字节长度、纳秒级修改时间及 SHA-256 哈希 100% 原封不动**；点击「我知道了，继续玩」后踏上床铺触发睡觉确认前，立即弹出无遮挡中文二次警示。

---

## 二、问题 1 实测验证：怎么知道「这个存档用到了哪些模组」

### 2.1 实验环境与真存档基线（只读副本分析）

所有分析均将本机真实存档与 `manager.db` 复制至系统临时目录只读执行，实验前后核对 `%AppData%\StardewValley\Saves` 全部 21 个文件零改动：

| 维度 | 真实数据基线 |
| :--- | :--- |
| 本机 `Mods/` 组件规模 | 共 **485** 个含 `manifest.json` 的组件（当前启用 **448** 个，`.` 前缀停用 **37** 个） |
| V1.5 `save_content_cache_v1` 已识别套件 | 共 **126** 个 `adds_to_save == true` 套件（物品 75、地点 62、角色 30、作物/果树 16、其他 14、建筑 12、农场类型 4） |
| 真存档 1：`太阳_413137557` | 目录总计 `229.63 MB`；主存档 XML `55,740,599` 字节（`53.16 MB`），含 `2,465,122` 个 XML 元素、`12,716` 个 `<itemId>`、`SaveGameInfo` `732 KB`、`spacecore-serialization.json` `26,140` 字节；农场类型 `<whichFarm>1</whichFarm>`（河边农场），最后保存于 `2025-08-21` |
| 真存档 2：`猫咪_415343088` | 目录总计 `146.37 MB`；主存档 XML `43,195,780` 字节（`41.19 MB`），含 `1,780,331` 个 XML 元素、`11,568` 个 `<itemId>`、`SaveGameInfo` `597 KB`、`spacecore-serialization.json` `34,974` 字节；农场类型 `<whichFarm>Wildflour.FourSeasonsFarm_FourSeasonsFarm</whichFarm>`（自定义四季农场），最后保存于 `2025-09-07` |

### 2.2 方案 A（管家记录）在真实环境下的表现与缺陷

检查 `manager.db` 副本中的 `profiles`、`save_backups`、`meta` 与 `SMAPI-latest.txt`：
1. **存量存档 0% 覆盖**：`太阳_413137557` 与 `猫咪_415343088` 均在接入管家前或直接从 Steam 游玩保存，管家数据库中没有任何启动读档记录。若以方案 A 为主，玩家第一次用错方案进老存档时**完全无法预警**。
2. **全量记已启用套件会导致高误报**：本机当前启用了约 120 个 `adds_to_save` 套件，但真存档扫描证明 `太阳` 实际只写入了 **51** 个套件的数据、`猫咪` 只写入了 **73** 个套件的数据。若方案 A 把读档时开着的 120 个套件全部记成“该存档用到”，后续玩家停用其中任意一个并未在该存档建造/获得过的模组，进档都会误弹警告。

### 2.3 方案 B（直接扫存档文件 + 全库内容键索引）实测结果

在 126/126 完整对齐 `save_content_cache_v1` 的全库反查索引（`207` 个存档套件组件 `UniqueID`、`484` 个全库非内置组件 `UniqueID`、`724` 个自定义地点键、`285` 个自定义角色内部名、`27` 个自定义建筑键、`5,734` 个物品/作物/果树键、`4` 个自定义农场键、`54` 个动物/宠物键）上扫描两份真存档副本（主 XML + `spacecore-serialization.json`）：

| 存档 | 命中 126 个 `adds_to_save` 套件数 | 额外从实体标签发现的 C#/动态套件 | 合计识别套件数 | 仅靠 `{{ModId}}_` 前缀能认出 | **仅靠内容键反查才能认出（前缀法漏检）** | Python 全量扫描耗时 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `太阳_413137557` (`53.16 MB`) | 47 / 126 | +4 | **51** | 32 (62.7%) | **19 (37.3%)** | `638.8 ms` |
| `猫咪_415343088` (`41.19 MB`) | 68 / 126 | +5 | **73** | 41 (56.2%) | **32 (43.8%)** | `454.3 ms` |

#### 真存档实测揭示的 6 条关键工程规则（第二阶段 Rust 扫描器必须遵循）

1. **绝不能只扫 `{{ModId}}_` 前缀，必须联合 `save_content` + `npc` 精确键表**：
   - 大量主流剧情/地图/物品模组不使用完整 `UniqueID` 作前缀，例如 `Always Raining in the Valley`（`Custom_ARVHouse` / `Sterling`）、`Juliet, Jessie and Lodging House`（`Custom_LK_LodgingHouse` / `Jessie`）、`Chocolate Valley`（`ChocoValley_CacaoFruit`）、`Market Town`（`Custom_MT_Clone0` / `MT.Objects.MarketLicense`）、`Red Panda Bazaar`、`OrbOfTheTides / Cape Stardew`（`Custom_AnnettaHouse` / `Cape.BlueDiamond`）、东斯卡普果树（`Lemurkat_Heirloom_Cherry_Tree`）及建筑（`Scarp Obelisk`、`RSV_Obelisk`、`BMC_cellar`）。这些只有靠管家离线构建的 `save_content` + `npc` 反查表才能 100% 归属到对应套件。
2. **具体实体标签可弥补静态 CP 扫描盲区，反查出纯 C# 新增实体模组**：
   - 在 `猫咪_415343088` 中，存档 `<buildingType>` 出现了 `selph.Aquaponics_AquaponicsFishPond`（对应纯 C# 模组 `Fish Pond Aquaponics` `nexus:32527`，无 `content.json`，此前不在 126 个静态 CP 列表中），`<itemId>` 与 `<friendshipData>` 出现了 `AngelOfStars.Mrqifriendable_*`（`Friendable Mr.Qi` `nexus:31511`）、`tlitookilakin.HappyHomeDesigner_Catalogue`、`mushymato.MachineControlPanel_DefaultItem` 等。对 `<itemId>` / `<QualifiedItemId>` / `<buildingType>` / `<whichFarm>` / `<treeId>` / `<treeType>` / `<indexOfHarvest>` / `<netSeedIndex>` / `<whichBreed>` 等**具体持久化实体标签**放开全库组件 `UniqueID` 前缀匹配，可直接抓出纯 C# 建筑/物品模组。
3. **`<modData>` 前缀匹配必须严格限制在 `adds_to_save == true` 套件内（零误报关键）**：
   - 两份真存档的 `<modData>` 中存在 18～19 种模组键前缀，其中包含 `Pathoschild.Automate`、`Pathoschild.ChestsAnywhere`、`NCarigon.PassableCrops`、`gaussfire.ConvenientInventory`、`Goldenrevolver.HorseOverhaul` 等纯功能辅助模组（停用后原版忽略多余 `modData` 字符串，不会损坏存档），同时也包含真正有存档风险的纯 C# 模组 **`bcmpinc.WearMoreRings`**（多戴的戒指存在 `modData` 中，停用后戒指消失）。限制 `<modData>` 仅匹配 `adds_to_save == true` 套件后，既精准捕获了 `WearMoreRings`，又对功能性模组保持 **0 误报**。
4. **必须同时扫描存档同目录的 `spacecore-serialization.json`**：
   - SpaceCore 会将自定义 C# `GameLocation` / `Item` 子类从主存档 XML 剥离到同目录的 `spacecore-serialization.json`。两份真存档的该文件中均检出了 `xsi:type="Mods_ApryllForever_PolyamorySweetLove_LantanaTemple"` 与 `<name>Custom_LantanaTemple</name>`。漏扫该文件会漏检 SpaceCore 托管的自定义地图与物品。
5. **PIF 个人室内房间包（`DLX.PIF/Farms`）需衍生双键索引**：
   - 真存档 `<itemId>` 中出现了 `DLX.PIF_Door_Aether`、`DLX.PIF_Door_Chaos`、`DLX.PIF_Door_Spa` 等由 PIF 框架为子房间包动态生成的门物品。对编辑 `DLX.PIF/Farms` 条目 `<RoomKey>` 的套件同时登记 `pif_<roomkey>`（地点）与 `dlx.pif_door_<roomkey>`（门物品），即可精准定位到具体房间内容包。
6. **多组件套件必须按「存档实际命中的子组件 + 同套件必需依赖」生成 `requiredUniqueIds`**：
   - 真存档实测在主人当前 `Mods/` 中命中了 3 个处于 `partial`（部分子组件故意停用）状态的套件：`nexus:21632`（`Lnh's More Custom Farms`，内含多个可选农场子包）、`nexus:28256`（`World Navigator`）、`nexus:36733`（`Mini Garden Farm`），以及**整个子包已被停用但存档实际仍在引用**的 `nexus:6398`（`Juliet, Jessie and Lodging House`，存档内仍有 `Jessie`、`Juliet` 与 `Custom_LK_LodgingHouse`！）。若一刀切要求套件下所有可选子组件全部启用，会导致 `partial` 套件每次读档误报；只将**实际命中了存档实体的组件 `UniqueID`（及其 `Dependencies` 中 `IsRequired` 的同套件核心组件，如 `FlashShifter.SVECode`）** 写入 `requiredUniqueIds`，即可做到零误报且精准抓出真正被停用的 `Juliet, Jessie and Lodging House`。

### 2.4 读档性能与卡顿实测（为什么不能在游戏 `SaveLoaded` 现场扫 XML）

在主人本机（i9-14900HX + NVMe SSD）使用 `.NET` Release 模式实测两份真存档副本的解析耗时：

| 操作方式 | `太阳_413137557` (`53.16 MB`) | `猫咪_415343088` (`41.19 MB`) | 60 FPS 帧预算 (`16.67 ms`) 影响与可行性 |
| :--- | :---: | :---: | :--- |
| 游戏内 C# `XmlReader` 流式扫完整存档 XML | `413.1 ms` | `196.0 ms` | **会卡顿**（主线程额外冻结 12～25+ 帧，叠加星露谷自身读档 GC 约半秒卡顿），且读不到已停用模组的 `content.json` 与中文名 |
| 游戏内 C# `StreamReader` 纯字符块扫描 | `90.6 ms` | `69.9 ms` | 仍占 4～6 帧，且同样无法反查无前缀 `Custom_*` 地点与角色（漏检约 40%） |
| **管家后台增量预扫缓存 + 游戏内读 `save-guard.json` 核对 `IsLoaded`** | **`< 0.5 ms`**（10 存档 700 条目压测仅 `2.39 ms`） | **`< 0.5 ms`** | **完全零卡顿**（不足 1/30 帧），且拥有管家全库（含已停用模组）完整中文名、新增内容短句与后果说明 |

- **推荐定案**：采用 **「B 为主（管家侧离线/启动前按存档 `mtime + size` 增量扫描并写 `save-guard.json`）+ A 为辅（管家在游戏退出读档日志后补记纯 C# 兜底模组与已识别模组快照，防卸载后丢失中文信息）」**。

---

## 三、问题 2 评估与推荐：放在哪个内置模组里

对比「扩展现有 `SdvModManager.NpcLook` 到 `1.2.0`」与「新建独立 `SdvModManager.SaveGuard`」：

| 评估维度 | 方案一：扩展 `SdvModManager.NpcLook` 至 `v1.2.0`（推荐） | 方案二：新建独立 `SdvModManager.SaveGuard` |
| :--- | :--- | :--- |
| **玩家安装与升级体验** | 主人本机 `Mods/SdvModManager.NpcLook` 已装 v1.1.0，**一键更新即刻生效**；新玩家只需装 1 个管家内置助手模组，`Mods/` 目录干净不臃肿 | 老玩家即便装了换装模组也默认无保护，必须再去另一处点装第 2 个内置模组；安装/启用/停用/更新状态条翻倍 |
| **版本管理与现有代码兼容性** | `UniqueID` 保持 `"SdvModManager.NpcLook"` 不变，100% 复用现有 `install_or_update_builtin_files`（`src-tauri/src/npc_look.rs:4638-4696`）的 Vault 备份与后悔药撤销闭环；无需重构全库 20 余处 `is_builtin` 单例假设 | 现有 `src-tauri/src/scanner.rs:93-95` 硬编码单 UID，且 `src-tauri/src/npc_look.rs:4433-4439` 直接写 `.find(\|c\| c.is_builtin)`，若出现第二个 `is_builtin` 组件会直接导致目录错认，需大改多内置模组管理逻辑 |
| **SMAPI 启动开销（联动 Q 线）** | 单一程序集、单次 SMAPI 模组加载与元数据解析，**不增加额外模组启动耗时** | 多一个独立 SMAPI C# 模组目录与 DLL 加载开销 |
| **故障隔离（出问题是否互相影响）** | `SaveGuardController`（`smapi-mod/NpcLook/Framework/SaveGuardController.cs:13-346`）与换装逻辑完全分离，各自包裹独立 `try/catch`，不共用 JSON 存储类，不挂 Harmony 补丁；且 `ModConfig.cs:24` 提供独立 `EnableSaveGuard` 开关，任一侧异常或关闭均绝不影响另一侧 | 物理目录级隔离 |

- **推荐结论**：**扩展 `SdvModManager.NpcLook` 至 `1.2.0`**，`UniqueID` 严格保持 `"SdvModManager.NpcLook"` 不变，`smapi-mod/NpcLook/manifest.json:2` 的 `Name` 已升级为 **`"模组管家·换装与存档保护"`**。
- **前端界面命名衔接方案（供第二阶段 UI 落地）**：
  - 在「玩法方案 / 存档」页与「角色图鉴」页共用同一个内置模组状态组件，统一称呼为 **「管家内置助手（角色换装 + 进存档保护）」**；
  - 若检测到已装版本为 `1.1.0`（`builtin_supports_save_guard == false`），状态条提示「更新内置模组至 v1.2.0 即可开启进存档时的缺模组保护」（同时保持既有换装 E2E 流程兼容）。

---

## 四、问题 3 设计：管家与游戏的数据交换机制（`save-guard.json`）

1. **文件路径**：`Mods/SdvModManager.NpcLook/save-guard.json`（JSON `camelCase`，原子写盘；除 `generatedAt` 外业务内容未变时不重复写盘；管家更新内置模组时保留该文件）。
2. **核心内容结构**（完整定义与示例见 `docs/IPC_CONTRACT.md:882-941` 及 `smapi-mod/NpcLook/Models/SaveGuardDocument.cs:9-151`）：
   - 顶层：`version: 1`、`generatedAt`、`bisectActive`（**闪退二分排查期间设为 `true`，游戏内自动跳过常规缺模组弹窗以免干扰排查**）、`activeProfileId`、`activeProfileName`、`saves: Record<SaveFolder, SaveGuardSaveExpectation>`；
   - 单存档：农场名、农夫名、`boundProfileIds` / `boundProfileNames`、`scannedSaveMtime`、`usedMods`（含 `suiteKey`、`displayName`、`requiredUniqueIds`、`categories`、`summaryZh`、`consequenceZh`、`saveEvidenceZh`、`source`）。
3. **6 个确定更新时机**：
   1. **切换玩法方案 / 互斥组时**：`switch_profile`（`dry_run=false`）、`select_exclusive_option`、`create_playthrough_profile`（命中 SQLite 存档扫描缓存，仅重写激活方案字段，耗时 `< 2 ms`）；
   2. **启停 / 安装 / 卸载 / 回滚模组时**：`toggle_mods`、`apply_staging`、`apply_updates_batch`、`uninstall_suites`、`restore_trash`、`rollback_job` / `rollback_jobs`、`bisect_start` / `bisect_finish`；
   3. **存档与方案绑定变化时**：`create_profile`、`update_profile`、`delete_profile`、`resolve_save_profile_mismatch`（`rebind_to_played`）；
   4. **启动游戏前**：`launch_game` 与 `launch_for_save` 在拉起 `StardewModdingAPI.exe` 前校验各存档主文件 `mtime`，仅对自上次扫描后在外部（如直接从 Steam 启动）玩过变新的存档做增量重扫；
   5. **游戏退出后（方案 A 补充落库）**：`crash::record_exit_with_saves` 读到 `Context: loaded save '<folder>'`（非 `bisect` 期间）时补记历史快照；
   6. **内置模组安装/启用/更新后，或前端显式调用 `sync_save_guard` 时**。
4. **读档核对逻辑**：游戏内 `SaveGuardController.OnSaveLoaded` 读取 `save-guard.json`，按 `Constants.SaveFolderName` 定位当前存档（支持忽略大小写回退），用 `Helper.ModRegistry.IsLoaded(uid)` 逐一检查 `requiredUniqueIds`（同时覆盖模组停用、卸载，以及因缺必需前置被 SMAPI 跳过加载的级联失效场景！），并核对 `boundProfileIds` 与 `activeProfileId`。

---

## 五、问题 4 成果与证据：游戏内 C# 原型、单测与隔离沙盒实测

### 5.1 C# 原型与 xUnit 单元测试改动清单

- `smapi-mod/NpcLook/manifest.json:1-10`、`smapi-mod/NpcLook/SdvModManager.NpcLook.csproj:4-6`：版本升至 `1.2.0`，名称更新为 `模组管家·换装与存档保护`，`UniqueID` 保持 `SdvModManager.NpcLook`，保留 `<EnableModDeploy>false</EnableModDeploy>`。
- `smapi-mod/NpcLook/ModConfig.cs:20-25`：新增 `EnableSaveGuard` 独立配置开关（默认 `true`）。
- `smapi-mod/NpcLook/Models/SaveGuardDocument.cs:1-151`：`save-guard.json` 强类型反序列化模型、大小写不敏感存档查找与 `[JsonExtensionData]` 向前兼容。
- `smapi-mod/NpcLook/Core/SaveGuardEvaluator.cs:1-491`：
  - `SaveGuardFileReader`（第 `10-63` 行）：共享读写锁容错读取，缺文件静默跳过、坏 JSON 记警告不崩溃；
  - `SaveGuardEvaluator`（第 `172-357` 行）：缺模组（含多组件部分缺失、已卸载空 UID 列表）、绑定方案不一致（未绑定存档绝不误报）、二分排查跳过及中文标题/详情/后果短句生成；
  - `SaveGuardSessionTracker`（第 `362-491` 行）：管理读档待弹窗态、「继续玩」后的睡前二次提醒单日去重状态机（同时监听**踏上床铺弹出 `lastQuestionKey == "Sleep"` 睡觉确认框那一刻**与**夜晚 `22:00` 就寝时刻**，并由 `GameLoop.Saving` 兜底，每个游戏日严格只提醒一次，`ReturnedToTitle` 彻底清零防串档）。
- `smapi-mod/NpcLook/Framework/SaveGuardMenu.cs:1-549`：
  - 原生羊皮纸风格中文模态框，支持长清单裁剪视口与滚轮/方向键滚动，屏蔽 `Esc` 键误关；
  - 实机视觉检查发现星露谷原版 `SmallFont.zh-CN` 字库未收录直角引号 `「」`（会回退渲染成 `*`），在第 `488-508` 行实现 `NormalizeForGameFont` 自动适配字库已收录的 `【】` / `“”`，彻底消除缺字星号；
  - 左按钮「返回标题画面（不存档）」调用 `Game1.ExitToTitle()`；右按钮「我知道了，继续玩」关闭弹窗并激活睡前提醒追踪。
- `smapi-mod/NpcLook/Framework/SaveGuardController.cs:1-346` & `smapi-mod/NpcLook/ModEntry.cs:28-35,62-72,149-162`：
  - 独立异常沙盒挂载生命周期事件、GMCM「进存档时的保护」配置项与 `saveguard_status` 控制台诊断命令；
  - 针对床铺「今晚要睡了吗？」宽对话框在低分辨率下会遮挡左下角原版 `HUDMessage` 的实机现象，在第 `240-325` 行补充 `OnRenderedActiveMenu` 顶部居中警示横幅，确保玩家在点击「是 / 否」存档前 100% 无遮挡看到提醒。
- `smapi-mod/NpcLook.Tests/SaveGuardEvaluatorTests.cs:1-365`：新增 **12 项** xUnit 单测（连同原有 24 项换装单测共 **36 项**全部通过，耗时 `76 ms`）。

### 5.2 隔离沙盒实机测试过程与结果

严格遵守安全红线：在系统临时目录构建含真实 `ContentPatcher`、`FarmTypeManager`、`SpaceCore`、`Stardew Valley Expanded` 与 `SdvModManager.NpcLook v1.2.0` 的沙盒副本，以 `StardewModdingAPI.exe --mods-path` 启动；新建独立测试存档 `向日葵_999888777`（主存档 XML `5,707,363` 字节，实测内含 `Custom_AndyHouse`、`Custom_BlueMoonVineyard` 等 SVE 扩展地点与 `Sophia`、`MorrisTod`、`GuntherSilvian`、`MarlonFay` 等 SVE 角色），测试完成后已彻底删除该临时存档与全部沙盒目录，并核对主人两份真实存档全部 21 个文件零变化。

#### 实测场景 1：SVE 正常启用且方案一致 → 静默进档零打扰
- SMAPI 日志：`[SaveGuard] 存档 '向日葵_999888777' 检查通过（skipReason=all_clean）。`
- 运行结果：`Game1.activeClickableMenu == null`、`Game1.hudMessages.Count == 0`，正常进入农舍早晨，无任何多余弹窗。
- 实机无损截图：`docs/screenshots/save-guard/03-normal-no-popup.png`

![正常情况零弹窗](docs/screenshots/save-guard/03-normal-no-popup.png)

#### 实测场景 2：停用沙盒中的 `.[1]SVE` 且激活方案改为「轻量美化方案」 → 弹出中文提示框 → 点击「返回标题画面（不存档）」 → 校验存档文件哈希零变化
- 读档时原版日志已出现：`[WARN game] Removed broken NPC 'MorrisTod' / 'GuntherSilvian' / 'MarlonFay'`（直观印证此时若不知情睡觉存档，SVE 角色与地图内容即会被永久抹除）。
- 内置模组立即拦截并弹出 `SaveGuardMenu`：
  - SMAPI 日志：`[WARN 模组管家·换装与存档保护] [SaveGuard] 存档 '向日葵_999888777' 触发保护提醒：缺模组=1 (Stardew Valley Expanded)，方案不一致=True。`
- 坐标点击左按钮「返回标题画面（不存档）」（屏幕坐标 `1048, 1007`）：
  - SMAPI 日志：`[INFO 模组管家·换装与存档保护] [SaveGuard] 玩家选择「返回标题画面（不存档）」，正在退出存档 '向日葵_999888777' 且不写盘。`
  - 游戏平滑退回星露谷标题画面（`TitleMenu`），全程未触发 `SaveGame.Save()`。
- **读档拦截并退回标题前后，测试存档目录下全部文件的字节大小、UTC 修改时间与 SHA-256 哈希精确对比（100% 零改动）**：

| 存档内文件名 | 字节数 | 读档前 / 退回标题后 `LastWriteUtc` | 读档前 SHA-256 | 点「返回标题画面（不存档）」后 SHA-256 | 是否一致 |
| :--- | :---: | :---: | :--- | :--- | :---: |
| `向日葵_999888777` | `5,707,363` | `2026-12-17T03:10:59.9070152Z` | `098D32E0E97E85B5932A1FB2333039E30E70FCD750583833502CED45D7403679` | `098D32E0E97E85B5932A1FB2333039E30E70FCD750583833502CED45D7403679` | **完全一致** |
| `SaveGameInfo` | `17,108` | `2026-12-17T03:10:59.9724324Z` | `497A904F4706A0F75409341DBF85D75D68217C80FD6A0F00A9FF50C068E52098` | `497A904F4706A0F75409341DBF85D75D68217C80FD6A0F00A9FF50C068E52098` | **完全一致** |
| `spacecore-serialization.json` | `2` | `2026-12-17T03:10:59.9038647Z` | `4F53CDA18C2BAA0C0354BB5F9A3ECBE5ED12AB4D8E11BA873C2F11161202B945` | `4F53CDA18C2BAA0C0354BB5F9A3ECBE5ED12AB4D8E11BA873C2F11161202B945` | **完全一致** |
| `spacecore-serialization-farmer.json` | `2` | `2026-12-17T03:10:59.9724324Z` | `4F53CDA18C2BAA0C0354BB5F9A3ECBE5ED12AB4D8E11BA873C2F11161202B945` | `4F53CDA18C2BAA0C0354BB5F9A3ECBE5ED12AB4D8E11BA873C2F11161202B945` | **完全一致** |

- 实机无损截图：`docs/screenshots/save-guard/01-missing-sve-dialog.png` 与 `docs/screenshots/save-guard/02-returned-to-title.png`

![缺 SVE 与错方案弹出中文保护框](docs/screenshots/save-guard/01-missing-sve-dialog.png)

![点击返回标题画面不存档](docs/screenshots/save-guard/02-returned-to-title.png)

#### 实测场景 3：点击「我知道了，继续玩」 → 走到床铺触发「今晚要睡了吗？」时弹出睡前二次提醒
- 坐标点击右按钮「我知道了，继续玩」后弹窗关闭，早晨正常活动期间 `hudMessages.Count == 0` 不打扰；
- 当触发床铺睡觉确认框（`lastQuestionKey == "Sleep"`）时，立即触发单日一次的睡前中文 HUD 警告与顶部无遮挡警示横幅：`存档保护提醒：当前缺少 1 个存档模组（Stardew Valley Expanded），现在睡觉存档可能会让自定义内容永久丢失！`
- 实机无损截图：`docs/screenshots/save-guard/04-presleep-hud-warning.png`

![继续玩后在床铺睡觉存档前的二次警示](docs/screenshots/save-guard/04-presleep-hud-warning.png)

---

## 六、问题 5 契约与第一阶段代码改动摘要

| 文件路径与行号 | 改动说明 |
| :--- | :--- |
| `docs/IPC_CONTRACT.md:1,38,60,70,823-1131` | 新开 **R 节（进存档时的保护）**，定义内置模组扩展约定、`save-guard.json` 交换格式与同步时机、游戏内行为规范，以及 3 个新命令 `get_save_guard_status`、`inspect_save_mods`、`sync_save_guard` 的参数、错误码、完整示例 JSON 与 TS 类型摘要（全量注册命令由 115 增至 118 个），新增实时事件类型 `"save_guard_updated"` |
| `src-tauri/src/models.rs:3072-3195` | 新增 `InspectSaveModsRequest`、`SyncSaveGuardRequest`、`SaveUsedModItem`、`SaveModsDetailResponse`、`SaveGuardSaveSummary`、`SaveGuardStatusResponse`、`SyncSaveGuardResult` |
| `src-tauri/src/lib.rs:328-341,546-548,705-707` | 注册 `get_save_guard_status`、`inspect_save_mods`、`sync_save_guard` 三个第一阶段契约占位命令（返回 `NOT_IMPLEMENTED`） |
| `src-tauri/src/scheduler.rs:32,76-77,102` | 为 3 个新增命令登记显式并发调度策略（`get_save_guard_status` 与 `inspect_save_mods` 归入 `read_only`，`sync_save_guard` 归入 `local`） |
| `src-tauri/src/error.rs:47-53` | 更新第一阶段契约占位错误辅助说明 |
| `src-tauri/src/tests.rs:774-784,818-821,2704-2765` | 更新 `contract_registration` 118 命令强对齐断言，并新增 `v16_saveguard_contract_placeholders` 单测校验占位返回码与契约示例 JSON 往返序列化 |
| `src/lib/ipc-types.ts:66-67,2608-2719` | 1:1 同步 `AppEventType` 与 R 节全部 TypeScript 接口类型 |
| `src/lib/tauri-bridge.ts:165-169,513-519` | 新增 `getSaveGuardStatus`、`inspectSaveMods`、`syncSaveGuard` 前端桥接调用 |
| `src/lib/labels.ts:178` | 为 `EVENT_LABEL` 补齐 `save_guard_updated: "进存档保护"` |
| `src/lib/mock-backend.ts:175-181,4345-4480` | 补充基于演示存档、绑定方案与 `adds_to_save` 套件的最小演示数据实现，确保浏览器预览与全部 E2E 测试畅通 |

---

## 七、门禁检查结果、第二阶段（Phase B）清单与待拍板项

### 7.1 全套门禁执行结果

- **Rust 后端**：
  - `cargo fmt --manifest-path src-tauri/Cargo.toml --check`：**通过**（0 差异）
  - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`：**通过**（0 警告）
  - `cargo test --manifest-path src-tauri/Cargo.toml`：**通过**（262 passed, 0 failed）
- **C# 内置模组**：
  - `dotnet test smapi-mod/NpcLook.sln`：**通过**（36 passed, 0 failed）
- **前端与 E2E**：
  - `npm run typecheck`：**通过**（0 错误）
  - `npm run build`：**通过**（生产构建成功）
  - `npm run e2e:smoke`：**通过**（47 / 47 检查点全部通过）
  - `npm run e2e`：**通过**（44 / 44 交互流程全部通过）

### 7.2 第二阶段（Phase B）落地开发清单

1. **Rust 后端存档扫描与同步实现（`src-tauri/src/save_guard.rs`）**：
   - 基于 `save_content.rs` 与 `npc.rs` 构建全库实体反查索引（含 `DLX.PIF` 衍生门/房间键、具体实体标签全库 `UniqueID` 前缀匹配、`<modData>` 仅限 `adds_to_save` 套件匹配、同目录 `spacecore-serialization.json` 流式扫描）；
   - 使用 `quick-xml` 流式扫描存档主文件（避免将 55 MB XML 一次性构造成 DOM 树），按 `(主文件 mtime, 主文件字节数, spacecore mtime, save_content 指纹)` 持久化缓存至 SQLite；
   - 在 `crash::record_exit_with_saves` 补齐方案 A 读档模组历史快照落库；
   - 将 `sync_save_guard_if_installed` 接入第 四 节列出的 6 类自动更新入口，并在 `install_or_update_builtin_files` 更新保留白名单中加入 `"save-guard.json"`；
   - 合流时编译 Release 版 `SdvModManager.NpcLook.dll`（v1.2.0）替换 `src-tauri/resources/npc-look/` 内嵌二进制，实现 `get_save_guard_status`、`inspect_save_mods`、`sync_save_guard` 三个正式命令。
2. **前端 UI 落地**：
   - 在「玩法方案 / 存档」页顶部展示进存档保护状态条（未装或仍为 v1.1.0 时引导一键安装/更新内置助手模组），在每张存档卡片上展示「已识别 N 个存档模组 / 缺少 M 个」徽标与点击抽屉查看明细；
   - 更新内置模组说明文案，同时清晰涵盖「按角色换装」与「进存档时缺模组/错方案保护」。

### 7.3 需要主人拍板确认的 3 个细节

1. **内置模组归属与显示名称**：是否确认采用推荐方案——直接将现有 `SdvModManager.NpcLook` 升至 `v1.2.0`（保持 `UniqueID` 不变），SMAPI 清单名称定为 **「模组管家·换装与存档保护」**？
2. **静态 CP 扫描未覆盖但存档实体确凿命中的纯 C# / 动态模组（如真存档扫出的 `Fish Pond Aquaponics`、`Friendable Mr.Qi`、`Happy Home Designer`）**：是否一并纳入该存档的 `save-guard.json` 保护名单？（推荐：**纳入**，因为存档里确实已有它们的建筑或物品，停用后同样会变错物或消失；报告已证实限制 `<modData>` 后不会误报 `Automate`/`ChestsAnywhere` 等辅助模组）。
3. **未通过管家扫描过的新建存档在游戏内临时换档**：当玩家在一次游戏会话中**刚新建了一个存档**又退回标题切档时（此时该新档尚未写入 `save-guard.json`），当前策略是静默放行、等退出游戏或下次启动管家时自动纳入保护；是否保持这一零卡顿策略即可（无需在游戏内做耗时的兜底 XML 扫描）？
