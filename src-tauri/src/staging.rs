use super::*;
use std::io::{Read, Write};
pub fn archive(e: impl std::fmt::Display) -> AppError {
    AppError::new("ARCHIVE_ERROR", e.to_string())
}
pub fn files(root: &Path) -> AppResult<Vec<PathBuf>> {
    let mut paths = vec![];
    // Windows 上走 \\?\ 长路径遍历，保留尾随点与空格项，再还原为 root 原前缀形式以兼容 strip_prefix
    let walk_root = long_path(root);
    for e in walkdir::WalkDir::new(&walk_root).follow_links(false) {
        let e = e.map_err(archive)?;
        if link(&long_path(e.path()).symlink_metadata()?) {
            return Err(unsafe_path());
        }
        if e.file_type().is_file() {
            let rel = e.path().strip_prefix(&walk_root).map_err(|_| invalid())?;
            paths.push(if rel.as_os_str().is_empty() {
                root.to_owned()
            } else {
                root.join(rel)
            });
        }
    }
    paths.sort();
    Ok(paths)
}
/// 复制本机已有的目录（覆盖安装前复制旧组件、跨盘搬目录）。文件名按 `leaf_existing` 放宽：
/// 以 `.` 或空格结尾的历史文件名在 Windows 上走 `\\?\` 长路径原样复制（Q5）。
pub fn copy_tree(src: &Path, dst: &Path) -> AppResult<()> {
    copy_tree_with(src, dst, |s| s, true)
}
/// 把暂存区（解压出来的压缩包）复制进组件目录，文件名按 `leaf` 严格校验。
pub(super) fn copy_tree_as(
    src: &Path,
    dst: &Path,
    map: impl Fn(String) -> String,
) -> AppResult<()> {
    copy_tree_with(src, dst, map, false)
}
fn copy_tree_with(
    src: &Path,
    dst: &Path,
    map: impl Fn(String) -> String,
    existing: bool,
) -> AppResult<()> {
    fs::create_dir_all(long_path(dst))?;
    for entry in walkdir::WalkDir::new(long_path(src)).min_depth(1) {
        let e = entry.map_err(archive)?;
        let p = e.path();
        if link(&p.symlink_metadata()?) {
            return Err(unsafe_path());
        }
        let rel = p.strip_prefix(long_path(src)).map_err(|_| unsafe_path())?;
        let rel = map(txt(rel).replace('\\', "/"));
        let target = if existing {
            checked_existing(dst, &rel)
        } else {
            checked(dst, &rel)
        }
        .map_err(|e| file_error(&rel, e))?;
        let target = long_path(&target);
        fs::create_dir_all(target.parent().ok_or_else(invalid)?)?;
        if e.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if target.try_exists()? {
                return Err(AppError::invalid("文件名规范化后发生冲突，请核对压缩包"));
            }
            fs::copy(p, &target).map_err(|e| file_error(&rel, e.into()))?;
            #[cfg(test)]
            move_journal::checkpoint("copy-file");
        }
    }
    Ok(())
}
/// 出错时点名是哪个文件，玩家能自己去找。
pub(super) fn file_error(rel: &str, e: AppError) -> AppError {
    let message = if e.error == "PATH_TRAVERSAL" {
        format!("文件名「{rel}」在 Windows 上没法安全处理（可能是设备名或带非法字符），请手动改名或删掉它后再试")
    } else {
        format!("处理文件「{rel}」时出错：{}", e.message)
    };
    AppError::with_details(e.error, message, json!({ "file": rel }))
}
pub fn zip_tree(src: &Path, dst: &Path) -> AppResult<()> {
    if !long_path(src).is_dir() {
        return Err(AppError::not_found(txt(src)));
    }
    fs::create_dir_all(dst.parent().ok_or_else(invalid)?)?;
    let out_file = fs::File::create_new(dst)?;
    let res = (|| -> AppResult<()> {
        let mut z = zip::ZipWriter::new(out_file);
        let root = long_path(src);
        for entry in walkdir::WalkDir::new(&root).min_depth(1) {
            let e = entry.map_err(archive)?;
            let path = e.path();
            if link(&path.symlink_metadata()?) {
                return Err(unsafe_path());
            }
            let name = txt(path.strip_prefix(&root).map_err(|_| invalid())?).replace('\\', "/");
            // 与 extract_backup / copy_tree 对称：允许尾随点或空格，拒绝设备名与非法字符并按文件点名报错
            for part in name.split('/') {
                leaf_existing(part).map_err(|e| file_error(&name, e))?;
            }
            let options = zip::write::SimpleFileOptions::default();
            if e.file_type().is_dir() {
                z.add_directory(name, options).map_err(archive)?;
                continue;
            }
            let mut f = fs::File::open(path).map_err(|e| file_error(&name, e.into()))?;
            z.start_file(name.as_str(), options).map_err(archive)?;
            std::io::copy(&mut f, &mut z).map_err(|e| file_error(&name, e.into()))?;
        }
        z.finish().map_err(archive)?.sync_all()?;
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(dst);
    }
    res
}
/// 解开管理器自己做的备份 zip（回滚用）。文件名按 `leaf_existing` 放宽，和 `zip_tree` 对称（Q5）。
pub fn extract_backup(path: &Path, dst: &Path) -> AppResult<()> {
    fs::create_dir_all(long_path(dst))?;
    let mut budget = 16u64 << 30;
    let mut z = zip::ZipArchive::new(fs::File::open(long_path(path))?).map_err(archive)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(archive)?;
        if f.is_symlink() {
            return Err(unsafe_path());
        }
        let name = f.name().map_err(archive)?.into_owned();
        let rel = name.trim_end_matches(['/', '\\']);
        let target = checked_existing(dst, rel).map_err(|e| file_error(rel, e))?;
        let target = long_path(&target);
        if f.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        fs::create_dir_all(target.parent().ok_or_else(invalid)?)?;
        let mut out = fs::File::create_new(&target).map_err(|e| file_error(rel, e.into()))?;
        let n = std::io::copy(&mut (&mut f).take(budget + 1), &mut out)?;
        budget = budget
            .checked_sub(n)
            .ok_or_else(|| archive("归档解压后超过 16 GiB"))?;
        out.flush()?;
        #[cfg(test)]
        move_journal::checkpoint("extract-file");
    }
    Ok(())
}
fn entry(dst: &Path, name: &str, dir: bool, r: &mut dyn Read, budget: &mut u64) -> AppResult<()> {
    // 下载来的压缩包保持严格的 checked（leaf 校验），但出错时按条目相对路径明确点名
    let rel = name.trim_end_matches(['/', '\\']);
    let path = checked(dst, rel).map_err(|e| file_error(rel, e))?;
    if dir {
        fs::create_dir_all(path)?
    } else {
        fs::create_dir_all(path.parent().ok_or_else(invalid)?)?;
        let mut f = fs::File::create_new(path).map_err(|e| file_error(rel, e.into()))?;
        let n = std::io::copy(&mut r.take(*budget + 1), &mut f)?;
        *budget = budget
            .checked_sub(n)
            .ok_or_else(|| archive("归档解压后超过 16 GiB"))?;
        f.flush()?;
    }
    Ok(())
}
pub fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn extract(path: &Path, dst: &Path, seven: &str) -> AppResult<()> {
    fs::create_dir_all(dst)?;
    let mut budget = 16u64 << 30;
    match ext(path).as_str() {
        "zip" => {
            let mut z = zip::ZipArchive::new(fs::File::open(path)?).map_err(archive)?;
            for i in 0..z.len() {
                let mut f = z.by_index(i).map_err(archive)?;
                if f.is_symlink() {
                    return Err(unsafe_path());
                }
                let name = f.name().map_err(archive)?.into_owned();
                let rel = name.trim_end_matches(['/', '\\']);
                if f.enclosed_name().is_none() {
                    // zip 9.x 在 Windows 上也会对 aux.txt 等设备名返回 None，需同样包装点名报错
                    return Err(file_error(rel, unsafe_path()));
                }
                entry(dst, &name, f.is_dir(), &mut f, &mut budget)?
            }
        }
        "7z" => {
            let mut z = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty())
                .map_err(archive)?;
            for f in &z.archive().files {
                let a = f.windows_attributes();
                if a & 0x400 != 0 || (a >> 16) & 0xf000 == 0xa000 {
                    return Err(unsafe_path());
                }
                let rel = f.name().trim_end_matches(['/', '\\']);
                checked(dst, rel).map_err(|e| file_error(rel, e))?;
            }
            let mut error = None;
            z.for_each_entries(|f, r| {
                match entry(dst, f.name(), f.is_directory(), r, &mut budget) {
                    Ok(()) => Ok(true),
                    Err(e) => {
                        error = Some(e);
                        Ok(false)
                    }
                }
            })
            .map_err(archive)?;
            if let Some(e) = error {
                return Err(e);
            }
        }
        "rar" => {
            // 只通过 stdout 读取单个条目，绝不允许外部解压程序决定落盘路径。
            if !Path::new(seven).is_file() {
                return Err(archive("RAR 需要 7z.exe"));
            }
            let cmd = || {
                let mut c = std::process::Command::new(seven);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    c.creation_flags(0x08000000);
                }
                c.stdin(std::process::Stdio::null());
                c
            };
            let output = cmd()
                .args(["l", "-slt", "-ba", "-sccUTF-8", "--"])
                .arg(path)
                .output()?;
            if !output.status.success() {
                return Err(archive("无法读取 RAR"));
            }
            for part in String::from_utf8(output.stdout)
                .map_err(archive)?
                .replace("\r\n", "\n")
                .split("\n\n")
            {
                let get = |k: &str| part.lines().find_map(|l| l.strip_prefix(k));
                let Some(name) = get("Path = ") else { continue };
                if ["Symbolic Link = ", "Hard Link = ", "Reparse Point = "]
                    .iter()
                    .any(|k| get(k).is_some_and(|v| !v.is_empty()))
                    || get("Attributes = ").is_some_and(|s| s.contains("lrwx"))
                {
                    return Err(unsafe_path());
                }
                let rel = name.trim_end_matches(['/', '\\']);
                checked(dst, rel).map_err(|e| file_error(rel, e))?;
                if get("Folder = ") == Some("+")
                    || get("Attributes = ").is_some_and(|s| s.starts_with('D'))
                {
                    continue;
                }
                let mut child = cmd()
                    .args(["x", "-so", "-spd", "-y", "--"])
                    .arg(path)
                    .arg(name)
                    .stdout(std::process::Stdio::piped())
                    .spawn()?;
                let r = entry(
                    dst,
                    name,
                    false,
                    &mut child.stdout.take().ok_or_else(invalid)?,
                    &mut budget,
                );
                if r.is_err() {
                    let _ = child.kill();
                }
                let status = child.wait()?;
                r?;
                if !status.success() {
                    return Err(archive("RAR 解压失败"));
                }
            }
        }
        _ => return Err(archive("仅支持 zip、7z、rar")),
    }
    Ok(())
}
pub(super) fn named(path: &str, c: &ModComponent) -> bool {
    path.split('/')
        .any(|part| part.eq_ignore_ascii_case(c.folder_name.trim_start_matches('.')))
}
pub(super) fn zh_dictionary(path: &str) -> bool {
    re!(r"(?i)(?:^|/)(?:zh(?:[-_][a-z]+)?\.json|i18n/zh/[^/]+\.json)$").is_match(path)
}
pub(super) fn chinese_default(path: &Path) -> bool {
    if !path
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("default.json"))
        || !path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|s| s.eq_ignore_ascii_case("i18n"))
    {
        return false;
    }
    let Ok(Value::Object(v)) = jsonc::read(path) else {
        return false;
    };
    !v.is_empty()
        && v.values()
            .filter_map(Value::as_str)
            .filter(|s| re!("[一-鿿]").is_match(s))
            .count()
            * 10
            >= v.len() * 3
}
/// 用新包整个替换旧组件目录时，旧目录里哪些中文真的会丢（返回旧目录的相对路径）。
/// 扫描阶段的 `cjk_visible_json` / `cn_default_json` 只是候选，这里拿新包逐文件比对：
/// - 新包同路径文件也有可见中文 → 作者自己带了中文，不算丢；
/// - 运行数据白名单会原样保留（`installer::runtime_data_file`，且新包没有同名文件）→ 不算丢；
/// - 旧 `i18n/default.json` 是中文：新包没有 default.json（安装时沿用旧的）、新包也是中文，
///   或新包是英文且策略不是 `keep_new`（安装时并入 zh.json，见 `installer::preserve`）→ 不算丢；
/// - 其余（新包同路径没有中文、或被删掉）→ 算丢。
pub(super) fn direct_cn_loss(old: &Path, new: &Path, strategy: &str) -> AppResult<Vec<String>> {
    if !long_path(old).is_dir() {
        return Ok(vec![]);
    }
    let rel = |root: &Path, p: &Path| -> AppResult<String> {
        Ok(txt(p.strip_prefix(root).map_err(|_| invalid())?).replace('\\', "/"))
    };
    let mut fresh = HashMap::new();
    for p in files(new)? {
        fresh.insert(rel(new, &p)?.to_ascii_lowercase(), p);
    }
    let mut lost = vec![];
    for p in files(old)? {
        let r = rel(old, &p)?;
        let lower = r.to_ascii_lowercase();
        let counterpart = fresh.get(&lower);
        if lower == "i18n/default.json" {
            if chinese_default(&p)
                && strategy == "keep_new"
                && counterpart.is_some_and(|n| !chinese_default(n))
            {
                lost.push(r);
            }
            continue;
        }
        if !scanner::direct_cn_candidate(&lower, long_path(&p).metadata()?.len())
            || !scanner::visible_cjk_file(&p)
        {
            continue;
        }
        let kept = match counterpart {
            Some(n) => scanner::visible_cjk_file(n),
            None => installer::runtime_data_file(&r),
        };
        if !kept {
            lost.push(r);
        }
    }
    Ok(lost)
}
pub(super) fn missing_dll(m: &Path) -> AppResult<bool> {
    let dir = m.parent().ok_or_else(invalid)?;
    let v = jsonc::read(m)?;
    if let Some(dll) = scanner::field(&v, "EntryDll")
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !checked(dir, dll)?.is_file() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn renamed_target<'a>(
    suites: &'a [ModSuite],
    m: &Path,
    c: &ModComponent,
) -> Option<(&'a ModSuite, &'a ModComponent)> {
    let folder = m.parent()?.file_name()?;
    let mut hits = suites
        .iter()
        .flat_map(|s| s.components.iter().map(move |v| (s, v)))
        .filter(|(_, v)| {
            folder.eq_ignore_ascii_case(v.folder_name.trim_start_matches('.'))
                || v.name.eq_ignore_ascii_case(&c.name)
        });
    let hit = hits.next()?;
    hits.next().is_none().then_some(hit)
}

pub(super) fn missing_top_level(old: &Path, new: &Path) -> AppResult<Option<String>> {
    // 旧目录顶层可能含尾随点或空格的历史名称，按本机已有名称（leaf_existing + long_path）放宽核对
    for entry in fs::read_dir(long_path(old))? {
        let entry = entry?;
        let name = txt(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_file() && name.eq_ignore_ascii_case("config.json")
            || kind.is_dir() && name.eq_ignore_ascii_case("i18n")
        {
            continue;
        }
        let dst = checked_existing(new, &name).map_err(|e| file_error(&name, e))?;
        let dst = long_path(&dst);
        if !(kind.is_dir() && dst.is_dir() || kind.is_file() && dst.is_file()) {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

fn dictionaries_only(m: &Path, paths: &[PathBuf]) -> AppResult<bool> {
    let dir = m.parent().ok_or_else(invalid)?;
    let mut dictionary = false;
    for p in paths.iter().filter(|p| p.starts_with(dir) && *p != m) {
        let r = txt(p.strip_prefix(dir).map_err(|_| invalid())?).replace('\\', "/");
        if !r.to_lowercase().starts_with("i18n/") && !zh_dictionary(&r) {
            return Ok(false);
        }
        dictionary = true;
    }
    Ok(dictionary)
}
pub(super) fn owner<'a>(item: &'a StagingItem, path: &str) -> Option<&'a str> {
    item.manifests_found
        .iter()
        .filter_map(|m| {
            Path::new(path)
                .starts_with(Path::new(m).parent()?)
                .then_some(m.as_str())
        })
        .max_by_key(|m| m.len())
}
pub fn order(role: &str) -> i64 {
    match role {
        "base_update" | "mixed_bundle" => 0,
        "standalone_translation" => 1,
        "overlay_translation" => 2,
        "new_mod" | "portraiture_pack" => 3,
        _ => 4,
    }
}
impl Engine {
    pub fn stage_dir(&self, k: &str) -> AppResult<PathBuf> {
        checked(&self.root, &format!("staging/{}/files", leaf(k)?))
    }
    pub fn stage(
        &mut self,
        path: &Path,
        cat: Option<String>,
        target: Option<String>,
    ) -> AppResult<StagingItem> {
        let key = format!(
            "path:{}:{}:{}",
            txt(path),
            stamp(path)?,
            path.metadata()?.len()
        );
        self.stage_source(path, cat, target, None, &key)
    }
    pub(super) fn staged_source(&self, key: &str) -> AppResult<Option<StagingItem>> {
        let Some(stage) = self.db.get::<String>("staging_sources", key)? else {
            return Ok(None);
        };
        Ok(self
            .db
            .get::<StagingItem>("staging_items", &stage)?
            .filter(|i| {
                i.status != "installed" && self.stage_dir(&stage).is_ok_and(|d| d.is_dir())
            }))
    }
    pub(super) fn stage_source(
        &mut self,
        path: &Path,
        cat: Option<String>,
        target: Option<String>,
        intent: Option<&nexus_bundle::Intent>,
        key: &str,
    ) -> AppResult<StagingItem> {
        self.stage_source_with_suites(path, cat, target.into_iter().collect(), intent, key)
    }
    pub(super) fn stage_source_with_suites(
        &mut self,
        path: &Path,
        cat: Option<String>,
        suite_keys: Vec<String>,
        intent: Option<&nexus_bundle::Intent>,
        key: &str,
    ) -> AppResult<StagingItem> {
        if let Some(mut item) = self.staged_source(key)? {
            let mut changed = false;
            if item.source_key.is_none() {
                item.source_key = Some(key.to_owned());
                changed = true;
            }
            for sk in suite_keys {
                if !sk.is_empty() && !item.linked_suite_keys.contains(&sk) {
                    item.linked_suite_keys.push(sk);
                    changed = true;
                }
            }
            if changed {
                self.db.put("staging_items", &item.stage_id, &item)?;
            }
            return Ok(item);
        }
        self.stage_archive_with_suites(path, cat, suite_keys, intent, key)
    }
    pub(super) fn stage_archive_with_suites(
        &mut self,
        path: &Path,
        cat: Option<String>,
        mut suite_keys: Vec<String>,
        intent: Option<&nexus_bundle::Intent>,
        source: &str,
    ) -> AppResult<StagingItem> {
        if !path.is_absolute() || !path.is_file() {
            return Err(invalid());
        }
        // 根据来源键补齐所有绑定该来源的汉化配对套件键，避免合集包只记录第一个模组
        if let Some((src_type, src_id, _)) = update_flow::parse_source_key(source) {
            for p in self.list_pairings()? {
                if p.source_type == src_type
                    && p.source_id == src_id
                    && !suite_keys.contains(&p.suite_key)
                {
                    suite_keys.push(p.suite_key);
                }
            }
        }
        suite_keys.retain(|k| !k.is_empty());
        let mut deduped_keys = vec![];
        for k in suite_keys {
            if !deduped_keys.contains(&k) {
                deduped_keys.push(k);
            }
        }
        let stage_id = id();
        let tmp = tempfile::tempdir_in(self.root.join("staging"))?;
        let dir = tmp.path().join("files");
        extract(path, &dir, &self.cfg.public.seven_zip_path)?;
        let initial_target = (deduped_keys.len() == 1).then(|| deduped_keys[0].clone());
        let mut item = StagingItem {
            stage_id: stage_id.clone(),
            filename: txt(path.file_name().ok_or_else(invalid)?),
            source_path: txt(path),
            size_bytes: path.metadata()?.len(),
            matched_suite_key: initial_target,
            source_key: Some(source.to_owned()),
            linked_suite_keys: deduped_keys,
            ..Default::default()
        };
        let mut ids = HashSet::new();
        let mut standalone = false;
        let mut fresh = 0;
        let default_cat = self.cfg.public.default_new_mod_category.clone();
        let strategy = self.cfg.public.default_i18n_strategy.clone();
        let root = self.mods().to_owned();
        let suites = self.lib()?.suites.clone();
        let paths = files(&dir)?;
        let mut incomplete = 0;
        let mut direct = false;
        let mut review = None;
        for file in &paths {
            let rel = txt(file.strip_prefix(&dir).map_err(|_| invalid())?).replace('\\', "/");
            if file
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("manifest.json"))
            {
                let c = scanner::manifest(file)?;
                standalone |= scanner::standalone(&c);
                item.detected_version
                    .get_or_insert(c.installed_version.clone());
                let missing = missing_dll(file)?;
                let target = suites
                    .iter()
                    .find_map(|s| {
                        s.components
                            .iter()
                            .find(|v| v.unique_id.eq_ignore_ascii_case(&c.unique_id))
                            .map(|v| (s, v))
                    })
                    .or_else(|| missing.then(|| renamed_target(&suites, file, &c)).flatten());
                if let Some((s, v)) = target {
                    let partial = missing || dictionaries_only(file, &paths)?;
                    if partial {
                        incomplete += 1;
                    } else if !deps::newer(&c.installed_version, &v.installed_version) {
                        let old = checked_existing(&root, &v.rel_path)?;
                        let new = file.parent().ok_or_else(invalid)?;
                        if c.installed_version == v.installed_version
                            && paths.len() == 2
                            && long_path(&old.join("content.json")).is_file()
                            && new.join("content.json").is_file()
                        {
                            direct = true;
                        } else if let Some(name) = missing_top_level(&old, new)? {
                            review =
                                Some(format!("新包缺少原组件的 {name}，请核对是否为直改覆盖包"));
                        }
                    }
                    ids.insert(s.suite_key.clone());
                    // 覆盖式（只有词典、缺 DLL）照旧按套件风险拦；整包替换要看新包是否真的会冲掉中文。
                    item.direct_cn_warning |= s.direct_cn_risk
                        && (partial || {
                            let old = checked_existing(&root, &v.rel_path)?;
                            let new = file.parent().ok_or_else(invalid)?;
                            direct_cn_loss(&old, new, &strategy)
                                .map_or(true, |lost| !lost.is_empty())
                        });
                    item.target_dirs.push(v.rel_path.clone());
                } else if missing {
                    review = Some("声明了 EntryDll 但包内缺少该文件，无法唯一匹配已装组件".into());
                } else {
                    fresh += 1
                }
                item.manifests_found.push(rel)
            } else if zh_dictionary(&rel) || chinese_default(file) {
                item.zh_files_found.push(rel)
            }
        }
        let portraiture_detected =
            if item.manifests_found.is_empty() && item.zh_files_found.is_empty() {
                let npc_cards = self
                    .ensure_npc_cache()
                    .map(|(cache, _)| cache.cards.clone())
                    .unwrap_or_default();
                let known_npcs = portraiture_hd::KnownNpcIndex::build(npc_cards.iter(), &[]);
                portraiture_hd::analyze_staged_portraiture_pack(
                    &item.filename,
                    &dir,
                    &paths,
                    &root,
                    &suites,
                    &known_npcs,
                )
            } else {
                None
            };

        if item.manifests_found.is_empty()
            && item.zh_files_found.is_empty()
            && portraiture_detected.is_none()
        {
            item.conflict_note = Some("未发现 manifest 或中文词典".into())
        }
        if item.manifests_found.len() == 1 {
            item.nested_flattened = item.manifests_found[0].matches('/').count() > 1
        }
        if ids.len() == 1 && item.matched_suite_key.is_none() {
            item.matched_suite_key = ids.iter().next().cloned()
        }
        if item.matched_suite_key.is_none() && !item.zh_files_found.is_empty() {
            let mut hits = suites.iter().filter(|s| {
                s.components
                    .iter()
                    .any(|c| item.zh_files_found.iter().any(|path| named(path, c)))
            });
            if let (Some(s), None) = (hits.next(), hits.next()) {
                item.matched_suite_key = Some(s.suite_key.clone())
            }
        }
        let outside = item
            .zh_files_found
            .iter()
            .filter(|p| owner(&item, p).is_none())
            .count();
        item.role = if direct {
            "overlay_translation"
        } else if incomplete > 0 {
            if incomplete == item.manifests_found.len() && !item.zh_files_found.is_empty() {
                "overlay_translation"
            } else {
                item.conflict_note = Some("组件缺少 EntryDll 或仅含语言文件，请核对压缩包".into());
                "unknown"
            }
        } else if !item.manifests_found.is_empty() && outside > 0 {
            item.conflict_note = Some(format!("含 {outside} 个覆盖汉化文件"));
            "mixed_bundle"
        } else if item.manifests_found.is_empty() {
            if let Some(pp) = portraiture_detected {
                item.target_dirs = pp
                    .folders
                    .iter()
                    .filter(|f| f.selected)
                    .map(|f| format!("{}/Portraits/{}", pp.portraiture_rel_path, f.target_folder))
                    .collect();
                item.portraiture_pack = Some(pp);
                "portraiture_pack"
            } else if item.zh_files_found.is_empty() {
                "unknown"
            } else {
                "overlay_translation"
            }
        } else if ids.len() > 1 || !ids.is_empty() && fresh > 0 {
            "mixed_bundle"
        } else if standalone {
            "standalone_translation"
        } else if ids.is_empty() {
            "new_mod"
        } else {
            "base_update"
        }
        .into();
        let suggested = if item.filename.to_lowercase().contains("farm") {
            "[1]农场地图".into()
        } else {
            default_cat
        };
        item.target_category = Some(cat.unwrap_or(suggested));
        // 检测多目标汉化合集包并逐子目录独立匹配，避免单个未装模组拖垮整包
        let multi_collection = intent.is_none()
            && incomplete == 0
            && !direct
            && update_flow::is_multi_target_collection(&item, &suites);
        if multi_collection {
            update_flow::populate_collection_sub_targets(&mut item, &dir, &root, &suites)?;
            if let Some(reason) = review {
                // 仅对存在缺顶层文件等结构警告的非多目标冲突保留提示
                if item.sub_targets.iter().any(|st| st.selected)
                    && item.status == "ready"
                    && !item.manifests_found.is_empty()
                {
                    let _ = reason;
                }
            }
        } else {
            if let Some(intent) = intent {
                self.describe_bundle(&mut item, intent)?;
            } else {
                self.describe(&mut item)?;
            }
            self.validate_dictionaries(&mut item, &dir);
            if let Some(reason) = review {
                item.status = "needs_review".into();
                item.conflict_note = Some(reason);
            }
        }
        let published = checked(&self.root, &format!("staging/{stage_id}"))?;
        fs::rename(tmp.path(), &published)?;
        if let Err(error) = self.db.transaction(|| {
            self.db.put("staging_items", &stage_id, &item)?;
            self.db.put("staging_sources", source, &stage_id)?;
            if let Some(intent) = intent {
                self.db.put("nexus_bundle_stages", &stage_id, intent)?;
                intent.consume_pending(&self.db)?;
            }
            Ok(())
        }) {
            fs::remove_dir_all(long_path(&published))?;
            return Err(error);
        }
        self.emit(
            "staging_updated",
            &stage_id,
            1,
            1,
            "已加入暂存区",
            Some(json!(item)),
        );
        Ok(item)
    }
    pub(super) fn validate_dictionaries(&mut self, item: &mut StagingItem, dir: &Path) {
        if !item.sub_targets.is_empty() {
            return;
        }
        if item.status == "ready" && !item.zh_files_found.is_empty() {
            if let Err(error) = self.dictionary_targets(item, dir) {
                item.status = "needs_review".into();
                item.conflict_note = Some(error.message);
            }
        }
    }
    pub(super) fn describe(&mut self, i: &mut StagingItem) -> AppResult<()> {
        if !i.sub_targets.is_empty() {
            if let Some(c) = &i.target_category {
                ops::category(self.mods(), c)?;
            }
            let suites = self.lib()?.suites.clone();
            update_flow::refresh_collection_summary(i, &suites);
            return Ok(());
        }
        i.order_index = order(&i.role);
        if let Some(c) = &i.target_category {
            ops::category(self.mods(), c)?;
        }
        if let Some(k) = &i.matched_suite_key {
            let s = self.suite(k)?;
            i.matched_suite_name = Some(s.display_name);
            // 整包替换的组件已在暂存时逐文件核对过；只有覆盖式汉化（含混合包里的外挂词典）才按套件风险拦。
            let overlay = i.role == "overlay_translation"
                || i.zh_files_found.iter().any(|p| owner(i, p).is_none());
            if overlay {
                i.direct_cn_warning |= s.direct_cn_risk;
            }
            if i.role == "overlay_translation" {
                i.target_dirs = s.components.into_iter().map(|c| c.rel_path).collect()
            }
        }
        let portraiture_unready = i.role == "portraiture_pack"
            && !i.portraiture_pack.as_ref().is_some_and(|pp| {
                pp.confirmed
                    && (pp.portraiture_installed || pp.allow_without_portraiture)
                    && pp.folders.iter().any(|f| f.selected)
            });
        i.status = if i.order_index == 4
            || portraiture_unready
            || matches!(i.role.as_str(), "overlay_translation" | "base_update")
                && i.matched_suite_key.is_none()
        {
            "needs_review"
        } else {
            "ready"
        }
        .into();
        Ok(())
    }
    pub fn stage_archive_paths(&mut self, p: StagePathsRequest) -> AppResult<Vec<StagingItem>> {
        let mut out = vec![];
        let mut first_error = None;
        for path in p.paths {
            if let Some(item) = self.try_archive(
                Path::new(&path),
                p.default_category.clone(),
                Some(&mut first_error),
            )? {
                if !out
                    .iter()
                    .any(|i: &StagingItem| i.stage_id == item.stage_id)
                {
                    out.push(item)
                }
            }
        }
        if out.is_empty() {
            if let Some(error) = first_error {
                return Err(error);
            }
        }
        Ok(out)
    }
    fn try_archive(
        &mut self,
        path: &Path,
        cat: Option<String>,
        manual_error: Option<&mut Option<AppError>>,
    ) -> AppResult<Option<StagingItem>> {
        let key = format!("staging_failed:{}", txt(path));
        let time = stamp(path).ok();
        if manual_error.is_none() && time.is_some() && self.db.get::<String>("meta", &key)? == time
        {
            return Ok(None);
        }
        match self.stage(path, cat, None) {
            Ok(item) => {
                self.db.0.execute("DELETE FROM meta WHERE id=?", [key])?;
                Ok(Some(item))
            }
            Err(e) => {
                self.emit(
                    "staging_updated",
                    "",
                    0,
                    1,
                    &e.message,
                    Some(json!({"filename":path.file_name().map(txt),"error":e.error})),
                );
                if let Some(stamp) = time {
                    self.db.put("meta", &key, &stamp)?;
                }
                if let Some(first) = manual_error {
                    first.get_or_insert(e);
                }
                Ok(None)
            }
        }
    }
    pub fn scan_downloads_folder(&mut self, p: ScanFolderRequest) -> AppResult<Vec<StagingItem>> {
        let dir = p
            .folder
            .unwrap_or_else(|| self.cfg.public.downloads_dir.clone());
        let existing = self.db.all::<StagingItem>("staging_items")?;
        let mut items = vec![];
        for entry in fs::read_dir(dir)? {
            let e = match entry {
                Ok(e) => e,
                Err(err) => {
                    self.emit("staging_updated", "", 0, 1, &err.to_string(), None);
                    continue;
                }
            };
            let path = e.path();
            if matches!(ext(&path).as_str(), "zip" | "7z" | "rar")
                && e.file_type().is_ok_and(|t| t.is_file())
                && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| {
                    t.elapsed().unwrap_or_default().as_secs() <= p.days.saturating_mul(86400)
                })
                && !existing.iter().any(|s| s.source_path == txt(&path))
            {
                if let Some(item) = self.try_archive(&path, None, None)? {
                    items.push(item)
                }
            }
        }
        Ok(items)
    }
    pub fn list_staging(&self) -> AppResult<StagingListResponse> {
        Ok(StagingListResponse {
            watch_dir: self.cfg.public.downloads_dir.clone(),
            watch_enabled: self.cfg.public.watch_downloads,
            items: self.db.all("staging_items")?,
        })
    }
    pub fn update_staging_item(&mut self, p: UpdateStagingRequest) -> AppResult<StagingItem> {
        let mut i: StagingItem = self.db.need("staging_items", &p.stage_id)?;
        if i.status == "installed" {
            return Ok(i);
        }
        if let Some(v) = p.role {
            i.role = v
        }
        if let Some(v) = p.matched_suite_key {
            i.matched_suite_key = (!v.is_empty()).then_some(v);
            i.matched_suite_name = None
        }
        if p.target_category.is_some() {
            i.target_category = p.target_category
        }
        if let Some(ref mut pp) = i.portraiture_pack {
            // 实时刷新本机 Portraiture 安装与启用状态（支持玩家先装好前置再回来直接点确认）
            let suites_now = self.lib()?.suites.clone();
            let fw_now = portraiture_hd::detect_framework_state(self.mods(), &suites_now);
            if fw_now.portraiture_installed {
                pp.portraiture_installed = true;
                pp.portraiture_enabled = fw_now.portraiture_enabled;
                if let Some(rel) = fw_now.portraiture_rel_path {
                    pp.portraiture_rel_path = rel;
                }
            }
            if let Some(allow) = p.allow_without_portraiture {
                pp.allow_without_portraiture = allow;
            }
            if let Some(ref sels) = p.portraiture_folder_selections {
                for f in &mut pp.folders {
                    if let Some(&sel) = sels.get(&f.sub_id) {
                        f.selected = sel;
                    }
                }
            }
            if let Some(ref names) = p.portraiture_folder_names {
                for f in &mut pp.folders {
                    if let Some(raw_name) = names.get(&f.sub_id) {
                        let cleaned = leaf(raw_name.trim_end_matches(['.', ' ']))?;
                        if matches!(
                            cleaned.to_ascii_lowercase().as_str(),
                            "vanilla" | "hdp" | "none"
                        ) {
                            return Err(AppError::invalid(
                                "Portraiture 目标文件夹名不能使用保留名 Vanilla / HDP / none",
                            ));
                        }
                        f.target_folder = cleaned.to_owned();
                    }
                }
            }
            let mut seen_selected = HashSet::new();
            for f in &mut pp.folders {
                let target_rel =
                    format!("{}/Portraits/{}", pp.portraiture_rel_path, f.target_folder);
                f.already_exists = checked_existing(self.mods(), &target_rel)
                    .is_ok_and(|path| long_path(&path).exists());
                if f.selected && !seen_selected.insert(f.target_folder.to_ascii_lowercase()) {
                    return Err(AppError::invalid("同一立绘包勾选的多个目标文件夹不能重名"));
                }
            }
            if let Some(confirm) = p.confirm_portraiture_pack {
                pp.confirmed = confirm;
            }
            i.target_dirs = pp
                .folders
                .iter()
                .filter(|f| f.selected)
                .map(|f| format!("{}/Portraits/{}", pp.portraiture_rel_path, f.target_folder))
                .collect();
        }
        if !i.sub_targets.is_empty()
            && (p.sub_target_overrides.is_some() || p.sub_target_selections.is_some())
        {
            let dir = self.stage_dir(&p.stage_id)?;
            let mods_root = self.mods().to_owned();
            let suites = self.lib()?.suites.clone();
            update_flow::apply_sub_target_updates(
                &mut i,
                &dir,
                &mods_root,
                &suites,
                p.sub_target_overrides.as_ref(),
                p.sub_target_selections.as_ref(),
            )?;
        }
        self.describe(&mut i)?;
        self.validate_dictionaries(&mut i, &self.stage_dir(&p.stage_id)?);
        self.db.put("staging_items", &p.stage_id, &i)?;
        Ok(i)
    }
    pub fn remove_staging_item(&self, p: StageIdPayload) -> AppResult<SimpleOk> {
        let item: StagingItem = self.db.need("staging_items", &p.stage_id)?;
        let dir = self.stage_dir(&p.stage_id)?;
        if let Err(e) = fs::remove_dir_all(long_path(dir.parent().ok_or_else(invalid)?)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e.into());
            }
        }
        let source = Path::new(&item.source_path);
        if source.parent() == Some(self.root.join("staging").as_path()) && source.is_file() {
            fs::remove_file(checked(
                &self.root,
                &format!("staging/{}", txt(source.file_name().ok_or_else(invalid)?)),
            )?)?;
        }
        self.db.0.execute(
            "DELETE FROM staging_sources WHERE body=?",
            [serde_json::to_string(&p.stage_id)?],
        )?;
        self.db
            .0
            .execute("DELETE FROM nexus_bundle_stages WHERE id=?", [&p.stage_id])?;
        self.db.del("staging_items", &p.stage_id)
    }
}
