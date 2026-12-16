using System.Security.Cryptography;
using System.Text;
using SdvModManager.NpcLook.Core;
using Xunit;

namespace SdvModManager.NpcLook.Tests;

/// <summary>
/// 虚拟纹理资产注册表与单次日志去重单元测试。
/// </summary>
public sealed class VirtualAssetRegistryTests
{
    [Fact]
    public void ComputeVirtualAssetName_MatchesContractSha1First16Hex()
    {
        const string filePath = "D:/Mods/OhoDavi/assets/Abigail/Abigail_Winter.png";
        string expectedHex16 = Convert.ToHexString(SHA1.HashData(Encoding.UTF8.GetBytes(filePath)))
            .ToLowerInvariant()[..16];

        string actual = VirtualAssetRegistry.ComputeVirtualAssetName(filePath);

        Assert.Equal($"Mods/SdvModManager.NpcLook/{expectedHex16}", actual);
    }

    [Fact]
    public void RegisterAndLookup_NormalizesSlashesAndCase()
    {
        var registry = new VirtualAssetRegistry();
        const string filePath = "D:/Cache/fisharia_Abigail.png";
        string virtualName = registry.RegisterFile(filePath);

        // SMAPI 在 Windows 上可能将请求路径规范化为反斜杠或不同大小写
        string backslashVariant = virtualName.Replace('/', '\\').ToUpperInvariant();
        bool found = registry.TryGetFilePath(backslashVariant, out string resolvedPath);

        Assert.True(found);
        Assert.Equal(filePath, resolvedPath);
    }

    [Fact]
    public void MarkFileCorrupted_LogsOnlyOnceAndBlocksSubsequentValidation()
    {
        var registry = new VirtualAssetRegistry();
        const string badPng = "D:/Broken/corrupt.png";
        int logCount = 0;

        Assert.True(registry.IsValidPngFile(badPng, _ => true));

        registry.MarkFileCorrupted(badPng, "损坏警告1", _ => logCount++);
        registry.MarkFileCorrupted(badPng, "损坏警告2", _ => logCount++);

        Assert.Equal(1, logCount);
        Assert.False(registry.IsValidPngFile(badPng, _ => true));
        Assert.False(registry.IsValidPngFile("D:/Broken/not_png.xnb", _ => true));
    }
}
