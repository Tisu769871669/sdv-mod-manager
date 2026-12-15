use super::*;
use nexus_client::{by_id, direct, graphql, int, numeric, page};
use std::cmp::Reverse;

const FIELDS: &str =
    "modId name summary version author endorsements downloads updatedAt thumbnailUrl pictureUrl";

pub(super) fn parse_id(q: &str) -> Option<&str> {
    re!(r"(?i)^(?:(?:nexus:\s*)?([0-9]+)|(?:https?://)?(?:www\.)?nexusmods\.com/stardewvalley/mods/([0-9]+)(?:[/?#].*)?)$")
        .captures(q.trim()).and_then(|c|c.get(1).or_else(||c.get(2))).map(|m|m.as_str())
}

pub(super) fn search_query(q: &str, sort: &str, count: u64, offset: u64) -> AppResult<String> {
    if let Some(n) = parse_id(q) {
        return by_id(n, FIELDS);
    }
    if q.trim().is_empty() {
        return Err(AppError::invalid("请输入模组名、Nexus ID 或模组网址"));
    }
    let order = match sort {
        "downloads" => "downloads",
        "updated" => "updatedAt",
        _ => "endorsements",
    };
    Ok(format!(
        r#"mods(filter:{{gameDomainName:[{{value:"stardewvalley",op:EQUALS}}],name:[{{value:{},op:WILDCARD}}]}},sort:[{{{order}:{{direction:DESC}}}}],count:{count},offset:{offset}){{totalCount nodes{{{FIELDS}}}}}"#,
        json!(q.trim())
    ))
}

fn result(v: &Value, suites: &[ModSuite]) -> AppResult<NexusSearchResultItem> {
    let mod_id = int(&v["modId"])
        .ok_or_else(|| AppError::not_found("Nexus 未找到该模组"))?
        .to_string();
    let installed = suites
        .iter()
        .find(|s| s.nexus_mod_id.as_ref() == Some(&mod_id));
    let field = |k: &str| v[k].as_str().map(str::to_owned);
    let image = |k: &str| field(k).filter(|s| s.starts_with("https://"));
    Ok(NexusSearchResultItem {
        url: page(&mod_id),
        mod_id,
        name: field("name").unwrap_or_default(),
        summary: field("summary").unwrap_or_default(),
        version: field("version"),
        author: field("author").unwrap_or_default(),
        endorsements: int(&v["endorsements"]).unwrap_or_default(),
        downloads: int(&v["downloads"]).unwrap_or_default(),
        updated_at: field("updatedAt"),
        thumbnail_url: image("thumbnailUrl"),
        picture_url: image("pictureUrl"),
        installed_suite_key: installed.map(|s| s.suite_key.clone()),
        installed_version: installed.map(|s| s.installed_version.clone()),
    })
}

fn file_query(n: &str) -> AppResult<String> {
    numeric(n)?;
    Ok(format!(
        r#"modFiles(gameId:"1303",modId:"{n}"){{fileId name category version date sizeInBytes}}"#
    ))
}

pub(super) fn files(n: &str, v: &Value) -> Vec<NexusFileOption> {
    let mut rows: Vec<_> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let file_id = int(&f["fileId"]).filter(|id| *id > 0)?;
            let category = f["category"].as_str()?;
            if matches!(category, "REMOVED" | "DELETED" | "HIDDEN") {
                return None;
            }
            Some(NexusFileOption {
                file_id,
                name: f["name"].as_str()?.into(),
                version: f["version"].as_str().map(String::from),
                category: category.into(),
                size_kb: int(&f["sizeInBytes"])
                    .and_then(|x| u64::try_from(x).ok())
                    .map(|x| x.div_ceil(1024)),
                uploaded_at: f["date"].as_str().map(String::from),
                direct_file_url: direct(n, file_id),
                is_recommended: false,
            })
        })
        .collect();
    rows.sort_by_key(|f| {
        (
            match f.category.as_str() {
                "MAIN" => 0,
                "UPDATE" => 1,
                "OPTIONAL" => 2,
                _ => 3,
            },
            Reverse(f.file_id),
        )
    });
    if let Some(first) = rows.first_mut() {
        first.is_recommended = true;
    }
    rows
}

async fn translations(
    http: &reqwest::Client,
    info: &NexusSearchResultItem,
) -> AppResult<Vec<NexusTranslationOption>> {
    let s = ModSuite {
        display_name: info.name.clone(),
        nexus_mod_id: Some(info.mod_id.clone()),
        ..Default::default()
    };
    let mut candidates = nexus_client::discover(http, &s).await?;
    // 直译包排在仅依赖本体的其他模组汉化之前。
    let title = info.name.to_lowercase();
    candidates.sort_by_key(|c| {
        (
            !c.name.to_lowercase().starts_with(&title),
            Reverse(c.endorsements),
            c.source_id.clone(),
        )
    });
    candidates.truncate(5);
    if candidates.is_empty() {
        return Ok(vec![]);
    }
    let mut query = String::new();
    for (i, c) in candidates.iter().take(3).enumerate() {
        query.push_str(&format!(" f{i}: {}", file_query(&c.source_id)?));
    }
    let data = graphql(http, query).await?;
    Ok(candidates
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let top = files(&c.source_id, &data[format!("f{i}")])
                .into_iter()
                .next();
            NexusTranslationOption {
                mod_id: c.source_id,
                name: c.name,
                version: c.version,
                author: c.author,
                summary: c.summary,
                endorsements: c.endorsements,
                updated_at: c.updated_at,
                url: c.url,
                match_reason: c.match_reason,
                confidence: c.confidence,
                recommended_file_id: top.as_ref().map(|f| f.file_id),
                recommended_file_name: top.as_ref().map(|f| f.name.clone()),
                direct_file_url: top.map(|f| f.direct_file_url),
            }
        })
        .collect())
}

impl Engine {
    pub fn search_nexus_mods(&mut self, p: NexusSearchRequest) -> AppResult<NexusSearchResponse> {
        let query = p.query.trim().to_owned();
        let is_id_lookup = parse_id(&query).is_some();
        let page = if is_id_lookup {
            1
        } else {
            p.page.unwrap_or(1).max(1)
        };
        let page_size = p.page_size.unwrap_or(12).clamp(1, 24);
        let offset = (page - 1)
            .checked_mul(page_size)
            .filter(|&n| n <= i32::MAX as u64)
            .ok_or_else(invalid)?;
        let q = search_query(
            &query,
            p.sort.as_deref().unwrap_or_default(),
            page_size,
            offset,
        )?;
        let data = self.network(graphql(&self.http, q))?;
        let nodes = data["mods"]["nodes"]
            .as_array()
            .ok_or_else(|| nexus_client::network("Nexus 搜索未返回列表"))?;
        let suites = &self.lib()?.suites;
        let items = nodes
            .iter()
            .map(|v| result(v, suites))
            .collect::<AppResult<Vec<_>>>()?;
        let total_count = data["mods"]["totalCount"]
            .as_u64()
            .unwrap_or(items.len() as u64);
        Ok(NexusSearchResponse {
            query,
            is_id_lookup,
            total_count,
            page,
            page_size,
            items,
        })
    }

    pub fn get_nexus_mod_bundle(
        &mut self,
        p: NexusModIdPayload,
    ) -> AppResult<NexusModBundleResponse> {
        let n = numeric(&p.mod_id)?;
        let q = format!("{} {}", by_id(n, FIELDS)?, file_query(n)?);
        let data = self.network(graphql(&self.http, q))?;
        let mod_info = result(&data["mods"]["nodes"][0], &self.lib()?.suites)?;
        let files = files(n, &data["modFiles"]);
        let recommended_file_id = files.first().map(|f| f.file_id);
        let chinese_translations = self.network(translations(&self.http, &mod_info))?;
        Ok(NexusModBundleResponse {
            mod_info,
            files,
            recommended_file_id,
            chinese_translations,
            nexus_account_mode: self.cfg.public.nexus_account_mode.clone(),
            nxm_registered: nxm::registered(),
        })
    }
}

// 暂存关联仅保存用户的选择和本地任务编号，不保存 NXM 授权参数。
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Intent {
    #[serde(flatten)]
    request: InstallNexusBundleRequest,
    bundle_id: String,
    translation: bool,
    base_key: Option<String>,
}
impl Intent {
    pub(super) fn consume_pending(&self, db: &db::Db) -> AppResult<()> {
        // 同一文件可被再次选择，只有本次暂存成功才消费对应的引导记录。
        db.0.execute(
            "DELETE FROM pending_nexus_intents WHERE id=? AND json_extract(body,'$.bundle_id')=?",
            [&self.key()?, &self.bundle_id],
        )?;
        Ok(())
    }
    fn source(&self) -> AppResult<(&str, i64)> {
        let p = &self.request;
        let (n, f) = if self.translation {
            (
                p.translation_mod_id.as_deref().ok_or_else(invalid)?,
                p.translation_file_id.ok_or_else(invalid)?,
            )
        } else {
            (&*p.base_mod_id, p.base_file_id)
        };
        if f <= 0 {
            return Err(invalid());
        }
        Ok((numeric(n)?, f))
    }
    fn key(&self) -> AppResult<String> {
        let (n, f) = self.source()?;
        Ok(format!("{n}:{f}"))
    }
}

impl Engine {
    pub(super) fn bundle_intents(&self, p: InstallNexusBundleRequest) -> AppResult<Vec<Intent>> {
        if p.translation_mod_id.is_some() != p.translation_file_id.is_some()
            || p.translation_mod_id.as_ref() == Some(&p.base_mod_id)
            || !matches!(
                p.translation_kind.as_deref(),
                None | Some("nexus_overlay" | "standalone_mod")
            )
            || !matches!(
                p.i18n_strategy.as_deref(),
                None | Some("" | "keep_new" | "merge_missing" | "prefer_vault")
            )
        {
            return Err(invalid());
        }
        ops::category(self.mods(), &p.target_category)?;
        let with_translation = p.translation_mod_id.is_some();
        let mut items = vec![Intent {
            request: p,
            bundle_id: id(),
            translation: false,
            base_key: None,
        }];
        if with_translation {
            items.push(Intent {
                translation: true,
                ..items[0].clone()
            });
        }
        for item in &items {
            item.source()?;
        }
        Ok(items)
    }

    pub fn install_nexus_bundle(
        &mut self,
        p: InstallNexusBundleRequest,
    ) -> AppResult<InstallNexusBundleResponse> {
        let intents = self.bundle_intents(p)?;
        if self.cfg.public.nexus_account_mode != "premium" {
            let mut links = vec![];
            self.db.transaction(|| {
                for intent in &intents {
                    let (n, f) = intent.source()?;
                    self.db
                        .put("pending_nexus_intents", &intent.key()?, intent)?;
                    links.push(direct(n, f));
                }
                Ok(())
            })?;
            let message = if links.len() == 2 {
                "免费账户请先配置 Nexus API Key 并注册 nxm 协议，再依次在官方页面点击 Slow Download。管理器会按所选分类暂存文件，请先安装本体，再安装汉化。"
            } else {
                "免费账户请先配置 Nexus API Key 并注册 nxm 协议，然后在官方页面点击 Slow Download。文件会按所选分类加入暂存区。"
            };
            return Ok(InstallNexusBundleResponse {
                mode: "free_nxm_guided".into(),
                message: message.into(),
                staged_items: vec![],
                install_report: None,
                pairing_saved: false,
                nxm_urls_to_open: links,
            });
        }
        if intents[0].request.auto_install {
            self.guard()?;
        }
        let mut staged = vec![];
        for (idx, intent) in intents.iter().enumerate() {
            let (n, f) = intent.source()?;
            self.emit(
                "download_progress",
                &intent.bundle_id,
                idx,
                intents.len(),
                "正在下载 Nexus 文件",
                None,
            );
            if let Some(i) = self.staged_source(&format!("nexus:{n}:{f}"))? {
                staged.push(self.stage_bundle_file(Path::new(&i.source_path), intent)?);
                continue;
            }
            let _reservation = self.reserve_nexus(n, f)?;
            let url = self.network(nexus_client::link(
                &self.http,
                &self.cfg.nexus_api_key,
                n,
                f,
                &[],
            ))?;
            let path = self.network(github_client::download(
                &self.downloads,
                &url,
                &self.root.join("staging"),
            ))?;
            staged.push(self.stage_bundle_file(&path, intent).inspect_err(|_| {
                let _ = fs::remove_file(&path);
            })?);
            self.emit(
                "download_progress",
                &intent.bundle_id,
                idx + 1,
                intents.len(),
                "文件已暂存",
                None,
            );
        }
        self.complete_bundle(staged, &intents[0].request)
    }

    pub(super) fn stage_bundle_file(
        &mut self,
        path: &Path,
        intent: &Intent,
    ) -> AppResult<StagingItem> {
        let source = format!("nexus:{}", intent.key()?);
        if let Some(mut item) = self.staged_source(&source)? {
            item.target_category = Some(intent.request.target_category.clone());
            self.describe_bundle(&mut item, intent)?;
            let dir = self.stage_dir(&item.stage_id)?;
            self.validate_dictionaries(&mut item, &dir);
            self.db.transaction(|| {
                self.db.put("staging_items", &item.stage_id, &item)?;
                self.db.put("nexus_bundle_stages", &item.stage_id, intent)?;
                intent.consume_pending(&self.db)
            })?;
            return Ok(item);
        }
        self.stage_source(
            path,
            Some(intent.request.target_category.clone()),
            None,
            Some(intent),
            &source,
        )
    }

    pub(super) fn describe_bundle(
        &mut self,
        i: &mut StagingItem,
        intent: &Intent,
    ) -> AppResult<()> {
        let p = &intent.request;
        if !intent.translation {
            if i.manifests_found.is_empty() {
                return Err(AppError::invalid("本体缺少 manifest.json"));
            }
            self.describe(i)?;
            i.order_index = 0;
            return Ok(());
        }
        let base = self.lib()?.suites.iter().find(|s| match &intent.base_key {
            Some(key) => key == &s.suite_key,
            None => s.nexus_mod_id.as_ref() == Some(&p.base_mod_id),
        });
        let standalone = p.translation_kind.as_deref() == Some("standalone_mod")
            || (p.translation_kind.is_none()
                && (i.role == "standalone_translation"
                    || (!i.manifests_found.is_empty() && i.zh_files_found.is_empty())));
        if standalone {
            if i.manifests_found.is_empty() {
                return Err(AppError::invalid("独立汉化缺少 manifest.json"));
            }
            i.role = "standalone_translation".into();
        } else if i.role != "mixed_bundle" && i.role != "unknown" || i.manifests_found.is_empty() {
            i.role = "overlay_translation".into();
        }
        i.matched_suite_key = base.map(|s| s.suite_key.clone());
        i.matched_suite_name = None;
        if !standalone {
            i.target_dirs.clear();
        }
        self.describe(i)?;
        if i.matched_suite_key.is_none() {
            i.status = "needs_review".into();
            i.conflict_note = Some("安装本体后将自动匹配汉化目标".into());
        } else {
            i.conflict_note = None;
        }
        Ok(())
    }

    // 安装本体后使用实际目标目录定位套件，兼容未声明 Nexus UpdateKeys 的新模组。
    fn bind_installed_base(&mut self, intent: &Intent, dirs: &[String]) -> AppResult<()> {
        let mut matches = self
            .lib()?
            .suites
            .iter()
            .filter(|s| s.components.iter().any(|c| dirs.contains(&c.rel_path)));
        let Some(base) = matches.next() else {
            return Err(AppError::not_found("未识别到刚安装的本体"));
        };
        let key = if matches.next().is_none() {
            base.suite_key.clone()
        } else {
            self.lib()?
                .suites
                .iter()
                .find(|s| {
                    s.nexus_mod_id.as_ref() == Some(&intent.request.base_mod_id)
                        && s.components.iter().any(|c| dirs.contains(&c.rel_path))
                })
                .ok_or_else(|| AppError::invalid("本体包含多个套件，请手动指定汉化目标"))?
                .suite_key
                .clone()
        };
        let tr = Intent {
            translation: true,
            base_key: Some(key),
            ..intent.clone()
        };
        let pending_id = tr.key()?;
        if self
            .db
            .get::<Intent>("pending_nexus_intents", &pending_id)?
            .is_some_and(|other| other.bundle_id == tr.bundle_id)
        {
            self.db.put("pending_nexus_intents", &pending_id, &tr)?;
        }
        let stage_id: Option<String> = {
            use rusqlite::OptionalExtension;
            self.db.0.query_row("SELECT id FROM nexus_bundle_stages WHERE json_extract(body,'$.bundle_id')=? AND json_extract(body,'$.translation')=1",
                [&tr.bundle_id],|row|row.get(0)).optional()?
        };
        if let Some(id) = stage_id {
            let mut item: StagingItem = self.db.need("staging_items", &id)?;
            if item.status != "installed" {
                self.describe_bundle(&mut item, &tr)?;
                self.validate_dictionaries(&mut item, &self.stage_dir(&id)?);
                self.db.put("staging_items", &id, &item)?;
                self.emit(
                    "staging_updated",
                    &id,
                    1,
                    1,
                    "已匹配刚安装的本体",
                    Some(json!(item)),
                );
            }
        }
        Ok(())
    }

    pub(super) fn finish_bundle_stages(&mut self, report: &InstallJobReport) -> AppResult<()> {
        for action in &report.results {
            let Some(intent) = self
                .db
                .get::<Intent>("nexus_bundle_stages", &action.stage_id)?
            else {
                continue;
            };
            let p = &intent.request;
            if p.translation_mod_id.is_none() {
                continue;
            }
            if !intent.translation {
                self.bind_installed_base(&intent, &action.target_dirs)?;
            }
        }
        Ok(())
    }

    pub(super) fn commit_bundle_pairings(
        &self,
        report: &InstallJobReport,
        undo: &mut ops::Undo,
    ) -> AppResult<HashSet<String>> {
        let mut handled = HashSet::new();
        for action in &report.results {
            let Some(intent) = self
                .db
                .get::<Intent>("nexus_bundle_stages", &action.stage_id)?
            else {
                continue;
            };
            let p = &intent.request;
            if intent.translation && p.auto_save_pairing {
                let item: StagingItem = self.db.need("staging_items", &action.stage_id)?;
                let suite_key = item.matched_suite_key.ok_or_else(invalid)?;
                let (n, f) = intent.source()?;
                let standalone = item.role == "standalone_translation";
                let old = self.list_pairings()?.into_iter().find(|t| {
                    t.suite_key == suite_key && t.source_type == "nexus" && t.source_id == n
                });
                let mut t = old.clone().unwrap_or_default();
                t.suite_key = suite_key;
                t.source_type = "nexus".into();
                t.source_id = n.into();
                t.translation_kind = if standalone {
                    "standalone_mod"
                } else {
                    "nexus_overlay"
                }
                .into();
                t.translation_name = p.translation_name.clone().unwrap_or(t.translation_name);
                t.translation_url = page(n);
                t.installed_version = if standalone {
                    item.detected_version
                } else {
                    None
                };
                t.translation_unique_id = if standalone {
                    action
                        .target_dirs
                        .first()
                        .and_then(|dir| {
                            scanner::manifest(
                                &checked(self.mods(), &format!("{dir}/manifest.json")).ok()?,
                            )
                            .ok()
                        })
                        .map(|c| c.unique_id)
                } else {
                    None
                };
                // 实际安装的文件覆盖此前按本地词典完整性推定的版本，保留用户备注。
                if t.notes.lines().last() == Some(catalog::ESTIMATE) {
                    t.notes = t
                        .notes
                        .trim_end_matches(catalog::ESTIMATE)
                        .trim_end()
                        .to_owned();
                }
                t.verified_by_user = true;
                t.installed_file_id = Some(f);
                if t.latest_file_id == Some(f) && t.installed_version.is_none() {
                    t.installed_version = t.latest_version.clone();
                }
                let saved = self.upsert(t)?.0;
                undo.bundle_pairings.push((saved, old));
                handled.insert(action.stage_id.clone());
            }
        }
        Ok(handled)
    }

    pub(super) fn complete_bundle(
        &mut self,
        mut staged: Vec<StagingItem>,
        p: &InstallNexusBundleRequest,
    ) -> AppResult<InstallNexusBundleResponse> {
        let mut report: Option<InstallJobReport> = None;
        if p.auto_install {
            for item in &mut staged {
                // 安装器从数据库读取刷新后的匹配结果，原始暂存项供回滚使用。
                let req = ApplyStagingRequest {
                    stage_ids: vec![item.stage_id.clone()],
                    i18n_strategy: p.i18n_strategy.clone().unwrap_or_default(),
                    ..Default::default()
                };
                let prior = report.as_ref().map(|done| (done.job_id.as_str(), &*item));
                let next = self.apply_install_step(req, prior).map_err(|e| {
                    if let Some(done) = &report {
                        AppError::with_details(
                            e.error,
                            format!("本体已安装，汉化仍在暂存区。{}", e.message),
                            json!({"base_job_id":done.job_id}),
                        )
                    } else {
                        e
                    }
                })?;
                *item = self.db.need("staging_items", &item.stage_id)?;
                if let Some(base) = &mut report {
                    base.installed_count += next.installed_count;
                    base.results.extend(next.results);
                } else {
                    report = Some(next);
                }
            }
        }
        Ok(InstallNexusBundleResponse {
            mode: "premium_auto".into(),
            message: if p.auto_install {
                "已完成下载和安装"
            } else {
                "已下载并加入暂存区"
            }
            .into(),
            pairing_saved: p.auto_install && p.auto_save_pairing && staged.len() == 2,
            staged_items: staged,
            install_report: report,
            nxm_urls_to_open: vec![],
        })
    }

    /// 检查暂存项所属的组合安装是否已全部到齐，返回 `(base_stage_id, Option<translation_stage_id>)`
    pub(super) fn ready_bundle_pair(
        &self,
        stage_id: &str,
    ) -> AppResult<Option<(String, Option<String>)>> {
        let Some(intent) = self.db.get::<Intent>("nexus_bundle_stages", stage_id)? else {
            return Ok(None);
        };
        if intent.request.translation_mod_id.is_none() {
            return Ok(Some((stage_id.to_owned(), None)));
        }
        use rusqlite::OptionalExtension;
        let base_id: Option<String> = self
            .db
            .0
            .query_row(
                "SELECT id FROM nexus_bundle_stages WHERE json_extract(body,'$.bundle_id')=? AND json_extract(body,'$.translation')=0 LIMIT 1",
                [&intent.bundle_id],
                |r| r.get(0),
            )
            .optional()?;
        let tr_id: Option<String> = self
            .db
            .0
            .query_row(
                "SELECT id FROM nexus_bundle_stages WHERE json_extract(body,'$.bundle_id')=? AND json_extract(body,'$.translation')=1 LIMIT 1",
                [&intent.bundle_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(base_id.zip(tr_id).map(|(b, t)| (b, Some(t))))
    }

    /// 检查暂存项是否属于双包组合安装且另一半尚未收到 `nxm://`
    pub(super) fn has_waiting_bundle_peer(&self, stage_id: &str) -> AppResult<bool> {
        let Some(intent) = self.db.get::<Intent>("nexus_bundle_stages", stage_id)? else {
            return Ok(false);
        };
        Ok(intent.request.translation_mod_id.is_some()
            && self.ready_bundle_pair(stage_id)?.is_none())
    }
}
