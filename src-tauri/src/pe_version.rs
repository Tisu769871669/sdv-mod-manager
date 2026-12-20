//! V1.5 F2：纯 Rust 解析 PE（.dll / .exe）版本资源（VS_VERSIONINFO）及游戏/SMAPI 版本变化启动前拦截。
//!
//! 设计要点：
//! - 直接从 `Stardew Valley.dll` 与 `StardewModdingAPI.dll` 的 `.rsrc` 节 `RT_VERSION`（类型 ID 16）读取
//!   `VS_FIXEDFILEINFO` 与 UTF-16LE `StringFileInfo` 中的 `ProductVersion`，避免依赖滞后的旧 `SMAPI-latest.txt`
//!   以及不含 SMAPI 自身版本号的 `StardewModdingAPI.deps.json`；
//! - 在便携数据库 `meta` 表的 `"launch_version_baseline"` 键持久化记录两份 DLL 的文件指纹（大小 + 修改时间）与版本号；
//! - 首次启动（尚无历史基线）不拦截、直接记录首份基线；后续任一 DLL 指纹变化时返回 `VersionChangeCheck` 拦截一次，
//!   玩家确认启动后立即更新基线，同一版本变化不再重复拦截。

use super::*;
use serde::{Deserialize, Serialize};

/// 从 PE 资源解析出的版本信息
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeVersionInfo {
    /// 面向比对与展示的规范化版本号（如 `"1.6.15"`、`"4.5.2"`、`"4.6.0-beta.1"`）
    pub normalized: String,
    /// `VS_FIXEDFILEINFO` 中的四段数字版本（如 `"1.6.15.24356"`、`"4.5.2.0"`）
    pub file_version: String,
    /// `StringFileInfo` 中的原始 `ProductVersion` 字符串
    pub product_version: Option<String>,
}

/// 单个核心 DLL 的磁盘指纹与解析版本
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DllFingerprint {
    /// 文件字节大小
    pub size: u64,
    /// 修改时间（自 UNIX_EPOCH 起的纳秒数）
    pub mtime_ns: u128,
}

/// 持久化在便携数据库 `meta` 表 `"launch_version_baseline"` 中的版本基线
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionBaseline {
    pub game_dll: Option<DllFingerprint>,
    pub smapi_dll: Option<DllFingerprint>,
    pub game_version: Option<String>,
    pub smapi_version: Option<String>,
    pub recorded_at: String,
}

/// 数据库 `meta` 表中保存启动版本基线的键名
pub const BASELINE_META_KEY: &str = "launch_version_baseline";

/// 纯 Rust 从磁盘上的 PE 文件（.dll / .exe）读取 `RT_VERSION` 版本资源
pub fn read_pe_version(path: &Path) -> Option<PeVersionInfo> {
    let bytes = fs::read(long_path(path)).ok()?;
    parse_pe_version_bytes(&bytes)
}

/// 只返回规范化短版本号（供 `config::versions` 与 F2 版本检查直接调用）
pub fn read_normalized_version(path: &Path) -> Option<String> {
    read_pe_version(path).map(|v| v.normalized)
}

/// 从内存中的 PE 字节切片解析 `RT_VERSION` (`VS_VERSIONINFO`) 版本信息。
/// 所有偏移均通过 `.get(...)` 与 `checked_add` 校验，畸形或截断二进制安全返回 `None`。
pub fn parse_pe_version_bytes(bytes: &[u8]) -> Option<PeVersionInfo> {
    if bytes.len() < 0x40 || bytes.get(0..2)? != b"MZ" {
        return None;
    }
    let pe_off = u32::from_le_bytes(bytes.get(0x3C..0x40)?.try_into().ok()?) as usize;
    if bytes.get(pe_off..pe_off.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let coff = pe_off.checked_add(4)?;
    let num_sections = u16::from_le_bytes(
        bytes
            .get(coff.checked_add(2)?..coff.checked_add(4)?)?
            .try_into()
            .ok()?,
    ) as usize;
    if num_sections == 0 || num_sections > 128 {
        return None;
    }
    let opt_size = u16::from_le_bytes(
        bytes
            .get(coff.checked_add(16)?..coff.checked_add(18)?)?
            .try_into()
            .ok()?,
    ) as usize;
    let opt = coff.checked_add(20)?;
    let magic = u16::from_le_bytes(bytes.get(opt..opt.checked_add(2)?)?.try_into().ok()?);
    // DataDirectory 起始偏移：PE32 (0x10B) 为 opt + 96，PE32+ (0x20B) 为 opt + 112
    let dd_off = match magic {
        0x10B => opt.checked_add(96)?,
        0x20B => opt.checked_add(112)?,
        _ => return None,
    };
    // DataDirectory[2] 为资源目录（Resource Table），每项 8 字节，偏移 dd_off + 16
    let rsrc_rva = u32::from_le_bytes(
        bytes
            .get(dd_off.checked_add(16)?..dd_off.checked_add(20)?)?
            .try_into()
            .ok()?,
    );
    let rsrc_size = u32::from_le_bytes(
        bytes
            .get(dd_off.checked_add(20)?..dd_off.checked_add(24)?)?
            .try_into()
            .ok()?,
    );
    if rsrc_rva == 0 || rsrc_size == 0 {
        return None;
    }

    let sec_table = opt.checked_add(opt_size)?;
    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let s = sec_table.checked_add(i.checked_mul(40)?)?;
        let vsize = u32::from_le_bytes(
            bytes
                .get(s.checked_add(8)?..s.checked_add(12)?)?
                .try_into()
                .ok()?,
        );
        let va = u32::from_le_bytes(
            bytes
                .get(s.checked_add(12)?..s.checked_add(16)?)?
                .try_into()
                .ok()?,
        );
        let raw_size = u32::from_le_bytes(
            bytes
                .get(s.checked_add(16)?..s.checked_add(20)?)?
                .try_into()
                .ok()?,
        );
        let raw_ptr = u32::from_le_bytes(
            bytes
                .get(s.checked_add(20)?..s.checked_add(24)?)?
                .try_into()
                .ok()?,
        );
        sections.push((va, vsize.max(raw_size), raw_ptr));
    }
    let rva_to_off = |rva: u32| -> Option<usize> {
        for &(va, span, ptr) in &sections {
            if rva >= va && rva < va.saturating_add(span) {
                return ptr.checked_add(rva - va).map(|v| v as usize);
            }
        }
        None
    };

    let rsrc_base = rva_to_off(rsrc_rva)?;
    let read_dir_entries = |dir_off: usize| -> Option<Vec<(u32, u32)>> {
        let named = u16::from_le_bytes(
            bytes
                .get(dir_off.checked_add(12)?..dir_off.checked_add(14)?)?
                .try_into()
                .ok()?,
        ) as usize;
        let ids = u16::from_le_bytes(
            bytes
                .get(dir_off.checked_add(14)?..dir_off.checked_add(16)?)?
                .try_into()
                .ok()?,
        ) as usize;
        let total = named.checked_add(ids)?;
        if total > 256 {
            return None;
        }
        let mut out = Vec::with_capacity(total);
        for i in 0..total {
            let e = dir_off.checked_add(16)?.checked_add(i.checked_mul(8)?)?;
            let name_or_id = u32::from_le_bytes(bytes.get(e..e.checked_add(4)?)?.try_into().ok()?);
            let target = u32::from_le_bytes(
                bytes
                    .get(e.checked_add(4)?..e.checked_add(8)?)?
                    .try_into()
                    .ok()?,
            );
            out.push((name_or_id, target));
        }
        Some(out)
    };

    // 遍历三层资源表定位 Type = 16 (RT_VERSION) -> Name/ID -> Language -> IMAGE_RESOURCE_DATA_ENTRY
    let (_, l1_target) = read_dir_entries(rsrc_base)?
        .into_iter()
        .find(|&(id, t)| id == 16 && (t & 0x8000_0000) != 0)?;
    let l2_off = rsrc_base.checked_add((l1_target & 0x7FFF_FFFF) as usize)?;
    let (_, l2_target) = read_dir_entries(l2_off)?
        .into_iter()
        .find(|&(_, t)| (t & 0x8000_0000) != 0)?;
    let l3_off = rsrc_base.checked_add((l2_target & 0x7FFF_FFFF) as usize)?;
    let (_, data_entry_rel) = read_dir_entries(l3_off)?
        .into_iter()
        .find(|&(_, t)| (t & 0x8000_0000) == 0)?;
    let de_off = rsrc_base.checked_add(data_entry_rel as usize)?;
    let data_rva = u32::from_le_bytes(bytes.get(de_off..de_off.checked_add(4)?)?.try_into().ok()?);
    let data_len = u32::from_le_bytes(
        bytes
            .get(de_off.checked_add(4)?..de_off.checked_add(8)?)?
            .try_into()
            .ok()?,
    ) as usize;
    let ver_off = rva_to_off(data_rva)?;
    let ver = bytes.get(ver_off..ver_off.checked_add(data_len)?)?;

    // 1. 查找 VS_FIXEDFILEINFO 签名 0xFEEF04BD
    let sig = 0xFEEF_04BDu32.to_le_bytes();
    let fixed_pos = ver.windows(4).position(|w| w == sig)?;
    let ms = u32::from_le_bytes(
        ver.get(fixed_pos.checked_add(8)?..fixed_pos.checked_add(12)?)?
            .try_into()
            .ok()?,
    );
    let ls = u32::from_le_bytes(
        ver.get(fixed_pos.checked_add(12)?..fixed_pos.checked_add(16)?)?
            .try_into()
            .ok()?,
    );
    let (maj, min, bld, rev) = (ms >> 16, ms & 0xFFFF, ls >> 16, ls & 0xFFFF);
    let file_version = format!("{maj}.{min}.{bld}.{rev}");

    // 2. 在 UTF-16LE StringFileInfo 中提取 ProductVersion（兼容奇偶字节起始对齐）
    let product_version = extract_utf16_version_string(ver, "ProductVersion");

    let normalized = product_version
        .as_deref()
        .and_then(clean_product_version)
        .unwrap_or_else(|| format!("{maj}.{min}.{bld}"));

    Some(PeVersionInfo {
        normalized,
        file_version,
        product_version,
    })
}

/// 在 VS_VERSIONINFO 原始字节中检索指定键名（如 `"ProductVersion"`）对应的 UTF-16LE 字符串值
fn extract_utf16_version_string(ver: &[u8], key_name: &str) -> Option<String> {
    let mut key_bytes = Vec::with_capacity((key_name.len() + 1) * 2);
    for u in key_name.encode_utf16().chain(std::iter::once(0u16)) {
        key_bytes.extend_from_slice(&u.to_le_bytes());
    }
    let pos = ver
        .windows(key_bytes.len())
        .position(|w| w == key_bytes.as_slice())?;
    let mut p = pos + key_bytes.len();
    // VS_VERSIONINFO 字段按 32-bit 边界填充 0x0000，跳过所有零字节对齐填充
    while p + 1 < ver.len() && ver[p] == 0 && ver[p + 1] == 0 {
        p += 2;
    }
    let mut units = Vec::new();
    while p + 1 < ver.len() {
        let u = u16::from_le_bytes([ver[p], ver[p + 1]]);
        if u == 0 {
            break;
        }
        units.push(u);
        p += 2;
    }
    let s = String::from_utf16_lossy(&units).trim().to_owned();
    (!s.is_empty()).then_some(s)
}

/// 清洗 ProductVersion：去掉 `+commit` 构建后缀与 `, build` 逗号段，保留 `-beta.1` 等预发布标签
fn clean_product_version(raw: &str) -> Option<String> {
    let clean = raw.split('+').next()?.split(',').next()?.trim();
    if !re!(r"^\d+\.\d+(?:\.\d+){0,2}(?:-[\w.]+)?$").is_match(clean) {
        return None;
    }
    // 若为四段纯数字且第四段为 .0（如 4.5.2.0），规整为三段 4.5.2，与 manifest 最低版本惯例一致
    if let Some(stripped) = clean.strip_suffix(".0") {
        if stripped.split('.').count() == 3
            && stripped.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return Some(stripped.to_owned());
        }
    }
    Some(clean.to_owned())
}

/// 读取单个 DLL 的文件大小与修改时间指纹（使用 `long_path` 兼容 Windows 长路径）
pub fn dll_fingerprint(path: &Path) -> Option<DllFingerprint> {
    let m = long_path(path).metadata().ok()?;
    if !m.is_file() {
        return None;
    }
    let mtime_ns = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    Some(DllFingerprint {
        size: m.len(),
        mtime_ns,
    })
}

/// 读取游戏目录下当前实时版本（仅从 PE DLL 资源与本地静态 `.deps.json` / `smapi-internal` 提取，
/// 绝不回退读取可能滞后的旧 `SMAPI-latest.txt`，确保更新后首次启动前能准确对比新版本）
pub fn probe_current_baseline(game_dir: &Path) -> VersionBaseline {
    let game_dll_path = game_dir.join("Stardew Valley.dll");
    let smapi_dll_path = game_dir.join("StardewModdingAPI.dll");

    let game_dll = dll_fingerprint(&game_dll_path);
    let smapi_dll = dll_fingerprint(&smapi_dll_path);

    let game_version = read_normalized_version(&game_dll_path)
        .or_else(|| config::deps_json_version(game_dir, "Stardew Valley"));
    let smapi_version = read_normalized_version(&smapi_dll_path)
        .or_else(|| config::deps_json_version(game_dir, "StardewModdingAPI"))
        .or_else(|| config::smapi_internal_version(game_dir));

    VersionBaseline {
        game_dll,
        smapi_dll,
        game_version,
        smapi_version,
        recorded_at: now(),
    }
}

/// 当运行期间成功读到最新 `SMAPI-latest.txt` 日志头时，补全或同步基线中的版本号。
/// 若当前磁盘 DLL 指纹与基线一致但此前未能从 PE 读出版本号（如裁剪资源的特殊构建），用日志头权威版本回填；
/// 若尚无基线且存在 DLL 指纹，则建立基线。
pub fn sync_baseline_from_smapi_log(
    root: &Path,
    game_dir: &Path,
    log_game_ver: Option<&str>,
    log_smapi_ver: Option<&str>,
) {
    if log_game_ver.is_none() && log_smapi_ver.is_none() {
        return;
    }
    let Ok(db) = db::Db::open(root) else {
        return;
    };
    let current = probe_current_baseline(game_dir);
    if current.game_dll.is_none() && current.smapi_dll.is_none() {
        return;
    }
    let existing: Option<VersionBaseline> = db.get("meta", BASELINE_META_KEY).ok().flatten();
    match existing {
        Some(mut b) if b.game_dll == current.game_dll && b.smapi_dll == current.smapi_dll => {
            let mut changed = false;
            if b.game_version.is_none() {
                if let Some(gv) = log_game_ver.filter(|s| !s.trim().is_empty()) {
                    b.game_version = Some(gv.trim().to_owned());
                    changed = true;
                }
            }
            if b.smapi_version.is_none() {
                if let Some(sv) = log_smapi_ver.filter(|s| !s.trim().is_empty()) {
                    b.smapi_version = Some(sv.trim().to_owned());
                    changed = true;
                }
            }
            if changed {
                let _ = db.put("meta", BASELINE_META_KEY, &b);
            }
        }
        None => {
            let mut b = current;
            if b.game_version.is_none() {
                b.game_version = log_game_ver.map(|s| s.trim().to_owned());
            }
            if b.smapi_version.is_none() {
                b.smapi_version = log_smapi_ver.map(|s| s.trim().to_owned());
            }
            let _ = db.put("meta", BASELINE_META_KEY, &b);
        }
        _ => {}
    }
}

/// 比对历史基线与当前探测结果，并结合已扫描模组库构造 `VersionChangeCheck`（若指纹无变化则返回 `None`）
pub fn build_version_change_check(
    old: &VersionBaseline,
    new: &VersionBaseline,
    suites: &[ModSuite],
) -> Option<VersionChangeCheck> {
    let game_changed = old.game_dll != new.game_dll;
    let smapi_changed = old.smapi_dll != new.smapi_dll;
    if !game_changed && !smapi_changed {
        return None;
    }

    // 游戏 DLL 发生变化但 SMAPI DLL 未变化：若能读出新旧游戏版本且两者相同（如校验文件重装同版）则不算滞后，否则提示 SMAPI 尚未同步更新
    let same_game_ver = old
        .game_version
        .as_deref()
        .zip(new.game_version.as_deref())
        .is_some_and(|(a, b)| a == b);
    let smapi_lagging_behind_game = game_changed && !smapi_changed && !same_game_ver;

    let mut unmet_api_mods = Vec::new();
    let mut unmet_game_mods = Vec::new();
    let mut compat_problem_mods = Vec::new();

    for s in suites {
        let is_smapi_or_builtin = s.is_builtin
            || s.components
                .iter()
                .all(|c| c.is_builtin || c.unique_id.to_ascii_lowercase().starts_with("smapi."));
        if is_smapi_or_builtin {
            continue;
        }
        let effective_state = if s.parent_disabled {
            "disabled".to_owned()
        } else {
            s.enabled_state.clone()
        };
        let is_active_mod = effective_state != "disabled";
        let has_update = s.has_base_update || s.compat.has_unofficial_update;

        // 1. 检查 MinimumApiVersion 是否高于当前新 SMAPI 版本
        if let Some(cur_api) = new.smapi_version.as_deref() {
            let mut max_req_api: Option<&str> = None;
            for c in &s.components {
                if let Some(req) = c.minimum_api_version.as_deref() {
                    if deps::newer(req, cur_api)
                        && max_req_api.is_none_or(|prev| deps::newer(req, prev))
                    {
                        max_req_api = Some(req);
                    }
                }
            }
            if let Some(req) = max_req_api {
                unmet_api_mods.push(VersionAffectedMod {
                    suite_key: s.suite_key.clone(),
                    display_name: s.display_name.clone(),
                    installed_version: s.installed_version.clone(),
                    enabled_state: effective_state.clone(),
                    reason_kind: "unmet_api".into(),
                    required_version: Some(req.to_owned()),
                    reason_zh: format!("需要 SMAPI {req} 或更高版本（当前为 {cur_api}）"),
                    has_update,
                });
            }
        }

        // 2. 检查 MinimumGameVersion 是否高于当前新星露谷版本
        if let Some(cur_game) = new.game_version.as_deref() {
            let mut max_req_game: Option<&str> = None;
            for c in &s.components {
                if let Some(req) = c.minimum_game_version.as_deref() {
                    if deps::newer(req, cur_game)
                        && max_req_game.is_none_or(|prev| deps::newer(req, prev))
                    {
                        max_req_game = Some(req);
                    }
                }
            }
            if let Some(req) = max_req_game {
                unmet_game_mods.push(VersionAffectedMod {
                    suite_key: s.suite_key.clone(),
                    display_name: s.display_name.clone(),
                    installed_version: s.installed_version.clone(),
                    enabled_state: effective_state.clone(),
                    reason_kind: "unmet_game".into(),
                    required_version: Some(req.to_owned()),
                    reason_zh: format!("需要星露谷 {req} 或更高版本（当前为 {cur_game}）"),
                    has_update,
                });
            }
        }

        // 3. 检查已启用模组在兼容列表中的问题或待换非官方修复版状态
        if is_active_mod {
            if s.compat.is_problem {
                compat_problem_mods.push(VersionAffectedMod {
                    suite_key: s.suite_key.clone(),
                    display_name: s.display_name.clone(),
                    installed_version: s.installed_version.clone(),
                    enabled_state: effective_state,
                    reason_kind: "compat_broken".into(),
                    required_version: None,
                    reason_zh: s.compat.explain_zh.clone(),
                    has_update,
                });
            } else if compat::matches(&s.compat, "unofficial")
                && (s.compat.has_unofficial_update || s.compat.unofficial_version.is_none())
            {
                compat_problem_mods.push(VersionAffectedMod {
                    suite_key: s.suite_key.clone(),
                    display_name: s.display_name.clone(),
                    installed_version: s.installed_version.clone(),
                    enabled_state: effective_state,
                    reason_kind: "compat_unofficial".into(),
                    required_version: None,
                    reason_zh: "兼容列表提示当前版本有问题，可前往更新页获取非官方修复版".into(),
                    has_update: true,
                });
            }
        }
    }

    let summary_zh = build_summary_zh(
        game_changed,
        smapi_changed,
        old.game_version.as_deref(),
        new.game_version.as_deref(),
        old.smapi_version.as_deref(),
        new.smapi_version.as_deref(),
    );

    let mut advice_zh = Vec::new();
    if smapi_lagging_behind_game {
        advice_zh.push("游戏本体刚更新过，SMAPI 还没跟着更新，直接开玩可能会闪退或进不去。".into());
        advice_zh.push("建议先去检查 SMAPI 和模组更新，或者先备份全部存档再试着启动。".into());
    } else {
        if !unmet_api_mods.is_empty() || !unmet_game_mods.is_empty() {
            advice_zh.push(
                "部分模组要求的最低游戏或 SMAPI 版本还没满足，直接启动时这些模组不会被加载。"
                    .into(),
            );
        }
        if !compat_problem_mods.is_empty() {
            advice_zh.push(
                "部分启用中的模组在兼容列表里标了问题，建议先去更新页看看有没有新版。".into(),
            );
        }
        advice_zh.push("版本刚变过，第一次进游戏前建议先备份全部存档以防万一。".into());
    }

    Some(VersionChangeCheck {
        game_changed,
        smapi_changed,
        old_game_version: old.game_version.clone(),
        new_game_version: new.game_version.clone(),
        old_smapi_version: old.smapi_version.clone(),
        new_smapi_version: new.smapi_version.clone(),
        smapi_lagging_behind_game,
        summary_zh,
        advice_zh,
        unmet_api_mods,
        unmet_game_mods,
        compat_problem_mods,
    })
}

/// 生成面向玩家的一句话版本变化摘要：能读出 DLL 版本时展示具体起止版本，读不出时兜底「检测到游戏文件变了」
fn build_summary_zh(
    game_changed: bool,
    smapi_changed: bool,
    old_g: Option<&str>,
    new_g: Option<&str>,
    old_s: Option<&str>,
    new_s: Option<&str>,
) -> String {
    match (game_changed, smapi_changed) {
        (true, false) => match (old_g, new_g) {
            (Some(og), Some(ng)) if og != ng => match new_s {
                Some(ns) => format!("星露谷从 {og} 更新到了 {ng}，但 SMAPI 还是 {ns}"),
                None => format!("星露谷从 {og} 更新到了 {ng}，但 SMAPI 还没跟着更新"),
            },
            (Some(_), Some(ng)) => format!("检测到游戏文件变了（当前星露谷版本 {ng}）"),
            (None, Some(ng)) => format!("检测到游戏文件变了（当前星露谷版本 {ng}）"),
            _ => "检测到游戏文件变了".into(),
        },
        (false, true) => match (old_s, new_s) {
            (Some(os), Some(ns)) if os != ns => format!("SMAPI 从 {os} 更新到了 {ns}"),
            (_, Some(ns)) => format!("检测到 SMAPI 文件变了（当前版本 {ns}）"),
            _ => "检测到 SMAPI 文件变了".into(),
        },
        (true, true) => match (old_g, new_g, old_s, new_s) {
            (Some(og), Some(ng), Some(os), Some(ns)) if og != ng && os != ns => {
                format!("星露谷从 {og} 更新到了 {ng}，SMAPI 从 {os} 更新到了 {ns}")
            }
            (_, Some(ng), _, Some(ns)) => {
                format!("检测到游戏和 SMAPI 都更新了（星露谷 {ng}，SMAPI {ns}）")
            }
            _ => "检测到游戏文件变了".into(),
        },
        (false, false) => String::new(),
    }
}

impl Engine {
    /// 启动前版本变化检查：
    /// - 若游戏目录下两份核心 DLL 均不存在（如纯假 exe 测试沙盒），跳过检查；
    /// - 若数据库尚无历史基线（首次启动）：不拦截，返回 `None`；
    /// - 若有基线且任一 DLL 指纹变化：扫描模组库并返回 `Some(VersionChangeCheck)`。
    pub(super) fn check_version_change_on_launch(
        &mut self,
        acknowledge: bool,
    ) -> AppResult<(Option<VersionChangeCheck>, Option<VersionBaseline>)> {
        let game_dir = Path::new(&self.cfg.public.game_dir);
        let current = probe_current_baseline(game_dir);
        if current.game_dll.is_none() && current.smapi_dll.is_none() {
            return Ok((None, None));
        }
        let saved: Option<VersionBaseline> = self.db.get("meta", BASELINE_META_KEY)?;
        let Some(old) = saved else {
            // 首次启动尚无记录：不拦截，交由启动流程记录首份基线
            return Ok((None, Some(current)));
        };
        if old.game_dll == current.game_dll && old.smapi_dll == current.smapi_dll {
            return Ok((None, None));
        }
        if acknowledge {
            // 玩家已确认版本变化：返回待写入的新基线，不再拦截
            return Ok((None, Some(current)));
        }
        let suites = if self.mods().is_dir() {
            self.check_launch_inputs()?;
            self.lib()?.suites.clone()
        } else {
            Vec::new()
        };
        let check = build_version_change_check(&old, &current, &suites);
        Ok((check, None))
    }

    /// 将新的 DLL 版本指纹基线持久化写入便携数据库
    pub(super) fn save_version_baseline(&self, baseline: &VersionBaseline) -> AppResult<()> {
        self.db.put("meta", BASELINE_META_KEY, baseline)
    }
}

/// 仅供单元测试使用的最小合法 PE32+ `.rsrc` `RT_VERSION` 二进制构造器（无需外部编译器即可生成任意版本的模拟 DLL）
#[cfg(test)]
pub(crate) fn build_minimal_pe_with_version(
    ver_quad: (u16, u16, u16, u16),
    product_ver: Option<&str>,
) -> Vec<u8> {
    let mut ver_blob = Vec::new();
    // 模拟 VS_VERSIONINFO 头部占位 + UTF-16LE "VS_VERSION_INFO\0" + 对齐
    ver_blob.extend_from_slice(&[0u8; 6]);
    for u in "VS_VERSION_INFO\0".encode_utf16() {
        ver_blob.extend_from_slice(&u.to_le_bytes());
    }
    while ver_blob.len() % 4 != 0 {
        ver_blob.push(0);
    }
    // VS_FIXEDFILEINFO (52 字节)
    ver_blob.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes()); // dwSignature
    ver_blob.extend_from_slice(&0x0001_0000u32.to_le_bytes()); // dwStrucVersion
    let ms = ((ver_quad.0 as u32) << 16) | (ver_quad.1 as u32);
    let ls = ((ver_quad.2 as u32) << 16) | (ver_quad.3 as u32);
    ver_blob.extend_from_slice(&ms.to_le_bytes()); // dwFileVersionMS
    ver_blob.extend_from_slice(&ls.to_le_bytes()); // dwFileVersionLS
    ver_blob.extend_from_slice(&ms.to_le_bytes()); // dwProductVersionMS
    ver_blob.extend_from_slice(&ls.to_le_bytes()); // dwProductVersionLS
    ver_blob.extend_from_slice(&[0u8; 28]); // 其余标志字段

    // 可选附加 UTF-16LE ProductVersion 键值
    if let Some(pv) = product_ver {
        for u in "ProductVersion\0".encode_utf16() {
            ver_blob.extend_from_slice(&u.to_le_bytes());
        }
        while ver_blob.len() % 4 != 0 {
            ver_blob.push(0);
        }
        for u in pv.encode_utf16().chain(std::iter::once(0u16)) {
            ver_blob.extend_from_slice(&u.to_le_bytes());
        }
    }

    // 构造 .rsrc 节（RVA = 0x1000，文件偏移 = 0x200）
    // L1 目录 (0..24) -> L2 目录 (24..48) -> L3 目录 (48..72) -> DataEntry (72..88) -> ver_blob (88..)
    let rsrc_rva: u32 = 0x1000;
    let rsrc_raw_ptr: usize = 0x200;
    let mut rsrc = Vec::new();
    let push_dir = |buf: &mut Vec<u8>, id: u32, target: u32| {
        buf.extend_from_slice(&[0u8; 12]);
        buf.extend_from_slice(&0u16.to_le_bytes()); // NumberOfNamedEntries = 0
        buf.extend_from_slice(&1u16.to_le_bytes()); // NumberOfIdEntries = 1
        buf.extend_from_slice(&id.to_le_bytes());
        buf.extend_from_slice(&target.to_le_bytes());
    };
    push_dir(&mut rsrc, 16, 0x8000_0000 | 24); // Type = 16 (RT_VERSION) -> offset 24
    push_dir(&mut rsrc, 1, 0x8000_0000 | 48); // ID = 1 -> offset 48
    push_dir(&mut rsrc, 1033, 72); // Lang = 1033 -> DataEntry at offset 72
    let data_rva = rsrc_rva + 88;
    rsrc.extend_from_slice(&data_rva.to_le_bytes());
    rsrc.extend_from_slice(&(ver_blob.len() as u32).to_le_bytes());
    rsrc.extend_from_slice(&0u32.to_le_bytes()); // CodePage
    rsrc.extend_from_slice(&0u32.to_le_bytes()); // Reserved
    assert_eq!(rsrc.len(), 88);
    rsrc.extend_from_slice(&ver_blob);

    // 构造 DOS + PE32+ (0x20B) 头 + 1 个 Section Header
    let mut pe = vec![0u8; rsrc_raw_ptr + rsrc.len()];
    pe[0..2].copy_from_slice(b"MZ");
    let pe_off: usize = 0x40;
    pe[0x3C..0x40].copy_from_slice(&(pe_off as u32).to_le_bytes());
    pe[pe_off..pe_off + 4].copy_from_slice(b"PE\0\0");
    let coff = pe_off + 4;
    pe[coff..coff + 2].copy_from_slice(&0x8664u16.to_le_bytes()); // AMD64
    pe[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes()); // NumberOfSections = 1
    let opt_size: u16 = 240;
    pe[coff + 16..coff + 18].copy_from_slice(&opt_size.to_le_bytes());
    let opt = coff + 20;
    pe[opt..opt + 2].copy_from_slice(&0x20Bu16.to_le_bytes()); // PE32+
    let dd_off = opt + 112;
    // DataDirectory[2] = Resource Table
    pe[dd_off + 16..dd_off + 20].copy_from_slice(&rsrc_rva.to_le_bytes());
    pe[dd_off + 20..dd_off + 24].copy_from_slice(&(rsrc.len() as u32).to_le_bytes());

    let sec = opt + opt_size as usize;
    pe[sec..sec + 5].copy_from_slice(b".rsrc");
    pe[sec + 8..sec + 12].copy_from_slice(&(rsrc.len() as u32).to_le_bytes()); // VirtualSize
    pe[sec + 12..sec + 16].copy_from_slice(&rsrc_rva.to_le_bytes()); // VirtualAddress
    pe[sec + 16..sec + 20].copy_from_slice(&(rsrc.len() as u32).to_le_bytes()); // SizeOfRawData
    pe[sec + 20..sec + 24].copy_from_slice(&(rsrc_raw_ptr as u32).to_le_bytes()); // PointerToRawData

    pe[rsrc_raw_ptr..rsrc_raw_ptr + rsrc.len()].copy_from_slice(&rsrc);
    pe
}
