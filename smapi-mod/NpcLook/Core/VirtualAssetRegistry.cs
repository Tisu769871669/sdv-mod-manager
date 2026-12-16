using System.Collections.Concurrent;
using System.Security.Cryptography;
using System.Text;

namespace SdvModManager.NpcLook.Core;

/// <summary>
/// 虚拟纹理资产注册表：负责将外部 PNG 绝对路径映射为 SMAPI 虚拟资产名，
/// 并维护错误贴图日志去重集合。在热切换期间不移除、不失效、不销毁已注册纹理。
/// </summary>
public sealed class VirtualAssetRegistry
{
    /// <summary>虚拟资产统一前缀。</summary>
    public const string VirtualAssetPrefix = "Mods/SdvModManager.NpcLook/";

    /// <summary>虚拟资产名（归一化正斜杠）到外部 PNG 绝对路径的线程安全映射。</summary>
    private readonly ConcurrentDictionary<string, string> _assetToFilePath = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>已记录过加载失败或缺失警告的文件路径/消息键，保证只记一次日志。</summary>
    private readonly HashSet<string> _loggedIssues = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>已确认损坏无法解码为 PNG 纹理的文件路径黑名单。</summary>
    private readonly HashSet<string> _corruptedFiles = new(StringComparer.OrdinalIgnoreCase);

    private readonly object _issueLock = new();

    /// <summary>
    /// 按数据契约规则计算外部文件路径对应的虚拟资产名：
    /// Mods/SdvModManager.NpcLook/&lt;file 路径 UTF-8 的 sha1 前 16 位小写十六进制&gt;。
    /// </summary>
    public static string ComputeVirtualAssetName(string filePath)
    {
        if (string.IsNullOrWhiteSpace(filePath))
        {
            throw new ArgumentException("文件路径不能为空。", nameof(filePath));
        }

        byte[] utf8Bytes = Encoding.UTF8.GetBytes(filePath);
        byte[] hashBytes = SHA1.HashData(utf8Bytes);
        string hex16 = Convert.ToHexString(hashBytes).ToLowerInvariant()[..16];
        return VirtualAssetPrefix + hex16;
    }

    /// <summary>将反斜杠统一归一化为正斜杠，便于与 SMAPI IAssetName 匹配。</summary>
    public static string NormalizeAssetKey(string assetName)
    {
        return assetName.Trim().Replace('\\', '/');
    }

    /// <summary>
    /// 注册一个外部 PNG 文件并返回其虚拟资产名。
    /// </summary>
    public string RegisterFile(string filePath)
    {
        string assetName = ComputeVirtualAssetName(filePath);
        string normalizedKey = NormalizeAssetKey(assetName);
        _assetToFilePath[normalizedKey] = filePath;
        return assetName;
    }

    /// <summary>
    /// 根据请求的资产名查找对应的外部 PNG 文件路径。
    /// </summary>
    public bool TryGetFilePath(string requestedAssetName, out string filePath)
    {
        if (string.IsNullOrWhiteSpace(requestedAssetName))
        {
            filePath = string.Empty;
            return false;
        }

        string normalized = NormalizeAssetKey(requestedAssetName);
        if (_assetToFilePath.TryGetValue(normalized, out string? found) && !string.IsNullOrWhiteSpace(found))
        {
            filePath = found;
            return true;
        }

        filePath = string.Empty;
        return false;
    }

    /// <summary>
    /// 判断外部贴图文件是否有效可用（扩展名为 .png、未被标记损坏且磁盘文件存在）。
    /// </summary>
    public bool IsValidPngFile(string filePath, Func<string, bool>? fileExistsOverride = null)
    {
        if (string.IsNullOrWhiteSpace(filePath))
        {
            return false;
        }

        if (!filePath.EndsWith(".png", StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }

        lock (_issueLock)
        {
            if (_corruptedFiles.Contains(filePath))
            {
                return false;
            }
        }

        Func<string, bool> checkExists = fileExistsOverride ?? File.Exists;
        try
        {
            if (!checkExists(filePath))
            {
                return false;
            }

            // 真实磁盘模式下快速校验 8 字节 PNG 文件头签名，提前拦截空文件或截断/伪造的损坏文件
            if (fileExistsOverride == null)
            {
                return HasValidPngSignature(filePath);
            }

            return true;
        }
        catch
        {
            return false;
        }
    }

    /// <summary>
    /// 快速校验磁盘文件前 8 字节是否为标准 PNG 魔数（89 50 4E 47 0D 0A 1A 0A）。
    /// </summary>
    private static bool HasValidPngSignature(string filePath)
    {
        ReadOnlySpan<byte> expected = stackalloc byte[8] { 0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A };
        Span<byte> header = stackalloc byte[8];

        using var fs = new FileStream(filePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        if (fs.Length < 24)
        {
            return false;
        }

        int read = fs.Read(header);
        return read == 8 && header.SequenceEqual(expected);
    }

    /// <summary>
    /// 标记某个贴图文件损坏并确保同一问题只输出一次日志。
    /// </summary>
    public void MarkFileCorrupted(string filePath, string message, Action<string>? logWarn)
    {
        bool shouldLog;
        lock (_issueLock)
        {
            _corruptedFiles.Add(filePath);
            shouldLog = _loggedIssues.Add("corrupt:" + filePath);
        }

        if (shouldLog)
        {
            logWarn?.Invoke(message);
        }
    }

    /// <summary>
    /// 对给定唯一键的问题只记录一次日志，防止每帧或每次重载重复刷屏。
    /// </summary>
    public void LogOnce(string issueKey, string message, Action<string>? logWarn)
    {
        bool shouldLog;
        lock (_issueLock)
        {
            shouldLog = _loggedIssues.Add(issueKey);
        }

        if (shouldLog)
        {
            logWarn?.Invoke(message);
        }
    }
}
