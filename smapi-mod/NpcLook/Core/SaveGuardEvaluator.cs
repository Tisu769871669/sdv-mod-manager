using System.Text;
using System.Text.Json;
using SdvModManager.NpcLook.Models;

namespace SdvModManager.NpcLook.Core;

/// <summary>
/// 负责容错读取内置模组目录下的 <c>save-guard.json</c>（与 <see cref="JsonFileStore"/> 完全解耦，异常互不影响）。
/// </summary>
public static class SaveGuardFileReader
{
    /// <summary>默认期望文件名。</summary>
    public const string DefaultFileName = "save-guard.json";

    private static readonly JsonSerializerOptions ReadOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true
    };

    /// <summary>
    /// 安全读取指定路径的 <c>save-guard.json</c>；文件不存在返回 null 且不打警告，文件损坏时记录警告并返回 null。
    /// </summary>
    public static SaveGuardDocument? TryLoad(string filePath, Action<string>? logWarn = null)
    {
        if (string.IsNullOrWhiteSpace(filePath) || !File.Exists(filePath))
        {
            return null;
        }

        try
        {
            using var fs = new FileStream(filePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using var reader = new StreamReader(fs, Encoding.UTF8, detectEncodingFromByteOrderMarks: true);
            string raw = reader.ReadToEnd();

            // 空文件或纯空白文件直接视为无效文档并放行
            if (string.IsNullOrWhiteSpace(raw))
            {
                logWarn?.Invoke("读取 save-guard.json 失败：文件内容为空。");
                return null;
            }

            SaveGuardDocument? parsed = JsonSerializer.Deserialize<SaveGuardDocument>(raw, ReadOptions);
            if (parsed == null)
            {
                logWarn?.Invoke("读取 save-guard.json 失败：反序列化结果为空。");
                return null;
            }

            if (parsed.Version is not (1 or 2))
            {
                logWarn?.Invoke($"读取 save-guard.json 失败：不支持的版本号 {parsed.Version}（预期为 1 或 2）。");
                return null;
            }

            parsed.Saves ??= new Dictionary<string, SaveGuardSaveExpectation>(StringComparer.Ordinal);
            return parsed;
        }
        catch (Exception ex)
        {
            logWarn?.Invoke($"读取 save-guard.json 失败，本次读档跳过存档保护检查：{ex.Message}");
            return null;
        }
    }
}

/// <summary>
/// 单个缺失模组在游戏内提示框中展示的结构化详情。
/// </summary>
public sealed record SaveGuardMissingModDetail(
    string SuiteKey,
    string DisplayName,
    IReadOnlyList<string> MissingUniqueIds,
    string WhatAddedZh,
    string ConsequenceZh,
    string? SaveEvidenceZh);

/// <summary>
/// 一次读档保护核对的纯逻辑判定结果。
/// </summary>
public sealed class SaveGuardCheckResult
{
    /// <summary>是否需要弹出游戏内中文保护提示框。</summary>
    public bool ShouldPrompt => HasMissingMods || HasProfileMismatch;

    /// <summary>是否存在缺失（未启用、未安装或因缺前置未加载）的存档内容模组。</summary>
    public bool HasMissingMods => MissingMods.Count > 0;

    /// <summary>存档已绑定玩法方案，且管家当前激活方案与绑定方案不一致。</summary>
    public bool HasProfileMismatch { get; init; }

    /// <summary>仅玩法方案不一致、存档用到的模组均已加载（较轻提醒，不按缺模组高危警告处理）。</summary>
    public bool IsProfileMismatchOnly => HasProfileMismatch && !HasMissingMods;

    /// <summary>未触发弹窗时的跳过原因标识（仅供日志与单测诊断）。</summary>
    public string? SkipReason { get; init; }

    /// <summary>当前存档文件夹名。</summary>
    public string SaveFolder { get; init; } = string.Empty;

    /// <summary>面向玩家展示的农场名。</summary>
    public string FarmName { get; init; } = string.Empty;

    /// <summary>面向玩家展示的存档绑定方案名（多个方案以「 / 」拼接）。</summary>
    public string BoundProfileNamesDisplay { get; init; } = string.Empty;

    /// <summary>面向玩家展示的管家当前激活方案名（未选方案时为「未选玩法方案」）。</summary>
    public string ActiveProfileNameDisplay { get; init; } = "未选玩法方案";

    /// <summary>当前未加载的全部存档内容模组明细。</summary>
    public IReadOnlyList<SaveGuardMissingModDetail> MissingMods { get; init; } = Array.Empty<SaveGuardMissingModDetail>();

    /// <summary>
    /// 生成游戏内提示框主标题。
    /// </summary>
    public string BuildDialogTitle()
    {
        if (HasMissingMods && HasProfileMismatch)
        {
            return $"进存档保护：少了 {MissingMods.Count} 个模组，且玩法方案不一致";
        }
        if (HasMissingMods)
        {
            return $"进存档保护：这个存档少了 {MissingMods.Count} 个用到的模组";
        }
        if (HasProfileMismatch)
        {
            return "进存档提醒：当前玩法方案与这个存档绑定的不一致";
        }
        return "进存档保护：状态正常";
    }

    /// <summary>
    /// 生成游戏内提示框顶部的中文说明段落。
    /// </summary>
    public IReadOnlyList<string> BuildDialogSummaryLines()
    {
        var lines = new List<string>();
        string farmLabel = string.IsNullOrWhiteSpace(FarmName) ? SaveFolder : $"{FarmName}农场";

        if (HasProfileMismatch)
        {
            lines.Add($"• 方案不一致：「{farmLabel}」绑定的是方案「{BoundProfileNamesDisplay}」，但现在启用的是「{ActiveProfileNameDisplay}」。");
        }

        if (HasMissingMods)
        {
            lines.Add($"• 缺少存档模组：检测到 {MissingMods.Count} 个往「{farmLabel}」里加过内容的模组现在没有加载（详见下方清单）。");
            lines.Add("• 现在存档文件还没有被改动！点「返回标题画面（不存档）」可安全退出；如果继续玩并睡觉存档，缺失的内容可能会永久消失。");
        }
        else if (HasProfileMismatch)
        {
            lines.Add("• 该存档用到的存档内容模组目前都已加载，但当前可能启用了额外模组或不同配置。");
            lines.Add("• 现在存档文件还没有被改动；你可以先点「返回标题画面（不存档）」回管家切回绑定方案，或点「我知道了，继续玩」。");
        }

        return lines;
    }

    /// <summary>
    /// 生成玩家选择「我知道了，继续玩」后在睡前弹出的单条醒目中文 HUD 提醒文案。
    /// </summary>
    public string BuildPreSleepHudMessage()
    {
        if (HasMissingMods)
        {
            string sampleNames = string.Join("、", MissingMods.Take(2).Select(m => m.DisplayName));
            string suffix = MissingMods.Count > 2 ? $" 等 {MissingMods.Count} 个模组" : $"（{sampleNames}）";
            string text = MissingMods.Count <= 2
                ? $"存档保护提醒：当前缺少 {MissingMods.Count} 个存档模组{suffix}，现在睡觉存档可能会让自定义内容永久丢失！"
                : $"存档保护提醒：当前缺少 {sampleNames}{suffix}，现在睡觉存档可能会让自定义内容永久丢失！";
            return text;
        }

        if (HasProfileMismatch)
        {
            return $"存档保护提醒：当前方案「{ActiveProfileNameDisplay}」与本存档绑定的「{BoundProfileNamesDisplay}」不一致，睡觉存档前请确认！";
        }

        return string.Empty;
    }
}

/// <summary>
/// 进存档保护纯逻辑评估器（不依赖 SMAPI/MonoGame 静态状态，支持完整 xUnit 单测）。
/// </summary>
public static class SaveGuardEvaluator
{
    private const string DefaultWhatAddedZh = "往存档里新增过自定义物品、地点、建筑或角色";
    private const string DefaultConsequenceZh = "缺少该模组时，存档里的对应自定义内容无法加载，睡觉存档后可能永久丢失";

    /// <summary>
    /// 对照 <c>save-guard.json</c> 与当前已加载模组集合，评估当前读入的存档是否存在风险。
    /// </summary>
    /// <param name="document">从 <c>save-guard.json</c> 解析的期望文档。</param>
    /// <param name="saveFolderName">当前读入的存档文件夹名（<c>Constants.SaveFolderName</c>）。</param>
    /// <param name="enableSaveGuard"><c>config.json</c> 中的 <c>EnableSaveGuard</c> 开关。</param>
    /// <param name="isModLoaded">判定给定 <c>UniqueID</c> 当前是否已在 SMAPI 中加载的委托。</param>
    /// <param name="isMainPlayer">当前玩家是否为主机/单人房主（<c>Context.IsMainPlayer</c>）；联机副机为 <c>false</c>，一律放行。</param>
    public static SaveGuardCheckResult Evaluate(
        SaveGuardDocument? document,
        string? saveFolderName,
        bool enableSaveGuard,
        Func<string, bool> isModLoaded,
        bool isMainPlayer = true)
    {
        if (isModLoaded == null)
        {
            throw new ArgumentNullException(nameof(isModLoaded));
        }

        string safeFolder = saveFolderName?.Trim() ?? string.Empty;
        if (!isMainPlayer)
        {
            return new SaveGuardCheckResult { SaveFolder = safeFolder, SkipReason = "not_main_player" };
        }

        if (!enableSaveGuard)
        {
            return new SaveGuardCheckResult { SaveFolder = safeFolder, SkipReason = "disabled_in_config" };
        }

        if (document == null)
        {
            return new SaveGuardCheckResult { SaveFolder = safeFolder, SkipReason = "no_document" };
        }

        if (document.Version is not (1 or 2))
        {
            return new SaveGuardCheckResult { SaveFolder = safeFolder, SkipReason = "unsupported_version" };
        }

        if (document.BisectActive)
        {
            return new SaveGuardCheckResult { SaveFolder = safeFolder, SkipReason = "bisect_active" };
        }

        if (string.IsNullOrEmpty(safeFolder) || !document.TryResolveSave(safeFolder, out SaveGuardSaveExpectation expectation))
        {
            return new SaveGuardCheckResult { SaveFolder = safeFolder, SkipReason = "save_not_listed" };
        }

        string farmName = !string.IsNullOrWhiteSpace(expectation.FarmName)
            ? expectation.FarmName.Trim()
            : ExtractFallbackFarmName(safeFolder);

        // 1. 检查绑定的玩法方案是否与当前激活方案一致（未绑定任何方案的存档绝不报方案不一致）
        List<string> boundIds = (expectation.BoundProfileIds ?? new List<string>())
            .Where(id => !string.IsNullOrWhiteSpace(id))
            .Select(id => id.Trim())
            .ToList();

        string? activeId = string.IsNullOrWhiteSpace(document.ActiveProfileId)
            ? null
            : document.ActiveProfileId.Trim();

        bool hasProfileMismatch = boundIds.Count > 0 &&
            (activeId == null || !boundIds.Any(id => string.Equals(id, activeId, StringComparison.Ordinal)));

        List<string> boundNames = (expectation.BoundProfileNames ?? new List<string>())
            .Where(n => !string.IsNullOrWhiteSpace(n))
            .Select(n => n.Trim())
            .ToList();
        string boundDisplay = boundNames.Count > 0
            ? string.Join(" / ", boundNames)
            : string.Join(" / ", boundIds);
        string activeDisplay = !string.IsNullOrWhiteSpace(document.ActiveProfileName)
            ? document.ActiveProfileName.Trim()
            : "未选玩法方案";

        // 2. 检查该存档用到的「会往存档里加东西」的模组是否全部已加载
        var missingMods = new List<SaveGuardMissingModDetail>();
        var seenKeys = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        if (expectation.UsedMods != null)
        {
            foreach (SaveGuardModExpectation? mod in expectation.UsedMods)
            {
                if (mod == null)
                {
                    continue;
                }

                // 字段缺失或为 null：按「拿不准一律放行」原则跳过该条记录，不把玩家拦下
                if (mod.RequiredUniqueIds == null)
                {
                    continue;
                }

                var missingUids = new List<string>();
                List<string> reqUids;
                if (mod.RequiredUniqueIds.Count == 0)
                {
                    // 显式写入空数组 [] 时沿用现有语义：代表管家识别到该模组已从本地 Mods/ 卸载
                    reqUids = new List<string>();
                    missingUids.Add("(已从本地卸载)");
                }
                else
                {
                    reqUids = mod.RequiredUniqueIds
                        .Where(u => !string.IsNullOrWhiteSpace(u))
                        .Select(u => u.Trim())
                        .Distinct(StringComparer.OrdinalIgnoreCase)
                        .ToList();

                    if (reqUids.Count == 0)
                    {
                        // 非空数组但全是空字符串或空白项，语义不明确，按放行处理
                        continue;
                    }

                    foreach (string uid in reqUids)
                    {
                        if (!isModLoaded(uid))
                        {
                            missingUids.Add(uid);
                        }
                    }
                }

                if (missingUids.Count == 0)
                {
                    continue;
                }

                string displayName = !string.IsNullOrWhiteSpace(mod.DisplayName)
                    ? mod.DisplayName.Trim()
                    : (reqUids.FirstOrDefault() ?? (!string.IsNullOrWhiteSpace(mod.SuiteKey) ? mod.SuiteKey.Trim() : "未知模组"));

                string dedupeKey = !string.IsNullOrWhiteSpace(mod.SuiteKey)
                    ? mod.SuiteKey.Trim()
                    : displayName;

                if (!seenKeys.Add(dedupeKey))
                {
                    continue;
                }

                string whatAdded = !string.IsNullOrWhiteSpace(mod.SummaryZh)
                    ? mod.SummaryZh.Trim()
                    : DefaultWhatAddedZh;
                string consequence = !string.IsNullOrWhiteSpace(mod.ConsequenceZh)
                    ? mod.ConsequenceZh.Trim()
                    : BuildDefaultConsequenceZh(mod.Categories);
                string? evidence = string.IsNullOrWhiteSpace(mod.SaveEvidenceZh)
                    ? null
                    : mod.SaveEvidenceZh.Trim();

                missingMods.Add(new SaveGuardMissingModDetail(
                    SuiteKey: dedupeKey,
                    DisplayName: displayName,
                    MissingUniqueIds: missingUids,
                    WhatAddedZh: whatAdded,
                    ConsequenceZh: consequence,
                    SaveEvidenceZh: evidence));
            }
        }

        return new SaveGuardCheckResult
        {
            SaveFolder = safeFolder,
            FarmName = farmName,
            HasProfileMismatch = hasProfileMismatch,
            BoundProfileNamesDisplay = boundDisplay,
            ActiveProfileNameDisplay = activeDisplay,
            MissingMods = missingMods,
            SkipReason = (!hasProfileMismatch && missingMods.Count == 0) ? "all_clean" : null
        };
    }

    private static string ExtractFallbackFarmName(string saveFolder)
    {
        int idx = saveFolder.IndexOf('_');
        return idx > 0 ? saveFolder[..idx] : saveFolder;
    }

    private static string BuildDefaultConsequenceZh(List<string>? categories)
    {
        if (categories == null || categories.Count == 0)
        {
            return DefaultConsequenceZh;
        }

        var parts = new List<string>();
        if (categories.Any(c => string.Equals(c, "farms", StringComparison.OrdinalIgnoreCase)))
        {
            parts.Add("农场地形与布局可能错乱");
        }
        if (categories.Any(c => string.Equals(c, "items", StringComparison.OrdinalIgnoreCase) ||
                                string.Equals(c, "crops", StringComparison.OrdinalIgnoreCase)))
        {
            parts.Add("自定义物品或作物会变成错误物品或消失");
        }
        if (categories.Any(c => string.Equals(c, "buildings", StringComparison.OrdinalIgnoreCase)))
        {
            parts.Add("自定义建筑及内部物品会消失");
        }
        if (categories.Any(c => string.Equals(c, "locations", StringComparison.OrdinalIgnoreCase)))
        {
            parts.Add("自定义地图与室内布置无法加载");
        }
        if (categories.Any(c => string.Equals(c, "npcs", StringComparison.OrdinalIgnoreCase)))
        {
            parts.Add("新增角色及好感度事件会缺失");
        }

        if (parts.Count == 0)
        {
            return DefaultConsequenceZh;
        }

        return $"{string.Join("，", parts)}；睡觉存档后这些改动可能无法自动恢复";
    }
}

/// <summary>
/// 维护单次读档会话内的弹窗待展示态与「继续玩 → 睡前 HUD 二次提醒」状态机（纯逻辑类，便于单测）。
/// </summary>
public sealed class SaveGuardSessionTracker
{
    /// <summary>夜间触发睡前二次提醒的默认游戏时间阈值（22:00）。</summary>
    public const int NightReminderTimeThreshold = 2200;

    /// <summary>当前会话最近一次读档的评估结果。</summary>
    public SaveGuardCheckResult? CurrentResult { get; private set; }

    /// <summary>是否仍有待弹出的读档保护提示框。</summary>
    public bool PendingPrompt { get; private set; }

    /// <summary>玩家是否已点击「我知道了，继续玩」选择带风险继续游玩。</summary>
    public bool ContinuedWithRisk { get; private set; }

    /// <summary>在当前游戏日内是否已经弹出过一次睡前 HUD 提醒。</summary>
    public bool PreSleepRemindedToday { get; private set; }

    /// <summary>
    /// 在 <c>SaveLoaded</c> 完成评估后初始化本次读档会话状态。
    /// </summary>
    public void OnSaveEvaluated(SaveGuardCheckResult result)
    {
        CurrentResult = result ?? throw new ArgumentNullException(nameof(result));
        PendingPrompt = result.ShouldPrompt;
        ContinuedWithRisk = false;
        PreSleepRemindedToday = false;
    }

    /// <summary>
    /// 弹窗构造或绘制失败时清除待展示标记，防止后续每帧反复重试刷日志或阻塞玩家。
    /// </summary>
    public void DismissPendingPrompt()
    {
        PendingPrompt = false;
    }

    /// <summary>
    /// 玩家在弹窗中点击「返回标题画面（不存档）」。
    /// </summary>
    public void OnUserChoseReturnToTitle()
    {
        PendingPrompt = false;
        ContinuedWithRisk = false;
        PreSleepRemindedToday = false;
    }

    /// <summary>
    /// 玩家在弹窗中点击「我知道了，继续玩」。
    /// </summary>
    public void OnUserChoseContinueAnyway()
    {
        PendingPrompt = false;
        ContinuedWithRisk = CurrentResult?.ShouldPrompt == true;
        PreSleepRemindedToday = false;
    }

    /// <summary>
    /// 新的一天开始时重置当日的睡前 HUD 提醒标记（保留首日尚未弹出的 <see cref="PendingPrompt"/>）。
    /// </summary>
    public void OnDayStarted()
    {
        PreSleepRemindedToday = false;
    }

    /// <summary>
    /// 检查当前游戏时刻或床铺提问状态是否应弹出睡前 HUD 提醒（每个游戏日最多触发一次）。
    /// </summary>
    /// <param name="timeOfDay">当前游戏时间（如 600、2200）。</param>
    /// <param name="activeLocationQuestionKey">当前地图最近弹出的提问键（走到床铺弹「要睡觉了吗？」时为 <c>"Sleep"</c>）。</param>
    /// <param name="hudMessage">需要弹出的中文提醒文案。</param>
    public bool TryConsumePreSleepHudReminder(
        int timeOfDay,
        string? activeLocationQuestionKey,
        out string hudMessage)
    {
        hudMessage = string.Empty;
        if (!ContinuedWithRisk || PreSleepRemindedToday || CurrentResult == null || !CurrentResult.ShouldPrompt)
        {
            return false;
        }

        bool atBedSleepPrompt = string.Equals(activeLocationQuestionKey?.Trim(), "Sleep", StringComparison.OrdinalIgnoreCase);
        bool reachedNightTime = timeOfDay >= NightReminderTimeThreshold;
        if (!atBedSleepPrompt && !reachedNightTime)
        {
            return false;
        }

        PreSleepRemindedToday = true;
        hudMessage = CurrentResult.BuildPreSleepHudMessage();
        return !string.IsNullOrWhiteSpace(hudMessage);
    }

    /// <summary>
    /// 在 <c>GameLoop.Saving</c> 触发前作最后兜底：若玩家在 22:00 前通过其他方式直接触发存档且当天尚未提醒，补发一次提醒。
    /// </summary>
    public bool TryConsumeSavingFallbackReminder(out string hudMessage)
    {
        hudMessage = string.Empty;
        if (!ContinuedWithRisk || PreSleepRemindedToday || CurrentResult == null || !CurrentResult.ShouldPrompt)
        {
            return false;
        }

        PreSleepRemindedToday = true;
        hudMessage = CurrentResult.BuildPreSleepHudMessage();
        return !string.IsNullOrWhiteSpace(hudMessage);
    }

    /// <summary>
    /// 返回标题画面时清空全部会话状态，确保在标题界面切换另一个存档时互不串状态。
    /// </summary>
    public void OnReturnedToTitle()
    {
        CurrentResult = null;
        PendingPrompt = false;
        ContinuedWithRisk = false;
        PreSleepRemindedToday = false;
    }
}
