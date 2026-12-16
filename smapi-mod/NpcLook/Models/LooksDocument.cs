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

    /// <summary>V1.5：Portraiture 高清立绘候选槽位。</summary>
    [JsonPropertyName("hd")]
    public HdLookSlotData? Hd { get; set; }

    /// <summary>判断该角色是否存在至少 1 个实际可用的 Portraiture 高清文件夹（不含固定项 vanilla）。</summary>
    [JsonIgnore]
    public bool HasHdOptions =>
        Hd?.Options != null &&
        Hd.Options.Any(o => o != null &&
                            !string.IsNullOrWhiteSpace(o.Id) &&
                            !string.Equals(o.SourceKind, "vanilla", StringComparison.OrdinalIgnoreCase) &&
                            !string.Equals(o.Id, "vanilla", StringComparison.OrdinalIgnoreCase));
}

/// <summary>
/// 单个 NPC 的 Portraiture 高清立绘候选槽位与扫描警告。
/// </summary>
public sealed class HdLookSlotData
{
    /// <summary>高清候选方案列表（有可用文件夹时第 1 项固定为 "vanilla"）。</summary>
    [JsonPropertyName("options")]
    public List<HdLookOption> Options { get; set; } = new();

    /// <summary>扫描时发现的不可读或异常文件警告。</summary>
    [JsonPropertyName("warnings")]
    public List<HdScanWarning> Warnings { get; set; } = new();

    /// <summary>按方案 ID 查找高清候选（"vanilla" 忽略大小写，文件夹名精确优先、忽略大小写回退）。</summary>
    public HdLookOption? FindOption(string? optionId)
    {
        if (string.IsNullOrWhiteSpace(optionId))
        {
            return null;
        }

        string trimmed = optionId.Trim();
        foreach (HdLookOption opt in Options)
        {
            if (opt != null && string.Equals(opt.Id, trimmed, StringComparison.Ordinal))
            {
                return opt;
            }
        }

        foreach (HdLookOption opt in Options)
        {
            if (opt != null && string.Equals(opt.Id, trimmed, StringComparison.OrdinalIgnoreCase))
            {
                return opt;
            }
        }

        return null;
    }
}

/// <summary>
/// 单个 Portraiture 高清立绘候选方案。
/// </summary>
public sealed class HdLookOption
{
    /// <summary>写入 choices.json hd 字段的方案标识（"vanilla" 或运行时文件夹名）。</summary>
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    /// <summary>传给 Portraiture TextureLoader.setPreset 的运行时文件夹名（不用高清固定为 "Vanilla"）。</summary>
    [JsonPropertyName("folder")]
    public string Folder { get; set; } = string.Empty;

    /// <summary>面向玩家展示的名称。</summary>
    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    /// <summary>来源类别：vanilla | direct_folder | content_pack | hdp_aggregate | hdp_sideload。</summary>
    [JsonPropertyName("sourceKind")]
    public string SourceKind { get; set; } = string.Empty;

    /// <summary>内容包或侧载包的组件 UniqueID。</summary>
    [JsonPropertyName("sourceUniqueId")]
    public string? SourceUniqueId { get; set; }

    /// <summary>关联的模组套件 suite_key。</summary>
    [JsonPropertyName("suiteKey")]
    public string? SuiteKey { get; set; }

    /// <summary>相对于 Mods/ 的目录路径。</summary>
    [JsonPropertyName("relPath")]
    public string? RelPath { get; set; }

    /// <summary>是否依赖 PortraiturePlus 扩展条件后缀。</summary>
    [JsonPropertyName("requiresPortraiturePlus")]
    public bool RequiresPortraiturePlus { get; set; }

    /// <summary>面向玩家的中文补充说明。</summary>
    [JsonPropertyName("notes")]
    public List<string> Notes { get; set; } = new();

    /// <summary>季节、地点或扩展条件变体明细。</summary>
    [JsonPropertyName("variants")]
    public List<HdLookVariant> Variants { get; set; } = new();

    /// <summary>代表缩略图来源信息。</summary>
    [JsonPropertyName("thumbnail")]
    public HdThumbnailSource? Thumbnail { get; set; }
}

/// <summary>
/// 高清立绘方案中的条件变体明细。
/// </summary>
public sealed class HdLookVariant
{
    /// <summary>季节（Spring/Summer/Fall/Winter），无则为 null。</summary>
    [JsonPropertyName("season")]
    public string? Season { get; set; }

    /// <summary>地点（如 Beach），无则为 null。</summary>
    [JsonPropertyName("location")]
    public string? Location { get; set; }

    /// <summary>PortraiturePlus 扩展条件后缀列表。</summary>
    [JsonPropertyName("extraTokens")]
    public List<string> ExtraTokens { get; set; } = new();

    /// <summary>是否包含 _anim_ 动态帧定义。</summary>
    [JsonPropertyName("isAnimated")]
    public bool IsAnimated { get; set; }

    /// <summary>是否依赖 PortraiturePlus 才能按条件命中。</summary>
    [JsonPropertyName("requiresPortraiturePlus")]
    public bool RequiresPortraiturePlus { get; set; }

    /// <summary>面向玩家的中文变体标签。</summary>
    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;
}

/// <summary>
/// 高清立绘缩略图元数据。
/// </summary>
public sealed class HdThumbnailSource
{
    /// <summary>来源类型：mod_asset | cache_png。</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    /// <summary>PNG 贴图文件绝对路径。</summary>
    [JsonPropertyName("file")]
    public string File { get; set; } = string.Empty;

    /// <summary>所属套件 suite_key。</summary>
    [JsonPropertyName("suiteKey")]
    public string? SuiteKey { get; set; }

    /// <summary>相对于 Mods/ 的安全资源路径。</summary>
    [JsonPropertyName("assetId")]
    public string? AssetId { get; set; }

    /// <summary>贴图总宽度。</summary>
    [JsonPropertyName("width")]
    public int Width { get; set; }

    /// <summary>贴图总高度。</summary>
    [JsonPropertyName("height")]
    public int Height { get; set; }

    /// <summary>Portraiture 单格裁剪边长 max(width / 2, 64)。</summary>
    [JsonPropertyName("tileSize")]
    public int TileSize { get; set; }
}

/// <summary>
/// 高清立绘扫描发现的不可读或异常文件告警。
/// </summary>
public sealed class HdScanWarning
{
    /// <summary>相对于 Mods/ 的文件路径。</summary>
    [JsonPropertyName("relPath")]
    public string RelPath { get; set; } = string.Empty;

    /// <summary>告警原因中文说明。</summary>
    [JsonPropertyName("reason")]
    public string Reason { get; set; } = string.Empty;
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
