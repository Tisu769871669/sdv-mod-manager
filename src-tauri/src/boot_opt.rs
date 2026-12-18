//! V1.6 Q 节 B2：「[管家] 音乐边播边读」（`music_stream_vorbis`）扫描器、生成器、事务安装/旧包接管与撤销闭环
//!
//! 核实边界（星露谷 1.6.15 `AudioCueModificationManager.ApplyCueModification`）：
//! 1. 仅扫描已启用的 Content Patcher 内容包（递归跟随静态 `Include` 子文件），跳过动态 `When` 条件；
//! 2. 仅挑选 `Data/AudioChanges` `Entries` 中 `Category == "Music"`、关联文件全为 `.ogg`、
//!    原始 `StreamedVorbis` 为 `false` 或缺省、且关联 OGG 总字节数 >= 128 KiB（131,072 字节）的长音轨；
//! 3. 绝不触碰 `Sound`、`Footsteps`、`Ambient` 及 `.wav` 文件；绝不修改音量、循环、分类或文件路径；
//! 4. 检测到旧版手工包 `Tisu.StreamedVorbisMusicOptimizer` 时：
//!    - 预览时明确提示「检测到旧版手工包，启用后由管家接管」；
//!    - `apply_boot_optimization` 在同一个安装事务里生成/更新管家包并原地加 `.` 前缀停用旧包（不移入回收站），后悔药撤销时两者一起还原；
//!    - `revert_boot_optimization` 只处理管家自己的包，不自动重新启用旧包，并在返回说明中讲清楚。

use super::*;
use crate::ops::Undo;
use std::collections::BTreeSet;

/// 音乐边播边读优化项固定 ID
pub const OPT_ID_MUSIC_STREAM: &str = "music_stream_vorbis";
/// 管家内置音乐流式优化包 UniqueID
pub const BUILTIN_MUSIC_STREAM_UID: &str = "SdvModManager.MusicStream";
/// 管家内置音乐流式优化包在 Mods 下的目录名
pub const BUILTIN_MUSIC_STREAM_DIR: &str = "[管家] 音乐边播边读";
/// 历史旧版手工音乐流式包 UniqueID
pub const LEGACY_MANUAL_OPTIMIZER_UID: &str = "Tisu.StreamedVorbisMusicOptimizer";
/// 纳入流式优化的最短 OGG 体积门槛（128 KiB）
pub const MIN_MUSIC_OGG_BYTES: u64 = 128 * 1024;
/// 递归跟随 Content Patcher `Include` 的最大深度上限（防循环引用）
const MAX_INCLUDE_DEPTH: usize = 16;

/// 扫描命中的单首符合条件长音轨
#[derive(Debug, Clone)]
pub struct EligibleMusicCue {
    pub cue_key: String,
    pub ogg_bytes: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    pub ogg_paths: Vec<PathBuf>,
}

/// 扫描命中的单个内容包汇总
#[derive(Debug, Clone)]
pub struct ScannedMusicMod {
    pub suite_key: Option<String>,
    pub unique_id: String,
    pub display_name: String,
    pub category: String,
    pub eligible_cues: Vec<EligibleMusicCue>,
    pub eligible_ogg_bytes: u64,
    pub already_streamed_count: u64,
    pub untouched_sound_count: u64,
    pub untouched_ambient_count: u64,
}

/// 全库扫描汇总结果
#[derive(Debug, Clone, Default)]
pub struct MusicStreamScanResult {
    pub mods: Vec<ScannedMusicMod>,
    pub eligible_mod_count: u64,
    pub eligible_track_count: u64,
    pub eligible_ogg_bytes: u64,
    pub already_streamed_track_count: u64,
    pub untouched_sound_or_wav_count: u64,
}

/// OGG Vorbis 头部离线校验信息（用于真实库离线验证与单测）
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub struct OggVorbisHeaderInfo {
    pub channels: u8,
    pub sample_rate: u32,
    pub duration_secs: Option<f64>,
    pub has_eos: bool,
    pub file_bytes: u64,
}

/// 大小写不敏感读取 JSON 对象字段
fn ci_get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object()?
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, val)| val)
}

/// 大小写不敏感读取 JSON 字符串字段
fn ci_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    ci_get(v, key).and_then(Value::as_str).map(str::trim)
}

/// 将 JSON 标量值转为用于 CP 条件比较的小写字符串
fn scalar_to_lower_string(v: &Value) -> Option<String> {
    match v {
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.into()),
        Value::Number(n) => Some(n.to_string().to_ascii_lowercase()),
        Value::String(s) => Some(s.trim().to_ascii_lowercase()),
        _ => None,
    }
}

/// 判定 `StreamedVorbis` 原始字段是否为 true（兼容布尔 `true` 与字符串 `"true"`）
fn is_streamed_vorbis_true(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.trim().eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// 替换字符串中的 `{{ModId}}` 静态占位符（大小写不敏感）
fn replace_mod_id_token(s: &str, unique_id: &str) -> String {
    re!(r"(?i)\{\{\s*ModId\s*\}\}")
        .replace_all(s, unique_id)
        .into_owned()
}

/// 只读解析 Content Patcher JSON/JSONC 文件：优先走快速 `jsonc::read`，若遇 SMAPI/Newtonsoft 兼容的跨行字符串或裸控制字符，回退至 `sdv_glossary::read_index_dict`
fn read_cp_json(path: &Path) -> AppResult<Value> {
    jsonc::read(path).or_else(|_| sdv_glossary::read_index_dict(path))
}

/// 从 `content.json` 的 `ConfigSchema` 与同目录 `config.json`（只读）构建静态配置表
fn load_static_cp_config(mod_dir: &Path, content_json: &Value) -> HashMap<String, String> {
    let mut cfg: HashMap<String, String> = HashMap::new();
    if let Some(schema) = ci_get(content_json, "ConfigSchema").and_then(Value::as_object) {
        for (k, def_obj) in schema {
            let key_low = k.trim().to_ascii_lowercase();
            let def_val = ci_get(def_obj, "Default")
                .and_then(scalar_to_lower_string)
                .unwrap_or_default();
            cfg.insert(key_low, def_val);
        }
    }
    let cfg_path = mod_dir.join("config.json");
    if long_path(&cfg_path).is_file() {
        if let Ok(Value::Object(map)) = read_cp_json(&cfg_path) {
            for (k, v) in map {
                if let Some(val) = scalar_to_lower_string(&v) {
                    cfg.insert(k.trim().to_ascii_lowercase(), val);
                }
            }
        }
    }
    cfg
}

/// 检查 `Include` 补丁的 `When` 条件是否完全由静态配置或 `HasMod` 组成且当前满足：
/// - 若存在任何动态运行时条件（如 `Season`、`Weather`、`Year`、`Query:` 等），一律返回 `false` 跳过；
/// - 若全部条件都是 `ConfigSchema` 配置键或 `HasMod`，按当前实际值求值。
fn is_static_include_when_satisfied(
    when: &Value,
    static_cfg: &HashMap<String, String>,
    enabled_uids: &HashSet<String>,
) -> bool {
    let Some(map) = when.as_object() else {
        return true;
    };
    if map.is_empty() {
        return true;
    }
    for (raw_k, raw_v) in map {
        let key_trimmed = raw_k.trim();
        // 含 CP 管道过滤或动态表达式的键不做猜测，保守跳过
        if key_trimmed.contains('|') || key_trimmed.contains(':') || key_trimmed.contains("{{") {
            return false;
        }
        let key_low = key_trimmed.to_ascii_lowercase();
        if key_low == "hasmod" {
            let expected_list: Vec<String> = match raw_v {
                Value::String(s) => s
                    .split(',')
                    .map(|p| p.trim().to_ascii_lowercase())
                    .filter(|p| !p.is_empty())
                    .collect(),
                Value::Array(arr) => arr
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|p| p.trim().to_ascii_lowercase())
                    .filter(|p| !p.is_empty())
                    .collect(),
                _ => return false,
            };
            if expected_list.is_empty()
                || !expected_list.iter().all(|uid| enabled_uids.contains(uid))
            {
                return false;
            }
            continue;
        }
        let Some(actual) = static_cfg.get(&key_low) else {
            // 非静态配置键（属于游戏运行时动态条件），安全跳过
            return false;
        };
        let expected_vals: Vec<String> = match raw_v {
            Value::Bool(b) => vec![if *b { "true" } else { "false" }.into()],
            Value::Number(n) => vec![n.to_string().to_ascii_lowercase()],
            Value::String(s) => s
                .split(',')
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| !p.is_empty())
                .collect(),
            Value::Array(arr) => arr
                .iter()
                .filter_map(scalar_to_lower_string)
                .filter(|p| !p.is_empty())
                .collect(),
            _ => return false,
        };
        if !expected_vals.iter().any(|ev| ev == actual) {
            return false;
        }
    }
    true
}

/// 在 `mod_dir` 安全边界内按相对路径查找目标文件（优先当前 JSON 目录，再退回内容包根目录，支持大小写不敏感匹配）
fn resolve_file_in_mod_dir(mod_dir: &Path, base_dir: &Path, rel_raw: &str) -> Option<PathBuf> {
    let rel_clean = rel_raw.trim().replace('\\', "/");
    if rel_clean.is_empty() || rel_clean.starts_with('/') || rel_clean.contains(':') {
        return None;
    }
    let parts: Vec<&str> = rel_clean.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || parts.iter().any(|&p| p == "." || p == "..") {
        return None;
    }

    for anchor in [base_dir, mod_dir] {
        // 1. 直接拼接精确匹配
        let mut exact = anchor.to_path_buf();
        for p in &parts {
            exact.push(p);
        }
        if exact.starts_with(mod_dir) && long_path(&exact).is_file() {
            return Some(exact);
        }
        // 2. 逐段大小写不敏感匹配（兼容跨平台大小写写法）
        let mut cur = anchor.to_path_buf();
        let mut matched = true;
        for part in &parts {
            let next_exact = cur.join(part);
            if long_path(&next_exact).exists() {
                cur = next_exact;
                continue;
            }
            let found = fs::read_dir(long_path(&cur))
                .ok()
                .and_then(|rd| {
                    rd.flatten()
                        .find(|e| txt(e.file_name()).eq_ignore_ascii_case(part))
                })
                .map(|e| e.path());
            if let Some(p) = found {
                cur = p;
            } else {
                matched = false;
                break;
            }
        }
        if matched && cur.starts_with(mod_dir) && long_path(&cur).is_file() {
            return Some(cur);
        }
    }
    None
}

/// 解析 `Data/AudioChanges` 单条 `FilePaths` 项（支持 `{{AbsoluteFilePath: ...}}` 与 `{{InternalAssetKey: ...}}`）
fn resolve_audio_file_entry(
    mod_dir: &Path,
    json_parent: &Path,
    raw_fp: &str,
    unique_id: &str,
) -> (Option<PathBuf>, u64, String) {
    let replaced = replace_mod_id_token(raw_fp.trim(), unique_id);
    let inner = if let Some(cap) =
        re!(r"(?i)\{\{\s*AbsoluteFilePath\s*:\s*([^}]+)\}\}").captures(&replaced)
    {
        cap[1].trim().to_owned()
    } else {
        replaced
    };
    let inner = if let Some(cap) = re!(r"\{\{\s*[^:}]+:\s*([^}]+)\}\}").captures(&inner) {
        cap[1].trim().to_owned()
    } else {
        inner
    };

    if let Some(found) = resolve_file_in_mod_dir(mod_dir, json_parent, &inner) {
        let size = long_path(&found).metadata().map(|m| m.len()).unwrap_or(0);
        let ext = found
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| format!(".{}", s.to_ascii_lowercase()))
            .unwrap_or_default();
        return (Some(found), size, ext);
    }

    // 兜底：按文件名在 mod_dir 内递归大小写不敏感匹配（仅当未含动态占位符时）
    if !inner.contains("{{") {
        if let Some(fname) = Path::new(&inner).file_name().and_then(|s| s.to_str()) {
            let fname_low = fname.to_ascii_lowercase();
            for entry in walkdir::WalkDir::new(long_path(mod_dir))
                .follow_links(false)
                .into_iter()
                .flatten()
            {
                if entry.file_type().is_file()
                    && entry.file_name().to_string_lossy().to_ascii_lowercase() == fname_low
                {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    let ext = entry
                        .path()
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|s| format!(".{}", s.to_ascii_lowercase()))
                        .unwrap_or_default();
                    return (Some(entry.into_path()), size, ext);
                }
            }
        }
    }

    let ext = Path::new(&inner)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_ascii_lowercase()))
        .unwrap_or_default();
    (None, 0, ext)
}

/// 单个内容包内的 AudioChanges 扫描累计状态
struct ModAudioAccum {
    eligible_cues: Vec<EligibleMusicCue>,
    eligible_key_set: HashSet<String>,
    self_patched_streamed_keys: HashSet<String>,
    already_streamed_count: u64,
    untouched_sound_count: u64,
    untouched_ambient_count: u64,
    untouched_wav_music_count: u64,
}

impl ModAudioAccum {
    fn new() -> Self {
        Self {
            eligible_cues: Vec::new(),
            eligible_key_set: HashSet::new(),
            self_patched_streamed_keys: HashSet::new(),
            already_streamed_count: 0,
            untouched_sound_count: 0,
            untouched_ambient_count: 0,
            untouched_wav_music_count: 0,
        }
    }
}

/// 递归解析单个 CP JSON 文件及其静态 `Include` 子文件中的 `Data/AudioChanges` 补丁
#[allow(clippy::too_many_arguments)]
fn walk_cp_json_file(
    mod_dir: &Path,
    json_path: &Path,
    unique_id: &str,
    static_cfg: &HashMap<String, String>,
    enabled_uids: &HashSet<String>,
    visited: &mut HashSet<PathBuf>,
    depth: usize,
    acc: &mut ModAudioAccum,
) {
    if depth > MAX_INCLUDE_DEPTH {
        return;
    }
    let key_path = txt(json_path).to_ascii_lowercase();
    let key_buf = PathBuf::from(key_path);
    if !visited.insert(key_buf) {
        return;
    }
    let Ok(doc) = read_cp_json(json_path) else {
        return;
    };
    let Some(changes) = ci_get(&doc, "Changes").and_then(Value::as_array) else {
        return;
    };
    let json_parent = json_path.parent().unwrap_or(mod_dir);

    for ch in changes {
        if !ch.is_object() {
            continue;
        }
        let Some(action) = ci_str(ch, "Action") else {
            continue;
        };

        // 1. 递归跟踪静态 Include 子文件
        if action.eq_ignore_ascii_case("Include") {
            if let Some(when) = ci_get(ch, "When") {
                if !is_static_include_when_satisfied(when, static_cfg, enabled_uids) {
                    continue;
                }
            }
            if let Some(from_file) = ci_str(ch, "FromFile") {
                for raw_part in from_file.split(',') {
                    let part = replace_mod_id_token(raw_part.trim(), unique_id);
                    if part.is_empty() || part.contains("{{") {
                        continue;
                    }
                    if let Some(child_path) = resolve_file_in_mod_dir(mod_dir, json_parent, &part) {
                        walk_cp_json_file(
                            mod_dir,
                            &child_path,
                            unique_id,
                            static_cfg,
                            enabled_uids,
                            visited,
                            depth + 1,
                            acc,
                        );
                    }
                }
            }
            continue;
        }

        // 2. 检查针对 Data/AudioChanges 的 EditData 补丁
        if !action.eq_ignore_ascii_case("EditData") {
            continue;
        }
        let Some(target) = ci_str(ch, "Target") else {
            continue;
        };
        let targets_audio = target.split(',').any(|t| {
            t.trim()
                .replace('\\', "/")
                .eq_ignore_ascii_case("Data/AudioChanges")
        });
        if !targets_audio {
            continue;
        }
        // 跳过带 TargetField 的局部子字段补丁
        if let Some(tf) = ci_get(ch, "TargetField") {
            let non_empty = match tf {
                Value::Array(a) => !a.is_empty(),
                Value::String(s) => !s.trim().is_empty(),
                Value::Null => false,
                _ => true,
            };
            if non_empty {
                continue;
            }
        }

        let has_when = ci_get(ch, "When").is_some_and(|w| match w {
            Value::Object(m) => !m.is_empty(),
            Value::Null => false,
            _ => true,
        });

        // 记录同包内无条件 Fields 已经把 StreamedVorbis 设为 true 的条目
        if !has_when {
            if let Some(fields) = ci_get(ch, "Fields").and_then(Value::as_object) {
                for (raw_key, fval) in fields {
                    if is_streamed_vorbis_true(ci_get(fval, "StreamedVorbis")) {
                        let k = replace_mod_id_token(raw_key, unique_id);
                        acc.self_patched_streamed_keys.insert(k);
                    }
                }
            }
        }

        let Some(entries) = ci_get(ch, "Entries").and_then(Value::as_object) else {
            continue;
        };

        for (raw_cue_key, entry) in entries {
            if !entry.is_object() {
                continue;
            }
            let cue_key = replace_mod_id_token(raw_cue_key, unique_id);
            let category = ci_str(entry, "Category").unwrap_or("").to_ascii_lowercase();
            match category.as_str() {
                "sound" => {
                    acc.untouched_sound_count += 1;
                    continue;
                }
                "ambient" => {
                    acc.untouched_ambient_count += 1;
                    continue;
                }
                "music" => {}
                _ => continue,
            }

            if is_streamed_vorbis_true(ci_get(entry, "StreamedVorbis")) {
                acc.already_streamed_count += 1;
                continue;
            }

            // 收集并解析 FilePaths
            let raw_fps: Vec<&str> = match ci_get(entry, "FilePaths") {
                Some(Value::Array(arr)) => arr.iter().filter_map(Value::as_str).collect(),
                Some(Value::String(s)) => vec![s.as_str()],
                _ => Vec::new(),
            };
            if raw_fps.is_empty() {
                continue;
            }
            let mut resolved_paths: Vec<PathBuf> = Vec::new();
            let mut total_bytes: u64 = 0;
            let mut all_ogg = true;
            let mut any_wav = false;
            let mut all_found = true;

            for fp in raw_fps {
                let (path_opt, sz, ext) =
                    resolve_audio_file_entry(mod_dir, json_parent, fp, unique_id);
                if ext == ".wav" {
                    any_wav = true;
                }
                if ext != ".ogg" {
                    all_ogg = false;
                }
                if let Some(p) = path_opt {
                    total_bytes += sz;
                    resolved_paths.push(p);
                } else {
                    all_found = false;
                }
            }

            if any_wav {
                acc.untouched_wav_music_count += 1;
                continue;
            }
            if !all_ogg || !all_found {
                continue;
            }
            // 带动态 When 条件或动态占位符键的 EditData 绝不生成静态补丁，防 CP 报找不到键
            if has_when || cue_key.contains("{{") {
                continue;
            }
            // 短音轨（< 128 KiB）跳过
            if total_bytes < MIN_MUSIC_OGG_BYTES {
                continue;
            }

            if acc.eligible_key_set.insert(cue_key.clone()) {
                acc.eligible_cues.push(EligibleMusicCue {
                    cue_key,
                    ogg_bytes: total_bytes,
                    ogg_paths: resolved_paths,
                });
            }
        }
    }
}

/// 纯只读扫描指定 `mods_root` 与模组套件列表，返回全部符合 `[管家] 音乐边播边读` 安全边界的曲目清单
pub fn scan_music_stream_candidates(
    mods_root: &Path,
    suites: &[ModSuite],
) -> MusicStreamScanResult {
    let enabled_uids: HashSet<String> = suites
        .iter()
        .flat_map(|s| s.components.iter())
        .filter(|c| boot_perf::is_component_effectively_enabled(c))
        .map(|c| c.unique_id.to_ascii_lowercase())
        .collect();

    // 按 rel_path 小写排序，保证生成结果完全确定性
    let mut cp_comps: Vec<(&ModSuite, &ModComponent)> = suites
        .iter()
        .flat_map(|s| s.components.iter().map(move |c| (s, c)))
        .filter(|(_, c)| {
            boot_perf::is_component_effectively_enabled(c)
                && !c.unique_id.eq_ignore_ascii_case(BUILTIN_MUSIC_STREAM_UID)
                && !c
                    .unique_id
                    .eq_ignore_ascii_case(LEGACY_MANUAL_OPTIMIZER_UID)
                && c.dependencies.iter().any(|d| {
                    d.is_content_pack_for
                        && d.unique_id
                            .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
                })
        })
        .collect();
    cp_comps.sort_by(|a, b| {
        a.1.rel_path
            .to_ascii_lowercase()
            .cmp(&b.1.rel_path.to_ascii_lowercase())
    });

    let mut result = MusicStreamScanResult::default();
    let mut seen_uids: HashSet<String> = HashSet::new();

    for (suite, comp) in cp_comps {
        if !seen_uids.insert(comp.unique_id.to_ascii_lowercase()) {
            continue;
        }
        let Ok(mod_dir) = checked_existing(mods_root, &comp.rel_path) else {
            continue;
        };
        let content_path = mod_dir.join("content.json");
        if !long_path(&content_path).is_file() {
            continue;
        }
        let Ok(root_doc) = read_cp_json(&content_path) else {
            continue;
        };
        let static_cfg = load_static_cp_config(&mod_dir, &root_doc);
        let mut visited: HashSet<PathBuf> = HashSet::new();
        let mut acc = ModAudioAccum::new();
        walk_cp_json_file(
            &mod_dir,
            &content_path,
            &comp.unique_id,
            &static_cfg,
            &enabled_uids,
            &mut visited,
            0,
            &mut acc,
        );

        // 排除同包内已被无条件 Fields 设为 StreamedVorbis: true 的条目
        if !acc.self_patched_streamed_keys.is_empty() {
            acc.eligible_cues
                .retain(|c| !acc.self_patched_streamed_keys.contains(&c.cue_key));
        }

        result.already_streamed_track_count += acc.already_streamed_count;
        result.untouched_sound_or_wav_count +=
            acc.untouched_sound_count + acc.untouched_wav_music_count;

        if !acc.eligible_cues.is_empty() {
            let mod_bytes: u64 = acc.eligible_cues.iter().map(|c| c.ogg_bytes).sum();
            result.eligible_mod_count += 1;
            result.eligible_track_count += acc.eligible_cues.len() as u64;
            result.eligible_ogg_bytes += mod_bytes;
            result.mods.push(ScannedMusicMod {
                suite_key: Some(suite.suite_key.clone()),
                unique_id: comp.unique_id.clone(),
                display_name: comp.name.clone(),
                category: comp.category.clone(),
                eligible_cues: acc.eligible_cues,
                eligible_ogg_bytes: mod_bytes,
                already_streamed_count: acc.already_streamed_count,
                untouched_sound_count: acc.untouched_sound_count,
                untouched_ambient_count: acc.untouched_ambient_count,
            });
        }
    }

    result
}

/// 生成 `[管家] 音乐边播边读` 的 `manifest.json` 与 `content.json`（与第一阶段实机验证原型逐字段一致）
pub fn build_music_stream_pack_json(scan: &MusicStreamScanResult) -> (Value, Value) {
    let manifest = json!({
        "Name": BUILTIN_MUSIC_STREAM_DIR,
        "Author": "SdvModManager",
        "Version": "1.0.0",
        "Description": "由星露谷模组管家自动生成：将大型音乐包中未开启流式读取的 Music 类长 OGG 音轨设为边播边读（StreamedVorbis: true），不改音质、音量和循环，不影响玩法，可随时在管家内停用或撤销。",
        "UniqueID": BUILTIN_MUSIC_STREAM_UID,
        "MinimumApiVersion": "4.0.0",
        "ContentPackFor": {
            "UniqueID": "Pathoschild.ContentPatcher"
        }
    });

    let mut changes: Vec<Value> = Vec::new();
    for m in &scan.mods {
        let mut fields = serde_json::Map::new();
        for cue in &m.eligible_cues {
            fields.insert(cue.cue_key.clone(), json!({ "StreamedVorbis": true }));
        }
        if !fields.is_empty() {
            changes.push(json!({
                "LogName": format!("{} · {} ({})", BUILTIN_MUSIC_STREAM_DIR, m.display_name, m.unique_id),
                "Action": "EditData",
                "Target": "Data/AudioChanges",
                "Priority": "Late",
                "When": {
                    "HasMod": m.unique_id
                },
                "Fields": Value::Object(fields)
            }));
        }
    }

    let content = json!({
        "Format": "2.4.0",
        "Changes": changes
    });

    (manifest, content)
}

/// 将生成的或磁盘上已有的 `content.json` 规范化为 `(lowercase HasMod uid -> BTreeSet<cue_key>)` 集合用于精准比对是否过期
fn canonical_patch_signature(content: &Value) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let Some(changes) = ci_get(content, "Changes").and_then(Value::as_array) else {
        return out;
    };
    for ch in changes {
        let Some(uid) = ci_get(ch, "When")
            .and_then(|w| ci_str(w, "HasMod"))
            .map(|s| s.to_ascii_lowercase())
        else {
            continue;
        };
        let Some(fields) = ci_get(ch, "Fields").and_then(Value::as_object) else {
            continue;
        };
        let set = out.entry(uid).or_default();
        for (k, v) in fields {
            if is_streamed_vorbis_true(ci_get(v, "StreamedVorbis")) {
                set.insert(k.clone());
            }
        }
    }
    out
}

/// 纯 Rust 只读解析 OGG Vorbis 文件头与末尾页，返回声道数、采样率、时长与 EOS 标记
#[cfg_attr(not(test), allow(dead_code))]
pub fn inspect_ogg_vorbis_header(path: &Path) -> AppResult<OggVorbisHeaderInfo> {
    let data = fs::read(long_path(path))?;
    let file_bytes = data.len() as u64;
    if data.len() < 58 || &data[0..4] != b"OggS" {
        return Err(AppError::invalid("不是有效的 OggS 容器文件"));
    }
    if data[4] != 0 {
        return Err(AppError::invalid("不支持的 Ogg 容器版本号"));
    }
    let header_type = data[5];
    if header_type & 0x02 == 0 {
        return Err(AppError::invalid("首页缺少 Ogg BOS（流起始）标记"));
    }
    let seg_count = data[26] as usize;
    let payload_offset = 27 + seg_count;
    if data.len() < payload_offset + 30 {
        return Err(AppError::invalid("Ogg 首页截断，缺少 Vorbis 识别头"));
    }
    let id_hdr = &data[payload_offset..payload_offset + 30];
    if id_hdr[0] != 0x01 || &id_hdr[1..7] != b"vorbis" {
        return Err(AppError::invalid(
            "非标准 Vorbis 编码（缺少 \\x01vorbis 识别头）",
        ));
    }
    let vorbis_ver = u32::from_le_bytes([id_hdr[7], id_hdr[8], id_hdr[9], id_hdr[10]]);
    if vorbis_ver != 0 {
        return Err(AppError::invalid(format!(
            "非标准 Vorbis 版本：{vorbis_ver}"
        )));
    }
    let channels = id_hdr[11];
    let sample_rate = u32::from_le_bytes([id_hdr[12], id_hdr[13], id_hdr[14], id_hdr[15]]);
    let framing_flag = id_hdr[29] & 0x01;
    if channels == 0 || sample_rate == 0 || framing_flag != 1 {
        return Err(AppError::invalid("Vorbis 识别头参数非法"));
    }

    // 从文件末尾 128 KiB 向前扫描最后一个有效 OggS 页，提取 granule_position 计算时长并核验 EOS
    let scan_start = data.len().saturating_sub(128 * 1024);
    let mut last_granule: Option<u64> = None;
    let mut has_eos = false;
    let mut pos = data.len().saturating_sub(27);
    loop {
        if &data[pos..pos + 4] == b"OggS" && data[pos + 4] == 0 {
            let page_flags = data[pos + 5];
            let granule = u64::from_le_bytes([
                data[pos + 6],
                data[pos + 7],
                data[pos + 8],
                data[pos + 9],
                data[pos + 10],
                data[pos + 11],
                data[pos + 12],
                data[pos + 13],
            ]);
            if page_flags & 0x04 != 0 {
                has_eos = true;
            }
            if granule != u64::MAX && granule > 0 {
                last_granule = Some(granule);
                break;
            }
        }
        if pos <= scan_start {
            break;
        }
        pos -= 1;
    }

    let duration_secs = last_granule.map(|g| g as f64 / sample_rate as f64);
    Ok(OggVorbisHeaderInfo {
        channels,
        sample_rate,
        duration_secs,
        has_eos,
        file_bytes,
    })
}

type SuiteCompRef<'a> = (&'a ModSuite, &'a ModComponent);

/// 在已扫描套件中定位管家内置音乐优化包与旧版手工包；
/// 存在多副本时优先选实际启用（`enabled && !parent_disabled`）的副本，其次非父级停用副本，按相对路径稳定排序。
fn find_builtin_and_legacy(
    suites: &[ModSuite],
) -> (Option<SuiteCompRef<'_>>, Option<SuiteCompRef<'_>>) {
    let find_uid = |uid: &str| {
        let mut matches: Vec<SuiteCompRef<'_>> = suites
            .iter()
            .flat_map(|s| s.components.iter().map(move |c| (s, c)))
            .filter(|(_, c)| c.unique_id.eq_ignore_ascii_case(uid))
            .collect();
        matches.sort_by(|(_, a), (_, b)| {
            let eff_a = boot_perf::is_component_effectively_enabled(a);
            let eff_b = boot_perf::is_component_effectively_enabled(b);
            eff_b
                .cmp(&eff_a)
                .then_with(|| a.parent_disabled.cmp(&b.parent_disabled))
                .then_with(|| {
                    a.rel_path
                        .to_ascii_lowercase()
                        .cmp(&b.rel_path.to_ascii_lowercase())
                })
        });
        matches.into_iter().next()
    };
    (
        find_uid(BUILTIN_MUSIC_STREAM_UID),
        find_uid(LEGACY_MANUAL_OPTIMIZER_UID),
    )
}

/// 判断目录在磁盘上是否完全为空（读取失败保守返回 `false`）
fn is_dir_empty(dir: &Path) -> bool {
    let Ok(mut rd) = fs::read_dir(long_path(dir)) else {
        return false;
    };
    rd.next().is_none()
}

/// 基于扫描结果与当前库状态构造 `BootOptimizationItemPreview`
fn build_music_stream_item_preview(
    mods_root: &Path,
    suites: &[ModSuite],
    scan: &MusicStreamScanResult,
    expected_content: &Value,
) -> BootOptimizationItemPreview {
    let (builtin, legacy) = find_builtin_and_legacy(suites);
    let (sinz, _) = boot_perf::find_sinz_and_stardropium(suites);
    let sinz_enabled = sinz.is_some_and(boot_perf::is_suite_effectively_enabled);
    let legacy_enabled =
        legacy.is_some_and(|(_, c)| boot_perf::is_component_effectively_enabled(c));

    let expected_sig = canonical_patch_signature(expected_content);
    let mut notes_zh: Vec<String> = Vec::new();
    let mut target_rel_path = BUILTIN_MUSIC_STREAM_DIR.to_owned();

    let status = match builtin {
        Some((_, comp)) => {
            target_rel_path = comp.rel_path.clone();
            let comp_enabled = boot_perf::is_component_effectively_enabled(comp);
            let installed_sig = checked_existing(mods_root, &comp.rel_path)
                .ok()
                .and_then(|d| jsonc::read(d.join("content.json")).ok())
                .map(|v| canonical_patch_signature(&v));
            let is_up_to_date = installed_sig.as_ref() == Some(&expected_sig);
            if !comp_enabled {
                if !is_up_to_date && scan.eligible_track_count > 0 {
                    notes_zh.push(format!(
                        "当前已停用；重新启用时将按最新模组库自动刷新（覆盖 {} 个音乐包、{} 首长音轨）",
                        scan.eligible_mod_count, scan.eligible_track_count
                    ));
                }
                "disabled".to_owned()
            } else if is_up_to_date {
                "applied".to_owned()
            } else {
                notes_zh.push(format!(
                    "检测到模组库已发生变化，建议刷新「{}」（最新扫描覆盖 {} 个包、{} 首曲目）",
                    BUILTIN_MUSIC_STREAM_DIR, scan.eligible_mod_count, scan.eligible_track_count
                ));
                "outdated".to_owned()
            }
        }
        None => {
            if scan.eligible_track_count == 0 {
                "not_needed".to_owned()
            } else {
                "not_applied".to_owned()
            }
        }
    };

    if legacy_enabled {
        let legacy_name = legacy
            .map(|(_, c)| c.name.as_str())
            .unwrap_or("[CP] StreamedVorbis Music Optimizer");
        notes_zh.push(format!(
            "检测到旧版手工包「{legacy_name}」，启用后由管家接管（同一事务中原地停用旧包，后悔药撤销时一并还原）"
        ));
    }

    let external_accelerator_detected = match (sinz_enabled, legacy_enabled) {
        (true, true) => Some(format!(
            "{}；{}",
            sinz.map(|s| s.display_name.as_str())
                .unwrap_or("SinZational Speedy Solutions"),
            legacy
                .map(|(_, c)| c.name.as_str())
                .unwrap_or("[CP] StreamedVorbis Music Optimizer")
        )),
        (true, false) => Some(
            sinz.map(|s| s.display_name.clone())
                .unwrap_or_else(|| "SinZational Speedy Solutions".into()),
        ),
        (false, true) => Some(
            legacy
                .map(|(_, c)| c.name.clone())
                .unwrap_or_else(|| "[CP] StreamedVorbis Music Optimizer".into()),
        ),
        (false, false) => None,
    };

    let mut affected_mods: Vec<MusicStreamModPreview> = scan
        .mods
        .iter()
        .map(|m| MusicStreamModPreview {
            suite_key: m.suite_key.clone(),
            unique_id: m.unique_id.clone(),
            display_name: m.display_name.clone(),
            category: m.category.clone(),
            eligible_music_track_count: m.eligible_cues.len() as u64,
            eligible_ogg_bytes: m.eligible_ogg_bytes,
            already_streamed_count: m.already_streamed_count,
            untouched_sound_count: m.untouched_sound_count,
            untouched_ambient_count: m.untouched_ambient_count,
            sample_cue_ids: m
                .eligible_cues
                .iter()
                .take(5)
                .map(|c| c.cue_key.clone())
                .collect(),
        })
        .collect();
    affected_mods.sort_by(|a, b| {
        b.eligible_ogg_bytes
            .cmp(&a.eligible_ogg_bytes)
            .then_with(|| a.unique_id.cmp(&b.unique_id))
    });

    let expected_benefit_zh = if scan.eligible_track_count == 0 {
        "当前已启用的音乐包都已开启流式读取，暂无需生成此优化包。".into()
    } else {
        let mib = scan.eligible_ogg_bytes as f64 / (1024.0 * 1024.0);
        format!(
            "可避免启动时一次性把 {mib:.1} MiB（{} 首）音乐解压成未压缩音频；标准音频管线下实测可省下十余至二十余秒启动等待并减少约 500 MB+ 内存占用。",
            scan.eligible_track_count
        )
    };

    BootOptimizationItemPreview {
        optimization_id: OPT_ID_MUSIC_STREAM.into(),
        title_zh: BUILTIN_MUSIC_STREAM_DIR.into(),
        builtin_unique_id: BUILTIN_MUSIC_STREAM_UID.into(),
        target_rel_path,
        status,
        zero_gameplay_impact: true,
        what_it_does_zh: "自动把大型音乐包里未开启流式读取的 Music 类长 OGG 曲目设为边播边读（StreamedVorbis: true），免除启动时一次性把整首歌解压进内存。".into(),
        safety_boundaries_zh: vec![
            "只处理 Category 为 Music 且体积 ≥ 128 KB 的无动态条件长 OGG 音轨".into(),
            "绝不改音量、循环与分类，绝不触碰 Sound 音效、Ambient 环境音与 .wav 文件".into(),
            "生成、停用与移入回收站全部走管家事务，可随时一键撤销".into(),
        ],
        eligible_mod_count: scan.eligible_mod_count,
        eligible_track_count: scan.eligible_track_count,
        eligible_ogg_bytes: scan.eligible_ogg_bytes,
        already_streamed_track_count: scan.already_streamed_track_count,
        untouched_sound_or_wav_count: scan.untouched_sound_or_wav_count,
        external_accelerator_detected,
        expected_benefit_zh,
        notes_zh,
        affected_mods,
    }
}

/// 汇总只读预览页面的环境体检建议（结合当前实时模组库状态与最近一次日志剖析）
fn collect_preview_advisories(
    engine: &Engine,
    suites: &[ModSuite],
    music_item: &BootOptimizationItemPreview,
) -> Vec<BootHealthAdvisory> {
    let mut advisories: Vec<BootHealthAdvisory> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    // 1. 实时库核查：Stardropium 与 SinZ 同时启用且 SinZ 未显式开启 EnableImageCache 时主动提示冲突并附带停用建议操作
    let (sinz, stardropium) = boot_perf::find_sinz_and_stardropium(suites);
    if let (Some(sinz_s), Some(star_s)) = (sinz, stardropium) {
        if boot_perf::is_suite_effectively_enabled(sinz_s)
            && boot_perf::is_suite_effectively_enabled(star_s)
            && !boot_perf::is_sinz_image_cache_explicitly_enabled(engine.mods(), sinz_s)
        {
            if let Some(suggested) =
                boot_perf::build_sinz_disable_suggested_action(Some(engine.mods()), suites)
            {
                seen_ids.insert("stardropium_sinz_cache_conflict".into());
                advisories.push(BootHealthAdvisory {
                    advisory_id: "stardropium_sinz_cache_conflict".into(),
                    severity: "recommend".into(),
                    title_zh: "Stardropium 与 SinZational Speedy Solutions 发生图片缓存避让冲突"
                        .into(),
                    detail_zh: "同时启用了 Stardropium 与 SinZational Speedy Solutions：Stardropium 检测到 SinZ 后会主动关闭自己的图片缓存，而 SinZ 默认关闭 EnableImageCache，导致界面大贴图无缓存重复合成。不建议盲目开启 SinZ 图片缓存（易致内存暴涨），建议停用 SinZational Speedy Solutions，改由 Stardropium 接管缓存并配合管家的「[管家] 音乐边播边读」加速。".into(),
                    estimated_saving_zh: Some(
                        "停用冲突的 SinZational Speedy Solutions 后，阶段 8 沙盒实测可省下十几到二十多秒"
                            .into(),
                    ),
                    action_kind: "toggle_mods".into(),
                    action_target: Some(suggested.suite_key.clone()),
                    related_suite_keys: vec![sinz_s.suite_key.clone(), star_s.suite_key.clone()],
                    suggested_action: Some(suggested),
                });
            }
        }
    }

    // 2. 合并最近一次启动记录或 SMAPI-latest.txt 的体检建议（并按当前实时模组库与 SinZ 配置刷新建议操作门控）
    let mut log_advisories: Vec<BootHealthAdvisory> = boot_perf::load_sorted_boot_runs(&engine.db)
        .ok()
        .and_then(|runs| runs.into_iter().next())
        .map(|r| r.breakdown.advisories)
        .unwrap_or_else(|| {
            let latest = engine.logs.join("SMAPI-latest.txt");
            if long_path(&latest).is_file() {
                if let Ok(raw) = fs::read(long_path(&latest)) {
                    let text = smapi_log::decode_log(&raw);
                    return boot_perf::analyze_smapi_boot_log(&text, suites).advisories;
                }
            }
            Vec::new()
        });

    boot_perf::refresh_advisory_actions(&mut log_advisories, suites, Some(engine.mods()));
    for adv in log_advisories {
        if adv.advisory_id == "unstreamed_music_ogg" && music_item.status == "applied" {
            continue;
        }
        if adv.advisory_id == "stardropium_sinz_cache_conflict" && adv.suggested_action.is_none() {
            // 实时预览仅展示当前仍存在的冲突；若玩家已停用任一方则不再在预览页重复告警
            continue;
        }
        if seen_ids.insert(adv.advisory_id.clone()) {
            advisories.push(adv);
        }
    }

    advisories
}

// ─────────────── Q 节 B2 IPC 命令正式实现（preview / apply / revert） ───────────────

impl Engine {
    /// 预览、应用、撤销前先核对磁盘上音乐优化包与旧手工包目录及其 `manifest.json` 是否真实存在：
    /// - 缓存与磁盘对不上时立即失效并重扫；
    /// - 只剩一个空目录（无 `manifest.json` 且目录内无任何文件）时顺手清掉，防止后续写入报冲突。
    fn ensure_boot_opt_disk_consistent(&mut self, allow_cleanup: bool) -> AppResult<Vec<ModSuite>> {
        let suites = self.lib()?.suites.clone();
        let mods_root = self.mods().to_owned();
        if !long_path(&mods_root).is_dir() {
            return Ok(suites);
        }

        let mut need_rescan = false;
        let mut cached_rel_paths: HashSet<String> = HashSet::new();
        for s in &suites {
            for c in &s.components {
                let norm = c.rel_path.replace('\\', "/").to_ascii_lowercase();
                cached_rel_paths.insert(norm);
                if c.unique_id.eq_ignore_ascii_case(BUILTIN_MUSIC_STREAM_UID)
                    || c.unique_id
                        .eq_ignore_ascii_case(LEGACY_MANUAL_OPTIMIZER_UID)
                {
                    let dir_ok = checked_existing(&mods_root, &c.rel_path).ok();
                    let valid_on_disk = dir_ok.as_ref().is_some_and(|d| {
                        long_path(d).is_dir() && long_path(&d.join("manifest.json")).is_file()
                    });
                    if !valid_on_disk {
                        if let Some(d) = dir_ok {
                            if allow_cleanup && long_path(&d).is_dir() && is_dir_empty(&d) {
                                let _ = fs::remove_dir(long_path(&d));
                            }
                        }
                        need_rescan = true;
                    }
                }
            }
        }

        // 核对默认内置包路径（启用态与 `.` 停用态）：处理外部手动删空只留空目录或外部新增的情况
        for default_rel in [
            BUILTIN_MUSIC_STREAM_DIR.to_owned(),
            format!(".{BUILTIN_MUSIC_STREAM_DIR}"),
        ] {
            let Ok(dir) = checked_existing(&mods_root, &default_rel) else {
                continue;
            };
            if !long_path(&dir).is_dir() {
                continue;
            }
            if is_dir_empty(&dir) {
                if allow_cleanup {
                    let _ = fs::remove_dir(long_path(&dir));
                }
                if cached_rel_paths.contains(&default_rel.to_ascii_lowercase()) {
                    need_rescan = true;
                }
            } else if long_path(&dir.join("manifest.json")).is_file()
                && !cached_rel_paths.contains(&default_rel.to_ascii_lowercase())
            {
                need_rescan = true;
            }
        }

        if need_rescan {
            self.invalidate_library();
            return Ok(self.lib()?.suites.clone());
        }
        Ok(suites)
    }

    /// Q.3 只读预览当前模组库可用的零玩法影响加载加速项（核心项 `[管家] 音乐边播边读`）
    pub fn preview_boot_optimizations(&mut self) -> AppResult<BootOptimizationPreviewResponse> {
        let suites = self.ensure_boot_opt_disk_consistent(!(self.game_running)())?;
        let scan = scan_music_stream_candidates(self.mods(), &suites);
        let (_, expected_content) = build_music_stream_pack_json(&scan);
        let item = build_music_stream_item_preview(self.mods(), &suites, &scan, &expected_content);
        let advisories = collect_preview_advisories(self, &suites, &item);
        Ok(BootOptimizationPreviewResponse {
            items: vec![item],
            advisories,
        })
    }

    /// Q.4 生成/更新并启用指定加载加速项：
    /// - 游戏运行中（非 `dry_run`）拒绝 `GAME_RUNNING`；
    /// - 走现有安装事务（`execute_install` + `backups/` + `undo` + `jobs`）返回 `job_id`，支持 `rollback_job` 后悔药撤销；
    /// - 若旧版手工包 `Tisu.StreamedVorbisMusicOptimizer` 处于启用态，在**同一个事务**内用 `.` 前缀原地停用（不移入回收站），撤销时两者一并还原。
    pub fn apply_boot_optimization(
        &mut self,
        p: ApplyBootOptimizationRequest,
    ) -> AppResult<BootOptimizationActionResult> {
        if p.optimization_id != OPT_ID_MUSIC_STREAM {
            return Err(AppError::not_found(format!(
                "未知的启动优化项：{}",
                p.optimization_id
            )));
        }
        if !p.dry_run {
            self.guard()?;
        }

        let suites = self.ensure_boot_opt_disk_consistent(!p.dry_run || !(self.game_running)())?;
        let scan = scan_music_stream_candidates(self.mods(), &suites);
        let (manifest_json, content_json) = build_music_stream_pack_json(&scan);
        let preview_before =
            build_music_stream_item_preview(self.mods(), &suites, &scan, &content_json);
        let (builtin, legacy) = find_builtin_and_legacy(&suites);
        let legacy_to_disable: Option<RenamedPathPair> = legacy
            .filter(|(_, c)| boot_perf::is_component_effectively_enabled(c))
            .map(|(_, c)| ops::toggle_path(c, false))
            .transpose()?;

        if p.dry_run {
            let msg = if let Some(ref lp) = legacy_to_disable {
                format!(
                    "预览生成「{}」（覆盖 {} 个音乐包、{} 首 Music 长音轨），并在同一事务中原地停用旧版手工包（{}）",
                    BUILTIN_MUSIC_STREAM_DIR,
                    scan.eligible_mod_count,
                    scan.eligible_track_count,
                    lp.from
                )
            } else if scan.eligible_track_count == 0 {
                format!(
                    "当前没有需要开启流式读取的未流式 Music 长音轨，无需生成「{}」",
                    BUILTIN_MUSIC_STREAM_DIR
                )
            } else {
                format!(
                    "预览生成「{}」（覆盖 {} 个音乐包、{} 首 Music 长音轨）",
                    BUILTIN_MUSIC_STREAM_DIR, scan.eligible_mod_count, scan.eligible_track_count
                )
            };
            return Ok(BootOptimizationActionResult {
                optimization_id: p.optimization_id,
                action: "dry_run".into(),
                dry_run: true,
                job_id: None,
                trash_id: None,
                patched_mod_count: scan.eligible_mod_count,
                patched_track_count: scan.eligible_track_count,
                patched_ogg_bytes: scan.eligible_ogg_bytes,
                message: msg,
                item: preview_before,
            });
        }

        // 若尚未安装且当前模组库无需优化且无旧包需接管，直接返回 noop
        if builtin.is_none() && scan.eligible_track_count == 0 && legacy_to_disable.is_none() {
            return Ok(BootOptimizationActionResult {
                optimization_id: p.optimization_id,
                action: "noop".into(),
                dry_run: false,
                job_id: None,
                trash_id: None,
                patched_mod_count: 0,
                patched_track_count: 0,
                patched_ogg_bytes: 0,
                message: "当前已启用的音乐包都已开启流式读取，无需生成优化包".into(),
                item: preview_before,
            });
        }

        // 若已启用且内容最新，且没有旧手工包需要顺带停用，直接返回 noop
        if preview_before.status == "applied" && legacy_to_disable.is_none() {
            return Ok(BootOptimizationActionResult {
                optimization_id: p.optimization_id,
                action: "noop".into(),
                dry_run: false,
                job_id: None,
                trash_id: None,
                patched_mod_count: scan.eligible_mod_count,
                patched_track_count: scan.eligible_track_count,
                patched_ogg_bytes: scan.eligible_ogg_bytes,
                message: format!(
                    "「{}」已是最新且已启用（覆盖 {} 个音乐包、{} 首曲目）",
                    BUILTIN_MUSIC_STREAM_DIR, scan.eligible_mod_count, scan.eligible_track_count
                ),
                item: preview_before,
            });
        }

        // 确定启用后的目标相对路径（若已装在某个分类下且被停用，去掉 `.` 前缀原地恢复）
        let (target_rel, existing_disabled_rel, existing_enabled_rel) = match builtin {
            Some((_, comp)) => {
                if boot_perf::is_component_effectively_enabled(comp) {
                    (comp.rel_path.clone(), None, Some(comp.rel_path.clone()))
                } else if !comp.enabled && !comp.parent_disabled {
                    let pair = ops::toggle_path(comp, true)?;
                    (pair.to, Some(comp.rel_path.clone()), None)
                } else {
                    // 随外层父目录停用时，直接在 Mods 根目录生成独立内置包
                    (BUILTIN_MUSIC_STREAM_DIR.to_owned(), None, None)
                }
            }
            None => (BUILTIN_MUSIC_STREAM_DIR.to_owned(), None, None),
        };

        let start = Instant::now();
        let job = id();
        let dst = checked_existing(self.mods(), &target_rel)?;
        let backup_dir = checked(&self.root, &format!("backups/{job}"))?;
        let mut backup_dir_created = false;
        let tmp = LongTempDir::new_in(".sdv-mm-", self.mods())?;
        let staged = tmp.path().join("new0");
        fs::create_dir_all(&staged)?;

        fs::write(
            staged.join("manifest.json"),
            serde_json::to_string_pretty(&manifest_json)?,
        )?;
        fs::write(
            staged.join("content.json"),
            serde_json::to_string_pretty(&content_json)?,
        )?;

        let mut moves: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut u = Undo {
            install_root: Some(self.mods().to_owned()),
            ..Default::default()
        };

        let prepare_res = (|| -> AppResult<bool> {
            let saved_backup = if let Some(ref cur_rel) = existing_enabled_rel {
                let cur_dir = checked_existing(self.mods(), cur_rel)?;
                // 仅在真正需要写回滚备份压缩包时才建目录，避免新建或失败时遗留空 backups/<job> 目录
                fs::create_dir_all(long_path(&backup_dir))?;
                backup_dir_created = true;
                let zip = backup_dir.join("0.zip");
                staging::zip_tree(&cur_dir, &zip)?;
                moves.push((cur_dir, tmp.path().join("old0")));
                Some(zip)
            } else if let Some(ref dis_rel) = existing_disabled_rel {
                let dis_dir = checked_existing(self.mods(), dis_rel)?;
                fs::create_dir_all(long_path(&backup_dir))?;
                backup_dir_created = true;
                let zip = backup_dir.join("0.zip");
                staging::zip_tree(&dis_dir, &zip)?;
                moves.push((dis_dir.clone(), tmp.path().join("old_dis0")));
                // 撤销时：prepare_restore 先把新包删掉并按 backup 还原到 dst，随后 u.moves 逆序将其移回 dis_dir
                u.moves.push((dis_dir, dst.clone()));
                Some(zip)
            } else {
                None
            };

            moves.push((staged, dst.clone()));
            u.install.push((target_rel.clone(), saved_backup));
            u.installed_ids.insert(
                target_rel.clone(),
                (BUILTIN_MUSIC_STREAM_UID.to_owned(), "1.0.0".to_owned()),
            );

            // 若检测到旧版手工包处于启用态，在同一个原子安装事务里直接原地加 `.` 前缀停用（不移进回收站）
            if let Some(ref lp) = legacy_to_disable {
                let legacy_from = checked_existing(self.mods(), &lp.from)?;
                let legacy_to = checked_existing(self.mods(), &lp.to)?;
                if !long_path(&legacy_from).is_dir() || long_path(&legacy_to).try_exists()? {
                    return Err(AppError::invalid(format!(
                        "旧版手工包停用目标冲突：{}",
                        lp.to
                    )));
                }
                moves.push((legacy_from.clone(), legacy_to.clone()));
                u.moves.push((legacy_from, legacy_to));
                Ok(true)
            } else {
                Ok(false)
            }
        })();

        let took_over_legacy = match prepare_res {
            Ok(v) => v,
            Err(e) => {
                if backup_dir_created {
                    let _ = fs::remove_dir_all(long_path(&backup_dir));
                }
                return Err(e);
            }
        };

        let affected_count = 1 + usize::from(took_over_legacy);
        let install_res = self.execute_install(&moves, Some(tmp), &u.install.clone(), || {
            self.record(
                &job,
                "apply_boot_optimization",
                affected_count,
                start,
                Some(&u),
            )
        });
        if let Err(e) = install_res {
            // 若自动恢复已完成（非恢复未完成错误），清掉本次未生效的备份目录，避免留下孤儿备份目录
            if backup_dir_created && !e.message.contains("自动恢复未完成") {
                let _ = fs::remove_dir_all(long_path(&backup_dir));
            }
            return Err(e);
        }
        self.invalidate_library();

        // 事务完成后重新扫描生成最新预览状态
        let suites_after = self.lib()?.suites.clone();
        let scan_after = scan_music_stream_candidates(self.mods(), &suites_after);
        let (_, content_after) = build_music_stream_pack_json(&scan_after);
        let item_after = build_music_stream_item_preview(
            self.mods(),
            &suites_after,
            &scan_after,
            &content_after,
        );

        let action = if existing_disabled_rel.is_some() {
            "enabled"
        } else if existing_enabled_rel.is_some() {
            "updated"
        } else {
            "applied"
        };
        let message = if took_over_legacy {
            format!(
                "已生成并启用「{}」（覆盖 {} 个音乐包、{} 首 Music 长音轨），并在同一事务中原地停用了旧版手工包（通过后悔药撤销时两者将一并还原）",
                BUILTIN_MUSIC_STREAM_DIR, scan.eligible_mod_count, scan.eligible_track_count
            )
        } else if action == "updated" {
            format!(
                "已按最新模组库刷新「{}」（覆盖 {} 个音乐包、{} 首 Music 长音轨），下次启动游戏生效",
                BUILTIN_MUSIC_STREAM_DIR, scan.eligible_mod_count, scan.eligible_track_count
            )
        } else {
            format!(
                "已生成并启用「{}」（覆盖 {} 个音乐包、{} 首 Music 长音轨），下次启动游戏生效（可随时在后悔药撤销）",
                BUILTIN_MUSIC_STREAM_DIR, scan.eligible_mod_count, scan.eligible_track_count
            )
        };

        Ok(BootOptimizationActionResult {
            optimization_id: p.optimization_id,
            action: action.into(),
            dry_run: false,
            job_id: Some(job),
            trash_id: None,
            patched_mod_count: scan.eligible_mod_count,
            patched_track_count: scan.eligible_track_count,
            patched_ogg_bytes: scan.eligible_ogg_bytes,
            message,
            item: item_after,
        })
    }

    /// Q.5 停用或移入回收站撤销指定加载加速项：
    /// - 游戏运行中（非 `dry_run`）拒绝 `GAME_RUNNING`；
    /// - 仅处理管家自己的 `[管家] 音乐边播边读` 包，**绝不自动重新启用旧版手工包**，并在返回说明中明确告知。
    pub fn revert_boot_optimization(
        &mut self,
        p: RevertBootOptimizationRequest,
    ) -> AppResult<BootOptimizationActionResult> {
        if p.optimization_id != OPT_ID_MUSIC_STREAM {
            return Err(AppError::not_found(format!(
                "未知的启动优化项：{}",
                p.optimization_id
            )));
        }
        let mode = p.mode.as_deref().unwrap_or("trash");
        if !matches!(mode, "trash" | "disable") {
            return Err(AppError::invalid(format!("不支持的撤销模式：{mode}")));
        }
        if !p.dry_run {
            self.guard()?;
        }

        let suites = self.ensure_boot_opt_disk_consistent(!p.dry_run || !(self.game_running)())?;
        let scan = scan_music_stream_candidates(self.mods(), &suites);
        let (_, expected_content) = build_music_stream_pack_json(&scan);
        let preview_before =
            build_music_stream_item_preview(self.mods(), &suites, &scan, &expected_content);
        let (builtin, legacy) = find_builtin_and_legacy(&suites);
        let legacy_disabled_present =
            legacy.is_some_and(|(_, c)| !boot_perf::is_component_effectively_enabled(c));

        let legacy_note = if legacy_disabled_present {
            "（仅处理管家自己的包，不会自动重新启用旧版手工包；如需恢复旧包请手动启用或通过后悔药撤销）"
        } else {
            "（仅处理管家自己的包，不会自动重新启用其他手工包）"
        };

        let Some((builtin_suite, builtin_comp)) = builtin else {
            return Ok(BootOptimizationActionResult {
                optimization_id: p.optimization_id,
                action: "noop".into(),
                dry_run: p.dry_run,
                job_id: None,
                trash_id: None,
                patched_mod_count: scan.eligible_mod_count,
                patched_track_count: scan.eligible_track_count,
                patched_ogg_bytes: scan.eligible_ogg_bytes,
                message: format!("「{}」当前未安装，无需撤销", BUILTIN_MUSIC_STREAM_DIR),
                item: preview_before,
            });
        };

        let suite_key = builtin_suite.suite_key.clone();
        let comp_enabled = boot_perf::is_component_effectively_enabled(builtin_comp);

        if p.dry_run {
            let msg = if mode == "disable" {
                format!("预览原地停用「{}」{legacy_note}", BUILTIN_MUSIC_STREAM_DIR)
            } else {
                format!(
                    "预览将「{}」软卸载移入回收站{legacy_note}",
                    BUILTIN_MUSIC_STREAM_DIR
                )
            };
            return Ok(BootOptimizationActionResult {
                optimization_id: p.optimization_id,
                action: "dry_run".into(),
                dry_run: true,
                job_id: None,
                trash_id: None,
                patched_mod_count: scan.eligible_mod_count,
                patched_track_count: scan.eligible_track_count,
                patched_ogg_bytes: scan.eligible_ogg_bytes,
                message: msg,
                item: preview_before,
            });
        }

        if mode == "disable" {
            if !comp_enabled {
                return Ok(BootOptimizationActionResult {
                    optimization_id: p.optimization_id,
                    action: "noop".into(),
                    dry_run: false,
                    job_id: None,
                    trash_id: None,
                    patched_mod_count: scan.eligible_mod_count,
                    patched_track_count: scan.eligible_track_count,
                    patched_ogg_bytes: scan.eligible_ogg_bytes,
                    message: format!(
                        "「{}」已处于停用状态{legacy_note}",
                        BUILTIN_MUSIC_STREAM_DIR
                    ),
                    item: preview_before,
                });
            }
            let toggle_res = self.toggle_mods(ToggleModsRequest {
                target_type: "suite".into(),
                targets: vec![suite_key],
                enable: false,
                cascade_dependents: false,
                dry_run: false,
            })?;
            let suites_after = self.lib()?.suites.clone();
            let scan_after = scan_music_stream_candidates(self.mods(), &suites_after);
            let (_, content_after) = build_music_stream_pack_json(&scan_after);
            let item_after = build_music_stream_item_preview(
                self.mods(),
                &suites_after,
                &scan_after,
                &content_after,
            );
            return Ok(BootOptimizationActionResult {
                optimization_id: p.optimization_id,
                action: "disabled".into(),
                dry_run: false,
                job_id: toggle_res.job_id,
                trash_id: None,
                patched_mod_count: scan_after.eligible_mod_count,
                patched_track_count: scan_after.eligible_track_count,
                patched_ogg_bytes: scan_after.eligible_ogg_bytes,
                message: format!("已停用「{}」{legacy_note}", BUILTIN_MUSIC_STREAM_DIR),
                item: item_after,
            });
        }

        // mode == "trash"：复用现有 uninstall_suites 软卸载移入回收站并记 uninstall 事务
        let uninstall_report = self.uninstall_suites(UninstallRequest {
            suite_keys: vec![suite_key],
            include_orphan_translations: false,
            dry_run: false,
        })?;
        let trash_id = self
            .list_trash()?
            .into_iter()
            .find(|t| t.job_id == uninstall_report.job_id)
            .map(|t| t.trash_id);

        let suites_after = self.lib()?.suites.clone();
        let scan_after = scan_music_stream_candidates(self.mods(), &suites_after);
        let (_, content_after) = build_music_stream_pack_json(&scan_after);
        let item_after = build_music_stream_item_preview(
            self.mods(),
            &suites_after,
            &scan_after,
            &content_after,
        );

        Ok(BootOptimizationActionResult {
            optimization_id: p.optimization_id,
            action: "trashed".into(),
            dry_run: false,
            job_id: Some(uninstall_report.job_id),
            trash_id,
            patched_mod_count: scan_after.eligible_mod_count,
            patched_track_count: scan_after.eligible_track_count,
            patched_ogg_bytes: scan_after.eligible_ogg_bytes,
            message: format!(
                "已将「{}」移入回收站{legacy_note}",
                BUILTIN_MUSIC_STREAM_DIR
            ),
            item: item_after,
        })
    }
}
