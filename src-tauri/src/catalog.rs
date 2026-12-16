use super::*;
pub const TIERS: [&str; 4] = ["framework", "expansion", "normal", "cosmetic"];
fn paired_update(s: &ModSuite) -> bool {
    s.translation_pairings
        .iter()
        .any(|p| has_translation_update(s, p))
}
pub(super) fn covered(s: &ModSuite) -> bool {
    s.missing_zh_keys == 0 && s.components.iter().any(|c| c.has_i18n_zh)
}
pub(super) const ESTIMATE: &str = "根据本地中文词典完整覆盖推定已装版本";
pub(super) fn infer_version(t: &mut TranslationPairing, s: &ModSuite) {
    if t.installed_version.is_none() && t.latest_version.is_some() && covered(s) {
        t.installed_version = t.latest_version.clone();
        if !t.notes.contains(ESTIMATE) {
            t.notes = format!("{}\n{ESTIMATE}", t.notes).trim().to_owned();
        }
    }
}
pub(super) fn has_translation_update(s: &ModSuite, p: &TranslationPairing) -> bool {
    // 若已安装的文件 ID 与远端最新文件 ID 一致，直接视为最新，规避模组页版本号与文件版本号写法差异
    if p.installed_file_id.is_some() && p.installed_file_id == p.latest_file_id {
        return false;
    }
    if p.installed_version.is_none() {
        return p.latest_version.is_some() && !covered(s);
    }
    if p.notes.contains(ESTIMATE) && !covered(s) {
        return p.latest_version.is_some();
    }
    p.latest_version.as_deref().is_some_and(|v| {
        p.installed_version
            .as_deref()
            .is_none_or(|installed| deps::newer(v, installed))
    })
}
/// 「有问题」：缺前置、日志报错警告、兼容列表标坏。V1.4：扫描阶段的直改中文候选（`direct_cn_risk`）
/// 只是“可能直接写了中文”，更新时还会逐文件核对，不算问题。
fn issue(s: &ModSuite) -> bool {
    s.missing_dep_count + s.smapi_log_error_count + s.smapi_log_warning_count > 0
        || s.compat.is_problem
}
fn priority(s: &ModSuite) -> usize {
    TIERS
        .iter()
        .position(|k| *k == s.priority_tier)
        .unwrap_or(2)
}
pub fn status(s: &ModSuite) -> &'static str {
    if s.has_base_update {
        if s.direct_cn_risk {
            return "direct_cn_warning";
        }
        let pair_covers_base = |t: &TranslationPairing| {
            s.latest_version
                .as_deref()
                .zip(t.latest_version.as_deref())
                .is_some_and(|(base, zh)| !deps::newer(base, zh))
        };
        let synced = s
            .translation_pairings
            .iter()
            .any(|t| has_translation_update(s, t) && pair_covers_base(t));
        // 汉化最新版本已覆盖本体新版且本地已装该汉化（如 Market Town），不再误判为汉化滞后
        let zh_already_ready = s
            .translation_pairings
            .iter()
            .any(|t| !has_translation_update(s, t) && pair_covers_base(t));
        if synced {
            "both_updatable_synced"
        } else if zh_already_ready {
            "base_only_update"
        } else if !s.translation_pairings.is_empty() || s.localization_mode == "overlay_translation"
        {
            "translation_lagging"
        } else {
            "base_only_update"
        }
    } else if paired_update(s) {
        "translation_only_update"
    } else if s.latest_version.is_none()
        && s.update_source.is_none()
        && s.translation_pairings.is_empty()
    {
        "untracked"
    } else {
        "up_to_date"
    }
}
impl Engine {
    pub fn decorate(&self, ss: &mut [ModSuite]) -> AppResult<()> {
        let ps = self.list_pairings()?;
        let snapshots = self.db.all::<VaultSnapshotSummary>("vault_snapshots")?;
        for s in ss {
            let k = &s.suite_key;
            if let Some(row) = self.saved_summary(k)? {
                s.summary_zh = Some(row.summary_zh)
            }
            s.tags = self.db.get("suite_tags", k)?.unwrap_or_default();
            if s.is_builtin {
                // 内置组件不查远端更新、不配对汉化、不计算英文词条变动
                s.deferred_until_translation = false;
                s.translation_pairings.clear();
                s.latest_version = None;
                s.has_base_update = false;
                s.auto_downloadable = false;
                s.smapi_status = "ok".into();
                s.compat = SmapiCompat {
                    status: "ok".into(),
                    explain_zh: "模组管家内置组件，随管家一起维护更新。".into(),
                    ..Default::default()
                };
                s.dual_track_status = "untracked".into();
                continue;
            }
            s.deferred_until_translation = self.db.get("deferred_suites", k)?.unwrap_or(false);
            s.translation_pairings = ps.iter().filter(|p| &p.suite_key == k).cloned().collect();
            let r = self.remote(&s.primary_unique_id)?;
            s.github_repo = s.github_repo.take().or(r.github.clone());
            let mut installed = s.installed_version.as_str();
            if let Some(id) = &s.nexus_mod_id {
                let key = format!("Nexus:{id}");
                for c in &s.components {
                    if c.normalized_update_keys.contains(&key)
                        && deps::newer(&c.installed_version, installed)
                    {
                        installed = &c.installed_version
                    }
                }
            }
            s.compat = compat::build(&r, installed, self.compat_zh(r.message.as_deref())?);
            s.smapi_status = s.compat.status.clone();
            s.smapi_message = r.message.clone();
            let file = r.file.filter(|_| {
                r.file_version
                    .as_deref()
                    .is_some_and(|v| deps::newer(v, installed))
            });
            s.latest_version = r.version;
            s.has_base_update = s
                .latest_version
                .as_deref()
                .is_some_and(|v| deps::newer(v, installed))
                && (!r.files_checked || file.is_some() || r.asset.is_some());
            s.auto_downloadable =
                !s.deferred_until_translation && s.has_base_update && r.asset.is_some();
            if s.auto_downloadable {
                s.update_source = Some("github".into())
            }
            if let Some(n) = &s.nexus_mod_id {
                s.base_direct_file_url = file.map(|f| nexus_client::direct(n, f));
                s.thumbnail_url = self.db.get("thumbnails", n)?
            }
            s.has_local_avatar = self.avatar_path(s)?.is_some();
            if let Some(base) = snapshots.first() {
                if let Ok(d) = self.diff(s, Some(Path::new(&base.path))) {
                    s.changed_en_keys = d.components.iter().map(|c| c.changed_en_keys).sum();
                }
            }
            s.dual_track_status = status(s).into();
        }
        Ok(())
    }
    pub fn get_health(&self) -> AppResult<HealthStatus> {
        let p = self.list_profiles()?.into_iter().find(|x| x.is_active);
        Ok(HealthStatus {
            status: "ok".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            platform: std::env::consts::OS.into(),
            portable_data_dir: txt(&self.root),
            game_running: (self.game_running)(),
            active_profile_id: p.as_ref().map(|x| x.id.clone()),
            active_profile_name: p.map(|x| x.name),
        })
    }
    pub fn get_overview(&mut self) -> AppResult<OverviewResponse> {
        if self.mods().is_dir() {
            self.lib()?;
        }
        let mut blank = scanner::Library::default();
        if self.library.is_none() {
            blank.log = smapi_log::parse(&self.logs.join("SMAPI-latest.txt"), &[]).ok();
        }
        let l = self.library.as_ref().unwrap_or(&blank);
        let cfg = &self.cfg.public;
        let h = self.get_health()?;
        let mut c = OverviewCounts {
            total_suites: l.suites.len() as _,
            paired_translations: self.list_pairings()?.len() as _,
            trash_count: self.list_trash()?.len() as _,
            staged_archives: self
                .list_staging()?
                .items
                .iter()
                .filter(|i| i.status != "installed")
                .count() as _,
            ..Default::default()
        };
        if let Some(r) = &l.log {
            c.smapi_error_count = r.error_count;
            c.smapi_warning_count = r.warn_count
        }
        for i in &l.graph.issues {
            match i.issue_type.as_str() {
                "missing_required" => c.missing_deps_count += 1,
                "duplicate_unique_id" => c.duplicate_ids_count += 1,
                "broken_manifest" => c.total_manifests += 1,
                _ => {}
            }
        }
        let mut cats = BTreeMap::<String, CategoryNode>::new();
        for name in &l.categories {
            cats.insert(
                name.clone(),
                CategoryNode {
                    name: name.clone(),
                    ..Default::default()
                },
            );
        }
        for s in &l.suites {
            let cat = cats
                .entry(s.category.clone())
                .or_insert_with(|| CategoryNode {
                    name: s.category.clone(),
                    ..Default::default()
                });
            let has_update = s.has_base_update || paired_update(s);
            let active = !s.deferred_until_translation;
            cat.total += 1;
            cat.disk_bytes += s.disk_bytes;
            cat.updatable += (active && has_update) as u64;
            cat.issues += issue(s) as u64;
            // V1.5 F5-2：随父模组或外层 `.` 目录停用的套件统一计入停用数，避免首页「这次会加载 N 个模组」虚高
            if s.enabled_state == "disabled" || s.parent_disabled {
                c.disabled_suites += 1;
                cat.disabled += 1
            } else if s.enabled_state == "enabled" {
                c.enabled_suites += 1;
                cat.enabled += 1
            } else {
                c.partial_suites += 1
            }
            c.total_manifests += s.component_count;
            c.github_auto_updatable += s.auto_downloadable as u64;
            c.compat_broken_count += s.compat.is_problem as u64;
            c.compat_unofficial_count += compat::matches(&s.compat, "unofficial") as u64;
            c.deferred_count += s.deferred_until_translation as u64;
            c.deferred_updatable += (s.deferred_until_translation && has_update) as u64;
            c.active_updatable += (active && has_update) as u64;
            c.overlay_unpaired += (s.localization_mode == "overlay_translation"
                && s.translation_pairings.is_empty()) as u64;
            if active {
                c.base_updatable += s.has_base_update as u64;
                match s.dual_track_status.as_str() {
                    "both_updatable_synced" => c.both_updatable_synced += 1,
                    "translation_lagging" => c.translation_lagging += 1,
                    "translation_only_update" => c.translation_only_update += 1,
                    "direct_cn_warning" => c.direct_cn_warning += 1,
                    _ => {}
                }
            }
        }
        let latest: Option<String> = self.db.get("meta", "smapi")?;
        Ok(OverviewResponse {
            counts: c,
            categories: cats.into_values().collect(),
            game_dir: cfg.game_dir.clone(),
            mods_dir: cfg.mods_dir.clone(),
            saves_dir: cfg.saves_dir.clone(),
            smapi_log_path: l.log.as_ref().map(|x| x.log_path.clone()),
            portable_data_dir: h.portable_data_dir,
            game_version: l.versions.0.clone(),
            smapi_installed_version: l.versions.1.clone(),
            smapi_update_available: latest
                .as_deref()
                .zip(l.versions.1.as_deref())
                .is_some_and(|(a, b)| deps::newer(a, b)),
            smapi_latest_version: latest,
            smapi_update_url: Some("https://smapi.io".into()),
            last_scan_at: self.library.as_ref().map(|x| x.time.clone()),
            last_scan_ms: self.library.as_ref().map(|x| x.ms),
            last_check_at: self.db.get("meta", "checked")?,
            game_running: h.game_running,
            nxm_registered: nxm::registered(),
            nexus_account_mode: cfg.nexus_account_mode.clone(),
            active_profile_id: h.active_profile_id,
            active_profile_name: h.active_profile_name,
            stardrop_path_mismatch: config::drift(&cfg.game_dir, &cfg.mods_dir),
            save_profile_mismatch: self.current_save_profile_mismatch()?,
        })
    }
    pub fn list_suites(&mut self, p: SuiteQuery) -> AppResult<SuiteListResponse> {
        let query = p
            .search
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let nexus_id = nexus_bundle::parse_id(&query);
        let notes = if query.is_empty() {
            HashMap::new()
        } else {
            self.db.suite_notes()?
        };
        let mut summaries = HashMap::new();
        if !query.is_empty() {
            let mut stmt=self.db.0.prepare(
                "SELECT id,json_extract(body,'$.summary') FROM remote WHERE json_type(body,'$.summary')='text'"
            )?;
            for row in
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            {
                let (key, summary) = row?;
                summaries.insert(key, summary);
            }
        }
        let contains = |s: &str| s.to_lowercase().contains(&query);
        let search = |s: &ModSuite| {
            query.is_empty()
                || nexus_id.is_some_and(|n| {
                    s.nexus_mod_id.as_deref() == Some(n)
                        || s.translation_pairings.iter().any(|t| t.source_id == n)
                })
                || [
                    &s.display_name,
                    &s.primary_unique_id,
                    &s.author,
                    &s.category,
                ]
                .iter()
                .any(|x| contains(x))
                || (nexus_id.is_none() && contains(&s.suite_key))
                || s.components.iter().any(|c| {
                    [&c.name, &c.author, &c.rel_path, &c.unique_id]
                        .iter()
                        .any(|x| contains(x))
                })
                || s.summary_zh.as_deref().is_some_and(contains)
                || s.nexus_mod_id
                    .as_ref()
                    .and_then(|n| summaries.get(&format!("nexus:{n}")))
                    .or_else(|| summaries.get(&s.primary_unique_id))
                    .is_some_and(|text| contains(text))
                || s.tags.iter().any(|t| contains(t))
                || s.translation_pairings
                    .iter()
                    .any(|t| contains(&t.translation_name))
                || notes.get(&s.suite_key).is_some_and(|n| contains(n))
        };
        let matches = |opt: &Option<String>, v: &str| {
            opt.as_ref()
                .is_none_or(|x| x.is_empty() || x == "all" || x == v)
        };
        let mut items: Vec<_> = self
            .lib()?
            .suites
            .iter()
            .filter(|s| {
                let effective_enabled = if s.parent_disabled {
                    "disabled"
                } else {
                    s.enabled_state.as_str()
                };
                matches(&p.category, &s.category)
                    && matches(&p.enabled_filter, effective_enabled)
                    && matches(&p.dual_track_status, &s.dual_track_status)
                    && matches(&p.priority_tier, &s.priority_tier)
                    && matches(&p.localization_mode, &s.localization_mode)
                    && p.tag.as_ref().is_none_or(|t| s.tags.contains(t))
                    && p.has_pairing
                        .is_none_or(|b| b != s.translation_pairings.is_empty())
                    && (!p.has_issues_only.unwrap_or(false) || issue(s))
                    && (!p.updatable_only.unwrap_or(false) || s.has_base_update || paired_update(s))
                    && (!p.adds_to_save_only.unwrap_or(false) || s.adds_to_save)
                    && compat::matches(&s.compat, p.compat_status.as_deref().unwrap_or_default())
                    && search(s)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            if let Some(n) = nexus_id {
                let exact = |s: &ModSuite| s.nexus_mod_id.as_deref() == Some(n);
                if exact(a) != exact(b) {
                    return exact(b).cmp(&exact(a));
                }
            }
            match p.sort.as_deref() {
                Some("priority") => priority(a).cmp(&priority(b)),
                Some("status") => a.dual_track_status.cmp(&b.dual_track_status),
                Some("category") => a.category.cmp(&b.category),
                Some("size") => b.disk_bytes.cmp(&a.disk_bytes),
                Some("load_time") => b.last_load_ms.cmp(&a.last_load_ms),
                _ => std::cmp::Ordering::Equal,
            }
            .then(a.display_name.cmp(&b.display_name))
        });
        Ok(SuiteListResponse {
            total: items.len() as _,
            items,
        })
    }
    pub fn get_suite_detail(&mut self, p: SuiteKeyPayload) -> AppResult<ModSuiteDetail> {
        let suite = self.suite(&p.suite_key)?;
        let l = self.lib()?;
        let dependents = deps::impact(&l.suites, &suite.components, false);
        let smapi_log_entries = l
            .log
            .iter()
            .flat_map(|r| r.errors.iter().chain(&r.warnings).chain(&r.alerts))
            .filter(|x| x.matched_suite_key.as_ref() == Some(&p.suite_key))
            .cloned()
            .collect();
        Ok(ModSuiteDetail {
            suite,
            dependents,
            smapi_log_entries,
        })
    }
    pub fn set_suite_defer(&mut self, p: DeferSuiteRequest) -> AppResult<ModSuite> {
        self.suite(&p.suite_key)?;
        self.db.put("deferred_suites", &p.suite_key, &p.deferred)?;
        self.invalidate_library();
        self.suite(&p.suite_key)
    }
    pub fn get_update_queue(&mut self) -> AppResult<UpdateQueueResponse> {
        let mut groups = vec![];
        let suites = self.lib()?.suites.clone();
        for tier in TIERS {
            let mut group = QueueGroup {
                priority_tier: tier.into(),
                items: vec![],
            };
            for s in suites.iter().filter(|s| {
                !s.is_builtin
                    && s.priority_tier == tier
                    && (s.has_base_update || paired_update(s) || s.compat.has_unofficial_update)
            }) {
                // 只有非官方修复版时不走自动下载，指向兼容列表给出的修复版页面。
                let unofficial_only = !s.has_base_update && !paired_update(s);
                let via = if unofficial_only {
                    None
                } else if s.auto_downloadable {
                    Some("github")
                } else if s.nexus_mod_id.is_some() {
                    Some(if self.cfg.public.nexus_account_mode == "premium" {
                        "nexus_premium"
                    } else {
                        "nxm_manual"
                    })
                } else {
                    None
                };
                let (changelog_entries, changelog_zh, changelog_source) = self
                    .cached_changelog(s)?
                    .map(|log| (log.entries, log.summary_zh, log.source))
                    .unwrap_or_default();
                let remote_info = self.remote(&s.primary_unique_id)?;
                let (base_file_id, base_direct_file_url) = if s.has_base_update {
                    (
                        remote_info
                            .file
                            .filter(|_| s.base_direct_file_url.is_some()),
                        s.base_direct_file_url.clone(),
                    )
                } else {
                    (None, None)
                };
                let base_source_key = if s.has_base_update {
                    if let Some(asset) = remote_info.asset.as_deref() {
                        Some(format!("github:{asset}"))
                    } else if let (Some(n), Some(f)) = (s.nexus_mod_id.as_deref(), base_file_id) {
                        Some(format!("nexus:{n}:{f}"))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let base_fallback_key = s
                    .nexus_mod_id
                    .as_deref()
                    .map(|n| format!("nexus:{n}:manual"));
                let base_download_status = if s.has_base_update {
                    self.source_download_status(
                        base_source_key.as_deref(),
                        base_fallback_key.as_deref(),
                        false,
                    )?
                } else {
                    "installed".into()
                };
                let translation_links: Vec<QueueTranslationLink> = s
                    .translation_pairings
                    .iter()
                    .map(|t| {
                        let has_update = has_translation_update(s, t);
                        let needs_manual_file_selection =
                            has_update && t.source_type == "nexus" && t.latest_file_id.is_none();
                        let tr_source_key = if t.source_type == "nexus" {
                            t.latest_file_id
                                .map(|f| format!("nexus:{}:{f}", t.source_id))
                        } else {
                            None
                        };
                        let tr_fallback_key =
                            Some(format!("{}:{}:manual", t.source_type, t.source_id));
                        let already_installed = !has_update
                            || (t.installed_file_id.is_some()
                                && t.installed_file_id == t.latest_file_id);
                        let download_status = self.source_download_status(
                            tr_source_key.as_deref(),
                            tr_fallback_key.as_deref(),
                            already_installed,
                        )?;
                        Ok(QueueTranslationLink {
                            changelog_note: if t.source_type == "nexus" {
                                self.db
                                    .get::<Value>("remote", &format!("nexus:{}", t.source_id))?
                                    .and_then(|v| v["changelog_note"].as_str().map(String::from))
                            } else {
                                None
                            },
                            pairing_id: t.id,
                            name: t.translation_name.clone(),
                            source_type: t.source_type.clone(),
                            source_id: t.source_id.clone(),
                            installed_version: t
                                .installed_version
                                .clone()
                                .or_else(|| covered(s).then(|| t.latest_version.clone()).flatten()),
                            latest_version: t.latest_version.clone(),
                            file_id: t.latest_file_id,
                            url: t.translation_url.clone(),
                            direct_file_url: t
                                .latest_file_id
                                .filter(|_| t.source_type == "nexus")
                                .map(|f| nexus_client::direct(&t.source_id, f)),
                            installed_file_id: t.installed_file_id,
                            has_update,
                            needs_manual_file_selection,
                            manual_selection_reason: needs_manual_file_selection.then(|| {
                                "N 网未找到可自动下载的主文件或更新文件，请手动打开页面选择文件"
                                    .into()
                            }),
                            download_status,
                        })
                    })
                    .collect::<AppResult<_>>()?;
                let download_status = update_flow::aggregate_row_download_status(
                    s.has_base_update,
                    &base_download_status,
                    &translation_links,
                );
                group.items.push(QueueItem {
                    changelog_entries,
                    changelog_zh,
                    changelog_source,
                    suite_key: s.suite_key.clone(),
                    display_name: s.display_name.clone(),
                    category: s.category.clone(),
                    priority_tier: tier.into(),
                    installed_version: s.installed_version.clone(),
                    latest_version: if unofficial_only {
                        s.compat.unofficial_version.clone()
                    } else {
                        s.latest_version.clone()
                    },
                    update_kind: if unofficial_only {
                        "unofficial"
                    } else {
                        "official"
                    }
                    .into(),
                    unofficial_url: s.compat.unofficial_url.clone(),
                    unofficial_version: s.compat.unofficial_version.clone(),
                    dual_track_status: s.dual_track_status.clone(),
                    direct_cn_risk: s.direct_cn_risk,
                    deferred_until_translation: s.deferred_until_translation,
                    auto_download_via: via.map(String::from),
                    nexus_mod_id: s.nexus_mod_id.clone(),
                    base_file_id,
                    base_url: if unofficial_only {
                        s.compat.unofficial_url.clone()
                    } else {
                        s.base_url.clone()
                    },
                    base_direct_file_url,
                    translation_links,
                    download_status,
                    base_download_status,
                })
            }
            groups.push(group)
        }
        let items: Vec<_> = groups.iter().flat_map(|g| g.items.clone()).collect();
        let deferred_total = items
            .iter()
            .filter(|i| i.deferred_until_translation)
            .count() as u64;
        // 主计数只算作者发布的新版；只有非官方修复版的条目单独标出，不计入。
        let active_total = items
            .iter()
            .filter(|i| !i.deferred_until_translation && i.update_kind != "unofficial")
            .count() as u64;
        Ok(UpdateQueueResponse {
            total: items.len() as _,
            active_total,
            deferred_total,
            items,
            groups,
        })
    }
}
