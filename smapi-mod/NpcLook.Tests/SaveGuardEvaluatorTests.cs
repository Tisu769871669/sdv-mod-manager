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

    [Fact]
    public void SaveGuardDocument_DefaultVersion_IsZero()
    {
        var doc = new SaveGuardDocument();
        Assert.Equal(0, doc.Version);
    }

    [Fact]
    public void FileReaderAndEvaluator_MissingFile_AllowsWithoutException()
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-missing-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string missingPath = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);
            var warnings = new List<string>();

            SaveGuardDocument? doc = SaveGuardFileReader.TryLoad(missingPath, warnings.Add);
            Assert.Null(doc);
            Assert.Empty(warnings);

            SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
                doc,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);

            Assert.False(res.ShouldPrompt);
            Assert.False(res.HasMissingMods);
            Assert.False(res.HasProfileMismatch);
            Assert.Equal("no_document", res.SkipReason);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }

    [Theory]
    [InlineData("")]
    [InlineData("   \r\n\t  ")]
    [InlineData("\uFEFF")]
    public void FileReaderAndEvaluator_EmptyFile_AllowsWithoutException(string content)
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-empty-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string path = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);
            File.WriteAllText(path, content);

            var warnings = new List<string>();
            SaveGuardDocument? doc = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.Null(doc);
            Assert.Single(warnings);

            SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
                doc,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);

            Assert.False(res.ShouldPrompt);
            Assert.Equal("no_document", res.SkipReason);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }

    [Theory]
    [InlineData("{ broken json")]
    [InlineData("null")]
    [InlineData("[]")]
    [InlineData("123")]
    [InlineData("\"just a string\"")]
    [InlineData("{\"version\": \"1\"}")]
    [InlineData("{\"version\": null}")]
    [InlineData("{\"version\": 1, \"saves\": \"not-an-object\"}")]
    public void FileReaderAndEvaluator_CorruptedJson_AllowsWithoutException(string rawJson)
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-badjson-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string path = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);
            File.WriteAllText(path, rawJson);

            var warnings = new List<string>();
            SaveGuardDocument? doc = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.Null(doc);
            Assert.Single(warnings);

            SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
                doc,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);

            Assert.False(res.ShouldPrompt);
            Assert.Equal("no_document", res.SkipReason);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }

    [Theory]
    [InlineData(0)]
    [InlineData(3)]
    [InlineData(99)]
    [InlineData(-1)]
    public void FileReaderAndEvaluator_UnsupportedVersion_AllowsWithoutException(int version)
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-ver-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string path = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);
            File.WriteAllText(path, $$"""
            {
              "version": {{version}},
              "saves": {
                "太阳_413137557": {
                  "saveFolder": "太阳_413137557",
                  "farmName": "太阳",
                  "usedMods": [
                    {
                      "suiteKey": "nexus:3753",
                      "displayName": "SVE",
                      "requiredUniqueIds": ["FlashShifter.StardewValleyExpandedCP"]
                    }
                  ]
                }
              }
            }
            """);

            var warnings = new List<string>();
            SaveGuardDocument? loaded = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.Null(loaded);
            Assert.Single(warnings);
            Assert.Contains(version.ToString(), warnings[0]);

            // 读取结果为 null 时评估放行
            SaveGuardCheckResult resFromLoad = SaveGuardEvaluator.Evaluate(
                loaded,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);
            Assert.False(resFromLoad.ShouldPrompt);
            Assert.Equal("no_document", resFromLoad.SkipReason);

            // 直接传入不支持版本的文档对象时，评估器同样放行
            SaveGuardDocument directDoc = CreateSampleDocument();
            directDoc.Version = version;
            SaveGuardCheckResult resDirect = SaveGuardEvaluator.Evaluate(
                directDoc,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);
            Assert.False(resDirect.ShouldPrompt);
            Assert.Equal("unsupported_version", resDirect.SkipReason);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }

    [Fact]
    public void FileReaderAndEvaluator_MissingVersionField_TreatedAsUnsupportedAndAllows()
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-nover-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string path = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);
            File.WriteAllText(path, """
            {
              "activeProfileId": "prof_other",
              "saves": {
                "太阳_413137557": {
                  "saveFolder": "太阳_413137557",
                  "farmName": "太阳",
                  "boundProfileIds": ["prof_sve"],
                  "usedMods": [
                    {
                      "suiteKey": "nexus:3753",
                      "displayName": "SVE",
                      "requiredUniqueIds": ["FlashShifter.StardewValleyExpandedCP"]
                    }
                  ]
                }
              }
            }
            """);

            var warnings = new List<string>();
            SaveGuardDocument? loaded = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.Null(loaded);
            Assert.Single(warnings);
            Assert.Contains("0", warnings[0]);

            SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
                loaded,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);
            Assert.False(res.ShouldPrompt);
            Assert.Equal("no_document", res.SkipReason);

            // 内存构造时未显式赋值 Version，默认 0 同样放行
            var rawDoc = new SaveGuardDocument
            {
                Saves = CreateSampleDocument().Saves
            };
            SaveGuardCheckResult directRes = SaveGuardEvaluator.Evaluate(
                rawDoc,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);
            Assert.False(directRes.ShouldPrompt);
            Assert.Equal("unsupported_version", directRes.SkipReason);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }

    [Fact]
    public void FileReaderAndEvaluator_UnknownFields_DoesNotThrowAndAllows()
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-unknown-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string path = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);

            // 1. 合法 v1/v2 文档在顶层、存档级、模组级均携带未知字段时，容错解析不抛异常，且正常评估放行
            File.WriteAllText(path, """
            {
              "version": 2,
              "futureFlag": true,
              "futureMeta": { "nested": [1, 2, 3] },
              "activeProfileId": "prof_sve",
              "activeProfileName": "SVE 方案",
              "saves": {
                "太阳_413137557": {
                  "saveFolder": "太阳_413137557",
                  "farmName": "太阳",
                  "boundProfileIds": ["prof_sve"],
                  "unknownSaveNumeric": 42,
                  "usedMods": [
                    {
                      "suiteKey": "nexus:3753",
                      "displayName": "Stardew Valley Expanded",
                      "requiredUniqueIds": ["FlashShifter.StardewValleyExpandedCP"],
                      "unknownModInfo": { "extra": "ok" }
                    }
                  ]
                }
              }
            }
            """);

            var warnings = new List<string>();
            SaveGuardDocument? loaded = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.NotNull(loaded);
            Assert.Empty(warnings);
            Assert.NotNull(loaded!.ExtensionData);
            Assert.True(loaded.ExtensionData!.ContainsKey("futureFlag"));

            SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
                loaded,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: uid => string.Equals(uid, "FlashShifter.StardewValleyExpandedCP", StringComparison.OrdinalIgnoreCase));
            Assert.False(res.ShouldPrompt);
            Assert.Equal("all_clean", res.SkipReason);

            // 2. 仅包含未知字段（缺少 version）时按版本不支持放行
            File.WriteAllText(path, """{ "foo": "bar", "nested": { "a": 1 } }""");
            SaveGuardDocument? unknownOnly = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.Null(unknownOnly);
            Assert.Single(warnings);

            SaveGuardCheckResult resUnknownOnly = SaveGuardEvaluator.Evaluate(
                unknownOnly,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);
            Assert.False(resUnknownOnly.ShouldPrompt);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }

    [Fact]
    public void FileReaderAndEvaluator_MissingOrNullRequiredUniqueIds_Allows_WhileExplicitEmptyArrayBlocks()
    {
        string tempDir = Path.Combine(Path.GetTempPath(), $"sdv-sg-requids-{Guid.NewGuid():N}");
        Directory.CreateDirectory(tempDir);
        try
        {
            string path = Path.Combine(tempDir, SaveGuardFileReader.DefaultFileName);

            // 1. 缺失 requiredUniqueIds、显式 null、以及仅含空白项数组，都应按拿不准放行
            File.WriteAllText(path, """
            {
              "version": 1,
              "saves": {
                "太阳_413137557": {
                  "saveFolder": "太阳_413137557",
                  "farmName": "太阳",
                  "usedMods": [
                    {
                      "suiteKey": "nexus:1001",
                      "displayName": "缺字段模组"
                    },
                    {
                      "suiteKey": "nexus:1002",
                      "displayName": "空值模组",
                      "requiredUniqueIds": null
                    },
                    {
                      "suiteKey": "nexus:1003",
                      "displayName": "纯空白项模组",
                      "requiredUniqueIds": ["", "   "]
                    }
                  ]
                }
              }
            }
            """);

            var warnings = new List<string>();
            SaveGuardDocument? loaded = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.NotNull(loaded);
            Assert.Empty(warnings);

            Assert.True(loaded!.TryResolveSave("太阳_413137557", out SaveGuardSaveExpectation saveExp));
            Assert.Null(saveExp.UsedMods[0].RequiredUniqueIds);
            Assert.Null(saveExp.UsedMods[1].RequiredUniqueIds);

            SaveGuardCheckResult allowRes = SaveGuardEvaluator.Evaluate(
                loaded,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => false);
            Assert.False(allowRes.ShouldPrompt);
            Assert.False(allowRes.HasMissingMods);
            Assert.Empty(allowRes.MissingMods);
            Assert.Equal("all_clean", allowRes.SkipReason);

            // 2. 显式写入空数组 [] 时，仍按「已从本地卸载」语义拦截提示
            File.WriteAllText(path, """
            {
              "version": 1,
              "saves": {
                "太阳_413137557": {
                  "saveFolder": "太阳_413137557",
                  "farmName": "太阳",
                  "usedMods": [
                    {
                      "suiteKey": "uninstalled:Selph.Aquaponics",
                      "displayName": "Fish Pond Aquaponics（已卸载）",
                      "requiredUniqueIds": [],
                      "categories": ["buildings"]
                    }
                  ]
                }
              }
            }
            """);

            SaveGuardDocument? explicitEmptyDoc = SaveGuardFileReader.TryLoad(path, warnings.Add);
            Assert.NotNull(explicitEmptyDoc);
            Assert.Empty(warnings);

            SaveGuardCheckResult blockRes = SaveGuardEvaluator.Evaluate(
                explicitEmptyDoc,
                "太阳_413137557",
                enableSaveGuard: true,
                isModLoaded: _ => true);
            Assert.True(blockRes.ShouldPrompt);
            Assert.True(blockRes.HasMissingMods);
            Assert.Single(blockRes.MissingMods);
            Assert.Contains("(已从本地卸载)", blockRes.MissingMods[0].MissingUniqueIds);
        }
        finally
        {
            Directory.Delete(tempDir, recursive: true);
        }
    }

    [Theory]
    [InlineData("太阳_413137557")]
    [InlineData(null)]
    [InlineData("")]
    public void Evaluator_MultiplayerFarmhand_AlwaysAllowsWithoutException(string? saveFolder)
    {
        SaveGuardDocument doc = CreateSampleDocument(
            activeProfileId: "prof_mismatch",
            activeProfileName: "不一致方案");

        // 即使存档在清单中、所有模组都未加载、且玩法方案不一致，联机副机也必须直接放行
        SaveGuardCheckResult res = SaveGuardEvaluator.Evaluate(
            doc,
            saveFolder,
            enableSaveGuard: true,
            isModLoaded: _ => false,
            isMainPlayer: false);

        Assert.False(res.ShouldPrompt);
        Assert.False(res.HasMissingMods);
        Assert.False(res.HasProfileMismatch);
        Assert.Empty(res.MissingMods);
        Assert.Equal("not_main_player", res.SkipReason);
    }

    [Fact]
    public void SessionTracker_DismissPendingPrompt_ClearsPromptAndPreventsRetries()
    {
        SaveGuardDocument doc = CreateSampleDocument();
        SaveGuardCheckResult badResult = SaveGuardEvaluator.Evaluate(doc, "太阳_413137557", true, _ => false);

        var tracker = new SaveGuardSessionTracker();
        tracker.OnSaveEvaluated(badResult);
        Assert.True(tracker.PendingPrompt);

        tracker.DismissPendingPrompt();
        Assert.False(tracker.PendingPrompt);
        Assert.False(tracker.ContinuedWithRisk);
        Assert.False(tracker.TryConsumePreSleepHudReminder(2300, "Sleep", out _));
    }
}
