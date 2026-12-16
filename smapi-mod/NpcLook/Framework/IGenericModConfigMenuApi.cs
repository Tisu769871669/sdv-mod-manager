using StardewModdingAPI;
using StardewModdingAPI.Utilities;

namespace SdvModManager.NpcLook.Framework;

/// <summary>
/// Generic Mod Config Menu (spacechase0.GenericModConfigMenu) 跨模组反射代理接口子集。
/// </summary>
public interface IGenericModConfigMenuApi
{
    /// <summary>注册模组配置菜单。</summary>
    void Register(IManifest mod, Action reset, Action save, bool titleScreenOnly = false);

    /// <summary>添加分组标题。</summary>
    void AddSectionTitle(IManifest mod, Func<string> text, Func<string>? tooltip = null);

    /// <summary>添加布尔开关配置项。</summary>
    void AddBoolOption(
        IManifest mod,
        Func<bool> getValue,
        Action<bool> setValue,
        Func<string> name,
        Func<string>? tooltip = null,
        string? fieldId = null);

    /// <summary>添加快捷键列表配置项。</summary>
    void AddKeybindList(
        IManifest mod,
        Func<KeybindList> getValue,
        Action<KeybindList> setValue,
        Func<string> name,
        Func<string>? tooltip = null,
        string? fieldId = null);
}
