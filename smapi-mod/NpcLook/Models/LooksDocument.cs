using System.Text.Json.Serialization;

namespace SdvModManager.NpcLook.Models;

/// <summary>
/// 对应 looks.json 顶层结构（仅由模组管家写入，模组只读）。
/// </summary>
public sealed class LooksDocument
{
    /// <summary>数据契约版本号，当前固定为 1。</summary>
    [JsonPropertyName("version")]
    public int Version { get; set; } = 1;

    /// <summary>生成时间戳（ISO-8601 字符串）。</summary>
    [JsonPropertyName("generatedAt")]
    public string? GeneratedAt { get; set; }

    /// <summary>按 Data/Characters 键名索引的 NPC 候选外观字典。</summary>
    [JsonPropertyName("npcs")]
    public Dictionary<string, NpcLookEntry> Npcs { get; set; } = new(StringComparer.Ordinal);

    /// <summary>
    /// 查找指定 NPC 的外观定义（优先精确匹配，其次忽略大小写回退）。
    /// </summary>
    public bool TryResolveNpc(string rawName, out string canonicalKey, out NpcLookEntry entry)
    {
        if (!string.IsNullOrWhiteSpace(rawName))
        {
            string trimmed = rawName.Trim();
            if (Npcs.TryGetValue(trimmed, out NpcLookEntry? exact) && exact != null)
            {
                canonicalKey = trimmed;
                entry = exact;
                return true;
            }

            foreach (KeyValuePair<string, NpcLookEntry> kvp in Npcs)
            {
                if (string.Equals(kvp.Key, trimmed, StringComparison.OrdinalIgnoreCase) && kvp.Value != null)
                {
                    canonicalKey = kvp.Key;
                    entry = kvp.Value;
                    return true;
                }
            }
        }

        canonicalKey = string.Empty;
        entry = null!;
        return false;
    }
}

/// <summary>
/// 单个 NPC 在 looks.json 中的候选外观配置。
/// </summary>
public sealed class NpcLookEntry
{
    /// <summary>NPC 的本地化显示名称（如“阿比盖尔”）。</summary>
    [JsonPropertyName("displayName")]
    public string? DisplayName { get; set; }

    /// <summary>对话时是否由 Portraiture 模组接管立绘绘制。</summary>
    [JsonPropertyName("portraitureManaged")]
    public bool PortraitureManaged { get; set; }

    /// <summary>立绘候选槽位。</summary>
    [JsonPropertyName("portrait")]
    public LookSlotData? Portrait { get; set; }

    /// <summary>行走图候选槽位。</summary>
    [JsonPropertyName("sprite")]
    public LookSlotData? Sprite { get; set; }
}

/// <summary>
/// 单种外观类型（立绘或行走图）的默认方案与候选方案列表。
/// </summary>
public sealed class LookSlotData
{
    /// <summary>管家推断的当前默认实际生效方案 ID。</summary>
    [JsonPropertyName("defaultOptionId")]
    public string? DefaultOptionId { get; set; }

    /// <summary>候选方案列表。</summary>
    [JsonPropertyName("options")]
    public List<LookOption> Options { get; set; } = new();

    /// <summary>按方案 ID 查找候选方案。</summary>
    public LookOption? FindOption(string? optionId)
    {
        if (string.IsNullOrWhiteSpace(optionId))
        {
            return null;
        }

        foreach (LookOption option in Options)
        {
            if (option != null && string.Equals(option.Id, optionId, StringComparison.Ordinal))
            {
                return option;
            }
        }

        return null;
    }
}

/// <summary>
/// 一套具体的美化候选方案（例如某一个美化包或原版）。
/// </summary>
public sealed class LookOption
{
    /// <summary>稳定方案 ID（如 nexus:1839 或 vanilla）。</summary>
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    /// <summary>面向玩家展示的方案名称。</summary>
    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    /// <summary>是否有局部叠加等不支持的变体在转换时被丢弃。</summary>
    [JsonPropertyName("partial")]
    public bool Partial { get; set; }

    /// <summary>面向玩家的中文补充说明。</summary>
    [JsonPropertyName("notes")]
    public List<string> Notes { get; set; } = new();

    /// <summary>从具体到一般排好序的外观变体列表（最后一项应为常服无条件兜底项）。</summary>
    [JsonPropertyName("variants")]
    public List<LookVariant> Variants { get; set; } = new();
}

/// <summary>
/// 单个季节/室内外/海岛/条件下的贴图变体。
/// </summary>
public sealed class LookVariant
{
    /// <summary>贴图来源（外部 PNG 文件绝对路径或游戏内已有资产名）。</summary>
    [JsonPropertyName("texture")]
    public VariantTexture? Texture { get; set; }

    /// <summary>限定季节（Spring/Summer/Fall/Winter），null 表示不限季节。</summary>
    [JsonPropertyName("season")]
    public string? Season { get; set; }

    /// <summary>室内是否生效，默认 true。</summary>
    [JsonPropertyName("indoors")]
    public bool Indoors { get; set; } = true;

    /// <summary>室外是否生效，默认 true。</summary>
    [JsonPropertyName("outdoors")]
    public bool Outdoors { get; set; } = true;

    /// <summary>是否为姜岛海滩度假泳装，默认 false。</summary>
    [JsonPropertyName("isIslandAttire")]
    public bool IsIslandAttire { get; set; }

    /// <summary>可选的游戏状态查询（GSQ）条件字符串。</summary>
    [JsonPropertyName("condition")]
    public string? Condition { get; set; }

    /// <summary>可选的变体中文标签（如“冬装”）。</summary>
    [JsonPropertyName("label")]
    public string? Label { get; set; }
}

/// <summary>
/// 变体贴图引用定义：file 与 asset 二选一。
/// </summary>
public sealed class VariantTexture
{
    /// <summary>外部 PNG 贴图的绝对路径。</summary>
    [JsonPropertyName("file")]
    public string? File { get; set; }

    /// <summary>游戏内容管线中已有的无冲突资产名。</summary>
    [JsonPropertyName("asset")]
    public string? Asset { get; set; }
}
