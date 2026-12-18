using System.Text.Json;
using System.Text.Json.Serialization;

namespace SdvModManager.NpcLook.Models;

/// <summary>
/// 对应管家生成的 <c>Mods/SdvModManager.NpcLook/save-guard.json</c> 顶层数据结构。
/// </summary>
public sealed class SaveGuardDocument
{
    /// <summary>契约版本号（默认 0 表示缺省/不支持，当前仅支持 1 或 2）。</summary>
    [JsonPropertyName("version")]
    public int Version { get; set; } = 0;

    /// <summary>文件生成时间（ISO-8601 UTC 字符串）。</summary>
    [JsonPropertyName("generatedAt")]
    public string? GeneratedAt { get; set; }

    /// <summary>当前管家是否正处于闪退二分排查期（排查期不弹常规读档拦截框）。</summary>
    [JsonPropertyName("bisectActive")]
    public bool BisectActive { get; set; }

    /// <summary>管家当前处于激活态的玩法方案 ID；未选择方案时为 null。</summary>
    [JsonPropertyName("activeProfileId")]
    public string? ActiveProfileId { get; set; }

    /// <summary>管家当前处于激活态的玩法方案名称；未选择方案时为 null。</summary>
    [JsonPropertyName("activeProfileName")]
    public string? ActiveProfileName { get; set; }

    /// <summary>按存档文件夹名（如 <c>太阳_413137557</c>）索引的各存档期望记录。</summary>
    [JsonPropertyName("saves")]
    public Dictionary<string, SaveGuardSaveExpectation> Saves { get; set; } = new(StringComparer.Ordinal);

    /// <summary>保留未知扩展字段以便向后兼容更高版本契约。</summary>
    [JsonExtensionData]
    public Dictionary<string, JsonElement>? ExtensionData { get; set; }

    /// <summary>
    /// 按存档文件夹名查找期望条目（优先精确匹配，回退忽略大小写匹配）。
    /// </summary>
    public bool TryResolveSave(string? saveFolderName, out SaveGuardSaveExpectation expectation)
    {
        expectation = null!;
        if (string.IsNullOrWhiteSpace(saveFolderName) || Saves == null || Saves.Count == 0)
        {
            return false;
        }

        string trimmed = saveFolderName.Trim();
        if (Saves.TryGetValue(trimmed, out SaveGuardSaveExpectation? exact) && exact != null)
        {
            expectation = exact;
            return true;
        }

        foreach (KeyValuePair<string, SaveGuardSaveExpectation> kvp in Saves)
        {
            if (kvp.Value != null && string.Equals(kvp.Key.Trim(), trimmed, StringComparison.OrdinalIgnoreCase))
            {
                expectation = kvp.Value;
                return true;
            }
        }

        return false;
    }
}

/// <summary>
/// <c>save-guard.json</c> 中单个存档的方案绑定与所用模组期望记录。
/// </summary>
public sealed class SaveGuardSaveExpectation
{
    /// <summary>存档文件夹名（如 <c>太阳_413137557</c>）。</summary>
    [JsonPropertyName("saveFolder")]
    public string SaveFolder { get; set; } = string.Empty;

    /// <summary>农场名称（如 <c>太阳</c>）。</summary>
    [JsonPropertyName("farmName")]
    public string FarmName { get; set; } = string.Empty;

    /// <summary>农夫角色名称。</summary>
    [JsonPropertyName("farmerName")]
    public string FarmerName { get; set; } = string.Empty;

    /// <summary>该存档绑定的玩法方案 ID 列表（未绑定任何方案时为空列表）。</summary>
    [JsonPropertyName("boundProfileIds")]
    public List<string> BoundProfileIds { get; set; } = new();

    /// <summary>该存档绑定的玩法方案显示名列表。</summary>
    [JsonPropertyName("boundProfileNames")]
    public List<string> BoundProfileNames { get; set; } = new();

    /// <summary>上次扫描该存档主文件时的修改时间戳。</summary>
    [JsonPropertyName("scannedSaveMtime")]
    public string? ScannedSaveMtime { get; set; }

    /// <summary>该存档实际用到的「会往存档里加东西」的模组列表。</summary>
    [JsonPropertyName("usedMods")]
    public List<SaveGuardModExpectation> UsedMods { get; set; } = new();

    /// <summary>保留未知扩展字段。</summary>
    [JsonExtensionData]
    public Dictionary<string, JsonElement>? ExtensionData { get; set; }
}

/// <summary>
/// 单个「会往存档里加东西」的模组期望条目。
/// </summary>
public sealed class SaveGuardModExpectation
{
    /// <summary>管家侧套件标识（如 <c>nexus:3753</c> 或 <c>uninstalled:Author.Mod</c>）。</summary>
    [JsonPropertyName("suiteKey")]
    public string SuiteKey { get; set; } = string.Empty;

    /// <summary>面向玩家的模组中文名或显示名。</summary>
    [JsonPropertyName("displayName")]
    public string DisplayName { get; set; } = string.Empty;

    /// <summary>
    /// 读档时必须在 <c>Helper.ModRegistry.IsLoaded</c> 中全部加载的组件 UniqueID 列表。
    /// 字段缺失或为 null 时按「拿不准放行」跳过该条；显式为空列表 <c>[]</c> 时代表该模组已从本地 <c>Mods/</c> 卸载。
    /// </summary>
    [JsonPropertyName("requiredUniqueIds")]
    public List<string>? RequiredUniqueIds { get; set; }

    /// <summary>新增内容类别列表（如 <c>npcs</c>、<c>items</c>、<c>locations</c>、<c>buildings</c>）。</summary>
    [JsonPropertyName("categories")]
    public List<string> Categories { get; set; } = new();

    /// <summary>该模组往存档里加了什么的中文短句。</summary>
    [JsonPropertyName("summaryZh")]
    public string SummaryZh { get; set; } = string.Empty;

    /// <summary>缺少该模组时继续进档并睡觉存档的大白话后果说明。</summary>
    [JsonPropertyName("consequenceZh")]
    public string ConsequenceZh { get; set; } = string.Empty;

    /// <summary>在此存档文件中实际扫描命中的证据短句（可选）。</summary>
    [JsonPropertyName("saveEvidenceZh")]
    public string? SaveEvidenceZh { get; set; }

    /// <summary>识别来源：<c>save_scan</c> | <c>manager_history</c> | <c>both</c>。</summary>
    [JsonPropertyName("source")]
    public string Source { get; set; } = "save_scan";

    /// <summary>保留未知扩展字段。</summary>
    [JsonExtensionData]
    public Dictionary<string, JsonElement>? ExtensionData { get; set; }
}
