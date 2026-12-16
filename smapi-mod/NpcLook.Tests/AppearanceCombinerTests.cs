using System.Text.Json;
using SdvModManager.NpcLook.Core;
using SdvModManager.NpcLook.Models;
using StardewValley.GameData.Characters;
using Xunit;

namespace SdvModManager.NpcLook.Tests;

/// <summary>
/// 外观变体两两组合、约束合并、具体度排序、海岛常服自兜底与幂等插入单元测试。
/// </summary>
public sealed class AppearanceCombinerTests
{
    private static LooksDocument LoadFixtureLooks()
    {
        string fixturePath = Path.Combine(AppContext.BaseDirectory, "Fixtures", "looks.json");
        string json = File.ReadAllText(fixturePath);
        var doc = JsonSerializer.Deserialize<LooksDocument>(json, new JsonSerializerOptions
        {
            PropertyNameCaseInsensitive = true
        });
        Assert.NotNull(doc);
        return doc!;
    }

    [Fact]
    public void BuildEntries_WhenBothDefault_ReturnsEmptyAndDoesNotTouchNpc()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();

        var entriesNull = AppearanceCombiner.BuildEntries(
            "Abigail", looks.Npcs["Abigail"], choice: null, registry, fileExistsOverride: _ => true);
        var entriesBothNull = AppearanceCombiner.BuildEntries(
            "Abigail", looks.Npcs["Abigail"], new NpcChoice { Portrait = null, Sprite = null }, registry, fileExistsOverride: _ => true);

        Assert.Empty(entriesNull);
        Assert.Empty(entriesBothNull);
    }

    [Fact]
    public void BuildEntries_AbigailXnbConvertedPng_CombinesWinterBeachAndFallbackInOrder()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();
        var choice = new NpcChoice { Portrait = "nexus:21356", Sprite = null };

        List<GeneratedAppearanceEntry> entries = AppearanceCombiner.BuildEntries(
            "Abigail",
            looks.Npcs["Abigail"],
            choice,
            registry,
            minExistingPrecedence: -10,
            fileExistsOverride: _ => true);

        // 冬装 × 冬装、海滩 × 海滩、冬装 × 常服、常服 × 冬装、常服 × 常服
        Assert.NotEmpty(entries);

        // 第一条必须是具体季节或海滩装（SpecificityScore = 1），最后一条是无条件常服兜底（SpecificityScore = 0）
        Assert.Equal("SdvModManager.NpcLook_0", entries[0].Id);
        Assert.True(entries[0].SpecificityScore >= entries[^1].SpecificityScore);
        Assert.Equal(0, entries[^1].SpecificityScore);
        Assert.Null(entries[^1].Season);
        Assert.False(entries[^1].IsIslandAttire);

        // 所有 Precedence 必须严格递增，且全部小于原有最小 Precedence (-10)
        for (int i = 0; i < entries.Count; i++)
        {
            Assert.True(entries[i].Precedence < -10);
            if (i > 0)
            {
                Assert.True(entries[i - 1].Precedence < entries[i].Precedence);
            }
        }

        // 虚拟资产已注册且指向 Fisharia cache PNG
        Assert.NotNull(entries[0].Portrait);
        Assert.StartsWith(VirtualAssetRegistry.VirtualAssetPrefix, entries[0].Portrait);
        Assert.True(registry.TryGetFilePath(entries[0].Portrait!, out string mappedPath));
        Assert.Contains("fisharia_Abigail", mappedPath);
    }

    [Fact]
    public void BuildEntries_JasThreeOptionsWithoutBeach_SynthesizesOwnNormalAsIslandFallback()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();
        // Jas 的三套方案均无显式海滩装变体；测试切到第三套 vanilla 或第二套 nexus:21356 时，
        // 必须在 IsIslandAttire=true 时回退到这一套自己的常服，不能漏给后续其他美化包。
        var choice = new NpcChoice { Portrait = "nexus:21356", Sprite = null };

        List<GeneratedAppearanceEntry> entries = AppearanceCombiner.BuildEntries(
            "Jas",
            looks.Npcs["Jas"],
            choice,
            registry,
            fileExistsOverride: _ => true);

        string expectedNormalVirtual = VirtualAssetRegistry.ComputeVirtualAssetName(
            "D:/MockMods/SdvModManager.NpcLook/cache/fisharia_Jas.png");

        GeneratedAppearanceEntry? islandFallback = entries.SingleOrDefault(e => e.IsIslandAttire);
        Assert.NotNull(islandFallback);
        Assert.Equal(expectedNormalVirtual, islandFallback!.Portrait);
        Assert.Null(islandFallback.Season);
        Assert.True(islandFallback.Indoors);
        Assert.True(islandFallback.Outdoors);
    }

    [Fact]
    public void BuildEntries_AlissaDirectAssetReferences_PreservesAssetNamesAndMergesGsqConditions()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();
        // Alissa 立绘选 nexus:alissa-nyapu（含冬季室外 + !IS_EVENT），行走图默认 nexus:alissa-base（含冬季 + DAY_OF_WEEK Friday）
        var choice = new NpcChoice { Portrait = "nexus:alissa-nyapu", Sprite = null };

        List<GeneratedAppearanceEntry> entries = AppearanceCombiner.BuildEntries(
            "Alissa",
            looks.Npcs["Alissa"],
            choice,
            registry,
            fileExistsOverride: _ => true);

        // 最具体的一条应当是：Winter + 仅室外 (Indoors=false, Outdoors=true) + "!IS_EVENT, DAY_OF_WEEK Friday"
        // 具体度得分 = Season(1) + OutdoorOnly(1) + 2 条 GSQ(2) = 4
        GeneratedAppearanceEntry top = entries[0];
        Assert.Equal(4, top.SpecificityScore);
        Assert.Equal(LookSeason.Winter, top.Season);
        Assert.False(top.Indoors);
        Assert.True(top.Outdoors);
        Assert.Equal("!IS_EVENT, DAY_OF_WEEK Friday", top.Condition);
        Assert.Equal("Mods/Nyapu.Alissa/Portraits/Winter_Outdoor", top.Portrait);
        Assert.Equal("Characters/Alissa_Winter", top.Sprite);
    }

    [Fact]
    public void BuildEntries_WizardSeparatePortraitAndSprite_MergesConstraintsAndDropsConflicts()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();
        // Wizard 立绘选 nexus:21356（含 4 心好感条件），行走图选 nexus:30139（含冬雪室外、室内便服、常服）
        var choice = new NpcChoice { Portrait = "nexus:21356", Sprite = "nexus:30139" };

        List<GeneratedAppearanceEntry> entries = AppearanceCombiner.BuildEntries(
            "Wizard",
            looks.Npcs["Wizard"],
            choice,
            registry,
            fileExistsOverride: _ => true);

        // 最具体组合：4 心好感立绘 × 冬雪室外斗篷行走图
        // 约束数：Winter(1) + 仅室外(1) + GSQ 2条(2) = 4
        GeneratedAppearanceEntry mostSpecific = entries[0];
        Assert.Equal(4, mostSpecific.SpecificityScore);
        Assert.Equal(LookSeason.Winter, mostSpecific.Season);
        Assert.False(mostSpecific.Indoors);
        Assert.True(mostSpecific.Outdoors);
        Assert.Equal("PLAYER_HEARTS Current Wizard 4, WEATHER Here Snow", mostSpecific.Condition);

        // 验证存在仅室内组合（Indoors=true, Outdoors=false）
        Assert.Contains(entries, e => e.Indoors && !e.Outdoors);

        // 验证分数严格单调不增
        for (int i = 1; i < entries.Count; i++)
        {
            Assert.True(entries[i - 1].SpecificityScore >= entries[i].SpecificityScore);
        }
    }

    [Fact]
    public void BuildEntries_MissingVariantFile_SkipsVariantLogsOnceAndKeepsFallback()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();
        var logs = new List<string>();
        var choice = new NpcChoice { Portrait = "nexus:1839", Sprite = null };

        // 仅模拟立绘 OhoDavi 冬装 PNG 单个文件缺失，其余文件正常
        bool FileFilter(string path) => !path.EndsWith("/Abigail/Abigail_Winter.png", StringComparison.OrdinalIgnoreCase);

        List<GeneratedAppearanceEntry> firstRun = AppearanceCombiner.BuildEntries(
            "Abigail", looks.Npcs["Abigail"], choice, registry, fileExistsOverride: FileFilter, logWarn: logs.Add);
        List<GeneratedAppearanceEntry> secondRun = AppearanceCombiner.BuildEntries(
            "Abigail", looks.Npcs["Abigail"], choice, registry, fileExistsOverride: FileFilter, logWarn: logs.Add);

        Assert.Single(logs); // 缺失文件只记一次日志
        Assert.NotEmpty(firstRun);
        Assert.Equal(firstRun.Count, secondRun.Count);

        // 立绘侧不再出现缺失的 Abigail_Winter.png 虚拟资产
        string missingVirtual = VirtualAssetRegistry.ComputeVirtualAssetName(
            "D:/MockMods/OhoDavi/assets/Abigail/Abigail_Winter.png");
        Assert.DoesNotContain(firstRun, e => e.Portrait == missingVirtual);
    }

    [Fact]
    public void ApplyToCharacterData_InsertsBeforeOtherModsAndCleansUpOnResetToDefault()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();

        var charData = new CharacterData
        {
            Appearance = new List<CharacterAppearanceData>
            {
                new() { Id = "OtherMod.Entry1", Precedence = -5, Portrait = "Portraits/Abigail_Other" }
            }
        };

        // 1. 设为非默认：插入在最前面，原有条目保留在末尾
        AppearanceCombiner.ApplyToCharacterData(
            "Abigail",
            charData,
            looks.Npcs["Abigail"],
            new NpcChoice { Portrait = "nexus:21356", Sprite = null },
            registry,
            fileExistsOverride: _ => true);

        Assert.True(charData.Appearance.Count > 1);
        Assert.StartsWith("SdvModManager.NpcLook_", charData.Appearance[0].Id);
        Assert.Equal("OtherMod.Entry1", charData.Appearance[^1].Id);
        Assert.True(charData.Appearance[^2].Precedence < -5);

        // 2. 切回默认：清除所有 SdvModManager.NpcLook_* 条目，仅剩原有条目
        AppearanceCombiner.ApplyToCharacterData(
            "Abigail",
            charData,
            looks.Npcs["Abigail"],
            new NpcChoice { Portrait = null, Sprite = null },
            registry,
            fileExistsOverride: _ => true);

        Assert.Single(charData.Appearance);
        Assert.Equal("OtherMod.Entry1", charData.Appearance[0].Id);
    }

    [Fact]
    public void TryNormalizeGsqClauses_PreservesQuotedCommasDeduplicatesAndRejectsFalse()
    {
        bool ok = AppearanceCombiner.TryNormalizeGsqClauses(
            "TRUE, PLAYER_HAS_MAIL Current \"mail_a,mail_b\", WEATHER Here Rain, WEATHER Here Rain",
            out List<string> clauses);

        Assert.True(ok);
        Assert.Equal(2, clauses.Count);
        Assert.Equal("PLAYER_HAS_MAIL Current \"mail_a,mail_b\"", clauses[0]);
        Assert.Equal("WEATHER Here Rain", clauses[1]);

        bool shouldReject = AppearanceCombiner.TryNormalizeGsqClauses("WEATHER Here Sun, FALSE", out _);
        Assert.False(shouldReject);
    }

    [Fact]
    public void BuildEntries_UninstalledOptionId_SafelyFallsBackWithoutThrowing()
    {
        LooksDocument looks = LoadFixtureLooks();
        var registry = new VirtualAssetRegistry();
        var warnings = new List<string>();

        // 两个显式选中的方案都已被卸载时，回退后两侧均为默认，模组不插手且仅记一次日志
        var entries = AppearanceCombiner.BuildEntries(
            "Abigail",
            looks.Npcs["Abigail"],
            new NpcChoice { Portrait = "nexus:removed-mod", Sprite = null },
            registry,
            fileExistsOverride: _ => true,
            logWarn: warnings.Add);

        Assert.Empty(entries);
        Assert.Single(warnings);
    }
}
