//! 更新流修复模块：汉化配对回写与历史迁移、重复下载拦截、多目标汉化合集包拆分、
//! 新版措辞采用、批量一键下载安装以及免费账号队列下载进度追踪。

use super::*;

/// 解析持久化来源键为 `(source_type, source_id, file_id)`
pub(super) fn parse_source_key(key: &str) -> Option<(String, String, Option<i64>)> {
    if let Some(rest) = key.strip_prefix("nexus:") {
        let mut parts = rest.split(':');
        let mod_id = parts.next()?.trim();
        let file_id = parts.next().and_then(|s| s.trim().parse::<i64>().ok());
        if !mod_id.is_empty() && mod_id.bytes().all(|b| b.is_ascii_digit()) {
            return Some(("nexus".into(), mod_id.into(), file_id));
        }
    }
    if let Some(url) = key.strip_prefix("github:") {
        if let Some(c) = re!(r"(?i)github\.com/([\w.-]+/[\w.-]+)").captures(url) {
            return Some((
                "github".into(),
                c[1].trim_end_matches(".git").to_owned(),
                None,
            ));
        }
    }
    None
}

/// 去掉 `catalog::ESTIMATE` 推定备注后缀，保留用户手写备注
fn strip_estimate_note(notes: &str) -> String {
    if notes.lines().last() == Some(catalog::ESTIMATE) {
        notes
            .trim_end_matches(catalog::ESTIMATE)
            .trim_end()
            .to_owned()
    } else {
        notes.to_owned()
    }
}

/// 提取词典相对路径所属的模组子目录根路径（如 `Top/[CP] Mod/i18n/zh.json` -> `Top/[CP] Mod`）
pub(super) fn zh_root(path: &str) -> String {
    let p = Path::new(path);
    let Some(parent) = p.parent() else {
        return String::new();
    };
    let root = parent
        .ancestors()
        .find(|a| {
            a.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("i18n"))
        })
        .and_then(Path::parent)
        .unwrap_or(parent);
    txt(root).replace('\\', "/")
}

/// 提取路径最后一段文件夹名
fn leaf_dir_name(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

/// 查找某子目标对应的全部压缩包内词典路径
pub(super) fn sub_target_zh_files(item: &StagingItem, st: &StagingSubTarget) -> Vec<String> {
    if st.kind != "overlay_zh" {
        return vec![];
    }
    let root = st.sub_id.strip_prefix("zh:").unwrap_or(&st.sub_id);
    item.zh_files_found
        .iter()
        .filter(|p| staging::owner(item, p).is_none() && zh_root(p) == root)
        .cloned()
        .collect()
}

/// 判断暂存归档是否属于多目标汉化合集包（需要逐子目录独立匹配）
pub(super) fn is_multi_target_collection(item: &StagingItem, suites: &[ModSuite]) -> bool {
    let outside: Vec<&str> = item
        .zh_files_found
        .iter()
        .filter(|p| staging::owner(item, p).is_none())
        .map(String::as_str)
        .collect();
    let mut roots: Vec<String> = outside.iter().map(|p| zh_root(p)).collect();
    roots.sort();
    roots.dedup();
    if roots.len() <= 1 {
        // 单个词典根 + 多个不同套件 manifest 才算多目标；单套件的混合包（如 Event Lookup 可选包）走常规路径
        return false;
    }
    if item.linked_suite_keys.len() > 1 {
        return true;
    }
    if !item.manifests_found.is_empty() {
        return true;
    }
    // 多个外部词典目录：若全部恰好归属同一个套件的多个组件（如 SVE 汉化），按单套件处理；否则按合集包处理
    let mut matched_suites = HashSet::new();
    for root in &roots {
        let leaf = leaf_dir_name(root);
        let hits: Vec<&ModSuite> = suites
            .iter()
            .filter(|s| {
                s.components.iter().any(|c| {
                    let clean = c.folder_name.trim_start_matches('.');
                    leaf.eq_ignore_ascii_case(clean)
                        || outside
                            .iter()
                            .any(|p| zh_root(p) == *root && staging::named(p, c))
                })
            })
            .collect();
        if hits.is_empty() {
            return true;
        }
        for s in hits {
            matched_suites.insert(s.suite_key.as_str());
        }
    }
    matched_suites.len() > 1
}

/// 汇总同一子目录下所有词典的键值对并计算与本地目标目录的差异
fn compute_zh_diff(
    dir: &Path,
    mods_root: &Path,
    zh_paths: &[String],
    target_rel_path: &str,
) -> AppResult<(u64, u64, u64, String)> {
    let mut added = 0u64;
    let mut wording_diff = 0u64;
    let mut local_extra = 0u64;
    let mut by_target_file: BTreeMap<String, serde_json::Map<String, Value>> = BTreeMap::new();
    for rel in zh_paths {
        let src = checked(dir, rel)?;
        let file_name = txt(src.file_name().ok_or_else(invalid)?).to_ascii_lowercase();
        let target_name = if file_name.eq_ignore_ascii_case("default.json")
            || src
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|s| s.eq_ignore_ascii_case("zh"))
        {
            "zh.json".to_owned()
        } else {
            leaf(&file_name)?.to_owned()
        };
        let dict = sdv_glossary::read_index_dict(&src)?;
        if let Some(obj) = dict.as_object() {
            let entry = by_target_file.entry(target_name).or_default();
            for (k, v) in obj {
                entry.insert(k.clone(), v.clone());
            }
        }
    }
    for (target_name, new_map) in by_target_file {
        let local_path =
            checked_existing(mods_root, &format!("{target_rel_path}/i18n/{target_name}"))?;
        let old_map = if long_path(&local_path).is_file() {
            sdv_glossary::read_index_dict(&local_path)
                .ok()
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default()
        } else {
            serde_json::Map::new()
        };
        for (k, new_v) in &new_map {
            match old_map.get(k) {
                None => added += 1,
                Some(old_v) if old_v.is_null() || old_v.as_str() == Some("") => {
                    if !new_v.is_null() && new_v.as_str() != Some("") {
                        added += 1;
                    }
                }
                Some(old_v) if old_v != new_v => wording_diff += 1,
                _ => {}
            }
        }
        for k in old_map.keys() {
            if !new_map.contains_key(k) {
                local_extra += 1;
            }
        }
    }
    let summary =
        format!("新增 {added} 条 · 措辞不同 {wording_diff} 条 · 本地多余 {local_extra} 条");
    Ok((added, wording_diff, local_extra, summary))
}

/// 检查某套件是否绑定了不同于本合集包来源的独立汉化配对
fn find_other_pairing<'a>(
    suite: &'a ModSuite,
    pack_source: Option<&(String, String, Option<i64>)>,
) -> Option<&'a TranslationPairing> {
    let is_same = |p: &TranslationPairing| {
        pack_source.is_some_and(|(st, sid, _)| p.source_type == *st && p.source_id == *sid)
    };
    if suite.translation_pairings.iter().any(is_same) {
        return None;
    }
    suite.translation_pairings.iter().find(|p| !is_same(p))
}

/// 比较两个目录内所有文件是否完全一致（用于判断独立汉化子包是否无需写入）
fn dir_files_identical(src: &Path, dst: &Path) -> bool {
    let Ok(src_files) = staging::files(src) else {
        return false;
    };
    for sf in src_files {
        let Ok(rel) = sf.strip_prefix(src) else {
            return false;
        };
        let df = dst.join(rel);
        if !long_path(&df).is_file() {
            return false;
        }
        if fs::read(long_path(&sf)).ok() != fs::read(long_path(&df)).ok() {
            return false;
        }
    }
    true
}

/// 判断目录中某个独立汉化子模组是否与本地已有的独立专配汉化冲突
fn standalone_other_pairing_reason(
    manifest_comp: &ModComponent,
    local_match: Option<(&ModSuite, &ModComponent)>,
    suites: &[ModSuite],
    pack_source: Option<&(String, String, Option<i64>)>,
) -> Option<String> {
    let pack_mod_id = pack_source
        .filter(|(st, _, _)| st == "nexus")
        .map(|(_, sid, _)| sid.as_str());
    // 1. 本地已有同 UniqueID 的独立汉化组件
    if let Some((s_zh, v_zh)) = local_match {
        // 1a. 本地独立汉化本身来自另一个 Nexus Mod ID
        if let (Some(local_nid), Some(pid)) = (s_zh.nexus_mod_id.as_deref(), pack_mod_id) {
            if local_nid != pid {
                return Some(format!(
                    "本地已有独立汉化（{}，来自 N 网 #{}），默认跳过防覆盖",
                    s_zh.display_name, local_nid
                ));
            }
        }
        // 1b. 本地套件自身带有其他来源的配对
        if let Some(other) = find_other_pairing(s_zh, pack_source) {
            return Some(format!(
                "本地已绑定独立汉化（{}），默认跳过防覆盖",
                other.translation_name
            ));
        }
        // 1c. 任意本体套件通过 translation_unique_id 或同目录归属绑定了另一个独立汉化
        let local_parent = Path::new(&v_zh.rel_path)
            .parent()
            .map(txt)
            .unwrap_or_default()
            .replace('\\', "/");
        for s_base in suites {
            if s_base.suite_key == s_zh.suite_key {
                continue;
            }
            let Some(other) = find_other_pairing(s_base, pack_source) else {
                continue;
            };
            let by_uid = other
                .translation_unique_id
                .as_deref()
                .is_some_and(|u| u.eq_ignore_ascii_case(&manifest_comp.unique_id));
            let by_sibling_dir = !local_parent.is_empty()
                && local_parent.contains('/')
                && s_base.components.iter().any(|bc| {
                    Path::new(&bc.rel_path)
                        .parent()
                        .map(|p| txt(p).replace('\\', "/"))
                        .is_some_and(|bp| bp.eq_ignore_ascii_case(&local_parent))
                });
            if by_uid || by_sibling_dir {
                return Some(format!(
                    "对应本体「{}」已绑定独立汉化（{}），默认跳过防覆盖",
                    s_base.display_name, other.translation_name
                ));
            }
        }
        // 1d. 同 UniqueID 但本地与压缩包译者 Author 不同，避免不同译者风格互相覆盖倒退
        if !v_zh.author.trim().is_empty()
            && !manifest_comp.author.trim().is_empty()
            && !v_zh
                .author
                .trim()
                .eq_ignore_ascii_case(manifest_comp.author.trim())
        {
            return Some(format!(
                "本地已有 {} 版独立汉化（与本包译者 {} 不同），默认跳过防覆盖",
                v_zh.author, manifest_comp.author
            ));
        }
    }
    // 2. 检查独立汉化依赖的本体套件是否已经绑定了其他来源的汉化
    for dep in manifest_comp
        .dependencies
        .iter()
        .filter(|d| !d.is_content_pack_for)
    {
        if let Some(s_base) = suites.iter().find(|s| {
            s.components
                .iter()
                .any(|c| c.unique_id.eq_ignore_ascii_case(&dep.unique_id))
        }) {
            if let Some(other) = find_other_pairing(s_base, pack_source) {
                return Some(format!(
                    "对应本体「{}」已绑定独立汉化（{}），默认跳过防覆盖",
                    s_base.display_name, other.translation_name
                ));
            }
        }
    }
    None
}

/// 在全库中为单个外部词典目录匹配唯一本地组件（先按叶目录名，再按路径段，多候选按 default.json 键重合度裁决）
fn match_zh_root<'a>(
    root_rel: &str,
    zh_paths: &[String],
    dir: &Path,
    mods_root: &Path,
    suites: &'a [ModSuite],
) -> AppResult<Vec<(&'a ModSuite, &'a ModComponent)>> {
    let leaf = leaf_dir_name(root_rel);
    let mut choices: Vec<(&ModSuite, &ModComponent)> = suites
        .iter()
        .flat_map(|s| s.components.iter().map(move |c| (s, c)))
        .filter(|(_, c)| {
            !leaf.is_empty() && leaf.eq_ignore_ascii_case(c.folder_name.trim_start_matches('.'))
        })
        .collect();
    if choices.is_empty() {
        choices = suites
            .iter()
            .flat_map(|s| s.components.iter().map(move |c| (s, c)))
            .filter(|(_, c)| zh_paths.iter().any(|p| staging::named(p, c)))
            .collect();
    }
    if choices.len() > 1 {
        // 多个同名组件时用容错词典读取比对 i18n/default.json 键重合度
        let mut keys = HashSet::new();
        for p in zh_paths {
            if let Ok(Value::Object(map)) = sdv_glossary::read_index_dict(&checked(dir, p)?) {
                keys.extend(map.into_iter().map(|(k, _)| k));
            }
        }
        let mut best = 0usize;
        let mut winners = vec![];
        for &pair in &choices {
            let english =
                checked_existing(mods_root, &format!("{}/i18n/default.json", pair.1.rel_path))?;
            if !long_path(&english).is_file() {
                continue;
            }
            let Ok(v) = sdv_glossary::read_index_dict(&english) else {
                continue;
            };
            let n = keys.iter().filter(|k| v.get(*k).is_some()).count();
            if n > best {
                best = n;
                winners.clear();
            }
            if n == best && n > 0 {
                winners.push(pair);
            }
        }
        if !winners.is_empty() {
            choices = winners;
        }
    }
    Ok(choices)
}

/// 为多目标汉化合集包构建完整的 `sub_targets` 列表并刷新暂存项摘要
pub(super) fn populate_collection_sub_targets(
    item: &mut StagingItem,
    dir: &Path,
    mods_root: &Path,
    suites: &[ModSuite],
) -> AppResult<()> {
    let pack_source = item.source_key.as_deref().and_then(parse_source_key);
    let mut sub_targets = vec![];

    // 1. 处理压缩包内的独立汉化子模组（含 manifest.json）
    for manifest_rel in &item.manifests_found {
        let m_path = checked(dir, manifest_rel)?;
        let c = scanner::manifest(&m_path)?;
        let parent_rel = Path::new(manifest_rel)
            .parent()
            .map(|p| txt(p).replace('\\', "/"))
            .unwrap_or_default();
        let label = if parent_rel.is_empty() {
            c.name.clone()
        } else {
            leaf_dir_name(&parent_rel).to_owned()
        };
        let missing = staging::missing_dll(&m_path)?;
        let local_match = suites
            .iter()
            .find_map(|s| {
                s.components
                    .iter()
                    .find(|v| v.unique_id.eq_ignore_ascii_case(&c.unique_id))
                    .map(|v| (s, v))
            })
            .or_else(|| {
                missing
                    .then(|| staging::renamed_target(suites, &m_path, &c))
                    .flatten()
            });
        let sub_id = format!("manifest:{manifest_rel}");
        if let Some(reason) =
            standalone_other_pairing_reason(&c, local_match, suites, pack_source.as_ref())
        {
            sub_targets.push(StagingSubTarget {
                sub_id,
                source_rel: manifest_rel.clone(),
                label,
                kind: "standalone_mod".into(),
                matched_suite_key: local_match.map(|(s, _)| s.suite_key.clone()),
                matched_suite_name: local_match.map(|(s, _)| s.display_name.clone()),
                target_rel_path: local_match.map(|(_, v)| v.rel_path.clone()),
                match_status: "skipped_other_pairing".into(),
                selected: false,
                diff_summary: Some(format!("独立汉化包 v{}", c.installed_version)),
                note: Some(reason),
                ..Default::default()
            });
            continue;
        }
        if let Some((s, v)) = local_match {
            let local_dir = checked_existing(mods_root, &v.rel_path)?;
            let src_dir = m_path.parent().ok_or_else(invalid)?;
            if !dir_files_identical(src_dir, &local_dir)
                && deps::newer(&v.installed_version, &c.installed_version)
            {
                // 本地这份独立汉化比合集里的新：默认不勾，也不让自动安装把它降级。
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel: manifest_rel.clone(),
                    label,
                    kind: "standalone_mod".into(),
                    matched_suite_key: Some(s.suite_key.clone()),
                    matched_suite_name: Some(s.display_name.clone()),
                    target_rel_path: Some(v.rel_path.clone()),
                    match_status: "skipped_older".into(),
                    selected: false,
                    diff_summary: Some(format!(
                        "独立汉化包 {} → {}",
                        v.installed_version, c.installed_version
                    )),
                    note: Some(format!(
                        "你本地的版本更新（v{}），合集里的是旧版（v{}）",
                        v.installed_version, c.installed_version
                    )),
                    ..Default::default()
                });
            } else if dir_files_identical(src_dir, &local_dir) {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel: manifest_rel.clone(),
                    label,
                    kind: "standalone_mod".into(),
                    matched_suite_key: Some(s.suite_key.clone()),
                    matched_suite_name: Some(s.display_name.clone()),
                    target_rel_path: Some(v.rel_path.clone()),
                    match_status: "skipped_identical".into(),
                    selected: false,
                    diff_summary: Some("与本地独立汉化内容完全一致".into()),
                    note: Some("与本地一致，无需写入".into()),
                    ..Default::default()
                });
            } else {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel: manifest_rel.clone(),
                    label,
                    kind: "standalone_mod".into(),
                    matched_suite_key: Some(s.suite_key.clone()),
                    matched_suite_name: Some(s.display_name.clone()),
                    target_rel_path: Some(v.rel_path.clone()),
                    match_status: "matched".into(),
                    selected: true,
                    diff_summary: Some(format!(
                        "独立汉化包 {} → {}",
                        v.installed_version, c.installed_version
                    )),
                    note: None,
                    ..Default::default()
                });
            }
        } else {
            // 本地未安装该独立汉化：若其非框架依赖的本体也未安装，则按本地未安装跳过
            let base_deps: Vec<&DependencyRef> = c
                .dependencies
                .iter()
                .filter(|d| !d.is_content_pack_for && d.is_required)
                .collect();
            let base_missing = !base_deps.is_empty()
                && base_deps.iter().all(|d| {
                    !suites.iter().any(|s| {
                        s.components
                            .iter()
                            .any(|x| x.unique_id.eq_ignore_ascii_case(&d.unique_id))
                    })
                });
            // 只有声明了本体依赖、且这些本体都装了，才默认勾选；否则交给玩家决定。
            let base_ready = !base_deps.is_empty()
                && base_deps.iter().all(|d| {
                    suites.iter().any(|s| {
                        s.components
                            .iter()
                            .any(|x| x.unique_id.eq_ignore_ascii_case(&d.unique_id))
                    })
                });
            if base_missing {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel: manifest_rel.clone(),
                    label,
                    kind: "standalone_mod".into(),
                    match_status: "skipped_not_installed".into(),
                    selected: false,
                    note: Some("对应本体模组未安装，自动跳过".into()),
                    ..Default::default()
                });
            } else if base_ready {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel: manifest_rel.clone(),
                    label,
                    kind: "standalone_mod".into(),
                    match_status: "matched".into(),
                    selected: true,
                    diff_summary: Some(format!("新增独立汉化子模组 v{}", c.installed_version)),
                    note: None,
                    ..Default::default()
                });
            } else {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel: manifest_rel.clone(),
                    label,
                    kind: "standalone_mod".into(),
                    match_status: "new_standalone".into(),
                    selected: false,
                    diff_summary: Some(format!("新增独立汉化子模组 v{}", c.installed_version)),
                    note: Some(
                        "你本地没有这个汉化，也没法确认它对应的模组装没装，要装请自己勾选".into(),
                    ),
                    ..Default::default()
                });
            }
        }
    }

    // 2. 处理每个外部 i18n/zh*.json 目录
    let mut zh_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in &item.zh_files_found {
        if staging::owner(item, path).is_some() {
            continue;
        }
        zh_groups
            .entry(zh_root(path))
            .or_default()
            .push(path.clone());
    }
    for (root_rel, zh_paths) in zh_groups {
        let source_rel = zh_paths[0].clone();
        let label = if root_rel.is_empty() {
            source_rel.clone()
        } else {
            leaf_dir_name(&root_rel).to_owned()
        };
        let sub_id = format!("zh:{root_rel}");
        let choices = match_zh_root(&root_rel, &zh_paths, dir, mods_root, suites)?;
        if choices.is_empty() {
            sub_targets.push(StagingSubTarget {
                sub_id,
                source_rel,
                label,
                kind: "overlay_zh".into(),
                match_status: "skipped_not_installed".into(),
                selected: false,
                note: Some("本地未安装该模组，自动跳过".into()),
                ..Default::default()
            });
        } else if choices.len() > 1 {
            sub_targets.push(StagingSubTarget {
                sub_id,
                source_rel,
                label,
                kind: "overlay_zh".into(),
                match_status: "ambiguous".into(),
                selected: false,
                note: Some(format!(
                    "匹配到 {} 个同名本地组件，请手动确认目标",
                    choices.len()
                )),
                ..Default::default()
            });
        } else {
            let (s, c) = choices[0];
            let (added, wording_diff, local_extra, diff_summary) =
                compute_zh_diff(dir, mods_root, &zh_paths, &c.rel_path)?;
            if let Some(other) = find_other_pairing(s, pack_source.as_ref()) {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel,
                    label,
                    kind: "overlay_zh".into(),
                    matched_suite_key: Some(s.suite_key.clone()),
                    matched_suite_name: Some(s.display_name.clone()),
                    target_rel_path: Some(c.rel_path.clone()),
                    match_status: "skipped_other_pairing".into(),
                    selected: false,
                    diff_summary: Some(diff_summary),
                    added_keys: added,
                    wording_diff_keys: wording_diff,
                    local_extra_keys: local_extra,
                    note: Some(format!(
                        "已有独立汉化配对（{}），默认跳过防覆盖",
                        other.translation_name
                    )),
                });
            } else if added == 0 && wording_diff == 0 {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel,
                    label,
                    kind: "overlay_zh".into(),
                    matched_suite_key: Some(s.suite_key.clone()),
                    matched_suite_name: Some(s.display_name.clone()),
                    target_rel_path: Some(c.rel_path.clone()),
                    match_status: "skipped_identical".into(),
                    selected: false,
                    diff_summary: Some(diff_summary),
                    added_keys: 0,
                    wording_diff_keys: 0,
                    local_extra_keys: local_extra,
                    note: Some("与本地中文完全一致，无需写入".into()),
                });
            } else {
                sub_targets.push(StagingSubTarget {
                    sub_id,
                    source_rel,
                    label,
                    kind: "overlay_zh".into(),
                    matched_suite_key: Some(s.suite_key.clone()),
                    matched_suite_name: Some(s.display_name.clone()),
                    target_rel_path: Some(c.rel_path.clone()),
                    match_status: "matched".into(),
                    selected: true,
                    diff_summary: Some(diff_summary),
                    added_keys: added,
                    wording_diff_keys: wording_diff,
                    local_extra_keys: local_extra,
                    note: None,
                });
            }
        }
    }

    sub_targets.sort_by(|a, b| {
        a.label
            .to_ascii_lowercase()
            .cmp(&b.label.to_ascii_lowercase())
            .then_with(|| a.sub_id.cmp(&b.sub_id))
    });
    item.sub_targets = sub_targets;
    item.role = "mixed_bundle".into();
    item.matched_suite_key = None;
    item.matched_suite_name = None;
    refresh_collection_summary(item, suites);
    Ok(())
}

/// 根据当前 `sub_targets` 刷新合集暂存项的 `status`、`target_dirs`、`direct_cn_warning` 与说明
pub(super) fn refresh_collection_summary(item: &mut StagingItem, suites: &[ModSuite]) {
    item.order_index = 2;
    item.target_dirs = item
        .sub_targets
        .iter()
        .filter(|st| st.selected)
        .filter_map(|st| st.target_rel_path.clone())
        .collect();
    item.direct_cn_warning = item.sub_targets.iter().filter(|st| st.selected).any(|st| {
        st.matched_suite_key
            .as_deref()
            .and_then(|k| suites.iter().find(|s| s.suite_key == k))
            .is_some_and(|s| s.direct_cn_risk)
    });
    let ambiguous = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "ambiguous")
        .count();
    let matched = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "matched")
        .count();
    let identical = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "skipped_identical")
        .count();
    let other_pairing = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "skipped_other_pairing")
        .count();
    let not_installed = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "skipped_not_installed")
        .count();
    if ambiguous > 0 {
        item.status = "needs_review".into();
        item.conflict_note = Some(format!(
            "合集包中有 {ambiguous} 个子目录无法唯一匹配，请先手动确认"
        ));
    } else {
        item.status = "ready".into();
        let mut note = format!(
            "合集包共 {} 项：可更新 {} · 与本地一致 {} · 已有独立汉化 {} · 未安装 {}",
            item.sub_targets.len(),
            matched,
            identical,
            other_pairing,
            not_installed
        );
        let count = |status: &str| {
            item.sub_targets
                .iter()
                .filter(|st| st.match_status == status)
                .count()
        };
        let (older, fresh) = (count("skipped_older"), count("new_standalone"));
        if older > 0 {
            note.push_str(&format!(" · 本地版本更新 {older}"));
        }
        if fresh > 0 {
            note.push_str(&format!(" · 新增待你决定 {fresh}"));
        }
        item.conflict_note = Some(note);
    }
}

/// 应用用户在前端提交的子目标勾选与手动指定覆盖
pub(super) fn apply_sub_target_updates(
    item: &mut StagingItem,
    dir: &Path,
    mods_root: &Path,
    suites: &[ModSuite],
    overrides: Option<&HashMap<String, String>>,
    selections: Option<&HashMap<String, bool>>,
) -> AppResult<()> {
    if let Some(map) = overrides {
        for (sub_id, target_key) in map {
            let Some(idx) = item.sub_targets.iter().position(|x| &x.sub_id == sub_id) else {
                continue;
            };
            // 支持按组件 rel_path 或单组件套件 suite_key 指定目标
            let hit = suites
                .iter()
                .find_map(|s| {
                    s.components
                        .iter()
                        .find(|c| c.rel_path == *target_key)
                        .map(|c| (s, c))
                })
                .or_else(|| {
                    suites
                        .iter()
                        .find(|s| s.suite_key == *target_key && s.components.len() == 1)
                        .map(|s| (s, &s.components[0]))
                });
            let Some((s, c)) = hit else {
                return Err(AppError::not_found(target_key));
            };
            let zh_files = if item.sub_targets[idx].kind == "overlay_zh" {
                sub_target_zh_files(item, &item.sub_targets[idx])
            } else {
                vec![]
            };
            let st = &mut item.sub_targets[idx];
            st.matched_suite_key = Some(s.suite_key.clone());
            st.matched_suite_name = Some(s.display_name.clone());
            st.target_rel_path = Some(c.rel_path.clone());
            if st.kind == "overlay_zh" {
                let paths = if zh_files.is_empty() {
                    vec![st.source_rel.clone()]
                } else {
                    zh_files
                };
                let (added, wording_diff, local_extra, diff_summary) =
                    compute_zh_diff(dir, mods_root, &paths, &c.rel_path)?;
                st.added_keys = added;
                st.wording_diff_keys = wording_diff;
                st.local_extra_keys = local_extra;
                st.diff_summary = Some(diff_summary);
            }
            st.match_status = "matched".into();
            st.selected = true;
            st.note = None;
        }
    }
    if let Some(map) = selections {
        for (sub_id, &sel) in map {
            if let Some(st) = item.sub_targets.iter_mut().find(|x| &x.sub_id == sub_id) {
                if sel
                    && matches!(
                        st.match_status.as_str(),
                        "skipped_not_installed" | "ambiguous" | "skipped_by_user"
                    )
                {
                    return Err(AppError::invalid("未安装或未确定目标的子项不能勾选安装"));
                }
                // 拿不准装到哪的子项，玩家明确选择「不装」后不再挡住其余子项的安装。
                if !sel && st.match_status == "ambiguous" {
                    st.match_status = "skipped_by_user".into();
                    st.note = Some("你选择了不装这一项".into());
                }
                st.selected = sel;
            }
        }
    }
    Ok(())
}

/// 聚合更新队列单行的下载进度状态（本体 + 需要更新的配套汉化）
pub(super) fn aggregate_row_download_status(
    has_base_update: bool,
    base_status: &str,
    links: &[QueueTranslationLink],
) -> String {
    let mut parts: Vec<&str> = vec![];
    if has_base_update {
        parts.push(base_status);
    }
    for link in links {
        if link.has_update {
            parts.push(link.download_status.as_str());
        }
    }
    if parts.is_empty() {
        return "idle".into();
    }
    if parts.contains(&"downloading") {
        "downloading".into()
    } else if parts.contains(&"waiting_browser") {
        "waiting_browser".into()
    } else if parts.iter().all(|s| *s == "installed") {
        "installed".into()
    } else if parts.contains(&"ready") {
        "ready".into()
    } else {
        "idle".into()
    }
}

/// 一键更新自动安装的结果（逐项退回时可能有多个事务）
#[derive(Default)]
pub(super) struct AutoInstallOutcome {
    pub installed_count: u64,
    pub job_ids: Vec<String>,
    pub report: Option<InstallJobReport>,
    pub failures: Vec<(StagingItem, AppError)>,
}

/// 判断一个已暂存项是否能自动安装（返回 `None` 表示确定且安全，返回 `Some((reason_code, reason))` 表示留在待确认）
pub(super) fn auto_install_block_reason(item: &StagingItem) -> Option<(&'static str, String)> {
    if item.status == "installed" {
        return None;
    }
    if item.direct_cn_warning {
        return Some((
            "direct_cn_warning",
            "这个模组的中文是直接写进原文件的，自动更新可能把中文冲掉，已留给你确认".into(),
        ));
    }
    if item.status != "ready" {
        return Some((
            "needs_review",
            item.conflict_note
                .clone()
                .unwrap_or_else(|| "无法自动确定安装目标，已留待确认".into()),
        ));
    }
    if item
        .sub_targets
        .iter()
        .any(|st| st.match_status == "ambiguous")
    {
        return Some((
            "needs_review",
            "合集包中有子目录无法唯一匹配，已留待确认".into(),
        ));
    }
    let older = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "skipped_older")
        .count();
    if older > 0 {
        return Some((
            "sub_target_conflict",
            format!("合集包中有 {older} 个独立汉化比你本地的旧（已默认取消勾选），请确认安装勾选项或直接标为最新"),
        ));
    }
    let fresh = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "new_standalone")
        .count();
    if fresh > 0 {
        return Some((
            "sub_target_conflict",
            format!(
                "合集包中有 {fresh} 个你本地没有的独立汉化（已默认取消勾选），要不要装请你决定"
            ),
        ));
    }
    let other_count = item
        .sub_targets
        .iter()
        .filter(|st| st.match_status == "skipped_other_pairing")
        .count();
    if other_count > 0 {
        return Some((
            "sub_target_conflict",
            format!(
                "合集包中有 {other_count} 个模组已装其他独立汉化（已默认取消勾选），请确认安装勾选项或直接标为最新"
            ),
        ));
    }
    None
}

impl Engine {
    /// 获取暂存项对应的来源键（优先读字段，兼容历史数据反查 `staging_sources`）
    pub(super) fn source_key_for_stage(&self, item: &StagingItem) -> AppResult<Option<String>> {
        if let Some(k) = item.source_key.as_deref().filter(|s| !s.is_empty()) {
            return Ok(Some(k.to_owned()));
        }
        use rusqlite::OptionalExtension;
        let body = serde_json::to_string(&item.stage_id)?;
        let key: Option<String> = self
            .db
            .0
            .query_row(
                "SELECT id FROM staging_sources WHERE body=? LIMIT 1",
                [body],
                |r| r.get(0),
            )
            .optional()?;
        Ok(key)
    }

    /// 一次性历史数据迁移：根据已安装的 `staging_items` / `staging_sources` 给配对补写 `installed_file_id` 与版本。
    /// v2：只有装的正是 `latest_file_id` 时才写最新版本，其余用暂存时读到的版本；并修正 v1 误标为最新的行。
    pub(super) fn migrate_installed_pairings_once(&self) -> AppResult<()> {
        let v1_ran = self
            .db
            .get::<bool>("meta", "migration_pairing_installed_v1")?
            .unwrap_or(false);
        if self
            .db
            .get::<bool>("meta", "migration_pairing_installed_v2")?
            .unwrap_or(false)
        {
            return Ok(());
        }
        let mut stmt = self.db.0.prepare("SELECT id, body FROM staging_sources")?;
        let source_rows: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        drop(stmt);

        let all_items: HashMap<String, StagingItem> = self
            .db
            .all::<StagingItem>("staging_items")?
            .into_iter()
            .map(|i| (i.stage_id.clone(), i))
            .collect();

        // 收集每个 (source_type, source_id) 对应的全部已安装记录
        type InstalledSrcEntry = (Option<i64>, StagingItem);
        let mut installed_by_src: HashMap<(String, String), Vec<InstalledSrcEntry>> =
            HashMap::new();
        for (src_key, raw_stage_id) in source_rows {
            let Ok(stage_id) = serde_json::from_str::<String>(&raw_stage_id) else {
                continue;
            };
            let Some(item) = all_items.get(&stage_id) else {
                continue;
            };
            if item.status != "installed" {
                continue;
            }
            if let Some((st, sid, fid)) = parse_source_key(&src_key) {
                installed_by_src
                    .entry((st, sid))
                    .or_default()
                    .push((fid, item.clone()));
            }
        }
        for item in all_items.values().filter(|i| i.status == "installed") {
            if let Some((st, sid, fid)) = item.source_key.as_deref().and_then(parse_source_key) {
                let list = installed_by_src.entry((st, sid)).or_default();
                if !list.iter().any(|(_, x)| x.stage_id == item.stage_id) {
                    list.push((fid, item.clone()));
                }
            }
        }

        let pairings = self.list_pairings()?;
        let mut counts_by_src: HashMap<(&str, &str), usize> = HashMap::new();
        for p in &pairings {
            *counts_by_src
                .entry((p.source_type.as_str(), p.source_id.as_str()))
                .or_default() += 1;
        }

        self.db.transaction(|| {
            for mut t in pairings.clone() {
                let Some(records) =
                    installed_by_src.get(&(t.source_type.clone(), t.source_id.clone()))
                else {
                    continue;
                };
                let src_pairing_count = counts_by_src
                    .get(&(t.source_type.as_str(), t.source_id.as_str()))
                    .copied()
                    .unwrap_or(0);
                let applicable: Vec<&(Option<i64>, StagingItem)> = records
                    .iter()
                    .filter(|(_, item)| {
                        item.matched_suite_key.as_deref() == Some(t.suite_key.as_str())
                            || item.linked_suite_keys.contains(&t.suite_key)
                            || src_pairing_count == 1
                            || t.translation_kind == "standalone_mod"
                    })
                    .collect();
                // 优先命中与 latest_file_id 相同的已安装记录，其次取 file_id 最大的一条
                let best = applicable
                    .iter()
                    .copied()
                    .find(|(fid, _)| fid.is_some() && *fid == t.latest_file_id)
                    .or_else(|| applicable.into_iter().max_by_key(|(fid, _)| *fid));
                let Some((fid, item)) = best else {
                    continue;
                };
                let is_latest_file = fid.is_some() && t.latest_file_id == *fid;
                let old = t.clone();
                if t.installed_file_id.is_none() {
                    t.installed_file_id = *fid;
                    let version = if is_latest_file {
                        t.latest_version
                            .clone()
                            .or_else(|| item.detected_version.clone())
                    } else {
                        item.detected_version.clone()
                    };
                    if let Some(v) = version {
                        t.installed_version = Some(v);
                    }
                } else if v1_ran
                    && !is_latest_file
                    && t.installed_file_id == *fid
                    && t.installed_version.is_some()
                    && t.installed_version == t.latest_version
                {
                    // v1 曾把“不是最新文件”的旧安装直接写成最新版本：暂存记录里的版本更旧就退回去。
                    if let (Some(detected), Some(latest)) = (
                        item.detected_version.as_deref(),
                        t.latest_version.as_deref(),
                    ) {
                        if deps::newer(latest, detected) {
                            t.installed_version = Some(detected.to_owned());
                        }
                    }
                }
                if json!(t) == json!(old) {
                    continue;
                }
                t.notes = strip_estimate_note(&t.notes);
                self.db.put("translation_pairings", &t.id.to_string(), &t)?;
            }
            self.db
                .put("meta", "migration_pairing_installed_v2", &true)?;
            Ok(())
        })
    }

    /// 清理意外中断遗留的 `downloading` 状态
    pub(super) fn reset_stale_downloading_states(&self) -> AppResult<()> {
        self.db.0.execute(
            "DELETE FROM queue_download_states WHERE body=?",
            [serde_json::to_string("downloading")?],
        )?;
        Ok(())
    }

    /// 套件键从 `uid:*` 升级为 `nexus:*` 时，迁移 `deferred_suites` / `suite_tags` / `suite_notes` 中的旧键。
    /// M7：只迁移主组件的旧键。非主组件的 `uid:` 旧键多半是它以前单独成套时留下的（比如独立汉化
    /// 后来并进了 nexus 套件），并进来会让整套被暂缓、带上不相干的标签备注，所以原样留着不动。
    pub(super) fn migrate_upgraded_suite_keys(&self, suites: &[ModSuite]) -> AppResult<()> {
        let mut tasks = vec![];
        for s in suites {
            if !s.suite_key.starts_with("nexus:") {
                continue;
            }
            for c in s
                .components
                .iter()
                .filter(|c| c.unique_id == s.primary_unique_id)
            {
                let old_key = format!("uid:{}", c.unique_id);
                let has_defer: Option<bool> = self.db.get("deferred_suites", &old_key)?;
                let has_tags: Option<Vec<String>> = self.db.get("suite_tags", &old_key)?;
                let has_note: Option<String> = self.db.get("suite_notes", &old_key)?;
                if has_defer.is_some() || has_tags.is_some() || has_note.is_some() {
                    tasks.push((s.suite_key.clone(), old_key, has_defer, has_tags, has_note));
                }
            }
        }
        if tasks.is_empty() {
            return Ok(());
        }
        self.db.transaction(|| {
            for (new_key, old_key, defer, tags, note) in tasks {
                if let Some(old_defer) = defer {
                    if self.db.get::<bool>("deferred_suites", &new_key)?.is_none() {
                        self.db.put("deferred_suites", &new_key, &old_defer)?;
                    }
                    let _ = self.db.del("deferred_suites", &old_key);
                }
                if let Some(old_tags) = tags {
                    let mut merged: Vec<String> =
                        self.db.get("suite_tags", &new_key)?.unwrap_or_default();
                    merged.extend(old_tags);
                    merged.sort();
                    merged.dedup();
                    self.db.put("suite_tags", &new_key, &merged)?;
                    let _ = self.db.del("suite_tags", &old_key);
                }
                if let Some(old_note) = note {
                    let cur: Option<String> = self.db.get("suite_notes", &new_key)?;
                    if cur.as_deref().is_none_or(|x| x.trim().is_empty()) {
                        self.db.put("suite_notes", &new_key, &old_note)?;
                    }
                    let _ = self.db.del("suite_notes", &old_key);
                }
            }
            Ok(())
        })
    }

    /// 对暂存区中历史遗留的多目标合集包自动补全 `source_key` 与 `sub_targets`
    pub(super) fn reanalyze_pending_collections(&mut self) -> AppResult<()> {
        let Some(suites) = self.library.as_ref().map(|l| l.suites.clone()) else {
            return Ok(());
        };
        let mods_root = self.mods().to_owned();
        let pairings = self.list_pairings()?;
        let items = self.db.all::<StagingItem>("staging_items")?;
        for mut item in items {
            if item.status == "installed" || !item.sub_targets.is_empty() {
                continue;
            }
            let Ok(dir) = self.stage_dir(&item.stage_id) else {
                continue;
            };
            if !dir.is_dir() {
                continue;
            }
            let mut changed = false;
            if item.source_key.is_none() {
                if let Some(k) = self.source_key_for_stage(&item)? {
                    item.source_key = Some(k);
                    changed = true;
                }
            }
            if let Some((st, sid, _)) = item.source_key.as_deref().and_then(parse_source_key) {
                for p in &pairings {
                    if p.source_type == st
                        && p.source_id == sid
                        && !item.linked_suite_keys.contains(&p.suite_key)
                    {
                        item.linked_suite_keys.push(p.suite_key.clone());
                        changed = true;
                    }
                }
            }
            if is_multi_target_collection(&item, &suites) {
                populate_collection_sub_targets(&mut item, &dir, &mods_root, &suites)?;
                changed = true;
            }
            if changed {
                self.db.put("staging_items", &item.stage_id, &item)?;
            }
        }
        Ok(())
    }

    /// 查找某个来源键是否已经存在已安装的暂存记录
    fn installed_stage_for_source(&self, key: &str) -> AppResult<Option<StagingItem>> {
        if let Some(stage_id) = self.db.get::<String>("staging_sources", key)? {
            if let Some(item) = self
                .db
                .get::<StagingItem>("staging_items", &stage_id)?
                .filter(|i| i.status == "installed")
            {
                return Ok(Some(item));
            }
        }
        Ok(self
            .db
            .all::<StagingItem>("staging_items")?
            .into_iter()
            .find(|i| i.status == "installed" && i.source_key.as_deref() == Some(key)))
    }

    /// 判断同源（同 mod_id + file_id 或同 GitHub 链接）是否已装好且仍为最新，避免重复下载与安装
    pub(super) fn is_source_installed_and_latest(
        &mut self,
        suite_keys: &[String],
        source: &github_client::Source,
    ) -> AppResult<bool> {
        let key = source.key();
        let installed_stage = self.installed_stage_for_source(&key)?;
        let suites = self.lib()?.suites.clone();
        match source {
            github_client::Source::Nexus(mod_id, file_id) => {
                let pairings = self.list_pairings()?;
                let mut tr_matches: Vec<&TranslationPairing> = pairings
                    .iter()
                    .filter(|p| {
                        p.source_type == "nexus"
                            && p.source_id == *mod_id
                            && (suite_keys.is_empty() || suite_keys.contains(&p.suite_key))
                    })
                    .collect();
                if tr_matches.is_empty() && !suite_keys.is_empty() {
                    tr_matches = pairings
                        .iter()
                        .filter(|p| p.source_type == "nexus" && p.source_id == *mod_id)
                        .collect();
                }
                // 同一文件的合集包已经装过：玩家没勾（跳过、保留现有、本地更新）的配对算已处理，
                // 否则它们一直显示“有更新”，每次一键更新都会把整包重新下载一遍。
                let handled = |p: &TranslationPairing| {
                    installed_stage.as_ref().is_some_and(|st| {
                        !st.sub_targets.is_empty()
                            && st
                                .sub_targets
                                .iter()
                                .filter(|x| x.matched_suite_key.as_deref() == Some(&p.suite_key))
                                .all(|x| !x.selected)
                    })
                };
                if !tr_matches.is_empty() {
                    let all_latest = tr_matches.iter().all(|p| {
                        if handled(p) {
                            return true;
                        }
                        let same_file = p.installed_file_id == Some(*file_id)
                            || installed_stage.is_some() && p.latest_file_id == Some(*file_id);
                        let suite_up_to_date = suites
                            .iter()
                            .find(|s| s.suite_key == p.suite_key)
                            .is_none_or(|s| !catalog::has_translation_update(s, p));
                        same_file && suite_up_to_date
                    });
                    if all_latest {
                        return Ok(true);
                    }
                }
                let base_matches: Vec<&ModSuite> = suites
                    .iter()
                    .filter(|s| {
                        s.nexus_mod_id.as_deref() == Some(mod_id.as_str())
                            && (suite_keys.is_empty() || suite_keys.contains(&s.suite_key))
                    })
                    .collect();
                Ok(!base_matches.is_empty()
                    && installed_stage.is_some()
                    && base_matches.iter().all(|s| !s.has_base_update))
            }
            github_client::Source::Github(_) => {
                if installed_stage.is_none() || suite_keys.is_empty() {
                    return Ok(false);
                }
                Ok(suite_keys.iter().all(|k| {
                    suites
                        .iter()
                        .find(|s| &s.suite_key == k)
                        .is_some_and(|s| !s.has_base_update)
                }))
            }
        }
    }

    /// 写入或清除某个来源键的下载进度态
    pub(super) fn set_download_state(&self, key: &str, state: Option<&str>) -> AppResult<()> {
        if key.is_empty() {
            return Ok(());
        }
        match state {
            Some(v) => self.db.put("queue_download_states", key, &v),
            None => {
                self.db
                    .0
                    .execute("DELETE FROM queue_download_states WHERE id=?", [key])?;
                Ok(())
            }
        }
    }

    /// 推导单个下载来源当前的进度态：`idle` | `waiting_browser` | `downloading` | `ready` | `installed`
    pub(super) fn source_download_status(
        &self,
        source_key: Option<&str>,
        fallback_key: Option<&str>,
        installed_already: bool,
    ) -> AppResult<String> {
        // 1. 正在下载中优先显示
        for k in [source_key, fallback_key].into_iter().flatten() {
            if self
                .db
                .get::<String>("queue_download_states", k)?
                .as_deref()
                == Some("downloading")
            {
                return Ok("downloading".into());
            }
        }
        // 2. 已在暂存区（就绪或已安装）
        if let Some(k) = source_key {
            if let Some(stage_id) = self.db.get::<String>("staging_sources", k)? {
                if let Some(item) = self.db.get::<StagingItem>("staging_items", &stage_id)? {
                    if item.status == "installed" {
                        return Ok("installed".into());
                    }
                    if self.stage_dir(&stage_id).is_ok_and(|d| d.is_dir()) {
                        return Ok("ready".into());
                    }
                }
            }
        }
        // 3. 配对或本地已确认安装最新
        if installed_already {
            return Ok("installed".into());
        }
        // 4. 等待浏览器点击 Slow Download
        if let Some(k) = source_key {
            if let Some(rest) = k.strip_prefix("nexus:") {
                if self
                    .db
                    .get::<Value>("pending_nexus_intents", rest)?
                    .is_some()
                {
                    return Ok("waiting_browser".into());
                }
            }
        }
        for k in [source_key, fallback_key].into_iter().flatten() {
            if self
                .db
                .get::<String>("queue_download_states", k)?
                .as_deref()
                == Some("waiting_browser")
            {
                return Ok("waiting_browser".into());
            }
        }
        Ok("idle".into())
    }

    /// 安装任意暂存汉化包后，统一回写对应的 `translation_pairings` 并记入 `undo.bundle_pairings` 支持回滚
    pub(super) fn commit_staged_translation_pairings(
        &self,
        report: &InstallJobReport,
        undo: &mut ops::Undo,
        suites_snapshot: &[ModSuite],
        handled_bundle_stages: &HashSet<String>,
    ) -> AppResult<()> {
        let mut updated_ids = HashSet::new();
        for action in &report.results {
            if handled_bundle_stages.contains(&action.stage_id) {
                continue;
            }
            let Some(item) = undo
                .stages
                .iter()
                .find(|s| s.stage_id == action.stage_id)
                .cloned()
            else {
                continue;
            };
            let source_key = self.source_key_for_stage(&item)?;
            let parsed = source_key.as_deref().and_then(parse_source_key);

            // 收集本次实际涉及到的套件键（包含已写入的组件目录、勾选子目标、与本地一致的子目标）
            let mut touched_suites: HashSet<String> = HashSet::new();
            for rel in &action.target_dirs {
                if let Some(s) = suites_snapshot
                    .iter()
                    .find(|s| s.components.iter().any(|c| c.rel_path == *rel))
                {
                    touched_suites.insert(s.suite_key.clone());
                }
            }
            // 玩家看过、决定不装的子项（保留现有、跳过、本地更新）：只记下“这个文件已处理”，不改版本。
            let mut declined_suites: HashSet<String> = HashSet::new();
            if !item.sub_targets.is_empty() {
                for st in &item.sub_targets {
                    if st.selected || st.match_status == "skipped_identical" {
                        if let Some(sk) = &st.matched_suite_key {
                            touched_suites.insert(sk.clone());
                        }
                    } else if matches!(
                        st.match_status.as_str(),
                        "skipped_other_pairing" | "skipped_by_user" | "skipped_older"
                    ) {
                        if let Some(sk) = &st.matched_suite_key {
                            declined_suites.insert(sk.clone());
                        }
                    }
                }
                declined_suites.retain(|k| !touched_suites.contains(k));
            } else if let Some(sk) = &item.matched_suite_key {
                touched_suites.insert(sk.clone());
            }

            let pairings = self.list_pairings()?;
            if let Some((src_type, src_id, file_id)) = parsed {
                let matching: Vec<TranslationPairing> = pairings
                    .into_iter()
                    .filter(|p| p.source_type == src_type && p.source_id == src_id)
                    .collect();
                let single_source = matching.len() == 1;
                for old in matching {
                    if !updated_ids.insert(old.id) {
                        continue;
                    }
                    let applicable = if !item.sub_targets.is_empty() {
                        touched_suites.contains(&old.suite_key)
                    } else {
                        touched_suites.contains(&old.suite_key)
                            || item.linked_suite_keys.contains(&old.suite_key)
                            || old.translation_kind == "standalone_mod"
                            || single_source
                    };
                    if !applicable {
                        if let (true, Some(fid)) =
                            (declined_suites.contains(&old.suite_key), file_id)
                        {
                            let mut t = old.clone();
                            t.installed_file_id = Some(fid);
                            if json!(t) != json!(old) {
                                let saved = self.upsert(t)?.0;
                                undo.bundle_pairings.push((saved, Some(old)));
                            }
                        }
                        continue;
                    }
                    let mut t = old.clone();
                    if let Some(fid) = file_id {
                        t.installed_file_id = Some(fid);
                    }
                    // 装的正是最新文件才记最新版本；其余（GitHub、无最新 file_id）优先用包里读到的版本。
                    let version = if file_id.is_some() && t.latest_file_id == file_id {
                        t.latest_version
                            .clone()
                            .or_else(|| item.detected_version.clone())
                    } else if file_id.is_none() || t.latest_file_id.is_none() {
                        item.detected_version
                            .clone()
                            .or_else(|| t.latest_version.clone())
                    } else {
                        None
                    };
                    if let Some(ver) = version {
                        t.installed_version = Some(ver);
                    }
                    t.notes = strip_estimate_note(&t.notes);
                    if json!(t) != json!(old) {
                        let saved = self.upsert(t)?.0;
                        undo.bundle_pairings.push((saved, Some(old)));
                    }
                }
            } else if matches!(
                item.role.as_str(),
                "overlay_translation" | "standalone_translation"
            ) {
                // 手动拖入的本地汉化压缩包：按套件配对与文件名/版本尽力回写
                for sk in &touched_suites {
                    let suite_pairings: Vec<TranslationPairing> = pairings
                        .iter()
                        .filter(|p| &p.suite_key == sk)
                        .cloned()
                        .collect();
                    for old in &suite_pairings {
                        if !updated_ids.insert(old.id) {
                            continue;
                        }
                        let name_hit = old
                            .latest_file_name
                            .as_deref()
                            .is_some_and(|n| n.eq_ignore_ascii_case(&item.filename))
                            || (!old.source_id.is_empty()
                                && item.filename.contains(&format!("-{}-", old.source_id)));
                        if !name_hit && suite_pairings.len() != 1 {
                            continue;
                        }
                        let mut t = old.clone();
                        if name_hit {
                            if let Some(fid) = t.latest_file_id {
                                t.installed_file_id = Some(fid);
                            }
                            if let Some(v) = t
                                .latest_version
                                .clone()
                                .or_else(|| item.detected_version.clone())
                            {
                                t.installed_version = Some(v);
                            }
                        } else if let Some(v) = item.detected_version.clone() {
                            t.installed_version = Some(v);
                        }
                        t.notes = strip_estimate_note(&t.notes);
                        if json!(t) != json!(old) {
                            let saved = self.upsert(t)?.0;
                            undo.bundle_pairings.push((saved, Some(old.clone())));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// 新增命令：不安装暂存汉化包，只把该来源关联的所有配对标为已是最新（玩家选择“保留现有汉化”时用）
    pub fn mark_staging_pairings_up_to_date(
        &mut self,
        p: MarkStagingPairingsRequest,
    ) -> AppResult<MarkStagingPairingsResult> {
        let item: StagingItem = self.db.need("staging_items", &p.stage_id)?;
        let source_key = self.source_key_for_stage(&item)?;
        let parsed = source_key.as_deref().and_then(parse_source_key);
        let pairings = self.list_pairings()?;

        let targets: Vec<TranslationPairing> = if let Some((st, sid, _)) = &parsed {
            pairings
                .into_iter()
                .filter(|x| x.source_type == *st && x.source_id == *sid)
                .collect()
        } else {
            let mut keys: HashSet<String> = item.linked_suite_keys.iter().cloned().collect();
            if let Some(sk) = &item.matched_suite_key {
                keys.insert(sk.clone());
            }
            for st in &item.sub_targets {
                if let Some(sk) = &st.matched_suite_key {
                    keys.insert(sk.clone());
                }
            }
            pairings
                .into_iter()
                .filter(|x| keys.contains(&x.suite_key))
                .collect()
        };

        let file_id = parsed.as_ref().and_then(|(_, _, f)| *f);
        let mut updated_suite_keys = vec![];
        self.db.transaction(|| {
            for mut t in targets {
                t.installed_file_id = file_id.or(t.latest_file_id).or(t.installed_file_id);
                if let Some(v) = t
                    .latest_version
                    .clone()
                    .or_else(|| item.detected_version.clone())
                {
                    t.installed_version = Some(v);
                }
                t.notes = strip_estimate_note(&t.notes);
                updated_suite_keys.push(t.suite_key.clone());
                self.db.put("translation_pairings", &t.id.to_string(), &t)?;
            }
            if !p.remove_stage {
                let mut done = item.clone();
                done.status = "installed".into();
                self.db.put("staging_items", &p.stage_id, &done)?;
            }
            Ok(())
        })?;

        if p.remove_stage {
            let _ = self.remove_staging_item(StageIdPayload {
                stage_id: p.stage_id.clone(),
            });
        }
        self.invalidate_library();
        self.emit(
            "staging_updated",
            &p.stage_id,
            1,
            1,
            "已保留现有汉化并将关联配对标为最新",
            None,
        );
        let updated_count = updated_suite_keys.len() as u64;
        let message = if updated_count > 0 {
            format!("已保留现有汉化，并将 {updated_count} 个关联模组的汉化配对标为最新")
        } else {
            "已处理该暂存包（未发现需要更新的关联汉化配对）".into()
        };
        Ok(MarkStagingPairingsResult {
            stage_id: p.stage_id,
            updated_count,
            updated_suite_keys,
            removed_stage: p.remove_stage,
            message,
        })
    }

    /// 新增命令：按条或按安装任务整体采用新版汉化包的措辞
    pub fn adopt_i18n_wording(
        &mut self,
        p: AdoptI18nWordingRequest,
    ) -> AppResult<AdoptI18nWordingResult> {
        self.guard()?;
        let rows: Vec<AdoptWordingEntry> = if !p.entries.is_empty() {
            p.entries.clone()
        } else {
            let job_id = p
                .job_id
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AppError::invalid("请提供要采用的 job_id 或词条列表"))?;
            let stored: Vec<I18nWordingDiffItem> = self.db.need("install_wording_diffs", job_id)?;
            stored
                .into_iter()
                .filter(|d| {
                    p.unique_id
                        .as_deref()
                        .is_none_or(|u| d.unique_id.eq_ignore_ascii_case(u))
                        && p.keys
                            .as_ref()
                            .is_none_or(|ks| ks.is_empty() || ks.contains(&d.key))
                })
                .map(|d| AdoptWordingEntry {
                    unique_id: d.unique_id,
                    file: d.file,
                    key: d.key,
                    new_zh: d.new_zh,
                })
                .collect()
        };
        if rows.is_empty() {
            return Err(AppError::invalid("没有可采用的新版措辞词条"));
        }
        let affected_files: Vec<String> = {
            let mut set = BTreeMap::<String, ()>::new();
            for r in &rows {
                set.insert(format!("{}/{}", r.unique_id, r.file), ());
            }
            set.into_keys().collect()
        };
        let adopted_count = rows.len() as u64;
        let updates: Vec<UpdateI18nEntryRequest> = rows
            .iter()
            .map(|r| UpdateI18nEntryRequest {
                unique_id: r.unique_id.clone(),
                file: r.file.clone(),
                key: r.key.clone(),
                value: r.new_zh.clone(),
            })
            .collect();
        let job_id = self.write_entries(updates, true)?;

        // 若提供了 job_id，同步移除已采用的待选措辞，方便前端逐条处理
        if let Some(job_id) = p.job_id.as_deref().filter(|s| !s.is_empty()) {
            if let Some(mut stored) = self
                .db
                .get::<Vec<I18nWordingDiffItem>>("install_wording_diffs", job_id)?
            {
                stored.retain(|d| {
                    !rows.iter().any(|r| {
                        r.unique_id.eq_ignore_ascii_case(&d.unique_id)
                            && r.file.eq_ignore_ascii_case(&d.file)
                            && r.key == d.key
                    })
                });
                self.db.put("install_wording_diffs", job_id, &stored)?;
            }
        }
        Ok(AdoptI18nWordingResult {
            job_id,
            adopted_count,
            affected_files,
            message: format!("已采用新版措辞 {adopted_count} 条"),
        })
    }

    /// 新增命令：一键下载并自动安装所有确定项（保留待确认清单与可撤销事务 ID）
    pub fn apply_updates_batch(
        &mut self,
        p: ApplyUpdatesBatchRequest,
    ) -> AppResult<ApplyUpdatesBatchResponse> {
        let batch_id = id();
        let queue = self.get_update_queue()?;
        let premium = self.cfg.public.nexus_account_mode == "premium";
        let strategy = p
            .i18n_strategy
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.cfg.public.default_i18n_strategy.clone());

        let mut pending_items: Vec<PendingReviewSummary> = vec![];
        let mut pending_stages: Vec<StagingItem> = vec![];
        let mut errors: Vec<String> = vec![];
        let mut gh_suite_keys: Vec<String> = vec![];
        let mut gh_extra_targets: Vec<(Vec<String>, AppResult<github_client::Source>)> = vec![];
        let mut nexus_targets: Vec<NexusDownloadTarget> = vec![];

        for item in &queue.items {
            // 只有社区非官方修复版的条目不是作者新版：不下载，也不算待处理（队列里单独标出）。
            if item.deferred_until_translation || item.update_kind == "unofficial" {
                continue;
            }
            if p.suite_keys
                .as_ref()
                .is_some_and(|ks| !ks.is_empty() && !ks.contains(&item.suite_key))
            {
                continue;
            }
            let has_base = item.dual_track_status != "translation_only_update"
                && item.latest_version.is_some()
                && item.latest_version.as_deref() != Some(item.installed_version.as_str());
            if has_base {
                match item.auto_download_via.as_deref() {
                    Some("github") => gh_suite_keys.push(item.suite_key.clone()),
                    Some("nexus_premium") => {
                        if let (Some(mod_id), Some(file_id)) =
                            (item.nexus_mod_id.as_ref(), item.base_file_id)
                        {
                            nexus_targets.push(NexusDownloadTarget {
                                nexus_mod_id: mod_id.clone(),
                                file_id,
                                role: "base".into(),
                                suite_key: item.suite_key.clone(),
                            });
                        } else {
                            pending_items.push(PendingReviewSummary {
                                stage_id: None,
                                suite_key: Some(item.suite_key.clone()),
                                display_name: item.display_name.clone(),
                                reason_code: "manual_file_selection".into(),
                                reason: "N 网未找到可自动下载的本体主文件，请手动打开页面选择"
                                    .into(),
                                url: item.base_url.clone(),
                            });
                        }
                    }
                    Some("nxm_manual") => {
                        pending_items.push(PendingReviewSummary {
                            stage_id: None,
                            suite_key: Some(item.suite_key.clone()),
                            display_name: item.display_name.clone(),
                            reason_code: "free_account_manual".into(),
                            reason: "N 网免费账号需要打开网页点击 Mod Manager Download".into(),
                            url: item
                                .base_direct_file_url
                                .clone()
                                .or_else(|| item.base_url.clone()),
                        });
                    }
                    _ => {
                        pending_items.push(PendingReviewSummary {
                            stage_id: None,
                            suite_key: Some(item.suite_key.clone()),
                            display_name: item.display_name.clone(),
                            reason_code: "manual_file_selection".into(),
                            reason: "该模组无法自动直链下载，请打开更新页手动获取".into(),
                            url: item.base_url.clone(),
                        });
                    }
                }
            }

            for t in &item.translation_links {
                if !t.has_update {
                    continue;
                }
                if t.source_type == "nexus" {
                    if t.needs_manual_file_selection {
                        pending_items.push(PendingReviewSummary {
                            stage_id: None,
                            suite_key: Some(item.suite_key.clone()),
                            display_name: format!("{}（{}）", item.display_name, t.name),
                            reason_code: "manual_file_selection".into(),
                            reason: t.manual_selection_reason.clone().unwrap_or_else(|| {
                                "N 网未找到可自动下载的文件，请手动打开页面选择".into()
                            }),
                            url: Some(t.url.clone()),
                        });
                    } else if let Some(file_id) = t.file_id {
                        if premium {
                            nexus_targets.push(NexusDownloadTarget {
                                nexus_mod_id: t.source_id.clone(),
                                file_id,
                                role: "translation".into(),
                                suite_key: item.suite_key.clone(),
                            });
                        } else {
                            pending_items.push(PendingReviewSummary {
                                stage_id: None,
                                suite_key: Some(item.suite_key.clone()),
                                display_name: format!("{}（{}）", item.display_name, t.name),
                                reason_code: "free_account_manual".into(),
                                reason: "N 网免费账号请打开汉化页点击 Mod Manager Download".into(),
                                url: t.direct_file_url.clone().or_else(|| Some(t.url.clone())),
                            });
                        }
                    }
                } else if t.source_type == "github" {
                    let rel = self.network(github_client::release(
                        &self.http,
                        &self.cfg.github_token,
                        &t.source_id,
                    ));
                    match rel.and_then(|(_, u)| {
                        u.ok_or_else(|| AppError::invalid("GitHub 汉化仓库没有唯一的 ZIP 发布包"))
                    }) {
                        Ok(url) => gh_extra_targets.push((
                            vec![item.suite_key.clone()],
                            Ok(github_client::Source::Github(url)),
                        )),
                        Err(_) => pending_items.push(PendingReviewSummary {
                            stage_id: None,
                            suite_key: Some(item.suite_key.clone()),
                            display_name: format!("{}（{}）", item.display_name, t.name),
                            reason_code: "manual_file_selection".into(),
                            reason: "GitHub 汉化包需手动选择发布文件".into(),
                            url: Some(t.url.clone()),
                        }),
                    }
                } else {
                    pending_items.push(PendingReviewSummary {
                        stage_id: None,
                        suite_key: Some(item.suite_key.clone()),
                        display_name: format!("{}（{}）", item.display_name, t.name),
                        reason_code: "manual_file_selection".into(),
                        reason: "自定义汉化来源需手动下载".into(),
                        url: Some(t.url.clone()),
                    });
                }
            }
        }

        // 组装全部自动下载目标（GitHub 本体 + GitHub 汉化 + Nexus 本体/汉化）
        let mut all_targets: Vec<(Vec<String>, AppResult<github_client::Source>)> = vec![];
        if !gh_suite_keys.is_empty() {
            let gh_req = AutoGithubDownloadRequest {
                suite_keys: Some(gh_suite_keys),
                auto_stage: true,
            };
            for (sk, src) in self.github_targets(&gh_req)? {
                all_targets.push((vec![sk], src));
            }
        }
        all_targets.extend(gh_extra_targets);
        for g in github_client::premium_target_groups(nexus_targets) {
            all_targets.push((
                g.suite_keys,
                Ok(github_client::Source::Nexus(g.nexus_mod_id, g.file_id)),
            ));
        }

        let dl = if all_targets.is_empty() {
            DownloadBatchResult {
                job_id: batch_id.clone(),
                ..Default::default()
            }
        } else {
            self.batch(all_targets, true)?
        };
        let downloaded_count = dl.succeeded;
        let skipped_already_installed = dl.skipped;
        let download_failed_count = dl.failed;
        for err in &dl.errors {
            errors.push(err.clone());
            pending_items.push(PendingReviewSummary {
                stage_id: None,
                suite_key: None,
                display_name: "下载失败项".into(),
                reason_code: "download_error".into(),
                reason: err.clone(),
                url: None,
            });
        }

        let mut seen_stages = HashSet::new();
        let staged_items: Vec<StagingItem> = dl
            .staged_items
            .into_iter()
            .filter(|i| seen_stages.insert(i.stage_id.clone()))
            .collect();

        let game_running = (self.game_running)();
        let mut auto_installed_count = 0u64;
        let mut install_job_id = None;
        let mut install_job_ids: Vec<String> = vec![];
        let mut install_report = None;

        if game_running || p.download_only {
            for item in staged_items {
                if item.status == "installed" {
                    continue;
                }
                if game_running {
                    pending_items.push(PendingReviewSummary {
                        stage_id: Some(item.stage_id.clone()),
                        suite_key: item.matched_suite_key.clone(),
                        display_name: item
                            .matched_suite_name
                            .clone()
                            .unwrap_or_else(|| item.filename.clone()),
                        reason_code: "game_running".into(),
                        reason: "游戏正在运行，已下载至待安装，退出游戏后即可安装".into(),
                        url: None,
                    });
                }
                pending_stages.push(item);
            }
        } else {
            let mut auto_ids = vec![];
            for item in staged_items {
                if item.status == "installed" {
                    continue;
                }
                if let Some((code, reason)) = auto_install_block_reason(&item) {
                    pending_items.push(PendingReviewSummary {
                        stage_id: Some(item.stage_id.clone()),
                        suite_key: item.matched_suite_key.clone(),
                        display_name: item
                            .matched_suite_name
                            .clone()
                            .unwrap_or_else(|| item.filename.clone()),
                        reason_code: code.into(),
                        reason,
                        url: None,
                    });
                    pending_stages.push(item);
                    continue;
                }
                // 安装前逐个预检（防止单个包触发 CONTENT_LOSS_GUARD 导致整批失败）
                if let Err(err) = self.precheck_item(&item, false) {
                    pending_items.push(PendingReviewSummary {
                        stage_id: Some(item.stage_id.clone()),
                        suite_key: item.matched_suite_key.clone(),
                        display_name: item
                            .matched_suite_name
                            .clone()
                            .unwrap_or_else(|| item.filename.clone()),
                        reason_code: "needs_review".into(),
                        reason: err.message,
                        url: None,
                    });
                    pending_stages.push(item);
                    continue;
                }
                auto_ids.push(item.stage_id);
            }

            if !auto_ids.is_empty() {
                let out = self.install_auto_items(auto_ids, &strategy)?;
                auto_installed_count = out.installed_count;
                install_job_id = out.job_ids.first().cloned();
                install_job_ids = out.job_ids;
                install_report = out.report;
                for (item, err) in out.failures {
                    errors.push(err.message.clone());
                    pending_items.push(PendingReviewSummary {
                        stage_id: Some(item.stage_id.clone()),
                        suite_key: item.matched_suite_key.clone(),
                        display_name: item
                            .matched_suite_name
                            .clone()
                            .unwrap_or_else(|| item.filename.clone()),
                        reason_code: "install_error".into(),
                        reason: format!("自动安装没成功，已留在待安装：{}", err.message),
                        url: None,
                    });
                    pending_stages.push(item);
                }
            }
        }

        // 自动刷新状态并返回最新概览
        self.invalidate_library();
        let overview = self.get_overview()?;

        let summary = if game_running {
            format!(
                "检测到星露谷正在运行，仅下载不安装：已下载 {downloaded_count} 个更新到待安装，退出游戏后再点安装"
            )
        } else if p.download_only {
            format!("已下载 {downloaded_count} 个更新到待安装（未自动安装）")
        } else {
            let mut parts = vec![];
            if auto_installed_count > 0 {
                parts.push(format!(
                    "已自动更新 {auto_installed_count} 项（保留设置与已有中文）"
                ));
            }
            if skipped_already_installed > 0 {
                parts.push(format!("跳过 {skipped_already_installed} 项已装最新"));
            }
            if !pending_items.is_empty() {
                parts.push(format!(
                    "另有 {} 项需要你确认或手动处理",
                    pending_items.len()
                ));
            }
            if download_failed_count > 0 {
                parts.push(format!("{download_failed_count} 项下载失败"));
            }
            if parts.is_empty() {
                "所有未暂缓的模组都已是最新".into()
            } else {
                parts.join("，")
            }
        };

        Ok(ApplyUpdatesBatchResponse {
            batch_id,
            summary,
            game_running_download_only: game_running,
            downloaded_count,
            skipped_already_installed,
            download_failed_count,
            auto_installed_count,
            install_job_id,
            install_job_ids,
            install_report,
            pending_items,
            pending_stages,
            errors,
            overview,
        })
    }

    /// 一键更新的自动安装：先整批装成一个可撤销事务；整批组装失败（同一组件被两个包覆盖、
    /// 个别包组装时被拦等）时退回逐项安装，出错的项单独返回，其余照常装。
    pub(super) fn install_auto_items(
        &mut self,
        ids: Vec<String>,
        strategy: &str,
    ) -> AppResult<AutoInstallOutcome> {
        let req = |ids: Vec<String>| ApplyStagingRequest {
            stage_ids: ids,
            dry_run: false,
            allow_direct_cn_overwrite: false,
            i18n_strategy: strategy.to_owned(),
        };
        let mut out = AutoInstallOutcome::default();
        if let Ok(report) = self.apply_staging(req(ids.clone())) {
            out.installed_count = report.installed_count;
            out.job_ids.push(report.job_id.clone());
            out.report = Some(report);
            return Ok(out);
        }
        for stage_id in ids {
            match self.apply_staging(req(vec![stage_id.clone()])) {
                Ok(report) => {
                    out.installed_count += report.installed_count;
                    out.job_ids.push(report.job_id.clone());
                    match &mut out.report {
                        Some(m) => {
                            m.installed_count += report.installed_count;
                            m.skipped_wording_diff_count += report.skipped_wording_diff_count;
                            m.results.extend(report.results);
                        }
                        None => out.report = Some(report),
                    }
                }
                Err(err) => {
                    let item = self
                        .db
                        .get::<StagingItem>("staging_items", &stage_id)?
                        .unwrap_or_else(|| StagingItem {
                            stage_id: stage_id.clone(),
                            filename: stage_id.clone(),
                            ..Default::default()
                        });
                    out.failures.push((item, err));
                }
            }
        }
        Ok(out)
    }

    /// 新增命令：免费账号点击外链下载后，标记（或清除）对应更新队列行的等待浏览器下载状态
    pub fn mark_queue_download_waiting(&self, p: QueueDownloadTrackRequest) -> AppResult<SimpleOk> {
        let key = if p.source_type == "nexus" {
            match p.file_id {
                Some(f) if f > 0 => format!("nexus:{}:{f}", nexus_client::numeric(&p.source_id)?),
                _ => format!("nexus:{}:manual", nexus_client::numeric(&p.source_id)?),
            }
        } else if !p.source_id.trim().is_empty() {
            format!("{}:{}:manual", p.source_type.trim(), p.source_id.trim())
        } else if let Some(sk) = p.suite_key.as_deref().filter(|s| !s.is_empty()) {
            format!("suite:{sk}")
        } else {
            return Err(invalid());
        };
        let status = p.status.as_deref().unwrap_or("waiting_browser");
        match status {
            "waiting_browser" => self.set_download_state(&key, Some("waiting_browser"))?,
            "idle" => self.set_download_state(&key, None)?,
            _ => return Err(invalid()),
        }
        self.emit(
            "download_progress",
            "",
            0,
            1,
            if status == "waiting_browser" {
                "等待浏览器下载"
            } else {
                "已清除等待状态"
            },
            Some(json!({"source_key": key, "status": status})),
        );
        ok()
    }

    /// 免费账号收到 `nxm://` 并暂存完成后，若开启 `auto_install_nxm_ready` 且游戏未运行，则自动安装确定项
    pub(super) fn try_auto_install_nxm(
        &mut self,
        item: StagingItem,
    ) -> AppResult<(StagingItem, Option<String>)> {
        if !self.cfg.public.auto_install_nxm_ready
            || (self.game_running)()
            || item.status == "installed"
        {
            return Ok((item, None));
        }
        // 若属于「发现新模组」的组合安装（本体 + 汉化），等两部分到齐后按先本体后汉化自动装完
        if let Some((base_stage_id, tr_stage_id)) = self.ready_bundle_pair(&item.stage_id)? {
            let base_item: StagingItem = self.db.need("staging_items", &base_stage_id)?;
            if let Some(tr_id) = tr_stage_id {
                let mut job_id = None;
                if base_item.status != "installed" {
                    if auto_install_block_reason(&base_item).is_some()
                        || self.precheck_item(&base_item, false).is_err()
                    {
                        return Ok((item, None));
                    }
                    let r1 = self.apply_install_step(
                        ApplyStagingRequest {
                            stage_ids: vec![base_stage_id.clone()],
                            i18n_strategy: self.cfg.public.default_i18n_strategy.clone(),
                            ..Default::default()
                        },
                        None,
                    )?;
                    job_id = Some(r1.job_id);
                }
                let tr_item: StagingItem = self.db.need("staging_items", &tr_id)?;
                if tr_item.status != "installed"
                    && auto_install_block_reason(&tr_item).is_none()
                    && self.precheck_item(&tr_item, false).is_ok()
                {
                    let prior = job_id.as_deref().map(|k| (k, &tr_item));
                    let r2 = self.apply_install_step(
                        ApplyStagingRequest {
                            stage_ids: vec![tr_id.clone()],
                            i18n_strategy: self.cfg.public.default_i18n_strategy.clone(),
                            ..Default::default()
                        },
                        prior,
                    )?;
                    job_id = Some(r2.job_id);
                }
                let updated: StagingItem = self.db.need("staging_items", &item.stage_id)?;
                return Ok((updated, job_id));
            } else if base_item.status != "installed"
                && auto_install_block_reason(&base_item).is_none()
                && self.precheck_item(&base_item, false).is_ok()
            {
                let r = self.apply_staging(ApplyStagingRequest {
                    stage_ids: vec![base_stage_id],
                    i18n_strategy: self.cfg.public.default_i18n_strategy.clone(),
                    ..Default::default()
                })?;
                let updated: StagingItem = self.db.need("staging_items", &item.stage_id)?;
                return Ok((updated, Some(r.job_id)));
            }
            return Ok((item, None));
        }

        // 若是某组合安装的一半但另一半尚未收到，暂不单独自动安装
        if self.has_waiting_bundle_peer(&item.stage_id)? {
            return Ok((item, None));
        }

        // 常规更新与汉化：仅自动安装非新模组且确定无冲突的项
        if item.role == "new_mod" || auto_install_block_reason(&item).is_some() {
            return Ok((item, None));
        }
        if self.precheck_item(&item, false).is_err() {
            return Ok((item, None));
        }
        let report = self.apply_staging(ApplyStagingRequest {
            stage_ids: vec![item.stage_id.clone()],
            i18n_strategy: self.cfg.public.default_i18n_strategy.clone(),
            ..Default::default()
        })?;
        let updated: StagingItem = self.db.need("staging_items", &item.stage_id)?;
        Ok((updated, Some(report.job_id)))
    }
}
