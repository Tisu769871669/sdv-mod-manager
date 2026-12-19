using System.Text;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using SdvModManager.NpcLook.Core;
using SdvModManager.NpcLook.Framework;
using SdvModManager.NpcLook.Models;
using StardewModdingAPI;
using StardewModdingAPI.Events;
using StardewValley;
using StardewValley.GameData.Characters;
using StardewValley.Menus;

namespace SdvModManager.NpcLook;

/// <summary>
/// 「模组管家·换装与存档保护」内置 SMAPI 模组主入口。
/// </summary>
public sealed class ModEntry : Mod
{
    /// <summary>
    /// 编辑 Data/Characters 所用的最晚优先级（Late + 100000），确保排在所有 Content Patcher 美化包之后。
    /// </summary>
    private const AssetEditPriority CharactersEditPriority = (AssetEditPriority)((int)AssetEditPriority.Late + 100000);

    /// <summary>轮询文件修改时间的间隔帧数（星露谷 60 ticks/秒，120 ticks 约等于 2 秒）。</summary>
    private const uint FilePollIntervalTicks = 120;

    private ModConfig _config = new();
    private JsonFileStore _store = null!;
    private PortraitureBridge _portraitureBridge = null!;
    private SaveGuardController _saveGuard = null!;
    private readonly VirtualAssetRegistry _registry = new();

    /// <summary>当贴图解码异常发生时标记在下一帧触发一次 Data/Characters 缓存重刷以跳过损坏变体。</summary>
    private volatile bool _pendingCorruptedRefresh;

    /// <inheritdoc />
    public override void Entry(IModHelper helper)
    {
        try
        {
            _config = LoadConfigSafely(helper);
            _store = new JsonFileStore(helper.DirectoryPath);
            _store.LoadInitial(
                logInfo: msg => Monitor.Log(msg, LogLevel.Trace),
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn));

            var portraitureRuntime = new ReflectionPortraitureRuntime(helper.ModRegistry, Monitor, helper.DirectoryPath);
            _portraitureBridge = new PortraitureBridge(
                portraitureRuntime,
                helper.DirectoryPath,
                logTrace: msg => Monitor.Log(msg, LogLevel.Trace),
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn));

            // 预注册当前 looks.json 中所有有效外部贴图，确保在任何时机请求虚拟纹理均可命中
            PreRegisterKnownVirtualAssets(_store.CurrentLooks);

            helper.Events.GameLoop.GameLaunched += OnGameLaunched;
            helper.Events.GameLoop.SaveLoaded += OnSaveLoaded;
            helper.Events.GameLoop.DayStarted += OnDayStarted;
            helper.Events.GameLoop.UpdateTicked += OnUpdateTicked;
            helper.Events.Content.AssetRequested += OnAssetRequested;
            helper.Events.Input.ButtonsChanged += OnButtonsChanged;

            // 独立挂载进存档保护控制器（异常与状态同换装模块完全隔离）
            _saveGuard = new SaveGuardController(
                helper,
                Monitor,
                isSaveGuardEnabled: () => _config.EnableSaveGuard);
            _saveGuard.RegisterEventsAndCommands();

            RegisterConsoleCommands(helper);
        }
        catch (Exception ex)
        {
            Monitor.Log($"初始化模组时发生异常：{ex}", LogLevel.Error);
        }
    }

    /// <summary>
    /// 安全读取 config.json；若玩家手改导致 JSON 格式错误则回退默认配置，避免模组加载崩溃。
    /// </summary>
    private ModConfig LoadConfigSafely(IModHelper helper)
    {
        try
        {
            ModConfig config = helper.ReadConfig<ModConfig>() ?? new ModConfig();
            string configPath = Path.Combine(helper.DirectoryPath, "config.json");
            if (!File.Exists(configPath))
            {
                helper.WriteConfig(config);
            }
            return config;
        }
        catch (Exception ex)
        {
            Monitor.Log($"读取 config.json 失败，已回退默认快捷键设置：{ex.Message}", LogLevel.Warn);
            return new ModConfig();
        }
    }

    /// <summary>
    /// 游戏启动完成后挂载 Portraiture 防串台 Harmony 补丁，并可选接入 Generic Mod Config Menu (GMCM)。
    /// </summary>
    private void OnGameLaunched(object? sender, GameLaunchedEventArgs e)
    {
        try
        {
            PortraitureHarmonyPatch.TryApply(Helper.ModRegistry, ModManifest.UniqueID, Monitor);
        }
        catch (Exception ex)
        {
            Monitor.Log($"初始化 Portraiture 防串台补丁时发生异常：{ex.Message}", LogLevel.Warn);
        }

        try
        {
            var gmcm = Helper.ModRegistry.GetApi<IGenericModConfigMenuApi>("spacechase0.GenericModConfigMenu");
            if (gmcm == null)
            {
                return;
            }

            gmcm.Register(
                mod: ModManifest,
                reset: () => _config = new ModConfig(),
                save: () =>
                {
                    try
                    {
                        Helper.WriteConfig(_config);
                    }
                    catch (Exception ex)
                    {
                        Monitor.Log($"保存 config.json 失败：{ex.Message}", LogLevel.Warn);
                    }
                });

            gmcm.AddSectionTitle(
                mod: ModManifest,
                text: () => "NPC 外观热切换");

            gmcm.AddKeybindList(
                mod: ModManifest,
                getValue: () => _config.ToggleKey,
                setValue: value => _config.ToggleKey = value,
                name: () => "切换外观快捷键",
                tooltip: () => "默认 F6。按此键循环切换目标 NPC 的美化方案。");

            gmcm.AddBoolOption(
                mod: ModManifest,
                getValue: () => _config.LinkPortraitAndSprite,
                setValue: value => _config.LinkPortraitAndSprite = value,
                name: () => "立绘与行走图整套切换",
                tooltip: () => "开启（默认）时，整套轮换普通外观与 Portraiture 高清立绘；关闭时，对话中轮换高清/不用高清（或普通立绘），平时对准 NPC 切行走图。");

            gmcm.AddSectionTitle(
                mod: ModManifest,
                text: () => "进存档时的保护");

            gmcm.AddBoolOption(
                mod: ModManifest,
                getValue: () => _config.EnableSaveGuard,
                setValue: value => _config.EnableSaveGuard = value,
                name: () => "读档时检查缺失模组与方案绑定",
                tooltip: () => "开启（默认）时，读档瞬间若发现该存档用到的存档内容模组未加载或玩法方案不一致，会弹出中文提示框并提供不存档返回标题画面选项。");
        }
        catch (Exception ex)
        {
            Monitor.Log($"接入 Generic Mod Config Menu 时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    /// <summary>
    /// 存档加载完成时检查标题界面期间是否有外部文件改动并同步应用。
    /// </summary>
    private void OnSaveLoaded(object? sender, SaveLoadedEventArgs e)
    {
        try
        {
            if (_store.PollAndReloadIfChanged(
                out HashSet<string> affectedNpcs,
                logInfo: msg => Monitor.Log(msg, LogLevel.Trace),
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn)))
            {
                PreRegisterKnownVirtualAssets(_store.CurrentLooks);
                _portraitureBridge.SyncChoices(_store.CurrentLooks, _store.GetChoicesSnapshot());
                InvalidateAndRefreshWorld(affectedNpcs);
            }
        }
        catch (Exception ex)
        {
            Monitor.Log($"存档加载同步外观配置时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    /// <summary>
    /// 每日开始（进档在 Portraiture SaveLoaded 初始化完成之后）将 choices.json 的 hd 选择同步为 Portraiture preset。
    /// 内置 loadPreset 空内存恢复防护，绝不抹除玩家按 O 键手设的其他角色 preset。
    /// </summary>
    private void OnDayStarted(object? sender, DayStartedEventArgs e)
    {
        try
        {
            if (_store.PollAndReloadIfChanged(
                out HashSet<string> affectedNpcs,
                logInfo: msg => Monitor.Log(msg, LogLevel.Trace),
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn)))
            {
                PreRegisterKnownVirtualAssets(_store.CurrentLooks);
                InvalidateAndRefreshWorld(affectedNpcs);
            }

            _portraitureBridge.SyncOnDayStarted(_store.CurrentLooks, _store.GetChoicesSnapshot());
        }
        catch (Exception ex)
        {
            Monitor.Log($"进档同步 Portraiture 高清立绘预设时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    /// <summary>
    /// 每约 2 秒（120 ticks）轮询 looks.json 与 choices.json 修改时间，管家修改后自动热加载应用。
    /// 按数据契约要求：仅在世界已加载（Context.IsWorldReady）时执行应用。
    /// </summary>
    private void OnUpdateTicked(object? sender, UpdateTickedEventArgs e)
    {
        try
        {
            if (!Context.IsWorldReady)
            {
                return;
            }

            if (_pendingCorruptedRefresh)
            {
                _pendingCorruptedRefresh = false;
                InvalidateAndRefreshWorld(affectedNpcs: null);
                return;
            }

            if (!e.IsMultipleOf(FilePollIntervalTicks))
            {
                return;
            }

            if (_store.PollAndReloadIfChanged(
                out HashSet<string> affectedNpcs,
                logInfo: msg => Monitor.Log(msg, LogLevel.Trace),
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn)))
            {
                PreRegisterKnownVirtualAssets(_store.CurrentLooks);
                _portraitureBridge.SyncChoices(_store.CurrentLooks, _store.GetChoicesSnapshot());
                InvalidateAndRefreshWorld(affectedNpcs);
            }
        }
        catch (Exception ex)
        {
            Monitor.Log($"轮询外观配置文件时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    /// <summary>
    /// 拦截虚拟纹理资产加载并以最晚优先级编辑 Data/Characters。
    /// </summary>
    private void OnAssetRequested(object? sender, AssetRequestedEventArgs e)
    {
        try
        {
            // 1. 响应外部 PNG 映射的虚拟纹理资产 Mods/SdvModManager.NpcLook/<sha1前16位>
            if (_registry.TryGetFilePath(e.NameWithoutLocale.Name, out string externalFilePath))
            {
                e.LoadFrom(
                    () => ExternalTextureLoader.LoadPremultipliedPng(
                        externalFilePath,
                        _registry,
                        logWarn: msg => Monitor.Log(msg, LogLevel.Warn),
                        onCorrupted: () => _pendingCorruptedRefresh = true),
                    AssetLoadPriority.Exclusive);
                return;
            }

            // 2. 以最晚优先级编辑 Data/Characters，在目标 NPC 的 Appearance 最前面插入组合条目
            if (e.NameWithoutLocale.IsEquivalentTo("Data/Characters"))
            {
                e.Edit(EditCharactersData, CharactersEditPriority);
            }
        }
        catch (Exception ex)
        {
            Monitor.Log($"处理资产请求 '{e.Name}' 时发生异常：{ex.Message}", LogLevel.Error);
        }
    }

    /// <summary>
    /// 执行 Data/Characters 字典编辑逻辑。
    /// </summary>
    private void EditCharactersData(IAssetData asset)
    {
        try
        {
            IDictionary<string, CharacterData> data = asset.AsDictionary<string, CharacterData>().Data;
            LooksDocument looks = _store.CurrentLooks;
            ChoicesDocument choices = _store.GetChoicesSnapshot();

            foreach (KeyValuePair<string, CharacterData> kvp in data)
            {
                string npcKey = kvp.Key;
                CharacterData? charData = kvp.Value;
                if (charData == null)
                {
                    continue;
                }

                looks.TryResolveNpc(npcKey, out _, out NpcLookEntry? lookEntry);
                NpcChoice? choice = choices.GetChoiceOrNull(npcKey);

                AppearanceCombiner.ApplyToCharacterData(
                    npcKey: npcKey,
                    characterData: charData,
                    lookEntry: lookEntry,
                    choice: choice,
                    registry: _registry,
                    fileExistsOverride: null,
                    logWarn: msg => Monitor.Log(msg, LogLevel.Warn));
            }
        }
        catch (Exception ex)
        {
            Monitor.Log($"编辑 Data/Characters 时发生异常：{ex.Message}", LogLevel.Error);
        }
    }

    /// <summary>
    /// 处理快捷键按下事件（默认 F6）。
    /// </summary>
    private void OnButtonsChanged(object? sender, ButtonsChangedEventArgs e)
    {
        try
        {
            if (!Context.IsWorldReady)
            {
                return;
            }

            // 打开了背包、商店、GMCM 等非对话框菜单时不响应快捷键，防止误触
            if (Game1.activeClickableMenu != null && Game1.activeClickableMenu is not DialogueBox)
            {
                return;
            }

            if (!_config.ToggleKey.JustPressed())
            {
                return;
            }

            // 按键前先轻量检查一次外部文件是否有未到 2 秒周期的最新修改，保证两边无缝同步
            if (_store.PollAndReloadIfChanged(
                out HashSet<string> externalAffected,
                logInfo: msg => Monitor.Log(msg, LogLevel.Trace),
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn)))
            {
                PreRegisterKnownVirtualAssets(_store.CurrentLooks);
                _portraitureBridge.SyncChoices(_store.CurrentLooks, _store.GetChoicesSnapshot());
                InvalidateAndRefreshWorld(externalAffected);
            }

            LooksDocument looks = _store.CurrentLooks;
            ChoicesDocument choices = _store.GetChoicesSnapshot();
            bool bridgeAvailable = _portraitureBridge.IsAvailable;
            IReadOnlyList<string>? runtimeFolders = bridgeAvailable ? _portraitureBridge.GetRuntimeFolders() : null;

            if (_config.LinkPortraitAndSprite)
            {
                // 整套一起切：说话人 > 鼠标指着的 NPC > 面前相邻格的 NPC
                NPC? targetNpc = TryGetDialogueSpeaker() ?? TryGetHoveredOrFacingNpc();
                if (targetNpc == null || string.IsNullOrWhiteSpace(targetNpc.Name))
                {
                    return;
                }

                if (!looks.TryResolveNpc(targetNpc.Name, out string npcKey, out NpcLookEntry lookEntry))
                {
                    ShowHudMessage(targetNpc.Name, $"{GetFallbackDisplayName(targetNpc)}：暂无可切换的外观方案");
                    return;
                }

                LookCycleResult result = LookCycleHelper.CycleLinkedSet(
                    npcKey,
                    lookEntry,
                    choices.GetChoiceOrNull(npcKey),
                    runtimeFolders,
                    bridgeAvailable);
                ApplyCycleResult(npcKey, lookEntry, result);
            }
            else
            {
                // 分开切：对话时若有高清候选且 Portraiture 就绪则轮换高清文件夹与「不用高清」，否则切普通立绘；平时切行走图
                NPC? speaker = TryGetDialogueSpeaker();
                if (speaker != null && !string.IsNullOrWhiteSpace(speaker.Name))
                {
                    if (!looks.TryResolveNpc(speaker.Name, out string npcKey, out NpcLookEntry lookEntry))
                    {
                        ShowHudMessage(speaker.Name, $"{GetFallbackDisplayName(speaker)} · 立绘：暂无可切换的方案");
                        return;
                    }

                    NpcChoice? currentChoice = choices.GetChoiceOrNull(npcKey);
                    LookCycleResult result;
                    if (bridgeAvailable && lookEntry.HasHdOptions)
                    {
                        string? effectiveFolder = _portraitureBridge.GetEffectiveFolderForNpc(npcKey);
                        result = LookCycleHelper.CycleDialogueHd(
                            npcKey,
                            lookEntry,
                            currentChoice,
                            runtimeFolders,
                            effectiveFolder);
                    }
                    else
                    {
                        result = LookCycleHelper.CycleSingleSlot(
                            npcKey,
                            lookEntry,
                            currentChoice,
                            LookSlotKind.Portrait);
                    }
                    ApplyCycleResult(npcKey, lookEntry, result);
                }
                else
                {
                    NPC? worldNpc = TryGetHoveredOrFacingNpc();
                    if (worldNpc == null || string.IsNullOrWhiteSpace(worldNpc.Name))
                    {
                        return;
                    }

                    if (!looks.TryResolveNpc(worldNpc.Name, out string npcKey, out NpcLookEntry lookEntry))
                    {
                        ShowHudMessage(worldNpc.Name, $"{GetFallbackDisplayName(worldNpc)} · 行走图：暂无可切换的方案");
                        return;
                    }

                    LookCycleResult result = LookCycleHelper.CycleSingleSlot(
                        npcKey,
                        lookEntry,
                        choices.GetChoiceOrNull(npcKey),
                        LookSlotKind.Sprite);
                    ApplyCycleResult(npcKey, lookEntry, result);
                }
            }
        }
        catch (Exception ex)
        {
            Monitor.Log($"处理快捷键切换外观时发生异常：{ex.Message}", LogLevel.Error);
        }
    }

    /// <summary>
    /// 持久化一次切换结果并在世界内热更新（含当帧同步 Portraiture preset），不销毁任何虚拟纹理。
    /// </summary>
    private void ApplyCycleResult(string npcKey, NpcLookEntry lookEntry, LookCycleResult result)
    {
        if (result.Changed)
        {
            bool saved = _store.UpdateNpcChoiceAndSave(
                npcKey,
                result.PortraitOptionId,
                result.SpriteOptionId,
                result.HdOptionId,
                logError: msg => Monitor.Log(msg, LogLevel.Warn));
            if (!saved)
            {
                ShowHudMessage(npcKey, "外观选择未保存，请检查 choices.json 后重试");
                return;
            }

            _portraitureBridge.ApplySingleChoice(npcKey, lookEntry, result.HdOptionId);
            InvalidateAndRefreshWorld(new[] { npcKey });
        }

        ShowHudMessage(npcKey, result.HudMessage);
    }

    /// <summary>
    /// 仅使 Data/Characters 缓存失效并对受影响的 NPC 重新调用 ChooseAppearance()，
    /// 严禁对任何虚拟纹理执行 Invalidate 或 Dispose。
    /// </summary>
    private void InvalidateAndRefreshWorld(IEnumerable<string>? affectedNpcs)
    {
        bool invalidated = Helper.GameContent.InvalidateCache("Data/Characters");

        // 若 Game1.characterData 已存在但因特殊时机未被 ContentManager 缓存命中，主动重载一次字典引用
        if (!invalidated && Game1.characterData != null)
        {
            Game1.characterData = DataLoader.Characters(Game1.content);
        }

        if (!Context.IsWorldReady)
        {
            return;
        }

        HashSet<string>? targetNames = affectedNpcs != null
            ? new HashSet<string>(affectedNpcs, StringComparer.OrdinalIgnoreCase)
            : null;

        if (targetNames is { Count: 0 })
        {
            return;
        }

        var matchedInstances = new HashSet<NPC>(ReferenceEqualityComparer.Instance);

        // 1. 遍历所有常规地图、室内建筑及生成地图中的角色实例
        Utility.ForEachCharacter(npc =>
        {
            if (IsMatchingVillagerNpc(npc, targetNames))
            {
                matchedInstances.Add(npc);
            }
            return true;
        }, includeEventActors: true);

        // 2. 遍历当前剧情事件或节日临时地图中的 actors（Utility.ForEachCharacter 不会遍历 Event.actors）
        CollectEventActors(Game1.CurrentEvent, targetNames, matchedInstances);
        CollectEventActors(Game1.currentLocation?.currentEvent, targetNames, matchedInstances);

        // 3. 确保当前正在对话的 speaker 实例也被覆盖（DialogueBox.drawPortrait 每帧直接读取 speaker.Portrait）
        NPC? activeSpeaker = TryGetDialogueSpeaker();
        if (activeSpeaker != null && IsMatchingVillagerNpc(activeSpeaker, targetNames))
        {
            matchedInstances.Add(activeSpeaker);
        }

        if (Game1.currentSpeaker != null && IsMatchingVillagerNpc(Game1.currentSpeaker, targetNames))
        {
            matchedInstances.Add(Game1.currentSpeaker);
        }

        // 4. 对所有匹配的实例重新挑选外观
        foreach (NPC npc in matchedInstances)
        {
            try
            {
                npc.ChooseAppearance();
            }
            catch (Exception ex)
            {
                Monitor.Log($"刷新 NPC '{npc.Name}' 外观时发生异常：{ex.Message}", LogLevel.Warn);
            }
        }
    }

    private static void CollectEventActors(Event? evt, HashSet<string>? targetNames, HashSet<NPC> bucket)
    {
        if (evt?.actors == null)
        {
            return;
        }

        foreach (NPC actor in evt.actors)
        {
            if (IsMatchingVillagerNpc(actor, targetNames))
            {
                bucket.Add(actor);
            }
        }
    }

    private static bool IsMatchingVillagerNpc(NPC? npc, HashSet<string>? targetNames)
    {
        if (npc == null || string.IsNullOrWhiteSpace(npc.Name))
        {
            return false;
        }

        return targetNames == null || targetNames.Contains(npc.Name);
    }

    /// <summary>
    /// 获取当前打开的对话框中的说话人（若有）。
    /// </summary>
    private static NPC? TryGetDialogueSpeaker()
    {
        if (Game1.activeClickableMenu is DialogueBox dialogueBox && dialogueBox.characterDialogue?.speaker != null)
        {
            return dialogueBox.characterDialogue.speaker;
        }

        if (Game1.dialogueUp && Game1.currentSpeaker != null)
        {
            return Game1.currentSpeaker;
        }

        return null;
    }

    /// <summary>
    /// 查找鼠标光标指着的 NPC；若鼠标未指向任何 NPC，则查找玩家面前相邻格的 NPC。
    /// 同时兼容普通场景与节日/剧情事件中的角色。
    /// </summary>
    private NPC? TryGetHoveredOrFacingNpc()
    {
        GameLocation? location = Game1.currentLocation;
        if (location == null)
        {
            return null;
        }

        List<NPC> candidates = GetCurrentLocationNpcs(location);
        if (candidates.Count == 0)
        {
            return null;
        }

        // 1. 鼠标指着的 NPC 优先
        ICursorPosition cursor = Helper.Input.GetCursorPosition();
        Vector2 cursorWorldPixels = cursor.ScreenPixels + new Vector2(Game1.viewport.X, Game1.viewport.Y);
        Point cursorWorldPoint = new((int)cursorWorldPixels.X, (int)cursorWorldPixels.Y);
        Vector2 cursorTile = cursor.Tile;

        NPC? bestHovered = null;
        float bestDistSq = float.MaxValue;

        foreach (NPC npc in candidates)
        {
            Rectangle visualRect = GetNpcVisualWorldBounds(npc);
            bool hit = visualRect.Contains(cursorWorldPoint)
                       || npc.GetBoundingBox().Contains(cursorWorldPoint)
                       || npc.Tile == cursorTile;

            if (hit)
            {
                Vector2 center = new(visualRect.Center.X, visualRect.Center.Y);
                float distSq = Vector2.DistanceSquared(center, cursorWorldPixels);
                if (distSq < bestDistSq)
                {
                    bestDistSq = distSq;
                    bestHovered = npc;
                }
            }
        }

        if (bestHovered != null)
        {
            return bestHovered;
        }

        // 2. 退而取玩家面前相邻一格的 NPC
        if (Game1.player == null)
        {
            return null;
        }

        Vector2 facingTile = Utility.getTranslatedVector2(Game1.player.Tile, Game1.player.FacingDirection, 1f);
        Rectangle facingTileBox = new((int)facingTile.X * 64, (int)facingTile.Y * 64, 64, 64);

        NPC? bestFacing = null;
        float bestFacingDistSq = float.MaxValue;
        Vector2 facingCenter = new(facingTileBox.Center.X, facingTileBox.Center.Y);

        foreach (NPC npc in candidates)
        {
            if (npc.Tile == facingTile || npc.GetBoundingBox().Intersects(facingTileBox))
            {
                float distSq = Vector2.DistanceSquared(npc.getStandingPosition(), facingCenter);
                if (distSq < bestFacingDistSq)
                {
                    bestFacingDistSq = distSq;
                    bestFacing = npc;
                }
            }
        }

        return bestFacing;
    }

    /// <summary>
    /// 收集当前地图中可见的候选 NPC（包含节日/事件中的 Event.actors）。
    /// </summary>
    private static List<NPC> GetCurrentLocationNpcs(GameLocation location)
    {
        var list = new List<NPC>();
        var seen = new HashSet<NPC>(ReferenceEqualityComparer.Instance);

        if (Game1.eventUp && location.currentEvent?.actors != null)
        {
            foreach (NPC actor in location.currentEvent.actors)
            {
                if (IsInteractableNpc(actor) && seen.Add(actor))
                {
                    list.Add(actor);
                }
            }
        }

        if (Game1.CurrentEvent?.actors != null)
        {
            foreach (NPC actor in Game1.CurrentEvent.actors)
            {
                if (IsInteractableNpc(actor) && seen.Add(actor))
                {
                    list.Add(actor);
                }
            }
        }

        foreach (NPC npc in location.characters)
        {
            if (IsInteractableNpc(npc) && seen.Add(npc))
            {
                list.Add(npc);
            }
        }

        return list;
    }

    private static bool IsInteractableNpc(NPC? npc)
    {
        return npc != null
               && !npc.IsInvisible
               && !npc.IsMonster
               && !string.IsNullOrWhiteSpace(npc.Name);
    }

    /// <summary>
    /// 计算 NPC 在世界像素坐标系下的完整视觉矩形（覆盖脚底碰撞格与上半身精灵区域，便于鼠标指头/指身均可命中）。
    /// </summary>
    private static Rectangle GetNpcVisualWorldBounds(NPC npc)
    {
        Rectangle bounding = npc.GetBoundingBox();
        int spriteWidth = (npc.Sprite?.SpriteWidth ?? 16) * 4;
        int spriteHeight = (npc.Sprite?.SpriteHeight ?? 32) * 4;

        int x = bounding.Center.X - spriteWidth / 2;
        int y = bounding.Bottom - spriteHeight;
        return new Rectangle(x, y, spriteWidth, spriteHeight);
    }

    private static string GetFallbackDisplayName(NPC npc)
    {
        return string.IsNullOrWhiteSpace(npc.displayName) ? npc.Name : npc.displayName;
    }

    /// <summary>
    /// 在左下角弹出无图标的 HUD 提示消息；相同 NPC 的连续按键切换使用固定 type 键原地替换，不堆叠刷屏。
    /// </summary>
    private static void ShowHudMessage(string npcKey, string text)
    {
        var msg = new HUDMessage(text, 3000f)
        {
            noIcon = true,
            type = $"SdvModManager.NpcLook:{npcKey}"
        };
        Game1.addHUDMessage(msg);
    }

    /// <summary>
    /// 预先将 looks.json 中所有有效外部 PNG 注册到虚拟资产表中。
    /// </summary>
    private void PreRegisterKnownVirtualAssets(LooksDocument looks)
    {
        foreach (KeyValuePair<string, NpcLookEntry> kvp in looks.Npcs)
        {
            RegisterSlotFiles(kvp.Value?.Portrait);
            RegisterSlotFiles(kvp.Value?.Sprite);
        }
    }

    private void RegisterSlotFiles(LookSlotData? slot)
    {
        if (slot?.Options == null)
        {
            return;
        }

        foreach (LookOption opt in slot.Options)
        {
            if (opt?.Variants == null)
            {
                continue;
            }

            foreach (LookVariant variant in opt.Variants)
            {
                string? file = variant?.Texture?.File;
                if (!string.IsNullOrWhiteSpace(file) && _registry.IsValidPngFile(file.Trim()))
                {
                    _registry.RegisterFile(file.Trim());
                }
            }
        }
    }

    // =========================================================================
    // SMAPI 控制台调试与验收命令
    // =========================================================================

    private void RegisterConsoleCommands(IModHelper helper)
    {
        helper.ConsoleCommands.Add(
            "npclook_list",
            "列出指定 NPC 的候选外观方案和当前选择。\n用法：npclook_list <npc>",
            OnCommandList);

        helper.ConsoleCommands.Add(
            "npclook_set",
            "设置指定 NPC 的普通立绘、行走图或 Portraiture 高清立绘方案。\n用法：npclook_set <npc> <portrait|sprite|hd> <optionId|vanilla|default>",
            OnCommandSet);

        helper.ConsoleCommands.Add(
            "npclook_dump",
            "打印指定 NPC 在 Data/Characters 中的当前 Appearance 条目列表。\n用法：npclook_dump <npc>",
            OnCommandDump);
    }

    private void OnCommandList(string command, string[] args)
    {
        try
        {
            // 命令执行前先同步一次磁盘最新状态（支持在标题界面直接做控制台冒烟验证）
            if (_store.PollAndReloadIfChanged(
                out HashSet<string> changed,
                logInfo: null,
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn)))
            {
                PreRegisterKnownVirtualAssets(_store.CurrentLooks);
                InvalidateAndRefreshWorld(changed);
            }

            LooksDocument looks = _store.CurrentLooks;
            ChoicesDocument choices = _store.GetChoicesSnapshot();

            if (args.Length < 1 || string.IsNullOrWhiteSpace(args[0]))
            {
                string known = looks.Npcs.Count > 0
                    ? string.Join(", ", looks.Npcs.Keys.OrderBy(k => k, StringComparer.OrdinalIgnoreCase))
                    : "（当前 looks.json 为空或不存在）";
                Monitor.Log($"用法：npclook_list <npc>\n当前已知 NPC：{known}", LogLevel.Info);
                return;
            }

            if (!looks.TryResolveNpc(args[0], out string npcKey, out NpcLookEntry entry))
            {
                Monitor.Log($"在 looks.json 中未找到 NPC '{args[0]}'。", LogLevel.Warn);
                return;
            }

            NpcChoice? choice = choices.GetChoiceOrNull(npcKey);
            var sb = new StringBuilder();
            sb.AppendLine($"=== NPC 外观候选：{npcKey}（{entry.DisplayName ?? npcKey}）===");
            sb.AppendLine($"Portraiture 接管立绘：{entry.PortraitureManaged}");

            AppendSlotSummary(sb, "portrait（立绘）", entry.Portrait, choice?.Portrait);
            AppendSlotSummary(sb, "sprite（行走图）", entry.Sprite, choice?.Sprite);
            AppendHdSlotSummary(sb, entry.Hd, choice?.Hd, _portraitureBridge.GetEffectiveFolderForNpc(npcKey));

            List<CandidateSet> sets = LookCycleHelper.BuildCandidateSets(entry);
            sb.AppendLine($"[整套合并候选集 sets（共 {sets.Count} 套）]");
            foreach (CandidateSet set in sets)
            {
                sb.AppendLine($"  - {set.Id} | {set.Name} (hasPortrait={set.HasPortrait}, hasSprite={set.HasSprite})");
            }

            Monitor.Log(sb.ToString().TrimEnd(), LogLevel.Info);
        }
        catch (Exception ex)
        {
            Monitor.Log($"执行 npclook_list 时发生异常：{ex.Message}", LogLevel.Error);
        }
    }

    private static void AppendSlotSummary(StringBuilder sb, string title, LookSlotData? slot, string? selectedId)
    {
        string selectedDisplay = string.IsNullOrWhiteSpace(selectedId) ? "default（默认）" : selectedId;
        string defaultId = slot?.DefaultOptionId ?? "<null>";
        sb.AppendLine($"[{title}] 当前选择 = {selectedDisplay} | defaultOptionId = {defaultId}");

        if (slot == null || slot.Options.Count == 0)
        {
            sb.AppendLine("  （无候选方案）");
            return;
        }

        foreach (LookOption opt in slot.Options)
        {
            if (opt == null)
            {
                continue;
            }

            var tags = new List<string>();
            if (string.Equals(opt.Id, slot.DefaultOptionId, StringComparison.Ordinal))
            {
                tags.Add("默认生效");
            }
            if (!string.IsNullOrWhiteSpace(selectedId) && string.Equals(opt.Id, selectedId, StringComparison.Ordinal))
            {
                tags.Add("当前显式选中");
            }
            if (opt.Partial)
            {
                tags.Add("partial");
            }

            string tagText = tags.Count > 0 ? $" [{string.Join(", ", tags)}]" : string.Empty;
            sb.AppendLine($"  - {opt.Id}: {opt.Name} (变体数={opt.Variants.Count}){tagText}");
            if (opt.Notes.Count > 0)
            {
                sb.AppendLine($"      说明：{string.Join("；", opt.Notes)}");
            }
        }
    }

    private static void AppendHdSlotSummary(StringBuilder sb, HdLookSlotData? hdSlot, string? selectedHd, string? runtimeEffective)
    {
        string selectedDisplay = string.IsNullOrWhiteSpace(selectedHd) ? "null（跟随 Portraiture）" : selectedHd;
        string runtimeDisplay = string.IsNullOrWhiteSpace(runtimeEffective) ? "<未知/未启用>" : runtimeEffective;
        sb.AppendLine($"[hd（高清立绘）] 当前选择 = {selectedDisplay} | 运行时生效文件夹 = {runtimeDisplay}");

        if (hdSlot == null || hdSlot.Options.Count == 0)
        {
            sb.AppendLine("  （无高清候选方案）");
            return;
        }

        foreach (HdLookOption opt in hdSlot.Options)
        {
            if (opt == null)
            {
                continue;
            }

            bool isSel = !string.IsNullOrWhiteSpace(selectedHd) &&
                         string.Equals(opt.Id, selectedHd, StringComparison.OrdinalIgnoreCase);
            string tag = isSel ? " [当前显式选中]" : string.Empty;
            sb.AppendLine($"  - {opt.Id} (folder={opt.Folder}, kind={opt.SourceKind}): {opt.Name} (变体数={opt.Variants.Count}){tag}");
        }
    }

    private void OnCommandSet(string command, string[] args)
    {
        try
        {
            if (args.Length < 3)
            {
                Monitor.Log("用法：npclook_set <npc> <portrait|sprite|hd> <optionId|vanilla|default>", LogLevel.Warn);
                return;
            }

            if (_store.PollAndReloadIfChanged(out _, logInfo: null, logWarn: msg => Monitor.Log(msg, LogLevel.Warn)))
            {
                PreRegisterKnownVirtualAssets(_store.CurrentLooks);
            }

            LooksDocument looks = _store.CurrentLooks;
            if (!looks.TryResolveNpc(args[0], out string npcKey, out NpcLookEntry entry))
            {
                Monitor.Log($"在 looks.json 中未找到 NPC '{args[0]}'。", LogLevel.Warn);
                return;
            }

            string rawKind = args[1].Trim().ToLowerInvariant();
            if (rawKind is not ("portrait" or "sprite" or "hd"))
            {
                Monitor.Log($"无效的外观类型 '{args[1]}'，必须为 portrait、sprite 或 hd。", LogLevel.Warn);
                return;
            }

            string rawOption = args[2].Trim();
            bool isDefault = string.Equals(rawOption, "default", StringComparison.OrdinalIgnoreCase);

            ChoicesDocument choices = _store.GetChoicesSnapshot();
            NpcChoice? current = choices.GetChoiceOrNull(npcKey);

            string? newPortrait = current?.Portrait;
            string? newSprite = current?.Sprite;
            string? newHd = current?.Hd;
            string? appliedValueDisplay;

            if (rawKind == "hd")
            {
                if (isDefault)
                {
                    newHd = null;
                    appliedValueDisplay = "default（跟随 Portraiture）";
                }
                else if (string.Equals(rawOption, "vanilla", StringComparison.OrdinalIgnoreCase))
                {
                    newHd = "vanilla";
                    appliedValueDisplay = "vanilla";
                }
                else
                {
                    HdLookOption? foundHd = entry.Hd?.FindOption(rawOption);
                    if (foundHd == null)
                    {
                        string available = entry.Hd?.Options.Count > 0
                            ? string.Join(", ", entry.Hd.Options.Select(o => o.Id))
                            : "无";
                        Monitor.Log(
                            $"NPC '{npcKey}' 的 hd 中不存在方案 '{rawOption}'。可用方案：{available}, default",
                            LogLevel.Warn);
                        return;
                    }
                    newHd = foundHd.Id;
                    appliedValueDisplay = newHd;
                }
            }
            else
            {
                LookSlotData? targetSlot = rawKind == "portrait" ? entry.Portrait : entry.Sprite;
                string? targetOptionId = null;

                if (!isDefault)
                {
                    LookOption? found = targetSlot?.FindOption(rawOption);
                    if (found == null)
                    {
                        string available = targetSlot?.Options.Count > 0
                            ? string.Join(", ", targetSlot.Options.Select(o => o.Id))
                            : "无";
                        Monitor.Log(
                            $"NPC '{npcKey}' 的 {rawKind} 中不存在方案 '{rawOption}'。可用方案：{available}, default",
                            LogLevel.Warn);
                        return;
                    }
                    targetOptionId = found.Id;
                }

                if (rawKind == "portrait")
                {
                    newPortrait = targetOptionId;
                }
                else
                {
                    newSprite = targetOptionId;
                }
                appliedValueDisplay = targetOptionId ?? "default";
            }

            bool saved = _store.UpdateNpcChoiceAndSave(
                npcKey,
                newPortrait,
                newSprite,
                newHd,
                logError: msg => Monitor.Log(msg, LogLevel.Error));

            if (!saved)
                return;

            if (rawKind == "hd")
            {
                _portraitureBridge.ApplySingleChoice(npcKey, entry, newHd);
            }
            InvalidateAndRefreshWorld(new[] { npcKey });

            Monitor.Log(
                $"已更新 '{npcKey}' 的 {rawKind} 为 '{appliedValueDisplay}'，已保存到 choices.json。",
                LogLevel.Info);
        }
        catch (Exception ex)
        {
            Monitor.Log($"执行 npclook_set 时发生异常：{ex.Message}", LogLevel.Error);
        }
    }

    private void OnCommandDump(string command, string[] args)
    {
        try
        {
            if (args.Length < 1 || string.IsNullOrWhiteSpace(args[0]))
            {
                Monitor.Log("用法：npclook_dump <npc> [--verify]", LogLevel.Warn);
                return;
            }

            bool verifyTextures = args.Skip(1).Any(a => string.Equals(a, "--verify", StringComparison.OrdinalIgnoreCase));

            if (_store.PollAndReloadIfChanged(
                out HashSet<string> changed,
                logInfo: null,
                logWarn: msg => Monitor.Log(msg, LogLevel.Warn)))
            {
                PreRegisterKnownVirtualAssets(_store.CurrentLooks);
                InvalidateAndRefreshWorld(changed);
            }

            var characters = Helper.GameContent.Load<Dictionary<string, CharacterData>>("Data/Characters");
            string query = args[0].Trim();
            string? matchedKey = null;
            CharacterData? charData = null;

            if (characters.TryGetValue(query, out charData))
            {
                matchedKey = query;
            }
            else
            {
                foreach (KeyValuePair<string, CharacterData> kvp in characters)
                {
                    if (string.Equals(kvp.Key, query, StringComparison.OrdinalIgnoreCase))
                    {
                        matchedKey = kvp.Key;
                        charData = kvp.Value;
                        break;
                    }
                }
            }

            if (matchedKey == null || charData == null)
            {
                Monitor.Log($"在 Data/Characters 中未找到角色 '{query}'。", LogLevel.Warn);
                return;
            }

            List<CharacterAppearanceData>? appearances = charData.Appearance;
            var sb = new StringBuilder();
            sb.AppendLine($"=== Data/Characters[{matchedKey}].Appearance（共 {appearances?.Count ?? 0} 条）===");

            if (appearances == null || appearances.Count == 0)
            {
                sb.AppendLine("  （列表为空，使用原版默认贴图）");
            }
            else
            {
                for (int i = 0; i < appearances.Count; i++)
                {
                    CharacterAppearanceData? item = appearances[i];
                    if (item == null)
                    {
                        sb.AppendLine($"  [{i}] <null>");
                        continue;
                    }

                    string line =
                        $"  [{i}] Id={item.Id ?? "<null>"} | Precedence={item.Precedence} | Weight={item.Weight} | " +
                        $"Season={(item.Season?.ToString() ?? "*")} | Indoors={item.Indoors} | Outdoors={item.Outdoors} | " +
                        $"Island={item.IsIslandAttire} | Condition={item.Condition ?? "*"} | " +
                        $"Portrait={item.Portrait ?? "<default>"} | Sprite={item.Sprite ?? "<default>"}";

                    if (verifyTextures && item.Id != null && item.Id.StartsWith(AppearanceCombiner.GeneratedIdPrefix, StringComparison.Ordinal))
                    {
                        line += $" | Verify=[Portrait:{VerifyTextureLoad(item.Portrait)}, Sprite:{VerifyTextureLoad(item.Sprite)}]";
                    }

                    sb.AppendLine(line);
                }
            }

            Monitor.Log(sb.ToString().TrimEnd(), LogLevel.Info);
        }
        catch (Exception ex)
        {
            Monitor.Log($"执行 npclook_dump 时发生异常：{ex.Message}", LogLevel.Error);
        }
    }

    /// <summary>
    /// 实机验证指定资产名能否通过 SMAPI GameContent 成功加载为 Texture2D 并返回尺寸摘要。
    /// </summary>
    private string VerifyTextureLoad(string? assetName)
    {
        if (string.IsNullOrWhiteSpace(assetName))
        {
            return "default";
        }

        try
        {
            var tex = Helper.GameContent.Load<Texture2D>(assetName);
            return $"{tex.Width}x{tex.Height}";
        }
        catch (Exception ex)
        {
            return $"ERR({ex.GetType().Name})";
        }
    }
}
