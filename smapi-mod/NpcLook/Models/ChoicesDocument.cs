using System.Text.Json;
using System.Text.Json.Serialization;

namespace SdvModManager.NpcLook.Models;

/// <summary>
/// 对应 choices.json 顶层结构（模组管家与内置模组双向读写，所有存档共用）。
/// </summary>
public sealed class ChoicesDocument
{
    /// <summary>数据契约版本号，写回保持 1，读取兼容 1 或 2。</summary>
    [JsonPropertyName("version")]
    public int Version { get; set; } = 1;

    /// <summary>按 NPC 键名索引的玩家外观选择字典。</summary>
    [JsonPropertyName("npcs")]
    public Dictionary<string, NpcChoice> Npcs { get; set; } = new(StringComparer.Ordinal);

    /// <summary>保留未来版本可能新增的顶层未知扩展字段。</summary>
    [JsonExtensionData]
    public Dictionary<string, JsonElement>? ExtensionData { get; set; }

    /// <summary>创建深拷贝，避免并发或回退时污染已生效状态。</summary>
    public ChoicesDocument Clone()
    {
        var copy = new ChoicesDocument
        {
            Version = Version,
            Npcs = new Dictionary<string, NpcChoice>(Npcs.Count, StringComparer.Ordinal),
            ExtensionData = CloneExtensionData(ExtensionData)
        };

        foreach (KeyValuePair<string, NpcChoice> kvp in Npcs)
        {
            if (kvp.Value != null)
            {
                copy.Npcs[kvp.Key] = kvp.Value.Clone();
            }
        }

        return copy;
    }

    /// <summary>获取指定 NPC 的当前选择（不存在时返回 null）。</summary>
    public NpcChoice? GetChoiceOrNull(string npcKey)
    {
        if (string.IsNullOrWhiteSpace(npcKey))
        {
            return null;
        }

        if (Npcs.TryGetValue(npcKey, out NpcChoice? exact))
        {
            return exact;
        }

        foreach (KeyValuePair<string, NpcChoice> kvp in Npcs)
        {
            if (string.Equals(kvp.Key, npcKey, StringComparison.OrdinalIgnoreCase))
            {
                return kvp.Value;
            }
        }

        return null;
    }

    /// <summary>设置指定 NPC 的普通立绘与行走图选择，同时原样保留已有的高清立绘选择与扩展字段。</summary>
    public void SetChoice(string npcKey, string? portraitOptionId, string? spriteOptionId)
    {
        NpcChoice? existing = GetChoiceOrNull(npcKey);
        SetChoice(npcKey, portraitOptionId, spriteOptionId, existing?.Hd);
    }

    /// <summary>设置指定 NPC 的普通立绘、行走图与高清立绘选择（统一归一化空串为 null，三者全为 null 且无扩展字段时移除条目）。</summary>
    public void SetChoice(string npcKey, string? portraitOptionId, string? spriteOptionId, string? hdOptionId)
    {
        string? normalizedPortrait = NormalizeOptionId(portraitOptionId);
        string? normalizedSprite = NormalizeOptionId(spriteOptionId);
        string? normalizedHd = NormalizeHdOptionId(hdOptionId);

        NpcChoice? prev = GetChoiceOrNull(npcKey);
        Dictionary<string, JsonElement>? preservedExt = CloneExtensionData(prev?.ExtensionData);

        // 移除可能存在的大小写不一致旧键
        string? existingKey = null;
        foreach (string key in Npcs.Keys)
        {
            if (string.Equals(key, npcKey, StringComparison.OrdinalIgnoreCase) &&
                !string.Equals(key, npcKey, StringComparison.Ordinal))
            {
                existingKey = key;
                break;
            }
        }
        if (existingKey != null)
        {
            Npcs.Remove(existingKey);
        }

        var next = new NpcChoice
        {
            Portrait = normalizedPortrait,
            Sprite = normalizedSprite,
            Hd = normalizedHd,
            ExtensionData = preservedExt
        };

        if (next.IsAllDefault && (next.ExtensionData == null || next.ExtensionData.Count == 0))
        {
            Npcs.Remove(npcKey);
        }
        else
        {
            Npcs[npcKey] = next;
        }
    }

    internal static string? NormalizeOptionId(string? raw)
    {
        return string.IsNullOrWhiteSpace(raw) ? null : raw.Trim();
    }

    internal static string? NormalizeHdOptionId(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
        {
            return null;
        }

        string trimmed = raw.Trim();
        return string.Equals(trimmed, "vanilla", StringComparison.OrdinalIgnoreCase)
            ? "vanilla"
            : trimmed;
    }

    internal static Dictionary<string, JsonElement>? CloneExtensionData(Dictionary<string, JsonElement>? src)
    {
        if (src == null || src.Count == 0)
        {
            return null;
        }

        var copy = new Dictionary<string, JsonElement>(src.Count, StringComparer.Ordinal);
        foreach (KeyValuePair<string, JsonElement> kvp in src)
        {
            copy[kvp.Key] = kvp.Value.Clone();
        }
        return copy;
    }
}

/// <summary>
/// 单个 NPC 的普通立绘、行走图与 Portraiture 高清立绘选择。null 或空白代表“默认 / 跟随 Portraiture”。
/// </summary>
public sealed class NpcChoice
{
    /// <summary>选中的普通立绘方案 ID，null 表示使用默认。</summary>
    [JsonPropertyName("portrait")]
    public string? Portrait { get; set; }

    /// <summary>选中的行走图方案 ID，null 表示使用默认。</summary>
    [JsonPropertyName("sprite")]
    public string? Sprite { get; set; }

    /// <summary>
    /// V1.5：选中的 Portraiture 高清立绘方案：
    /// null = 未干预（跟随 Portraiture），"vanilla" = 不用高清（显示普通立绘），"&lt;folder&gt;" = 指定高清文件夹。
    /// </summary>
    [JsonPropertyName("hd")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Hd { get; set; }

    /// <summary>保留未知扩展字段以实现跨版本前向兼容。</summary>
    [JsonExtensionData]
    public Dictionary<string, JsonElement>? ExtensionData { get; set; }

    /// <summary>判断普通立绘、行走图与高清立绘三者是否全部处于默认状态。</summary>
    [JsonIgnore]
    public bool IsAllDefault =>
        string.IsNullOrWhiteSpace(Portrait) &&
        string.IsNullOrWhiteSpace(Sprite) &&
        string.IsNullOrWhiteSpace(Hd);

    /// <summary>创建单个条目深拷贝。</summary>
    public NpcChoice Clone()
    {
        return new NpcChoice
        {
            Portrait = Portrait,
            Sprite = Sprite,
            Hd = Hd,
            ExtensionData = ChoicesDocument.CloneExtensionData(ExtensionData)
        };
    }
}
