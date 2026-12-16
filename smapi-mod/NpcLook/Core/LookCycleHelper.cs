using SdvModManager.NpcLook.Models;

namespace SdvModManager.NpcLook.Core;

/// <summary>
/// 分开切换模式下的外观目标类型。
/// </summary>
public enum LookSlotKind
{
    /// <summary>对话立绘。</summary>
    Portrait,

    /// <summary>世界行走图。</summary>
    Sprite
}

/// <summary>
/// 按方案 ID 取并集后的整套候选外观描述（用于 LinkPortraitAndSprite=true 整套切换）。
/// </summary>
public sealed record CandidateSet(string Id, string Name, bool HasPortrait, bool HasSprite);

/// <summary>
/// 一次按键循环切换的计算结果。
/// </summary>
public sealed record LookCycleResult(
    bool Changed,
    string? PortraitOptionId,
    string? SpriteOptionId,
    string HudMessage,
    string? HdOptionId = null);

/// <summary>
/// 游戏内快捷键循环切换与 HUD 提示文案计算器（纯逻辑，支持整套切换与分开切换两种模式及 Portraiture 高清立绘）。
/// </summary>
public static class LookCycleHelper
{
    private enum LinkedStepKind
    {
        Default,
        NormalSet,
        ExplicitNoHd,
        StandaloneHd
    }

    private sealed record LinkedCycleStep(
        LinkedStepKind Kind,
        string? SetId,
        string? PortraitId,
        string? SpriteId,
        string? HdId,
        Func<int, int, string> FormatHud);

    /// <summary>
    /// 提取某个 NPC 的普通立绘与行走图 options 按 id 取并集后的候选套列表。
    /// </summary>
    public static List<CandidateSet> BuildCandidateSets(NpcLookEntry entry)
    {
        var result = new List<CandidateSet>();
        var indexById = new Dictionary<string, int>(StringComparer.Ordinal);

        if (entry.Portrait?.Options != null)
        {
            foreach (LookOption opt in entry.Portrait.Options)
            {
                if (opt == null || string.IsNullOrWhiteSpace(opt.Id))
                {
                    continue;
                }

                string id = opt.Id.Trim();
                string name = string.IsNullOrWhiteSpace(opt.Name) ? id : opt.Name;
                if (!indexById.ContainsKey(id))
                {
                    indexById[id] = result.Count;
                    result.Add(new CandidateSet(id, name, HasPortrait: true, HasSprite: false));
                }
            }
        }

        if (entry.Sprite?.Options != null)
        {
            foreach (LookOption opt in entry.Sprite.Options)
            {
                if (opt == null || string.IsNullOrWhiteSpace(opt.Id))
                {
                    continue;
                }

                string id = opt.Id.Trim();
                string name = string.IsNullOrWhiteSpace(opt.Name) ? id : opt.Name;
                if (indexById.TryGetValue(id, out int existingIdx))
                {
                    CandidateSet existing = result[existingIdx];
                    result[existingIdx] = existing with { HasSprite = true };
                }
                else
                {
                    indexById[id] = result.Count;
                    result.Add(new CandidateSet(id, name, HasPortrait: false, HasSprite: true));
                }
            }
        }

        return result;
    }

    /// <summary>
    /// 提取某个 NPC 当前实际可用的 Portraiture 高清文件夹列表（不含固定项 "vanilla"）。
    /// 若提供了运行时已加载的 runtimeFolders，则与之取交集以避免切换到未加载的无效文件夹。
    /// </summary>
    public static List<HdLookOption> FilterAvailableHdFolders(
        NpcLookEntry entry,
        IReadOnlyList<string>? runtimeFolders = null)
    {
        var list = new List<HdLookOption>();
        if (entry.Hd?.Options == null || entry.Hd.Options.Count == 0)
        {
            return list;
        }

        foreach (HdLookOption opt in entry.Hd.Options)
        {
            if (opt == null || string.IsNullOrWhiteSpace(opt.Id) || IsVanillaHdOption(opt))
            {
                continue;
            }

            string targetFolder = string.IsNullOrWhiteSpace(opt.Folder) ? opt.Id.Trim() : opt.Folder.Trim();
            if (runtimeFolders is { Count: > 0 } &&
                !runtimeFolders.Any(rf => string.Equals(rf, targetFolder, StringComparison.OrdinalIgnoreCase)))
            {
                continue;
            }

            list.Add(opt);
        }

        return list;
    }

    /// <summary>
    /// 整套一起切换（LinkPortraitAndSprite = true）：
    /// - 无高清选项时：保持 V1.4「默认 → 各候选套」循环；
    /// - 有高清选项时：按「默认（跟随 Portraiture） → 各普通套（有普通立绘时自动设不用高清以解除遮挡，同套件有唯一高清时自动合体）
    ///   [若无普通立绘套则补一个显式不用高清档] → 各独立高清立绘文件夹（保留当前行走图）」单环直观轮换。
    /// </summary>
    public static LookCycleResult CycleLinkedSet(
        string npcKey,
        NpcLookEntry entry,
        NpcChoice? currentChoice,
        IReadOnlyList<string>? runtimeFolders = null,
        bool portraitureAvailable = true)
    {
        string displayName = GetDisplayName(npcKey, entry);
        List<CandidateSet> sets = BuildCandidateSets(entry);
        List<HdLookOption> hdFolders = portraitureAvailable
            ? FilterAvailableHdFolders(entry, runtimeFolders)
            : new List<HdLookOption>();

        if (hdFolders.Count > 0)
        {
            return CycleLinkedSetWithHd(displayName, entry, sets, hdFolders, currentChoice);
        }

        if (sets.Count == 0)
        {
            return new LookCycleResult(
                Changed: false,
                PortraitOptionId: currentChoice?.Portrait,
                SpriteOptionId: currentChoice?.Sprite,
                HudMessage: $"{displayName}：暂无可切换的外观方案",
                HdOptionId: currentChoice?.Hd);
        }

        int totalSlots = sets.Count + 1; // 槽位 0 = 默认，1..N = 各候选套
        int currentSlot = ResolveCurrentLinkedSlot(sets, currentChoice);
        int nextSlot = (currentSlot + 1) % totalSlots;
        string? preservedHd = ChoicesDocument.NormalizeHdOptionId(currentChoice?.Hd);

        if (nextSlot == 0)
        {
            string hud = $"{displayName}：默认 1/{totalSlots}";
            if (entry.PortraitureManaged && !string.Equals(preservedHd, "vanilla", StringComparison.OrdinalIgnoreCase))
            {
                hud += " · 对话立绘由 Portraiture 接管";
            }
            return new LookCycleResult(
                Changed: true,
                PortraitOptionId: null,
                SpriteOptionId: null,
                HudMessage: hud,
                HdOptionId: preservedHd);
        }

        CandidateSet targetSet = sets[nextSlot - 1];
        string? newPortrait = targetSet.HasPortrait ? targetSet.Id : null;
        string? newSprite = targetSet.HasSprite ? targetSet.Id : null;

        string hudText;
        if (targetSet.HasPortrait && targetSet.HasSprite)
        {
            hudText = $"{displayName}：{targetSet.Name} {nextSlot + 1}/{totalSlots}";
        }
        else if (targetSet.HasPortrait)
        {
            hudText = $"{displayName}：{targetSet.Name}（只有立绘，行走图保持默认）{nextSlot + 1}/{totalSlots}";
        }
        else
        {
            hudText = $"{displayName}：{targetSet.Name}（只有行走图，立绘保持默认）{nextSlot + 1}/{totalSlots}";
        }

        if (entry.PortraitureManaged && targetSet.HasPortrait &&
            !string.Equals(preservedHd, "vanilla", StringComparison.OrdinalIgnoreCase))
        {
            hudText += " · 对话立绘由 Portraiture 接管";
        }

        return new LookCycleResult(
            Changed: true,
            PortraitOptionId: newPortrait,
            SpriteOptionId: newSprite,
            HudMessage: hudText,
            HdOptionId: preservedHd);
    }

    /// <summary>
    /// 分开切换模式（LinkPortraitAndSprite = false）在对话中按 F6：
    /// 在该 NPC 可用的 Portraiture 高清文件夹与「不用高清（显示所选普通立绘）」之间当帧轮换。
    /// </summary>
    public static LookCycleResult CycleDialogueHd(
        string npcKey,
        NpcLookEntry entry,
        NpcChoice? currentChoice,
        IReadOnlyList<string>? runtimeFolders = null,
        string? currentEffectiveFolder = null)
    {
        List<HdLookOption> hdFolders = FilterAvailableHdFolders(entry, runtimeFolders);
        if (hdFolders.Count == 0)
        {
            return CycleSingleSlot(npcKey, entry, currentChoice, LookSlotKind.Portrait);
        }

        string displayName = GetDisplayName(npcKey, entry);
        int folderCount = hdFolders.Count;
        int totalSlots = folderCount + 1; // 0..folderCount-1 = 各高清文件夹，folderCount = "vanilla"（不用高清）

        string? currentHd = ChoicesDocument.NormalizeHdOptionId(currentChoice?.Hd);
        int currentIndex = -1;

        if (string.Equals(currentHd, "vanilla", StringComparison.OrdinalIgnoreCase))
        {
            currentIndex = folderCount;
        }
        else if (currentHd != null)
        {
            currentIndex = hdFolders.FindIndex(o =>
                string.Equals(o.Id, currentHd, StringComparison.OrdinalIgnoreCase) ||
                string.Equals(o.Folder, currentHd, StringComparison.OrdinalIgnoreCase));
        }
        else if (!string.IsNullOrWhiteSpace(currentEffectiveFolder))
        {
            string eff = currentEffectiveFolder.Trim();
            if (string.Equals(eff, "Vanilla", StringComparison.OrdinalIgnoreCase))
            {
                currentIndex = folderCount;
            }
            else
            {
                currentIndex = hdFolders.FindIndex(o =>
                    string.Equals(o.Folder, eff, StringComparison.OrdinalIgnoreCase) ||
                    string.Equals(o.Id, eff, StringComparison.OrdinalIgnoreCase));
            }
        }

        int nextIndex = (currentIndex + 1) % totalSlots;
        string? preservedPortrait = ChoicesDocument.NormalizeOptionId(currentChoice?.Portrait);
        string? preservedSprite = ChoicesDocument.NormalizeOptionId(currentChoice?.Sprite);

        if (nextIndex < folderCount)
        {
            HdLookOption targetHd = hdFolders[nextIndex];
            string hdLabel = string.IsNullOrWhiteSpace(targetHd.Name) ? targetHd.Id : targetHd.Name;
            string hud = $"{displayName} · 高清立绘：{hdLabel}（{nextIndex + 1}/{totalSlots}）";
            return new LookCycleResult(
                Changed: true,
                PortraitOptionId: preservedPortrait,
                SpriteOptionId: preservedSprite,
                HudMessage: hud,
                HdOptionId: targetHd.Id);
        }

        string normalPortraitName = DescribeEffectiveNormalPortrait(entry, preservedPortrait);
        string noHdHud = $"{displayName} · 立绘：不用高清（显示：{normalPortraitName}）（{totalSlots}/{totalSlots}）";
        return new LookCycleResult(
            Changed: true,
            PortraitOptionId: preservedPortrait,
            SpriteOptionId: preservedSprite,
            HudMessage: noHdHud,
            HdOptionId: "vanilla");
    }

    /// <summary>
    /// 单种外观类型独立切换（LinkPortraitAndSprite = false）：
    /// 平时指着/面前 NPC 切行走图；无高清选项或反射降级时对话中切普通立绘。
    /// </summary>
    public static LookCycleResult CycleSingleSlot(
        string npcKey,
        NpcLookEntry entry,
        NpcChoice? currentChoice,
        LookSlotKind slotKind)
    {
        string displayName = GetDisplayName(npcKey, entry);
        string kindLabel = slotKind == LookSlotKind.Portrait ? "立绘" : "行走图";
        LookSlotData? slotData = slotKind == LookSlotKind.Portrait ? entry.Portrait : entry.Sprite;
        List<LookOption> options = slotData?.Options
            .Where(o => o != null && !string.IsNullOrWhiteSpace(o.Id))
            .ToList() ?? new List<LookOption>();

        string? preservedHd = ChoicesDocument.NormalizeHdOptionId(currentChoice?.Hd);

        if (options.Count == 0)
        {
            return new LookCycleResult(
                Changed: false,
                PortraitOptionId: currentChoice?.Portrait,
                SpriteOptionId: currentChoice?.Sprite,
                HudMessage: $"{displayName} · {kindLabel}：暂无可切换的方案",
                HdOptionId: preservedHd);
        }

        int totalSlots = options.Count + 1; // 槽位 0 = 默认，1..N = 各方案
        string? currentId = slotKind == LookSlotKind.Portrait ? currentChoice?.Portrait : currentChoice?.Sprite;

        int currentSlot = 0;
        if (!string.IsNullOrWhiteSpace(currentId))
        {
            int idx = options.FindIndex(o => string.Equals(o.Id, currentId.Trim(), StringComparison.Ordinal));
            if (idx >= 0)
            {
                currentSlot = idx + 1;
            }
        }

        int nextSlot = (currentSlot + 1) % totalSlots;
        string? nextId = nextSlot == 0 ? null : options[nextSlot - 1].Id;
        string nextName = nextSlot == 0
            ? "默认"
            : (string.IsNullOrWhiteSpace(options[nextSlot - 1].Name) ? options[nextSlot - 1].Id : options[nextSlot - 1].Name);

        string? finalPortrait = slotKind == LookSlotKind.Portrait ? nextId : currentChoice?.Portrait;
        string? finalSprite = slotKind == LookSlotKind.Sprite ? nextId : currentChoice?.Sprite;

        string hud = $"{displayName} · {kindLabel}：{nextName}（{nextSlot + 1}/{totalSlots}）";
        if (slotKind == LookSlotKind.Portrait &&
            entry.PortraitureManaged &&
            !string.Equals(preservedHd, "vanilla", StringComparison.OrdinalIgnoreCase))
        {
            hud += " · 对话立绘由 Portraiture 接管";
        }

        return new LookCycleResult(
            Changed: true,
            PortraitOptionId: finalPortrait,
            SpriteOptionId: finalSprite,
            HudMessage: hud,
            HdOptionId: preservedHd);
    }

    private static LookCycleResult CycleLinkedSetWithHd(
        string displayName,
        NpcLookEntry entry,
        List<CandidateSet> sets,
        List<HdLookOption> hdFolders,
        NpcChoice? currentChoice)
    {
        string? curPortrait = ChoicesDocument.NormalizeOptionId(currentChoice?.Portrait);
        string? curSprite = ChoicesDocument.NormalizeOptionId(currentChoice?.Sprite);
        string? curHd = ChoicesDocument.NormalizeHdOptionId(currentChoice?.Hd);

        var steps = new List<LinkedCycleStep>();
        var pairedHdIds = new HashSet<string>(StringComparer.Ordinal);
        bool hasAnyNoHdStep = false;

        // 档位 0：全部回归默认（高清跟随 Portraiture）
        steps.Add(new LinkedCycleStep(
            Kind: LinkedStepKind.Default,
            SetId: null,
            PortraitId: null,
            SpriteId: null,
            HdId: null,
            FormatHud: (pos, total) => $"{displayName}：默认（高清跟随 Portraiture）{pos}/{total}"));

        // 档位 1..M：遍历普通外观候选套
        foreach (CandidateSet set in sets)
        {
            List<HdLookOption> sameSuiteHds = hdFolders
                .Where(h => !string.IsNullOrWhiteSpace(h.SuiteKey) &&
                            string.Equals(h.SuiteKey, set.Id, StringComparison.Ordinal))
                .ToList();

            string? newP = set.HasPortrait ? set.Id : null;
            string? newS = set.HasSprite ? set.Id : null;

            if (sameSuiteHds.Count == 1)
            {
                HdLookOption pairedHd = sameSuiteHds[0];
                pairedHdIds.Add(pairedHd.Id);
                string hdName = string.IsNullOrWhiteSpace(pairedHd.Name) ? pairedHd.Id : pairedHd.Name;
                string detail = set.HasSprite
                    ? $"整套含高清立绘「{hdName}」+ 行走图"
                    : $"同套高清立绘「{hdName}」，行走图默认";

                steps.Add(new LinkedCycleStep(
                    Kind: LinkedStepKind.NormalSet,
                    SetId: set.Id,
                    PortraitId: newP,
                    SpriteId: newS,
                    HdId: pairedHd.Id,
                    FormatHud: (pos, total) => $"{displayName}：{set.Name}（{detail}）{pos}/{total}"));
            }
            else if (set.HasPortrait && set.HasSprite)
            {
                hasAnyNoHdStep = true;
                steps.Add(new LinkedCycleStep(
                    Kind: LinkedStepKind.NormalSet,
                    SetId: set.Id,
                    PortraitId: newP,
                    SpriteId: newS,
                    HdId: "vanilla",
                    FormatHud: (pos, total) => $"{displayName}：{set.Name}（普通立绘+行走图，不用高清）{pos}/{total}"));
            }
            else if (set.HasPortrait)
            {
                hasAnyNoHdStep = true;
                steps.Add(new LinkedCycleStep(
                    Kind: LinkedStepKind.NormalSet,
                    SetId: set.Id,
                    PortraitId: newP,
                    SpriteId: null,
                    HdId: "vanilla",
                    FormatHud: (pos, total) => $"{displayName}：{set.Name}（普通立绘·不用高清，行走图默认）{pos}/{total}"));
            }
            else
            {
                steps.Add(new LinkedCycleStep(
                    Kind: LinkedStepKind.NormalSet,
                    SetId: set.Id,
                    PortraitId: null,
                    SpriteId: newS,
                    HdId: null,
                    FormatHud: (pos, total) => $"{displayName}：{set.Name}（仅行走图，立绘跟随默认）{pos}/{total}"));
            }
        }

        // 若没有任何普通立绘套提供“不用高清”档位（例如该角色只有 Portraiture 高清图），补一个显式的不用高清档位
        if (!hasAnyNoHdStep)
        {
            string normalLabel = DescribeEffectiveNormalPortrait(entry, null);
            string spriteLabel = DescribeEffectiveSprite(entry, curSprite);
            steps.Add(new LinkedCycleStep(
                Kind: LinkedStepKind.ExplicitNoHd,
                SetId: null,
                PortraitId: null,
                SpriteId: curSprite,
                HdId: "vanilla",
                FormatHud: (pos, total) => $"{displayName}：不用高清（显示：{normalLabel}，行走图：{spriteLabel}）{pos}/{total}"));
        }

        // 独立高清立绘文件夹档位：保留当前已选行走图（与普通立绘底子），让玩家选好的小人衣服不丢失
        foreach (HdLookOption hdOpt in hdFolders)
        {
            if (pairedHdIds.Contains(hdOpt.Id))
            {
                continue;
            }

            string hdName = string.IsNullOrWhiteSpace(hdOpt.Name) ? hdOpt.Id : hdOpt.Name;
            string spriteLabel = DescribeEffectiveSprite(entry, curSprite);
            steps.Add(new LinkedCycleStep(
                Kind: LinkedStepKind.StandaloneHd,
                SetId: null,
                PortraitId: curPortrait,
                SpriteId: curSprite,
                HdId: hdOpt.Id,
                FormatHud: (pos, total) => $"{displayName}：高清立绘「{hdName}」（行走图：{spriteLabel}）{pos}/{total}"));
        }

        int currentIdx = ResolveCurrentLinkedHdStep(steps, curPortrait, curSprite, curHd);
        int nextIdx = (currentIdx + 1) % steps.Count;
        LinkedCycleStep nextStep = steps[nextIdx];

        return new LookCycleResult(
            Changed: true,
            PortraitOptionId: nextStep.PortraitId,
            SpriteOptionId: nextStep.SpriteId,
            HudMessage: nextStep.FormatHud(nextIdx + 1, steps.Count),
            HdOptionId: nextStep.HdId);
    }

    private static int ResolveCurrentLinkedHdStep(
        List<LinkedCycleStep> steps,
        string? curPortrait,
        string? curSprite,
        string? curHd)
    {
        if (curPortrait == null && curSprite == null && curHd == null)
        {
            return 0;
        }

        // 1. 当前显式选中了某个高清文件夹
        if (curHd != null && !string.Equals(curHd, "vanilla", StringComparison.OrdinalIgnoreCase))
        {
            // 先查是否命中同套件整套高清档位
            for (int i = 1; i < steps.Count; i++)
            {
                LinkedCycleStep s = steps[i];
                if (s.Kind == LinkedStepKind.NormalSet &&
                    string.Equals(s.HdId, curHd, StringComparison.OrdinalIgnoreCase) &&
                    string.Equals(s.PortraitId, curPortrait, StringComparison.Ordinal) &&
                    string.Equals(s.SpriteId, curSprite, StringComparison.Ordinal))
                {
                    return i;
                }
            }

            // 再查独立高清文件夹档位
            for (int i = 1; i < steps.Count; i++)
            {
                LinkedCycleStep s = steps[i];
                if (s.Kind == LinkedStepKind.StandaloneHd &&
                    string.Equals(s.HdId, curHd, StringComparison.OrdinalIgnoreCase))
                {
                    return i;
                }
            }

            // 回退匹配任意同 HdId 档位
            for (int i = 1; i < steps.Count; i++)
            {
                if (string.Equals(steps[i].HdId, curHd, StringComparison.OrdinalIgnoreCase))
                {
                    return i;
                }
            }
        }

        // 2. 当前选中了 "vanilla"（不用高清）
        if (string.Equals(curHd, "vanilla", StringComparison.OrdinalIgnoreCase))
        {
            for (int i = 1; i < steps.Count; i++)
            {
                LinkedCycleStep s = steps[i];
                if (string.Equals(s.HdId, "vanilla", StringComparison.OrdinalIgnoreCase) &&
                    string.Equals(s.PortraitId, curPortrait, StringComparison.Ordinal) &&
                    string.Equals(s.SpriteId, curSprite, StringComparison.Ordinal))
                {
                    return i;
                }
            }

            for (int i = 1; i < steps.Count; i++)
            {
                LinkedCycleStep s = steps[i];
                if (string.Equals(s.HdId, "vanilla", StringComparison.OrdinalIgnoreCase) &&
                    string.Equals(s.PortraitId, curPortrait, StringComparison.Ordinal))
                {
                    return i;
                }
            }

            for (int i = 1; i < steps.Count; i++)
            {
                if (steps[i].Kind == LinkedStepKind.ExplicitNoHd)
                {
                    return i;
                }
            }
        }

        // 3. 当前 curHd == null（例如仅行走图档，或从旧版 choices 升上来选了普通套）
        for (int i = 1; i < steps.Count; i++)
        {
            LinkedCycleStep s = steps[i];
            if (s.Kind == LinkedStepKind.NormalSet &&
                string.Equals(s.PortraitId, curPortrait, StringComparison.Ordinal) &&
                string.Equals(s.SpriteId, curSprite, StringComparison.Ordinal))
            {
                return i;
            }
        }

        for (int i = 1; i < steps.Count; i++)
        {
            LinkedCycleStep s = steps[i];
            if (s.Kind == LinkedStepKind.NormalSet && s.SetId != null &&
                (string.Equals(curPortrait, s.SetId, StringComparison.Ordinal) ||
                 string.Equals(curSprite, s.SetId, StringComparison.Ordinal)))
            {
                return i;
            }
        }

        return 0;
    }

    private static int ResolveCurrentLinkedSlot(List<CandidateSet> sets, NpcChoice? choice)
    {
        string? p = ChoicesDocument.NormalizeOptionId(choice?.Portrait);
        string? s = ChoicesDocument.NormalizeOptionId(choice?.Sprite);
        if (p == null && s == null)
        {
            return 0;
        }

        // 优先查找立绘与行走图状态完全吻合的候选套
        for (int i = 0; i < sets.Count; i++)
        {
            CandidateSet set = sets[i];
            string? expectedP = set.HasPortrait ? set.Id : null;
            string? expectedS = set.HasSprite ? set.Id : null;
            if (string.Equals(p, expectedP, StringComparison.Ordinal) &&
                string.Equals(s, expectedS, StringComparison.Ordinal))
            {
                return i + 1;
            }
        }

        // 若此前处于分开选择了两套不同方案的状态，则按立绘或行走图匹配最近的一套继续往后切
        for (int i = 0; i < sets.Count; i++)
        {
            CandidateSet set = sets[i];
            if ((p != null && string.Equals(p, set.Id, StringComparison.Ordinal)) ||
                (s != null && string.Equals(s, set.Id, StringComparison.Ordinal)))
            {
                return i + 1;
            }
        }

        return 0;
    }

    private static bool IsVanillaHdOption(HdLookOption opt)
    {
        return string.Equals(opt.SourceKind, "vanilla", StringComparison.OrdinalIgnoreCase) ||
               string.Equals(opt.Id, "vanilla", StringComparison.OrdinalIgnoreCase);
    }

    private static string DescribeEffectiveNormalPortrait(NpcLookEntry entry, string? selectedPortraitId)
    {
        if (!string.IsNullOrWhiteSpace(selectedPortraitId))
        {
            LookOption? selectedOpt = entry.Portrait?.FindOption(selectedPortraitId);
            if (selectedOpt != null && !string.IsNullOrWhiteSpace(selectedOpt.Name))
            {
                return selectedOpt.Name;
            }
            return selectedPortraitId;
        }

        if (!string.IsNullOrWhiteSpace(entry.Portrait?.DefaultOptionId))
        {
            LookOption? defaultOpt = entry.Portrait.FindOption(entry.Portrait.DefaultOptionId);
            if (defaultOpt != null && !string.IsNullOrWhiteSpace(defaultOpt.Name))
            {
                return defaultOpt.Name;
            }
        }

        return "默认普通立绘";
    }

    private static string DescribeEffectiveSprite(NpcLookEntry entry, string? selectedSpriteId)
    {
        if (!string.IsNullOrWhiteSpace(selectedSpriteId))
        {
            LookOption? selectedOpt = entry.Sprite?.FindOption(selectedSpriteId);
            if (selectedOpt != null && !string.IsNullOrWhiteSpace(selectedOpt.Name))
            {
                return selectedOpt.Name;
            }
            return selectedSpriteId;
        }

        return "默认";
    }

    private static string GetDisplayName(string npcKey, NpcLookEntry entry)
    {
        return string.IsNullOrWhiteSpace(entry.DisplayName) ? npcKey : entry.DisplayName;
    }
}
