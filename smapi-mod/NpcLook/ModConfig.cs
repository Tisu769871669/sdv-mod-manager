using StardewModdingAPI;
using StardewModdingAPI.Utilities;

namespace SdvModManager.NpcLook;

/// <summary>
/// 模组运行配置（对应 config.json）。
/// </summary>
public sealed class ModConfig
{
    /// <summary>切换 NPC 外观快捷键，默认 F6。</summary>
    public KeybindList ToggleKey { get; set; } = new(SButton.F6);

    /// <summary>
    /// 是否默认将立绘和行走图整套一起切换（默认 true）。
    /// 为 true 时按候选套并集循环切换；为 false 时对话切立绘、平时切行走图。
    /// </summary>
    public bool LinkPortraitAndSprite { get; set; } = true;
}
