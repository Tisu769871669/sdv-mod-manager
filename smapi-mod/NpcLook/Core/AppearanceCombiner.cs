using SdvModManager.NpcLook.Models;
using StardewValley;
using StardewValley.GameData.Characters;

namespace SdvModManager.NpcLook.Core;

/// <summary>
/// 季节枚举（与星露谷 StardewValley.Season 一一对应，使纯逻辑无需加载游戏运行时即可独立执行）。
/// </summary>
public enum LookSeason
{
    Spring = 0,
    Summer = 1,
    Fall = 2,
    Winter = 3
}

/// <summary>
/// 生成的外观条目纯数据描述（与游戏运行时解耦，便于单元测试断言并可一键转为 CharacterAppearanceData）。
/// </summary>
public sealed class GeneratedAppearanceEntry
{
    /// <summary>条目唯一标识：SdvModManager.NpcLook_&lt;序号&gt;。</summary>
    public string Id { get; init; } = string.Empty;

    /// <summary>立绘资产名（null 表示沿用游戏默认立绘）。</summary>
    public string? Portrait { get; init; }

    /// <summary>行走图资产名（null 表示沿用游戏默认行走图）。</summary>
    public string? Sprite { get; init; }

    /// <summary>适用季节（null 表示全季节）。</summary>
    public LookSeason? Season { get; init; }

    /// <summary>室内是否生效。</summary>
    public bool Indoors { get; init; } = true;

    /// <summary>室外是否生效。</summary>
    public bool Outdoors { get; init; } = true;

    /// <summary>是否为姜岛海滩度假装。</summary>
    public bool IsIslandAttire { get; init; }

    /// <summary>合并后的逗号分隔 GSQ 条件字符串（null 表示无附加条件）。</summary>
    public string? Condition { get; init; }

    /// <summary>优先级（数值越小越先被 NPC.ChooseAppearance 选中）。</summary>
    public int Precedence { get; init; }

    /// <summary>权重（因每条 Precedence 严格唯一，Weight 不会触发随机抽签）。</summary>
    public int Weight { get; init; } = 1;

    /// <summary>约束具体度得分（用于调试与测试校验）。</summary>
    public int SpecificityScore { get; init; }

    /// <summary>转换为星露谷原生的 CharacterAppearanceData 对象。</summary>
    public CharacterAppearanceData ToGameData()
    {
        return new CharacterAppearanceData
        {
            Id = Id,
            Portrait = Portrait,
            Sprite = Sprite,
            Season = Season.HasValue ? (StardewValley.Season)(int)Season.Value : null,
            Indoors = Indoors,
            Outdoors = Outdoors,
            IsIslandAttire = IsIslandAttire,
            Condition = Condition,
            Precedence = Precedence,
            Weight = Weight
        };
    }
}

/// <summary>
/// NPC 外观变体两两组合、约束求交、海岛常服兜底与具体度排序核心引擎。
/// </summary>
public static class AppearanceCombiner
{
    /// <summary>我们生成的条目 ID 前缀，用于在重编辑时幂等清理旧条目。</summary>
    public const string GeneratedIdPrefix = "SdvModManager.NpcLook_";

    /// <summary>
    /// 内部归一化后的单侧变体表示。
    /// </summary>
    private sealed class NormalizedVariant
    {
        public string? AssetName { get; init; }
        public LookSeason? Season { get; init; }
        public bool Indoors { get; init; }
        public bool Outdoors { get; init; }
        public bool IsIslandAttire { get; init; }
        public IReadOnlyList<string> GsqClauses { get; init; } = Array.Empty<string>();
        public int OriginalIndex { get; init; }
        public bool IsSynthesizedIslandFallback { get; init; }
    }

    /// <summary>
    /// 待排序的组合中间项。
    /// </summary>
    private sealed class CombinedCandidate
    {
        public string? PortraitAsset { get; init; }
        public string? SpriteAsset { get; init; }
        public LookSeason? Season { get; init; }
        public bool Indoors { get; init; }
        public bool Outdoors { get; init; }
        public bool IsIslandAttire { get; init; }
        public string? Condition { get; init; }
        public int SpecificityScore { get; init; }
        public int FallbackTier { get; init; }
        public int PortraitIndex { get; init; }
        public int SpriteIndex { get; init; }
    }

    /// <summary>
    /// 为单个 NPC 生成需要插入到 Data/Characters[npc].Appearance 最前面的条目列表。
    /// 若该 NPC 两种类型均处于默认状态，则返回空列表（模组完全不插手）。
    /// </summary>
    public static List<GeneratedAppearanceEntry> BuildEntries(
        string npcKey,
        NpcLookEntry? lookEntry,
        NpcChoice? choice,
        VirtualAssetRegistry registry,
        int minExistingPrecedence = 0,
        Func<string, bool>? fileExistsOverride = null,
        Action<string>? logWarn = null)
    {
        var result = new List<GeneratedAppearanceEntry>();

        // 1. 无候选数据或立绘与行走图均为默认时，模组完全不插手
        if (lookEntry == null || choice == null || choice.IsAllDefault)
        {
            return result;
        }

        // 2. 解析两侧选中的方案：未显式指定（null）时等同于选 defaultOptionId
        bool portraitExplicit = !string.IsNullOrWhiteSpace(choice.Portrait);
        bool spriteExplicit = !string.IsNullOrWhiteSpace(choice.Sprite);

        LookOption? portraitOption = ResolveSlotOption(
            npcKey, "portrait", lookEntry.Portrait, choice.Portrait, registry, logWarn, out bool portraitFellBackToDefault);
        LookOption? spriteOption = ResolveSlotOption(
            npcKey, "sprite", lookEntry.Sprite, choice.Sprite, registry, logWarn, out bool spriteFellBackToDefault);

        // 若玩家显式指定的方案在最新 looks.json 中均已不存在（例如对应美化包已被卸载），回退后两侧皆为默认，不插手
        bool effectivePortraitNonDefault = portraitExplicit && !portraitFellBackToDefault;
        bool effectiveSpriteNonDefault = spriteExplicit && !spriteFellBackToDefault;
        if (!effectivePortraitNonDefault && !effectiveSpriteNonDefault)
        {
            return result;
        }

        // 3. 将两侧方案的变体校验并归一化（含缺失文件跳过与海岛装常服自兜底）
        List<NormalizedVariant> portraitVariants = NormalizeOptionVariants(
            npcKey, "portrait", portraitOption, registry, fileExistsOverride, logWarn, out bool portraitAllVariantsFailed);
        List<NormalizedVariant> spriteVariants = NormalizeOptionVariants(
            npcKey, "sprite", spriteOption, registry, fileExistsOverride, logWarn, out bool spriteAllVariantsFailed);

        // 若显式选中的一侧所有贴图文件均损坏/缺失，且另一侧本来就是默认，则放弃插手避免覆盖为空
        if ((effectivePortraitNonDefault && portraitAllVariantsFailed && !effectiveSpriteNonDefault) ||
            (effectiveSpriteNonDefault && spriteAllVariantsFailed && !effectivePortraitNonDefault) ||
            (portraitAllVariantsFailed && spriteAllVariantsFailed))
        {
            return result;
        }

        // 4. 两两组合（笛卡尔积约束求交）
        var candidates = new List<CombinedCandidate>();
        foreach (NormalizedVariant pv in portraitVariants)
        {
            foreach (NormalizedVariant sv in spriteVariants)
            {
                // 海岛装约束必须一致
                if (pv.IsIslandAttire != sv.IsIslandAttire)
                {
                    continue;
                }

                // 季节约束求交
                if (pv.Season.HasValue && sv.Season.HasValue && pv.Season.Value != sv.Season.Value)
                {
                    continue;
                }
                LookSeason? mergedSeason = pv.Season ?? sv.Season;

                // 室内外约束求交
                bool mergedIndoors = pv.Indoors && sv.Indoors;
                bool mergedOutdoors = pv.Outdoors && sv.Outdoors;
                if (!mergedIndoors && !mergedOutdoors)
                {
                    continue;
                }

                // GSQ 条件用逗号（星露谷 GSQ 原生逻辑与）连接并去重
                List<string> mergedClauses = MergeGsqClauses(pv.GsqClauses, sv.GsqClauses);
                string? mergedCondition = mergedClauses.Count > 0 ? string.Join(", ", mergedClauses) : null;

                // 计算合成海岛兜底层级（0: 均非合成兜底; 1: 单侧合成兜底; 2: 双侧合成兜底）
                int fallbackTier = (pv.IsSynthesizedIslandFallback ? 1 : 0) + (sv.IsSynthesizedIslandFallback ? 1 : 0);

                // 计算约束具体度得分（约束越多得分越高）
                int score = 0;
                if (pv.IsIslandAttire && fallbackTier < 2)
                {
                    score += 1;
                }
                if (mergedSeason.HasValue)
                {
                    score += 1;
                }
                if (mergedIndoors != mergedOutdoors)
                {
                    score += 1;
                }
                score += mergedClauses.Count;

                candidates.Add(new CombinedCandidate
                {
                    PortraitAsset = pv.AssetName,
                    SpriteAsset = sv.AssetName,
                    Season = mergedSeason,
                    Indoors = mergedIndoors,
                    Outdoors = mergedOutdoors,
                    IsIslandAttire = pv.IsIslandAttire,
                    Condition = mergedCondition,
                    SpecificityScore = score,
                    FallbackTier = fallbackTier,
                    PortraitIndex = pv.OriginalIndex,
                    SpriteIndex = sv.OriginalIndex
                });
            }
        }

        if (candidates.Count == 0)
        {
            return result;
        }

        // 5. 按约束从多到少排序；同分时非合成兜底优先，再保留管家在 variants 中排好的先后顺序
        List<CombinedCandidate> sorted = candidates
            .OrderByDescending(c => c.SpecificityScore)
            .ThenBy(c => c.FallbackTier)
            .ThenBy(c => c.PortraitIndex)
            .ThenBy(c => c.SpriteIndex)
            .ToList();

        // 6. 分配 Id 与严格递增的负 Precedence
        // NPC.ChooseAppearance 按 Precedence 升序（越小越优先）挑选；
        // 让每条生成项拥有唯一递增且全部小于原有最小 Precedence 的值，既压过其他包，又彻底避免同 Precedence 进入 Weight 随机池。
        int count = sorted.Count;
        int ceiling = Math.Min(0, minExistingPrecedence) - 1000;
        int startPrecedence = ceiling - count;

        for (int i = 0; i < count; i++)
        {
            CombinedCandidate item = sorted[i];
            result.Add(new GeneratedAppearanceEntry
            {
                Id = $"{GeneratedIdPrefix}{i}",
                Portrait = item.PortraitAsset,
                Sprite = item.SpriteAsset,
                Season = item.Season,
                Indoors = item.Indoors,
                Outdoors = item.Outdoors,
                IsIslandAttire = item.IsIslandAttire,
                Condition = item.Condition,
                Precedence = startPrecedence + i,
                Weight = 1,
                SpecificityScore = item.SpecificityScore
            });
        }

        return result;
    }

    /// <summary>
    /// 将生成的条目应用到目标 NPC 的 CharacterData.Appearance 最前面（先幂等移除旧的生成条目）。
    /// </summary>
    public static void ApplyToCharacterData(
        string npcKey,
        CharacterData characterData,
        NpcLookEntry? lookEntry,
        NpcChoice? choice,
        VirtualAssetRegistry registry,
        Func<string, bool>? fileExistsOverride = null,
        Action<string>? logWarn = null)
    {
        characterData.Appearance ??= new List<CharacterAppearanceData>();

        // 先幂等清理此前由本模组插入的条目
        characterData.Appearance.RemoveAll(a =>
            a?.Id != null && a.Id.StartsWith(GeneratedIdPrefix, StringComparison.Ordinal));

        int minExistingPrecedence = 0;
        foreach (CharacterAppearanceData existing in characterData.Appearance)
        {
            if (existing != null && existing.Precedence < minExistingPrecedence)
            {
                minExistingPrecedence = existing.Precedence;
            }
        }

        List<GeneratedAppearanceEntry> generated = BuildEntries(
            npcKey, lookEntry, choice, registry, minExistingPrecedence, fileExistsOverride, logWarn);

        if (generated.Count > 0)
        {
            characterData.Appearance.InsertRange(0, generated.Select(g => g.ToGameData()));
        }
    }

    /// <summary>
    /// 解析单个槽位（portrait 或 sprite）对应的候选方案。
    /// </summary>
    private static LookOption? ResolveSlotOption(
        string npcKey,
        string slotName,
        LookSlotData? slotData,
        string? chosenOptionId,
        VirtualAssetRegistry registry,
        Action<string>? logWarn,
        out bool fellBackToDefault)
    {
        fellBackToDefault = false;
        if (slotData == null)
        {
            if (!string.IsNullOrWhiteSpace(chosenOptionId))
            {
                fellBackToDefault = true;
                registry.LogOnce(
                    $"missing-slot:{npcKey}:{slotName}:{chosenOptionId}",
                    $"NPC '{npcKey}' 的 {slotName} 没有候选槽位数据，已从 '{chosenOptionId}' 回退至默认。",
                    logWarn);
            }
            return null;
        }

        if (!string.IsNullOrWhiteSpace(chosenOptionId))
        {
            LookOption? chosen = slotData.FindOption(chosenOptionId.Trim());
            if (chosen != null)
            {
                return chosen;
            }

            // 所选方案不存在时安全回退到 defaultOptionId
            fellBackToDefault = true;
            registry.LogOnce(
                $"missing-opt:{npcKey}:{slotName}:{chosenOptionId}",
                $"NPC '{npcKey}' 的 {slotName} 方案 '{chosenOptionId}' 在当前 looks.json 中不存在，已回退至默认方案。",
                logWarn);
        }

        return slotData.FindOption(slotData.DefaultOptionId);
    }

    /// <summary>
    /// 校验并将某个 Option 的变体列表归一化；同时保证姜岛度假（IsIslandAttire=true）时有本套自己的常服兜底，不会落到其他美化包。
    /// </summary>
    private static List<NormalizedVariant> NormalizeOptionVariants(
        string npcKey,
        string slotName,
        LookOption? option,
        VirtualAssetRegistry registry,
        Func<string, bool>? fileExistsOverride,
        Action<string>? logWarn,
        out bool allVariantsFailed)
    {
        allVariantsFailed = false;
        var list = new List<NormalizedVariant>();

        // 若该槽位无任何候选方案（例如只装了立绘包未装任何行走图包），生成透传空资产变体让游戏加载原版默认贴图
        if (option == null)
        {
            list.Add(CreatePassthroughVariant(isIslandAttire: false, index: 0));
            list.Add(CreatePassthroughVariant(isIslandAttire: true, index: 1));
            return list;
        }

        for (int i = 0; i < option.Variants.Count; i++)
        {
            LookVariant? v = option.Variants[i];
            if (v == null)
            {
                continue;
            }

            // 室内外同时为 false 的变体永远不可能命中，直接跳过
            if (!v.Indoors && !v.Outdoors)
            {
                continue;
            }

            // 解析季节
            LookSeason? parsedSeason = null;
            if (!string.IsNullOrWhiteSpace(v.Season))
            {
                if (!TryParseSeason(v.Season, out LookSeason s))
                {
                    registry.LogOnce(
                        $"bad-season:{npcKey}:{slotName}:{option.Id}:{v.Season}",
                        $"NPC '{npcKey}' 方案 '{option.Id}' 含有非法季节值 '{v.Season}'，已跳过该变体。",
                        logWarn);
                    continue;
                }
                parsedSeason = s;
            }

            // 解析 GSQ 条件（若含 FALSE 恒假子句则跳过）
            if (!TryNormalizeGsqClauses(v.Condition, out List<string> clauses))
            {
                continue;
            }

            // 解析贴图来源（file 或 asset）
            string? resolvedAsset = null;
            if (!string.IsNullOrWhiteSpace(v.Texture?.File))
            {
                string filePath = v.Texture.File.Trim();
                if (!registry.IsValidPngFile(filePath, fileExistsOverride))
                {
                    registry.LogOnce(
                        $"missing-file:{filePath}",
                        $"NPC '{npcKey}' 方案 '{option.Id}' 的贴图文件缺失或不可用，已跳过变体：{filePath}",
                        logWarn);
                    continue;
                }
                resolvedAsset = registry.RegisterFile(filePath);
            }
            else if (!string.IsNullOrWhiteSpace(v.Texture?.Asset))
            {
                resolvedAsset = v.Texture.Asset.Trim();
            }
            else
            {
                registry.LogOnce(
                    $"empty-tex:{npcKey}:{slotName}:{option.Id}:{i}",
                    $"NPC '{npcKey}' 方案 '{option.Id}' 第 {i} 个变体缺少 texture.file 与 texture.asset，已跳过。",
                    logWarn);
                continue;
            }

            list.Add(new NormalizedVariant
            {
                AssetName = resolvedAsset,
                Season = parsedSeason,
                Indoors = v.Indoors,
                Outdoors = v.Outdoors,
                IsIslandAttire = v.IsIslandAttire,
                GsqClauses = clauses,
                OriginalIndex = i,
                IsSynthesizedIslandFallback = false
            });
        }

        // 若该 Option 原本有变体但全部因文件缺失失败，标记失败并退化为透传变体以防崩溃
        if (list.Count == 0)
        {
            allVariantsFailed = true;
            list.Add(CreatePassthroughVariant(isIslandAttire: false, index: 0));
            list.Add(CreatePassthroughVariant(isIslandAttire: true, index: 1));
            return list;
        }

        // 检查是否已有无条件的海岛兜底变体；若没有，则用这一套自己的常服兜底变体补齐海岛兜底，
        // 避免 NPC 在姜岛度假（isWearingIslandAttire=true）时穿过我们的条目落到其他美化包上。
        bool hasUnconditionalIsland = list.Any(v =>
            v.IsIslandAttire &&
            !v.Season.HasValue &&
            v.Indoors &&
            v.Outdoors &&
            v.GsqClauses.Count == 0);

        if (!hasUnconditionalIsland)
        {
            NormalizedVariant? normalFallback = list.LastOrDefault(v =>
                !v.IsIslandAttire &&
                !v.Season.HasValue &&
                v.Indoors &&
                v.Outdoors &&
                v.GsqClauses.Count == 0)
                ?? list.LastOrDefault(v => !v.IsIslandAttire);

            if (normalFallback != null)
            {
                list.Add(new NormalizedVariant
                {
                    AssetName = normalFallback.AssetName,
                    Season = null,
                    Indoors = true,
                    Outdoors = true,
                    IsIslandAttire = true,
                    GsqClauses = Array.Empty<string>(),
                    OriginalIndex = option.Variants.Count + 1,
                    IsSynthesizedIslandFallback = true
                });
            }
        }

        return list;
    }

    private static NormalizedVariant CreatePassthroughVariant(bool isIslandAttire, int index)
    {
        return new NormalizedVariant
        {
            AssetName = null,
            Season = null,
            Indoors = true,
            Outdoors = true,
            IsIslandAttire = isIslandAttire,
            GsqClauses = Array.Empty<string>(),
            OriginalIndex = index,
            IsSynthesizedIslandFallback = isIslandAttire
        };
    }

    /// <summary>
    /// 解析季节名称（忽略大小写，仅接受 Spring/Summer/Fall/Winter）。
    /// </summary>
    public static bool TryParseSeason(string? rawSeason, out LookSeason season)
    {
        if (!string.IsNullOrWhiteSpace(rawSeason))
        {
            switch (rawSeason.Trim().ToLowerInvariant())
            {
                case "spring":
                    season = LookSeason.Spring;
                    return true;
                case "summer":
                    season = LookSeason.Summer;
                    return true;
                case "fall":
                    season = LookSeason.Fall;
                    return true;
                case "winter":
                    season = LookSeason.Winter;
                    return true;
            }
        }

        season = default;
        return false;
    }

    /// <summary>
    /// 按星露谷 GameStateQuery.SplitRaw 规则（引号感知的逗号分隔）拆分并归一化条件子句。
    /// 若存在恒假子句 FALSE 则返回 false。
    /// </summary>
    public static bool TryNormalizeGsqClauses(string? rawCondition, out List<string> clauses)
    {
        clauses = new List<string>();
        if (string.IsNullOrWhiteSpace(rawCondition))
        {
            return true;
        }

        foreach (string rawClause in SplitQuoteAwareByComma(rawCondition))
        {
            string trimmed = rawClause.Trim();
            if (trimmed.Length == 0 || string.Equals(trimmed, "TRUE", StringComparison.OrdinalIgnoreCase))
            {
                continue;
            }

            if (string.Equals(trimmed, "FALSE", StringComparison.OrdinalIgnoreCase))
            {
                clauses.Clear();
                return false;
            }

            if (!clauses.Contains(trimmed, StringComparer.Ordinal))
            {
                clauses.Add(trimmed);
            }
        }

        return true;
    }

    /// <summary>
    /// 合并两侧的 GSQ 条件子句列表（逻辑与，按顺序去重）。
    /// </summary>
    public static List<string> MergeGsqClauses(IReadOnlyList<string> first, IReadOnlyList<string> second)
    {
        var merged = new List<string>(first.Count + second.Count);
        foreach (string clause in first)
        {
            if (!merged.Contains(clause, StringComparer.Ordinal))
            {
                merged.Add(clause);
            }
        }
        foreach (string clause in second)
        {
            if (!merged.Contains(clause, StringComparer.Ordinal))
            {
                merged.Add(clause);
            }
        }
        return merged;
    }

    /// <summary>
    /// 引号感知的逗号分隔解析器（保持双引号内部逗号不被切开，与星露谷 ArgUtility.SplitQuoteAware 一致）。
    /// </summary>
    public static List<string> SplitQuoteAwareByComma(string input)
    {
        var parts = new List<string>();
        bool inQuotes = false;
        bool escaped = false;
        int segmentStart = 0;

        for (int i = 0; i < input.Length; i++)
        {
            char c = input[i];
            if (escaped)
            {
                escaped = false;
                continue;
            }

            if (c == '\\')
            {
                escaped = true;
                continue;
            }

            if (c == '"')
            {
                inQuotes = !inQuotes;
                continue;
            }

            if (c == ',' && !inQuotes)
            {
                string piece = input[segmentStart..i].Trim();
                if (piece.Length > 0)
                {
                    parts.Add(piece);
                }
                segmentStart = i + 1;
            }
        }

        if (segmentStart <= input.Length)
        {
            string tail = input[segmentStart..].Trim();
            if (tail.Length > 0)
            {
                parts.Add(tail);
            }
        }

        return parts;
    }
}
