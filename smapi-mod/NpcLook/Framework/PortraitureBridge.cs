using System.Collections;
using System.Reflection;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Serialization;
using SdvModManager.NpcLook.Models;
using StardewModdingAPI;

namespace SdvModManager.NpcLook.Framework;

/// <summary>
/// Portraiture 运行时操作抽象（解耦真实 SMAPI 反射与 xUnit 纯内存测试）。
/// </summary>
internal interface IPortraitureRuntime
{
    /// <summary>Portraiture 是否已安装且反射目标全部就绪。</summary>
    bool IsAvailable { get; }

    /// <summary>获取运行时已加载的全部文件夹名称列表（含 "Vanilla"）。</summary>
    IReadOnlyList<string> GetFolders();

    /// <summary>获取当前全局激活的文件夹名称。</summary>
    string? GetActiveFolderName();

    /// <summary>获取当前内存中全部按角色固定的 preset 字典（Character -> Portraits）。</summary>
    IReadOnlyDictionary<string, string> GetCurrentPresets();

    /// <summary>检查磁盘上 Portraiture/config.json 中是否存有非空的 presets.Presets。</summary>
    bool DiskConfigHasPresets();

    /// <summary>反射调用 TextureLoader.loadPreset 从磁盘恢复存量 preset 到内存。</summary>
    bool TryReloadPresetsFromDisk();

    /// <summary>反射调用 TextureLoader.setPreset 设置或清除（folder 为 null 时）单个 NPC 的 preset。</summary>
    bool TrySetPreset(string npcName, string? folder);
}

/// <summary>
/// 持久化记录由模组管家与内置模组写入的托管高清 preset（与管家离线同步共享同一格式），
/// 确保回退“跟随 Portraiture”时只清理托管项，绝不误删玩家按 O 键手设的 preset。
/// </summary>
internal sealed class ManagedHdPresetsDocument
{
    [JsonPropertyName("version")]
    public int Version { get; set; } = 1;

    [JsonPropertyName("presets")]
    public Dictionary<string, string> Presets { get; set; } = new(StringComparer.Ordinal);
}

/// <summary>
/// 基于 SMAPI / .NET 反射与 Portraiture.TextureLoader 对接的生产运行时实现。
/// </summary>
internal sealed class ReflectionPortraitureRuntime : IPortraitureRuntime
{
    public const string PortraitureUniqueId = "Platonymous.Portraiture";
    private const string TextureLoaderFullName = "Portraiture.TextureLoader";

    private static readonly JsonDocumentOptions LooseJsonOptions = new()
    {
        AllowTrailingCommas = true,
        CommentHandling = JsonCommentHandling.Skip
    };

    private readonly IModRegistry _modRegistry;
    private readonly IMonitor _monitor;
    private readonly string _modsRootPath;

    private bool _initialized;
    private bool _available;
    private bool _loggedDegradedOnce;

    private Type? _textureLoaderType;
    private MethodInfo? _setPresetMethod;
    private MethodInfo? _loadPresetMethod;
    private FieldInfo? _foldersField;
    private FieldInfo? _presetsField;
    private FieldInfo? _activeFolderField;
    private MemberInfo? _presetsListMember;
    private MemberInfo? _presetCharacterMember;
    private MemberInfo? _presetPortraitsMember;
    private string? _portraitureConfigPath;

    public ReflectionPortraitureRuntime(IModRegistry modRegistry, IMonitor monitor, string selfDirectoryPath)
    {
        _modRegistry = modRegistry;
        _monitor = monitor;
        _modsRootPath = ResolveModsRoot(selfDirectoryPath);
    }

    public bool IsAvailable
    {
        get
        {
            EnsureInitialized();
            return _available;
        }
    }

    public void EnsureInitialized()
    {
        if (_initialized)
        {
            return;
        }

        _initialized = true;

        if (!_modRegistry.IsLoaded(PortraitureUniqueId))
        {
            _available = false;
            return;
        }

        try
        {
            _textureLoaderType = FindTextureLoaderType();
            if (_textureLoaderType == null)
            {
                DegradeOnce("未找到类型 Portraiture.TextureLoader");
                return;
            }

            const BindingFlags StaticFlags = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
            const BindingFlags InstanceFlags = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;

            _setPresetMethod = _textureLoaderType.GetMethod(
                "setPreset",
                StaticFlags,
                binder: null,
                types: new[] { typeof(string), typeof(string) },
                modifiers: null);

            _loadPresetMethod = _textureLoaderType.GetMethod(
                "loadPreset",
                StaticFlags,
                binder: null,
                types: new[] { typeof(IMonitor) },
                modifiers: null)
                ?? _textureLoaderType.GetMethod("loadPreset", StaticFlags);

            _foldersField = _textureLoaderType.GetField("folders", StaticFlags);
            _presetsField = _textureLoaderType.GetField("presets", StaticFlags);
            _activeFolderField = _textureLoaderType.GetField("activeFolder", StaticFlags);

            if (_setPresetMethod == null || _foldersField == null || _presetsField == null)
            {
                DegradeOnce("Portraiture.TextureLoader 缺少 setPreset / folders / presets 成员");
                return;
            }

            Type presetCollectionType = _presetsField.FieldType;
            _presetsListMember = (MemberInfo?)presetCollectionType.GetField("Presets", InstanceFlags)
                                 ?? presetCollectionType.GetProperty("Presets", InstanceFlags);
            if (_presetsListMember == null)
            {
                DegradeOnce("Portraiture.PresetCollection 缺少 Presets 列表成员");
                return;
            }

            Type? listType = _presetsListMember is FieldInfo fi ? fi.FieldType : ((PropertyInfo)_presetsListMember).PropertyType;
            Type? presetElemType = listType?.IsGenericType == true ? listType.GetGenericArguments()[0] : null;
            if (presetElemType != null)
            {
                _presetCharacterMember = (MemberInfo?)presetElemType.GetField("Character", InstanceFlags)
                                         ?? presetElemType.GetProperty("Character", InstanceFlags);
                _presetPortraitsMember = (MemberInfo?)presetElemType.GetField("Portraits", InstanceFlags)
                                         ?? presetElemType.GetProperty("Portraits", InstanceFlags);
            }

            if (_presetCharacterMember == null || _presetPortraitsMember == null)
            {
                DegradeOnce("Portraiture.Preset 缺少 Character / Portraits 成员");
                return;
            }

            _portraitureConfigPath = LocatePortraitureConfigPath(_textureLoaderType, _modsRootPath);
            _available = true;
        }
        catch (Exception ex)
        {
            DegradeOnce($"反射初始化异常：{ex.Message}");
        }
    }

    public IReadOnlyList<string> GetFolders()
    {
        if (!IsAvailable || _foldersField == null)
        {
            return Array.Empty<string>();
        }

        try
        {
            if (_foldersField.GetValue(null) is IEnumerable<string> list)
            {
                return list.Where(s => !string.IsNullOrWhiteSpace(s)).ToList();
            }
        }
        catch (Exception ex)
        {
            DegradeOnce($"读取 TextureLoader.folders 失败：{ex.Message}");
        }

        return Array.Empty<string>();
    }

    public string? GetActiveFolderName()
    {
        if (!IsAvailable || _foldersField == null || _activeFolderField == null)
        {
            return null;
        }

        try
        {
            IReadOnlyList<string> folders = GetFolders();
            if (folders.Count == 0)
            {
                return null;
            }

            if (_activeFolderField.GetValue(null) is int idx && idx >= 0 && idx < folders.Count)
            {
                return folders[idx];
            }
        }
        catch
        {
            // activeFolder 仅用于辅助提示，失败时静默返回 null
        }

        return null;
    }

    public IReadOnlyDictionary<string, string> GetCurrentPresets()
    {
        var result = new Dictionary<string, string>(StringComparer.Ordinal);
        if (!IsAvailable || _presetsField == null || _presetsListMember == null)
        {
            return result;
        }

        try
        {
            object? collection = _presetsField.GetValue(null);
            if (collection == null)
            {
                return result;
            }

            if (GetMemberValue(_presetsListMember, collection) is IEnumerable items)
            {
                foreach (object? item in items)
                {
                    if (item == null)
                    {
                        continue;
                    }

                    string? character = GetMemberValue(_presetCharacterMember!, item) as string;
                    string? portraits = GetMemberValue(_presetPortraitsMember!, item) as string;
                    if (!string.IsNullOrWhiteSpace(character) && !string.IsNullOrWhiteSpace(portraits))
                    {
                        result[character] = portraits;
                    }
                }
            }
        }
        catch (Exception ex)
        {
            DegradeOnce($"读取 TextureLoader.presets 失败：{ex.Message}");
        }

        return result;
    }

    public bool DiskConfigHasPresets()
    {
        try
        {
            string? cfgPath = _portraitureConfigPath;
            if (string.IsNullOrWhiteSpace(cfgPath) || !File.Exists(cfgPath))
            {
                return false;
            }

            using var fs = new FileStream(cfgPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using JsonDocument doc = JsonDocument.Parse(fs, LooseJsonOptions);
            if (TryGetPropertyIgnoreCase(doc.RootElement, "presets", out JsonElement presetsObj) &&
                presetsObj.ValueKind == JsonValueKind.Object &&
                TryGetPropertyIgnoreCase(presetsObj, "Presets", out JsonElement arr) &&
                arr.ValueKind == JsonValueKind.Array)
            {
                foreach (JsonElement elem in arr.EnumerateArray())
                {
                    if (elem.ValueKind == JsonValueKind.Object &&
                        TryGetPropertyIgnoreCase(elem, "Character", out JsonElement ch) &&
                        !string.IsNullOrWhiteSpace(ch.GetString()))
                    {
                        return true;
                    }
                }
            }
        }
        catch
        {
            // 读取磁盘配置仅作恢复检查，异常时不崩溃
        }

        return false;
    }

    public bool TryReloadPresetsFromDisk()
    {
        if (!IsAvailable || _loadPresetMethod == null)
        {
            return false;
        }

        try
        {
            ParameterInfo[] parameters = _loadPresetMethod.GetParameters();
            object?[] args = parameters.Length == 1 ? new object?[] { _monitor } : Array.Empty<object?>();
            _loadPresetMethod.Invoke(null, args);
            return true;
        }
        catch (Exception ex)
        {
            _monitor.Log($"调用 Portraiture.TextureLoader.loadPreset 恢复存量预设时发生异常：{ex.Message}", LogLevel.Warn);
            return false;
        }
    }

    public bool TrySetPreset(string npcName, string? folder)
    {
        if (!IsAvailable || _setPresetMethod == null || string.IsNullOrWhiteSpace(npcName))
        {
            return false;
        }

        try
        {
            _setPresetMethod.Invoke(null, new object?[] { npcName, folder });
            return true;
        }
        catch (Exception ex)
        {
            DegradeOnce($"调用 Portraiture.TextureLoader.setPreset 失败：{ex.Message}");
            return false;
        }
    }

    internal static Type? FindTextureLoaderType()
    {
        Type? direct = Type.GetType($"{TextureLoaderFullName}, Portraiture", throwOnError: false);
        if (direct != null)
        {
            return direct;
        }

        foreach (Assembly asm in AppDomain.CurrentDomain.GetAssemblies())
        {
            try
            {
                string? asmName = asm.GetName().Name;
                if (string.Equals(asmName, "Portraiture", StringComparison.OrdinalIgnoreCase))
                {
                    Type? found = asm.GetType(TextureLoaderFullName, throwOnError: false);
                    if (found != null)
                    {
                        return found;
                    }
                }
            }
            catch
            {
                // 忽略动态程序集读取异常
            }
        }

        return null;
    }

    private void DegradeOnce(string reason)
    {
        _available = false;
        if (_loggedDegradedOnce)
        {
            return;
        }

        _loggedDegradedOnce = true;
        _monitor.Log(
            $"Portraiture 反射桥接已安全降级（原因：{reason}）。游戏内高清立绘热切换不可用，将退回模组管家离线同步 config.json 模式。",
            LogLevel.Warn);
    }

    private static object? GetMemberValue(MemberInfo member, object instance)
    {
        return member switch
        {
            FieldInfo fi => fi.GetValue(instance),
            PropertyInfo pi => pi.GetValue(instance),
            _ => null
        };
    }

    private static bool TryGetPropertyIgnoreCase(JsonElement obj, string name, out JsonElement value)
    {
        if (obj.TryGetProperty(name, out value))
        {
            return true;
        }

        foreach (JsonProperty prop in obj.EnumerateObject())
        {
            if (string.Equals(prop.Name, name, StringComparison.OrdinalIgnoreCase))
            {
                value = prop.Value;
                return true;
            }
        }

        value = default;
        return false;
    }

    private static string ResolveModsRoot(string selfDir)
    {
        try
        {
            DirectoryInfo? cur = new DirectoryInfo(selfDir).Parent;
            while (cur != null)
            {
                if (string.Equals(cur.Name, "Mods", StringComparison.OrdinalIgnoreCase))
                {
                    return cur.FullName;
                }
                cur = cur.Parent;
            }
            return Path.GetDirectoryName(selfDir) ?? selfDir;
        }
        catch
        {
            return selfDir;
        }
    }

    private static string? LocatePortraitureConfigPath(Type textureLoaderType, string modsRoot)
    {
        try
        {
            string? dllLocation = textureLoaderType.Assembly.Location;
            if (!string.IsNullOrWhiteSpace(dllLocation))
            {
                string? dir = Path.GetDirectoryName(dllLocation);
                if (!string.IsNullOrWhiteSpace(dir))
                {
                    return Path.Combine(dir, "config.json");
                }
            }
        }
        catch
        {
            // Assembly.Location 在某些宿主下可能为空，走目录回退
        }

        try
        {
            string direct = Path.Combine(modsRoot, "Portraiture", "config.json");
            if (File.Exists(direct))
            {
                return direct;
            }

            if (Directory.Exists(modsRoot))
            {
                foreach (string manifestPath in Directory.EnumerateFiles(modsRoot, "manifest.json", SearchOption.AllDirectories))
                {
                    string text = File.ReadAllText(manifestPath);
                    if (text.Contains("Platonymous.Portraiture", StringComparison.OrdinalIgnoreCase))
                    {
                        string? dir = Path.GetDirectoryName(manifestPath);
                        if (dir != null && File.Exists(Path.Combine(dir, "Portraiture.dll")))
                        {
                            return Path.Combine(dir, "config.json");
                        }
                    }
                }
            }
        }
        catch
        {
            // 忽略文件系统扫描异常
        }

        return null;
    }
}

/// <summary>
/// 协调 choices.json 的 hd 字段与 Portraiture 运行时 preset 之间的双向安全同步器。
/// </summary>
internal sealed class PortraitureBridge
{
    public const string ManagedPresetsFileName = "managed_hd_presets.json";

    private static readonly JsonSerializerOptions ReadJsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true
    };

    private static readonly JsonSerializerOptions WriteJsonOptions = new()
    {
        WriteIndented = true,
        Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping
    };

    private readonly IPortraitureRuntime _runtime;
    private readonly string _managedFilePath;
    private readonly Action<string>? _logTrace;
    private readonly Action<string>? _logWarn;
    private readonly object _syncRoot = new();

    private Dictionary<string, string> _managedPresets = new(StringComparer.Ordinal);
    private bool _loggedEmptyPresetGuardWarning;

    public PortraitureBridge(
        IPortraitureRuntime runtime,
        string modDirectoryPath,
        Action<string>? logTrace = null,
        Action<string>? logWarn = null)
    {
        _runtime = runtime ?? throw new ArgumentNullException(nameof(runtime));
        _managedFilePath = Path.Combine(modDirectoryPath, ManagedPresetsFileName);
        _logTrace = logTrace;
        _logWarn = logWarn;
        LoadManagedPresetsFromDisk();
    }

    /// <summary>当前 Portraiture 反射桥接是否可用。</summary>
    public bool IsAvailable => _runtime.IsAvailable;

    /// <summary>获取运行时已加载的文件夹列表。</summary>
    public IReadOnlyList<string> GetRuntimeFolders() => _runtime.GetFolders();

    /// <summary>获取指定 NPC 当前在 Portraiture 中实际生效的文件夹名（优先个人 preset，其次全局 activeFolder）。</summary>
    public string? GetEffectiveFolderForNpc(string npcName)
    {
        if (!IsAvailable || string.IsNullOrWhiteSpace(npcName))
        {
            return null;
        }

        IReadOnlyDictionary<string, string> presets = _runtime.GetCurrentPresets();
        if (presets.TryGetValue(npcName, out string? fixedFolder) && !string.IsNullOrWhiteSpace(fixedFolder))
        {
            return fixedFolder;
        }

        foreach (KeyValuePair<string, string> kvp in presets)
        {
            if (string.Equals(kvp.Key, npcName, StringComparison.OrdinalIgnoreCase))
            {
                return kvp.Value;
            }
        }

        return _runtime.GetActiveFolderName();
    }

    /// <summary>
    /// 进档（DayStarted）时的完整同步：
    /// 先执行 loadPreset 空内存恢复防护（防止畸形第三方内容包中断 SaveLoaded 后抹掉用户原有 O 键 preset），再增量同步托管项。
    /// </summary>
    public void SyncOnDayStarted(LooksDocument looks, ChoicesDocument choices)
    {
        if (!IsAvailable)
        {
            return;
        }

        lock (_syncRoot)
        {
            LoadManagedPresetsFromDiskLocked();

            IReadOnlyDictionary<string, string> currentPresets = _runtime.GetCurrentPresets();
            if (currentPresets.Count == 0 && _runtime.DiskConfigHasPresets())
            {
                _logTrace?.Invoke("检测到 Portraiture 内存 presets 为空但磁盘 config.json 非空，正在调用 loadPreset 恢复存量预设...");
                bool reloaded = _runtime.TryReloadPresetsFromDisk();
                currentPresets = _runtime.GetCurrentPresets();
                if (!reloaded && currentPresets.Count == 0)
                {
                    if (!_loggedEmptyPresetGuardWarning)
                    {
                        _loggedEmptyPresetGuardWarning = true;
                        _logWarn?.Invoke("Portraiture 内存预设为空且无法从 config.json 恢复；为保护玩家原有预设不被覆盖，本次跳过自动写入。");
                    }
                    return;
                }
            }

            SyncChoicesLocked(looks, choices);
        }
    }

    /// <summary>
    /// 当管家在游戏运行中修改了 choices.json 或 looks.json 时，按最新 hd 选择增量更新或清理托管 preset。
    /// </summary>
    public void SyncChoices(LooksDocument looks, ChoicesDocument choices)
    {
        if (!IsAvailable)
        {
            return;
        }

        lock (_syncRoot)
        {
            SyncChoicesLocked(looks, choices);
        }
    }

    /// <summary>
    /// 游戏内按 F6 或执行控制台命令切换单个 NPC 的 hd 选项时当帧立即生效。
    /// </summary>
    public bool ApplySingleChoice(string npcKey, NpcLookEntry? entry, string? hdOptionId)
    {
        if (!IsAvailable || string.IsNullOrWhiteSpace(npcKey))
        {
            return false;
        }

        lock (_syncRoot)
        {
            IReadOnlyList<string> runtimeFolders = _runtime.GetFolders();
            IReadOnlyDictionary<string, string> currentPresets = _runtime.GetCurrentPresets();
            string? normalizedHd = ChoicesDocument.NormalizeHdOptionId(hdOptionId);
            bool managedDirty = false;
            bool changedRuntime = false;

            if (normalizedHd == null)
            {
                if (TryRemoveManagedKeyIgnoreCaseLocked(npcKey, out string managedNpcKey, out string previousFolder))
                {
                    managedDirty = true;
                    if (TryGetPresetIgnoreCase(currentPresets, managedNpcKey, out string actualKey, out string currentFolder) &&
                        string.Equals(currentFolder, previousFolder, StringComparison.Ordinal))
                    {
                        changedRuntime = _runtime.TrySetPreset(actualKey, null);
                    }
                }
            }
            else
            {
                string? targetFolder = ResolveRuntimeTargetFolder(normalizedHd, entry, runtimeFolders);
                if (targetFolder != null)
                {
                    if (!TryGetPresetIgnoreCase(currentPresets, npcKey, out _, out string currentFolder) ||
                        !string.Equals(currentFolder, targetFolder, StringComparison.Ordinal))
                    {
                        changedRuntime = _runtime.TrySetPreset(npcKey, targetFolder);
                    }

                    if (!_managedPresets.TryGetValue(npcKey, out string? prevManaged) ||
                        !string.Equals(prevManaged, targetFolder, StringComparison.Ordinal))
                    {
                        _managedPresets[npcKey] = targetFolder;
                        managedDirty = true;
                    }
                }
            }

            if (managedDirty)
            {
                SaveManagedPresetsToDiskLocked();
            }

            return changedRuntime;
        }
    }

    private void SyncChoicesLocked(LooksDocument looks, ChoicesDocument choices)
    {
        IReadOnlyList<string> runtimeFolders = _runtime.GetFolders();
        IReadOnlyDictionary<string, string> currentPresets = _runtime.GetCurrentPresets();
        bool managedDirty = false;

        // 汇总当前 choices.json 中所有显式指定了 hd 的规范 NPC 键 -> 目标文件夹
        var desiredManaged = new Dictionary<string, string>(StringComparer.Ordinal);
        foreach (KeyValuePair<string, NpcChoice> kvp in choices.Npcs)
        {
            string? normalizedHd = ChoicesDocument.NormalizeHdOptionId(kvp.Value?.Hd);
            if (normalizedHd == null)
            {
                continue;
            }

            string npcName = looks.TryResolveNpc(kvp.Key, out string canonicalKey, out NpcLookEntry? entry)
                ? canonicalKey
                : kvp.Key.Trim();

            string? targetFolder = ResolveRuntimeTargetFolder(normalizedHd, entry, runtimeFolders);
            if (targetFolder != null)
            {
                desiredManaged[npcName] = targetFolder;
            }
            else
            {
                _logTrace?.Invoke($"跳过 NPC '{npcName}' 的高清文件夹 '{normalizedHd}'：当前 Portraiture 运行时未加载该文件夹。");
            }
        }

        // 1. 清理此前托管过、但现在已改为 null（跟随 Portraiture）或文件夹已失效的记录
        foreach (string oldManagedNpc in _managedPresets.Keys.ToList())
        {
            bool stillDesired = desiredManaged.Keys.Any(k => string.Equals(k, oldManagedNpc, StringComparison.OrdinalIgnoreCase));
            if (stillDesired)
            {
                continue;
            }

            string lastWrittenFolder = _managedPresets[oldManagedNpc];
            _managedPresets.Remove(oldManagedNpc);
            managedDirty = true;

            // 仅当当前 Portraiture 中的 preset 仍等于我们上次写入的值时才移除，保护玩家按 O 键改过的设置
            if (TryGetPresetIgnoreCase(currentPresets, oldManagedNpc, out string actualKey, out string currentFolder) &&
                string.Equals(currentFolder, lastWrittenFolder, StringComparison.Ordinal))
            {
                _runtime.TrySetPreset(actualKey, null);
            }
        }

        // 2. 写入或更新当前托管的高清选择
        foreach (KeyValuePair<string, string> kvp in desiredManaged)
        {
            string npcName = kvp.Key;
            string targetFolder = kvp.Value;

            if (!TryGetPresetIgnoreCase(currentPresets, npcName, out _, out string currentFolder) ||
                !string.Equals(currentFolder, targetFolder, StringComparison.Ordinal))
            {
                _runtime.TrySetPreset(npcName, targetFolder);
            }

            if (!_managedPresets.TryGetValue(npcName, out string? recorded) ||
                !string.Equals(recorded, targetFolder, StringComparison.Ordinal))
            {
                _managedPresets[npcName] = targetFolder;
                managedDirty = true;
            }
        }

        if (managedDirty)
        {
            SaveManagedPresetsToDiskLocked();
        }
    }

    private static string? ResolveRuntimeTargetFolder(
        string normalizedHd,
        NpcLookEntry? entry,
        IReadOnlyList<string> runtimeFolders)
    {
        if (string.Equals(normalizedHd, "vanilla", StringComparison.OrdinalIgnoreCase))
        {
            return "Vanilla";
        }

        string candidateFolder = entry?.Hd?.FindOption(normalizedHd)?.Folder ?? normalizedHd;
        if (string.IsNullOrWhiteSpace(candidateFolder))
        {
            return null;
        }

        // 若运行时 folders 已初始化（至少含 Vanilla），与运行时实际加载的文件夹做精确/大小写回退核验
        if (runtimeFolders.Count > 0)
        {
            foreach (string f in runtimeFolders)
            {
                if (string.Equals(f, candidateFolder, StringComparison.Ordinal))
                {
                    return f;
                }
            }

            foreach (string f in runtimeFolders)
            {
                if (string.Equals(f, candidateFolder, StringComparison.OrdinalIgnoreCase))
                {
                    return f;
                }
            }

            return null;
        }

        return candidateFolder;
    }

    private bool TryRemoveManagedKeyIgnoreCaseLocked(string npcKey, out string matchedKey, out string previousFolder)
    {
        if (_managedPresets.TryGetValue(npcKey, out string? exactFolder))
        {
            matchedKey = npcKey;
            previousFolder = exactFolder;
            _managedPresets.Remove(npcKey);
            return true;
        }

        foreach (KeyValuePair<string, string> kvp in _managedPresets)
        {
            if (string.Equals(kvp.Key, npcKey, StringComparison.OrdinalIgnoreCase))
            {
                matchedKey = kvp.Key;
                previousFolder = kvp.Value;
                _managedPresets.Remove(kvp.Key);
                return true;
            }
        }

        matchedKey = string.Empty;
        previousFolder = string.Empty;
        return false;
    }

    private static bool TryGetPresetIgnoreCase(
        IReadOnlyDictionary<string, string> presets,
        string npcKey,
        out string actualKey,
        out string folder)
    {
        if (presets.TryGetValue(npcKey, out string? exact))
        {
            actualKey = npcKey;
            folder = exact;
            return true;
        }

        foreach (KeyValuePair<string, string> kvp in presets)
        {
            if (string.Equals(kvp.Key, npcKey, StringComparison.OrdinalIgnoreCase))
            {
                actualKey = kvp.Key;
                folder = kvp.Value;
                return true;
            }
        }

        actualKey = string.Empty;
        folder = string.Empty;
        return false;
    }

    private void LoadManagedPresetsFromDisk()
    {
        lock (_syncRoot)
        {
            LoadManagedPresetsFromDiskLocked();
        }
    }

    private void LoadManagedPresetsFromDiskLocked()
    {
        try
        {
            if (!File.Exists(_managedFilePath))
            {
                return;
            }

            using var fs = new FileStream(_managedFilePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using var reader = new StreamReader(fs, Encoding.UTF8, detectEncodingFromByteOrderMarks: true);
            string json = reader.ReadToEnd();
            ManagedHdPresetsDocument? parsed = JsonSerializer.Deserialize<ManagedHdPresetsDocument>(json, ReadJsonOptions);
            if (parsed?.Presets != null)
            {
                var map = new Dictionary<string, string>(StringComparer.Ordinal);
                foreach (KeyValuePair<string, string> kvp in parsed.Presets)
                {
                    if (!string.IsNullOrWhiteSpace(kvp.Key) && !string.IsNullOrWhiteSpace(kvp.Value))
                    {
                        map[kvp.Key.Trim()] = kvp.Value.Trim();
                    }
                }
                _managedPresets = map;
            }
        }
        catch (Exception ex)
        {
            _logWarn?.Invoke($"读取 {ManagedPresetsFileName} 失败，已使用内存状态：{ex.Message}");
        }
    }

    private void SaveManagedPresetsToDiskLocked()
    {
        string? dir = Path.GetDirectoryName(_managedFilePath);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }

        string tempPath = $"{_managedFilePath}.{Guid.NewGuid():N}.tmp";
        try
        {
            var doc = new ManagedHdPresetsDocument
            {
                Version = 1,
                Presets = new Dictionary<string, string>(_managedPresets, StringComparer.Ordinal)
            };
            string json = JsonSerializer.Serialize(doc, WriteJsonOptions);
            byte[] bytes = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false).GetBytes(json);

            using (var fs = new FileStream(tempPath, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                fs.Write(bytes, 0, bytes.Length);
                fs.Flush(flushToDisk: true);
            }

            File.Move(tempPath, _managedFilePath, overwrite: true);
        }
        catch (Exception ex)
        {
            _logWarn?.Invoke($"保存 {ManagedPresetsFileName} 失败：{ex.Message}");
            try
            {
                if (File.Exists(tempPath))
                {
                    File.Delete(tempPath);
                }
            }
            catch
            {
                // 静默忽略临时文件清理异常
            }
        }
    }
}
