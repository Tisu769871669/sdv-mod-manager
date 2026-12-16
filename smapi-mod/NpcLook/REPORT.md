# 模组管家 · NPC 外观选择：内置 SMAPI 模组（C#）实现与核实报告

## 1. 游戏与 SMAPI 反编译核实结论

基于 Stardew Valley 1.6.15（build 24356）与 SMAPI 4.5.2 反编译代码（`Stardew Valley.dll`、`StardewValley.GameData.dll`、`StardewModdingAPI.dll`、`MonoGame.Framework.dll`），核心机制核实结论如下：

### 1.1 `NPC.ChooseAppearance` 条目挑选规则
1. **地图特殊属性优先**：若当前地图含有 `UniquePortrait` 或 `UniqueSprite` 属性且包含该 NPC 名字，游戏优先尝试加载 `Portraits\<TextureName>_<LocationName>` / `Characters\<TextureName>_<LocationName>`；若两者均命中则直接返回，不走 `Data/Characters[npc].Appearance`。
2. **`Precedence` 按升序检查（数值越小优先级越高）**：
   - 游戏维护当前最优优先级 `bestPrecedence = int.MaxValue`（`CharacterAppearanceData.Precedence` 默认值为 `0`，原版自带的冬季外观条目 `Id="Winter"` 使用了 `Precedence = -100`）。
   - 遍历 `Appearance` 时，若 `item.Precedence > bestPrecedence`，直接跳过（连后续 GSQ 条件都不会执行）；若某条目通过全部过滤条件且 `item.Precedence < bestPrecedence`，则清空此前收集的候选列表并将 `bestPrecedence` 更新为该更小值；若等于 `bestPrecedence`，则并入候选列表累加 `Weight`。
3. **`Weight` 生效方式与规避随机性**：
   - 仅当存在**多条满足条件且 `Precedence` 完全相等**的条目（`list.Count > 1`）时，游戏才会使用 `Utility.CreateDaySaveRandom(...)` 按 `Weight`（默认 `1`）加权随机抽签；当 `list.Count == 1` 时直接取 `list[0]`，完全不进入 `Weight` 抽签逻辑。
   - **设计落点**：本模组先读取目标 NPC 原有 `Appearance` 中的最小 `Precedence`（如 `-100`），取 `ceiling = Math.Min(0, minExisting) - 1000`，为排好序的 $K$ 条生成记录依次分配严格递增的负值 `ceiling - K + i`（例如 `-1105, -1104, ..., -1101`）。这样既保证全部排在原版 `-100` 和所有 Content Patcher 包之前，又使每条记录的 `Precedence` 唯一——第一条命中的最具体记录会直接淘汰后续所有记录，`list.Count` 恒为 `1`，`Weight` 彻底不会干扰结果。
4. **`IsIslandAttire`（严格互斥过滤）**：
   - 循环首行即执行 `if (item.Precedence > bestPrecedence || item.IsIslandAttire != this.isWearingIslandAttire) continue;`。
   - `CharacterAppearanceData.IsIslandAttire` 是非空 `bool`（默认 `false`），与 NPC 当前是否身穿姜岛度假泳装严格互斥。若玩家选中的美化方案不含海滩装变体（所有变体 `isIslandAttire == false`），当 NPC 去姜岛度假（`isWearingIslandAttire == true`）时，仅插入 `IsIslandAttire = false` 的条目会被全部跳过，导致穿透落入后续其他美化包或原版 `_Beach` 贴图。
   - **设计落点**：遵循契约补充第 3 条“兜底用这一套自己的常服，不能落到别的包上”，若某方案缺少无条件的 `IsIslandAttire = true` 兜底变体，组合器自动克隆该方案自己的常服兜底贴图补齐一条 `IsIslandAttire = true` 最低优先级兜底项。
5. **`Season`、`Indoors` / `Outdoors`、`Condition`**：
   - `Season` 为 `StardewValley.Season?`：`null` 表示不限季节，非空时需与 `gameLocation.GetSeason()` 相等。
   - 室内外通过 `gameLocation.IsOutdoors ? item.Outdoors : item.Indoors` 判断（两个字段默认均为 `true`）。
   - `Condition` 通过 `GameStateQuery.CheckConditions(item.Condition, gameLocation, ...)` 校验。反编译 `GameStateQuery.Parse` / `SplitRaw` 核实：**星露谷 1.6 的 GSQ 多条件逻辑与（AND）采用英文逗号 `,` 分隔**（由 `ArgUtility.SplitQuoteAware(..., ',')` 解析，而非单词 `AND`）。

### 1.2 游戏何时会自动重新挑外观
- **跨地图首帧**：`NPC.update(GameTime, GameLocation)` 中，若 `AllowDynamicAppearance && currentLocation != null && currentLocation.NameOrUniqueName != LastLocationNameForAppearance`，自动调用 `ChooseAppearance()`。
- **每日日更与存档加载**：`NPC.dayUpdate`、`NPC.reloadSprite` 中调用 `ChooseAppearance()`。
- **姜岛度假换装**：`NPC.wearIslandAttire()`（设 `isWearingIslandAttire = true`）与 `NPC.wearNormalClothes()`（设 `false`）时立即调用 `ChooseAppearance()`。
- **立绘首次懒加载**：访问 `NPC.Portrait` getter 时，若底层 `portrait == null && IsVillager`，触发 `ChooseAppearance()`。
- **事件指令恢复**：事件结束或调用无参 `changeSprite` / `changePortrait` 恢复默认时调用 `ChooseAppearance()`。

### 1.3 `Data/Characters` 被 `InvalidateCache` 后的传播链路
- 调用 `Helper.GameContent.InvalidateCache("Data/Characters")` 时，SMAPI 的 `ContentCoordinator.InvalidateCache` **同步立即**触发 `CoreAssetPropagator.PropagateOther`：
  1. 执行 `Game1.characterData = DataLoader.Characters(mainContentManager)`（此时同步触发本模组最晚优先级的 `AssetRequested` 编辑器，新 `Appearance` 列表立即写入 `Game1.characterData`）；
  2. 若世界已加载，执行 `UpdateCharacterData()` 对所有村民调用 `character.reloadData()`。
- **关键缺口**：`NPC.reloadData()` 仅刷新年龄、性格、生日、默认家位置与显示名，**不会调用 `ChooseAppearance()`**；且 `Utility.ForEachCharacter` 只遍历 `location.characters`，**不会遍历 `Game1.CurrentEvent?.actors`（剧情事件和节日演员）**。因此本模组在 `InvalidateCache("Data/Characters")` 后，主动收集常规地图/建筑室内角色、`Event.actors` 及当前对话框 `speaker` 去重调用 `ChooseAppearance()`。

### 1.4 对话框立绘刷新机制
- `DialogueBox` **不缓存立绘纹理引用**。在 `DialogueBox.drawPortrait(SpriteBatch)` 中，每帧实时读取 `Texture2D portrait = characterDialogue.overridePortrait ?? speaker.Portrait;`。
- 只要对当前 `DialogueBox.characterDialogue.speaker` 调用 `ChooseAppearance()`（内部通过 `TryLoadPortraits` 更新 `speaker.Portrait`），**下一渲染帧对话框立绘即刻无闪烁刷新**，无需关闭或重建 `DialogueBox`（仅当剧情显式设置了 `characterDialogue.overridePortrait` 或 `speaker.portraitOverridden == true` 时保留原版剧情覆盖）。

### 1.5 事件与节日里的临时角色是否使用我们的条目
- **常规事件与节日角色会使用**：无论是剧情事件 `Event.setUpCharacters` 还是节日地图层解析 `Event.Commands.LoadActors`，均通过 `Event.addActor` 创建 `NPC(..., eventActor: true)`。此时 `AllowDynamicAppearance` 默认为 `true`，`LastLocationNameForAppearance` 初始为 `null`；进入 `Event.Update` 第一帧调用 `actor.update(time, Game1.currentLocation)` 时，`Character.update` 将 `currentLocation` 设为当前事件/节日临时地图，随即 `NPC.update` 自动触发 `ChooseAppearance()`，命中本模组插入的条目。
- **不会使用的例外场景**：
  1. 事件脚本通过 `addTemporaryActor` 指令生成的临时演员，或硬编码特殊演员（如 `Golem`、`LeahEx`），游戏显式设置了 `AllowDynamicAppearance = false`；
  2. 事件脚本执行了 `changeSprite` / `changePortrait` 临时覆盖动作（置 `spriteOverridden` / `portraitOverridden = true`）；
  3. 特殊地图设置了 `UniquePortrait` / `UniqueSprite` 地图属性并存在对应专用贴图。

### 1.6 外部 PNG 贴图 Alpha 预乘核实
- 反编译 `MonoGame.Framework.dll` 的 `Texture2D.PlatformFromStream` 与 SMAPI `ModContentManager.LoadRawImageData` 发现：`Texture2D.FromStream` **不会执行 Premultiply Alpha**（仅将 `A == 0` 像素清零），而星露谷渲染管线使用预乘 Alpha 混合，未预乘会导致半透明阴影与抗锯齿发丝边缘发白；SMAPI 原生 PNG 加载则通过 `SKPMColor.PreMultiply` 做了预乘。本模组在 `ExternalTextureLoader` 中加载外部 PNG 后统一执行原地像素级 Alpha 预乘，渲染效果与 SMAPI / Content Patcher 原生加载完全一致。

---

## 2. 实现说明（附相对路径与行号）

| 模块职责 | 代码位置（相对路径:行号） | 关键实现细节 |
| --- | --- | --- |
| 模组清单与工程配置 | `smapi-mod/NpcLook/manifest.json:1-10`<br>`smapi-mod/NpcLook/SdvModManager.NpcLook.csproj:3-31` | `UniqueID` 固定为 `SdvModManager.NpcLook`，`MinimumApiVersion` 为 `4.0.0`，目标框架 `net6.0`，引用 `ModBuildConfig 4.4.0`，强制 `<EnableModDeploy>false</EnableModDeploy>` 与 `<EnableModZip>false</EnableModZip>`。 |
| 玩家配置与联动开关 | `smapi-mod/NpcLook/ModConfig.cs:9-19`<br>`smapi-mod/NpcLook/ModEntry.cs:66-83` | `ToggleKey` 默认 `F6`；`LinkPortraitAndSprite` 默认 `true`（整套一起切）。首次运行若无 `config.json` 自动落盘生成；玩家改坏 JSON 时安全回退默认配置。 |
| 数据契约模型 | `smapi-mod/NpcLook/Models/LooksDocument.cs:8-182`<br>`smapi-mod/NpcLook/Models/ChoicesDocument.cs:8-112` | 完整映射 `looks.json` 与 `choices.json` v1 结构，支持精确匹配与忽略大小写 NPC 键名解析、深拷贝快照与空串转 `null` 归一化。 |
| 虚拟纹理注册表与日志去重 | `smapi-mod/NpcLook/Core/VirtualAssetRegistry.cs:11-178` | `ComputeVirtualAssetName`（`31-42`）按 UTF-8 路径计算 SHA-1 前 16 位小写十六进制生成 `Mods/SdvModManager.NpcLook/<hash>`；`IsValidPngFile`（`86-144`）校验 `.png` 后缀、存在性与 8 字节 PNG 魔数签名；热切换期间只增不删；`LogOnce` / `MarkFileCorrupted`（`149-177`）确保缺失或损坏贴图只记一次日志。 |
| 外部 PNG 预乘加载器 | `smapi-mod/NpcLook/Framework/ExternalTextureLoader.cs:13-93` | `LoadPremultipliedPng`（`19-48`）以共享读锁加载外部 PNG 并调用 `PremultiplyAlphaInPlace`（`53-92`）预乘半透明像素；异常时拉黑文件、返回 `1x1` 透明占位纹理并异步触发下一帧重刷外观以跳过损坏变体，绝不抛异常崩游戏。 |
| 变体两两组合、海岛自兜底与排序 | `smapi-mod/NpcLook/Core/AppearanceCombiner.cs:78-660` | `BuildEntries`（`120-275`）：双默认时返回空列表不插手；单侧默认时自动取 `defaultOptionId` 参与笛卡尔积组合；`NormalizeOptionVariants`（`361-502`）在无显式无条件海岛变体时用本套常服合成 `IsIslandAttire=true` 兜底；`TryNormalizeGsqClauses` / `SplitQuoteAwareByComma`（`551-659`）引号感知合并去重逗号分隔 GSQ；按具体度降序排序并赋严格递增负 `Precedence`。 |
| 整套切换 / 分开切换与 HUD 文案 | `smapi-mod/NpcLook/Core/LookCycleHelper.cs:34-257` | `BuildCandidateSets`（`39-87`）按 `id` 取立绘与行走图候选并集；`CycleLinkedSet`（`94-153`）实现默认整套切换并输出缺失侧提示（如 `（只有立绘，行走图保持默认）2/4`）；`CycleSingleSlot`（`159-214`）实现独立切换；`portraitureManaged` 为 `true` 时自动附带 Portraiture 接管提示。 |
| 原子写盘、容错读取与 2 秒轮询 | `smapi-mod/NpcLook/Core/JsonFileStore.cs:12-415` | `SaveChoicesAtomicallyLocked`（`301-359`）先写同目录 `.tmp` 临时文件并 `Flush(flushToDisk: true)`，再带短暂锁重试调用 `File.Move(..., overwrite: true)` 原子替换，同时更新自身时间戳避免自触发轮询；`TryReloadLooksLocked` / `TryReloadChoicesLocked`（`192-299`）在 JSON 损坏或半写状态时保留上一份有效内存数据且相同错误不刷屏。 |
| SMAPI 事件、热切换与目标选取 | `smapi-mod/NpcLook/ModEntry.cs:140-660` | `OnAssetRequested`（`202-229`）拦截虚拟纹理并以 `AssetEditPriority.Late + 100000`（`23`）最晚优先级编辑 `Data/Characters`；`OnUpdateTicked`（`163-197`）每 120 ticks（约 2 秒）在 `Context.IsWorldReady` 时轮询热更新；`OnButtonsChanged`（`273-365`）与 `TryGetHoveredOrFacingNpc`（`504-578`）按模式选取说话人、鼠标指向视觉框或面前相邻格 NPC；`InvalidateAndRefreshWorld`（`390-454`）绝不销毁虚拟纹理，仅失效 `Data/Characters` 并刷新常规地图、`Event.actors` 与当前 `speaker`；`ShowHudMessage`（`651-659`）使用无图标及按 NPC 固定的 `type` 键原地更新提示不堆叠。 |
| GMCM 可选接入 | `smapi-mod/NpcLook/Framework/IGenericModConfigMenuApi.cs:9-35`<br>`smapi-mod/NpcLook/ModEntry.cs:88-135` | 检测到 `spacechase0.GenericModConfigMenu` 时自动注册 `切换外观快捷键` 与 `立绘与行走图整套切换` 两项中文配置。 |
| SMAPI 控制台命令 | `smapi-mod/NpcLook/ModEntry.cs:702-999` | 注册 `npclook_list <npc>`（`720-773`）、`npclook_set <npc> <portrait\|sprite> <optionId\|default>`（`817-890`）、`npclook_dump <npc> [--verify]`（`892-999`）。 |
| 内嵌资源构建脚本 | `scripts/build-npclook.ps1:1-62` | 编译 `Release`（强制禁用部署与压缩包）并将 `SdvModManager.NpcLook.dll` 与 `manifest.json` 输出及哈希校验至 `src-tauri/resources/npc-look/`。 |

---

## 3. 测试结果与沙盒实机冒烟日志摘要

### 3.1 xUnit 单元测试（`net6.0`）
测试工程位于 `smapi-mod/NpcLook.Tests/`，配套测试 Fixture 位于 `smapi-mod/NpcLook.Tests/Fixtures/looks.json`（覆盖 `Abigail` 两套立绘含 PNG 冬装/海滩与 XNB 转 PNG、`Jas` 三套立绘、`Alissa` d 类 `texture.asset` 直接引用、`Wizard` 立绘与行走图分开选）。

执行 `dotnet test smapi-mod/NpcLook.sln -c Release` 结果：**17 个测试全部通过（0 失败，0 警告）**。
- `VirtualAssetRegistryTests`（3 项）：SHA-1 前 16 位资产名契约一致性、正反斜杠与大小写归一化匹配、损坏文件黑名单与单次日志去重。
- `AppearanceCombinerTests`（9 项）：双默认不插手、Abigail 冬装/海滩/常服组合与 `Precedence` 排序、Jas 无海滩装方案合成自身常服海岛兜底、Alissa `texture.asset` 保留与多 GSQ 条件逗号合并、Wizard 立绘与行走图独立选择笛卡尔积求交、引号内逗号保护与 `FALSE` 过滤、单变体文件缺失跳过且仅记一次日志、已卸载 `optionId` 安全回退、`ApplyToCharacterData` 前置插入与重置默认干净清理。
- `JsonFileStoreTests`（3 项）：`choices.json` 原子写盘无 `.tmp` 残留且不自触发轮询、`choices.json` 半写损坏保留旧值并在外部恢复后热重载、`looks.json` 损坏保留旧快照。
- `LookCycleHelperTests`（2 项）：`LinkPortraitAndSprite=true` 并集循环与缺失侧 HUD 文案（`阿比盖尔：OhoDavi 二次元立绘（只有立绘，行走图保持默认）2/4` 等）、`LinkPortraitAndSprite=false` 独立切换与 `Portraiture` 接管提示拼接。

### 3.2 沙盒实机冒烟测试（不触碰真实 `Mods/` 与任何存档）
在独立临时沙盒目录中仅放置 `ConsoleCommands`、`ContentPatcher`、`OhoDavi (#1839)`、`Manch's Fisharia (#21356)`、`SdvModManager.NpcLook` 及沙盒 `looks.json`，通过 `StardewModdingAPI.exe --mods-path <sandbox>` 启动至标题界面（`titleScreenGameMode (0)`，全程未进入任何存档），注入控制台命令实机验证通过。关键日志摘录如下：

```text
[INFO  SMAPI] SMAPI 4.5.2 with Stardew Valley 1.6.15 build 24356 on Windows 11 (10.0.22631.0)
[INFO  SMAPI] Loaded 3 mods:
[INFO  SMAPI]    Console Commands 4.5.2 by SMAPI
[INFO  SMAPI]    Content Patcher 2.9.1 by Pathoschild
[INFO  SMAPI]    模组管家·NPC 外观选择 1.0.0 by SdvModManager | 与模组管家联动的 NPC 立绘与行走图外观选择及热切换内置模组。
[INFO  SMAPI] Loaded 2 content packs:
[INFO  SMAPI]    Manch's Fisharia anime portraits 2.0.1 by Manch | for Content Patcher
[INFO  SMAPI]    OhoDavi's StardewValley Anime Mods 1.6.8 by OhoDavi | for Content Patcher
[TRACE 模组管家·NPC 外观选择] 已加载 looks.json（共 4 个 NPC 候选配置）。
[TRACE SMAPI] Context: locale set to zh (zh-CN).

$>npclook_dump Abigail
[INFO  模组管家·NPC 外观选择] === Data/Characters[Abigail].Appearance（共 1 条）===
  [0] Id=Winter | Precedence=-100 | Weight=1 | Season=Winter | Indoors=True | Outdoors=True | Island=False | Condition=* | Portrait=Portraits/Abigail_Winter | Sprite=Characters/Abigail_Winter

$>npclook_set Abigail portrait nexus:21356
[TRACE SMAPI] Invalidated 1 asset names (Data/Characters). Propagated 1 core assets (Data/Characters).
[INFO  模组管家·NPC 外观选择] 已更新 'Abigail' 的 portrait 为 'nexus:21356'（choices.json 写盘=成功）。

$>npclook_dump Abigail --verify
[TRACE SMAPI] 模组管家·NPC 外观选择 loaded asset 'Mods/SdvModManager.NpcLook/3a75572e1b285147.zh-CN'.
[INFO  模组管家·NPC 外观选择] === Data/Characters[Abigail].Appearance（共 6 条）===
  [0] Id=SdvModManager.NpcLook_0 | Precedence=-1105 | Weight=1 | Season=Winter | Indoors=True | Outdoors=True | Island=False | Condition=* | Portrait=Mods/SdvModManager.NpcLook/3a75572e1b285147 | Sprite=Mods/SdvModManager.NpcLook/243a94bb2d88c81d | Verify=[Portrait:128x320, Sprite:128x320]
  ...
  [2] Id=SdvModManager.NpcLook_2 | Precedence=-1103 | Weight=1 | Season=* | Indoors=True | Outdoors=True | Island=True | Condition=* | Portrait=Mods/SdvModManager.NpcLook/2e3d3b95ea9d2732 | Sprite=Mods/SdvModManager.NpcLook/c2b97bbe65596701 | Verify=[Portrait:128x320, Sprite:128x320]
  ...
  [5] Id=Winter | Precedence=-100 | Weight=1 | Season=Winter | Indoors=True | Outdoors=True | Island=False | Condition=* | Portrait=Portraits/Abigail_Winter | Sprite=Characters/Abigail_Winter

$>npclook_set Wizard portrait nexus:21356
$>npclook_set Wizard sprite nexus:30139
$>npclook_dump Wizard --verify
[INFO  模组管家·NPC 外观选择] === Data/Characters[Wizard].Appearance（共 7 条）===
  [0] Id=SdvModManager.NpcLook_0 | Precedence=-1007 | Weight=1 | Season=Winter | Indoors=False | Outdoors=True | Island=False | Condition=PLAYER_HEARTS Current Wizard 4, WEATHER Here Snow | Portrait=Mods/SdvModManager.NpcLook/da18a1bc0e30f814 | Sprite=Mods/SdvModManager.NpcLook/ea972801b0ac3670 | Verify=[Portrait:128x320, Sprite:128x320]
  ...

$>npclook_set Wizard sprite vanilla
$>npclook_dump Wizard --verify
[INFO  模组管家·NPC 外观选择] === Data/Characters[Wizard].Appearance（共 3 条）===
  [0] Id=SdvModManager.NpcLook_0 | Precedence=-1003 | Weight=1 | Season=* | Indoors=True | Outdoors=True | Island=False | Condition=PLAYER_HEARTS Current Wizard 4 | Portrait=Mods/SdvModManager.NpcLook/da18a1bc0e30f814 | Sprite=Characters/Wizard | Verify=[Portrait:128x320, Sprite:64x192]
  ...

$>npclook_set Abigail portrait default
$>npclook_dump Abigail
[INFO  模组管家·NPC 外观选择] === Data/Characters[Abigail].Appearance（共 1 条）===
  [0] Id=Winter | Precedence=-100 | Weight=1 | Season=Winter | Indoors=True | Outdoors=True | Island=False | Condition=* | Portrait=Portraits/Abigail_Winter | Sprite=Characters/Abigail_Winter
```

同时确认沙盒目录自动生成了默认 `config.json`（`"ToggleKey": "F6", "LinkPortraitAndSprite": true`）与格式合规的 `choices.json`，且玩家真实 `Mods/` 目录未被写入任何文件。

---

## 4. 已知限制

1. **Portraiture / PortraiturePlus 模组联动（v1.1.0 已打通）**：Portraiture 并非仅在绘制对话框时拦截，而是给 `NPC.Portrait` 的 getter 挂载了 Harmony 后缀，因此对话框、社交资料页（`ProfileMenu`）等所有读取 `NPC.Portrait` 的界面都会被替换为高清 `ScaledTexture2D`。自 v1.1.0 起，本模组已通过反射桥接 `Portraiture.TextureLoader.setPreset` 实现按角色独立切换高清文件夹与「不用高清（`"Vanilla"`，显示本模组所选普通立绘）」，并挂载 `getPortrait` 前后缀补丁修复了原版 Portraiture 的全局 `activeFolder` 串台问题；仅当 Portraiture 内部结构变更导致反射降级时，回退至管家离线改写 `Portraiture/config.json` 并由 HUD 提示。
2. **Fashion Sense 或自定义渲染类 C# 模组**：若第三方 C# 模组通过 Harmony 补丁直接接管了 `NPC.draw` 绘制管线而非通过 `Data/Characters` 加载纹理，本模组在 `Data/Characters` 插入的 `Appearance` 条目无法覆盖其自定义绘制。
3. **局部 PatchImage Overlay 变体**：对于部分 CP 美化包采用 `EditImage` + `PatchMode: Overlay`（仅提供透明局部表情/饰品叠加层而非整张贴图）的变体，需依赖管家侧跳过并标记 `partial: true`（或当该资产无冲突时由管家输出 `texture.asset` 引用），模组侧回退使用该套自己的常服兜底。
4. **特殊事件强制覆盖与临时演员**：剧情脚本中通过 `addTemporaryActor` 创建的 `AllowDynamicAppearance = false` 临时演员、执行了 `changeSprite` / `changePortrait` 指令的瞬间动作演员，以及地图属性显式指定了 `UniquePortrait` / `UniqueSprite` 的场景，按星露谷原生优先级保持剧情专有造型。
5. **虚拟纹理常驻内存策略**：为彻底规避热切换期间销毁正在渲染的 `Texture2D` 引发崩溃（如同类模组 NPC Art Switcher 旧版崩溃问题），已加载过的虚拟纹理交由 SMAPI `ContentManager` 生命周期托管，不在游戏内做 `Dispose` 或 `InvalidateCache`；对于普通 PNG 立绘/行走图（单张约数十至数百 KB），多次切换带来的显存增量可忽略不计。
6. **联机模式**：第一版仅作用于本机渲染与本机 `choices.json`，不跨客机同步外观选择。

---

## 5. 进存档实机验收清单（供哈基米或主人核验）

> 测试前准备：由模组管家将 `SdvModManager.NpcLook` 部署到 `Mods/SdvModManager.NpcLook/` 并生成真实的 `looks.json` 与 `cache/*.png`，进入任意测试存档执行以下核验：

- [ ] **1. 默认整套切换（`LinkPortraitAndSprite = true`）**
  - [ ] 走到阿比盖尔面前（或用鼠标指向她）按 `F6`：左下角弹出无图标 HUD 提示（如 `阿比盖尔：XXX 2/N` 或 `（只有立绘，行走图保持默认）2/N`），同一 NPC 连续按 `F6` 时提示框原地刷新不堆叠。
  - [ ] 若切到的方案同时含立绘和行走图，观察世界中的行走图立即变为新方案，随后与她对话确认立绘也已同步变为该方案。
  - [ ] 若切到的方案仅有立绘（无行走图），确认行走图保持默认不变，立绘变为该方案。
  - [ ] 在对话框打开状态下直接按 `F6`：对话框内立绘当帧实时切换，无闪烁、无崩溃，关闭对话框后行走图也按整套规则同步更新。
- [ ] **2. 独立分开切换（GMCM 或 `config.json` 将 `LinkPortraitAndSprite` 设为 `false`）**
  - [ ] 若已安装 GMCM，在标题界面或游戏内打开模组配置菜单，确认能看到「模组管家·NPC 外观选择」，可修改快捷键并关闭「立绘与行走图整套切换」。
  - [ ] 关闭整套切换后：不对话时鼠标指向 NPC（以及移开鼠标仅正面紧贴相邻格）按 `F6`，确认只切换**行走图**（HUD 显示 `角色名 · 行走图：方案名（x/y）`），对话立绘保持原选择不变。
  - [ ] 打开与该 NPC 的对话框按 `F6`，确认只切换**立绘**（HUD 显示 `角色名 · 立绘：方案名（x/y）`），关闭对话框后其行走图保持原选择不变。
- [ ] **3. 季节与室内外变体**
  - [ ] 对含冬装或室内外变体的方案，在冬季存档（或使用 `debug season winter` / 进出室内外建筑切换场景）观察 NPC 跨门进出或跨日后，是否自动切换到该方案对应的冬装/室内外贴图，且不会串到其他美化包。
- [ ] **4. 姜岛海滩度假装与常服自兜底**
  - [ ] 前往姜岛海滩度假村，观察正在度假换上泳装（`isWearingIslandAttire = true`）的 NPC：
    - 若当前所选方案自带海滩装变体，确认显示该方案的海滩立绘/行走图；
    - 若当前所选方案无海滩装变体，确认兜底显示**该方案自己的常服**，不会落到其他未选中的美化包海滩装上。
- [ ] **5. 节日与剧情事件**
  - [ ] 进入任意节日场地（如复活节、花舞节、冬日星盛宴），确认场地内的村民使用了当前选中的外观方案；对准节日演员或与其对话时按 `F6`，确认可正常实时热切换且不报错。
- [ ] **6. 跨存档与重启持久化记忆**
  - [ ] 在游戏内切换若干 NPC 外观后返回标题界面，甚至完全退出重开游戏再进入存档，确认此前的外观选择依然生效，且 `Mods/SdvModManager.NpcLook/choices.json` 记录准确。
- [ ] **7. 管家外部修改 `choices.json` 热同步**
  - [ ] 保持游戏处于已进档游玩状态（不要停在暂停菜单遮挡），在模组管家角色图鉴界面修改当前屏幕内某位 NPC 的外观方案并保存；等待约 2 秒，确认游戏内无需按键即自动刷新为管家刚选中的新外观。
- [ ] **8. Portraiture 接管的 NPC**
  - [ ] 对 `looks.json` 中标记了 `"portraitureManaged": true`（由 Portraiture 文件夹接管）的 NPC 切换立绘时，确认 HUD 提示末尾包含 `对话立绘由 Portraiture 接管`，且切换行走图依然正常生效。
