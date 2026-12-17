using SdvModManager.NpcLook.Core;
using SdvModManager.NpcLook.Models;
using Xunit;

namespace SdvModManager.NpcLook.Tests;

/// <summary>
/// 针对进存档保护纯逻辑模块（<see cref="SaveGuardFileReader"/>、<see cref="SaveGuardEvaluator"/>、<see cref="SaveGuardSessionTracker"/>）的 xUnit 单元测试。
/// </summary>
public sealed class SaveGuardEvaluatorTests
{
    private static SaveGuardDocument CreateSampleDocument(
        string? activeProfileId = "prof_sve",
        string? activeProfileName = "SVE 大型扩展档",
        bool bisectActive = false)
    {
        return new SaveGuardDocument
        {
            Version = 1,
            GeneratedAt = "2026-12-17T03:00:00Z",
            BisectActive = bisectActive,
            ActiveProfileId = activeProfileId,
            ActiveProfileName = activeProfileName,
            Saves = new Dictionary<string, SaveGuardSaveExpectation>
            {
                ["太阳_413137557"] = new SaveGuardSaveExpectation
                {
                    SaveFolder = "太阳_413137557",
                    FarmName = "太阳",
                    FarmerName = "阿太阳",
                    BoundProfileIds = new List<string> { "prof_sve" },
                    BoundProfileNames = new List<string> { "SVE 大型扩展档" },
                    UsedMods = new List<SaveGuardModExpectation>
                    {
                        new()
                        {
                            SuiteKey = "nexus:3753",
                            DisplayName = "Stardew Valley Expanded",
                            RequiredUniqueIds = new List<string>
                            {
                                "FlashShifter.StardewValleyExpandedCP",
                                "FlashShifter.SVECode"
                            },
                            Categories = new List<string> { "npcs", "items", "locations", "buildings" },
                            SummaryZh = "新增角色：索菲娅 等 33 人；新增 409 种物品；新增地点 128 处",
                            ConsequenceZh = "缺少该模组时，存档里的自定义物品、建筑与地图内容在睡觉存档后可能永久丢失",
                            SaveEvidenceZh = "存档中含 58 处地点、14 位角色、3 座建筑"
                        },
                        new()
                        {
                            SuiteKey = "nexus:2885",
                            DisplayName = "Wear More Rings",
                            RequiredUniqueIds = new List<string> { "bcmpinc.WearMoreRings" },
                            Categories = new List<string> { "other" },
                            SummaryZh = "额外戒指槽位",
                            ConsequenceZh = "多出来的戒指栏里戴着的戒指可能会消失或拿不下来"
                        }
                    }
                },
                ["自由_100000001"] = new SaveGuardSaveExpectation
                {
                    SaveFolder = "自由_100000001",
                    FarmName = "自由",
                    FarmerName = "小星",
                    BoundProfileIds = new List<string>(),
                    BoundProfileNames = new List<string>(),
                    UsedMods = new List<SaveGuardModExpectation>
                    {
                        new()
                        {
                            SuiteKey = "nexus:3753",
                            DisplayName = "Stardew Valley Expanded",
                            RequiredUniqueIds = new List<string> { "FlashShifter.StardewValleyExpandedCP" },
                            Categories = new List<string> { "locations" }
                        }
                    }
                }
            }
        };
    }

    [Fact]
    public void AllModsLoaded_AndProfileMatches_ShouldNotPrompt()
    {
        SaveGuardDocument doc = CreateSampleDocument();
        var loaded = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "FlashShifter.StardewValleyExpandedCP",
            "FlashShifter.SVECode",
            "bcmpinc.WearMoreRings"
        };

        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            "太阳_413137557",
            enableSaveGuard: true,
            isModLoaded: loaded.Contains);

        Assert.False(res.ShouldPrompt);
        Assert.False(res.HasMissingMods);
        Assert.False(res.HasProfileMismatch);
        Assert.Equal("all_clean", res.SkipReason);
    }

    [Fact]
    public void UnboundSave_WhenAllModsLoaded_NeverReportsProfileMismatch()
    {
        SaveGuardDocument doc = CreateSampleDocument(activeProfileId: null, activeProfileName: null);

        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            "自由_100000001",
            enableSaveGuard: true,
            isModLoaded: uid => string.Equals(uid, "FlashShifter.StardewValleyExpandedCP", StringComparison.OrdinalIgnoreCase));

        Assert.False(res.ShouldPrompt);
        Assert.False(res.HasProfileMismatch);
    }

    [Fact]
    public void MissingMultiComponentSuite_DetectsMissingAndBuildsChineseExplanation()
    {
        SaveGuardDocument doc = CreateSampleDocument();
        // 模拟 SVE 的 CP 主包被停用，仅剩 SVECode 和 WearMoreRings
        var loaded = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "FlashShifter.SVECode",
            "bcmpinc.WearMoreRings"
        };

        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            "太阳_413137557",
            enableSaveGuard: true,
            isModLoaded: loaded.Contains);

        Assert.True(res.ShouldPrompt);
        Assert.True(res.HasMissingMods);
        Assert.False(res.HasProfileMismatch);
        Assert.Single(res.MissingMods);
        Assert.Equal("Stardew Valley Expanded", res.MissingMods[0].DisplayName);
        Assert.Contains("FlashShifter.StardewValleyExpandedCP", res.MissingMods[0].MissingUniqueIds);
        Assert.DoesNotContain("多了", res.BuildDialogTitle());
        Assert.Contains("少了 1 个用到的模组", res.BuildDialogTitle());
        Assert.Contains("Stardew Valley Expanded", res.BuildPreSleepHudMessage());
    }

    [Fact]
    public void UninstalledMod_WithEmptyRequiredUniqueIds_IsReportedAsMissing()
    {
        SaveGuardDocument doc = CreateSampleDocument();
        doc.Saves["太阳_413137557"].UsedMods.Add(new SaveGuardModExpectation
        {
            SuiteKey = "uninstalled:Selph.Aquaponics",
            DisplayName = "Fish Pond Aquaponics（已卸载）",
            RequiredUniqueIds = new List<string>(),
            Categories = new List<string> { "buildings" }
        });

        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            "太阳_413137557",
            enableSaveGuard: true,
            isModLoaded: _ => true);

        Assert.True(res.ShouldPrompt);
        Assert.Single(res.MissingMods);
        Assert.Equal("Fish Pond Aquaponics（已卸载）", res.MissingMods[0].DisplayName);
        Assert.Contains("自定义建筑", res.MissingMods[0].ConsequenceZh);
    }

    [Fact]
    public void ProfileMismatchOnly_PromptsWithBoundAndActiveProfileNames()
    {
        SaveGuardDocument doc = CreateSampleDocument(
            activeProfileId: "prof_light",
            activeProfileName: "轻量美化方案");

        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            "太阳_413137557",
            enableSaveGuard: true,
            isModLoaded: _ => true);

        Assert.True(res.ShouldPrompt);
        Assert.False(res.HasMissingMods);
        Assert.True(res.HasProfileMismatch);
        Assert.True(res.IsProfileMismatchOnly);
        Assert.Equal("SVE 大型扩展档", res.BoundProfileNamesDisplay);
        Assert.Equal("轻量美化方案", res.ActiveProfileNameDisplay);
        string summary = string.Join("\n", res.BuildDialogSummaryLines());
        Assert.Contains("方案不一致", summary);
        Assert.Contains("都已加载", summary);
        Assert.DoesNotContain("缺失的内容可能会永久消失", summary);
        Assert.Contains("提醒", res.BuildDialogTitle());
        Assert.Contains("轻量美化方案", res.BuildPreSleepHudMessage());
    }

    [Fact]
    public void BothMissingModsAndProfileMismatch_ReportsCombinedWarning()
    {
        SaveGuardDocument doc = CreateSampleDocument(
            activeProfileId: null,
            activeProfileName: null);

        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            "太阳_413137557",
            enableSaveGuard: true,
            isModLoaded: _ => false);

        Assert.True(res.ShouldPrompt);
        Assert.True(res.HasMissingMods);
        Assert.True(res.HasProfileMismatch);
        Assert.Equal(2, res.MissingMods.Count);
        Assert.Equal("未选玩法方案", res.ActiveProfileNameDisplay);
        Assert.Contains("且玩法方案不一致", res.BuildDialogTitle());
    }

    [Theory]
    [InlineData(false, false, "disabled_in_config")]
    [InlineData(true, true, "bisect_active")]
    public void DisabledConfigOrBisectActive_SkipsPrompt(bool enableConfig, bool bisectActive, string expectedReason)
    {
        SaveGuardDocument doc = CreateSampleDocument(bisectActive: bisectActive);

        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            "太阳_413137557",
            enableSaveGuard: enableConfig,
            isModLoaded: _ => false);

        Assert.False(res.ShouldPrompt);
        Assert.Equal(expectedReason, res.SkipReason);
    }

    [Fact]
    public void CaseInsensitiveSaveLookup_AndUnlistedSaveHandling()
    {
        SaveGuardDocument doc = new()
        {
            Version = 1,
            Saves = new Dictionary<string, SaveGuardSaveExpectation>
            {
                ["SVETest_123456"] = new SaveGuardSaveExpectation
                {
                    SaveFolder = "SVETest_123456",
                    FarmName = "测试",
                    UsedMods = new List<SaveGuardModExpectation>
                    {
                        new()
                        {
                            SuiteKey = "nexus:3753",
                            DisplayName = "SVE",
                            RequiredUniqueIds = new List<string> { "FlashShifter.StardewValleyExpandedCP" }
                        }
                    }
                }
            }
        };

        SaveGuardCheckResult hit = SaveGuardEvaluator.Evaluate(doc, "svetest_123456", true, _ => false);
        Assert.True(hit.ShouldPrompt);

        SaveGuardCheckResult unlisted = SaveGuardEvaluator.Evaluate(doc, "Unknown_999", true, _ => false);
        Assert.False(unlisted.ShouldPrompt);
        Assert.Equal("save_not_listed", unlisted.SkipReason);
    }

    [Fact]
    public void SessionTracker_ContinueAnyway_TriggersPreSleepHudOncePerDay_AndResetsOnTitle()
    {
        SaveGuardDocument doc = CreateSampleDocument();
        SaveGuardCheckResult badResult = SaveGuardEvaluator.Evaluate(doc, "太阳_413137557", true, _ => false);

        var tracker = new SaveGuardSessionTracker();
        tracker.OnSaveEvaluated(badResult);
        Assert.True(tracker.PendingPrompt);
        Assert.False(tracker.ContinuedWithRisk);

        // 未点继续玩之前不应弹睡前 HUD
        Assert.False(tracker.TryConsumePreSleepHudReminder(2300, "Sleep", out _));

        // 点击「我知道了，继续玩」后，白天正常走路不弹
        tracker.OnUserChoseContinueAnyway();
        Assert.False(tracker.PendingPrompt);
        Assert.True(tracker.ContinuedWithRisk);
        Assert.False(tracker.TryConsumePreSleepHudReminder(1400, null, out _));

        // 下午提前走到床铺弹出 Sleep 提问时立即提醒一次，且同一天再次靠近床铺或到 22:00 不重复弹
        Assert.True(tracker.TryConsumePreSleepHudReminder(1500, "Sleep", out string hud1));
        Assert.Contains("睡觉存档", hud1);
        Assert.False(tracker.TryConsumePreSleepHudReminder(1510, "Sleep", out _));
        Assert.False(tracker.TryConsumePreSleepHudReminder(2200, null, out _));
        Assert.False(tracker.TryConsumeSavingFallbackReminder(out _));

        // 第二天起床重置当日标记，晚上到达 22:00 正常触发一次夜晚提醒
        tracker.OnDayStarted();
        Assert.False(tracker.PreSleepRemindedToday);
        Assert.True(tracker.TryConsumePreSleepHudReminder(2200, null, out string hud2));
        Assert.Equal(hud1, hud2);

        // 返回标题画面彻底清空状态
        tracker.OnReturnedToTitle();
        Assert.Null(tracker.CurrentResult);
        Assert.False(tracker.PendingPrompt);
        Assert.False(tracker.ContinuedWithRisk);
    }

    [Fact]
    public void SessionTracker_ReturnToTitle_ClearsRiskAndNeverShowsHud()
    {
        SaveGuardDocument doc = CreateSampleDocument();
        SaveGuardCheckResult badResult = SaveGuardEvaluator.Evaluate(doc, "太阳_413137557", true, _ => false);

        var tracker = new SaveGuardSessionTracker();
        tracker.OnSaveEvaluated(badResult);
        tracker.OnUserChoseReturnToTitle();

        Assert.False(tracker.PendingPrompt);
        Assert.False(tracker.ContinuedWithRisk);
        Assert.False(tracker.TryConsumePreSleepHudReminder(2300, "Sleep", out _));
    }

    [Fact]
    public void FileReader_HandlesMissingValidJsoncAndCorruptedFilesGracefully()
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-test-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string path = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);

            // 1. 文件不存在返回 null 且不报警告
            var warnings = new List<string>();
            Assert.Null(SaveGuardFileReader.TryLoad(path, warnings.Add));
            Assert.Empty(warnings);

            // 2. 合法 JSON（含注释与尾逗号容错）
            File.WriteAllText(path, """
            {
              // 注释测试
              "version": 1,
              "activeProfileId": "p1",
              "saves": {
                "太阳_413137557": {
                  "saveFolder": "太阳_413137557",
                  "farmName": "太阳",
                  "usedMods": [],
                },
              },
            }
            """);
            SaveGuardDocument? loaded = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.NotNull(loaded);
            Assert.Equal("p1", loaded!.ActiveProfileId);
            Assert.True(loaded.TryResolveSave("太阳_413137557", out _));
            Assert.Empty(warnings);

            // 3. 损坏半写 JSON 不抛异常，记录警告并返回 null
            File.WriteAllText(path, "{ broken json");
            Assert.Null(SaveGuardFileReader.TryLoad(path, warnings.Add));
            Assert.Single(warnings);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }
}
