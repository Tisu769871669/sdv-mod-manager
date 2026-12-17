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

    /// <summary>
    /// 是否启用进存档时的缺模组与玩法方案绑定一致性保护提醒（默认 true）。
    /// 与角色换装逻辑相互独立，关闭后读档不再弹出存档保护提示框。
    /// </summary>
    public bool EnableSaveGuard { get; set; } = true;
}
