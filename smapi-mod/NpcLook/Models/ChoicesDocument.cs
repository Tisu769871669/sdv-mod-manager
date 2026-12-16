using System.Text.Json.Serialization;

namespace SdvModManager.NpcLook.Models;

/// <summary>
/// 对应 choices.json 顶层结构（模组管家与内置模组双向读写，所有存档共用）。
/// </summary>
public sealed class ChoicesDocument
{
    /// <summary>数据契约版本号，当前固定为 1。</summary>
    [JsonPropertyName("version")]
    public int Version { get; set; } = 1;

    /// <summary>按 NPC 键名索引的玩家外观选择字典。</summary>
    [JsonPropertyName("npcs")]
    public Dictionary<string, NpcChoice> Npcs { get; set; } = new(StringComparer.Ordinal);

    /// <summary>创建深拷贝，避免并发或回退时污染已生效状态。</summary>
    public ChoicesDocument Clone()
    {
        var copy = new ChoicesDocument
        {
            Version = Version,
            Npcs = new Dictionary<string, NpcChoice>(Npcs.Count, StringComparer.Ordinal)
        };

        foreach (KeyValuePair<string, NpcChoice> kvp in Npcs)
        {
            if (kvp.Value != null)
            {
                copy.Npcs[kvp.Key] = new NpcChoice
                {
                    Portrait = kvp.Value.Portrait,
                    Sprite = kvp.Value.Sprite
                };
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

    /// <summary>设置指定 NPC 的选择（统一归一化空串为 null）。</summary>
    public void SetChoice(string npcKey, string? portraitOptionId, string? spriteOptionId)
    {
        string? normalizedPortrait = string.IsNullOrWhiteSpace(portraitOptionId) ? null : portraitOptionId.Trim();
        string? normalizedSprite = string.IsNullOrWhiteSpace(spriteOptionId) ? null : spriteOptionId.Trim();

        // 移除可能存在的大小写不一致旧键
        string? existingKey = null;
        foreach (string key in Npcs.Keys)
        {
            if (string.Equals(key, npcKey, StringComparison.OrdinalIgnoreCase) && !string.Equals(key, npcKey, StringComparison.Ordinal))
            {
                existingKey = key;
                break;
            }
        }
        if (existingKey != null)
        {
            Npcs.Remove(existingKey);
        }

        Npcs[npcKey] = new NpcChoice
        {
            Portrait = normalizedPortrait,
            Sprite = normalizedSprite
        };
    }
}

/// <summary>
/// 单个 NPC 的立绘与行走图选择。null 或空白代表“默认”。
/// </summary>
public sealed class NpcChoice
{
    /// <summary>选中的立绘方案 ID，null 表示使用默认。</summary>
    [JsonPropertyName("portrait")]
    public string? Portrait { get; set; }

    /// <summary>选中的行走图方案 ID，null 表示使用默认。</summary>
    [JsonPropertyName("sprite")]
    public string? Sprite { get; set; }

    /// <summary>判断立绘和行走图是否均为默认。</summary>
    [JsonIgnore]
    public bool IsAllDefault => string.IsNullOrWhiteSpace(Portrait) && string.IsNullOrWhiteSpace(Sprite);
}
