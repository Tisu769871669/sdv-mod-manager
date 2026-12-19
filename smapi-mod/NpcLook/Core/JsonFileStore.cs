using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using SdvModManager.NpcLook.Models;

namespace SdvModManager.NpcLook.Core;

/// <summary>
/// 负责 looks.json 与 choices.json 的容错读取、原子写盘以及文件修改时间轮询检测。
/// 遵循数据契约：遇到损坏或半写状态时保留上一次成功读到的内容，绝不抛出未捕获异常。
/// </summary>
public sealed class JsonFileStore
{
    /// <summary>单个文件的文件系统时间戳快照。</summary>
    private readonly record struct FileStamp(bool Exists, DateTime LastWriteTimeUtc, long Length);

    private static readonly JsonSerializerOptions ReadOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true
    };

    private static readonly JsonSerializerOptions WriteOptions = new()
    {
        WriteIndented = true,
        Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping
    };

    private readonly string _looksPath;
    private readonly string _choicesPath;
    private readonly object _syncRoot = new();

    private LooksDocument _currentLooks = new();
    private ChoicesDocument _currentChoices = new();

    private FileStamp _lastLooksStamp;
    private FileStamp _lastChoicesStamp;

    private string? _lastLooksErrorSummary;
    private string? _lastChoicesErrorSummary;
    private string? _loadedChoicesJson;

    /// <summary>
    /// 初始化文件存储管理器。
    /// </summary>
    /// <param name="directoryPath">模组所在目录（包含 looks.json 和 choices.json）。</param>
    public JsonFileStore(string directoryPath)
    {
        if (string.IsNullOrWhiteSpace(directoryPath))
        {
            throw new ArgumentException("目录路径不能为空。", nameof(directoryPath));
        }

        _looksPath = Path.Combine(directoryPath, "looks.json");
        _choicesPath = Path.Combine(directoryPath, "choices.json");
    }

    /// <summary>looks.json 完整路径。</summary>
    public string LooksFilePath => _looksPath;

    /// <summary>choices.json 完整路径。</summary>
    public string ChoicesFilePath => _choicesPath;

    /// <summary>当前生效的候选方案快照。</summary>
    public LooksDocument CurrentLooks
    {
        get
        {
            lock (_syncRoot)
            {
                return _currentLooks;
            }
        }
    }

    /// <summary>当前生效的玩家选择快照（返回拷贝以防外部意外直接修改）。</summary>
    public ChoicesDocument GetChoicesSnapshot()
    {
        lock (_syncRoot)
        {
            return _currentChoices.Clone();
        }
    }

    /// <summary>
    /// 首次加载或强制重新读取 looks.json 与 choices.json。
    /// </summary>
    public void LoadInitial(Action<string>? logInfo = null, Action<string>? logWarn = null)
    {
        lock (_syncRoot)
        {
            TryReloadLooksLocked(isInitial: true, logInfo, logWarn);
            TryReloadChoicesLocked(isInitial: true, logInfo, logWarn);
        }
    }

    /// <summary>
    /// 检查 looks.json 或 choices.json 的修改时间是否发生变化；若有变化则尝试安全重载。
    /// </summary>
    /// <returns>若任一文件成功重载且内容已更新，返回 true。</returns>
    public bool PollAndReloadIfChanged(
        out HashSet<string> affectedNpcs,
        Action<string>? logInfo = null,
        Action<string>? logWarn = null)
    {
        affectedNpcs = new HashSet<string>(StringComparer.Ordinal);

        lock (_syncRoot)
        {
            bool looksChanged = false;
            bool choicesChanged = false;

            LooksDocument previousLooks = _currentLooks;
            FileStamp currentLooksStamp = ReadStamp(_looksPath);
            if (currentLooksStamp != _lastLooksStamp)
            {
                looksChanged = TryReloadLooksLocked(isInitial: false, logInfo, logWarn);
            }

            ChoicesDocument oldChoices = _currentChoices;
            FileStamp currentChoicesStamp = ReadStamp(_choicesPath);
            if (currentChoicesStamp != _lastChoicesStamp)
            {
                choicesChanged = TryReloadChoicesLocked(isInitial: false, logInfo, logWarn);
            }

            if (!looksChanged && !choicesChanged)
            {
                return false;
            }

            // 汇总受影响的 NPC 列表，供调用方触发最小化或精准的 ChooseAppearance 刷新
            if (looksChanged)
            {
                // 已从候选表移除的 NPC 也要清除旧贴图。
                affectedNpcs.UnionWith(previousLooks.Npcs.Keys);
                foreach (string npc in _currentLooks.Npcs.Keys)
                {
                    affectedNpcs.Add(npc);
                }
                foreach (string npc in _currentChoices.Npcs.Keys)
                {
                    affectedNpcs.Add(npc);
                }
            }

            if (choicesChanged)
            {
                CollectChoiceDiffNpcs(oldChoices, _currentChoices, affectedNpcs);
            }

            return true;
        }
    }

    /// <summary>
    /// 更新单个 NPC 的普通立绘与行走图选择（保留已有高清立绘选择）并原子写回 choices.json。
    /// </summary>
    public bool UpdateNpcChoiceAndSave(
        string npcKey,
        string? portraitOptionId,
        string? spriteOptionId,
        Action<string>? logError = null)
    {
        lock (_syncRoot)
        {
            NpcChoice? existing = _currentChoices.GetChoiceOrNull(npcKey);
            return UpdateNpcChoiceAndSaveLocked(npcKey, portraitOptionId, spriteOptionId, existing?.Hd, logError);
        }
    }

    /// <summary>
    /// 更新单个 NPC 的普通立绘、行走图与高清立绘选择并原子写回 choices.json。
    /// 先写入同目录临时文件并刷盘，再通过 File.Move(overwrite: true) 原子替换目标文件。
    /// </summary>
    public bool UpdateNpcChoiceAndSave(
        string npcKey,
        string? portraitOptionId,
        string? spriteOptionId,
        string? hdOptionId,
        Action<string>? logError = null)
    {
        lock (_syncRoot)
        {
            return UpdateNpcChoiceAndSaveLocked(npcKey, portraitOptionId, spriteOptionId, hdOptionId, logError);
        }
    }

    private bool UpdateNpcChoiceAndSaveLocked(
        string npcKey,
        string? portraitOptionId,
        string? spriteOptionId,
        string? hdOptionId,
        Action<string>? logError)
    {
        ChoicesDocument updated = _currentChoices.Clone();
        updated.Version = 1;
        updated.SetChoice(npcKey, portraitOptionId, spriteOptionId, hdOptionId);
        return SaveChoicesAtomicallyLocked(updated, logError);
    }

    /// <summary>
    /// 直接保存整个 ChoicesDocument（原子写盘），供测试或批量更新调用。
    /// </summary>
    public bool SaveChoices(ChoicesDocument document, Action<string>? logError = null)
    {
        if (document == null)
        {
            throw new ArgumentNullException(nameof(document));
        }

        lock (_syncRoot)
        {
            ChoicesDocument updated = document.Clone();
            updated.Version = 1;
            return SaveChoicesAtomicallyLocked(updated, logError);
        }
    }

    private bool TryReloadLooksLocked(bool isInitial, Action<string>? logInfo, Action<string>? logWarn)
    {
        FileStamp stamp = ReadStamp(_looksPath);
        if (!stamp.Exists)
        {
            _lastLooksStamp = stamp;
            _lastLooksErrorSummary = null;
            if (!isInitial && _currentLooks.Npcs.Count > 0)
            {
                _currentLooks = new LooksDocument();
                return true;
            }
            return false;
        }

        try
        {
            string json = ReadAllTextShared(_looksPath);
            LooksDocument? parsed = JsonSerializer.Deserialize<LooksDocument>(json, ReadOptions);
            if (parsed == null || parsed.Npcs == null)
            {
                throw new JsonException("反序列化结果为空或缺少 npcs 字段。");
            }

            if (parsed.Version is not (1 or 2))
            {
                throw new JsonException($"不支持的 looks.json 版本号: {parsed.Version}（预期为 1 或 2）。");
            }

            _currentLooks = parsed;
            _lastLooksStamp = stamp;
            _lastLooksErrorSummary = null;
            logInfo?.Invoke($"已加载 looks.json（共 {_currentLooks.Npcs.Count} 个 NPC 候选配置）。");
            return true;
        }
        catch (Exception ex)
        {
            // 遇到半写状态或损坏文件：保留上一次成功读到的 _currentLooks，且不更新 _lastLooksStamp？
            // 注意：若更新 _lastLooksStamp，则损坏文件未再次修改前不会每 2 秒反复报错；
            // 一旦管家完成改名替换，LastWriteTimeUtc / Length 改变会立刻再次触发重载！
            _lastLooksStamp = stamp;
            string summary = ex.Message;
            if (!string.Equals(_lastLooksErrorSummary, summary, StringComparison.Ordinal))
            {
                _lastLooksErrorSummary = summary;
                logWarn?.Invoke($"读取 looks.json 失败，已保留上一次有效配置：{summary}");
            }
            return false;
        }
    }

    private bool TryReloadChoicesLocked(bool isInitial, Action<string>? logInfo, Action<string>? logWarn)
    {
        FileStamp stamp = ReadStamp(_choicesPath);
        if (!stamp.Exists)
        {
            _lastChoicesStamp = stamp;
            _lastChoicesErrorSummary = null;
            _loadedChoicesJson = null;
            if (!isInitial && _currentChoices.Npcs.Count > 0)
            {
                _currentChoices = new ChoicesDocument();
                return true;
            }
            return false;
        }

        try
        {
            string json = ReadAllTextShared(_choicesPath);
            ChoicesDocument? parsed = JsonSerializer.Deserialize<ChoicesDocument>(json, ReadOptions);
            if (parsed == null || parsed.Npcs == null)
            {
                throw new JsonException("反序列化结果为空或缺少 npcs 字段。");
            }

            if (parsed.Version is not (1 or 2))
            {
                throw new JsonException($"不支持的 choices.json 版本号: {parsed.Version}（预期为 1 或 2）。");
            }

            // 归一化空字符串为 null，同时保留 hd 与未知扩展字段
            var cleaned = new ChoicesDocument
            {
                Version = 1,
                ExtensionData = ChoicesDocument.CloneExtensionData(parsed.ExtensionData)
            };
            foreach (KeyValuePair<string, NpcChoice> kvp in parsed.Npcs)
            {
                if (!string.IsNullOrWhiteSpace(kvp.Key) && kvp.Value != null)
                {
                    string key = kvp.Key.Trim();
                    cleaned.Npcs[key] = kvp.Value.Clone();
                    cleaned.SetChoice(key, kvp.Value.Portrait, kvp.Value.Sprite, kvp.Value.Hd);
                }
            }

            _currentChoices = cleaned;
            _loadedChoicesJson = json;
            _lastChoicesStamp = stamp;
            _lastChoicesErrorSummary = null;
            logInfo?.Invoke($"已加载 choices.json（共 {_currentChoices.Npcs.Count} 条自定义记录）。");
            return true;
        }
        catch (Exception ex)
        {
            _lastChoicesStamp = stamp;
            string summary = ex.Message;
            if (!string.Equals(_lastChoicesErrorSummary, summary, StringComparison.Ordinal))
            {
                _lastChoicesErrorSummary = summary;
                logWarn?.Invoke($"读取 choices.json 失败，已保留上一次有效选择：{summary}");
            }
            return false;
        }
    }

    private bool SaveChoicesAtomicallyLocked(ChoicesDocument doc, Action<string>? logError)
    {
        string tempPath = $"{_choicesPath}.{Guid.NewGuid():N}.tmp";
        try
        {
            if (_lastChoicesErrorSummary != null)
                throw new IOException("选择文件读取失败，请修复后再试，未覆盖原文件。");
            string? dir = Path.GetDirectoryName(_choicesPath);
            if (!string.IsNullOrEmpty(dir))
                Directory.CreateDirectory(dir);

            string json = JsonSerializer.Serialize(doc, WriteOptions);
            byte[] utf8NoBom = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false).GetBytes(json);

            using (var fs = new FileStream(tempPath, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                fs.Write(utf8NoBom, 0, utf8NoBom.Length);
                fs.Flush(flushToDisk: true);
            }

            // 带短暂重试的原子替换，规避 Windows 文件监控或管家并发读带来的瞬时句柄锁
            const int maxAttempts = 3;
            FileStamp writtenStamp = ReadStamp(tempPath);
            for (int attempt = 1; ; attempt++)
            {
                // 管家与游戏可能同时修改选择。按内容复核，避免同长度、同时间戳的改动被覆盖。
                if (_loadedChoicesJson != null &&
                    !string.Equals(ReadAllTextShared(_choicesPath), _loadedChoicesJson, StringComparison.Ordinal))
                {
                    _lastChoicesStamp = default;
                    throw new IOException("选择已在外部修改，请等待重新加载后再试。");
                }
                try
                {
                    File.Move(tempPath, _choicesPath, overwrite: _loadedChoicesJson != null);
                    break;
                }
                catch (Exception) when (attempt < maxAttempts)
                {
                    Thread.Sleep(15 * attempt);
                }
            }

            // 记录本次自身写入后的文件签名，避免下一次 2 秒轮询误判为管家外部改动
            _currentChoices = doc;
            _loadedChoicesJson = json;
            _lastChoicesStamp = writtenStamp;
            _lastChoicesErrorSummary = null;
            return true;
        }
        catch (Exception ex)
        {
            logError?.Invoke($"原子写入 choices.json 失败：{ex.Message}");
            try
            {
                if (File.Exists(tempPath))
                {
                    File.Delete(tempPath);
                }
            }
            catch
            {
                // 清理临时文件失败时静默忽略，确保绝不引发崩溃
            }
            return false;
        }
    }

    private static string ReadAllTextShared(string path)
    {
        using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        using var reader = new StreamReader(fs, Encoding.UTF8, detectEncodingFromByteOrderMarks: true);
        return reader.ReadToEnd();
    }

    private static FileStamp ReadStamp(string path)
    {
        try
        {
            var info = new FileInfo(path);
            if (!info.Exists)
            {
                return new FileStamp(false, DateTime.MinValue, 0L);
            }
            return new FileStamp(true, info.LastWriteTimeUtc, info.Length);
        }
        catch
        {
            return new FileStamp(false, DateTime.MinValue, 0L);
        }
    }

    private static void CollectChoiceDiffNpcs(
        ChoicesDocument oldDoc,
        ChoicesDocument newDoc,
        HashSet<string> affected)
    {
        foreach (KeyValuePair<string, NpcChoice> kvp in oldDoc.Npcs)
        {
            if (!newDoc.Npcs.TryGetValue(kvp.Key, out NpcChoice? newChoice) ||
                !ChoiceEquals(kvp.Value, newChoice))
            {
                affected.Add(kvp.Key);
            }
        }

        foreach (KeyValuePair<string, NpcChoice> kvp in newDoc.Npcs)
        {
            if (!oldDoc.Npcs.TryGetValue(kvp.Key, out NpcChoice? oldChoice) ||
                !ChoiceEquals(oldChoice, kvp.Value))
            {
                affected.Add(kvp.Key);
            }
        }
    }

    private static bool ChoiceEquals(NpcChoice? a, NpcChoice? b)
    {
        string? ap = ChoicesDocument.NormalizeOptionId(a?.Portrait);
        string? bp = ChoicesDocument.NormalizeOptionId(b?.Portrait);
        string? aspr = ChoicesDocument.NormalizeOptionId(a?.Sprite);
        string? bspr = ChoicesDocument.NormalizeOptionId(b?.Sprite);
        string? ahd = ChoicesDocument.NormalizeHdOptionId(a?.Hd);
        string? bhd = ChoicesDocument.NormalizeHdOptionId(b?.Hd);
        return string.Equals(ap, bp, StringComparison.Ordinal) &&
               string.Equals(aspr, bspr, StringComparison.Ordinal) &&
               string.Equals(ahd, bhd, StringComparison.Ordinal);
    }
}
