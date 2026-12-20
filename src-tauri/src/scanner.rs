use super::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default)]
pub struct Library {
    pub(super) launch_stamp: String,
    pub suites: Vec<ModSuite>,
    pub graph: DependencyGraphResponse,
    pub log: Option<SmapiLogReport>,
    pub categories: Vec<String>,
    pub ms: u64,
    pub time: String,
    pub versions: (Option<String>, Option<String>),
}
impl Library {
    pub fn set_log(&mut self, report: SmapiLogReport) {
        let mut counts = HashMap::<&str, (u64, u64)>::new();
        for entry in &report.errors {
            if let Some(key) = entry.matched_suite_key.as_deref() {
                counts.entry(key).or_default().0 += 1;
            }
        }
        for entry in &report.warnings {
            if let Some(key) = entry.matched_suite_key.as_deref() {
                counts.entry(key).or_default().1 += 1;
            }
        }
        for suite in &mut self.suites {
            (suite.smapi_log_error_count, suite.smapi_log_warning_count) = counts
                .get(suite.suite_key.as_str())
                .copied()
                .unwrap_or_default();
            suite.last_load_ms = report
                .load_times_top
                .iter()
                .find(|x| x.matched_suite_key.as_ref() == Some(&suite.suite_key))
                .map(|x| x.load_ms);
        }
        self.log = Some(report);
    }
}
pub fn known(uid: &str) -> Option<&'static str> {
    Some(match uid.to_ascii_lowercase().as_str() {
        "flashshifter.stardewvalleyexpandedcp"
        | "flashshifter.svecode"
        | "flashshifter.sve-ftm" => "3753",
        "lemurkat.eastscarpe.cp" | "lemurkat.eastscarpnpcs.cp" => "5787",
        "rafseazz.rsvcp" => "7286",
        "skellady.sbvcp" => "11111",
        "atelier.cauldron" => "22926",
        "pathoschild.contentpatcher" => "1915",
        "spacechase0.spacecore" => "1348",
        _ => return None,
    })
}
pub fn normalize(keys: &[String], uid: &str, fallback: Option<&str>) -> (Vec<String>, bool) {
    let mut out = vec![];
    let mut sub = false;
    for raw in keys {
        let k = raw.trim();
        let val = re!(r"(?i)^nexus\s*:\s*").replace(k, "");
        let s = if matches!(val.to_lowercase().as_str(), "-1" | "" | "null" | "none")
            || val.trim_matches('?').is_empty()
        {
            sub = true;
            continue;
        } else if val.bytes().all(|b| b.is_ascii_digit()) {
            format!("Nexus:{val}")
        } else if k.contains(':') && val == k {
            k.into()
        } else {
            continue;
        };
        if !out.contains(&s) {
            out.push(s)
        }
    }
    if !out.iter().any(|k| k.starts_with("Nexus:")) {
        if let Some(n) = known(uid).or(fallback) {
            out.push(format!("Nexus:{n}"))
        }
    }
    sub &= out.is_empty();
    (out, sub)
}
fn source<'a>(c: &'a ModComponent, kind: &str) -> Option<&'a str> {
    c.normalized_update_keys
        .iter()
        .filter_map(|k| k.split_once(':'))
        .find(|(t, _)| t.eq_ignore_ascii_case(kind))
        .map(|(_, s)| s.trim())
}
pub fn is_builtin_uid(uid: &str) -> bool {
    let u = uid.trim();
    u.eq_ignore_ascii_case("SdvModManager.NpcLook")
        || u.eq_ignore_ascii_case("SdvModManager.MusicStream")
}
pub fn standalone(c: &ModComponent) -> bool {
    if c.is_builtin {
        return false;
    }
    let s = format!("{} {}", c.name, c.unique_id);
    re!(r"(?i)汉化|translation").is_match(&c.name)
        || (!c.dependencies.is_empty() && nexus_client::chinese(&s))
}
fn cjk(s: &str) -> bool {
    re!("[一-鿿]").is_match(s)
}
fn tier(c: &ModComponent) -> String {
    let framework=re!(r"(?i)\.(ContentPatcher|SpaceCore|FarmTypeManager|FTM|AlternativeTextures|AT|FashionSense|FS|GMCM|GenericModConfigMenu|JsonAssets|MailFrameworkMod)$").is_match(&c.unique_id);
    if c.category.contains("前置") || framework {
        "framework"
    } else if re!("(?i)SVE|东斯卡普|里村|阳莓村|大型拓展").is_match(&c.category) {
        "expansion"
    } else if re!("(?i)美化|FS|Sprite|HXW|PIF").is_match(&c.category) {
        "cosmetic"
    } else {
        "normal"
    }
    .into()
}

pub fn field<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.as_object()
        .and_then(|o| o.iter().find(|(s, _)| s.eq_ignore_ascii_case(k)))
        .map(|(_, x)| x)
        .unwrap_or(&Value::Null)
}
fn string(v: &Value, k: &str) -> Option<String> {
    field(v, k)
        .as_str()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}
fn json_bool(v: &Value, default: bool) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) if s.trim().eq_ignore_ascii_case("true") => true,
        Value::String(s) if s.trim().eq_ignore_ascii_case("false") => false,
        _ => default,
    }
}
pub fn manifest(path: &Path) -> AppResult<ModComponent> {
    parse_manifest(&jsonc::read(path)?)
}
fn parse_manifest(v: &Value) -> AppResult<ModComponent> {
    let uid = string(v, "UniqueID").ok_or_else(|| AppError::invalid("缺少 UniqueID"))?;
    let keys = field(v, "UpdateKeys");
    let raw = match keys {
        Value::Array(a) => a.as_slice(),
        Value::Null => &[],
        v => std::slice::from_ref(v),
    };
    let mut dependencies = vec![];
    for (k, pack) in [("Dependencies", false), ("ContentPackFor", true)] {
        let d = field(v, k);
        for x in d
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(d))
        {
            if let Some(unique_id) = string(x, "UniqueID") {
                dependencies.push(DependencyRef {
                    unique_id,
                    minimum_version: string(x, "MinimumVersion"),
                    is_required: pack || json_bool(field(x, "IsRequired"), true),
                    is_content_pack_for: pack,
                    ..Default::default()
                })
            }
        }
    }
    let name = string(v, "Name").unwrap_or_else(|| uid.clone());
    let is_builtin = is_builtin_uid(&uid);
    Ok(ModComponent {
        unique_id: uid,
        author: string(v, "Author").unwrap_or_default(),
        installed_version: string(v, "Version").unwrap_or_else(|| "0".into()),
        minimum_api_version: string(v, "MinimumApiVersion"),
        minimum_game_version: string(v, "MinimumGameVersion"),
        cjk_in_content_or_manifest: !is_builtin
            && (cjk(&name) || cjk(&string(v, "Description").unwrap_or_default())),
        is_builtin,
        name,
        raw_update_keys: if is_builtin {
            vec![]
        } else {
            raw.iter()
                .map(|x| {
                    x.as_str()
                        .map(String::from)
                        .unwrap_or_else(|| x.to_string())
                })
                .collect()
        },
        dependencies,
        ..Default::default()
    })
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Cached {
    code: bool,
    c: ModComponent,
    description: String,
    missing: u64,
}
struct FileInfo {
    path: PathBuf,
    mtime: u128,
    size: u64,
    digest: Option<String>,
}
/// 扫描直写中文时单个 JSON 的大小上限（更大的多是地图或数据表，不读）。
const MAX_SCAN_JSON: u64 = 4 << 20;
/// JSON 值里是否有玩家看得到的中文：不看注释，跳过 `LogName` 和 `ConfigSchema`（只给配置界面和日志看）。
pub(super) fn visible_cjk(v: &Value) -> bool {
    match v {
        Value::String(s) => cjk(s),
        Value::Array(xs) => xs.iter().any(visible_cjk),
        Value::Object(m) => m.iter().any(|(k, v)| {
            !k.eq_ignore_ascii_case("LogName")
                && !k.eq_ignore_ascii_case("ConfigSchema")
                && visible_cjk(v)
        }),
        _ => false,
    }
}
/// 直写中文检查看哪些文件：i18n/ 与 config.json 之外、不超过大小上限的文件（小写相对路径）。
pub(super) fn direct_cn_candidate(lower_rel: &str, size: u64) -> bool {
    !lower_rel.starts_with("i18n/") && lower_rel != "config.json" && size <= MAX_SCAN_JSON
}
/// 文件能按 JSON 读出、并且有玩家看得到的中文。
pub(super) fn visible_cjk_file(path: &Path) -> bool {
    jsonc::read(path).is_ok_and(|v| visible_cjk(&v))
}
fn parse_one(root: &Path, dir: &Path, files: &[&FileInfo]) -> AppResult<Cached> {
    let rel = txt(dir.strip_prefix(root).map_err(|_| invalid())?).replace('\\', "/");
    let v = jsonc::read(dir.join("manifest.json"))?;
    let description = string(&v, "Description").unwrap_or_default();
    let mut c = parse_manifest(&v)?;
    c.folder_name = txt(dir.file_name().ok_or_else(invalid)?);
    c.enabled = !c.folder_name.starts_with('.');
    c.category = rel.split_once('/').map(|x| x.0).unwrap_or("未分类").into();
    c.rel_path = rel;
    let time = files
        .iter()
        .find(|f| f.path == dir.join("manifest.json"))
        .map_or(0, |f| f.mtime);
    let mut zh = HashSet::new();
    for f in files {
        let r = txt(f.path.strip_prefix(dir).map_err(|_| invalid())?).replace('\\', "/");
        let lower = r.to_ascii_lowercase();
        match lower.as_str() {
            "content.json" => {
                c.cjk_in_content_or_manifest |=
                    cjk(&String::from_utf8_lossy(&fs::read(long_path(&f.path))?))
            }
            "config.json" => c.has_config = true,
            "i18n/default.json" => {
                c.has_i18n_default = true;
                c.cn_default_json = staging::chinese_default(&f.path);
            }
            x if x.starts_with("i18n/") && staging::zh_dictionary(x) => {
                c.has_i18n_zh = true;
                c.zh_files.push(r);
                c.zh_newer_than_manifest |= f.mtime > time + 3_600_000_000_000;
                if let Ok(Value::Object(m)) = jsonc::read(&f.path) {
                    zh.extend(m.into_iter().map(|p| p.0));
                }
            }
            _ => {}
        }
        // i18n/ 与 config.json 之外的 JSON（含 content.json、manifest、assets/Data 子文件）里直写的玩家可见中文。
        // 内置组件（SdvModManager.NpcLook）不参与汉化与直改中文风险检测。
        if !c.is_builtin && !c.cjk_visible_json && direct_cn_candidate(&lower, f.size) {
            c.cjk_visible_json = visible_cjk_file(&f.path);
        }
    }
    let missing = if let Ok(Value::Object(m)) = jsonc::read(dir.join("i18n/default.json")) {
        m.keys().filter(|k| !zh.contains(*k)).count() as u64
    } else {
        0
    };
    Ok(Cached {
        code: string(&v, "EntryDll").is_some(),
        c,
        missing,
        description,
    })
}

fn rank(x: &Cached) -> (bool, bool, bool, bool, usize, String) {
    let c = &x.c;
    (
        !x.code,
        c.dependencies.iter().any(|d| d.is_content_pack_for),
        source(c, "nexus").is_none(),
        c.is_subordinate,
        c.name.len(),
        c.unique_id.clone(),
    )
}
fn group(mut mods: Vec<Cached>) -> Vec<ModSuite> {
    mods.sort_by_cached_key(rank);
    let mut parents: HashMap<&str, Vec<&ModComponent>> = HashMap::new();
    let mut groups = BTreeMap::<String, Vec<&Cached>>::new();
    let base_ids: HashSet<_> = mods
        .iter()
        .filter(|x| !standalone(&x.c))
        .filter_map(|x| source(&x.c, "nexus"))
        .collect();
    for x in &mods {
        let c = &x.c;
        let mut main = c;
        if !standalone(c) {
            if let Some((dir, _)) = c.rel_path.rsplit_once('/').filter(|(d, _)| d.contains('/')) {
                let siblings = parents.entry(dir).or_default();
                if source(c, "nexus").is_none() {
                    if let Some(m) = siblings.iter().find(|m| {
                        c.is_subordinate
                            || (!c.author.is_empty()
                                && m.author.eq_ignore_ascii_case(&c.author)
                                && c.installed_version == m.installed_version)
                            || c.unique_id.starts_with(&format!("{}.", m.unique_id))
                    }) {
                        main = m
                    }
                }
                siblings.push(main)
            }
        }
        let key = source(main, "nexus")
            .filter(|n| !standalone(c) || !base_ids.contains(n))
            .map(|n| format!("nexus:{n}"))
            .unwrap_or_else(|| format!("uid:{}", main.unique_id));
        groups.entry(key).or_default().push(x);
    }
    groups
        .into_iter()
        .map(|(suite_key, xs)| {
            let cs: Vec<_> = xs.iter().map(|x| x.c.clone()).collect();
            let c = &cs[0];
            let nexus = source(c, "nexus");
            let repo = cs.iter().find_map(|x| source(x, "github"));
            let direct: Vec<_> = cs
                .iter()
                .filter(|x| x.cjk_visible_json && !x.has_i18n_zh)
                .collect();
            let is_native = |x: &ModComponent| {
                cjk(&x.author)
                    || re!(r"^[一-鿿]+（[a-zA-Z ]+）$").is_match(&x.name)
                    || (cjk(&x.name)
                        && x.normalized_update_keys.is_empty()
                        && !re!("[a-zA-Z]").is_match(&x.name))
            };
            let native = !direct.is_empty() && direct.iter().all(|x| is_native(x));
            // 中文直接写进原文件：i18n/default.json 被换成中文且没有 zh.json，
            // 或者有 zh.json 但 content.json / manifest 里也直写了中文。更新本体都会冲掉这些中文。
            let cn_default_only = cs
                .iter()
                .any(|x| x.cn_default_json && !x.has_i18n_zh && !is_native(x));
            let mixed_direct = cs
                .iter()
                .any(|x| x.has_i18n_zh && x.cjk_visible_json && !is_native(x));
            let is_builtin = cs.iter().any(|x| x.is_builtin);
            let mode = if is_builtin {
                "native_cn"
            } else if standalone(c) {
                "standalone_translation_mod"
            } else if (!direct.is_empty() && !native) || cn_default_only {
                "direct_content_cn"
            } else if cs.iter().any(|x| x.zh_newer_than_manifest) {
                "overlay_translation"
            } else if cs.iter().any(|x| x.has_i18n_zh) {
                "builtin_i18n"
            } else if native {
                "native_cn"
            } else {
                "untranslated"
            };
            let n = cs.iter().filter(|x| x.enabled).count();
            // V1.5 F5-2：套件内不存在实际可被 SMAPI 加载的组件（enabled && !parent_disabled），
            // 但存在至少一个自身启用却被外层父目录连带停用的子组件时，标记套件级 parent_disabled
            let has_effective_enabled = cs.iter().any(|x| x.enabled && !x.parent_disabled);
            let blocked_child = cs.iter().find(|x| x.enabled && x.parent_disabled);
            let suite_parent_disabled = !has_effective_enabled && blocked_child.is_some();
            let suite_disabled_parent_name = if suite_parent_disabled {
                blocked_child.and_then(|x| x.disabled_parent_name.clone())
            } else {
                None
            };
            ModSuite {
                summary_zh: summaries::chinese(&xs[0].description)
                    .then(|| xs[0].description.trim().into()),
                suite_key,
                display_name: c.name.clone(),
                primary_unique_id: c.unique_id.clone(),
                category: c.category.clone(),
                author: c.author.clone(),
                installed_version: c.installed_version.clone(),
                enabled_count: n as u64,
                component_count: cs.len() as u64,
                enabled_state: if n == 0 {
                    "disabled"
                } else if n == cs.len() {
                    "enabled"
                } else {
                    "partial"
                }
                .into(),
                parent_disabled: suite_parent_disabled,
                disabled_parent_name: suite_disabled_parent_name,
                disk_bytes: cs.iter().map(|c| c.disk_bytes).sum(),
                priority_tier: if is_builtin {
                    "framework".into()
                } else {
                    tier(c)
                },
                localization_mode: mode.into(),
                direct_cn_risk: !is_builtin
                    && (mode == "direct_content_cn"
                        || (mode != "standalone_translation_mod" && mixed_direct)),
                nexus_mod_id: if is_builtin {
                    None
                } else {
                    nexus.map(String::from)
                },
                github_repo: if is_builtin {
                    None
                } else {
                    repo.map(String::from)
                },
                update_source: if is_builtin {
                    None
                } else {
                    nexus
                        .map(|_| "nexus".into())
                        .or_else(|| repo.map(|_| "github".into()))
                },
                base_url: if is_builtin {
                    None
                } else {
                    nexus
                        .map(nexus_client::page)
                        .or_else(|| repo.map(|r| format!("https://github.com/{r}/releases/latest")))
                },
                missing_zh_keys: if is_builtin {
                    0
                } else {
                    xs.iter().map(|x| x.missing).sum()
                },
                is_builtin,
                components: cs,
                smapi_status: "unknown".into(),
                ..Default::default()
            }
        })
        .collect()
}

// 枚举使用与完整扫描相同的目录过滤规则，启动探测不逐个打开贴图和音频。
fn launch_input(p: &Path) -> bool {
    p.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("json") || x.eq_ignore_ascii_case("dll"))
        && !p
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(save_guard::SAVE_GUARD_FILE_NAME))
}

fn launch_stamp(files: &[FileInfo]) -> String {
    use sha2::{Digest, Sha256};
    let mut inputs: Vec<_> = files.iter().filter(|f| launch_input(&f.path)).collect();
    inputs.sort_unstable_by_key(|f| &f.path);
    let mut hash = Sha256::new();
    for f in inputs {
        hash.update(f.path.as_os_str().as_encoded_bytes());
        hash.update([0]);
        hash.update(f.size.to_le_bytes());
        hash.update(f.mtime.to_le_bytes());
        if let Some(digest) = &f.digest {
            hash.update(digest.as_bytes());
        }
    }
    app_update::sha256_finalize_hex(hash)
}

impl Engine {
    pub(super) fn check_launch_inputs(&mut self) -> AppResult<()> {
        if let Some(library) = &self.library {
            match self.scan_inputs(true) {
                Ok((files, _)) if library.launch_stamp == launch_stamp(&files) => {}
                Ok(_) => self.invalidate_library(),
                Err(err) => {
                    self.invalidate_library();
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    fn scan_inputs(&self, probe: bool) -> AppResult<(Vec<FileInfo>, Vec<String>)> {
        let root = self.mods();
        if !root.is_absolute() || !long_path(root).is_dir() {
            return Err(AppError::not_found("请在设置中指定 Mods 目录"));
        }
        let mut categories = vec![];
        let mut paths = vec![];
        // Windows 上以 \\?\ 长路径作为遍历根，保留尾随点或空格的文件与目录，收集后再还原为常规 root 前缀路径
        let walk_root = long_path(root);
        for e in jwalk::WalkDir::new(&*walk_root)
            .skip_hidden(false)
            .follow_links(false)
            .process_read_dir(|_, _, _, entries| {
                entries.retain(|r| {
                    r.as_ref().map_or(true, |e| {
                        !e.file_type.is_symlink()
                            && (!e.file_type.is_dir()
                                || (!e.file_name.to_string_lossy().starts_with(".sdv-mm-")
                                    && long_path(&e.path())
                                        .symlink_metadata()
                                        .is_ok_and(|m| !link(&m))))
                            && (!e.file_type.is_dir()
                                || !matches!(
                                    e.file_name.to_string_lossy().to_ascii_lowercase().as_str(),
                                    ".git"
                                        | ".cache"
                                        | ".vscode"
                                        | ".idea"
                                        | "__macosx"
                                        | ".sdv-mm"
                                ))
                    })
                })
            })
        {
            let e = e.map_err(|e| AppError::new("IO_ERROR", e.to_string()))?;
            if e.file_type.is_file() {
                if probe && !launch_input(Path::new(&e.file_name)) {
                    continue;
                }
                let ep = e.path();
                let rel = ep.strip_prefix(&*walk_root).map_err(|_| invalid())?;
                paths.push(root.join(rel))
            } else if !probe
                && e.depth == 1
                && e.file_type.is_dir()
                && !e.file_name.to_string_lossy().starts_with('.')
                && !long_path(&e.path().join("manifest.json")).is_file()
            {
                categories.push(txt(&e.file_name))
            }
        }
        let files: Vec<_> = paths
            .into_par_iter()
            .map(|path| -> AppResult<_> {
                let m = long_path(&path).symlink_metadata()?;
                if link(&m) {
                    return Err(unsafe_path());
                }
                // 清单与小型 JSON 再核对内容，覆盖解压保留时间戳时仍可发现修改。
                let check_bytes = path
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("manifest.json"))
                    || (m.len() <= 64 * 1024
                        && path
                            .extension()
                            .is_some_and(|x| x.eq_ignore_ascii_case("json")));
                let digest = if check_bytes {
                    match app_update::sha256_file(&path) {
                        Ok(hash) => Some(hash),
                        Err(err) if probe => return Err(err),
                        Err(_) => Some(id()), // 本次不复用不可读文件的缓存
                    }
                } else {
                    None
                };
                Ok(FileInfo {
                    digest,
                    path,
                    size: m.len(),
                    mtime: m
                        .modified()?
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos(),
                })
            })
            .collect::<AppResult<_>>()?;
        Ok((files, categories))
    }

    fn local(
        &self,
        job: &str,
        stamp: &mut String,
    ) -> AppResult<(Vec<Cached>, Vec<DependencyIssue>, Vec<String>)> {
        let root = self.mods();
        let (files, categories) = self.scan_inputs(false)?;
        *stamp = launch_stamp(&files);
        let mut dirs: HashMap<&Path, (u64, Vec<&FileInfo>)> = files
            .iter()
            .filter(|f| {
                f.path
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("manifest.json"))
            })
            .filter_map(|f| f.path.parent())
            .filter(|&p| p != root)
            .map(|p| (p, (0, vec![])))
            .collect();
        for f in &files {
            for d in f.path.ancestors().skip(1).take_while(|d| *d != root) {
                if let Some((size, paths)) = dirs.get_mut(d) {
                    *size += f.size;
                    // 组件内所有 JSON 都参与指纹与解析：直写中文也可能藏在 assets/、Data/ 的子文件里。
                    if f.path
                        .extension()
                        .is_some_and(|n| n.eq_ignore_ascii_case("json"))
                    {
                        paths.push(f)
                    }
                    break;
                }
            }
        }
        let n = dirs.len();
        self.emit("scan_progress", job, 0, n, "正在解析组件和依赖", None);
        let mut q = self
            .db
            .0
            .prepare("SELECT body FROM fingerprints WHERE path=? AND mtime=? AND size=?")?;
        use rusqlite::OptionalExtension;
        let mut jobs = vec![];
        for (dir, (bytes, mut inputs)) in dirs {
            inputs.sort_by_key(|f| &f.path);
            let fingerprint = inputs
                .iter()
                .map(|f| {
                    format!(
                        "{}:{}:{}:{}",
                        txt(&f.path),
                        f.mtime,
                        f.size,
                        f.digest.as_deref().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("|");
            let fingerprint = format!("v9|{fingerprint}");
            let cached: Option<String> = q
                .query_row(
                    rusqlite::params![txt(dir), fingerprint, bytes as i64],
                    |r| r.get(0),
                )
                .optional()?;
            jobs.push((dir, inputs, bytes, fingerprint, cached))
        }
        let out: Vec<_> = jobs
            .into_par_iter()
            .map(|(dir, files, size, stamp, hit)| {
                let dirty = hit.is_none();
                let item = match hit {
                    Some(v) => serde_json::from_str::<Cached>(&v).map_err(Into::into),
                    None => parse_one(root, dir, &files),
                };
                (dir, size, stamp, dirty, item)
            })
            .collect();
        let mut mods = vec![];
        let mut issues = vec![];
        self.db.transaction(|| {
            let mut put = self
                .db
                .0
                .prepare("INSERT OR REPLACE INTO fingerprints VALUES (?,?,?,?)")?;
            for (dir, size, stamp, dirty, item) in out {
                match item {
                    Ok(mut x) => {
                        if dirty {
                            put.execute(rusqlite::params![
                                txt(dir),
                                stamp,
                                size as i64,
                                serde_json::to_string(&x)?
                            ])?;
                        }
                        x.c.disk_bytes = size;
                        mods.push(x)
                    }
                    Err(e) => issues.push(DependencyIssue {
                        issue_type: "broken_manifest".into(),
                        severity: "error".into(),
                        mod_name: txt(dir),
                        message: e.to_string(),
                        ..Default::default()
                    }),
                }
            }
            Ok(())
        })?;
        mods.sort_by(|a, b| a.c.rel_path.cmp(&b.c.rel_path));
        populate_parent_disabled(&mut mods);
        Ok((mods, issues, categories))
    }
    pub fn refresh(&mut self, p: ScanRequest, job: &str) -> AppResult<()> {
        let start = Instant::now();
        let mut launch_stamp = String::new();
        let (mut mods, issues, categories) = self.local(job, &mut launch_stamp)?;
        let versions = config::versions(&self.cfg.public.game_dir, &self.logs);
        let n = mods.len() + issues.len();
        for x in &mut mods {
            let c = &mut x.c;
            if c.is_builtin {
                c.normalized_update_keys.clear();
                c.is_subordinate = false;
                continue;
            }
            let remote = self.remote(&c.unique_id)?;
            (c.normalized_update_keys, c.is_subordinate) =
                normalize(&c.raw_update_keys, &c.unique_id, remote.nexus.as_deref())
        }
        let mut remote_time = std::time::Duration::ZERO;
        let mut metadata = HashMap::new();
        if p.check_remote || p.check_smapi || p.check_paired_translations {
            let t = Instant::now();
            // 内置组件不查远端更新
            metadata = self.check_updates(
                &p,
                job,
                mods.iter_mut()
                    .filter(|x| !x.c.is_builtin)
                    .map(|x| &mut x.c)
                    .collect(),
                &versions,
            )?;
            remote_time = t.elapsed()
        }
        let mut suites = group(mods);
        // 套件键从 uid:* 升级为 nexus:* 时自动迁移暂缓、标签与笔记旧键
        self.migrate_upgraded_suite_keys(&suites)?;
        self.decorate(&mut suites)?;
        if p.check_remote {
            self.cache_scan_changelogs(&suites, &metadata)?;
        }
        let graph = deps::build(&mut suites, issues, versions.1.as_deref());
        let mut library = Library {
            launch_stamp,
            suites,
            graph,
            categories,
            versions,
            ..Default::default()
        };
        // SQLite 仅缓存组件指纹，重建模组库时始终从最新日志派生诊断数据。
        if let Ok(log) = smapi_log::parse(&self.logs.join("SMAPI-latest.txt"), &library.suites) {
            library.set_log(log);
        }
        let ms = (start.elapsed() - remote_time).as_millis() as u64;
        library.ms = ms;
        library.time = now();
        self.local_glossary = None;
        self.npc_cache = None;
        self.npc_look_memo = None;
        self.save_guard_fp = None;
        self.library = Some(library);
        self.populate_save_content()?;
        // 为历史遗留的多目标汉化合集包补全逐目录匹配结果
        let _ = self.reanalyze_pending_collections();
        self.emit(
            "scan_progress",
            job,
            n,
            n,
            "扫描完成",
            Some(json!({"scan_ms":ms})),
        );
        Ok(())
    }
    pub fn lib(&mut self) -> AppResult<&Library> {
        if self.library.is_none() {
            self.refresh(Default::default(), &id())?
        }
        self.library.as_ref().ok_or_else(invalid)
    }
    pub fn suite(&mut self, key: &str) -> AppResult<ModSuite> {
        self.lib()?
            .suites
            .iter()
            .find(|s| s.suite_key == key)
            .cloned()
            .ok_or_else(|| AppError::not_found(key))
    }
    pub fn scan_mods(&mut self, p: ScanRequest) -> AppResult<ScanResponse> {
        let job_id = id();
        self.refresh(p, &job_id)?;
        let cleaned = self.sync_npc_looks_if_installed().unwrap_or_default();
        let _ = self.sync_save_guard_after_mutation();
        Ok(ScanResponse {
            job_id,
            scan_ms: self.lib()?.ms,
            overview: self.get_overview()?,
            npc_look_cleaned_choices: cleaned,
        })
    }
}

/// V1.5 F5-2：统一计算每个组件的 `parent_disabled` 与 `disabled_parent_name`。
/// 判定口径：除自身 `folder_name` 外，任意一层外层祖先路径段以 `.` 开头即视为随父级停用；
/// 优先关联匹配的父模组 `manifest.json` 显示名，无父组件时回退为外层停用目录名。
fn populate_parent_disabled(mods: &mut [Cached]) {
    let by_rel: HashMap<String, String> = mods
        .iter()
        .map(|m| (m.c.rel_path.replace('\\', "/"), m.c.name.clone()))
        .collect();
    for m in mods.iter_mut() {
        let rel = m.c.rel_path.replace('\\', "/");
        let segs: Vec<&str> = rel.split('/').collect();
        let ancestors = &segs[..segs.len().saturating_sub(1)];
        let dot_indices: Vec<usize> = ancestors
            .iter()
            .enumerate()
            .filter(|(_, s)| s.starts_with('.'))
            .map(|(i, _)| i)
            .collect();
        if dot_indices.is_empty() {
            m.c.parent_disabled = false;
            m.c.disabled_parent_name = None;
        } else {
            m.c.parent_disabled = true;
            let matched_mod = dot_indices.iter().rev().find_map(|&idx| {
                let prefix = segs[..=idx].join("/");
                by_rel.get(&prefix).cloned()
            });
            m.c.disabled_parent_name =
                matched_mod.or_else(|| dot_indices.last().map(|&idx| segs[idx].to_owned()));
        }
    }
}

/// 将本次批量改名对按路径深度从深到浅模拟应用到一条相对路径上，返回改名后的新相对路径
fn simulate_renamed_rel(rel: &str, ordered_pairs: &[(&str, String, String)]) -> String {
    let mut cur = rel.replace('\\', "/");
    for (_, from, to) in ordered_pairs {
        if &cur == from {
            cur.clone_from(to);
        } else if let Some(rest) = cur.strip_prefix(&format!("{from}/")) {
            cur = format!("{to}/{rest}");
        }
    }
    cur
}

/// V1.5 F5-2：当玩家单独启用某个嵌套在已停用父模组（或外层 `.` 目录）内的子模组，
/// 而外层停用的父级并未在本次操作中一并启用时，返回面向玩家的大白话提醒。
pub fn parent_disabled_enable_warning(
    suites: &[ModSuite],
    selected: &[ModComponent],
    pairs: &[RenamedPathPair],
) -> Option<String> {
    let mut ordered_pairs: Vec<(&str, String, String)> = pairs
        .iter()
        .map(|p| {
            (
                p.from.as_str(),
                p.from.replace('\\', "/"),
                p.to.replace('\\', "/"),
            )
        })
        .collect();
    ordered_pairs.sort_by_key(|(_, from, _)| std::cmp::Reverse(from.split('/').count()));

    let comp_names: HashMap<String, String> = suites
        .iter()
        .flat_map(|s| &s.components)
        .map(|c| {
            (
                simulate_renamed_rel(&c.rel_path, &ordered_pairs),
                c.name.clone(),
            )
        })
        .collect();

    let mut parent_mods = Vec::new();
    let mut parent_dirs = Vec::new();

    for c in selected {
        let after = simulate_renamed_rel(&c.rel_path, &ordered_pairs);
        let segs: Vec<&str> = after.split('/').collect();
        let ancestors = &segs[..segs.len().saturating_sub(1)];
        let dot_indices: Vec<usize> = ancestors
            .iter()
            .enumerate()
            .filter(|(_, s)| s.starts_with('.'))
            .map(|(i, _)| i)
            .collect();
        if dot_indices.is_empty() {
            continue;
        }
        if let Some(mod_name) = dot_indices.iter().rev().find_map(|&idx| {
            let prefix = segs[..=idx].join("/");
            comp_names.get(&prefix).cloned()
        }) {
            if !parent_mods.contains(&mod_name) {
                parent_mods.push(mod_name);
            }
        } else if let Some(&idx) = dot_indices.last() {
            let dir_name = segs[idx].to_owned();
            if !parent_dirs.contains(&dir_name) {
                parent_dirs.push(dir_name);
            }
        }
    }

    match (!parent_mods.is_empty(), !parent_dirs.is_empty()) {
        (true, false) => Some(format!(
            "父模组「{}」停用中，单独启用它也不会被游戏加载。",
            parent_mods.join("、")
        )),
        (false, true) => Some(format!(
            "外层目录「{}」停用中，单独启用它也不会被游戏加载。",
            parent_dirs.join("、")
        )),
        (true, true) => Some(format!(
            "父模组「{}」及外层目录「{}」停用中，单独启用它也不会被游戏加载。",
            parent_mods.join("、"),
            parent_dirs.join("、")
        )),
        (false, false) => None,
    }
}
