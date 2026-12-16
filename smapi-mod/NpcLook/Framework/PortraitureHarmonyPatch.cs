using System.Reflection;
using HarmonyLib;
using StardewModdingAPI;

namespace SdvModManager.NpcLook.Framework;

/// <summary>
/// 修复 Portraiture 原生全局串台 Bug 的极简 Harmony 补丁：
/// 原版 Portraiture 的 TextureLoader.getPortrait 在读取拥有 preset 的 NPC 立绘时，
/// 会直接把静态全局字段 activeFolder 改写为该 preset 的文件夹序号，导致后续无 preset 的其他 NPC 全部跟着串台。
/// 本补丁在 getPortrait 前缀（Priority.First）保存调用前的 activeFolder，在后缀（Priority.Last）原样还原。
/// </summary>
internal static class PortraitureHarmonyPatch
{
    private static FieldInfo? _activeFolderField;
    private static bool _applied;
    private static bool _loggedFallbackOnce;

    /// <summary>
    /// 尝试对已加载的 Portraiture 挂载 activeFolder 保护补丁；若未安装或方法改名则安全跳过且只记一次日志。
    /// </summary>
    public static bool TryApply(IModRegistry modRegistry, string harmonyId, IMonitor monitor)
    {
        if (_applied)
        {
            return true;
        }

        if (!modRegistry.IsLoaded(ReflectionPortraitureRuntime.PortraitureUniqueId))
        {
            return false;
        }

        try
        {
            Type? textureLoaderType = ReflectionPortraitureRuntime.FindTextureLoaderType();
            if (textureLoaderType == null)
            {
                LogSkipOnce(monitor, "未找到类型 Portraiture.TextureLoader");
                return false;
            }

            const BindingFlags StaticFlags = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
            FieldInfo? activeFolderField = textureLoaderType.GetField("activeFolder", StaticFlags);
            if (activeFolderField == null || activeFolderField.FieldType != typeof(int))
            {
                LogSkipOnce(monitor, "未找到整型静态字段 Portraiture.TextureLoader.activeFolder");
                return false;
            }

            MethodInfo? getPortraitMethod = textureLoaderType
                .GetMethods(StaticFlags)
                .FirstOrDefault(m => string.Equals(m.Name, "getPortrait", StringComparison.Ordinal));

            if (getPortraitMethod == null)
            {
                LogSkipOnce(monitor, "未找到方法 Portraiture.TextureLoader.getPortrait");
                return false;
            }

            _activeFolderField = activeFolderField;

            var harmony = new Harmony(harmonyId);
            var prefix = new HarmonyMethod(typeof(PortraitureHarmonyPatch), nameof(GetPortraitPrefix))
            {
                priority = Priority.First
            };
            var postfix = new HarmonyMethod(typeof(PortraitureHarmonyPatch), nameof(GetPortraitPostfix))
            {
                priority = Priority.Last
            };

            harmony.Patch(getPortraitMethod, prefix: prefix, postfix: postfix);
            _applied = true;
            monitor.Log("已挂载 Portraiture 全局立绘防串台补丁（activeFolder 保护）。", LogLevel.Trace);
            return true;
        }
        catch (Exception ex)
        {
            LogSkipOnce(monitor, $"挂载 Harmony 补丁时发生异常：{ex.Message}");
            return false;
        }
    }

    /// <summary>仅供单元测试绑定模拟静态字段以验证 Prefix/Postfix 保存还原语义。</summary>
    internal static void BindFieldForTesting(FieldInfo? field)
    {
        _activeFolderField = field;
    }

    /// <summary>Harmony 前缀：记录进入 getPortrait 前的全局 activeFolder 序号。</summary>
    internal static void GetPortraitPrefix(out int __state)
    {
        __state = -1;
        try
        {
            FieldInfo? field = _activeFolderField;
            if (field != null && field.GetValue(null) is int current)
            {
                __state = current;
            }
        }
        catch
        {
            __state = -1;
        }
    }

    /// <summary>Harmony 后缀：将全局 activeFolder 还原为进入 getPortrait 前的值。</summary>
    internal static void GetPortraitPostfix(int __state)
    {
        if (__state < 0)
        {
            return;
        }

        try
        {
            _activeFolderField?.SetValue(null, __state);
        }
        catch
        {
            // 绝不向外抛出补丁异常
        }
    }

    private static void LogSkipOnce(IMonitor monitor, string reason)
    {
        if (_loggedFallbackOnce)
        {
            return;
        }

        _loggedFallbackOnce = true;
        monitor.Log($"已跳过 Portraiture 防串台补丁（{reason}），不影响游戏正常运行。", LogLevel.Warn);
    }
}
