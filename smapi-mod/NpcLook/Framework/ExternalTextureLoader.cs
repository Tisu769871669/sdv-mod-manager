using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using SdvModManager.NpcLook.Core;
using StardewValley;

namespace SdvModManager.NpcLook.Framework;

/// <summary>
/// 外部绝对路径 PNG 纹理加载器。
/// MonoGame 的 Texture2D.FromStream 默认不会执行 Alpha 预乘（Premultiply Alpha），
/// 本加载器在解码后统一执行像素级预乘，确保半透明阴影与发丝抗锯齿边缘的混合效果与 SMAPI 原生加载完全一致。
/// </summary>
internal static class ExternalTextureLoader
{
    /// <summary>
    /// 从磁盘读取 PNG 文件并转换为预乘透明度的 Texture2D。
    /// 若解码失败，将文件记入损坏黑名单（仅记一次日志），返回 1x1 透明占位贴图并通知外部重刷外观条目以避免游戏崩溃。
    /// </summary>
    public static Texture2D LoadPremultipliedPng(
        string filePath,
        VirtualAssetRegistry registry,
        Action<string>? logWarn,
        Action? onCorrupted)
    {
        GraphicsDevice device = Game1.graphics?.GraphicsDevice
            ?? throw new InvalidOperationException("GraphicsDevice 尚未就绪，无法加载纹理。");

        try
        {
            using var fs = new FileStream(filePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            Texture2D texture = Texture2D.FromStream(device, fs);
            PremultiplyAlphaInPlace(texture);
            return texture;
        }
        catch (Exception ex)
        {
            registry.MarkFileCorrupted(
                filePath,
                $"加载外部 PNG 贴图失败，已跳过该损坏变体（{filePath}）：{ex.Message}",
                logWarn);
            onCorrupted?.Invoke();

            // 返回 1x1 透明纹理避免当帧渲染崩溃，下一帧 Data/Characters 重刷后将自动跳过此损坏变体
            var fallback = new Texture2D(device, 1, 1);
            fallback.SetData(new[] { Color.Transparent });
            return fallback;
        }
    }

    /// <summary>
    /// 对 Texture2D 的非全透明且非全不透明像素原地执行 RGB 预乘 Alpha。
    /// </summary>
    private static void PremultiplyAlphaInPlace(Texture2D texture)
    {
        int pixelCount = texture.Width * texture.Height;
        if (pixelCount <= 0)
        {
            return;
        }

        Color[] pixels = new Color[pixelCount];
        texture.GetData(pixels);

        bool modified = false;
        for (int i = 0; i < pixels.Length; i++)
        {
            Color c = pixels[i];
            if (c.A == 0)
            {
                if (c.PackedValue != 0)
                {
                    pixels[i] = Color.Transparent;
                    modified = true;
                }
            }
            else if (c.A < 255)
            {
                byte r = (byte)(c.R * c.A / 255);
                byte g = (byte)(c.G * c.A / 255);
                byte b = (byte)(c.B * c.A / 255);
                pixels[i] = new Color(r, g, b, c.A);
                modified = true;
            }
        }

        if (modified)
        {
            texture.SetData(pixels);
        }
    }
}
