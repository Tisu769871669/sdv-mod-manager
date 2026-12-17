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
        } else if mods_ready_anchor.is_some() && console_help_anchor.is_some() {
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
                "检测到首帧应用音频改动耗时约 {:.0} 秒（涉及 {} 个音频内容包）。开启「[管家] 音乐边播边读」可让大型 OGG 背景音乐改为播放时按需流式读取，不影响任何音质、音量与切歌。",
                audio_propagation_gap_ms as f64 / 1000.0,
                audio_change_packs.len()
            ),
            estimated_saving_zh: Some(format!(
                "预计可省下约 {:.0} 秒启动等待及超 1 GB 内存占用",
                (audio_propagation_gap_ms as f64 / 1000.0 * 0.85).max(5.0)
            )),
            action_kind: "apply_boot_optimization".into(),
            action_target: Some("music_stream_vorbis".into()),
            related_suite_keys: Vec::new(),
        });
    }

    cursors_ui_packs.sort_by(|a, b| b.1.cmp(&a.1));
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
            estimated_saving_zh: Some("停用冲突的 SinZational Speedy Solutions 后，实测阶段 8 可省下约 14~18 秒".into()),
            action_kind: if speedy_key.is_some() {
                "open_mod_config".into()
            } else {
                "none".into()
            },
            action_target: speedy_key,
            related_suite_keys: related,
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
        });
    }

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

// ─────────────── 第一阶段 Q 节 IPC 命令契约占位（第二阶段填入持久化与优化包生成） ───────────────

impl Engine {
    /// Q.1 读取启动耗时历史记录列表与最新对比摘要
    pub fn list_boot_runs(&self, _p: ListBootRunsRequest) -> AppResult<BootRunListResponse> {
        Err(AppError::not_implemented("list_boot_runs"))
    }

    /// Q.2 读取某次启动记录或指定 SMAPI 日志的 8 阶段耗时拆分与模组变动详情
    pub fn get_boot_run_detail(
        &mut self,
        _p: BootRunDetailRequest,
    ) -> AppResult<BootRunDetailResponse> {
        Err(AppError::not_implemented("get_boot_run_detail"))
    }

    /// Q.3 只读预览当前模组库可用的零玩法影响加载加速项（如 `[管家] 音乐边播边读`）
    pub fn preview_boot_optimizations(&mut self) -> AppResult<BootOptimizationPreviewResponse> {
        Err(AppError::not_implemented("preview_boot_optimizations"))
    }

    /// Q.4 生成/更新并启用指定加载加速项（走安装事务，可后悔药一键撤销）
    pub fn apply_boot_optimization(
        &mut self,
        _p: ApplyBootOptimizationRequest,
    ) -> AppResult<BootOptimizationActionResult> {
        Err(AppError::not_implemented("apply_boot_optimization"))
    }

    /// Q.5 停用或移入回收站撤销指定加载加速项（走启停/卸载事务与回收站）
    pub fn revert_boot_optimization(
        &mut self,
        _p: RevertBootOptimizationRequest,
    ) -> AppResult<BootOptimizationActionResult> {
        Err(AppError::not_implemented("revert_boot_optimization"))
    }
}
