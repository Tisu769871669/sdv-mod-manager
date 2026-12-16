using System.Text.Json;
using SdvModManager.NpcLook.Core;
using SdvModManager.NpcLook.Models;
using Xunit;

namespace SdvModManager.NpcLook.Tests;

/// <summary>
/// 整套切换（LinkPortraitAndSprite=true）与独立切换（LinkPortraitAndSprite=false）循环及 HUD 文案测试。
/// </summary>
public sealed class LookCycleHelperTests
{
    private static LooksDocument LoadFixtureLooks()
    {
        string fixturePath = Path.Combine(AppContext.BaseDirectory, "Fixtures", "looks.json");
        return JsonSerializer.Deserialize<LooksDocument>(
            File.ReadAllText(fixturePath),
            new JsonSerializerOptions { PropertyNameCaseInsensitive = true })!;
    }

    [Fact]
    public void CycleLinkedSet_UnionOptionsAndFormatsMissingSideHudCorrectly()
    {
        LooksDocument looks = LoadFixtureLooks();
        NpcLookEntry abigail = looks.Npcs["Abigail"];

        // Abigail 候选套并集：[nexus:1839(仅立绘), nexus:21356(仅立绘), vanilla(仅行走图)] -> 共 3 套 + 默认 = 4 槽位
        List<CandidateSet> sets = LookCycleHelper.BuildCandidateSets(abigail);
        Assert.Equal(3, sets.Count);

        // 从默认（1/4）按第 1 次切到 nexus:1839（2/4）：只有立绘，行走图保持默认
        LookCycleResult step1 = LookCycleHelper.CycleLinkedSet("Abigail", abigail, currentChoice: null);
        Assert.True(step1.Changed);
        Assert.Equal("nexus:1839", step1.PortraitOptionId);
        Assert.Null(step1.SpriteOptionId);
        Assert.Equal("阿比盖尔：OhoDavi 二次元立绘（只有立绘，行走图保持默认）2/4", step1.HudMessage);

        // 按第 2 次切到 nexus:21356（3/4）
        LookCycleResult step2 = LookCycleHelper.CycleLinkedSet(
            "Abigail", abigail, new NpcChoice { Portrait = step1.PortraitOptionId, Sprite = step1.SpriteOptionId });
        Assert.Equal("nexus:21356", step2.PortraitOptionId);
        Assert.Null(step2.SpriteOptionId);
        Assert.Equal("阿比盖尔：Fisharia 二次元（只有立绘，行走图保持默认）3/4", step2.HudMessage);

        // 按第 3 次切到 vanilla（4/4）：只有行走图，立绘保持默认
        LookCycleResult step3 = LookCycleHelper.CycleLinkedSet(
            "Abigail", abigail, new NpcChoice { Portrait = step2.PortraitOptionId, Sprite = step2.SpriteOptionId });
        Assert.Null(step3.PortraitOptionId);
        Assert.Equal("vanilla", step3.SpriteOptionId);
        Assert.Equal("阿比盖尔：原版行走图（只有行走图，立绘保持默认）4/4", step3.HudMessage);

        // 按第 4 次循环回到默认（1/4）
        LookCycleResult step4 = LookCycleHelper.CycleLinkedSet(
            "Abigail", abigail, new NpcChoice { Portrait = step3.PortraitOptionId, Sprite = step3.SpriteOptionId });
        Assert.Null(step4.PortraitOptionId);
        Assert.Null(step4.SpriteOptionId);
        Assert.Equal("阿比盖尔：默认 1/4", step4.HudMessage);
    }

    [Fact]
    public void CycleSingleSlot_PreservesOtherSlotAndAppendsPortraitureHintWhenManaged()
    {
        LooksDocument looks = LoadFixtureLooks();

        // 1. Abigail 分开切立绘（原契约示例格式）
        NpcLookEntry abigail = looks.Npcs["Abigail"];
        var initialWizard = new NpcChoice { Portrait = null, Sprite = "nexus:30139" };

        LookCycleResult abigailStep1 = LookCycleHelper.CycleSingleSlot(
            "Abigail", abigail, new NpcChoice { Portrait = "nexus:1839", Sprite = "vanilla" }, LookSlotKind.Portrait);
        Assert.Equal("nexus:21356", abigailStep1.PortraitOptionId);
        Assert.Equal("vanilla", abigailStep1.SpriteOptionId); // 行走图选择不受影响
        Assert.Equal("阿比盖尔 · 立绘：Fisharia 二次元（3/3）", abigailStep1.HudMessage);

        // 2. Wizard 单独切立绘保留已选行走图
        LookCycleResult wizardStep = LookCycleHelper.CycleSingleSlot(
            "Wizard", looks.Npcs["Wizard"], initialWizard, LookSlotKind.Portrait);
        Assert.Equal("nexus:1839", wizardStep.PortraitOptionId);
        Assert.Equal("nexus:30139", wizardStep.SpriteOptionId);

        // 3. Jas portraitureManaged = true 时切立绘追加 Portraiture 提示
        LookCycleResult jasStep = LookCycleHelper.CycleSingleSlot(
            "Jas", looks.Npcs["Jas"], currentChoice: null, LookSlotKind.Portrait);
        Assert.Contains("对话立绘由 Portraiture 接管", jasStep.HudMessage);
    }
}
