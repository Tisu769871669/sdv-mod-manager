//! V1.6 Q 节：启动加速与耗时体检（第一阶段：只读 SMAPI 启动日志 8 阶段耗时剖析器、防误判归因规则与契约占位命令）
//!
//! 核实依据（基于 SMAPI 4.5.2 `Monitor.GenerateMessagePrefix` / `SCore.LoadMods`、星露谷 1.6.15
//! `AudioCueModificationManager`、Content Patcher 2.9.1 以及 450 模组真实启动日志 + 外部毫秒采样）：
//! 1. SMAPI 日志行头固定为 `[HH:mm:ss LEVEL Source]`，精度为整秒（1000ms），相邻行相减存在 ±1s 量化误差；
//!    游戏本体 `Instance_Initialize` / `Instance_LoadContent` 自报 `elapsed = 'HH:MM:SS.fffffff'`，
//!    `Alternative Textures` 等框架自报 `finished loading in X.XX seconds`。
//! 2. `Mods loaded and ready!` 仅代表 C# 模组 `Entry()` 完成，尚未执行 `Instance_LoadContent`、`GameLaunched`、
//!    Content Patcher 首帧解析与失效传播以及语言切换二次传播；真正的标题画面就绪锚点为首帧完成后的
//!    `Context: locale set to <locale>`（无语言切换时回退为 `Type 'help' for help` 之后的首帧 `Propagated ... core assets`
//!    或 `Window_ClientSizeChanged`），与外部 Win32 主窗口消息队列恢复响应时刻误差 < 0.5 秒。
//! 3. 防误判铁律：
//!    - `Loaded N mods` / `No update keys` 列表末尾到 `Launching mods...` 之间的间隔属于全体 C# 模组批量准备，绝不算给列表最后一行模组；
//!    - Content Patcher 首帧 `Requested cache invalidation` 前的静默解析期属于全体 CP 内容包联合求值，绝不算给期间碰巧打印警告的单个包；
//!    - `Propagated ... core assets (..., Data/AudioChanges, ...)` 期间的同步音频解压属于全体未流式音频改动共同开销，不强扣到单个音乐包；
//!    - 单次相邻行 1 秒跳变可能只是跨秒边界（如 `.995 -> .005`），必须单次 >= 2 秒或同模组多次累计 >= 3 秒才进入高置信度慢模组榜单。

use super::*;
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};

/// 启动历史结构化记录保留上限（SQLite `boot_runs` 表）
pub const BOOT_RUN_RETENTION_LIMIT: usize = 50;
/// 启动原始日志快照保留上限（`./data/boot_logs/<run_id>.txt`）
pub const BOOT_LOG_RETENTION_LIMIT: usize = 20;
/// 单份启动日志快照截断上限（2 MiB）
pub const BOOT_LOG_MAX_BYTES: usize = 2 * 1024 * 1024;
/// 实时启动跟踪安全上限（600 秒）
pub const BOOT_TRACK_TIMEOUT_MS: u64 = 600_000;
/// 极简环境或英文原版无语言切换时的静默就绪兜底阈值（5 秒）
pub const BOOT_QUIET_FALLBACK_MS: u64 = 5_000;

/// 持久化在 SQLite `boot_runs` 表中的轻量模组套件快照条目（供前后两次启动对比）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootSuiteSnapshotItem {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub installed_version: String,
    pub effective_enabled: bool,
    #[serde(default)]
    pub is_builtin: bool,
}

/// 持久化在 SQLite `boot_runs` 表中的完整启动记录载荷
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StoredBootRun {
    pub summary: BootRunSummary,
    pub breakdown: BootTimingBreakdown,
    #[serde(default)]
    pub suite_snapshot: Vec<BootSuiteSnapshotItem>,
}

/// 判断单个组件是否实际处于 SMAPI 可加载的启用状态（自身与任意外层目录均不以 `.` 开头）
pub(crate) fn is_component_effectively_enabled(c: &ModComponent) -> bool {
    c.enabled
        && !c.parent_disabled
        && !c
            .rel_path
            .split(['/', '\\'])
            .any(|seg| seg.starts_with('.'))
}

/// 判断模组套件是否实际处于启用状态
pub(crate) fn is_suite_effectively_enabled(s: &ModSuite) -> bool {
    if !s.components.is_empty() {
        s.components.iter().any(is_component_effectively_enabled)
    } else {
        s.enabled_state != "disabled" && !s.parent_disabled
    }
}

/// 在套件列表中查找 `SinZational Speedy Solutions` 与 `Stardropium`
pub(crate) fn find_sinz_and_stardropium(
    suites: &[ModSuite],
) -> (Option<&ModSuite>, Option<&ModSuite>) {
    let matches_uid_or_name = |s: &ModSuite, uid: &str, name: &str| {
        let name_key = normalize_mod_lookup_key(name);
        s.primary_unique_id.eq_ignore_ascii_case(uid)
            || normalize_mod_lookup_key(&s.display_name) == name_key
            || s.components.iter().any(|c| {
                c.unique_id.eq_ignore_ascii_case(uid)
                    || normalize_mod_lookup_key(&c.name) == name_key
            })
    };
    let sinz = suites
        .iter()
        .find(|s| matches_uid_or_name(s, "SinZ.SpeedySolutions", "SinZational Speedy Solutions"));
    let stardropium = suites
        .iter()
        .find(|s| matches_uid_or_name(s, "Arshia1381.Stardropium", "Stardropium"));
    (sinz, stardropium)
}

/// 只读检查 `SinZational Speedy Solutions` 的 `config.json` 中是否显式开启了 `EnableImageCache: true`
pub(crate) fn is_sinz_image_cache_explicitly_enabled(mods_root: &Path, sinz: &ModSuite) -> bool {
    for c in &sinz.components {
        if !is_component_effectively_enabled(c) {
            continue;
        }
        if let Ok(dir) = checked_existing(mods_root, &c.rel_path) {
            let cfg_file = dir.join("config.json");
            if long_path(&cfg_file).is_file() {
                if let Ok(v) = jsonc::read(&cfg_file) {
                    if let Some(val) = v
                        .as_object()
                        .and_then(|m| {
                            m.iter()
                                .find(|(k, _)| k.eq_ignore_ascii_case("EnableImageCache"))
                        })
                        .map(|(_, val)| val)
                    {
                        if matches!(val, Value::Bool(true))
                            || matches!(val, Value::String(s) if s.trim().eq_ignore_ascii_case("true"))
                        {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// 生成停用 SinZ 冲突模组的结构化建议操作：
/// 仅当本地库中 SinZ 与 Stardropium 均实际启用，且（若传入 `mods_root`）SinZ 未显式开启 `EnableImageCache: true` 时返回 `Some`。
pub(crate) fn build_sinz_disable_suggested_action(
    mods_root: Option<&Path>,
    suites: &[ModSuite],
) -> Option<BootAdvisorySuggestedAction> {
    let (sinz, stardropium) = find_sinz_and_stardropium(suites);
    let (Some(sinz), Some(stardropium)) = (sinz, stardropium) else {
        return None;
    };
    if !is_suite_effectively_enabled(sinz) || !is_suite_effectively_enabled(stardropium) {
        return None;
    }
    if mods_root.is_some_and(|mr| is_sinz_image_cache_explicitly_enabled(mr, sinz)) {
        return None;
    }
    Some(BootAdvisorySuggestedAction {
        kind: "toggle_mods".into(),
        target_type: "suite".into(),
        suite_key: sinz.suite_key.clone(),
        display_name: sinz.display_name.clone(),
        enable: false,
        currently_enabled: true,
        consequence_zh: "停用 SinZational Speedy Solutions 后，改由 Stardropium 接管贴图缓存并配合「[管家] 音乐边播边读」，沙盒实测可省下十几到二十多秒启动时间，同时修好它的多线程音频竞争导致的丢音效报错；但它另外开启的游戏内切地图加速（EnableSlowGameLocationLoaderBypass）这部分尚未做长玩实测。停用走管家事务，可随时在「后悔药」里一键还原。".into(),
    })
}

/// 按当前模组库实时状态（含 SinZ 的 `EnableImageCache` 实时配置）刷新体检建议中的结构化建议操作，
/// 确保历史记录与实时预览遵守同一门控。
pub(crate) fn refresh_advisory_actions(
    advisories: &mut [BootHealthAdvisory],
    suites: &[ModSuite],
    mods_root: Option<&Path>,
) {
    let (sinz, stardropium) = find_sinz_and_stardropium(suites);
    let suggested = build_sinz_disable_suggested_action(mods_root, suites);
    for adv in advisories.iter_mut() {
        if adv.advisory_id == "stardropium_sinz_cache_conflict" {
            let mut related = Vec::new();
            if let Some(s) = sinz {
                related.push(s.suite_key.clone());
            }
            if let Some(st) = stardropium {
                if !related.contains(&st.suite_key) {
                    related.push(st.suite_key.clone());
                }
            }
            if !related.is_empty() {
                adv.related_suite_keys = related;
            }
            if let Some(act) = &suggested {
                adv.action_kind = "toggle_mods".into();
                adv.action_target = Some(act.suite_key.clone());
                adv.suggested_action = Some(act.clone());
            } else {
                adv.suggested_action = None;
                adv.action_kind = if sinz.is_some() {
                    "open_mod_config".into()
                } else {
                    "none".into()
                };
                adv.action_target = sinz.map(|s| s.suite_key.clone());
            }
        }
    }
}

/// 日志单行解析结构（仅保留启动阶段分析所需字段）
struct BootLine<'a> {
    line_no: u64,
    rel_ms: u64,
    src: &'a str,
    msg: &'a str,
}

/// 将 SMAPI 把 `[`、`]` 替换成 `(`、`)` 后的显示名规范化为小写比较键，兼容 `[CP]` 与 `(CP)` 双向匹配
pub(crate) fn normalize_mod_lookup_key(s: &str) -> String {
    s.trim().replace('[', "(").replace(']', ")").to_lowercase()
}

fn parse_hms_seconds(hms: &str) -> Option<i64> {
    let t = chrono::NaiveTime::parse_from_str(hms, "%H:%M:%S").ok()?;
    Some(i64::from(chrono::Timelike::num_seconds_from_midnight(&t)))
}

/// 解析游戏本体 `elapsed = 'HH:MM:SS.fffffff'` 为毫秒
fn parse_game_elapsed_ms(msg: &str) -> Option<u64> {
    let cap = re!(r"elapsed\s*=\s*'(\d+):(\d+):(\d+(?:\.\d+)?)'").captures(msg)?;
    let h: f64 = cap[1].parse().ok()?;
    let m: f64 = cap[2].parse().ok()?;
    let s: f64 = cap[3].parse().ok()?;
    Some(((h * 3600.0 + m * 60.0 + s) * 1000.0).round() as u64)
}

/// 判断显卡名是否为常见核显（Intel UHD / Iris / RaptorLake / AlderLake Mobile Graphics 或 AMD Radeon(TM) Graphics 集显）
pub(crate) fn detect_integrated_gpu(gpu_name: &str) -> bool {
    let g = gpu_name.trim().to_ascii_lowercase();
    if g.is_empty() {
        return false;
    }
    if g.contains("nvidia") || g.contains("geforce") || g.contains("rtx") || g.contains("gtx") {
        return false;
    }
    if g.contains("intel") && !g.contains("arc") {
        return true;
    }
    if g == "amd radeon(tm) graphics" || g.contains("radeon vega") || g.contains("radeon graphics")
    {
        return !g.contains("rx ");
    }
    false
}

/// 只读剖析单份 SMAPI 日志原文的启动耗时 8 阶段拆分、高置信度慢模组归因与体检建议
pub fn analyze_smapi_boot_log(text: &str, suites: &[ModSuite]) -> BootTimingBreakdown {
    let mut suite_lookup: HashMap<String, &ModSuite> = HashMap::new();
    for s in suites {
        suite_lookup.insert(s.display_name.to_lowercase(), s);
        suite_lookup.insert(normalize_mod_lookup_key(&s.display_name), s);
        for c in &s.components {
            for k in [&c.name, &c.unique_id] {
                suite_lookup.insert(k.to_lowercase(), s);
                suite_lookup.insert(normalize_mod_lookup_key(k), s);
            }
        }
    }
    let lookup_suite = |name: &str| -> Option<&ModSuite> {
        let low = name.trim().to_lowercase();
        suite_lookup
            .get(&low)
            .copied()
            .or_else(|| suite_lookup.get(&normalize_mod_lookup_key(name)).copied())
    };

    let line_re = re!(r"^\[(\d{2}:\d{2}:\d{2})\s+([A-Z]+)\s+(.+?)\]\s*(.*)");
    let mut boot_lines: Vec<BootLine<'_>> = Vec::new();
    let mut start_sec: Option<i64> = None;

    for (idx, raw) in text.lines().enumerate() {
        let trimmed = raw.trim_start_matches('\u{feff}');
        let Some(cap) = line_re.captures(trimmed) else {
            continue;
        };
        let Some(sec) = parse_hms_seconds(&cap[1]) else {
            continue;
        };
        let s0 = *start_sec.get_or_insert(sec);
        let rel_ms = (sec - s0).rem_euclid(86400) as u64 * 1000;
        let src = cap.get(3).map(|m| m.as_str()).unwrap_or("");
        let msg = cap.get(4).map(|m| m.as_str().trim_end()).unwrap_or("");

        // 一旦进入读档、建档、玩家手输控制台命令或退出流程，即停止采集启动期锚点，避免把游玩期日志混入启动耗时
        if (src == "SMAPI"
            && (msg.starts_with("Context: loaded save '")
                || msg.starts_with("Context: before save")
                || msg.starts_with("Context: after save")
                || msg.starts_with("$>")
                || msg == "Disposing..."))
            || msg.contains("Game has ended. Press any key to exit.")
        {
            break;
        }

        boot_lines.push(BootLine {
            line_no: idx as u64 + 1,
            rel_ms,
            src,
            msg,
        });
    }

    if boot_lines.is_empty() {
        return BootTimingBreakdown {
            timing_source: "log_seconds".into(),
            precision_ms: 1000,
            ..Default::default()
        };
    }

    // 扫描关键生命周期锚点
    let mut loaded_mods: u64 = 0;
    let mut loaded_packs: u64 = 0;
    let mut gpu_name: Option<String> = None;
    let mut load_content_internal_ms: Option<u64> = None;

    let first_anchor = (boot_lines[0].line_no, boot_lines[0].rel_ms);
    let mut meta_anchor: Option<(u64, u64)> = None;
    let mut load_mods_anchor: Option<(u64, u64)> = None;
    let mut mods_ready_anchor: Option<(u64, u64)> = None;
    let mut load_content_end_anchor: Option<(u64, u64)> = None;
    let mut console_help_anchor: Option<(u64, u64)> = None;
    let mut cp_tick1_start_anchor: Option<(u64, u64)> = None;
    let mut cp_inv1_anchor: Option<(u64, u64)> = None;
    let mut prop1_core_anchor: Option<(u64, u64)> = None;
    let mut locale_switch_start_anchor: Option<(u64, u64)> = None;
    let mut cp_inv2_anchor: Option<(u64, u64)> = None;
    let mut locale_ready_anchor: Option<(u64, u64)> = None;
    let mut window_size_after_ready_anchor: Option<(u64, u64)> = None;

    // 统计辅助：音频改动包列表、UI Cursors 重复合成包、SinZ 音频文件锁竞争报错、Stardropium 避让图片缓存冲突、GameLaunched 活跃框架
    let mut audio_change_packs: Vec<String> = Vec::new();
    let mut has_builtin_music_stream = false;
    let mut has_speedy_audio_lock_race = false;
    let mut has_stardropium_sinz_cache_delegation = false;
    let mut launched_frameworks: Vec<String> = Vec::new();

    for bl in &boot_lines {
        if bl.src == "SMAPI" {
            if meta_anchor.is_none() && bl.msg.starts_with("Loading mod metadata...") {
                meta_anchor = Some((bl.line_no, bl.rel_ms));
            } else if load_mods_anchor.is_none() && bl.msg.starts_with("Loading mods...") {
                load_mods_anchor = Some((bl.line_no, bl.rel_ms));
            } else if let Some(c) =
                re!(r"(?i)^Loaded (\d+) (mods?|content packs?)").captures(bl.msg)
            {
                let n: u64 = c[1].parse().unwrap_or(0);
                if c[2].to_ascii_lowercase().starts_with('m') {
                    loaded_mods = n;
                } else {
                    loaded_packs = n;
                }
            } else if mods_ready_anchor.is_none() && bl.msg.contains("Mods loaded and ready") {
                mods_ready_anchor = Some((bl.line_no, bl.rel_ms));
            } else if let Some(g) = bl.msg.strip_prefix("Running on GPU:") {
                gpu_name = Some(g.trim().to_owned());
            } else if console_help_anchor.is_none() && bl.msg.starts_with("Type 'help' for help") {
                console_help_anchor = Some((bl.line_no, bl.rel_ms));
            } else if bl.msg.starts_with("Context: locale set to ") {
                locale_ready_anchor = Some((bl.line_no, bl.rel_ms));
            }

            if !bl.msg.trim_start().starts_with("Skipped ")
                && (bl.msg.contains("SdvModManager.MusicStream") || bl.msg.contains("音乐边播边读"))
            {
                has_builtin_music_stream = true;
            }
            if bl.msg.contains("edited Data/AudioChanges") {
                if let Some(c) = re!(
                    r"Content Patcher edited Data/AudioChanges \(for the '(.+?)' content pack\)"
                )
                .captures(bl.msg)
                {
                    let pack = c[1].trim().to_owned();
                    if !audio_change_packs.contains(&pack) {
                        audio_change_packs.push(pack);
                    }
                } else if let Some((m_name, _)) = bl.msg.split_once(" edited Data/AudioChanges") {
                    let m_name = m_name.trim().to_owned();
                    if !audio_change_packs.contains(&m_name) {
                        audio_change_packs.push(m_name);
                    }
                }
            }
        }

        if bl.src == "game" {
            if bl.msg.starts_with("Instance_LoadContent() finished") {
                load_content_end_anchor = Some((bl.line_no, bl.rel_ms));
                load_content_internal_ms = parse_game_elapsed_ms(bl.msg);
            } else if locale_switch_start_anchor.is_none()
                && bl
                    .msg
                    .contains("LocalizedContentManager.CurrentLanguageCode CHANGING")
            {
                locale_switch_start_anchor = Some((bl.line_no, bl.rel_ms));
            } else if locale_ready_anchor.is_some()
                && bl.msg.starts_with("Window_ClientSizeChanged()")
            {
                if let Some((_, loc_ms)) = locale_ready_anchor {
                    if bl.rel_ms <= loc_ms + 2000 {
                        window_size_after_ready_anchor = Some((bl.line_no, bl.rel_ms));
                    }
                }
            }
        }

        // 检测 Stardropium 因检测到 SinZational Speedy Solutions 而主动退让图片缓存
        if bl.src.eq_ignore_ascii_case("Stardropium")
            && bl.msg.contains("Delegating ModContentManager image cache")
            && bl.msg.contains("SinZational Speedy Solutions")
        {
            has_stardropium_sinz_cache_delegation = true;
        }

        // 记录 GameLaunched 期间常见重负载框架
        if load_content_end_anchor.is_some() && cp_tick1_start_anchor.is_none() {
            for fw in [
                "Fashion Sense",
                "Alternative Textures",
                "Custom Companions",
                "Better Crafting",
                "Generic Mod Config Menu",
                "Json Assets",
                "SpaceCore",
            ] {
                if bl.src.eq_ignore_ascii_case(fw) && !launched_frameworks.iter().any(|x| x == fw) {
                    launched_frameworks.push(fw.to_owned());
                }
            }
        }

        // Content Patcher 首帧开始与两轮缓存失效锚点
        if mods_ready_anchor.is_some() && bl.src.eq_ignore_ascii_case("Content Patcher") {
            if cp_tick1_start_anchor.is_none()
                && (bl.msg.contains(" custom token")
                    || bl
                        .msg
                        .starts_with("Some content packs haven't been updated")
                    || bl
                        .msg
                        .starts_with("Requested cache invalidation for all assets"))
            {
                cp_tick1_start_anchor = Some((bl.line_no, bl.rel_ms));
            }
            if bl
                .msg
                .starts_with("Requested cache invalidation for all assets")
            {
                if cp_inv1_anchor.is_none() {
                    cp_inv1_anchor = Some((bl.line_no, bl.rel_ms));
                } else if cp_inv2_anchor.is_none() {
                    cp_inv2_anchor = Some((bl.line_no, bl.rel_ms));
                }
            }
        }
    }

    // 同时检查全文堆栈中是否出现 SinZ.SpeedySolutions 的并发文件锁冲突标记
    if !has_speedy_audio_lock_race
        && text.contains("ApplyCueModification_PatchedBy<SinZ.SpeedySolutions>")
        && (text.contains("IOException") || text.contains("IndexOutOfRangeException"))
    {
        has_speedy_audio_lock_race = true;
    }

    // 扫描首轮 CP 失效后到语言切换（或二轮 CP 失效）前的最后一次核心资源传播完成行
    let stage8_start_probe = locale_switch_start_anchor.or(cp_inv2_anchor);
    if let Some((inv1_line, _)) = cp_inv1_anchor {
        let upper_line = stage8_start_probe.map(|(l, _)| l).unwrap_or(u64::MAX);
        for (idx, raw) in text.lines().enumerate() {
            let lno = idx as u64 + 1;
            if lno <= inv1_line || lno >= upper_line {
                continue;
            }
            if raw.contains("Invalidated ") || raw.trim_start().starts_with("Propagated ") {
                // 取最近一条带时间戳的记录时间
                if let Some(bl) = boot_lines.iter().rfind(|b| b.line_no <= lno) {
                    prop1_core_anchor = Some((lno, bl.rel_ms));
                }
            }
        }
    }

    // 判定标题画面真正就绪锚点
    let (reached_title_ready, title_ready_anchor_kind, title_ready_pair) =
        if let Some(pair) = window_size_after_ready_anchor.or(locale_ready_anchor) {
            (
                mods_ready_anchor.is_some(),
                Some(
                    if window_size_after_ready_anchor.is_some() {
                        "window_client_size"
                    } else {
                        "locale_set"
                    }
                    .to_owned(),
                ),
                Some(pair),
            )
        } else if mods_ready_anchor.is_some() && prop1_core_anchor.is_some() {
            (
                true,
                Some("first_tick_propagated".to_owned()),
                prop1_core_anchor,
            )
        } else if mods_ready_anchor.is_some()
            && console_help_anchor.is_some()
            && cp_tick1_start_anchor.is_none()
            && cp_inv1_anchor.is_none()
            && locale_switch_start_anchor.is_none()
        {
            (
                true,
                Some("console_help_fallback".to_owned()),
                console_help_anchor,
            )
        } else {
            (false, None, None)
        };

    let mods_ready_ms = mods_ready_anchor.map(|(_, ms)| ms);
    let total_to_title_ms = title_ready_pair.map(|(_, ms)| ms);
    let final_end = title_ready_pair.unwrap_or_else(|| {
        let last = boot_lines.last().unwrap();
        (last.line_no, last.rel_ms)
    });

    // 单调递增钳位各阶段边界，确保在部分小模组包跳过某些可选阶段时 8 个阶段首尾严丝合缝、绝不倒挂
    let clamp_pair = |opt: Option<(u64, u64)>, prev: (u64, u64), cap: (u64, u64)| -> (u64, u64) {
        match opt {
            Some((l, ms)) => (l.clamp(prev.0, cap.0), ms.clamp(prev.1, cap.1)),
            None => prev,
        }
    };

    let b0 = first_anchor;
    let b1 = clamp_pair(meta_anchor, b0, final_end);
    let b2 = clamp_pair(load_mods_anchor, b1, final_end);
    let b3 = clamp_pair(mods_ready_anchor, b2, final_end);
    let b4 = clamp_pair(
        console_help_anchor.or(load_content_end_anchor),
        b3,
        final_end,
    );
    let b5 = clamp_pair(cp_tick1_start_anchor, b4, final_end);
    let b6 = clamp_pair(cp_inv1_anchor, b5, final_end);
    // 若未触发语言切换（如英文原版），阶段 7 延续至首帧传播完成或最终就绪点，避免把首帧资源耗时误归入阶段 8
    let b7 = clamp_pair(
        stage8_start_probe
            .or(prop1_core_anchor)
            .or_else(|| cp_inv1_anchor.map(|_| final_end)),
        b6,
        final_end,
    );
    let b8 = final_end;

    // 评估阶段 7 中音频改动是否产生了明显的同步阻塞间隔（仅统计 `edited Data/AudioChanges` 连续块，避免把后续其他资源的失效汇总行混入）
    let mut audio_propagation_gap_ms: u64 = 0;
    if let Some(first_audio_idx) = boot_lines.iter().position(|b| {
        b.line_no >= b6.0 && b.line_no <= b7.0 && b.msg.contains("edited Data/AudioChanges")
    }) {
        let mut last_audio_idx = first_audio_idx;
        for (i, b) in boot_lines.iter().enumerate().skip(first_audio_idx) {
            if b.line_no > b7.0 {
                break;
            }
            if b.msg.contains("edited Data/AudioChanges") {
                last_audio_idx = i;
            }
        }
        // 标准原版管线的音频同步解压紧接在最后一条 `edited Data/AudioChanges` 之后、下一个资源开始加载之前发生
        let a_ms = boot_lines[first_audio_idx].rel_ms;
        let next_ms = boot_lines
            .get(last_audio_idx + 1)
            .map(|b| b.rel_ms)
            .unwrap_or(b7.1);
        audio_propagation_gap_ms = next_ms.saturating_sub(a_ms);
    }
    // 兜底：若音频解压发生在 `Invalidated ... Data/AudioChanges` 汇总行之后，检查 b6..=b7 对应单步跳变
    for w in boot_lines.windows(2) {
        if w[0].line_no >= b6.0
            && w[1].line_no <= b7.0
            && w[0].msg.starts_with("Invalidated ")
            && w[0].msg.contains("Data/AudioChanges")
        {
            audio_propagation_gap_ms =
                audio_propagation_gap_ms.max(w[1].rel_ms.saturating_sub(w[0].rel_ms));
        }
    }

    // ─────────────────── 提取高置信度慢模组归因 ───────────────────
    #[derive(Default)]
    struct ModAccum {
        raw_name: String,
        duration_ms: u64,
        hit_count: u64,
        stage_key: String,
        evidence_kind: String,
        confidence: String,
        assets: Vec<String>,
        lines: Vec<u64>,
    }
    let mut mod_accums: HashMap<String, ModAccum> = HashMap::new();
    let mut cursors_ui_packs: Vec<(String, u64)> = Vec::new();

    let stage_for_line = |lno: u64| -> &'static str {
        if lno <= b1.0 {
            "smapi_init"
        } else if lno <= b2.0 {
            "mod_metadata_scan"
        } else if lno <= b3.0 {
            "dll_load_and_entry"
        } else if lno <= b4.0 {
            "game_load_content"
        } else if lno <= b5.0 {
            "game_launched_event"
        } else if lno <= b6.0 {
            "cp_first_tick_parse"
        } else if lno <= b7.0 {
            "first_tick_asset_propagation"
        } else {
            "locale_switch_propagation"
        }
    };

    // 1. 模组自报精确耗时（如 Alternative Textures: `[Pack] finished loading in X.XX seconds`）
    let self_timing_re = re!(
        r"(?i)(?:took |loaded in |loading in |load time: |finished in |finished loading in )([\d,.]+)\s*(ms|milliseconds?|s(?:econds?)?)\b"
    );
    for bl in &boot_lines {
        if matches!(bl.src, "SMAPI" | "game") {
            continue;
        }
        if let Some(cap) = self_timing_re.captures(bl.msg) {
            let val: f64 = cap[1].replace(',', "").parse().unwrap_or(0.0);
            let ms = (val
                * if cap[2].to_ascii_lowercase().starts_with('s') {
                    1000.0
                } else {
                    1.0
                })
            .round() as u64;
            if ms == 0 {
                continue;
            }
            let prefix = bl.msg.split_once(&cap[0]).map(|p| p.0.trim()).unwrap_or("");
            let pack_name = if let Some(t) = re!(r"^(?:'([^']+)'|\[([^\]]+)\])").captures(prefix) {
                t.get(1)
                    .or_else(|| t.get(2))
                    .map(|m| m.as_str().trim())
                    .unwrap_or(bl.src)
            } else {
                bl.src
            };
            let key = format!("self|{}", normalize_mod_lookup_key(pack_name));
            let entry = mod_accums.entry(key).or_insert_with(|| ModAccum {
                raw_name: pack_name.to_owned(),
                stage_key: stage_for_line(bl.line_no).into(),
                evidence_kind: "self_reported".into(),
                confidence: "exact".into(),
                ..Default::default()
            });
            entry.duration_ms += ms;
            entry.hit_count += 1;
            if entry.lines.len() < 10 {
                entry.lines.push(bl.line_no);
            }
        }
    }

    // 2. SMAPI 资源编辑/加载后置时间戳差（仅当前一行同属活跃资源加载链时归因，防跨阶段空白误判）
    let cp_asset_re = re!(
        r"^Content Patcher (?:edited|loaded asset) '?([^'(\s]+)'? \(for the '(.+?)' content pack\)\.$"
    );
    let dll_asset_re = re!(r"^(.+?) (?:edited|loaded asset) '?([^']+?)'?\.$");
    for pair in boot_lines.windows(2) {
        let (prev, cur) = (&pair[0], &pair[1]);
        if cur.src != "SMAPI" {
            continue;
        }
        let dt_ms = cur.rel_ms.saturating_sub(prev.rel_ms);
        if dt_ms == 0 {
            continue;
        }
        // 前一行必须是紧邻的资源加载或同一轮失效链，绝不能是静默解析期或无关日志；
        // 且若前一行是 `edited Data/AudioChanges` 而当前行不是，间隔多为同步音频解压阻塞（未装 Event Lookup 时尤为常见），绝不冤枉下一个被编辑的资源包
        if prev.msg.contains("edited Data/AudioChanges") && !cur.msg.contains("Data/AudioChanges") {
            continue;
        }
        let prev_in_asset_chain = prev.msg.starts_with("Loading ")
            || prev.msg.contains(" edited ")
            || prev.msg.contains(" loaded asset ")
            || prev.msg.starts_with("Requested cache invalidation")
            || prev.msg.starts_with("Invalidated ");
        if !prev_in_asset_chain {
            continue;
        }
        let parsed = if let Some(c) = cp_asset_re.captures(cur.msg) {
            Some((
                c.get(2).map(|m| m.as_str().trim()).unwrap_or(""),
                c.get(1).map(|m| m.as_str().trim()).unwrap_or(""),
            ))
        } else if let Some(c) = dll_asset_re.captures(cur.msg) {
            let mod_name = c.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            let asset_name = c.get(2).map(|m| m.as_str().trim()).unwrap_or("");
            if mod_name == "Content Patcher" || mod_name.starts_with("Invalidated") {
                None
            } else {
                Some((mod_name, asset_name))
            }
        } else {
            None
        };
        let Some((mod_name, asset_name)) = parsed else {
            continue;
        };
        let key = format!("asset|{}", normalize_mod_lookup_key(mod_name));
        let entry = mod_accums.entry(key).or_insert_with(|| ModAccum {
            raw_name: mod_name.to_owned(),
            stage_key: stage_for_line(cur.line_no).into(),
            evidence_kind: "smapi_asset_edit".into(),
            confidence: "high".into(),
            ..Default::default()
        });
        entry.duration_ms += dt_ms;
        entry.hit_count += 1;
        let base_asset = asset_name
            .strip_suffix(".zh-CN")
            .unwrap_or(asset_name)
            .to_owned();
        if !entry.assets.contains(&base_asset) && entry.assets.len() < 5 {
            entry.assets.push(base_asset.clone());
        }
        if entry.lines.len() < 10 {
            entry.lines.push(cur.line_no);
        }
        if base_asset.eq_ignore_ascii_case("LooseSprites/Cursors") {
            if let Some(existing) = cursors_ui_packs
                .iter_mut()
                .find(|(n, _)| normalize_mod_lookup_key(n) == normalize_mod_lookup_key(mod_name))
            {
                existing.1 += dt_ms;
            } else {
                cursors_ui_packs.push((mod_name.to_owned(), dt_ms));
            }
        }
    }

    // 3. GameLaunched 期间 Fashion Sense 连续按包加载块（`Loading ... from pack: <Name> <ver> by ...`）
    let fs_pack_re = re!(r"^Loading \w+ from pack: (.+?) \d+(?:\.\d+)+ by ");
    for pair in boot_lines.windows(2) {
        let (prev, cur) = (&pair[0], &pair[1]);
        if prev.src == "Fashion Sense" && cur.src == "Fashion Sense" {
            let dt_ms = cur.rel_ms.saturating_sub(prev.rel_ms);
            if dt_ms >= 2000 {
                if let Some(c) = fs_pack_re.captures(prev.msg) {
                    let pack_name = c[1].trim();
                    let key = format!("block|{}", normalize_mod_lookup_key(pack_name));
                    let entry = mod_accums.entry(key).or_insert_with(|| ModAccum {
                        raw_name: pack_name.to_owned(),
                        stage_key: "game_launched_event".into(),
                        evidence_kind: "exclusive_log_block".into(),
                        confidence: "high".into(),
                        ..Default::default()
                    });
                    entry.duration_ms += dt_ms;
                    entry.hit_count += 1;
                    if entry.lines.len() < 10 {
                        entry.lines.push(prev.line_no);
                    }
                }
            }
        }
    }

    // 过滤量化噪声：自报 Stopwatch 保留 >= 500ms；日志整秒相减必须 >= 2000ms（单次 >=2s 或多次累计 >=3s）
    let mut slow_mods: Vec<BootModTimingAttribution> = mod_accums
        .into_values()
        .filter(|m| {
            if m.evidence_kind == "self_reported" {
                m.duration_ms >= 500
            } else {
                (m.hit_count == 1 && m.duration_ms >= 2000)
                    || (m.hit_count >= 2 && m.duration_ms >= 3000)
            }
        })
        .map(|m| {
            let matched = lookup_suite(&m.raw_name);
            let secs = m.duration_ms as f64 / 1000.0;
            let summary_zh = match m.evidence_kind.as_str() {
                "self_reported" => format!("框架自报加载耗时 {:.2} 秒", secs),
                "smapi_asset_edit" => {
                    let target_desc = if m.assets.is_empty() {
                        "游戏资源".to_owned()
                    } else {
                        m.assets.join("、")
                    };
                    if m.hit_count > 1 {
                        format!(
                            "{} 次加载或合成 {}，累计约 {:.0} 秒",
                            m.hit_count, target_desc, secs
                        )
                    } else {
                        format!("加载或合成 {}，约 {:.0} 秒", target_desc, secs)
                    }
                }
                _ => format!("启动阶段加载素材包，约 {:.0} 秒", secs),
            };
            BootModTimingAttribution {
                mod_name: m.raw_name,
                matched_suite_key: matched.map(|s| s.suite_key.clone()),
                display_name: matched.map(|s| s.display_name.clone()),
                category: matched.map(|s| s.category.clone()),
                duration_ms: m.duration_ms,
                hit_count: m.hit_count,
                stage_key: m.stage_key,
                evidence_kind: m.evidence_kind,
                confidence: m.confidence,
                target_assets: m.assets,
                line_numbers: m.lines,
                summary_zh,
            }
        })
        .collect();
    slow_mods.sort_by(|a, b| {
        b.duration_ms
            .cmp(&a.duration_ms)
            .then_with(|| a.mod_name.cmp(&b.mod_name))
    });
    slow_mods.truncate(20);

    // ─────────────────── 构造 8 阶段结构化列表 ───────────────────
    let denom = total_to_title_ms.unwrap_or(final_end.1).max(1) as f64;
    let pct = |dur: u64| -> f64 { ((dur as f64 * 1000.0) / denom).round() / 10.0 };

    let fw_desc = if launched_frameworks.is_empty() {
        "各模组 GameLaunched 初始化".to_owned()
    } else {
        format!(
            "{} 等框架加载附加素材与注册配置菜单",
            launched_frameworks
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
                .join("、")
        )
    };
    let stage4_dur = b4.1.saturating_sub(b3.1);
    let stage4_explain = match load_content_internal_ms {
        Some(inner) if inner > stage4_dur + 1000 => format!(
            "初始化游戏图形窗口、基础字体与声库（游戏内部总耗时 {:.1} 秒，前段与模组加载并发重叠）",
            inner as f64 / 1000.0
        ),
        Some(inner) => format!(
            "初始化游戏图形窗口、基础字体与声库（耗时 {:.1} 秒）",
            inner as f64 / 1000.0
        ),
        None => "初始化游戏图形窗口、基础字体与声库".to_owned(),
    };
    let stage7_dur = b7.1.saturating_sub(b6.1);
    let stage7_explain = if audio_propagation_gap_ms >= 5000 && !audio_change_packs.is_empty() {
        let sample_packs: Vec<_> = audio_change_packs.iter().take(3).cloned().collect();
        format!(
            "这一段 {:.0} 秒，主要是首帧应用核心资源与解压音乐类改动（涉及 {} 等 {} 个音频包，其中音频应用约 {:.0} 秒）",
            stage7_dur as f64 / 1000.0,
            sample_packs.join("、"),
            audio_change_packs.len(),
            audio_propagation_gap_ms as f64 / 1000.0
        )
    } else if !audio_change_packs.is_empty() {
        format!(
            "首帧应用核心数据、人物贴图与 {} 个音频包的改动",
            audio_change_packs.len()
        )
    } else {
        "首帧使被修改的核心数据与贴图资源生效".to_owned()
    };
    let stage8_dur = b8.1.saturating_sub(b7.1);
    let stage8_explain = if stage8_dur == 0 {
        "未触发语言切换二次资源重算".to_owned()
    } else if cursors_ui_packs.len() >= 2 {
        let ui_names: Vec<_> = cursors_ui_packs
            .iter()
            .take(3)
            .map(|(n, _)| format!("「{n}」"))
            .collect();
        format!(
            "切换到中文界面后重新加载本地化文本与界面大贴图（含 {} 叠加合成界面精灵表）",
            ui_names.join("、")
        )
    } else {
        "切换到中文界面后重新加载本地化数据与界面贴图，完成后标题画面即可点击".to_owned()
    };

    let raw_stages = [
        (
            "smapi_init",
            1,
            "SMAPI 与游戏底层启动",
            b0,
            b1,
            "启动 .NET 运行时、游戏底层引擎与安全扫描".to_owned(),
            None,
        ),
        (
            "mod_metadata_scan",
            2,
            "扫描模组清单与依赖排序",
            b1,
            b2,
            "遍历 Mods 目录全部文件夹、读取 manifest.json 并计算拓扑加载顺序".to_owned(),
            None,
        ),
        (
            "dll_load_and_entry",
            3,
            "加载 C# 模组与初始化",
            b2,
            b3,
            format!(
                "加载并兼容改写 {} 个 C# 功能模组、登记 {} 个内容包并执行 Entry 初始化（整段归属全体 C# 模组）",
                loaded_mods, loaded_packs
            ),
            None,
        ),
        (
            "game_load_content",
            4,
            "游戏核心资源初始化",
            b3,
            b4,
            stage4_explain,
            load_content_internal_ms,
        ),
        (
            "game_launched_event",
            5,
            "框架启动钩子（FS / AT 等）",
            b4,
            b5,
            fw_desc,
            None,
        ),
        (
            "cp_first_tick_parse",
            6,
            "内容补丁首帧解析",
            b5,
            b6,
            format!(
                "内容补丁（Content Patcher）首帧集中解析全部内容包与动态条件（共 {} 个内容包联合求值，不归咎于单个包）",
                loaded_packs
            ),
            None,
        ),
        (
            "first_tick_asset_propagation",
            7,
            "首帧资源与音频生效",
            b6,
            b7,
            stage7_explain,
            None,
        ),
        (
            "locale_switch_propagation",
            8,
            "中文界面与大贴图就绪",
            b7,
            b8,
            stage8_explain,
            None,
        ),
    ];

    let stages: Vec<BootStageTiming> = raw_stages
        .into_iter()
        .map(|(key, order, title, s, e, explain, inner)| {
            let dur = e.1.saturating_sub(s.1);
            BootStageTiming {
                stage_key: key.into(),
                order,
                title_zh: title.into(),
                duration_ms: dur,
                share_pct: pct(dur),
                start_offset_ms: s.1,
                end_offset_ms: e.1,
                start_line: Some(s.0),
                end_line: Some(e.0),
                explain_zh: explain,
                internal_elapsed_ms: inner,
            }
        })
        .collect();

    // ─────────────────── 生成只读启动体检建议 ───────────────────
    let is_integrated_gpu = gpu_name
        .as_deref()
        .map(detect_integrated_gpu)
        .unwrap_or(false);
    let mut advisories: Vec<BootHealthAdvisory> = Vec::new();

    if audio_propagation_gap_ms >= 8000 && !has_builtin_music_stream {
        advisories.push(BootHealthAdvisory {
            advisory_id: "unstreamed_music_ogg".into(),
            severity: "recommend".into(),
            title_zh: "音乐内容包在启动时把整首歌解压进内存".into(),
            detail_zh: format!(
                "检测到首帧应用音频改动耗时约 {:.0} 秒（涉及 {} 个音频内容包）。开启「[管家] 音乐边播边读」可让大型 OGG 背景音乐改为播放时按需流式读取，只改读取方式，不改音量、循环和切歌。",
                audio_propagation_gap_ms as f64 / 1000.0,
                audio_change_packs.len()
            ),
            estimated_saving_zh: Some(format!(
                "预计可省下约 {:.0} 秒启动等待，并减少约 500 MB 内存占用（约 450 个模组的库实测）",
                (audio_propagation_gap_ms as f64 / 1000.0 * 0.85).max(5.0)
            )),
            action_kind: "apply_boot_optimization".into(),
            action_target: Some("music_stream_vorbis".into()),
            related_suite_keys: Vec::new(),
            suggested_action: None,
        });
    }

    cursors_ui_packs.sort_by_key(|p| std::cmp::Reverse(p.1));
    let total_cursors_ms: u64 = cursors_ui_packs.iter().map(|(_, ms)| *ms).sum();
    if cursors_ui_packs.len() >= 2 && total_cursors_ms >= 4000 {
        let names: Vec<String> = cursors_ui_packs
            .iter()
            .map(|(n, ms)| format!("「{n}」（约 {:.0}s）", *ms as f64 / 1000.0))
            .collect();
        let related_keys: Vec<String> = cursors_ui_packs
            .iter()
            .filter_map(|(n, _)| lookup_suite(n).map(|s| s.suite_key.clone()))
            .collect();
        let wasted_ms: u64 = cursors_ui_packs.iter().skip(1).map(|(_, ms)| *ms).sum();
        advisories.push(BootHealthAdvisory {
            advisory_id: "duplicate_ui_themes".into(),
            severity: "recommend".into(),
            title_zh: "同时开启了多套界面美化包，重复合成超大界面贴图".into(),
            detail_zh: format!(
                "本次启动期间 {} 同时反复编辑了界面总贴图 LooseSprites/Cursors，合计耗时约 {:.0} 秒。多套界面包叠加不仅白花加载时间，还容易让按钮和图标混搭错位。",
                names.join("、"),
                total_cursors_ms as f64 / 1000.0
            ),
            estimated_saving_zh: (wasted_ms >= 2000).then(|| {
                format!(
                    "在「界面美化」单选组里只留一套，预计可省下约 {:.0} 秒",
                    wasted_ms as f64 / 1000.0
                )
            }),
            action_kind: "open_exclusive_group".into(),
            action_target: Some("ui_themes".into()),
            related_suite_keys: related_keys,
            suggested_action: None,
        });
    }

    if is_integrated_gpu {
        if let Some(gpu) = &gpu_name {
            advisories.push(BootHealthAdvisory {
                advisory_id: "integrated_gpu_detected".into(),
                severity: "info".into(),
                title_zh: "游戏当前运行在核显（集成显卡）上".into(),
                detail_zh: format!(
                    "SMAPI 日志显示当前渲染显卡为「{gpu}」。若你的电脑配有独立显卡（如 RTX 系列），在 Windows「设置 → 系统 → 屏幕 → 图形」中把 StardewModdingAPI.exe 设为「高性能」可加快高清立绘与大地图贴图上传并减少切图掉帧。"
                ),
                estimated_saving_zh: None,
                action_kind: "system_graphics_guide".into(),
                action_target: None,
                related_suite_keys: Vec::new(),
                suggested_action: None,
            });
        }
    }

    if has_stardropium_sinz_cache_delegation && (total_cursors_ms >= 8000 || stage8_dur >= 10000) {
        let speedy_key = lookup_suite("SinZational Speedy Solutions")
            .or_else(|| lookup_suite("SinZ.SpeedySolutions"))
            .map(|s| s.suite_key.clone());
        let stardropium_key = lookup_suite("Stardropium")
            .or_else(|| lookup_suite("Arshia1381.Stardropium"))
            .map(|s| s.suite_key.clone());
        let mut related = Vec::new();
        if let Some(k) = &speedy_key {
            related.push(k.clone());
        }
        if let Some(k) = &stardropium_key {
            if !related.contains(k) {
                related.push(k.clone());
            }
        }
        advisories.push(BootHealthAdvisory {
            advisory_id: "stardropium_sinz_cache_conflict".into(),
            severity: "recommend".into(),
            title_zh: "Stardropium 与 SinZational Speedy Solutions 发生图片缓存避让冲突".into(),
            detail_zh: format!(
                "日志显示 Stardropium 检测到 SinZational Speedy Solutions 后主动关闭了自己的图片缓存（Delegating ModContentManager image cache），而 SinZ 默认关闭 EnableImageCache，导致界面大贴图在阶段 8 连续 3 轮无缓存重算（本阶段耗时约 {:.0} 秒）。不建议盲目开启 SinZ 图片缓存（易致内存暴涨），建议停用 SinZational Speedy Solutions，改由 Stardropium 接管缓存并配合管家的「[管家] 音乐边播边读」加速。",
                stage8_dur as f64 / 1000.0
            ),
            estimated_saving_zh: Some(
                "停用冲突的 SinZational Speedy Solutions 后，阶段 8 沙盒实测可省下十几到二十多秒"
                    .into(),
            ),
            action_kind: if speedy_key.is_some() {
                "open_mod_config".into()
            } else {
                "none".into()
            },
            action_target: speedy_key,
            related_suite_keys: related,
            suggested_action: None,
        });
    }

    if has_speedy_audio_lock_race {
        let speedy_key = lookup_suite("SinZational Speedy Solutions")
            .or_else(|| lookup_suite("SinZ.SpeedySolutions"))
            .map(|s| s.suite_key.clone());
        advisories.push(BootHealthAdvisory {
            advisory_id: "speedy_audio_file_lock_race".into(),
            severity: "warning".into(),
            title_zh: "多线程音频加速模组触发了文件占用冲突，导致部分音效加载失败".into(),
            detail_zh: "日志中捕获到 SinZational Speedy Solutions 在并发加载音频时抛出文件占用冲突（IOException / IndexOutOfRangeException）：当音乐包里有两条音频指向同一个 .wav 文件时，多线程无共享锁读取会撞车。建议在该模组设置中关闭 EnableAudioCueModificationParallelization，改用管家的「[管家] 音乐边播边读」安全提速。".into(),
            estimated_saving_zh: None,
            action_kind: if speedy_key.is_some() {
                "open_mod_config".into()
            } else {
                "none".into()
            },
            action_target: speedy_key.clone(),
            related_suite_keys: speedy_key.into_iter().collect(),
            suggested_action: None,
        });
    }

    refresh_advisory_actions(&mut advisories, suites, None);

    BootTimingBreakdown {
        timing_source: "log_seconds".into(),
        precision_ms: 1000,
        reached_title_ready,
        title_ready_anchor: title_ready_anchor_kind,
        title_ready_line: title_ready_pair.map(|(l, _)| l),
        process_spawn_ms: None,
        mods_ready_ms,
        total_to_title_ms,
        gpu_name,
        is_integrated_gpu,
        stages,
        slow_mods,
        advisories,
    }
}

// ─────────────── B1：增量启动日志跟踪器、启动历史持久化与对比 ───────────────

/// 生成排序友好且唯一的启动记录 ID
pub fn new_boot_run_id() -> String {
    format!(
        "boot_{}_{}",
        chrono::Utc::now().format("%Y%m%d_%H%M%S"),
        &id()[..6]
    )
}

/// 读取文件元数据签名（修改时间纳秒 + 字节数），用于判断本次启动是否已产生新的 SMAPI 日志
pub(crate) fn file_signature(path: &Path) -> Option<(u128, u64)> {
    let meta = long_path(path).metadata().ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((mtime, meta.len()))
}

/// 将字节串在不超过上限 `max_bytes` 处按 UTF-8 字符边界安全截断
fn truncate_utf8_bytes(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// 计算实际启用组件集合（含版本号与相对路径）的 16 位十六进制 SHA-256 短指纹
pub fn compute_mods_fingerprint(suites: &[ModSuite]) -> String {
    let mut entries: Vec<String> = Vec::new();
    for s in suites {
        for c in &s.components {
            if is_component_effectively_enabled(c) {
                entries.push(format!(
                    "{}|{}|{}",
                    c.unique_id.to_ascii_lowercase(),
                    c.installed_version,
                    c.rel_path.replace('\\', "/").to_ascii_lowercase()
                ));
            }
        }
    }
    entries.sort();
    let payload = entries.join("\n");
    let full = npc_look::sha256_hex(payload.as_bytes());
    full[..16].to_owned()
}

/// 从当前模组库提取轻量套件快照（供持久化与后续变动对比）
pub fn build_suite_snapshot(suites: &[ModSuite]) -> Vec<BootSuiteSnapshotItem> {
    let mut out: Vec<BootSuiteSnapshotItem> = suites
        .iter()
        .map(|s| BootSuiteSnapshotItem {
            suite_key: s.suite_key.clone(),
            display_name: s.display_name.clone(),
            category: s.category.clone(),
            installed_version: s.installed_version.clone(),
            effective_enabled: is_suite_effectively_enabled(s),
            is_builtin: s.is_builtin,
        })
        .collect();
    out.sort_by(|a, b| a.suite_key.cmp(&b.suite_key));
    out
}

/// 从当前模组库提取已启用的管家内置加载优化项 ID 列表
pub fn detect_applied_optimizations(suites: &[ModSuite]) -> Vec<String> {
    let mut out = Vec::new();
    let music_on = suites.iter().any(|s| {
        s.components.iter().any(|c| {
            c.unique_id
                .eq_ignore_ascii_case("SdvModManager.MusicStream")
                && is_component_effectively_enabled(c)
        })
    });
    if music_on {
        out.push("music_stream_vorbis".into());
    }
    out
}

/// 启动游戏前捕获的不可变上下文，移入后台异步监控任务中落库
#[derive(Clone)]
pub(crate) struct BootLaunchContext {
    pub run_id: String,
    pub launched_at: String,
    pub profile_id: Option<String>,
    pub profile_name: Option<String>,
    pub target_save_folder: Option<String>,
    pub fallback_game_version: Option<String>,
    pub fallback_smapi_version: Option<String>,
    pub suites: Vec<ModSuite>,
    pub suite_snapshot: Vec<BootSuiteSnapshotItem>,
    pub enabled_suite_count: u64,
    pub enabled_component_count: u64,
    pub mods_fingerprint: String,
    pub applied_optimizations: Vec<String>,
}

impl BootLaunchContext {
    pub fn capture(
        suites: Vec<ModSuite>,
        profile_id: Option<String>,
        profile_name: Option<String>,
        target_save_folder: Option<String>,
        fallback_versions: (Option<String>, Option<String>),
    ) -> Self {
        let enabled_suite_count = suites
            .iter()
            .filter(|s| !s.is_builtin && is_suite_effectively_enabled(s))
            .count() as u64;
        let enabled_component_count = suites
            .iter()
            .flat_map(|s| s.components.iter())
            .filter(|c| is_component_effectively_enabled(c))
            .count() as u64;
        let suite_snapshot = build_suite_snapshot(&suites);
        let mods_fingerprint = compute_mods_fingerprint(&suites);
        let applied_optimizations = detect_applied_optimizations(&suites);
        Self {
            run_id: new_boot_run_id(),
            launched_at: now(),
            profile_id,
            profile_name,
            target_save_folder,
            fallback_game_version: fallback_versions.0,
            fallback_smapi_version: fallback_versions.1,
            suites,
            suite_snapshot,
            enabled_suite_count,
            enabled_component_count,
            mods_fingerprint,
            applied_optimizations,
        }
    }
}

/// 零正则增量解析 SMAPI 单行行头 `[HH:mm:ss LEVEL Source] msg`
fn parse_smapi_header_fast(line: &str) -> Option<(&str, &str, &str)> {
    let trimmed = line.trim_start_matches('\u{feff}');
    if !trimmed.starts_with('[') {
        return None;
    }
    let close = trimmed.find(']')?;
    let inner = &trimmed[1..close];
    // 跳过时间戳（第一段非空白）
    let mut parts = inner.splitn(2, char::is_whitespace);
    let time_part = parts.next()?;
    if time_part.len() != 8
        || !time_part.as_bytes()[2].eq(&b':')
        || !time_part.as_bytes()[5].eq(&b':')
    {
        return None;
    }
    let rest = parts.next()?.trim_start();
    let mut rest_parts = rest.splitn(2, char::is_whitespace);
    let level = rest_parts.next()?;
    let src = rest_parts.next()?.trim();
    if src.is_empty() {
        return None;
    }
    let msg = trimmed[close + 1..].trim_start().trim_end();
    Some((level, src, msg))
}

/// 启动期间 500ms 轮询使用的纯增量日志跟踪状态机：
/// 每次仅通过 `seek(read_offset)` 读取新追加字节，零正则逐行维护当前阶段、计数与就绪判定，
/// 避免在游戏加载期反复整份重解析 800KB+ 日志抢占 CPU。
#[derive(Debug, Default)]
pub struct BootLiveTracker {
    read_offset: u64,
    partial_line: Vec<u8>,
    captured_bytes: Vec<u8>,
    pub saw_any_line: bool,
    pub line_count: u64,
    pub game_version: Option<String>,
    pub smapi_version: Option<String>,
    pub loaded_mods: u64,
    pub loaded_packs: u64,
    pub error_count: u64,
    pub warn_count: u64,
    pub process_spawn_ms: Option<u64>,
    meta_ms: Option<u64>,
    load_mods_ms: Option<u64>,
    pub mods_ready_ms: Option<u64>,
    load_content_end_ms: Option<u64>,
    console_help_ms: Option<u64>,
    cp_tick1_start_ms: Option<u64>,
    cp_inv1_ms: Option<u64>,
    prop1_core_ms: Option<u64>,
    locale_switch_start_ms: Option<u64>,
    cp_inv2_ms: Option<u64>,
    pub title_ready_ms: Option<u64>,
    last_activity_ms: Option<u64>,
    pub current_stage_order: usize,
    pub sub_phase: &'static str,
    pub reached_title_ready: bool,
    pub title_ready_anchor: Option<&'static str>,
    pub timed_out: bool,
    stopped_for_gameplay: bool,
}

impl BootLiveTracker {
    pub fn new() -> Self {
        Self {
            current_stage_order: 1,
            sub_phase: "smapi_init",
            ..Default::default()
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    /// 面向玩家的当前加载阶段大白话提示
    pub fn sub_phase_zh(&self) -> String {
        if self.reached_title_ready {
            return "游戏已到标题画面".into();
        }
        match self.sub_phase {
            "smapi_init" => "正在启动 SMAPI 与游戏底层...".into(),
            "mod_metadata_scan" => "正在扫描模组清单与依赖顺序...".into(),
            "dll_load_and_entry" => {
                if self.loaded_mods > 0 || self.loaded_packs > 0 {
                    format!(
                        "正在初始化 {} 个 C# 模组与 {} 个内容包...",
                        self.loaded_mods, self.loaded_packs
                    )
                } else {
                    "正在加载 C# 模组与初始化...".into()
                }
            }
            "game_load_content" => "C# 模组已加载，正在初始化游戏核心资源...".into(),
            "game_launched_event" => "正在执行框架启动钩子（FS / AT 等）...".into(),
            "cp_first_tick_parse" => {
                if self.loaded_packs > 0 {
                    format!("内容补丁正在解析 {} 个内容包...", self.loaded_packs)
                } else {
                    "内容补丁正在首帧解析内容包...".into()
                }
            }
            "first_tick_asset_propagation" => "正在使首帧资源与音频改动生效...".into(),
            "locale_switch_propagation" => "正在切换中文界面与合成大贴图...".into(),
            _ => "正在加载星露谷...".into(),
        }
    }

    /// 增量读取指定日志文件的新增字节，并检查静默兜底与 600 秒超时上限。
    /// 返回 `true` 表示有新内容到达或状态机进入就绪/超时状态。
    pub fn poll_file(&mut self, log_path: &Path, elapsed_ms: u64) -> AppResult<bool> {
        let mut changed = false;
        if let Ok(mut f) = fs::File::open(long_path(log_path)) {
            let file_len = f.metadata()?.len();
            if file_len < self.read_offset {
                // SMAPI 重新创建截断了 SMAPI-latest.txt，从头追踪本次新日志
                self.reset();
            }
            if file_len > self.read_offset {
                f.seek(SeekFrom::Start(self.read_offset))?;
                let mut delta = Vec::with_capacity((file_len - self.read_offset) as usize);
                f.read_to_end(&mut delta)?;
                self.read_offset += delta.len() as u64;
                if self.ingest_bytes(&delta, elapsed_ms) {
                    changed = true;
                }
            }
        }
        if self.tick_timers(elapsed_ms) {
            changed = true;
        }
        Ok(changed)
    }

    /// 增量喂入新追加的原始日志字节块（自动按换行切分并缓存跨块半行）
    pub fn ingest_bytes(&mut self, bytes: &[u8], elapsed_ms: u64) -> bool {
        if bytes.is_empty() {
            return false;
        }
        self.partial_line.extend_from_slice(bytes);
        let mut processed_any = false;
        let mut start = 0usize;
        while let Some(rel_pos) = self.partial_line[start..].iter().position(|&b| b == b'\n') {
            let end = start + rel_pos;
            let raw = &self.partial_line[start..end];
            let line = smapi_log::decode_log(raw);
            self.push_line(line.trim_end_matches('\r'), elapsed_ms);
            processed_any = true;
            start = end + 1;
        }
        if start > 0 {
            self.partial_line.drain(..start);
        }
        processed_any
    }

    /// 进程退出或结束采样时，冲刷缓存里尚未带换行的最后一行残留字节
    pub fn flush_partial(&mut self, elapsed_ms: u64) {
        if !self.partial_line.is_empty() {
            let raw = std::mem::take(&mut self.partial_line);
            let line = smapi_log::decode_log(&raw);
            self.push_line(line.trim_end_matches('\r'), elapsed_ms);
        }
    }

    /// 推进单行日志状态机（纯内存，零正则，供实时追踪与单测直接复用）
    pub fn push_line(&mut self, raw_line: &str, elapsed_ms: u64) {
        if self.reached_title_ready || self.stopped_for_gameplay {
            return;
        }
        if self.captured_bytes.len() < BOOT_LOG_MAX_BYTES {
            let remain = BOOT_LOG_MAX_BYTES - self.captured_bytes.len();
            let piece = truncate_utf8_bytes(raw_line, remain);
            self.captured_bytes.extend_from_slice(piece.as_bytes());
            if self.captured_bytes.len() < BOOT_LOG_MAX_BYTES {
                self.captured_bytes.push(b'\n');
            }
        }
        self.line_count += 1;
        self.saw_any_line = true;
        self.process_spawn_ms.get_or_insert(elapsed_ms);
        self.last_activity_ms = Some(elapsed_ms);

        let trimmed = raw_line.trim_start_matches('\u{feff}');
        if let Some((level, src, msg)) = parse_smapi_header_fast(trimmed) {
            match level {
                "ERROR" | "FATAL" | "CRASH" | "CRITICAL" => self.error_count += 1,
                "WARN" => self.warn_count += 1,
                _ => {}
            }
            if src == "SMAPI" {
                if self.smapi_version.is_none() {
                    if let Some(rest) = msg.strip_prefix("SMAPI ") {
                        if let Some((sv, after)) = rest.split_once(" with Stardew Valley ") {
                            let sv = sv.trim();
                            let gv = after.split_whitespace().next().unwrap_or("").trim();
                            if !sv.is_empty() {
                                self.smapi_version = Some(sv.to_owned());
                            }
                            if !gv.is_empty() {
                                self.game_version = Some(gv.to_owned());
                            }
                        }
                    }
                }
                if self.meta_ms.is_none() && msg.starts_with("Loading mod metadata...") {
                    self.meta_ms = Some(elapsed_ms);
                    self.advance_stage(2, "mod_metadata_scan");
                } else if self.load_mods_ms.is_none() && msg.starts_with("Loading mods...") {
                    self.load_mods_ms = Some(elapsed_ms);
                    self.advance_stage(3, "dll_load_and_entry");
                } else if let Some(rest) = msg.strip_prefix("Loaded ") {
                    let mut it = rest.split_whitespace();
                    if let (Some(num_s), Some(kind)) = (it.next(), it.next()) {
                        if let Ok(n) = num_s.parse::<u64>() {
                            let kl = kind.to_ascii_lowercase();
                            if kl.starts_with("mod") {
                                self.loaded_mods = n;
                            } else if kl.starts_with("content") {
                                self.loaded_packs = n;
                            }
                        }
                    }
                } else if self.mods_ready_ms.is_none() && msg.contains("Mods loaded and ready") {
                    self.mods_ready_ms = Some(elapsed_ms);
                    self.advance_stage(4, "game_load_content");
                } else if self.console_help_ms.is_none() && msg.starts_with("Type 'help' for help")
                {
                    self.console_help_ms = Some(elapsed_ms);
                    self.advance_stage(5, "game_launched_event");
                } else if msg.starts_with("Context: locale set to ") {
                    if self.mods_ready_ms.is_some() {
                        self.reached_title_ready = true;
                        self.title_ready_anchor = Some("locale_set");
                        self.title_ready_ms = Some(elapsed_ms);
                        self.current_stage_order = 8;
                        self.sub_phase = "title_ready";
                    }
                } else if msg.starts_with("Context: loaded save '")
                    || msg.starts_with("Context: before save")
                    || msg.starts_with("Context: after save")
                    || msg.starts_with("$>")
                {
                    self.stopped_for_gameplay = true;
                    if self.mods_ready_ms.is_some() && !self.reached_title_ready {
                        self.reached_title_ready = true;
                        self.title_ready_anchor = Some(if self.prop1_core_ms.is_some() {
                            "first_tick_propagated"
                        } else {
                            "console_help_fallback"
                        });
                        self.title_ready_ms = self.prop1_core_ms.or(Some(elapsed_ms));
                        self.current_stage_order = 8;
                        self.sub_phase = "title_ready";
                    }
                } else if msg == "Disposing..."
                    || msg.contains("Game has ended. Press any key to exit.")
                {
                    self.stopped_for_gameplay = true;
                }
            } else if src == "game" {
                if self.load_content_end_ms.is_none()
                    && msg.starts_with("Instance_LoadContent() finished")
                {
                    self.load_content_end_ms = Some(elapsed_ms);
                    self.advance_stage(5, "game_launched_event");
                } else if self.locale_switch_start_ms.is_none()
                    && msg.contains("LocalizedContentManager.CurrentLanguageCode CHANGING")
                {
                    self.locale_switch_start_ms = Some(elapsed_ms);
                    self.advance_stage(8, "locale_switch_propagation");
                }
            } else if self.mods_ready_ms.is_some() && src.eq_ignore_ascii_case("Content Patcher") {
                if self.cp_tick1_start_ms.is_none()
                    && (msg.contains(" custom token")
                        || msg.starts_with("Some content packs haven't been updated")
                        || msg.starts_with("Requested cache invalidation for all assets"))
                {
                    self.cp_tick1_start_ms = Some(elapsed_ms);
                    self.advance_stage(6, "cp_first_tick_parse");
                }
                if msg.starts_with("Requested cache invalidation for all assets") {
                    if self.cp_inv1_ms.is_none() {
                        self.cp_inv1_ms = Some(elapsed_ms);
                        self.advance_stage(7, "first_tick_asset_propagation");
                    } else if self.cp_inv2_ms.is_none() {
                        self.cp_inv2_ms = Some(elapsed_ms);
                        self.advance_stage(8, "locale_switch_propagation");
                    }
                }
            }
        } else {
            let bare = trimmed.trim_start();
            if self.cp_inv1_ms.is_some()
                && self.locale_switch_start_ms.is_none()
                && self.cp_inv2_ms.is_none()
                && bare.starts_with("Propagated ")
            {
                self.prop1_core_ms = Some(elapsed_ms);
            }
            if bare.contains("Game has ended. Press any key to exit.") {
                self.stopped_for_gameplay = true;
            }
        }
    }

    fn advance_stage(&mut self, order: usize, key: &'static str) {
        if order >= self.current_stage_order && !self.reached_title_ready {
            self.current_stage_order = order;
            self.sub_phase = key;
        }
    }

    /// 推进静默兜底与 600 秒安全上限判定；状态发生变化时返回 `true`
    pub fn tick_timers(&mut self, elapsed_ms: u64) -> bool {
        if self.reached_title_ready || self.timed_out || self.stopped_for_gameplay {
            return false;
        }
        // 1. 英文原版无语言切换：首帧 Propagated 完成后静默 >= 5 秒，判标题画面就绪
        if self.mods_ready_ms.is_some()
            && self.prop1_core_ms.is_some()
            && self.locale_switch_start_ms.is_none()
            && self.cp_inv2_ms.is_none()
        {
            if let Some(last_ms) = self.last_activity_ms {
                if elapsed_ms.saturating_sub(last_ms) >= BOOT_QUIET_FALLBACK_MS {
                    self.reached_title_ready = true;
                    self.title_ready_anchor = Some("first_tick_propagated");
                    self.title_ready_ms = self.prop1_core_ms.or(Some(last_ms));
                    self.current_stage_order = 8;
                    self.sub_phase = "title_ready";
                    return true;
                }
            }
        }
        // 2. 极简无 CP 或零内容包环境：`Type 'help' for help` 后静默 >= 5 秒，兜底判就绪
        //    注意：已进入 CP 首帧解析、首帧传播或语言切换后绝不触发此兜底，防止把 10~20s 静默解析/音频解压误判为就绪
        if self.mods_ready_ms.is_some()
            && self.console_help_ms.is_some()
            && self.cp_tick1_start_ms.is_none()
            && self.cp_inv1_ms.is_none()
            && self.locale_switch_start_ms.is_none()
        {
            if let Some(last_ms) = self.last_activity_ms {
                if elapsed_ms.saturating_sub(last_ms) >= BOOT_QUIET_FALLBACK_MS {
                    self.reached_title_ready = true;
                    self.title_ready_anchor = Some("console_help_fallback");
                    self.title_ready_ms = Some(last_ms);
                    self.current_stage_order = 8;
                    self.sub_phase = "title_ready";
                    return true;
                }
            }
        }
        // 3. 600 秒安全上限：防止异常挂起无限轮询
        if elapsed_ms >= BOOT_TRACK_TIMEOUT_MS {
            self.timed_out = true;
            return true;
        }
        false
    }

    /// 返回当前捕获到的启动期日志原文快照
    pub fn captured_log_text(&self) -> Option<String> {
        if self.captured_bytes.is_empty() {
            return None;
        }
        Some(smapi_log::decode_log(&self.captured_bytes))
    }

    /// 基于捕获到的启动期日志执行一次完整 8 阶段剖析，并叠加实时亚秒级里程碑时间
    pub fn build_live_breakdown(
        &self,
        suites: &[ModSuite],
        final_elapsed_ms: u64,
    ) -> BootTimingBreakdown {
        let Some(text) = self.captured_log_text() else {
            return BootTimingBreakdown {
                timing_source: "live_watch".into(),
                precision_ms: 500,
                reached_title_ready: false,
                ..Default::default()
            };
        };
        let mut bd = analyze_smapi_boot_log(&text, suites);
        bd.timing_source = "live_watch".into();
        bd.precision_ms = 500;
        bd.process_spawn_ms = self.process_spawn_ms;
        if let Some(m) = self.mods_ready_ms {
            bd.mods_ready_ms = Some(m);
        }
        bd.reached_title_ready = self.reached_title_ready;
        if let Some(anchor) = self.title_ready_anchor {
            bd.title_ready_anchor = Some(anchor.to_owned());
        }
        let end_ms = if self.reached_title_ready {
            let total = self.title_ready_ms.unwrap_or(final_elapsed_ms);
            bd.total_to_title_ms = Some(total);
            total
        } else {
            bd.total_to_title_ms = None;
            self.last_activity_ms.unwrap_or(final_elapsed_ms)
        };

        if bd.stages.len() == 8 {
            let clamp_ms = |opt: Option<u64>, prev: u64| -> u64 {
                match opt {
                    Some(v) => v.clamp(prev, end_ms),
                    None => prev,
                }
            };
            let b0 = 0u64;
            let b1 = clamp_ms(self.meta_ms, b0);
            let b2 = clamp_ms(self.load_mods_ms, b1);
            let b3 = clamp_ms(self.mods_ready_ms, b2);
            let b4 = clamp_ms(self.console_help_ms.or(self.load_content_end_ms), b3);
            let b5 = clamp_ms(self.cp_tick1_start_ms, b4);
            let b6 = clamp_ms(self.cp_inv1_ms, b5);
            let b7 = clamp_ms(
                self.locale_switch_start_ms
                    .or(self.cp_inv2_ms)
                    .or(self.prop1_core_ms)
                    .or_else(|| self.cp_inv1_ms.map(|_| end_ms)),
                b6,
            );
            let b8 = end_ms;
            let bounds = [
                (b0, b1),
                (b1, b2),
                (b2, b3),
                (b3, b4),
                (b4, b5),
                (b5, b6),
                (b6, b7),
                (b7, b8),
            ];
            let denom = end_ms.max(1) as f64;
            for (st, (s, e)) in bd.stages.iter_mut().zip(bounds) {
                let dur = e.saturating_sub(s);
                st.start_offset_ms = s;
                st.end_offset_ms = e;
                st.duration_ms = dur;
                st.share_pct = ((dur as f64 * 1000.0) / denom).round() / 10.0;
            }
        }
        bd
    }
}

/// 将内置优化项 ID 转为面向玩家的中文名称
fn optimization_label_zh(id: &str) -> String {
    match id {
        "music_stream_vorbis" => "「[管家] 音乐边播边读」".into(),
        other => format!("「{other}」"),
    }
}

/// 计算两次启动记录之间的耗时变化与模组增删改启停差异
pub fn compute_boot_run_diff(current: &StoredBootRun, previous: &StoredBootRun) -> BootRunDiff {
    let prev_map: HashMap<&str, &BootSuiteSnapshotItem> = previous
        .suite_snapshot
        .iter()
        .filter(|s| !s.is_builtin)
        .map(|s| (s.suite_key.as_str(), s))
        .collect();
    let cur_map: HashMap<&str, &BootSuiteSnapshotItem> = current
        .suite_snapshot
        .iter()
        .filter(|s| !s.is_builtin)
        .map(|s| (s.suite_key.as_str(), s))
        .collect();

    let mut installed = Vec::new();
    let mut uninstalled = Vec::new();
    let mut updated = Vec::new();
    let mut enabled = Vec::new();
    let mut disabled = Vec::new();

    for (key, cur) in &cur_map {
        match prev_map.get(key) {
            None => {
                installed.push(BootModChangeItem {
                    change_kind: "installed".into(),
                    suite_key: cur.suite_key.clone(),
                    display_name: cur.display_name.clone(),
                    category: cur.category.clone(),
                    old_version: None,
                    new_version: Some(cur.installed_version.clone()),
                });
            }
            Some(prev) => {
                if prev.installed_version != cur.installed_version {
                    updated.push(BootModChangeItem {
                        change_kind: "updated".into(),
                        suite_key: cur.suite_key.clone(),
                        display_name: cur.display_name.clone(),
                        category: cur.category.clone(),
                        old_version: Some(prev.installed_version.clone()),
                        new_version: Some(cur.installed_version.clone()),
                    });
                }
                if !prev.effective_enabled && cur.effective_enabled {
                    enabled.push(BootModChangeItem {
                        change_kind: "enabled".into(),
                        suite_key: cur.suite_key.clone(),
                        display_name: cur.display_name.clone(),
                        category: cur.category.clone(),
                        old_version: None,
                        new_version: Some(cur.installed_version.clone()),
                    });
                } else if prev.effective_enabled && !cur.effective_enabled {
                    disabled.push(BootModChangeItem {
                        change_kind: "disabled".into(),
                        suite_key: cur.suite_key.clone(),
                        display_name: cur.display_name.clone(),
                        category: cur.category.clone(),
                        old_version: Some(prev.installed_version.clone()),
                        new_version: None,
                    });
                }
            }
        }
    }
    for (key, prev) in &prev_map {
        if !cur_map.contains_key(key) {
            uninstalled.push(BootModChangeItem {
                change_kind: "uninstalled".into(),
                suite_key: prev.suite_key.clone(),
                display_name: prev.display_name.clone(),
                category: prev.category.clone(),
                old_version: Some(prev.installed_version.clone()),
                new_version: None,
            });
        }
    }

    let sort_items = |v: &mut Vec<BootModChangeItem>| {
        v.sort_by(|a, b| {
            a.display_name
                .cmp(&b.display_name)
                .then_with(|| a.suite_key.cmp(&b.suite_key))
        });
    };
    sort_items(&mut installed);
    sort_items(&mut uninstalled);
    sort_items(&mut updated);
    sort_items(&mut enabled);
    sort_items(&mut disabled);

    let mut optimization_changes = Vec::new();
    for opt in &current.summary.applied_optimizations {
        if !previous.summary.applied_optimizations.contains(opt) {
            optimization_changes.push(format!("启用了{}", optimization_label_zh(opt)));
        }
    }
    for opt in &previous.summary.applied_optimizations {
        if !current.summary.applied_optimizations.contains(opt) {
            optimization_changes.push(format!("停用或移除了{}", optimization_label_zh(opt)));
        }
    }

    let delta_ms = match (
        current.summary.total_to_title_ms,
        previous.summary.total_to_title_ms,
    ) {
        (Some(cur), Some(prev)) => Some(cur as i64 - prev as i64),
        _ => None,
    };
    let fingerprint_changed = current.summary.mods_fingerprint != previous.summary.mods_fingerprint;

    let speed_zh = match delta_ms {
        Some(d) if d <= -1000 => {
            format!("比上次快了 {} 秒", ((-d) as f64 / 1000.0).round() as i64)
        }
        Some(d) if d >= 1000 => format!("比上次慢了 {} 秒", (d as f64 / 1000.0).round() as i64),
        Some(_) => "与上次启动耗时基本持平".into(),
        None => "本次未到达标题画面，无法比较总耗时".into(),
    };

    let mut change_parts: Vec<String> = Vec::new();
    for oc in &optimization_changes {
        change_parts.push(oc.clone());
    }
    let fmt_bucket = |verb: &str, items: &[BootModChangeItem]| -> Option<String> {
        if items.is_empty() {
            return None;
        }
        let first = &items[0].display_name;
        if items.len() == 1 {
            Some(format!("{verb}了「{first}」"))
        } else {
            Some(format!("{verb}了「{first}」等 {} 个模组", items.len()))
        }
    };
    for (verb, bucket) in [
        ("新装", &installed),
        ("更新", &updated),
        ("启用", &enabled),
        ("停用", &disabled),
        ("卸载", &uninstalled),
    ] {
        if let Some(seg) = fmt_bucket(verb, bucket) {
            change_parts.push(seg);
        }
    }

    let summary_zh = if change_parts.is_empty() {
        format!("{speed_zh}，期间模组未变动")
    } else {
        format!("{speed_zh}，期间{}", change_parts.join("、"))
    };

    BootRunDiff {
        previous_run_id: previous.summary.run_id.clone(),
        previous_launched_at: previous.summary.launched_at.clone(),
        previous_profile_name: previous.summary.profile_name.clone(),
        previous_total_ms: previous.summary.total_to_title_ms,
        delta_ms,
        fingerprint_changed,
        installed,
        uninstalled,
        updated,
        enabled,
        disabled,
        optimization_changes,
        summary_zh,
    }
}

/// 加载全部 `boot_runs` 记录并按 `launched_at` 倒序（最新在前）稳定排序
pub fn load_sorted_boot_runs(db: &db::Db) -> AppResult<Vec<StoredBootRun>> {
    let mut all: Vec<StoredBootRun> = db.all("boot_runs")?;
    all.sort_by(|a, b| {
        b.summary
            .launched_at
            .cmp(&a.summary.launched_at)
            .then_with(|| b.summary.run_id.cmp(&a.summary.run_id))
    });
    Ok(all)
}

/// 持久化单条启动记录与可选日志快照，并严格执行 50 条记录 / 20 份日志快照淘汰策略
pub fn persist_and_prune_boot_run(
    root: &Path,
    db: &db::Db,
    mut record: StoredBootRun,
    log_snapshot: Option<&str>,
) -> AppResult<StoredBootRun> {
    // 1. 若有上一条已完成启动，预先填充 `delta_vs_prev_ms` 与 `diff_summary_zh`
    let existing = load_sorted_boot_runs(db)?;
    if let Some(prev_completed) = existing.iter().find(|r| {
        r.summary.run_id != record.summary.run_id
            && r.summary.status == "completed"
            && r.summary.total_to_title_ms.is_some()
    }) {
        let diff = compute_boot_run_diff(&record, prev_completed);
        record.summary.delta_vs_prev_ms = diff.delta_ms;
        record.summary.diff_summary_zh = Some(diff.summary_zh);
    }

    // 2. 写入截断后的启动期日志快照（上限 2 MiB）
    let logs_dir = checked(root, "boot_logs")?;
    fs::create_dir_all(long_path(&logs_dir))?;
    if let Some(raw) = log_snapshot.filter(|s| !s.is_empty()) {
        let snap_name = format!("{}.txt", leaf(&record.summary.run_id)?);
        let snap_path = checked(&logs_dir, &snap_name)?;
        let clipped = truncate_utf8_bytes(raw, BOOT_LOG_MAX_BYTES);
        fs::write(long_path(&snap_path), clipped.as_bytes())?;
        record.summary.has_log_snapshot = true;
    } else {
        record.summary.has_log_snapshot = false;
    }

    // 3. 写入数据库
    db.put("boot_runs", &record.summary.run_id, &record)?;

    // 4. 淘汰超额记录（保留最新 50 条）与超额日志快照（保留最新 20 份）
    let mut all = load_sorted_boot_runs(db)?;
    let mut keep_snapshot_ids: HashSet<String> = HashSet::new();
    let mut snapshot_count = 0usize;

    for (idx, item) in all.iter_mut().enumerate() {
        let rid = item.summary.run_id.clone();
        let snap_path = leaf(&rid)
            .ok()
            .and_then(|safe| checked(&logs_dir, &format!("{safe}.txt")).ok());
        if idx >= BOOT_RUN_RETENTION_LIMIT {
            let _ = db.del("boot_runs", &rid);
            if let Some(p) = snap_path {
                let _ = fs::remove_file(long_path(&p));
            }
            continue;
        }
        let exists_on_disk = snap_path.as_ref().is_some_and(|p| long_path(p).is_file());
        if item.summary.has_log_snapshot
            && exists_on_disk
            && snapshot_count < BOOT_LOG_RETENTION_LIMIT
        {
            snapshot_count += 1;
            keep_snapshot_ids.insert(rid);
        } else {
            if let Some(p) = snap_path {
                let _ = fs::remove_file(long_path(&p));
            }
            if item.summary.has_log_snapshot {
                item.summary.has_log_snapshot = false;
                let _ = db.put("boot_runs", &rid, item);
                if rid == record.summary.run_id {
                    record.summary.has_log_snapshot = false;
                }
            }
        }
    }

    // 清理 boot_logs 目录下不属于保留集合的孤儿 .txt 文件
    if let Ok(rd) = fs::read_dir(long_path(&logs_dir)) {
        for entry in rd.flatten() {
            let fname = txt(entry.file_name());
            if let Some(stem) = fname.strip_suffix(".txt") {
                if !keep_snapshot_ids.contains(stem) {
                    let _ = fs::remove_file(long_path(&entry.path()));
                }
            }
        }
    }

    Ok(record)
}

/// 后台异步监控任务收尾：根据追踪器与状态构造 `StoredBootRun` 并落库
pub(crate) fn finalize_and_persist_boot_run(
    root: &Path,
    ctx: &BootLaunchContext,
    tracker: &BootLiveTracker,
    status: &str,
    final_elapsed_ms: u64,
) -> AppResult<StoredBootRun> {
    let breakdown = tracker.build_live_breakdown(&ctx.suites, final_elapsed_ms);
    let mut top_stages = breakdown.stages.clone();
    top_stages.sort_by(|a, b| {
        b.duration_ms
            .cmp(&a.duration_ms)
            .then_with(|| a.order.cmp(&b.order))
    });
    top_stages.retain(|s| s.duration_ms > 0);
    top_stages.truncate(3);

    let top_slow_mods: Vec<BootModTimingAttribution> =
        breakdown.slow_mods.iter().take(3).cloned().collect();

    let summary = BootRunSummary {
        run_id: ctx.run_id.clone(),
        launched_at: ctx.launched_at.clone(),
        ready_at: (status == "completed").then(now),
        status: status.to_owned(),
        profile_id: ctx.profile_id.clone(),
        profile_name: ctx.profile_name.clone(),
        target_save_folder: ctx.target_save_folder.clone(),
        game_version: tracker
            .game_version
            .clone()
            .or_else(|| ctx.fallback_game_version.clone()),
        smapi_version: tracker
            .smapi_version
            .clone()
            .or_else(|| ctx.fallback_smapi_version.clone()),
        enabled_suite_count: ctx.enabled_suite_count,
        enabled_component_count: ctx.enabled_component_count,
        loaded_mod_count: tracker.loaded_mods,
        content_pack_count: tracker.loaded_packs,
        mods_fingerprint: ctx.mods_fingerprint.clone(),
        timing_source: "live_watch".into(),
        mods_ready_ms: breakdown.mods_ready_ms,
        total_to_title_ms: breakdown.total_to_title_ms,
        delta_vs_prev_ms: None,
        diff_summary_zh: None,
        top_stages,
        top_slow_mods,
        applied_optimizations: ctx.applied_optimizations.clone(),
        has_log_snapshot: false,
    };

    let record = StoredBootRun {
        summary,
        breakdown,
        suite_snapshot: ctx.suite_snapshot.clone(),
    };
    let db = db::Db::open(root)?;
    let log_text = tracker.captured_log_text();
    persist_and_prune_boot_run(root, &db, record, log_text.as_deref())
}

// ─────────────── Q 节 B1 IPC 命令正式实现（list_boot_runs / get_boot_run_detail） ───────────────

impl Engine {
    /// Q.1 读取启动耗时历史记录列表与最新对比摘要
    pub fn list_boot_runs(&self, p: ListBootRunsRequest) -> AppResult<BootRunListResponse> {
        let all = load_sorted_boot_runs(&self.db)?;
        let total_recorded = all.len() as u64;
        let filtered: Vec<&StoredBootRun> = match p.profile_id.as_deref().filter(|s| !s.is_empty())
        {
            Some(pid) => all
                .iter()
                .filter(|r| r.summary.profile_id.as_deref() == Some(pid))
                .collect(),
            None => all.iter().collect(),
        };
        let limit = p
            .limit
            .unwrap_or(BOOT_RUN_RETENTION_LIMIT as u32)
            .clamp(1, BOOT_RUN_RETENTION_LIMIT as u32) as usize;

        let completed: Vec<&StoredBootRun> = filtered
            .iter()
            .copied()
            .filter(|r| r.summary.status == "completed" && r.summary.total_to_title_ms.is_some())
            .collect();
        let mut totals: Vec<u64> = completed
            .iter()
            .filter_map(|r| r.summary.total_to_title_ms)
            .collect();
        totals.sort_unstable();
        let fastest_total_ms = totals.first().copied();
        let median_total_ms = if totals.is_empty() {
            None
        } else if totals.len() % 2 == 1 {
            Some(totals[totals.len() / 2])
        } else {
            let mid = totals.len() / 2;
            Some((totals[mid - 1] + totals[mid]) / 2)
        };
        let latest_completed = completed.first().map(|r| r.summary.clone());
        let latest_diff = if completed.len() >= 2 {
            Some(compute_boot_run_diff(completed[0], completed[1]))
        } else {
            None
        };

        let runs: Vec<BootRunSummary> = filtered
            .into_iter()
            .take(limit)
            .map(|r| r.summary.clone())
            .collect();

        Ok(BootRunListResponse {
            runs,
            total_recorded,
            retention_limit: BOOT_RUN_RETENTION_LIMIT as u32,
            log_snapshot_retention_limit: BOOT_LOG_RETENTION_LIMIT as u32,
            latest_completed,
            latest_diff,
            fastest_total_ms,
            median_total_ms,
        })
    }

    /// 安全解析 `get_boot_run_detail` 传入的 `log_path`（仅允许 `self.logs` 下的 SMAPI 日志或 `./data/boot_logs/*.txt` 快照）
    fn resolve_boot_detail_log_path(&self, raw: &str) -> AppResult<(PathBuf, String)> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AppError::invalid("log_path 不能为空"));
        }
        // 1. 优先匹配 SMAPI ErrorLogs 目录中的日志（文件名或完整路径）
        if let Some(found) = self
            .list_smapi_logs()?
            .into_iter()
            .find(|x| x.path == trimmed || x.filename == trimmed)
        {
            return Ok((PathBuf::from(&found.path), found.path));
        }
        // 2. 允许读取受管 `./data/boot_logs/<run_id>.txt` 快照
        let normalized = trimmed.replace('\\', "/");
        if let Some(name) = normalized.strip_prefix("boot_logs/") {
            if name.ends_with(".txt") {
                let p = checked(&self.root, &format!("boot_logs/{}", leaf(name)?))?;
                if long_path(&p).is_file() {
                    return Ok((p, format!("boot_logs/{name}")));
                }
            }
        }
        Err(AppError::not_found(format!("找不到日志文件：{trimmed}")))
    }

    /// Q.2 读取某次启动记录或指定 SMAPI 日志的 8 阶段耗时拆分与模组变动详情
    pub fn get_boot_run_detail(
        &mut self,
        p: BootRunDetailRequest,
    ) -> AppResult<BootRunDetailResponse> {
        let suites = self.lib().map(|l| l.suites.clone()).unwrap_or_default();

        // 模式 A：显式指定了 `log_path` 时直接只读剖析该日志文件
        if let Some(raw_path) = p.log_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let (resolved, display_path) = self.resolve_boot_detail_log_path(raw_path)?;
            let raw_bytes = fs::read(long_path(&resolved))?;
            let text = smapi_log::decode_log(&raw_bytes);
            let mut breakdown = analyze_smapi_boot_log(&text, &suites);
            refresh_advisory_actions(&mut breakdown.advisories, &suites, Some(self.mods()));
            return Ok(BootRunDetailResponse {
                run: None,
                log_path: Some(display_path),
                breakdown,
                diff: None,
            });
        }

        let all = load_sorted_boot_runs(&self.db)?;
        let target: Option<StoredBootRun> =
            if let Some(rid) = p.run_id.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(self.db.need::<StoredBootRun>("boot_runs", rid)?)
            } else {
                all.first().cloned()
            };

        // 模式 B：命中启动历史记录
        if let Some(mut rec) = target {
            refresh_advisory_actions(&mut rec.breakdown.advisories, &suites, Some(self.mods()));
            let compare_target: Option<StoredBootRun> = if let Some(cid) = p
                .compare_with_run_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                Some(self.db.need::<StoredBootRun>("boot_runs", cid)?)
            } else {
                // 找紧邻的上一次已完成启动（按 launched_at 严格早于当前记录，或排在当前记录之后）
                let cur_pos = all
                    .iter()
                    .position(|r| r.summary.run_id == rec.summary.run_id);
                let start_idx = cur_pos.map_or(0, |i| i + 1);
                all.iter()
                    .skip(start_idx)
                    .find(|r| {
                        r.summary.run_id != rec.summary.run_id
                            && r.summary.status == "completed"
                            && r.summary.total_to_title_ms.is_some()
                    })
                    .cloned()
            };

            let diff = compare_target
                .as_ref()
                .map(|prev| compute_boot_run_diff(&rec, prev));

            let snap_rel = format!("boot_logs/{}.txt", rec.summary.run_id);
            let snap_exists = leaf(&rec.summary.run_id)
                .ok()
                .and_then(|safe| checked(&self.root, &format!("boot_logs/{safe}.txt")).ok())
                .is_some_and(|path| long_path(&path).is_file());
            rec.summary.has_log_snapshot = snap_exists;

            return Ok(BootRunDetailResponse {
                run: Some(rec.summary),
                log_path: snap_exists.then_some(snap_rel),
                breakdown: rec.breakdown,
                diff,
            });
        }

        // 模式 C：无历史记录且未指定参数，回退只读剖析 SMAPI-latest.txt
        let latest = self.logs.join("SMAPI-latest.txt");
        if long_path(&latest).is_file() {
            let raw_bytes = fs::read(long_path(&latest))?;
            let text = smapi_log::decode_log(&raw_bytes);
            let mut breakdown = analyze_smapi_boot_log(&text, &suites);
            refresh_advisory_actions(&mut breakdown.advisories, &suites, Some(self.mods()));
            return Ok(BootRunDetailResponse {
                run: None,
                log_path: Some(txt(&latest)),
                breakdown,
                diff: None,
            });
        }

        Err(AppError::not_found(
            "尚无启动耗时记录，且找不到 SMAPI-latest.txt",
        ))
    }
}
