use super::*;
use crate::ops::Undo;
struct Action {
    src: PathBuf,
    rel: String,
    overlay: bool,
    replacement: Option<String>,
    portraiture_pack: bool,
}

// 直改包只允许替换能唯一对应到本体的既有内容或图片，禁止写入代码、清单和用户配置。
fn replacement_actions(root: &Path, dir: &Path, s: &ModSuite) -> AppResult<Vec<Action>> {
    let mut actions = vec![];
    let mut targets = HashSet::new();
    for src in staging::files(dir)? {
        let content = src
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("content.json"));
        if !content && staging::ext(&src) != "png" {
            continue;
        }
        let path = txt(src.strip_prefix(dir).map_err(|_| unsafe_path())?).replace('\\', "/");
        let parts: Vec<_> = path.split('/').collect();
        let mut matches = vec![];
        for c in &s.components {
            let start = parts[..parts.len() - 1]
                .iter()
                .rposition(|v| v.eq_ignore_ascii_case(c.folder_name.trim_start_matches('.')));
            if start.is_none() && s.components.len() != 1 {
                continue;
            }
            let rel = parts[start.map_or(0, |n| n + 1)..].join("/");
            let base = checked_existing(root, &c.rel_path)?;
            let dst = checked_existing(&base, &rel)?;
            if long_path(&dst).is_file()
                && !dst
                    .ancestors()
                    .skip(1)
                    .take_while(|d| *d != base)
                    .any(|d| long_path(&d.join("manifest.json")).exists())
            {
                matches.push((c.rel_path.clone(), rel));
            }
        }
        if matches.len() != 1 {
            return Err(AppError::invalid(
                "直改汉化文件无法唯一匹配本体，请手动核对",
            ));
        }
        let (rel, file) = matches.pop().ok_or_else(invalid)?;
        if !targets.insert(format!("{rel}/{file}").to_lowercase()) {
            return Err(invalid());
        }
        if content {
            jsonc::read(&src)?;
        }
        actions.push(Action {
            src,
            rel,
            overlay: true,
            replacement: Some(file),
            portraiture_pack: false,
        });
    }
    if actions.is_empty() {
        return Err(AppError::invalid("未发现可覆盖的中文词典、内容或图片"));
    }
    Ok(actions)
}
/// 合并时保留旧中文而未采用的新版措辞三元组 `(key, kept_old_zh, new_zh)`
pub type WordingDiffTuple = (String, String, String);

/// 本地这条其实没翻译：为空，或与该模组 `i18n/default.json` 的英文原文相同。
fn untranslated(key: &str, local: &str, english: &[Value]) -> bool {
    let local = local.trim();
    local.is_empty()
        || english
            .iter()
            .any(|d| d.get(key).and_then(Value::as_str).map(str::trim) == Some(local))
}

/// 合并新旧中文词典并返回被 `merge_missing` 跳过的不同措辞列表 `(key, kept_old_zh, new_zh)`。
/// `english` 为该模组的英文原文词典（新旧 `i18n/default.json`），用来识别本地未翻译的条目。
pub fn merge_with_diffs(
    old: &Value,
    new: &Value,
    strategy: &str,
    english: &[Value],
) -> AppResult<(Value, Vec<WordingDiffTuple>)> {
    let old_obj = old.as_object().ok_or_else(invalid)?;
    let new_obj = new.as_object().ok_or_else(invalid)?;
    let mut diffs = vec![];
    match strategy {
        "merge_missing" => {
            // 保留本地已有中文，仅补入新版新增（或本地为空 / 仍是英文原文）的词条，并记录新版不同措辞
            let mut result = old_obj.clone();
            for (k, new_v) in new_obj {
                let new_s = new_v.as_str().unwrap_or_default();
                match old_obj.get(k) {
                    Some(old_v)
                        if !old_v.is_null()
                            && !old_v.as_str().is_some_and(|o| {
                                !new_s.trim().is_empty() && untranslated(k, o, english)
                            }) =>
                    {
                        if let (Some(old_s), Some(new_s)) = (old_v.as_str(), new_v.as_str()) {
                            if !new_s.is_empty() && old_s != new_s {
                                diffs.push((k.clone(), old_s.to_owned(), new_s.to_owned()));
                            }
                        }
                    }
                    _ => {
                        result.insert(k.clone(), new_v.clone());
                    }
                }
            }
            Ok((Value::Object(result), diffs))
        }
        "prefer_vault" => {
            let mut result = new_obj.clone();
            for (k, v) in old_obj {
                result.insert(k.clone(), v.clone());
            }
            Ok((Value::Object(result), diffs))
        }
        "keep_new" => Ok((Value::Object(new_obj.clone()), diffs)),
        _ => Err(invalid()),
    }
}
#[cfg(test)]
pub fn merge(old: &Value, new: &Value, strategy: &str) -> AppResult<Value> {
    merge_with_diffs(old, new, strategy, &[]).map(|(v, _)| v)
}
/// 读取各目录下的 `i18n/default.json`（英文原文），不存在、读不出或本身已是中文的跳过。
/// 玩家用中文覆盖了 default.json 时，它不能当英文参照，否则本地中文会被误判成“未翻译”。
fn english_dicts(dirs: &[&Path]) -> AppResult<Vec<Value>> {
    let mut out = vec![];
    for d in dirs {
        let p = checked_existing(d, "i18n/default.json")?;
        if long_path(&p).is_file() && !staging::chinese_default(&p) {
            if let Ok(v) = sdv_glossary::read_index_dict(&p) {
                out.push(v)
            }
        }
    }
    Ok(out)
}
/// 目录里被换成中文的 `i18n/default.json`（与 `staging::chinese_default` 同一判定）。
fn chinese_default_dict(dir: &Path) -> AppResult<Option<Value>> {
    let p = checked_existing(dir, "i18n/default.json")?;
    if !long_path(&p).is_file() || !staging::chinese_default(&p) {
        return Ok(None);
    }
    Ok(sdv_glossary::read_index_dict(&p)
        .ok()
        .filter(Value::is_object))
}
/// 把中文 default.json 垫在本地 zh 词典下面：zh 里已有且不是未翻译的条目优先，其余用 default.json 的中文。
fn layer_chinese_default(cn: &Value, zh: &Value, english: &[Value]) -> Value {
    let mut out = cn.as_object().cloned().unwrap_or_default();
    for (k, v) in zh.as_object().into_iter().flatten() {
        let keep_cn = out.contains_key(k)
            && (v.is_null() || v.as_str().is_some_and(|s| untranslated(k, s, english)));
        if !keep_cn {
            out.insert(k.clone(), v.clone());
        }
    }
    Value::Object(out)
}
/// 本体整包更新时要原样带到新目录的运行数据（模组自己写在目录里的存档数据、玩家自己放的立绘）。
/// 白名单：任意层级名为 `data` / `saves` / `savedata` 的目录下的文件、任意位置的 `*.save`、
/// 顶层 `Portraits/` 下的图片（Portraiture 这类框架读玩家自放立绘）。程序文件和系统杂项一律不留，
/// 不做“新包没有的都留”，避免按文件夹扫描的内容包让旧版已删的物品复活。
pub(super) fn runtime_data_file(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('/').collect();
    let Some(name) = parts.pop() else {
        return false;
    };
    if matches!(name, ".ds_store" | "thumbs.db" | "desktop.ini")
        || matches!(
            staging::ext(Path::new(name)).as_str(),
            "dll" | "pdb" | "exe" | "so" | "dylib"
        )
    {
        return false;
    }
    if staging::ext(Path::new(name)) == "save" {
        return true;
    }
    if parts.first() == Some(&"portraits") {
        return matches!(
            staging::ext(Path::new(name)).as_str(),
            "png" | "jpg" | "jpeg" | "xnb"
        );
    }
    parts
        .iter()
        .any(|d| matches!(*d, "data" | "saves" | "savedata"))
}
/// 把旧目录里新包没有的运行数据拷到新目录（新包有同名文件时以新包为准），返回保留下来的相对路径。
fn keep_runtime_files(old: &Path, dst: &Path) -> AppResult<Vec<String>> {
    let mut kept = vec![];
    for path in staging::files(old)? {
        let rel = txt(path.strip_prefix(old).map_err(|_| invalid())?).replace('\\', "/");
        if !runtime_data_file(&rel) {
            continue;
        }
        let target = checked_existing(dst, &rel).map_err(|e| staging::file_error(&rel, e))?;
        let target = long_path(&target);
        if target.try_exists()? {
            continue;
        }
        fs::create_dir_all(target.parent().ok_or_else(invalid)?)?;
        fs::copy(long_path(&path), &target).map_err(|e| staging::file_error(&rel, e.into()))?;
        kept.push(rel);
    }
    Ok(kept)
}
fn append_message(r: &mut InstallActionResult, msg: &str) {
    if r.message.is_empty() {
        r.message = msg.into();
    } else {
        r.message = format!("{}；{msg}", r.message);
    }
}
fn component_path(rel: String) -> String {
    if rel.eq_ignore_ascii_case("i18n") {
        return "i18n".into();
    }
    if let Some((dir, file)) = rel.split_once('/') {
        if dir.eq_ignore_ascii_case("i18n") {
            if file.eq_ignore_ascii_case("zh") || staging::zh_dictionary(&rel) {
                return rel.to_ascii_lowercase();
            }
            return format!("i18n/{file}");
        }
    }
    rel
}
fn record_wording_diffs(
    w: &Path,
    rel: &str,
    file_rel: &str,
    diffs: Vec<(String, String, String)>,
    suites: &[ModSuite],
    r: &mut InstallActionResult,
) {
    if diffs.is_empty() {
        return;
    }
    let matched = suites.iter().find_map(|s| {
        s.components
            .iter()
            .find(|c| c.rel_path.eq_ignore_ascii_case(rel))
            .map(|c| {
                (
                    s.suite_key.clone(),
                    s.display_name.clone(),
                    c.unique_id.clone(),
                )
            })
    });
    let (suite_key, suite_name, unique_id) = match matched {
        Some((sk, sn, uid)) => (Some(sk), Some(sn), uid),
        None => {
            let uid = scanner::manifest(&w.join("manifest.json"))
                .map(|c| c.unique_id)
                .unwrap_or_default();
            (None, None, uid)
        }
    };
    let en = english_dicts(&[w]).ok().and_then(|v| v.into_iter().next());
    r.skipped_wording_diff_count += diffs.len() as u64;
    for (key, kept_zh, new_zh) in diffs {
        let en_value = en
            .as_ref()
            .and_then(|v| v.get(&key))
            .and_then(Value::as_str)
            .map(String::from);
        r.wording_diffs.push(I18nWordingDiffItem {
            suite_key: suite_key.clone(),
            suite_name: suite_name.clone(),
            unique_id: unique_id.clone(),
            rel_path: rel.to_owned(),
            file: file_rel.to_owned(),
            key,
            en_value,
            kept_zh,
            new_zh,
        });
    }
}
fn install_dictionary(
    written: &mut HashSet<PathBuf>,
    src: &Path,
    w: &Path,
    rel: &str,
    strategy: &str,
    suites: &[ModSuite],
    r: &mut InstallActionResult,
) -> AppResult<()> {
    let name = txt(src.file_name().ok_or_else(invalid)?).to_ascii_lowercase();
    let name = if name.eq_ignore_ascii_case("default.json")
        || src
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|s| s.eq_ignore_ascii_case("zh"))
    {
        "zh.json"
    } else {
        leaf(&name)?
    };
    let file_rel = format!("i18n/{name}");
    let file = checked(w, &file_rel)?;
    fs::create_dir_all(w.join("i18n"))?;
    let new = sdv_glossary::read_index_dict(src)?;
    if serde_json::from_slice::<Value>(&fs::read(src)?).is_err() {
        r.message = "旧格式词典已规范化为 UTF-8 JSON".into();
    }
    let mut old = if file.exists() {
        sdv_glossary::read_index_dict(&file)?
    } else {
        json!({})
    };
    // keep_new 只抛弃旧版译文，同一压缩包内的多个分片仍要合并。
    let first = written.insert(file.clone());
    let eff_strategy = if !first && strategy == "keep_new" {
        "merge_missing"
    } else {
        strategy
    };
    let english = english_dicts(&[w])?;
    // 本地中文写在 default.json 里时，它也是“你已有的中文”，与 zh.json 一起作为旧词典参与合并。
    if first && file_rel == "i18n/zh.json" && strategy != "keep_new" {
        if let Some(cn) = chinese_default_dict(w)? {
            if src != w.join("i18n/default.json") {
                old = layer_chinese_default(&cn, &old, &english);
            }
        }
    }
    let (merged, diffs) = merge_with_diffs(&old, &new, eff_strategy, &english)?;
    if first && eff_strategy == "merge_missing" {
        record_wording_diffs(w, rel, &file_rel, diffs, suites, r);
    }
    r.merged_i18n_keys += merged.as_object().map_or(0, |v| v.len() as u64);
    jsonc::write(&file, &merged)
}
fn guard_content(old: &Path, new: &Path) -> AppResult<()> {
    let manifest = jsonc::read(checked_existing(old, "manifest.json")?)?;
    let missing_entry = if let Some(entry) = scanner::field(&manifest, "EntryDll")
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        long_path(&checked_existing(old, entry)?).is_file()
            && !long_path(&checked(new, entry)?).is_file()
    } else {
        false
    };
    fn core(dir: &Path) -> AppResult<bool> {
        Ok(long_path(&dir.join("content.json")).is_file()
            || long_path(&dir.join("assets")).is_dir()
            || staging::files(dir)?
                .iter()
                .any(|p| staging::ext(p) == "dll"))
    }
    if missing_entry || (core(old)? && !core(new)?) {
        return Err(AppError::new(
            "CONTENT_LOSS_GUARD",
            "新包缺少原组件入口 DLL 或全部核心内容，已阻止替换",
        ));
    }
    let old_version = scanner::manifest(&old.join("manifest.json"))?.installed_version;
    let new_version = scanner::manifest(&new.join("manifest.json"))?.installed_version;
    if !deps::newer(&new_version, &old_version) {
        if let Some(name) = staging::missing_top_level(old, new)? {
            return Err(AppError::new(
                "CONTENT_LOSS_GUARD",
                format!("新包版本未提高且缺少原组件的 {name}，已阻止替换"),
            ));
        }
    }
    Ok(())
}
fn preserve(
    old: &Path,
    dst: &Path,
    rel_dir: &str,
    strategy: &str,
    config: bool,
    suites: &[ModSuite],
    r: &mut InstallActionResult,
) -> AppResult<()> {
    if config && long_path(&old.join("config.json")).is_file() {
        fs::copy(
            long_path(&old.join("config.json")),
            long_path(&dst.join("config.json")),
        )?;
        r.preserved_configs += 1
    }
    let kept = keep_runtime_files(old, dst)?;
    if !kept.is_empty() {
        let shown: Vec<&str> = kept.iter().take(5).map(String::as_str).collect();
        let more = if kept.len() > shown.len() { " 等" } else { "" };
        append_message(
            r,
            &format!(
                "保留了 {} 个运行数据文件：{}{more}",
                kept.len(),
                shown.join("、")
            ),
        );
    }
    if strategy == "keep_new" || !long_path(&old.join("i18n")).is_dir() {
        return Ok(());
    }
    // 英文参照只用新包的 default.json；旧 default.json 若已是中文，它本身就是要保住的译文。
    let english = english_dicts(&[dst])?;
    let mut locals: BTreeMap<String, Value> = BTreeMap::new();
    for path in staging::files(&old.join("i18n"))? {
        let rel = txt(path.strip_prefix(old).map_err(|_| invalid())?).replace('\\', "/");
        if !staging::zh_dictionary(&rel) {
            continue;
        }
        let local = sdv_glossary::read_index_dict(&path)?;
        let entry = locals
            .entry(component_path(rel))
            .or_insert_with(|| json!({}));
        if let (Some(into), Some(from)) = (entry.as_object_mut(), local.as_object()) {
            into.extend(from.clone());
        }
    }
    // 只有“旧 default.json 是中文、新包 default.json 是英文”才把旧中文转进 zh.json；
    // 新包 default.json 也是中文（国人原创模组）时直接用新包，免得旧文本盖住作者的新文本。
    let new_default = checked(dst, "i18n/default.json")?;
    let new_is_english = new_default.is_file() && !staging::chinese_default(&new_default);
    if let Some(cn) = chinese_default_dict(old)?.filter(|_| new_is_english) {
        let zh = locals.remove("i18n/zh.json").unwrap_or_else(|| json!({}));
        locals.insert(
            "i18n/zh.json".into(),
            layer_chinese_default(&cn, &zh, &english),
        );
        append_message(r, "本地 default.json 里的中文已并入 i18n/zh.json");
    }
    for (target_rel, local) in locals {
        let file = checked(dst, &target_rel)?;
        fs::create_dir_all(file.parent().ok_or_else(invalid)?)?;
        let new = if file.is_file() {
            sdv_glossary::read_index_dict(&file)?
        } else {
            json!({})
        };
        let (m, diffs) = merge_with_diffs(&local, &new, strategy, &english)?;
        if strategy == "merge_missing" {
            record_wording_diffs(dst, rel_dir, &target_rel, diffs, suites, r);
        }
        r.merged_i18n_keys += m
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, v)| new.get(*k) != Some(*v))
            .count() as u64;
        jsonc::write(&file, &m)?
    }
    Ok(())
}
impl Engine {
    // 混合包在落盘前逐文件定位，避免将多个组件的词典合并进同一目录。
    pub(super) fn dictionary_targets(
        &mut self,
        i: &StagingItem,
        dir: &Path,
    ) -> AppResult<Vec<(PathBuf, String, bool)>> {
        let mut out = vec![];
        let root = self.mods().to_owned();
        let suites = &self.lib()?.suites;
        let roots: HashSet<_> = i
            .zh_files_found
            .iter()
            .filter(|p| staging::owner(i, p).is_none())
            .filter_map(|p| {
                let parent = Path::new(p).parent()?;
                Some(
                    parent
                        .ancestors()
                        .find(|a| {
                            a.file_name()
                                .is_some_and(|n| n.eq_ignore_ascii_case("i18n"))
                        })
                        .and_then(Path::parent)
                        .unwrap_or(parent),
                )
            })
            .collect();
        for path in &i.zh_files_found {
            let owner = staging::owner(i, path);
            if owner.is_some() && i.role != "overlay_translation" {
                continue;
            }
            if i.zh_files_found.len() > 1
                && i.matched_suite_key.as_ref().is_some_and(|key| {
                    suites.iter().any(|s| {
                        &s.suite_key != key && s.components.iter().any(|c| staging::named(path, c))
                    })
                })
            {
                return Err(AppError::invalid("汉化合集包含其他套件，请核对全部目标"));
            }
            let src = checked(dir, path)?;
            let mut choices: Vec<_> = suites
                .iter()
                .filter(|s| {
                    i.matched_suite_key
                        .as_ref()
                        .is_none_or(|k| k == &s.suite_key)
                })
                .flat_map(|s| s.components.iter().map(move |c| (s, c)))
                .collect();
            if let Some(owner) = owner {
                let m = checked(dir, owner)?;
                let c = scanner::manifest(&m)?;
                if staging::missing_dll(&m)?
                    && !suites
                        .iter()
                        .flat_map(|s| &s.components)
                        .any(|v| v.unique_id.eq_ignore_ascii_case(&c.unique_id))
                {
                    let (_, target) =
                        staging::renamed_target(suites, &m, &c).ok_or_else(invalid)?;
                    choices.retain(|(_, v)| v.rel_path == target.rel_path);
                } else {
                    choices.retain(|(_, v)| v.unique_id.eq_ignore_ascii_case(&c.unique_id));
                }
            } else if roots.len() > 1 || choices.len() > 1 || i.matched_suite_key.is_none() {
                let named: Vec<_> = choices
                    .iter()
                    .copied()
                    .filter(|(_, c)| staging::named(path, c))
                    .collect();
                if roots.len() > 1 || !named.is_empty() || i.matched_suite_key.is_none() {
                    choices = named
                }
            }
            if choices.len() > 1 {
                // 使用容错词典读取，兼容旧汉化里的裸 Tab、裸键等控制字符
                let dict = sdv_glossary::read_index_dict(&src)?;
                let keys = dict.as_object().ok_or_else(invalid)?;
                let mut best = 0;
                let mut winners = vec![];
                for pair in choices {
                    let english =
                        checked_existing(&root, &format!("{}/i18n/default.json", pair.1.rel_path))?;
                    if !long_path(&english).is_file() {
                        continue;
                    }
                    let v = sdv_glossary::read_index_dict(&english)?;
                    let n = keys.keys().filter(|k| v.get(*k).is_some()).count();
                    if n > best {
                        best = n;
                        winners.clear();
                    }
                    if n == best && n > 0 {
                        winners.push(pair)
                    }
                }
                choices = winners;
            }
            let [(s, c)] = choices.as_slice() else {
                return Err(AppError::invalid("无法唯一定位汉化目标组件"));
            };
            out.push((src, c.rel_path.clone(), s.direct_cn_risk));
        }
        Ok(out)
    }
    pub(super) fn precheck_item(&mut self, i: &StagingItem, allow: bool) -> AppResult<()> {
        let strategy = self.cfg.public.default_i18n_strategy.clone();
        let actions = self.plan_item(i, allow, &strategy)?;
        for a in actions.iter().filter(|a| !a.overlay && !a.portraiture_pack) {
            let dst = checked_existing(self.mods(), &a.rel)?;
            if long_path(&dst).exists() {
                guard_content(&dst, &a.src)?;
            }
        }
        Ok(())
    }
    fn plan_item(
        &mut self,
        i: &StagingItem,
        allow: bool,
        strategy: &str,
    ) -> AppResult<Vec<Action>> {
        if i.status != "ready" {
            return Err(AppError::invalid("暂存项目需要人工确认"));
        }
        let mut actions = vec![];
        let dir = self.stage_dir(&i.stage_id)?;
        let guard = |s: &ModSuite| {
            if s.direct_cn_risk && !allow {
                Err(AppError::new(
                    "DIRECT_CN_GUARD",
                    format!("{} 含直改中文内容", s.display_name),
                ))
            } else {
                Ok(())
            }
        };
        // 多目标汉化合集包：仅为勾选的子目标生成安装动作
        if !i.sub_targets.is_empty() {
            if i.sub_targets
                .iter()
                .any(|st| st.match_status == "ambiguous")
            {
                return Err(AppError::invalid(
                    "合集包存在无法唯一匹配的子目录，请先确认",
                ));
            }
            let suites = self.lib()?.suites.clone();
            for st in i.sub_targets.iter().filter(|st| st.selected) {
                if st.kind == "overlay_zh" {
                    let rel = st.target_rel_path.as_deref().ok_or_else(invalid)?;
                    let suite = suites
                        .iter()
                        .find(|s| s.components.iter().any(|c| c.rel_path == rel))
                        .ok_or_else(|| AppError::not_found(rel))?;
                    guard(suite)?;
                    let files = update_flow::sub_target_zh_files(i, st);
                    if files.is_empty() {
                        actions.push(Action {
                            src: checked(&dir, &st.source_rel)?,
                            rel: rel.to_owned(),
                            overlay: true,
                            replacement: None,
                            portraiture_pack: false,
                        });
                    } else {
                        for zh in files {
                            actions.push(Action {
                                src: checked(&dir, &zh)?,
                                rel: rel.to_owned(),
                                overlay: true,
                                replacement: None,
                                portraiture_pack: false,
                            });
                        }
                    }
                } else if st.kind == "standalone_mod" {
                    let m = checked(&dir, &st.source_rel)?;
                    if staging::missing_dll(&m)? {
                        return Err(AppError::new(
                            "CONTENT_LOSS_GUARD",
                            "包内缺少声明的 EntryDll，已阻止整包安装",
                        ));
                    }
                    let src = m.parent().ok_or_else(invalid)?;
                    let c = scanner::manifest(&m)?;
                    let rel = if let Some(existing) = st.target_rel_path.as_deref() {
                        if let Some(suite) = suites
                            .iter()
                            .find(|s| s.components.iter().any(|x| x.rel_path == existing))
                        {
                            guard(suite)?;
                        }
                        existing.to_owned()
                    } else {
                        let category = i.target_category.as_deref().ok_or_else(invalid)?;
                        ops::category(self.mods(), category)?;
                        let name = if src == dir {
                            &c.unique_id
                        } else {
                            src.file_name()
                                .and_then(|s| s.to_str())
                                .ok_or_else(invalid)?
                        };
                        let rel = format!("{category}/{}", leaf(name)?);
                        if checked(self.mods(), &rel)?.exists() {
                            return Err(AppError::invalid("目标目录已经存在"));
                        }
                        rel
                    };
                    actions.push(Action {
                        src: src.to_owned(),
                        rel,
                        overlay: false,
                        replacement: None,
                        portraiture_pack: false,
                    });
                }
            }
            return Ok(actions);
        }
        if i.role == "portraiture_pack" {
            let pp = i.portraiture_pack.as_ref().ok_or_else(invalid)?;
            let suites = self.lib()?.suites.clone();
            let fw = portraiture_hd::detect_framework_state(self.mods(), &suites);
            if !pp.confirmed
                || (!fw.portraiture_installed
                    && !pp.portraiture_installed
                    && !pp.allow_without_portraiture)
            {
                return Err(AppError::invalid(
                    "请先在暂存区确认 Portraiture 立绘包安装选项",
                ));
            }
            let port_rel = fw
                .portraiture_rel_path
                .as_deref()
                .unwrap_or(pp.portraiture_rel_path.as_str());
            let mut seen_targets = HashSet::new();
            for f in pp.folders.iter().filter(|f| f.selected) {
                let folder = leaf(f.target_folder.trim_end_matches(['.', ' ']))?;
                if matches!(
                    folder.to_ascii_lowercase().as_str(),
                    "vanilla" | "hdp" | "none"
                ) {
                    return Err(AppError::invalid(
                        "Portraiture 目标文件夹名不能使用保留名 Vanilla / HDP / none",
                    ));
                }
                if !seen_targets.insert(folder.to_ascii_lowercase()) {
                    return Err(AppError::invalid("同一立绘包勾选的多个目标文件夹不能重名"));
                }
                let src = if f.source_subdir.trim().is_empty() {
                    dir.clone()
                } else {
                    checked(&dir, &f.source_subdir)?
                };
                let rel = format!("{port_rel}/Portraits/{folder}");
                actions.push(Action {
                    src,
                    rel,
                    overlay: false,
                    replacement: None,
                    portraiture_pack: true,
                });
            }
            if actions.is_empty() {
                return Err(AppError::invalid("请至少勾选一个要安装的立绘文件夹"));
            }
            return Ok(actions);
        }
        if i.role == "overlay_translation" {
            let s = self.suite(i.matched_suite_key.as_deref().ok_or_else(invalid)?)?;
            guard(&s)?;
            if let [manifest] = i.manifests_found.as_slice() {
                let m = checked(&dir, manifest)?;
                let src = m.parent().ok_or_else(invalid)?.join("content.json");
                if src.is_file() && i.zh_files_found.is_empty() && staging::files(&dir)?.len() == 2
                {
                    let c = scanner::manifest(&m)?;
                    let matches: Vec<_> = s
                        .components
                        .iter()
                        .filter(|v| {
                            v.unique_id.eq_ignore_ascii_case(&c.unique_id)
                                && v.installed_version == c.installed_version
                        })
                        .collect();
                    let [target] = matches.as_slice() else {
                        return Err(invalid());
                    };
                    jsonc::read(&src)?;
                    return Ok(vec![Action {
                        src,
                        rel: target.rel_path.clone(),
                        overlay: true,
                        replacement: Some("content.json".into()),
                        portraiture_pack: false,
                    }]);
                }
            }
            if i.zh_files_found.is_empty()
                && self
                    .db
                    .get::<Value>("nexus_bundle_stages", &i.stage_id)?
                    .is_some()
            {
                return replacement_actions(self.mods(), &dir, &s);
            }
        } else {
            let standalone_bundle = i.role == "standalone_translation"
                && self
                    .db
                    .get::<Value>("nexus_bundle_stages", &i.stage_id)?
                    .is_some();
            for path in &i.manifests_found {
                let m = checked(&dir, path)?;
                if staging::missing_dll(&m)? {
                    return Err(AppError::new(
                        "CONTENT_LOSS_GUARD",
                        "包内缺少声明的 EntryDll，已阻止整包安装",
                    ));
                }
                let src = m.parent().ok_or_else(invalid)?;
                let c = scanner::manifest(&m)?;
                let mods = self.mods().to_owned();
                let matches: Vec<_> = self
                    .lib()?
                    .suites
                    .iter()
                    .flat_map(|s| s.components.iter().map(move |c| (s, c)))
                    .filter(|(_, x)| x.unique_id.eq_ignore_ascii_case(&c.unique_id))
                    .collect();
                let rel = if matches.len() == 1 {
                    let (s, c) = matches[0];
                    // 整包替换：只有新包真的会冲掉旧目录里的中文才拦（与暂存时的判定一致）。
                    if s.direct_cn_risk && !allow {
                        let old = checked_existing(&mods, &c.rel_path)?;
                        let lost = staging::direct_cn_loss(&old, src, strategy)
                            .unwrap_or_else(|_| vec![c.rel_path.clone()]);
                        if !lost.is_empty() {
                            let shown: Vec<&str> =
                                lost.iter().take(3).map(String::as_str).collect();
                            let more = if lost.len() > shown.len() { " 等" } else { "" };
                            return Err(AppError::new(
                                "DIRECT_CN_GUARD",
                                format!(
                                    "{} 含直改中文内容，新包会冲掉：{}{more}",
                                    s.display_name,
                                    shown.join("、")
                                ),
                            ));
                        }
                    }
                    if standalone_bundle && i.matched_suite_key.as_ref() == Some(&s.suite_key) {
                        return Err(AppError::invalid("独立汉化与本体组件 ID 重复，已阻止覆盖"));
                    }
                    if i.role == "base_update" && i.matched_suite_key.as_ref() != Some(&s.suite_key)
                    {
                        return Err(invalid());
                    }
                    c.rel_path.clone()
                } else if matches.is_empty() && i.role != "base_update" {
                    let category = i.target_category.as_deref().ok_or_else(invalid)?;
                    ops::category(self.mods(), category)?;
                    let name = if src == dir {
                        &c.unique_id
                    } else {
                        src.file_name()
                            .and_then(|s| s.to_str())
                            .ok_or_else(invalid)?
                    };
                    let rel = format!("{category}/{}", leaf(name)?);
                    if checked(self.mods(), &rel)?.exists() {
                        return Err(AppError::invalid("目标目录已经存在"));
                    }
                    rel
                } else {
                    return Err(AppError::invalid("目标组件缺失或重复"));
                };
                actions.push(Action {
                    src: src.to_owned(),
                    rel,
                    overlay: false,
                    replacement: None,
                    portraiture_pack: false,
                })
            }
        }
        for (src, rel, risk) in self.dictionary_targets(i, &dir)? {
            if risk && !allow {
                return Err(AppError::new("DIRECT_CN_GUARD", "含直改中文内容"));
            }
            actions.push(Action {
                src,
                rel,
                overlay: true,
                replacement: None,
                portraiture_pack: false,
            });
        }
        if actions.is_empty() {
            return Err(invalid());
        }
        Ok(actions)
    }
    pub fn apply_staging(&mut self, p: ApplyStagingRequest) -> AppResult<InstallJobReport> {
        self.apply_install_step(p, None)
    }
    // 自动组合安装的第二步沿用本体任务，保留首次安装前的备份和两个原始暂存项。
    pub(super) fn apply_install_step(
        &mut self,
        p: ApplyStagingRequest,
        base: Option<(&str, &StagingItem)>,
    ) -> AppResult<InstallJobReport> {
        if !p.dry_run {
            self.guard()?
        }
        if p.stage_ids.is_empty()
            || !matches!(
                p.i18n_strategy.as_str(),
                "merge_missing" | "keep_new" | "prefer_vault"
            ) && !p.i18n_strategy.is_empty()
        {
            return Err(invalid());
        }
        let strategy = if p.i18n_strategy.is_empty() {
            &self.cfg.public.default_i18n_strategy
        } else {
            &p.i18n_strategy
        };
        let strategy = strategy.clone();
        let start = Instant::now();
        let job = base.map_or_else(id, |(key, _)| key.to_owned());
        self.invalidate_library();
        let mut items: Vec<StagingItem> = p
            .stage_ids
            .iter()
            .map(|k| self.db.need("staging_items", k))
            .collect::<AppResult<_>>()?;
        items.sort_by_key(|i| i.order_index);
        let mut report = InstallJobReport {
            job_id: job.clone(),
            dry_run: p.dry_run,
            ..Default::default()
        };
        let suites_before = self.lib()?.suites.clone();
        let mut plans = vec![];
        let mut bases = HashSet::new();
        for i in &items {
            let actions = self.plan_item(i, p.allow_direct_cn_overwrite, &strategy)?;
            if actions
                .iter()
                .any(|a| !a.overlay && !bases.insert(a.rel.to_lowercase()))
            {
                return Err(AppError::invalid("多个压缩包将覆盖同一组件"));
            }
            for a in actions.iter().filter(|a| !a.overlay) {
                let dst = checked_existing(self.mods(), &a.rel)?;
                if long_path(&dst).exists() {
                    guard_content(&dst, &a.src)?;
                }
            }
            report.results.push(InstallActionResult {
                stage_id: i.stage_id.clone(),
                filename: i.filename.clone(),
                role: i.role.clone(),
                target_dirs: actions.iter().map(|a| a.rel.clone()).collect(),
                status: if p.dry_run { "dry_run" } else { "installed" }.into(),
                ..Default::default()
            });
            plans.push(actions)
        }
        if p.dry_run {
            return Ok(report);
        }
        let sub = if base.is_some() { "/translation" } else { "" };
        let backup = checked(&self.root, &format!("backups/{job}{sub}"))?;
        fs::create_dir(&backup)?;
        let tmp = LongTempDir::new_in(".sdv-mm-", self.mods())?;
        let mut u = Undo {
            install_root: Some(self.mods().to_owned()),
            stages: items,
            ..Default::default()
        };
        let mut working = HashMap::new();
        let mut moves = vec![];
        for (index, actions) in plans.into_iter().enumerate() {
            self.emit(
                "install_progress",
                &job,
                index,
                report.results.len(),
                "备份并组装新版本",
                None,
            );
            let mut written = HashSet::new();
            for a in actions {
                let dst = checked_existing(self.mods(), &a.rel)?;
                let w = if let Some(w) = working.get(&a.rel) {
                    PathBuf::clone(w)
                } else {
                    let n = working.len();
                    let w = tmp.path().join(format!("new{n}"));
                    let saved = if long_path(&dst).exists() {
                        let zip = backup.join(format!("{n}.zip"));
                        staging::zip_tree(&dst, &zip)?;
                        if a.overlay {
                            staging::copy_tree(&dst, &w)?
                        }
                        moves.push((dst.clone(), tmp.path().join(format!("old{n}"))));
                        Some(zip)
                    } else {
                        None
                    };
                    moves.push((w.clone(), dst.clone()));
                    u.track_install(a.rel.clone(), saved)?;
                    working.insert(a.rel.clone(), w.clone());
                    w
                };
                let r = &mut report.results[index];
                if let Some(file) = a.replacement {
                    let target = checked(&w, &file)?;
                    if !target.is_file() {
                        return Err(invalid());
                    }
                    fs::copy(&a.src, target)?;
                } else if a.overlay {
                    install_dictionary(
                        &mut written,
                        &a.src,
                        &w,
                        &a.rel,
                        &strategy,
                        &suites_before,
                        r,
                    )?;
                } else if a.portraiture_pack {
                    let npc_cards = self
                        .ensure_npc_cache()
                        .map(|(cache, _)| cache.cards.clone())
                        .unwrap_or_default();
                    let known_npcs = portraiture_hd::KnownNpcIndex::build(npc_cards.iter(), &[]);
                    let copied = portraiture_hd::copy_normalized_portraiture_subfolder(
                        &a.src,
                        &w,
                        &known_npcs,
                    )?;
                    append_message(r, &format!("已规范化装入 {copied} 张立绘至 {}", a.rel));
                } else {
                    staging::copy_tree_as(&a.src, &w, component_path)?;
                    // 完整更新包也可能带有放错位置的词典，先规整再合并旧译文。
                    for path in staging::files(&a.src)? {
                        let rel = txt(path.strip_prefix(&a.src).map_err(|_| invalid())?)
                            .replace('\\', "/");
                        let rel = component_path(rel);
                        // 新包把中文放进 default.json（汉化整合包）时转成 zh.json、保留原英文；
                        // 旧 default.json 本来也是中文（国人原创模组）就直接用新包。
                        let chinese = staging::chinese_default(&path)
                            && long_path(&dst.join(&rel)).is_file()
                            && !staging::chinese_default(&dst.join(&rel));
                        if chinese
                            || (staging::zh_dictionary(&rel)
                                && !rel.to_ascii_lowercase().starts_with("i18n/"))
                        {
                            install_dictionary(
                                &mut written,
                                &path,
                                &w,
                                &a.rel,
                                &strategy,
                                &suites_before,
                                r,
                            )?;
                            if chinese {
                                fs::copy(long_path(&dst.join(&rel)), w.join(&rel))?;
                            } else {
                                fs::remove_file(w.join(&rel))?;
                            }
                        }
                    }
                    if long_path(&dst.join("i18n/default.json")).is_file()
                        && !w.join("i18n/default.json").exists()
                    {
                        fs::create_dir_all(w.join("i18n"))?;
                        fs::copy(
                            long_path(&dst.join("i18n/default.json")),
                            w.join("i18n/default.json"),
                        )?;
                    }
                    if long_path(&dst).exists() {
                        guard_content(&dst, &w)?;
                        preserve(
                            &dst,
                            &w,
                            &a.rel,
                            &strategy,
                            self.cfg.public.preserve_config_json,
                            &suites_before,
                            r,
                        )?
                    }
                }
            }
        }
        for (rel, dir) in &working {
            let manifest_path = dir.join("manifest.json");
            if long_path(&manifest_path).is_file() {
                let c = scanner::manifest(&manifest_path)?;
                u.installed_ids
                    .insert(rel.clone(), (c.unique_id, c.installed_version));
            }
        }
        // 使用落盘前的组件版本和暂存目录中实际将安装的版本，组合安装沿用第一步快照。
        if base.is_none() {
            let mut snapshots = Vec::new();
            for s in &self.library.as_ref().ok_or_else(invalid)?.suites {
                let Some((component, to_version)) = s.components.iter().find_map(|c| {
                    let (_, version) = u.installed_ids.get(&c.rel_path)?;
                    (version != &c.installed_version).then_some((c, version))
                }) else {
                    continue;
                };
                if let Some(log) = self
                    .db
                    .get::<SuiteChangelogResponse>("suite_changelogs", &s.suite_key)?
                    .filter(|x| !x.entries.is_empty())
                {
                    let bullets: Vec<_> = log.entries.iter().flat_map(|x| &x.bullets).collect();
                    snapshots.push(
                        json!({"suite_key":s.suite_key,"display_name":s.display_name,
                        "from_version":component.installed_version,"to_version":to_version,
                        "bullets":bullets,"summary_zh":log.summary_zh}),
                    );
                }
            }
            u.changelogs = Some(snapshots);
        }
        report.skipped_wording_diff_count = report
            .results
            .iter()
            .map(|r| r.skipped_wording_diff_count)
            .sum();
        let all_wording_diffs: Vec<I18nWordingDiffItem> = report
            .results
            .iter()
            .flat_map(|r| r.wording_diffs.iter().cloned())
            .collect();
        self.execute_install(&moves, Some(tmp), &u.install.clone(), || {
            for i in &u.stages {
                let mut done = i.clone();
                done.status = "installed".into();
                self.db.put("staging_items", &i.stage_id, &done)?
            }
            let handled = self.commit_bundle_pairings(&report, &mut u)?;
            // 任何暂存汉化包（普通单包与合集包）安装后均回写关联配对版本与文件 ID，并纳入回滚
            self.commit_staged_translation_pairings(&report, &mut u, &suites_before, &handled)?;
            if !all_wording_diffs.is_empty() {
                let mut stored: Vec<I18nWordingDiffItem> = self
                    .db
                    .get("install_wording_diffs", &job)?
                    .unwrap_or_default();
                stored.extend(all_wording_diffs.clone());
                self.db.put("install_wording_diffs", &job, &stored)?;
            }
            if let Some((key, original)) = base {
                let mut previous: Undo = self.db.need("undo", key)?;
                if previous.install_root != u.install_root {
                    return Err(invalid());
                }
                for (rel, backup) in u.install.drain(..) {
                    if !previous.installed_ids.contains_key(&rel) {
                        if let Some(hash) = u.backup_sha256.remove(&rel) {
                            previous.backup_sha256.insert(rel.clone(), hash);
                        }
                        previous.install.push((rel, backup));
                    }
                }
                previous.installed_ids.extend(u.installed_ids.drain());
                previous.bundle_pairings.append(&mut u.bundle_pairings);
                previous.stages.push(original.clone());
                u = previous;
            }
            self.record(&job, "install", u.install.len(), start, Some(&u))
        })?;
        report.installed_count = report.results.len() as _;
        report.backup_path = Some(txt(backup));
        self.invalidate_library();
        self.finish_bundle_stages(&report).map_err(|e| {
            AppError::with_details(
                e.error,
                format!("安装已完成，但汉化未自动匹配。{}", e.message),
                json!({"job_id":job}),
            )
        })?;
        report.npc_look_cleaned_choices = self.sync_npc_looks_if_installed().unwrap_or_default();
        let _ = self.sync_save_guard_after_mutation();
        self.emit(
            "install_progress",
            &job,
            report.results.len(),
            report.results.len(),
            "安装完成",
            None,
        );
        Ok(report)
    }
    pub fn prepare_restore(
        &self,
        u: &Undo,
        moves: &mut Vec<(PathBuf, PathBuf)>,
    ) -> AppResult<LongTempDir> {
        let tmp = LongTempDir::new_in(".sdv-mm-", self.mods())?;
        if u.install_root.as_deref() != Some(self.mods()) {
            return Err(AppError::invalid("当前 Mods 路径与安装时不同"));
        }
        for (i, (rel, backup)) in u.install.iter().enumerate() {
            let dst = checked_existing(self.mods(), rel)?;
            if !long_path(&dst).is_dir() {
                return Err(AppError::not_found(rel));
            }
            if let Some(expected_id) = u.installed_ids.get(rel) {
                let c = scanner::manifest(&checked_existing(&dst, "manifest.json")?)?;
                if expected_id != &(c.unique_id, c.installed_version) {
                    return Err(AppError::invalid("安装后组件已换版，请先回滚较新的事务"));
                }
            }
            moves.push((dst.clone(), tmp.path().join(format!("old{i}"))));
            if let Some(zip) = backup {
                if let Some(expected) = u.backup_sha256.get(rel) {
                    if &app_update::sha256_file(zip)? != expected {
                        return Err(staging::archive(format!(
                            "「{rel}」的备份已更改或损坏，已停止撤销，当前模组未改动"
                        )));
                    }
                }
                let restored = tmp.path().join(format!("restore{i}"));
                staging::extract_backup(zip, &restored)?;
                moves.push((restored, dst))
            }
        }
        Ok(tmp)
    }

    /// M6：撤销一次安装前，确认之后没有别的、还没撤销的事务又改过同一个组件目录。
    /// 只比 UniqueID 和版本号不够：同版本先后两次覆盖（比如两次装汉化）版本号不变，
    /// 乱序撤销会把较晚那次写的内容抹掉。这里按事务先后判断，要求先撤销较晚的那次。
    pub(super) fn later_writer(
        &self,
        job: &str,
        rec: &JobRecord,
        u: &Undo,
    ) -> AppResult<Option<String>> {
        let mine: Vec<String> = u
            .install
            .iter()
            .map(|(r, _)| r.to_lowercase())
            .chain(u.i18n_files.iter().map(|f| f.rel.to_lowercase()))
            .collect();
        if mine.is_empty() {
            return Ok(None);
        }
        let overlaps = |rel: &str| {
            let rel = rel.to_lowercase();
            mine.iter().any(|m| {
                rel == *m || rel.starts_with(&format!("{m}/")) || m.starts_with(&format!("{rel}/"))
            })
        };
        let mut stmt = self.db.0.prepare("SELECT id, body FROM undo")?;
        let rows: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        drop(stmt);
        let mut latest: Option<JobRecord> = None;
        for (other, body) in rows {
            if other == job {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&body) else {
                continue;
            };
            let touches = v["install"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p[0].as_str())
                .any(overlaps)
                || v["i18n_files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|f| f["rel"].as_str())
                    .any(overlaps);
            if !touches {
                continue;
            }
            let Some(r) = self.db.get::<JobRecord>("jobs", &other)? else {
                continue;
            };
            if !r.can_rollback || r.created_at <= rec.created_at {
                continue;
            }
            if latest.as_ref().is_none_or(|b| r.created_at > b.created_at) {
                latest = Some(r);
            }
        }
        Ok(latest.map(|r| {
            let when = chrono::DateTime::parse_from_rfc3339(&r.created_at)
                .map(|t| {
                    t.with_timezone(&chrono::FixedOffset::east_opt(8 * 3600).expect("UTC+8"))
                        .format("%m-%d %H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            format!(
                "这次装的模组后来又被另一次操作改过（{when} 的「{}」）。直接撤销会把后来那次写进去的内容一起抹掉，请先在「后悔药」里撤销那一次，再撤销这次",
                r.summary
            )
        }))
    }
}

#[cfg(test)]
mod merge_missing_tests {
    use super::*;

    #[test]
    fn untranslated_local_entries_take_the_new_chinese() -> AppResult<()> {
        let english = [json!({"greet":"Hello","bye":"Goodbye","name":"Abigail"})];
        let old = json!({"greet":"Hello","bye":"再见","empty":"  ","name":"阿比盖尔"});
        let new =
            json!({"greet":"你好","bye":"回头见","empty":"空的","name":"阿比","extra":"新增"});
        let (merged, diffs) = merge_with_diffs(&old, &new, "merge_missing", &english)?;
        // 本地仍是英文原文 / 只有空白：采用新版中文，不算措辞差异
        assert_eq!(merged["greet"], "你好");
        assert_eq!(merged["empty"], "空的");
        // 本地真有中文：保留，记为措辞差异
        assert_eq!(merged["bye"], "再见");
        assert_eq!(merged["name"], "阿比盖尔");
        assert_eq!(merged["extra"], "新增");
        let keys: Vec<_> = diffs.iter().map(|d| d.0.as_str()).collect();
        assert_eq!(keys, ["bye", "name"]);
        // 新版也是空的：不拿空串覆盖
        let (m, d) = merge_with_diffs(
            &json!({"a":"Hello"}),
            &json!({"a":""}),
            "merge_missing",
            &english,
        )?;
        assert_eq!(m["a"], "Hello");
        assert!(d.is_empty());
        // 没有英文原文可比时，仍保留本地非空内容
        let (m, d) = merge_with_diffs(
            &json!({"greet":"Hello"}),
            &json!({"greet":"你好"}),
            "merge_missing",
            &[],
        )?;
        assert_eq!(m["greet"], "Hello");
        assert_eq!(d.len(), 1);
        Ok(())
    }

    #[test]
    fn overlay_install_uses_the_mods_english_dictionary() -> AppResult<()> {
        let tmp = tempfile::tempdir()?;
        let w = tmp.path().join("Mod");
        fs::create_dir_all(w.join("i18n"))?;
        fs::write(w.join("i18n/default.json"), r#"{"a":"Apple","b":"Banana"}"#)?;
        fs::write(w.join("i18n/zh.json"), r#"{"a":"Apple","b":"香蕉"}"#)?;
        let src_dir = tmp.path().join("pkg/i18n");
        fs::create_dir_all(&src_dir)?;
        fs::write(src_dir.join("zh.json"), r#"{"a":"苹果","b":"芭蕉"}"#)?;
        let mut written = HashSet::new();
        let mut r = InstallActionResult::default();
        install_dictionary(
            &mut written,
            &src_dir.join("zh.json"),
            &w,
            "Mod",
            "merge_missing",
            &[],
            &mut r,
        )?;
        let out = sdv_glossary::read_index_dict(&w.join("i18n/zh.json"))?;
        assert_eq!(out["a"], "苹果");
        assert_eq!(out["b"], "香蕉");
        assert_eq!(r.skipped_wording_diff_count, 1);
        Ok(())
    }
}
