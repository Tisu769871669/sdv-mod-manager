//! 缺前置一键装：用 smapi.io 模组数据库把 UniqueID 解析成准确的模组和下载来源，
//! 再用 Nexus GraphQL 的 modRequirements 把前置的前置递归算进来。
use super::*;
use futures_util::{stream, StreamExt};
use scanner::field;

/// SMAPI 本体不装在 Mods 目录里，不能当作前置模组下载。
const SMAPI_NEXUS_ID: &str = "2400";
const MAX_DEPTH: u64 = 3;

fn text(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// 用 smapi.io `/api/v3.0/mods` 的单行结果填充前置条目（纯函数，供测试使用录制的响应）。
pub(super) fn apply_smapi(item: &mut MissingDepItem, row: &Value) {
    let m = field(row, "metadata");
    let known = field(m, "id").as_array().is_some_and(|ids| !ids.is_empty())
        || field(m, "name").is_string();
    if !known {
        item.found = false;
        item.not_found_reason = Some(format!(
            "smapi.io 的模组数据库里没有「{}」这个 ID：可能是作者没登记、模组太新，或者需要它的模组把 ID 写错了。",
            item.unique_id.as_deref().unwrap_or(&item.name)
        ));
        return;
    }
    if let Some(name) = text(field(m, "name")) {
        item.name = name;
    }
    item.compat_status = compat::normalize(field(m, "compatibilityStatus").as_str()).into();
    item.latest_version = text(field(field(m, "main"), "version"));
    let nexus = field(m, "nexusID")
        .as_i64()
        .map(|n| n.to_string())
        .or_else(|| text(field(m, "nexusID")));
    item.github_repo = text(field(m, "gitHubRepo"));
    let custom = text(field(m, "customUrl"))
        .or_else(|| text(field(field(m, "main"), "url")).filter(|u| !u.contains("nexusmods.com")));
    if let Some(n) = nexus {
        item.source = Some("nexus".into());
        item.page_url = Some(nexus_client::page(&n));
        item.nexus_mod_id = Some(n);
    } else if let Some(repo) = &item.github_repo {
        item.source = Some("github".into());
        item.page_url = Some(format!("https://github.com/{repo}/releases"));
    } else if let Some(url) = custom.filter(|u| u.starts_with("https://")) {
        item.source = Some("other".into());
        item.page_url = Some(url);
    }
    item.found = item.source.is_some();
    if !item.found {
        item.not_found_reason =
            Some("smapi.io 有这个模组的记录，但没有登记下载地址，只能手动搜索。".into());
    }
}

/// 解析一轮 Nexus GraphQL（`m<id>` 模组信息 + `f<id>` 文件列表）的结果。
pub(super) fn apply_nexus(item: &mut MissingDepItem, data: &Value) -> Vec<(String, String)> {
    let Some(n) = item.nexus_mod_id.clone() else {
        return vec![];
    };
    let m = &data[format!("m{n}")]["nodes"][0];
    if m.is_object() {
        if item.reason == "transitive" || item.name.is_empty() {
            if let Some(name) = text(&m["name"]) {
                item.name = name
            }
        }
        if item.latest_version.is_none() {
            item.latest_version = text(&m["version"]);
        }
    }
    if let Some(rows) = nexus_client::file_rows(&data[format!("f{n}")]) {
        let active: Vec<_> = rows
            .iter()
            .filter(|f| changelog::relevant(f))
            .cloned()
            .collect();
        if let Some(f) = nexus_client::newest_file(&active, None) {
            item.file_id = nexus_client::int(&f["fileId"]);
            item.file_name = text(&f["name"]);
            item.latest_version = text(&f["version"]).or(item.latest_version.take());
            item.direct_file_url = item.file_id.map(|id| nexus_client::direct(&n, id));
        }
    }
    m["modRequirements"]["nexusRequirements"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["externalRequirement"] != true)
        .filter_map(|r| {
            let id = nexus_client::int(&r["modId"])?.to_string();
            (id != SMAPI_NEXUS_ID && id != n).then(|| (id, text(&r["modName"]).unwrap_or_default()))
        })
        .collect()
}

fn lookup_query(ids: &[String]) -> AppResult<String> {
    let mut q = String::new();
    for n in ids {
        q.push_str(&format!(
            " m{n}: {}",
            nexus_client::by_id(
                n,
                "modId name version modRequirements{nexusRequirements{nodes{modId modName externalRequirement}}}"
            )?
        ));
        q.push_str(&format!(
            r#" f{n}: modFiles(gameId:"1303",modId:"{n}"){{fileId name version category date}}"#
        ));
    }
    Ok(q)
}

/// 递归补齐前置的前置，按 Nexus ID 与 UniqueID 去重；已安装的跳过。
pub(super) fn expand(
    items: &mut Vec<MissingDepItem>,
    installed_nexus: &HashSet<String>,
    mut fetch: impl FnMut(&[String]) -> AppResult<Value>,
    errors: &mut Vec<String>,
) {
    let mut queried = HashSet::new();
    for _ in 0..=MAX_DEPTH {
        let ids: Vec<String> = items
            .iter()
            .filter_map(|i| i.nexus_mod_id.clone())
            .filter(|n| queried.insert(n.clone()))
            .collect();
        if ids.is_empty() {
            break;
        }
        let mut data = Value::Null;
        for chunk in ids.chunks(15) {
            match fetch(chunk) {
                Ok(Value::Object(rows)) => {
                    if !data.is_object() {
                        data = json!({});
                    }
                    data.as_object_mut().unwrap().extend(rows)
                }
                Ok(_) => {}
                Err(e) => errors.push(format!("Nexus 查询失败：{}", e.message)),
            }
        }
        let mut added = vec![];
        for idx in 0..items.len() {
            if !items[idx]
                .nexus_mod_id
                .as_ref()
                .is_some_and(|n| ids.contains(n))
            {
                continue;
            }
            let parent_name = items[idx].name.clone();
            let parent_key = items[idx].key.clone();
            let depth = items[idx].depth + 1;
            for (id, name) in apply_nexus(&mut items[idx], &data) {
                if installed_nexus.contains(&id) || depth > MAX_DEPTH {
                    continue;
                }
                let existing = items
                    .iter_mut()
                    .chain(added.iter_mut())
                    .find(|i: &&mut MissingDepItem| i.nexus_mod_id.as_deref() == Some(&id));
                if let Some(other) = existing {
                    if !other.required_by.contains(&parent_name) {
                        other.required_by.push(parent_name.clone())
                    }
                    continue;
                }
                added.push(MissingDepItem {
                    key: format!("nexus:{id}"),
                    name,
                    reason: "transitive".into(),
                    required_by: vec![parent_name.clone()],
                    required_by_keys: vec![parent_key.clone()],
                    depth,
                    found: true,
                    source: Some("nexus".into()),
                    page_url: Some(nexus_client::page(&id)),
                    nexus_mod_id: Some(id),
                    compat_status: "unknown".into(),
                    ..Default::default()
                });
            }
        }
        items.extend(added);
    }
}

impl Engine {
    pub fn resolve_missing_deps(&mut self) -> AppResult<MissingDepsResponse> {
        let l = self.lib()?;
        let versions = l.versions.clone();
        let suites = l.suites.clone();
        let issues = l.graph.issues.clone();
        let nodes: HashMap<String, DepGraphNode> = l
            .graph
            .nodes
            .iter()
            .map(|n| (n.id.to_lowercase(), n.clone()))
            .collect();
        let mut items: Vec<MissingDepItem> = vec![];
        for i in issues
            .iter()
            .filter(|i| matches!(i.issue_type.as_str(), "missing_required" | "outdated_dep"))
        {
            let Some(uid) = &i.target_id else { continue };
            let key = uid.to_lowercase();
            let minimum = suites
                .iter()
                .flat_map(|s| &s.components)
                .flat_map(|c| &c.dependencies)
                .filter(|d| d.unique_id.eq_ignore_ascii_case(uid))
                .filter_map(|d| d.minimum_version.clone())
                .reduce(|a, b| if deps::newer(&b, &a) { b } else { a });
            let item = match items.iter_mut().find(|x| x.key == key) {
                Some(x) => x,
                None => {
                    let node = nodes.get(&key).filter(|n| n.installed);
                    items.push(MissingDepItem {
                        key: key.clone(),
                        unique_id: Some(uid.clone()),
                        name: node.map(|n| n.display_name.clone()).unwrap_or(uid.clone()),
                        reason: if i.issue_type == "outdated_dep" {
                            "outdated"
                        } else {
                            "missing"
                        }
                        .into(),
                        minimum_version: minimum,
                        installed_version: node.and_then(|n| n.version.clone()),
                        installed_suite_key: node.and_then(|n| n.suite_key.clone()),
                        compat_status: "unknown".into(),
                        ..Default::default()
                    });
                    items.last_mut().unwrap()
                }
            };
            if !item.required_by.contains(&i.mod_name) {
                item.required_by.push(i.mod_name.clone());
            }
            if let Some(k) = &i.suite_key {
                if !item.required_by_keys.contains(k) {
                    item.required_by_keys.push(k.clone())
                }
            }
        }
        let mut errors = vec![];
        if !items.is_empty() {
            let mods: Vec<Value> = items
                .iter()
                .map(|i| {
                    json!({"Id": i.unique_id, "InstalledVersion": i.installed_version, "UpdateKeys": []})
                })
                .collect();
            let h = &self.http;
            let bodies: Vec<Value> = mods
                .chunks(100)
                .map(|batch| json!({"Mods":batch,"GameVersion":versions.0,"ApiVersion":versions.1,"IncludeExtendedMetadata":true}))
                .collect();
            let rows = self.network(
                stream::iter(bodies.iter().map(|body| async move {
                    Ok::<_, AppError>(
                        h.post("https://smapi.io/api/v3.0/mods")
                            .json(body)
                            .send_checked()
                            .await?
                            .error_for_status()?
                            .json::<Vec<Value>>()
                            .await?,
                    )
                }))
                .buffer_unordered(3)
                .collect::<Vec<_>>(),
            );
            let mut by_id = HashMap::new();
            for chunk in rows {
                match chunk {
                    Ok(batch) => {
                        for row in batch {
                            if let Some(id) = field(&row, "id").as_str() {
                                by_id.insert(id.to_lowercase(), row);
                            }
                        }
                    }
                    Err(e) => errors.push(format!("smapi.io 查询失败：{}", e.message)),
                }
            }
            for item in &mut items {
                match by_id.get(&item.key) {
                    Some(row) => apply_smapi(item, row),
                    None => {
                        item.not_found_reason = Some(if errors.is_empty() {
                            "smapi.io 没有返回这个模组的信息。".into()
                        } else {
                            "暂时连不上 smapi.io，查不到这个前置，请稍后再试或手动搜索。".into()
                        })
                    }
                }
            }
            let installed_nexus: HashSet<String> = suites
                .iter()
                .filter_map(|s| s.nexus_mod_id.clone())
                .collect();
            let h = &self.http;
            let session = &*self;
            expand(
                &mut items,
                &installed_nexus,
                |ids| session.network(nexus_client::graphql(h, lookup_query(ids)?)),
                &mut errors,
            );
        }
        let premium = self.cfg.public.nexus_account_mode == "premium";
        for i in &mut items {
            i.can_auto_install = i.found
                && (i.source.as_deref() == Some("github")
                    || premium && i.source.as_deref() == Some("nexus") && i.file_id.is_some());
        }
        items.sort_by(|a, b| {
            b.found
                .cmp(&a.found)
                .then(a.depth.cmp(&b.depth))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(MissingDepsResponse {
            total: items.len() as _,
            installable: items.iter().filter(|i| i.found).count() as _,
            not_found: items.iter().filter(|i| !i.found).count() as _,
            items,
            nexus_account_mode: self.cfg.public.nexus_account_mode.clone(),
            nxm_registered: nxm::registered(),
            errors,
        })
    }

    /// 从 GitHub 发布页下载前置并放进暂存区（先不装）。`unique_id` 已知时先核对压缩包里的 manifest，
    /// 对不上（多模组仓库的最新发布是别的模组）就删掉暂存并返回给玩家看的原因。
    fn stage_github_dep(
        &mut self,
        repo: &str,
        category: &str,
        unique_id: Option<&str>,
    ) -> AppResult<Result<StagingItem, String>> {
        let (_, asset) = self.network(github_client::release(
            &self.http,
            &self.cfg.github_token,
            repo,
        ))?;
        let url = asset.ok_or_else(|| AppError::invalid("GitHub 发布页没有唯一的 ZIP 安装包"))?;
        let key = format!("github:{url}");
        let item = match self.staged_source(&key)? {
            Some(i) => i,
            None => {
                let path = self.network(github_client::download(
                    &self.downloads,
                    &url,
                    &self.root.join("staging"),
                ))?;
                self.stage_source(&path, Some(category.into()), None, None, &key)
                    .inspect_err(|_| {
                        let _ = fs::remove_file(&path);
                    })?
            }
        };
        if let Some(uid) = unique_id {
            if let Some(reason) = self.dep_mismatch(&item, uid, repo)? {
                let _ = self.remove_staging_item(StageIdPayload {
                    stage_id: item.stage_id.clone(),
                });
                return Ok(Err(reason));
            }
        }
        Ok(Ok(item))
    }

    /// 暂存包里没有要找的 UniqueID 时返回原因。
    pub(super) fn dep_mismatch(
        &self,
        item: &StagingItem,
        unique_id: &str,
        repo: &str,
    ) -> AppResult<Option<String>> {
        let dir = self.stage_dir(&item.stage_id)?;
        let mut found = vec![];
        for rel in &item.manifests_found {
            if let Ok(c) = scanner::manifest(&checked(&dir, rel)?) {
                if c.unique_id.eq_ignore_ascii_case(unique_id) {
                    return Ok(None);
                }
                found.push(if c.name.is_empty() {
                    c.unique_id
                } else {
                    c.name
                });
            }
        }
        let inside = if found.is_empty() {
            "里面没有模组清单".to_owned()
        } else {
            format!("里面是「{}」", found.join("、"))
        };
        Ok(Some(format!(
            "GitHub 仓库 {repo} 最新发布的压缩包不是这个前置（{inside}），可能是一个仓库放了好几个模组。为免装错，已取消安装，请在发布页手动找对应的文件"
        )))
    }

    /// 缺前置一键装的第二步：已下载进暂存区的这一批前置装成一个事务；整批组装失败退回逐项装。
    /// `staged` 里每项是（在 `r.results` 里的位置，暂存项，装好后的提示）。
    pub(super) fn install_staged_deps(
        &mut self,
        staged: &[(usize, StagingItem, &'static str)],
        r: &mut InstallMissingDepsResponse,
    ) -> AppResult<()> {
        if staged.is_empty() {
            return Ok(());
        }
        let strategy = self.cfg.public.default_i18n_strategy.clone();
        let ids: Vec<String> = staged.iter().map(|(_, i, _)| i.stage_id.clone()).collect();
        let out = match self.guard() {
            Ok(()) => self.install_auto_items(ids, &strategy)?,
            Err(e) => update_flow::AutoInstallOutcome {
                failures: staged
                    .iter()
                    .map(|(_, i, _)| (i.clone(), e.clone()))
                    .collect(),
                ..Default::default()
            },
        };
        for (idx, item, ok_msg) in staged {
            let res = &mut r.results[*idx];
            if let Some((_, err)) = out
                .failures
                .iter()
                .find(|(f, _)| f.stage_id == item.stage_id)
            {
                res.status = "failed".into();
                res.message = format!("已下载到待安装，但没装上：{}", err.message);
                r.failed_count += 1;
            } else {
                res.status = "installed".into();
                res.message = (*ok_msg).into();
                r.installed_count += 1;
            }
        }
        r.job_ids = out.job_ids;
        r.job_id = r.job_ids.first().cloned().filter(|_| r.job_ids.len() == 1);
        Ok(())
    }

    /// 缺前置一键装（M8）：先把这一批前置全部下载进暂存区，再装成**一个**可整体撤销的事务。
    /// 整批组装失败（比如两个包要覆盖同一组件）时退回逐项装，返回每一项的事务，
    /// 玩家可以用 `rollback_jobs` 把这一批已装的前置一起撤掉。
    pub fn install_missing_deps(
        &mut self,
        p: InstallMissingDepsRequest,
    ) -> AppResult<InstallMissingDepsResponse> {
        if p.items.is_empty() {
            return Err(invalid());
        }
        ops::category(self.mods(), &p.target_category)?;
        let mut r = InstallMissingDepsResponse::default();
        let mut seen = HashSet::new();
        // 第一步：下载 + 暂存，不碰 Mods。
        let mut staged: Vec<(usize, StagingItem, &'static str)> = vec![];
        for t in p.items {
            if !seen.insert(t.key.clone()) {
                continue;
            }
            let mut result = MissingDepInstallResult {
                key: t.key.clone(),
                name: t.name.clone(),
                ..Default::default()
            };
            let outcome: AppResult<(&str, String, Option<String>)> = if let (Some(n), Some(f)) =
                (&t.nexus_mod_id, t.file_id)
            {
                self.install_nexus_bundle(InstallNexusBundleRequest {
                        base_mod_id: n.clone(),
                        base_file_id: f,
                        base_name: t.name.clone(),
                        translation_mod_id: None,
                        translation_file_id: None,
                        translation_name: None,
                        translation_kind: None,
                        target_category: p.target_category.clone(),
                        auto_install: false,
                        auto_save_pairing: false,
                        i18n_strategy: None,
                    })
                    .and_then(|res| {
                        if res.mode == "premium_auto" {
                            let item = res
                                .staged_items
                                .into_iter()
                                .next()
                                .ok_or_else(|| AppError::invalid("下载好了，但没找到压缩包"))?;
                            staged.push((r.results.len(), item, "已下载并装好"));
                            Ok(("staged", String::new(), None))
                        } else {
                            Ok((
                                "open_page",
                                "免费账号需要在 N 网文件页点「Mod Manager Download」，下载好会自动装进所选分类".to_owned(),
                                res.nxm_urls_to_open.into_iter().next(),
                            ))
                        }
                    })
            } else if let Some(repo) = &t.github_repo {
                let uid = (!t.key.starts_with("nexus:")).then_some(t.key.as_str());
                self.stage_github_dep(repo, &p.target_category, uid)
                    .map(|staged_or_reason| match staged_or_reason {
                        Ok(item) => {
                            staged.push((r.results.len(), item, "已从 GitHub 下载并装好"));
                            ("staged", String::new(), None)
                        }
                        Err(reason) => (
                            "open_page",
                            reason,
                            Some(format!("https://github.com/{repo}/releases")),
                        ),
                    })
            } else if let Some(n) = &t.nexus_mod_id {
                Ok((
                    "open_page",
                    "没查到主文件，请在 N 网页面手动下载".to_owned(),
                    Some(nexus_client::page(n)),
                ))
            } else {
                Err(AppError::invalid("没有可用的下载地址"))
            };
            match outcome {
                Ok((status, message, url)) => {
                    result.status = status.into();
                    result.message = message;
                    result.url = url;
                    if status == "open_page" {
                        r.pages_to_open.push(result.clone())
                    }
                }
                Err(e) => {
                    result.status = "failed".into();
                    result.message = e.message;
                    r.failed_count += 1;
                }
            }
            r.results.push(result);
        }
        // 第二步：一批装成一个事务；整批失败退回逐项。
        self.install_staged_deps(&staged, &mut r)?;
        self.invalidate_library();
        r.mode = if r.pages_to_open.is_empty() {
            "premium_auto"
        } else if r.installed_count == 0 {
            "free_nxm_guided"
        } else {
            "mixed"
        }
        .into();
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(uid: &str) -> MissingDepItem {
        MissingDepItem {
            key: uid.to_lowercase(),
            unique_id: Some(uid.into()),
            name: uid.into(),
            reason: "missing".into(),
            required_by: vec!["Some Crops".into()],
            compat_status: "unknown".into(),
            ..Default::default()
        }
    }
    fn rows() -> HashMap<String, Value> {
        let v: Vec<Value> =
            serde_json::from_str(include_str!("../../tests/fixtures/smapi_api_prereq.json"))
                .unwrap();
        v.into_iter()
            .map(|r| (r["id"].as_str().unwrap().to_lowercase(), r))
            .collect()
    }

    #[test]
    fn free_accounts_get_official_file_pages_in_order() -> AppResult<()> {
        let (_t, mut e) = crate::tests::sandbox()?;
        assert!(e
            .install_missing_deps(InstallMissingDepsRequest {
                items: vec![],
                target_category: "[1]前置".into(),
            })
            .is_err());
        let r = e.install_missing_deps(InstallMissingDepsRequest {
            target_category: "[1]前置".into(),
            items: vec![
                MissingDepTarget {
                    key: "nexus:6529".into(),
                    name: "Expanded Preconditions Utility".into(),
                    nexus_mod_id: Some("6529".into()),
                    file_id: Some(160649),
                    github_repo: None,
                },
                MissingDepTarget {
                    key: "spacechase0.jsonassets".into(),
                    name: "Json Assets".into(),
                    nexus_mod_id: Some("1720".into()),
                    file_id: Some(145905),
                    github_repo: None,
                },
                MissingDepTarget {
                    key: "x.nowhere".into(),
                    name: "Nowhere".into(),
                    ..Default::default()
                },
            ],
        })?;
        assert_eq!(r.mode, "free_nxm_guided");
        assert_eq!(r.pages_to_open.len(), 2);
        assert_eq!(r.pages_to_open[0].key, "nexus:6529");
        assert_eq!(
            r.pages_to_open[0].url.as_deref(),
            Some(nexus_client::direct("6529", 160649).as_str())
        );
        assert_eq!(r.failed_count, 1);
        assert_eq!(r.results[2].status, "failed");
        // nxm:// 回来时按所选分类暂存
        assert!(e
            .db
            .get::<Value>("pending_nexus_intents", "6529:160649")?
            .is_some_and(|v| v["target_category"] == "[1]前置"));
        Ok(())
    }

    #[test]
    fn smapi_rows_give_exact_names_and_sources() {
        let rows = rows();
        let mut ja = item("spacechase0.JsonAssets");
        let k = ja.key.clone();
        apply_smapi(&mut ja, &rows[&k]);
        assert!(ja.found);
        assert_eq!(ja.name, "Json Assets");
        assert_eq!(ja.nexus_mod_id.as_deref(), Some("1720"));
        assert_eq!(
            ja.github_repo.as_deref(),
            Some("spacechase0/StardewValleyMods")
        );
        assert_eq!(ja.source.as_deref(), Some("nexus"));
        assert_eq!(ja.compat_status, "ok");
        assert_eq!(ja.latest_version.as_deref(), Some("1.11.11"));

        let mut fake = item("Totally.Fake.ModId.Xyz");
        let k = fake.key.clone();
        apply_smapi(&mut fake, &rows[&k]);
        assert!(!fake.found);
        assert!(fake
            .not_found_reason
            .unwrap()
            .contains("Totally.Fake.ModId.Xyz"));

        let mut ef = item("Entoarox.EntoaroxFramework");
        let k = ef.key.clone();
        apply_smapi(&mut ef, &rows[&k]);
        assert!(ef.found);
        assert_eq!(ef.compat_status, "abandoned");

        let mut gh = item("x.y");
        apply_smapi(
            &mut gh,
            &json!({"id":"x.y","metadata":{"id":["x.y"],"name":"X","gitHubRepo":"a/b"},"errors":[]}),
        );
        assert_eq!(gh.source.as_deref(), Some("github"));
        assert_eq!(
            gh.page_url.as_deref(),
            Some("https://github.com/a/b/releases")
        );
        let mut none = item("x.z");
        apply_smapi(
            &mut none,
            &json!({"id":"x.z","metadata":{"id":["x.z"],"name":"Z"},"errors":[]}),
        );
        assert!(!none.found && none.not_found_reason.unwrap().contains("没有登记下载地址"));
    }

    #[test]
    fn nested_requirements_are_resolved_and_deduplicated() {
        let rows = rows();
        let nexus: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/nexus_prereq_graphql.json"
        ))
        .unwrap();
        let data = nexus["data"].clone();
        let mut ja = item("spacechase0.JsonAssets");
        let k = ja.key.clone();
        apply_smapi(&mut ja, &rows[&k]);
        let mut epu = item("Cherry.ExpandedPreconditionsUtility");
        epu.required_by = vec!["Other Mod".into()];
        let k = epu.key.clone();
        apply_smapi(&mut epu, &rows[&k]);
        let mut items = vec![ja, epu];
        // SpaceCore 已安装，只需补 EPU；EPU 已经在列表里，合并需要它的模组。
        let installed = HashSet::from(["1348".to_owned()]);
        let mut calls = 0;
        let mut errors = vec![];
        expand(
            &mut items,
            &installed,
            |ids| {
                calls += 1;
                let mut out = serde_json::Map::new();
                for n in ids {
                    for p in ["m", "f"] {
                        if let Some(v) = data.get(format!("{p}{n}")) {
                            out.insert(format!("{p}{n}"), v.clone());
                        }
                    }
                }
                Ok(Value::Object(out))
            },
            &mut errors,
        );
        assert!(errors.is_empty());
        assert_eq!(calls, 1);
        assert_eq!(
            items.len(),
            2,
            "{:?}",
            items.iter().map(|i| &i.name).collect::<Vec<_>>()
        );
        let ja = &items[0];
        assert_eq!(ja.file_id, Some(145905));
        assert_eq!(
            ja.direct_file_url,
            Some(nexus_client::direct("1720", 145905))
        );
        let epu = &items[1];
        assert_eq!(epu.file_id, Some(160649));
        assert!(epu.required_by.contains(&"Json Assets".to_owned()));
        assert!(epu.required_by.contains(&"Other Mod".to_owned()));

        // 未安装 SpaceCore 时，作为「前置的前置」补进来，且不会把 SMAPI 本体算作前置。
        let mut ja = item("spacechase0.JsonAssets");
        let k = ja.key.clone();
        apply_smapi(&mut ja, &rows[&k]);
        let mut items = vec![ja];
        expand(
            &mut items,
            &HashSet::new(),
            |ids| {
                let mut out = serde_json::Map::new();
                for n in ids {
                    for p in ["m", "f"] {
                        if let Some(v) = data.get(format!("{p}{n}")) {
                            out.insert(format!("{p}{n}"), v.clone());
                        }
                    }
                }
                Ok(Value::Object(out))
            },
            &mut errors,
        );
        let names: Vec<_> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            ["Json Assets", "Expanded Preconditions Utility", "SpaceCore"]
        );
        assert!(items
            .iter()
            .all(|i| i.nexus_mod_id.as_deref() != Some("2400")));
        assert_eq!(items[1].reason, "transitive");
        assert_eq!(items[1].depth, 1);
        assert_eq!(items[1].file_id, Some(160649));
        // SpaceCore 不在录制夹具里：保留为可在 N 网页面手动下载的条目
        assert_eq!(items[2].file_id, None);
        assert!(items[2]
            .page_url
            .as_deref()
            .unwrap()
            .ends_with("/mods/1348"));
    }
}
