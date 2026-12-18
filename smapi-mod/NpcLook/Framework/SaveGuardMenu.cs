using System.Text;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Microsoft.Xna.Framework.Input;
using SdvModManager.NpcLook.Core;
using StardewValley;
using StardewValley.Menus;

namespace SdvModManager.NpcLook.Framework;

/// <summary>
/// 读档检测到缺模组或玩法方案不一致时弹出的中文保护对话框。
/// 提供「返回标题画面（不存档）」与「我知道了，继续玩」两个明确选项，禁止按 Esc 误关。
/// </summary>
public sealed class SaveGuardMenu : IClickableMenu
{
    /// <summary>「返回标题画面（不存档）」按钮组件 ID。</summary>
    public const int ReturnToTitleButtonId = 9101;

    /// <summary>「我知道了，继续玩」按钮组件 ID。</summary>
    public const int ContinueAnywayButtonId = 9102;

    private static readonly RasterizerState ScissorRasterizer = new() { ScissorTestEnable = true };

    private readonly SaveGuardCheckResult _result;
    private readonly Action _onReturnToTitle;
    private readonly Action _onContinueAnyway;
    private readonly Action<Exception>? _onDrawFailed;

    private Rectangle _scrollViewport;
    private int _scrollOffset;
    private int _maxScrollOffset;
    private int _hoveredButtonId = -1;
    private bool _choiceHandled;
    private bool _drawFailed;

    /// <summary>「返回标题画面（不存档）」按钮（公开供手柄导航与沙盒坐标点击验证）。</summary>
    public ClickableComponent ReturnToTitleButton { get; private set; } = null!;

    /// <summary>「我知道了，继续玩」按钮（公开供手柄导航与沙盒坐标点击验证）。</summary>
    public ClickableComponent ContinueAnywayButton { get; private set; } = null!;

    /// <summary>当前关联的读档检查结果。</summary>
    public SaveGuardCheckResult CheckResult => _result;

    /// <summary>
    /// 初始化进存档保护中文提示框。
    /// </summary>
    public SaveGuardMenu(
        SaveGuardCheckResult result,
        Action onReturnToTitle,
        Action onContinueAnyway,
        Action<Exception>? onDrawFailed = null)
    {
        _result = result ?? throw new ArgumentNullException(nameof(result));
        _onReturnToTitle = onReturnToTitle ?? throw new ArgumentNullException(nameof(onReturnToTitle));
        _onContinueAnyway = onContinueAnyway ?? throw new ArgumentNullException(nameof(onContinueAnyway));
        _onDrawFailed = onDrawFailed;

        RecalculateLayout();
        if (Game1.options.SnappyMenus)
        {
            populateClickableComponentList();
            snapToDefaultClickableComponent();
        }
    }

    /// <inheritdoc />
    public override bool readyToClose() => false;

    /// <inheritdoc />
    public override void snapToDefaultClickableComponent()
    {
        currentlySnappedComponent = ReturnToTitleButton;
        snapCursorToCurrentSnappedComponent();
    }

    /// <inheritdoc />
    public override void gameWindowSizeChanged(Rectangle oldBounds, Rectangle newBounds)
    {
        base.gameWindowSizeChanged(oldBounds, newBounds);
        try
        {
            RecalculateLayout();
        }
        catch (Exception ex)
        {
            HandleDrawException(ex);
        }
    }

    /// <inheritdoc />
    public override void performHoverAction(int x, int y)
    {
        if (ReturnToTitleButton.containsPoint(x, y))
        {
            _hoveredButtonId = ReturnToTitleButtonId;
        }
        else if (ContinueAnywayButton.containsPoint(x, y))
        {
            _hoveredButtonId = ContinueAnywayButtonId;
        }
        else
        {
            _hoveredButtonId = -1;
        }
    }

    /// <inheritdoc />
    public override void receiveScrollWheelAction(int direction)
    {
        if (_maxScrollOffset <= 0)
        {
            return;
        }

        int next = Math.Clamp(_scrollOffset - Math.Sign(direction) * 48, 0, _maxScrollOffset);
        if (next != _scrollOffset)
        {
            _scrollOffset = next;
            Game1.playSound("shiny4");
        }
    }

    /// <inheritdoc />
    public override void receiveKeyPress(Keys key)
    {
        // 支持键盘上下方向键滚动阅读长清单，但屏蔽 Esc / 背包键防止玩家未阅读误关弹窗
        if (key is Keys.Down or Keys.PageDown)
        {
            int step = key == Keys.PageDown ? 180 : 40;
            _scrollOffset = Math.Clamp(_scrollOffset + step, 0, _maxScrollOffset);
            return;
        }

        if (key is Keys.Up or Keys.PageUp)
        {
            int step = key == Keys.PageUp ? 180 : 40;
            _scrollOffset = Math.Clamp(_scrollOffset - step, 0, _maxScrollOffset);
            return;
        }

        if (Game1.options.SnappyMenus && !Game1.options.doesInputListContain(Game1.options.menuButton, key))
        {
            base.receiveKeyPress(key);
        }
    }

    /// <inheritdoc />
    public override void receiveLeftClick(int x, int y, bool playSound = true)
    {
        if (_choiceHandled)
        {
            return;
        }

        if (ReturnToTitleButton.containsPoint(x, y))
        {
            _choiceHandled = true;
            if (playSound)
            {
                Game1.playSound("bigDeSelect");
            }
            exitThisMenuNoSound();
            _onReturnToTitle();
            return;
        }

        if (ContinueAnywayButton.containsPoint(x, y))
        {
            _choiceHandled = true;
            if (playSound)
            {
                Game1.playSound("smallSelect");
            }
            exitThisMenuNoSound();
            _onContinueAnyway();
        }
    }

    /// <inheritdoc />
    public override void draw(SpriteBatch b)
    {
        if (_drawFailed)
        {
            return;
        }

        try
        {
            DrawCore(b);
        }
        catch (Exception ex)
        {
            HandleDrawException(ex);
        }
    }

    private void DrawCore(SpriteBatch b)
    {
        // 1. 半透明深色遮罩，突出保护提示框
        b.Draw(
            Game1.fadeToBlackRect,
            new Rectangle(0, 0, Game1.uiViewport.Width, Game1.uiViewport.Height),
            Color.Black * 0.68f);

        // 2. 外层羊皮纸木框容器
        drawTextureBox(
            b,
            Game1.menuTexture,
            new Rectangle(0, 256, 60, 60),
            xPositionOnScreen,
            yPositionOnScreen,
            width,
            height,
            Color.White,
            1f,
            drawShadow: true);

        int innerX = xPositionOnScreen + 28;
        int innerWidth = width - 56;
        int cursorY = yPositionOnScreen + 24;

        // 3. 顶部标题栏（缺模组用深红警示色，仅方案不一致时改用温和琥珀色较轻提醒）
        bool lightReminder = _result.IsProfileMismatchOnly;
        var headerRect = new Rectangle(innerX, cursorY, innerWidth, 54);
        b.Draw(
            Game1.staminaRect,
            headerRect,
            (lightReminder ? new Color(224, 158, 42) : new Color(168, 56, 38)) * 0.16f);
        b.Draw(
            Game1.staminaRect,
            new Rectangle(headerRect.X, headerRect.Y, 6, headerRect.Height),
            lightReminder ? new Color(204, 132, 24) : new Color(184, 58, 36));

        string title = NormalizeForGameFont(Game1.dialogueFont, _result.BuildDialogTitle());
        Vector2 titleSize = Game1.dialogueFont.MeasureString(title);
        float titleScale = titleSize.X > innerWidth - 28 ? Math.Max(0.75f, (innerWidth - 28) / titleSize.X) : 1f;
        Utility.drawTextWithShadow(
            b,
            title,
            Game1.dialogueFont,
            new Vector2(headerRect.X + 18, headerRect.Y + (headerRect.Height - titleSize.Y * titleScale) / 2f),
            lightReminder ? new Color(118, 66, 14) : new Color(128, 30, 20),
            scale: titleScale);

        // 4. 可滚动正文视口（含方案对比横幅 + 每个缺失模组卡片）
        DrawScrollableBody(b);

        // 5. 底部安心提示与双操作按钮
        string safeTip = NormalizeForGameFont(
            Game1.smallFont,
            lightReminder
                ? "提示：此时尚未写盘存档；你也可以先返回标题画面，回管家切回绑定方案。"
                : "提示：此时尚未写盘存档；点击「返回标题画面（不存档）」不会修改你的存档文件。");
        Vector2 tipSize = Game1.smallFont.MeasureString(safeTip);
        int tipY = ReturnToTitleButton.bounds.Y - (int)tipSize.Y - 12;
        b.Draw(Game1.staminaRect, new Rectangle(innerX, tipY - 6, innerWidth, 2), new Color(160, 122, 84) * 0.35f);
        Utility.drawTextWithShadow(
            b,
            safeTip,
            Game1.smallFont,
            new Vector2(xPositionOnScreen + (width - tipSize.X) / 2f, tipY),
            new Color(62, 92, 48));

        DrawActionButton(
            b,
            ReturnToTitleButton,
            isHovered: _hoveredButtonId == ReturnToTitleButtonId,
            boxTint: _hoveredButtonId == ReturnToTitleButtonId ? new Color(190, 245, 195) : new Color(216, 246, 218),
            textColor: new Color(26, 78, 34));

        DrawActionButton(
            b,
            ContinueAnywayButton,
            isHovered: _hoveredButtonId == ContinueAnywayButtonId,
            boxTint: _hoveredButtonId == ContinueAnywayButtonId ? new Color(255, 218, 192) : new Color(246, 232, 216),
            textColor: new Color(98, 48, 28));

        drawMouse(b);
    }

    /// <summary>
    /// 弹窗绘制出现异常时仅触发一次：立刻关闭弹窗并放行，避免每帧重复抛异常或拦住玩家。
    /// </summary>
    private void HandleDrawException(Exception ex)
    {
        if (_drawFailed)
        {
            return;
        }

        _drawFailed = true;
        _choiceHandled = true;

        try
        {
            exitThisMenuNoSound();
        }
        catch
        {
            // 忽略退出菜单时的二次异常，由下方兜底清空活动菜单引用
        }
        finally
        {
            if (ReferenceEquals(Game1.activeClickableMenu, this))
            {
                Game1.activeClickableMenu = null;
            }
        }

        if (_onDrawFailed != null)
        {
            try
            {
                _onDrawFailed(ex);
            }
            catch
            {
                // 异常通知回调不再向外抛出，确保渲染循环安全
            }
        }
        else
        {
            TryShowPromptFailedHudNotice();
        }
    }

    /// <summary>
    /// 当弹窗构造或绘制失败时，安全地发送一条中文 HUD 提示告知玩家「存档保护提醒没能显示」。
    /// </summary>
    internal static void TryShowPromptFailedHudNotice()
    {
        try
        {
            string notice = NormalizeForGameFont(
                Game1.smallFont,
                "存档保护提醒没能显示，详情请查看 SMAPI 日志。");
            Game1.addHUDMessage(new HUDMessage(notice, HUDMessage.error_type)
            {
                timeLeft = 6000f
            });
        }
        catch
        {
            // HUD 管线或字体本身不可用时静默兜底，绝不拦住玩家
        }
    }

    private void RecalculateLayout()
    {
        int vpW = Math.Max(800, Game1.uiViewport.Width);
        int vpH = Math.Max(600, Game1.uiViewport.Height);

        width = Math.Clamp(vpW - 96, 680, _result.IsProfileMismatchOnly ? 860 : 960);
        height = _result.IsProfileMismatchOnly
            ? Math.Clamp(vpH - 180, 360, 440)
            : Math.Clamp(vpH - 80, 480, 680);
        xPositionOnScreen = (vpW - width) / 2;
        yPositionOnScreen = (vpH - height) / 2;

        int innerX = xPositionOnScreen + 28;
        int innerWidth = width - 56;

        int buttonHeight = 58;
        int buttonGap = 24;
        int buttonWidth = (innerWidth - buttonGap) / 2;
        int buttonY = yPositionOnScreen + height - buttonHeight - 24;

        ReturnToTitleButton = new ClickableComponent(
            new Rectangle(innerX, buttonY, buttonWidth, buttonHeight),
            "返回标题画面（不存档）")
        {
            myID = ReturnToTitleButtonId,
            rightNeighborID = ContinueAnywayButtonId
        };

        ContinueAnywayButton = new ClickableComponent(
            new Rectangle(innerX + buttonWidth + buttonGap, buttonY, buttonWidth, buttonHeight),
            "我知道了，继续玩")
        {
            myID = ContinueAnywayButtonId,
            leftNeighborID = ReturnToTitleButtonId
        };

        int scrollTop = yPositionOnScreen + 24 + 54 + 14;
        int scrollBottom = buttonY - 46;
        _scrollViewport = new Rectangle(innerX, scrollTop, innerWidth, Math.Max(140, scrollBottom - scrollTop));

        int totalHeight = MeasureBodyHeight(_scrollViewport.Width - 20);
        _maxScrollOffset = Math.Max(0, totalHeight - _scrollViewport.Height + 12);
        _scrollOffset = Math.Clamp(_scrollOffset, 0, _maxScrollOffset);
    }

    private void DrawScrollableBody(SpriteBatch b)
    {
        GraphicsDevice gd = b.GraphicsDevice;
        Rectangle prevScissor = gd.ScissorRectangle;
        Rectangle deviceBounds = gd.Viewport.Bounds;
        Rectangle clipped = Rectangle.Intersect(_scrollViewport, deviceBounds);
        if (clipped.Width <= 0 || clipped.Height <= 0)
        {
            return;
        }

        b.End();
        gd.ScissorRectangle = clipped;
        b.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, SamplerState.PointClamp, null, ScissorRasterizer);

        try
        {
            int contentWidth = _maxScrollOffset > 0 ? _scrollViewport.Width - 22 : _scrollViewport.Width - 8;
            int drawX = _scrollViewport.X + 4;
            int drawY = _scrollViewport.Y - _scrollOffset + 4;

            // 1. 顶部概述说明
            foreach (string summaryLine in _result.BuildDialogSummaryLines())
            {
                foreach (string wrapped in WrapText(Game1.smallFont, summaryLine, contentWidth))
                {
                    Utility.drawTextWithShadow(
                        b,
                        wrapped,
                        Game1.smallFont,
                        new Vector2(drawX, drawY),
                        Game1.textColor);
                    drawY += (int)Game1.smallFont.MeasureString(wrapped).Y + 4;
                }
                drawY += 4;
            }

            // 2. 方案不一致对比卡片
            if (_result.HasProfileMismatch)
            {
                drawY += 4;
                string mismatchLine = $"存档绑定方案：{_result.BoundProfileNamesDisplay}    |    当前激活方案：{_result.ActiveProfileNameDisplay}";
                List<string> wrappedMismatch = WrapText(Game1.smallFont, mismatchLine, contentWidth - 28);
                int cardH = 18 + wrappedMismatch.Count * 28;
                var cardRect = new Rectangle(drawX, drawY, contentWidth, cardH);
                b.Draw(Game1.staminaRect, cardRect, new Color(230, 162, 48) * 0.22f);
                b.Draw(Game1.staminaRect, new Rectangle(cardRect.X, cardRect.Y, 5, cardRect.Height), new Color(204, 122, 20));

                int cy = cardRect.Y + 10;
                foreach (string wl in wrappedMismatch)
                {
                    Utility.drawTextWithShadow(
                        b,
                        wl,
                        Game1.smallFont,
                        new Vector2(cardRect.X + 16, cy),
                        new Color(108, 58, 10));
                    cy += 28;
                }
                drawY += cardH + 10;
            }

            // 3. 逐个渲染缺失的存档内容模组卡片
            for (int i = 0; i < _result.MissingMods.Count; i++)
            {
                SaveGuardMissingModDetail mod = _result.MissingMods[i];
                string header = $"[{i + 1}] {mod.DisplayName}";
                string whatLine = string.IsNullOrWhiteSpace(mod.SaveEvidenceZh)
                    ? $"加了什么：{mod.WhatAddedZh}"
                    : $"加了什么：{mod.WhatAddedZh}（{mod.SaveEvidenceZh}）";
                string consLine = $"现在会怎样：{mod.ConsequenceZh}";

                List<string> headerLines = WrapText(Game1.smallFont, header, contentWidth - 28);
                List<string> whatLines = WrapText(Game1.smallFont, whatLine, contentWidth - 28);
                List<string> consLines = WrapText(Game1.smallFont, consLine, contentWidth - 28);

                int lineH = Math.Max(26, (int)Game1.smallFont.MeasureString("测").Y + 3);
                int cardHeight = 20 + (headerLines.Count + whatLines.Count + consLines.Count) * lineH + 6;
                var cardRect = new Rectangle(drawX, drawY, contentWidth, cardHeight);

                b.Draw(Game1.staminaRect, cardRect, new Color(185, 84, 54) * 0.14f);
                b.Draw(Game1.staminaRect, new Rectangle(cardRect.X, cardRect.Y, 5, cardRect.Height), new Color(178, 66, 44));

                int lineY = cardRect.Y + 10;
                foreach (string hl in headerLines)
                {
                    Utility.drawTextWithShadow(b, hl, Game1.smallFont, new Vector2(cardRect.X + 16, lineY), new Color(132, 32, 20));
                    lineY += lineH;
                }
                foreach (string wl in whatLines)
                {
                    Utility.drawTextWithShadow(b, wl, Game1.smallFont, new Vector2(cardRect.X + 16, lineY), Game1.textColor);
                    lineY += lineH;
                }
                foreach (string cl in consLines)
                {
                    Utility.drawTextWithShadow(b, cl, Game1.smallFont, new Vector2(cardRect.X + 16, lineY), new Color(142, 48, 24));
                    lineY += lineH;
                }

                drawY += cardHeight + 10;
            }
        }
        finally
        {
            b.End();
            gd.ScissorRectangle = prevScissor;
            b.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, SamplerState.PointClamp);
        }

        // 滚动条指示器
        if (_maxScrollOffset > 0)
        {
            int trackX = _scrollViewport.Right - 10;
            var trackRect = new Rectangle(trackX, _scrollViewport.Y, 6, _scrollViewport.Height);
            b.Draw(Game1.staminaRect, trackRect, Color.Black * 0.18f);

            float ratio = (float)_scrollViewport.Height / (_scrollViewport.Height + _maxScrollOffset);
            int thumbH = Math.Max(28, (int)(_scrollViewport.Height * ratio));
            int thumbY = _scrollViewport.Y + (int)((_scrollViewport.Height - thumbH) * ((float)_scrollOffset / _maxScrollOffset));
            b.Draw(Game1.staminaRect, new Rectangle(trackX, thumbY, 6, thumbH), new Color(148, 94, 54));
        }
    }

    private int MeasureBodyHeight(int contentWidth)
    {
        int y = 8;
        int lineH = Math.Max(26, (int)Game1.smallFont.MeasureString("测").Y + 3);

        foreach (string summaryLine in _result.BuildDialogSummaryLines())
        {
            int count = WrapText(Game1.smallFont, summaryLine, contentWidth).Count;
            y += count * (lineH + 1) + 4;
        }

        if (_result.HasProfileMismatch)
        {
            string mismatchLine = $"存档绑定方案：{_result.BoundProfileNamesDisplay}    |    当前激活方案：{_result.ActiveProfileNameDisplay}";
            int count = WrapText(Game1.smallFont, mismatchLine, contentWidth - 28).Count;
            y += 4 + 18 + count * 28 + 10;
        }

        for (int i = 0; i < _result.MissingMods.Count; i++)
        {
            SaveGuardMissingModDetail mod = _result.MissingMods[i];
            string header = $"[{i + 1}] {mod.DisplayName}";
            string whatLine = string.IsNullOrWhiteSpace(mod.SaveEvidenceZh)
                ? $"加了什么：{mod.WhatAddedZh}"
                : $"加了什么：{mod.WhatAddedZh}（{mod.SaveEvidenceZh}）";
            string consLine = $"现在会怎样：{mod.ConsequenceZh}";

            int lines = WrapText(Game1.smallFont, header, contentWidth - 28).Count
                      + WrapText(Game1.smallFont, whatLine, contentWidth - 28).Count
                      + WrapText(Game1.smallFont, consLine, contentWidth - 28).Count;
            y += 20 + lines * lineH + 16;
        }

        return y;
    }

    private static void DrawActionButton(
        SpriteBatch b,
        ClickableComponent button,
        bool isHovered,
        Color boxTint,
        Color textColor)
    {
        Rectangle rect = button.bounds;
        if (isHovered)
        {
            rect.Inflate(2, 2);
        }

        drawTextureBox(
            b,
            Game1.menuTexture,
            new Rectangle(0, 256, 60, 60),
            rect.X,
            rect.Y,
            rect.Width,
            rect.Height,
            boxTint,
            1f,
            drawShadow: false);

        string buttonText = NormalizeForGameFont(Game1.smallFont, button.name);
        Vector2 textSize = Game1.smallFont.MeasureString(buttonText);
        Vector2 textPos = new(
            rect.X + (rect.Width - textSize.X) / 2f,
            rect.Y + (rect.Height - textSize.Y) / 2f + 2f);
        Utility.drawTextWithShadow(b, buttonText, Game1.smallFont, textPos, textColor);
    }

    /// <summary>
    /// 将原版中文字库（SmallFont.zh-CN）未收录的直角引号「」自动替换为字库已收录的“”或【】，彻底消除 * 缺字占位符。
    /// </summary>
    internal static string NormalizeForGameFont(SpriteFont? font, string text)
    {
        if (string.IsNullOrEmpty(text) || font == null)
        {
            return text;
        }

        if (font.Characters.Contains('「') && font.Characters.Contains('」'))
        {
            return text;
        }

        (char open, char close) = font.Characters.Contains('【') && font.Characters.Contains('】')
            ? ('【', '】')
            : (font.Characters.Contains('“') && font.Characters.Contains('”') ? ('“', '”') : ('[', ']'));

        return text.Replace('「', open).Replace('」', close);
    }

    /// <summary>
    /// 按像素宽度逐字折行，完美适配无空格长中文句子与中英混排模组名。
    /// </summary>
    private static List<string> WrapText(SpriteFont font, string text, int maxWidth)
    {
        text = NormalizeForGameFont(font, text);
        var lines = new List<string>();
        if (string.IsNullOrEmpty(text))
        {
            lines.Add(string.Empty);
            return lines;
        }

        int safeWidth = Math.Max(120, maxWidth);
        var current = new StringBuilder();

        foreach (char ch in text)
        {
            if (ch == '\r')
            {
                continue;
            }
            if (ch == '\n')
            {
                lines.Add(current.ToString());
                current.Clear();
                continue;
            }

            current.Append(ch);
            if (current.Length > 1 && font.MeasureString(current.ToString()).X > safeWidth)
            {
                current.Length--;
                lines.Add(current.ToString());
                current.Clear();
                current.Append(ch);
            }
        }

        if (current.Length > 0)
        {
            lines.Add(current.ToString());
        }

        return lines;
    }
}
