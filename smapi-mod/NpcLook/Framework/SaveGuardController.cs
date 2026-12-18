using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using SdvModManager.NpcLook.Core;
using SdvModManager.NpcLook.Models;
using StardewModdingAPI;
using StardewModdingAPI.Events;
using StardewValley;
using StardewValley.Menus;

namespace SdvModManager.NpcLook.Framework;

/// <summary>
/// 进存档时的保护运行时控制器。
/// 独立管理 <c>save-guard.json</c> 读取、读档风险核对、弹窗展示、不写盘返回标题与睡前二次 HUD 提醒，
/// 所有回调均封装独立异常边界，与 NPC 换装流程完全隔离。
/// </summary>
public sealed class SaveGuardController
{
    private readonly IModHelper _helper;
    private readonly IMonitor _monitor;
    private readonly Func<bool> _isSaveGuardEnabled;
    private readonly SaveGuardSessionTracker _tracker = new();
    private readonly string _saveGuardFilePath;
    private string? _activeBannerText;
    private int _activeBannerTicksRemaining;

    /// <summary>最近一次评估的存档保护结果（供控制台诊断使用）。</summary>
    public SaveGuardCheckResult? LastEvaluation => _tracker.CurrentResult;

    /// <summary>
    /// 初始化进存档保护控制器并挂载相关 SMAPI 生命周期事件。
    /// </summary>
    public SaveGuardController(
        IModHelper helper,
        IMonitor monitor,
        Func<bool> isSaveGuardEnabled)
    {
        _helper = helper ?? throw new ArgumentNullException(nameof(helper));
        _monitor = monitor ?? throw new ArgumentNullException(nameof(monitor));
        _isSaveGuardEnabled = isSaveGuardEnabled ?? throw new ArgumentNullException(nameof(isSaveGuardEnabled));
        _saveGuardFilePath = Path.Combine(helper.DirectoryPath, SaveGuardFileReader.DefaultFileName);
    }

    /// <summary>
    /// 注册进存档保护所需的 SMAPI 游戏循环事件与诊断控制台命令。
    /// </summary>
    public void RegisterEventsAndCommands()
    {
        _helper.Events.GameLoop.SaveLoaded += OnSaveLoaded;
        _helper.Events.GameLoop.DayStarted += OnDayStarted;
        _helper.Events.GameLoop.UpdateTicked += OnUpdateTicked;
        _helper.Events.GameLoop.TimeChanged += OnTimeChanged;
        _helper.Events.GameLoop.Saving += OnSaving;
        _helper.Events.GameLoop.ReturnedToTitle += OnReturnedToTitle;
        _helper.Events.Display.RenderedActiveMenu += OnRenderedActiveMenu;

        _helper.ConsoleCommands.Add(
            "saveguard_status",
            "查看当前存档的进存档保护核对状态与缺失模组摘要。",
            OnCommandStatus);
    }

    private void OnSaveLoaded(object? sender, SaveLoadedEventArgs e)
    {
        try
        {
            // 本地分屏共用提醒状态，副屏加入时保留主机的睡前提醒。
            if (!Context.IsMainPlayer && Context.IsSplitScreen)
                return;

            // 联机副机不持有本地存档文件，也不执行主机写盘，直接放行
            if (!Context.IsMainPlayer)
            {
                SaveGuardCheckResult farmhandResult = SaveGuardEvaluator.Evaluate(
                    document: null,
                    saveFolderName: Constants.SaveFolderName,
                    enableSaveGuard: _isSaveGuardEnabled(),
                    isModLoaded: _ => false,
                    isMainPlayer: false);
                _tracker.OnSaveEvaluated(farmhandResult);
                _monitor.Log(
                    $"[SaveGuard] 当前为联机副机，已跳过存档保护检查（skipReason={farmhandResult.SkipReason}）。",
                    LogLevel.Trace);
                return;
            }

            SaveGuardDocument? doc = SaveGuardFileReader.TryLoad(
                _saveGuardFilePath,
                logWarn: msg => _monitor.Log(msg, LogLevel.Warn));

            SaveGuardCheckResult result = SaveGuardEvaluator.Evaluate(
                document: doc,
                saveFolderName: Constants.SaveFolderName,
                enableSaveGuard: _isSaveGuardEnabled(),
                isModLoaded: uid => _helper.ModRegistry.IsLoaded(uid),
                isMainPlayer: Context.IsMainPlayer);

            _tracker.OnSaveEvaluated(result);

            if (result.ShouldPrompt)
            {
                string missingNames = result.HasMissingMods
                    ? string.Join(", ", result.MissingMods.Select(m => m.DisplayName))
                    : "无";
                _monitor.Log(
                    $"[SaveGuard] 存档 '{result.SaveFolder}' 触发保护提醒：缺模组={result.MissingMods.Count} ({missingNames})，方案不一致={result.HasProfileMismatch}。",
                    LogLevel.Warn);
            }
            else
            {
                _monitor.Log(
                    $"[SaveGuard] 存档 '{result.SaveFolder}' 检查通过（skipReason={result.SkipReason ?? "none"}）。",
                    LogLevel.Trace);
            }
        }
        catch (Exception ex)
        {
            // 读档检查发生意外异常时清空会话状态并放行，绝不拦住玩家
            _tracker.OnReturnedToTitle();
            _monitor.Log($"[SaveGuard] 读档核对存档保护状态时发生异常，已跳过检查：{ex.Message}", LogLevel.Warn);
        }
    }

    private void OnDayStarted(object? sender, DayStartedEventArgs e)
    {
        try
        {
            _tracker.OnDayStarted();
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 每日初始化提醒状态时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    private void OnUpdateTicked(object? sender, UpdateTickedEventArgs e)
    {
        try
        {
            if (_activeBannerTicksRemaining > 0)
            {
                _activeBannerTicksRemaining--;
            }

            if (!Context.IsWorldReady)
            {
                return;
            }

            // 1. 读档淡入结束且当前无其他菜单/事件遮挡时，立即弹出中文保护提示框
            if (_tracker.PendingPrompt &&
                _tracker.CurrentResult != null &&
                !Game1.globalFade &&
                !Game1.eventUp &&
                Game1.activeClickableMenu == null)
            {
                try
                {
                    Game1.activeClickableMenu = new SaveGuardMenu(
                        result: _tracker.CurrentResult,
                        onReturnToTitle: HandleReturnToTitleWithoutSaving,
                        onContinueAnyway: HandleContinueAnyway,
                        onDrawFailed: HandlePromptDrawFailed);
                }
                catch (Exception ex)
                {
                    // 构造弹窗失败时立即清除待展示标记，只记一次日志并放行，避免后续帧反复重试刷日志
                    _tracker.DismissPendingPrompt();
                    _monitor.Log(
                        $"[SaveGuard] 存档保护提醒没能显示（构造弹窗异常，已跳过本次提示）：{ex.Message}",
                        LogLevel.Warn);
                    SaveGuardMenu.TryShowPromptFailedHudNotice();
                }
                return;
            }

            // 2. 玩家已选「我知道了，继续玩」后，一旦踏上床铺弹出「要睡觉了吗？」确认框（lastQuestionKey == "Sleep"），立即弹睡前 HUD 提醒
            if (_tracker.ContinuedWithRisk && !_tracker.PreSleepRemindedToday)
            {
                string? questionKey = Game1.currentLocation?.lastQuestionKey;
                if (_tracker.TryConsumePreSleepHudReminder(Game1.timeOfDay, questionKey, out string hudMsg))
                {
                    ShowPreSleepHudWarning(hudMsg);
                }
            }
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 帧更新检查弹窗或睡前提醒时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    private void OnTimeChanged(object? sender, TimeChangedEventArgs e)
    {
        try
        {
            if (!Context.IsWorldReady)
            {
                return;
            }

            if (_tracker.TryConsumePreSleepHudReminder(e.NewTime, Game1.currentLocation?.lastQuestionKey, out string hudMsg))
            {
                ShowPreSleepHudWarning(hudMsg);
            }
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 时间变化检查睡前提醒时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    private void OnSaving(object? sender, SavingEventArgs e)
    {
        try
        {
            if (_tracker.TryConsumeSavingFallbackReminder(out string hudMsg))
            {
                ShowPreSleepHudWarning(hudMsg);
            }
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 存档前兜底提醒时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    private void OnReturnedToTitle(object? sender, ReturnedToTitleEventArgs e)
    {
        try
        {
            _activeBannerTicksRemaining = 0;
            _activeBannerText = null;
            _tracker.OnReturnedToTitle();
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 返回标题重置会话状态时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    private void HandleReturnToTitleWithoutSaving()
    {
        try
        {
            string folder = _tracker.CurrentResult?.SaveFolder ?? Constants.SaveFolderName ?? string.Empty;
            _tracker.OnUserChoseReturnToTitle();
            _monitor.Log($"[SaveGuard] 玩家选择「返回标题画面（不存档）」，正在退出存档 '{folder}' 且不写盘。", LogLevel.Info);
            Game1.ExitToTitle();
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 执行返回标题画面时发生异常：{ex.Message}", LogLevel.Error);
        }
    }

    private void HandleContinueAnyway()
    {
        try
        {
            string folder = _tracker.CurrentResult?.SaveFolder ?? Constants.SaveFolderName ?? string.Empty;
            _tracker.OnUserChoseContinueAnyway();
            _monitor.Log($"[SaveGuard] 玩家选择「我知道了，继续玩」（存档 '{folder}'），将在睡前进行一次 HUD 二次提醒。", LogLevel.Info);
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 记录继续游玩状态时发生异常：{ex.Message}", LogLevel.Warn);
        }
    }

    /// <summary>
    /// 弹窗绘制出现异常时的回调：清除待展示标记，只记一次日志并通过 HUD 告知玩家提醒没能显示。
    /// </summary>
    private void HandlePromptDrawFailed(Exception ex)
    {
        _tracker.DismissPendingPrompt();
        _monitor.Log(
            $"[SaveGuard] 存档保护提醒没能显示（弹窗绘制异常，已自动关闭并放行）：{ex.Message}",
            LogLevel.Warn);
        SaveGuardMenu.TryShowPromptFailedHudNotice();
    }

    private void ShowPreSleepHudWarning(string message)
    {
        _monitor.Log($"[SaveGuard] 已触发睡前二次 HUD 提醒：{message}", LogLevel.Warn);
        string normalized = SaveGuardMenu.NormalizeForGameFont(Game1.smallFont, message);
        _activeBannerText = normalized;
        _activeBannerTicksRemaining = 540; // 约 9 秒，确保在床铺「今晚要睡了吗？」对话框打开期间全程置顶可见
        var hud = new HUDMessage(normalized, HUDMessage.error_type)
        {
            timeLeft = 9000f
        };
        Game1.addHUDMessage(hud);
    }

    /// <summary>
    /// 当床铺「今晚要睡了吗？」等底部对话框打开时，原版左下角 HUDMessage 会被宽对话框遮挡；
    /// 此处在活动菜单上方顶部居中绘制不遮挡选项的醒目警示横幅。
    /// </summary>
    private void OnRenderedActiveMenu(object? sender, RenderedActiveMenuEventArgs e)
    {
        try
        {
            if (_activeBannerTicksRemaining <= 0 ||
                string.IsNullOrWhiteSpace(_activeBannerText) ||
                Game1.activeClickableMenu is null or SaveGuardMenu)
            {
                return;
            }

            SpriteBatch b = e.SpriteBatch;
            int vpW = Game1.uiViewport.Width;
            int maxBoxW = Math.Clamp(vpW - 160, 560, 1080);
            Vector2 rawSize = Game1.smallFont.MeasureString(_activeBannerText);
            int padX = 28;
            int padY = 18;
            int boxW = Math.Min(maxBoxW, (int)rawSize.X + padX * 2 + 12);
            int boxX = (vpW - boxW) / 2;
            int boxY = 36;

            // 若单行超宽则自动分成两行展示
            var lines = new List<string>();
            if (rawSize.X <= boxW - padX * 2)
            {
                lines.Add(_activeBannerText);
            }
            else
            {
                int mid = _activeBannerText.IndexOf('，');
                if (mid > 0 && mid < _activeBannerText.Length - 1)
                {
                    lines.Add(_activeBannerText[..(mid + 1)]);
                    lines.Add(_activeBannerText[(mid + 1)..]);
                }
                else
                {
                    lines.Add(_activeBannerText);
                }
            }

            int lineH = Math.Max(28, (int)Game1.smallFont.MeasureString("测").Y + 4);
            int boxH = padY * 2 + lines.Count * lineH;

            IClickableMenu.drawTextureBox(
                b,
                Game1.menuTexture,
                new Rectangle(0, 256, 60, 60),
                boxX,
                boxY,
                boxW,
                boxH,
                new Color(255, 232, 218),
                1f,
                drawShadow: true);

            b.Draw(Game1.staminaRect, new Rectangle(boxX + 14, boxY + 14, 6, boxH - 28), new Color(192, 48, 30));

            int ty = boxY + padY;
            foreach (string line in lines)
            {
                Utility.drawTextWithShadow(
                    b,
                    line,
                    Game1.smallFont,
                    new Vector2(boxX + padX + 6, ty),
                    new Color(132, 28, 18));
                ty += lineH;
            }
        }
        catch (Exception ex)
        {
            _monitor.Log($"[SaveGuard] 绘制睡前顶部提醒横幅时发生异常：{ex.Message}", LogLevel.Trace);
        }
    }

    private void OnCommandStatus(string command, string[] args)
    {
        SaveGuardCheckResult? res = _tracker.CurrentResult;
        if (res == null)
        {
            _monitor.Log($"[SaveGuard] 当前未载入任何存档（save-guard.json 存在={File.Exists(_saveGuardFilePath)}）。", LogLevel.Info);
            return;
        }

        _monitor.Log(
            $"[SaveGuard] Save={res.SaveFolder} | ShouldPrompt={res.ShouldPrompt} | MissingMods={res.MissingMods.Count} | ProfileMismatch={res.HasProfileMismatch} | ContinuedWithRisk={_tracker.ContinuedWithRisk} | RemindedToday={_tracker.PreSleepRemindedToday}",
            LogLevel.Info);
    }
}
