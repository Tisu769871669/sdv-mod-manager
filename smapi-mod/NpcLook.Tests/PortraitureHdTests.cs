using System.Reflection;
using SdvModManager.NpcLook.Core;
using SdvModManager.NpcLook.Framework;
using SdvModManager.NpcLook.Models;
using Xunit;

namespace SdvModManager.NpcLook.Tests;

/// <summary>
/// V1.5 高清立绘（Portraiture 桥接、空内存恢复防护、玩家 O 键保护、Harmony 串台修复、F6 高清轮换与契约兼容）单元测试。
/// </summary>
public sealed class PortraitureHdTests : IDisposable
{
    private readonly string _tempDir;

    public PortraitureHdTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), "SdvNpcLookHdTests_" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(_tempDir);
    }

    public void Dispose()
    {
        try
        {
            if (Directory.Exists(_tempDir))
            {
                Directory.Delete(_tempDir, recursive: true);
            }
        }
        catch
        {
            // 忽略临时目录清理异常
        }
    }

    private sealed class FakePortraitureRuntime : IPortraitureRuntime
    {
        public bool IsAvailable { get; set; } = true;
        public List<string> Folders { get; } = new() { "Vanilla", "PackA", "PackB", "PackC", "HDP" };
        public string ActiveFolder { get; set; } = "PackA";
        public Dictionary<string, string> MemoryPresets { get; } = new(StringComparer.Ordinal);
        public Dictionary<string, string> DiskPresets { get; } = new(StringComparer.Ordinal);
        public int ReloadFromDiskCallCount { get; private set; }
        public bool ReloadShouldSucceed { get; set; } = true;

        public IReadOnlyList<string> GetFolders() => Folders;
        public string? GetActiveFolderName() => ActiveFolder;
        public IReadOnlyDictionary<string, string> GetCurrentPresets() => new Dictionary<string, string>(MemoryPresets, StringComparer.Ordinal);
        public bool DiskConfigHasPresets() => DiskPresets.Count > 0;

        public bool TryReloadPresetsFromDisk()
        {
            ReloadFromDiskCallCount++;
            if (!ReloadShouldSucceed)
            {
                return false;
            }

            MemoryPresets.Clear();
            foreach (KeyValuePair<string, string> kvp in DiskPresets)
            {
                MemoryPresets[kvp.Key] = kvp.Value;
            }
            return true;
        }

        public bool TrySetPreset(string npcName, string? folder)
        {
            if (!IsAvailable)
            {
                return false;
            }

            MemoryPresets.Remove(npcName);
            if (!string.IsNullOrEmpty(folder))
            {
                MemoryPresets[npcName] = folder;
            }

            // 模拟 Portraiture setPreset 同步写回磁盘 config.json
            DiskPresets.Clear();
            foreach (KeyValuePair<string, string> kvp in MemoryPresets)
            {
                DiskPresets[kvp.Key] = kvp.Value;
            }
            return true;
        }
    }

    private static class FakeStaticTextureLoader
    {
        public static int activeFolder = 1;
    }

    [Fact]
    public void PortraitureBridge_DayStarted_RecoversEmptyMemoryPresetsBeforeWriting()
    {
        // 模拟畸形第三方内容包中断 SaveLoaded 导致内存 presets 为空，但磁盘 config.json 存有玩家手设 Olivia -> PackC
        var runtime = new FakePortraitureRuntime();
        runtime.DiskPresets["Olivia"] = "PackC";
        Assert.Empty(runtime.MemoryPresets);

        var bridge = new PortraitureBridge(runtime, _tempDir);
        var looks = new LooksDocument();
        looks.Npcs["Abigail"] = BuildSampleHdNpcEntry("阿比盖尔");

        var choices = new ChoicesDocument();
        choices.SetChoice("Abigail", null, null, "PackB");

        bridge.SyncOnDayStarted(looks, choices);

        // 必须先触发了 loadPreset 恢复出 Olivia -> PackC，再增量写入 Abigail -> PackB
        Assert.Equal(1, runtime.ReloadFromDiskCallCount);
        Assert.Equal("PackC", runtime.MemoryPresets["Olivia"]);
        Assert.Equal("PackB", runtime.MemoryPresets["Abigail"]);
        Assert.Equal("PackC", runtime.DiskPresets["Olivia"]);
        Assert.Equal("PackB", runtime.DiskPresets["Abigail"]);
    }

    [Fact]
    public void PortraitureBridge_RespectsUserOPresetAndOnlyClearsManagedPresets()
    {
        var runtime = new FakePortraitureRuntime();
        // 玩家原本自己按 O 键固定了 Haley -> PackA
        runtime.MemoryPresets["Haley"] = "PackA";
        runtime.DiskPresets["Haley"] = "PackA";

        var bridge = new PortraitureBridge(runtime, _tempDir);
        var looks = new LooksDocument();
        looks.Npcs["Abigail"] = BuildSampleHdNpcEntry("阿比盖尔");
        looks.Npcs["Sophia"] = BuildSampleHdNpcEntry("索菲亚");

        // 1. 管家托管写入 Abigail -> PackB，Sophia -> vanilla（映射为 "Vanilla"）
        var choices1 = new ChoicesDocument();
        choices1.SetChoice("Abigail", null, null, "PackB");
        choices1.SetChoice("Sophia", null, null, "vanilla");
        bridge.SyncChoices(looks, choices1);

        Assert.Equal("PackA", runtime.MemoryPresets["Haley"]);
        Assert.Equal("PackB", runtime.MemoryPresets["Abigail"]);
        Assert.Equal("Vanilla", runtime.MemoryPresets["Sophia"]);

        // 2. 模拟玩家在游戏里按 O 键把 Sophia 改成了 PackC；随后管家把 Abigail 和 Sophia 的 hd 都重置为 null
        runtime.MemoryPresets["Sophia"] = "PackC";
        var choices2 = new ChoicesDocument();
        bridge.SyncChoices(looks, choices2);

        // Abigail 仍等于上次托管写入的 PackB -> 被清理移除
        Assert.False(runtime.MemoryPresets.ContainsKey("Abigail"));
        // Haley 是玩家手设从未被托管 -> 原样保留
        Assert.Equal("PackA", runtime.MemoryPresets["Haley"]);
        // Sophia 已被玩家手改为 PackC（不等于托管的 Vanilla）-> 尊重玩家改动不误删
        Assert.Equal("PackC", runtime.MemoryPresets["Sophia"]);
    }

    [Fact]
    public void PortraitureBridge_WhenRuntimeDegraded_DoesNotThrowAndFallsBackCleanly()
    {
        var runtime = new FakePortraitureRuntime { IsAvailable = false };
        var bridge = new PortraitureBridge(runtime, _tempDir);

        var looks = new LooksDocument();
        var choices = new ChoicesDocument();
        choices.SetChoice("Abigail", null, null, "PackA");

        Assert.False(bridge.IsAvailable);
        bridge.SyncOnDayStarted(looks, choices);
        bridge.SyncChoices(looks, choices);
        Assert.False(bridge.ApplySingleChoice("Abigail", null, "PackA"));
        Assert.Null(bridge.GetEffectiveFolderForNpc("Abigail"));
    }

    [Fact]
    public void PortraitureHarmonyPatch_PrefixAndPostfix_PreservesGlobalActiveFolder()
    {
        FieldInfo? field = typeof(FakeStaticTextureLoader).GetField(
            nameof(FakeStaticTextureLoader.activeFolder),
            BindingFlags.Static | BindingFlags.Public);
        Assert.NotNull(field);

        try
        {
            PortraitureHarmonyPatch.BindFieldForTesting(field);
            FakeStaticTextureLoader.activeFolder = 1; // PackA

            PortraitureHarmonyPatch.GetPortraitPrefix(out int savedState);
            Assert.Equal(1, savedState);

            // 模拟原版 Portraiture.TextureLoader.getPortrait 串台改写全局 activeFolder
            FakeStaticTextureLoader.activeFolder = 3;

            PortraitureHarmonyPatch.GetPortraitPostfix(savedState);
            Assert.Equal(1, FakeStaticTextureLoader.activeFolder);
        }
        finally
        {
            PortraitureHarmonyPatch.BindFieldForTesting(null);
        }
    }

    [Fact]
    public void LookCycleHelper_CycleDialogueHd_CyclesFoldersAndNoHdWithClearHud()
    {
        NpcLookEntry entry = BuildSampleHdNpcEntry("阿比盖尔");
        var runtimeFolders = new[] { "Vanilla", "PackA", "PackB" };

        // 1. 当前未设 hd（跟随全局），且全局生效就是 PackA -> 按第 1 下直接跳到 PackB（不原地踏步），保留已选普通立绘与行走图
        var initial = new NpcChoice { Portrait = "nexus:21356", Sprite = "vanilla", Hd = null };
        LookCycleResult step1 = LookCycleHelper.CycleDialogueHd("Abigail", entry, initial, runtimeFolders, "PackA");
        Assert.True(step1.Changed);
        Assert.Equal("PackB", step1.HdOptionId);
        Assert.Equal("nexus:21356", step1.PortraitOptionId);
        Assert.Equal("vanilla", step1.SpriteOptionId);
        Assert.Equal("阿比盖尔 · 高清立绘：PackB 写实立绘（2/3）", step1.HudMessage);

        // 2. 按第 2 下切到「不用高清」（hd = "vanilla"），HUD 明确说出当前回退显示的普通立绘套件名
        var after1 = new NpcChoice { Portrait = step1.PortraitOptionId, Sprite = step1.SpriteOptionId, Hd = step1.HdOptionId };
        LookCycleResult step2 = LookCycleHelper.CycleDialogueHd("Abigail", entry, after1, runtimeFolders, "PackB");
        Assert.Equal("vanilla", step2.HdOptionId);
        Assert.Equal("阿比盖尔 · 立绘：不用高清（显示：Fisharia 二次元）（3/3）", step2.HudMessage);

        // 3. 按第 3 下循环切回第 1 个高清文件夹 PackA
        var after2 = new NpcChoice { Portrait = step2.PortraitOptionId, Sprite = step2.SpriteOptionId, Hd = step2.HdOptionId };
        LookCycleResult step3 = LookCycleHelper.CycleDialogueHd("Abigail", entry, after2, runtimeFolders, "Vanilla");
        Assert.Equal("PackA", step3.HdOptionId);
        Assert.Equal("阿比盖尔 · 高清立绘：PackA 二次元高清（1/3）", step3.HudMessage);
    }

    [Fact]
    public void LookCycleHelper_CycleLinkedSet_WithHdOptions_UnblocksNormalAndPairsSameSuite()
    {
        NpcLookEntry entry = BuildSampleHdNpcEntry("阿比盖尔");
        // 给 PackA 绑定与 nexus:1839 相同的 SuiteKey，模拟同一套件同时提供普通套与高清立绘
        entry.Hd!.Options.First(o => o.Id == "PackA").SuiteKey = "nexus:1839";

        // 预期整套轮换环（共 5 档）：
        // 1/5 默认（跟随 Portraiture）
        // 2/5 nexus:1839（同套件合体：Portrait=nexus:1839, Sprite=nexus:1839, Hd=PackA）
        // 3/5 nexus:21356（仅普通立绘，自动设 Hd=vanilla 解除高清遮挡）
        // 4/5 PackB（独立高清文件夹，保留当前行走图）
        // -> 回到 1/5 默认
        LookCycleResult s1 = LookCycleHelper.CycleLinkedSet("Abigail", entry, currentChoice: null);
        Assert.Equal("nexus:1839", s1.PortraitOptionId);
        Assert.Equal("nexus:1839", s1.SpriteOptionId);
        Assert.Equal("PackA", s1.HdOptionId);
        Assert.Contains("整套含高清立绘", s1.HudMessage);

        LookCycleResult s2 = LookCycleHelper.CycleLinkedSet(
            "Abigail", entry, new NpcChoice { Portrait = s1.PortraitOptionId, Sprite = s1.SpriteOptionId, Hd = s1.HdOptionId });
        Assert.Equal("nexus:21356", s2.PortraitOptionId);
        Assert.Null(s2.SpriteOptionId);
        Assert.Equal("vanilla", s2.HdOptionId);
        Assert.Contains("不用高清", s2.HudMessage);

        LookCycleResult s3 = LookCycleHelper.CycleLinkedSet(
            "Abigail", entry, new NpcChoice { Portrait = s2.PortraitOptionId, Sprite = s2.SpriteOptionId, Hd = s2.HdOptionId });
        Assert.Equal("PackB", s3.HdOptionId);
        Assert.Contains("高清立绘「PackB 写实立绘」", s3.HudMessage);

        LookCycleResult s4 = LookCycleHelper.CycleLinkedSet(
            "Abigail", entry, new NpcChoice { Portrait = s3.PortraitOptionId, Sprite = s3.SpriteOptionId, Hd = s3.HdOptionId });
        Assert.Null(s4.PortraitOptionId);
        Assert.Null(s4.SpriteOptionId);
        Assert.Null(s4.HdOptionId);
        Assert.Contains("默认（高清跟随 Portraiture）1/4", s4.HudMessage);

        // 再测试纯高清拓展角色（无任何 CP 普通套）：自动补齐显式“不用高清”档位
        var hdOnlyEntry = new NpcLookEntry
        {
            DisplayName = "卡米拉",
            PortraitureManaged = true,
            Hd = new HdLookSlotData
            {
                Options = new List<HdLookOption>
                {
                    new() { Id = "vanilla", Folder = "Vanilla", Name = "不用高清", SourceKind = "vanilla" },
                    new() { Id = "Sophia", Folder = "Sophia", Name = "Sophia", SourceKind = "direct_folder" }
                }
            }
        };

        LookCycleResult c1 = LookCycleHelper.CycleLinkedSet("Camilla", hdOnlyEntry, null);
        Assert.Equal("vanilla", c1.HdOptionId);
        Assert.Contains("不用高清", c1.HudMessage);

        LookCycleResult c2 = LookCycleHelper.CycleLinkedSet("Camilla", hdOnlyEntry, new NpcChoice { Hd = c1.HdOptionId });
        Assert.Equal("Sophia", c2.HdOptionId);

        LookCycleResult c3 = LookCycleHelper.CycleLinkedSet("Camilla", hdOnlyEntry, new NpcChoice { Hd = c2.HdOptionId });
        Assert.Null(c3.HdOptionId);
    }

    [Fact]
    public void LookCycleHelper_CycleLinkedSet_V16SharedParityMatrix()
    {
        // 与 Rust `v16_linked_set_hd_parity_with_look_cycle_helper` 使用完全同一组例子，验证整套换全部组合逐条一致
        var abigail = new NpcLookEntry
        {
            DisplayName = "阿比盖尔",
            PortraitureManaged = true,
            Portrait = new LookSlotData
            {
                DefaultOptionId = "suite:one_hd_both",
                Options = new List<LookOption>
                {
                    new() { Id = "suite:one_hd_both", Name = "双全含唯一高清" },
                    new() { Id = "suite:one_hd_portrait_only", Name = "仅立绘含唯一高清" },
                    new() { Id = "suite:zero_hd_both", Name = "双全无高清" },
                    new() { Id = "suite:zero_hd_portrait_only", Name = "仅立绘无高清" },
                    new() { Id = "suite:multi_hd_both", Name = "双全多高清" },
                    new() { Id = "suite:multi_hd_portrait_only", Name = "仅立绘多高清" }
                }
            },
            Sprite = new LookSlotData
            {
                DefaultOptionId = "suite:one_hd_both",
                Options = new List<LookOption>
                {
                    new() { Id = "suite:one_hd_both", Name = "双全含唯一高清" },
                    new() { Id = "suite:zero_hd_both", Name = "双全无高清" },
                    new() { Id = "suite:multi_hd_both", Name = "双全多高清" },
                    new() { Id = "suite:one_hd_sprite_only", Name = "仅行走图含唯一高清" },
                    new() { Id = "suite:zero_hd_sprite_only", Name = "仅行走图无高清" },
                    new() { Id = "suite:multi_hd_sprite_only", Name = "仅行走图多高清" }
                }
            },
            Hd = new HdLookSlotData
            {
                Options = new List<HdLookOption>
                {
                    new() { Id = "vanilla", Folder = "Vanilla", Name = "不用高清", SourceKind = "vanilla" },
                    new() { Id = "OneHdPack", Folder = "OneHdPack", Name = "OneHdPack", SourceKind = "content_pack", SuiteKey = "suite:one_hd_both" },
                    new() { Id = "OneHdPortraitPack", Folder = "OneHdPortraitPack", Name = "OneHdPortraitPack", SourceKind = "content_pack", SuiteKey = "suite:one_hd_portrait_only" },
                    new() { Id = "OneHdSpritePack", Folder = "OneHdSpritePack", Name = "OneHdSpritePack", SourceKind = "content_pack", SuiteKey = "suite:one_hd_sprite_only" },
                    new() { Id = "MultiHdA", Folder = "MultiHdA", Name = "MultiHdA", SourceKind = "content_pack", SuiteKey = "suite:multi_hd_both" },
                    new() { Id = "MultiHdB", Folder = "MultiHdB", Name = "MultiHdB", SourceKind = "content_pack", SuiteKey = "suite:multi_hd_both" },
                    new() { Id = "MultiHdP1", Folder = "MultiHdP1", Name = "MultiHdP1", SourceKind = "content_pack", SuiteKey = "suite:multi_hd_portrait_only" },
                    new() { Id = "MultiHdP2", Folder = "MultiHdP2", Name = "MultiHdP2", SourceKind = "content_pack", SuiteKey = "suite:multi_hd_portrait_only" },
                    new() { Id = "MultiHdS1", Folder = "MultiHdS1", Name = "MultiHdS1", SourceKind = "content_pack", SuiteKey = "suite:multi_hd_sprite_only" },
                    new() { Id = "MultiHdS2", Folder = "MultiHdS2", Name = "MultiHdS2", SourceKind = "content_pack", SuiteKey = "suite:multi_hd_sprite_only" },
                    new() { Id = "ExtraHd", Folder = "ExtraHd", Name = "ExtraHd", SourceKind = "direct_folder" }
                }
            }
        };

        // 按 BuildCandidateSets 顺序从默认起连续 F6，依次走过 9 个普通候选套（与 Rust 测试预期表 1:1 一致）
        (string? Portrait, string? Sprite, string? Hd)[] expectedNormalSteps =
        {
            ("suite:one_hd_both", "suite:one_hd_both", "OneHdPack"),
            ("suite:one_hd_portrait_only", null, "OneHdPortraitPack"),
            ("suite:zero_hd_both", "suite:zero_hd_both", "vanilla"),
            ("suite:zero_hd_portrait_only", null, "vanilla"),
            ("suite:multi_hd_both", "suite:multi_hd_both", "vanilla"),
            ("suite:multi_hd_portrait_only", null, "vanilla"),
            (null, "suite:one_hd_sprite_only", "OneHdSpritePack"),
            (null, "suite:zero_hd_sprite_only", null),
            (null, "suite:multi_hd_sprite_only", null)
        };

        NpcChoice? cur = null;
        foreach (var exp in expectedNormalSteps)
        {
            LookCycleResult step = LookCycleHelper.CycleLinkedSet("Abigail", abigail, cur);
            Assert.True(step.Changed);
            Assert.Equal(exp.Portrait, step.PortraitOptionId);
            Assert.Equal(exp.Sprite, step.SpriteOptionId);
            Assert.Equal(exp.Hd, step.HdOptionId);
            cur = new NpcChoice
            {
                Portrait = step.PortraitOptionId,
                Sprite = step.SpriteOptionId,
                Hd = step.HdOptionId
            };
        }

        // 从最后一个独立高清档位（ExtraHd）按 F6 回到默认：portrait/sprite/hd 全为 null（跟随 Portraiture）
        LookCycleResult backToDefault = LookCycleHelper.CycleLinkedSet(
            "Abigail",
            abigail,
            new NpcChoice { Portrait = null, Sprite = "suite:multi_hd_sprite_only", Hd = "ExtraHd" });
        Assert.Null(backToDefault.PortraitOptionId);
        Assert.Null(backToDefault.SpriteOptionId);
        Assert.Null(backToDefault.HdOptionId);

        // 无高清立绘的角色（Linus）：无论初始 hd 为何，整套换原样保留 hd
        var linusNoHd = new NpcLookEntry
        {
            DisplayName = "莱纳斯",
            PortraitureManaged = false,
            Portrait = new LookSlotData
            {
                DefaultOptionId = "suite:both",
                Options = new List<LookOption>
                {
                    new() { Id = "suite:both", Name = "双全" },
                    new() { Id = "suite:p_only", Name = "仅立绘" }
                }
            },
            Sprite = new LookSlotData
            {
                DefaultOptionId = "suite:both",
                Options = new List<LookOption>
                {
                    new() { Id = "suite:both", Name = "双全" },
                    new() { Id = "suite:s_only", Name = "仅行走图" }
                }
            }
        };

        foreach (string? initialHd in new string?[] { null, "ExtraHd", "vanilla" })
        {
            LookCycleResult s1 = LookCycleHelper.CycleLinkedSet("Linus", linusNoHd, new NpcChoice { Hd = initialHd });
            Assert.Equal(("suite:both", "suite:both", initialHd), (s1.PortraitOptionId, s1.SpriteOptionId, s1.HdOptionId));

            LookCycleResult s2 = LookCycleHelper.CycleLinkedSet(
                "Linus",
                linusNoHd,
                new NpcChoice { Portrait = s1.PortraitOptionId, Sprite = s1.SpriteOptionId, Hd = s1.HdOptionId });
            Assert.Equal(("suite:p_only", (string?)null, initialHd), (s2.PortraitOptionId, s2.SpriteOptionId, s2.HdOptionId));

            LookCycleResult s3 = LookCycleHelper.CycleLinkedSet(
                "Linus",
                linusNoHd,
                new NpcChoice { Portrait = s2.PortraitOptionId, Sprite = s2.SpriteOptionId, Hd = s2.HdOptionId });
            Assert.Equal(((string?)null, "suite:s_only", initialHd), (s3.PortraitOptionId, s3.SpriteOptionId, s3.HdOptionId));

            LookCycleResult s4 = LookCycleHelper.CycleLinkedSet(
                "Linus",
                linusNoHd,
                new NpcChoice { Portrait = s3.PortraitOptionId, Sprite = s3.SpriteOptionId, Hd = s3.HdOptionId });
            Assert.Equal(((string?)null, (string?)null, initialHd), (s4.PortraitOptionId, s4.SpriteOptionId, s4.HdOptionId));
        }
    }

    [Fact]
    public void JsonFileStore_SupportsVersion2AndPreservesHdAndExtensionData()
    {
        const string v2ChoicesJson = """
        {
          "version": 2,
          "futureRootFlag": true,
          "npcs": {
            "Sophia": {
              "portrait": null,
              "sprite": null,
              "hd": "Sophia",
              "futureField": "keep_me"
            }
          }
        }
        """;

        string choicesPath = Path.Combine(_tempDir, "choices.json");
        File.WriteAllText(choicesPath, v2ChoicesJson);

        var store = new JsonFileStore(_tempDir);
        store.LoadInitial();

        NpcChoice? sophia = store.GetChoicesSnapshot().GetChoiceOrNull("Sophia");
        Assert.NotNull(sophia);
        Assert.Equal("Sophia", sophia!.Hd);
        Assert.NotNull(sophia.ExtensionData);
        Assert.True(sophia.ExtensionData!.ContainsKey("futureField"));

        // 更新普通立绘时必须原样保留已有的 hd 与未知扩展字段
        Assert.True(store.UpdateNpcChoiceAndSave("Sophia", "sve:default", null));
        string savedRaw = File.ReadAllText(choicesPath);
        Assert.Contains("\"hd\": \"Sophia\"", savedRaw);
        Assert.Contains("\"futureField\": \"keep_me\"", savedRaw);

        // 外部管家仅修改 hd 字段时，PollAndReloadIfChanged 必须检测到差异
        const string updatedHdOnly = """
        {
          "version": 1,
          "npcs": {
            "Sophia": {
              "portrait": "sve:default",
              "sprite": null,
              "hd": "vanilla"
            }
          }
        }
        """;
        File.WriteAllText(choicesPath, updatedHdOnly);
        File.SetLastWriteTimeUtc(choicesPath, DateTime.UtcNow.AddSeconds(10));

        bool changed = store.PollAndReloadIfChanged(out HashSet<string> affected);
        Assert.True(changed);
        Assert.Contains("Sophia", affected);
        Assert.Equal("vanilla", store.GetChoicesSnapshot().GetChoiceOrNull("Sophia")?.Hd);
    }

    private static NpcLookEntry BuildSampleHdNpcEntry(string displayName)
    {
        return new NpcLookEntry
        {
            DisplayName = displayName,
            PortraitureManaged = true,
            Portrait = new LookSlotData
            {
                DefaultOptionId = "nexus:1839",
                Options = new List<LookOption>
                {
                    new() { Id = "nexus:1839", Name = "OhoDavi 二次元" },
                    new() { Id = "nexus:21356", Name = "Fisharia 二次元" }
                }
            },
            Sprite = new LookSlotData
            {
                DefaultOptionId = "nexus:1839",
                Options = new List<LookOption>
                {
                    new() { Id = "nexus:1839", Name = "OhoDavi 二次元" }
                }
            },
            Hd = new HdLookSlotData
            {
                Options = new List<HdLookOption>
                {
                    new() { Id = "vanilla", Folder = "Vanilla", Name = "不用高清（显示普通立绘）", SourceKind = "vanilla" },
                    new() { Id = "PackA", Folder = "PackA", Name = "PackA 二次元高清", SourceKind = "direct_folder" },
                    new() { Id = "PackB", Folder = "PackB", Name = "PackB 写实立绘", SourceKind = "direct_folder" }
                }
            }
        };
    }
}
