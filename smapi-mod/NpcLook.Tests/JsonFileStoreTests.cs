using SdvModManager.NpcLook.Core;
using SdvModManager.NpcLook.Models;
using Xunit;

namespace SdvModManager.NpcLook.Tests;

/// <summary>
/// choices.json 原子写盘、文件修改轮询与损坏/半写 JSON 安全回退单元测试。
/// </summary>
public sealed class JsonFileStoreTests : IDisposable
{
    private readonly string _tempDir;

    public JsonFileStoreTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), "SdvNpcLookTests_" + Guid.NewGuid().ToString("N"));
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

    [Fact]
    public void SaveFailureKeepsLastCommittedChoiceAndProtectsExternalEdit()
    {
        var store = new JsonFileStore(_tempDir);
        Assert.True(store.UpdateNpcChoiceAndSave("Wizard", "first", null));
        string path = store.ChoicesFilePath;
        string before = File.ReadAllText(path);
        DateTime stamp = File.GetLastWriteTimeUtc(path);
        using (File.Open(path, FileMode.Open, FileAccess.Read, FileShare.None))
        {
            Assert.False(store.UpdateNpcChoiceAndSave("Wizard", "second", null));
            Assert.False(store.SaveChoices(new ChoicesDocument()));
        }
        Assert.Equal("first", store.GetChoicesSnapshot().GetChoiceOrNull("Wizard")?.Portrait);
        Assert.Equal(before, File.ReadAllText(path));
        string edited = before.Replace("first", "third");
        File.WriteAllText(path, edited);
        File.SetLastWriteTimeUtc(path, stamp);
        Assert.False(store.UpdateNpcChoiceAndSave("Wizard", "fourth", null));
        Assert.Equal(edited, File.ReadAllText(path));
        Assert.Empty(Directory.GetFiles(_tempDir, "*.tmp"));
        Assert.True(store.PollAndReloadIfChanged(out var affected));
        Assert.Contains("Wizard", affected);
        Assert.Equal("third", store.GetChoicesSnapshot().GetChoiceOrNull("Wizard")?.Portrait);
        Assert.True(store.UpdateNpcChoiceAndSave("Wizard", "fourth", null));
    }

    [Fact]
    public void UnreadableChoicesAreNotOverwrittenAndRemovedLooksAreInvalidated()
    {
        var store = new JsonFileStore(_tempDir);
        File.WriteAllText(store.ChoicesFilePath, "{");
        File.Copy(Path.Combine(AppContext.BaseDirectory, "Fixtures", "looks.json"), store.LooksFilePath);
        store.LoadInitial();
        Assert.False(store.UpdateNpcChoiceAndSave("Wizard", "third", null));
        Assert.Equal("{", File.ReadAllText(store.ChoicesFilePath));
        File.Delete(store.LooksFilePath);
        Assert.True(store.PollAndReloadIfChanged(out var affected));
        Assert.Contains("Abigail", affected);
        Assert.Empty(store.CurrentLooks.Npcs);
    }

    [Fact]
    public void AtomicWriteAndReadChoices_PersistsWithoutTempResidueAndSkipsSelfPoll()
    {
        string fixtureLooks = Path.Combine(AppContext.BaseDirectory, "Fixtures", "looks.json");
        File.Copy(fixtureLooks, Path.Combine(_tempDir, "looks.json"));

        var store = new JsonFileStore(_tempDir);
        store.LoadInitial();

        Assert.Equal(4, store.CurrentLooks.Npcs.Count);
        Assert.Empty(store.GetChoicesSnapshot().Npcs);

        bool saved = store.UpdateNpcChoiceAndSave("Abigail", "nexus:21356", null);
        Assert.True(saved);
        Assert.True(File.Exists(store.ChoicesFilePath));

        // 临时文件必须已被原子重命名，无任何 *.tmp 残留
        Assert.Empty(Directory.GetFiles(_tempDir, "*.tmp"));

        // 模组自己刚写入的文件，轮询不应误判为外部管家改动
        bool selfPolled = store.PollAndReloadIfChanged(out HashSet<string> affectedAfterSelfSave);
        Assert.False(selfPolled);
        Assert.Empty(affectedAfterSelfSave);

        // 重新用新实例加载验证磁盘内容完全一致
        var store2 = new JsonFileStore(_tempDir);
        store2.LoadInitial();
        NpcChoice? loadedChoice = store2.GetChoicesSnapshot().GetChoiceOrNull("Abigail");
        Assert.NotNull(loadedChoice);
        Assert.Equal("nexus:21356", loadedChoice!.Portrait);
        Assert.Null(loadedChoice.Sprite);
    }

    [Fact]
    public void PollAndReload_WhenCorruptedOrHalfWritten_RetainsPreviousValidDataAndRecoversLater()
    {
        var store = new JsonFileStore(_tempDir);
        store.UpdateNpcChoiceAndSave("Wizard", "nexus:21356", "nexus:30139");

        var warnings = new List<string>();

        // 1. 模拟外部写入了半截损坏 JSON，并推进修改时间
        File.WriteAllText(store.ChoicesFilePath, "{ \"version\": 1, \"npcs\": { \"Wizard\": ");
        File.SetLastWriteTimeUtc(store.ChoicesFilePath, DateTime.UtcNow.AddSeconds(5));

        bool changedOnCorrupt = store.PollAndReloadIfChanged(out _, logWarn: warnings.Add);
        Assert.False(changedOnCorrupt);
        Assert.Single(warnings);

        // 内存中必须完好保留上一次成功的选择
        NpcChoice? retained = store.GetChoicesSnapshot().GetChoiceOrNull("Wizard");
        Assert.NotNull(retained);
        Assert.Equal("nexus:21356", retained!.Portrait);
        Assert.Equal("nexus:30139", retained.Sprite);

        // 损坏文件未变化时再次轮询不应重复打印警告刷屏
        Assert.False(store.PollAndReloadIfChanged(out _, logWarn: warnings.Add));
        Assert.Single(warnings);

        // 2. 模拟管家随后完成了合法原子替换，推进修改时间
        const string validNewJson = """
        {
          "version": 1,
          "npcs": {
            "Wizard": { "portrait": "nexus:1839", "sprite": null },
            "Jas": { "portrait": "vanilla", "sprite": null }
          }
        }
        """;
        File.WriteAllText(store.ChoicesFilePath, validNewJson);
        File.SetLastWriteTimeUtc(store.ChoicesFilePath, DateTime.UtcNow.AddSeconds(10));

        bool changedOnRecover = store.PollAndReloadIfChanged(out HashSet<string> affectedNpcs, logWarn: warnings.Add);
        Assert.True(changedOnRecover);
        Assert.Contains("Wizard", affectedNpcs);
        Assert.Contains("Jas", affectedNpcs);

        ChoicesDocument latest = store.GetChoicesSnapshot();
        Assert.Equal("nexus:1839", latest.GetChoiceOrNull("Wizard")?.Portrait);
        Assert.Null(latest.GetChoiceOrNull("Wizard")?.Sprite);
        Assert.Equal("vanilla", latest.GetChoiceOrNull("Jas")?.Portrait);
    }

    [Fact]
    public void PollAndReload_WhenLooksJsonCorrupted_RetainsPreviousLooksSnapshot()
    {
        string fixtureLooks = Path.Combine(AppContext.BaseDirectory, "Fixtures", "looks.json");
        string targetLooks = Path.Combine(_tempDir, "looks.json");
        File.Copy(fixtureLooks, targetLooks);

        var store = new JsonFileStore(_tempDir);
        store.LoadInitial();
        Assert.Equal(4, store.CurrentLooks.Npcs.Count);

        // 写入截断损坏的 looks.json
        var warnings = new List<string>();
        File.WriteAllText(targetLooks, "{ \"version\": 1, \"npcs\": [INVALID");
        File.SetLastWriteTimeUtc(targetLooks, DateTime.UtcNow.AddSeconds(5));

        bool reloaded = store.PollAndReloadIfChanged(out _, logWarn: warnings.Add);
        Assert.False(reloaded);
        Assert.Single(warnings);
        Assert.Equal(4, store.CurrentLooks.Npcs.Count);
        Assert.True(store.CurrentLooks.TryResolveNpc("abigail", out string canonical, out _));
        Assert.Equal("Abigail", canonical);
    }
}
