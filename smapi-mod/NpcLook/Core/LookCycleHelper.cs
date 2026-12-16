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
    string HudMessage);

/// <summary>
/// 游戏内快捷键循环切换与 HUD 提示文案计算器（纯逻辑，支持整套切换与分开切换两种模式）。
/// </summary>
public static class LookCycleHelper
{
    /// <summary>
    /// 提取某个 NPC 的立绘与行走图 options 按 id 取并集后的候选套列表。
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
    /// 整套一起切换（LinkPortraitAndSprite = true）：
    /// 在「默认」与所有候选套（并集）之间循环；某套仅含单种类型时，缺失的那种类型保持默认（null）。
    /// </summary>
    public static LookCycleResult CycleLinkedSet(string npcKey, NpcLookEntry entry, NpcChoice? currentChoice)
    {
        string displayName = GetDisplayName(npcKey, entry);
        List<CandidateSet> sets = BuildCandidateSets(entry);
        if (sets.Count == 0)
        {
            return new LookCycleResult(
                Changed: false,
                PortraitOptionId: currentChoice?.Portrait,
                SpriteOptionId: currentChoice?.Sprite,
                HudMessage: $"{displayName}：暂无可切换的外观方案");
        }

        int totalSlots = sets.Count + 1; // 槽位 0 = 默认，1..N = 各候选套
        int currentSlot = ResolveCurrentLinkedSlot(sets, currentChoice);
        int nextSlot = (currentSlot + 1) % totalSlots;

        if (nextSlot == 0)
        {
            string hud = $"{displayName}：默认 1/{totalSlots}";
            if (entry.PortraitureManaged)
            {
                hud += " · 对话立绘由 Portraiture 接管";
            }
            return new LookCycleResult(
                Changed: true,
                PortraitOptionId: null,
                SpriteOptionId: null,
                HudMessage: hud);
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

        if (entry.PortraitureManaged && targetSet.HasPortrait)
        {
            hudText += " · 对话立绘由 Portraiture 接管";
        }

        return new LookCycleResult(
            Changed: true,
            PortraitOptionId: newPortrait,
            SpriteOptionId: newSprite,
            HudMessage: hudText);
    }

    /// <summary>
    /// 单种外观类型独立切换（LinkPortraitAndSprite = false）：
    /// 对话时切立绘，平时指着/面前 NPC 切行走图。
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

        if (options.Count == 0)
        {
            return new LookCycleResult(
                Changed: false,
                PortraitOptionId: currentChoice?.Portrait,
                SpriteOptionId: currentChoice?.Sprite,
                HudMessage: $"{displayName} · {kindLabel}：暂无可切换的方案");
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
        if (slotKind == LookSlotKind.Portrait && entry.PortraitureManaged)
        {
            hud += " · 对话立绘由 Portraiture 接管";
        }

        return new LookCycleResult(
            Changed: true,
            PortraitOptionId: finalPortrait,
            SpriteOptionId: finalSprite,
            HudMessage: hud);
    }

    private static int ResolveCurrentLinkedSlot(List<CandidateSet> sets, NpcChoice? choice)
    {
        if (choice == null || choice.IsAllDefault)
        {
            return 0;
        }

        string? p = string.IsNullOrWhiteSpace(choice.Portrait) ? null : choice.Portrait.Trim();
        string? s = string.IsNullOrWhiteSpace(choice.Sprite) ? null : choice.Sprite.Trim();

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

    private static string GetDisplayName(string npcKey, NpcLookEntry entry)
    {
        return string.IsNullOrWhiteSpace(entry.DisplayName) ? npcKey : entry.DisplayName;
    }
}
