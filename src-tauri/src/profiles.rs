use super::*;
pub type States = HashMap<String, bool>;
pub fn key(c: &ModComponent) -> String {
    format!(
        "{}|{}",
        c.unique_id,
        c.rel_path.replace("/.", "/").trim_start_matches('.')
    )
}
impl Engine {
    pub fn active(&self) -> AppResult<Option<String>> {
        Ok(self.db.get::<Option<String>>("meta", "active")?.flatten())
    }
    pub fn list_profiles(&self) -> AppResult<Vec<ModProfile>> {
        let active = self.active()?;
        let mut ps: Vec<ModProfile> = self.db.all("profiles")?;
        for p in &mut ps {
            p.is_active = Some(&p.id) == active.as_ref()
        }
        Ok(ps)
    }
    fn capture(&mut self) -> AppResult<States> {
        self.invalidate_library();
        Ok(self
            .lib()?
            .suites
            .iter()
            .flat_map(|s| &s.components)
            .map(|c| (key(c), c.enabled))
            .collect())
    }
    fn store_profile(&self, mut p: ModProfile, states: States) -> AppResult<ModProfile> {
        if p.name.trim().is_empty() {
            return Err(invalid());
        }
        if let Some(f) = &p.bound_save_folder {
            leaf(f)?;
        }
        p.enabled_count = states.values().filter(|x| **x).count() as _;
        p.disabled_count = states.len() as u64 - p.enabled_count;
        p.updated_at = now();
        p.is_active = self.active()?.as_ref() == Some(&p.id);
        self.db.transaction(|| {
            self.db.put("profiles", &p.id, &p)?;
            self.db.put("profile_states", &p.id, &states)
        })?;
        Ok(p)
    }
    pub fn create_profile(&mut self, p: CreateProfileRequest) -> AppResult<ModProfile> {
        self.create_with(p, HashMap::new())
    }
    pub fn create_with(
        &mut self,
        p: CreateProfileRequest,
        overrides: States,
    ) -> AppResult<ModProfile> {
        let mut states: States = if let Some(k) = p.clone_from_profile_id {
            self.db.need("profile_states", &k)?
        } else {
            self.capture()?
        };
        states.extend(overrides);
        self.store_profile(
            ModProfile {
                id: id(),
                name: p.name,
                description: p.description,
                color: p.color.unwrap_or_else(|| "#507A5A".into()),
                bound_save_folder: p.bound_save_folder,
                created_at: now(),
                ..Default::default()
            },
            states,
        )
    }
    pub fn update_profile(&mut self, p: UpdateProfileRequest) -> AppResult<ModProfile> {
        let mut m: ModProfile = self.db.need("profiles", &p.profile_id)?;
        if let Some(v) = p.name {
            m.name = v
        }
        if let Some(v) = p.description {
            m.description = v
        }
        if let Some(v) = p.color {
            m.color = v
        }
        if let Some(v) = p.bound_save_folder {
            m.bound_save_folder = (!v.is_empty()).then_some(v)
        }
        let states = if p.recapture_current_state {
            self.capture()?
        } else {
            self.db.need("profile_states", &p.profile_id)?
        };
        self.store_profile(m, states)
    }
    pub fn delete_profile(&self, p: ProfileIdPayload) -> AppResult<SimpleOk> {
        self.db.transaction(|| {
            if self.active()?.as_ref() == Some(&p.profile_id) {
                self.db.del("meta", "active")?;
            }
            self.db.del("profile_states", &p.profile_id)?;
            self.db.del("profiles", &p.profile_id)
        })
    }
    pub fn switch_profile(&mut self, p: SwitchProfileRequest) -> AppResult<ProfileSwitchReport> {
        if !p.dry_run {
            self.guard()?
        }
        let m: ModProfile = self.db.need("profiles", &p.profile_id)?;
        let mut states: States = self.db.need("profile_states", &p.profile_id)?;
        let (active_bound_save_folder, active_bound_save_farm_name) =
            self.active_bound_save_info()?;
        self.invalidate_library();
        let suites = self.lib()?.suites.clone();
        let cs: Vec<_> = suites.iter().flat_map(|s| &s.components).collect();
        let mut r = ProfileSwitchReport {
            profile_id: m.id,
            profile_name: m.name,
            active_bound_save_folder,
            active_bound_save_farm_name,
            ..Default::default()
        };
        let mut pairs = vec![];
        let mut disabling = vec![];
        for c in &cs {
            let mut on = states.remove(&key(c));
            if on.is_none() && cs.iter().filter(|x| x.unique_id == c.unique_id).count() == 1 {
                let mut found = states
                    .keys()
                    .filter(|k| k.split_once('|').is_some_and(|v| v.0 == c.unique_id));
                if let (Some(k), None) = (found.next().cloned(), found.next()) {
                    on = states.remove(&k)
                }
            }
            if let Some(v) = on.filter(|v| *v != c.enabled) {
                if !v && c.enabled {
                    disabling.push((*c).clone());
                }
                pairs.push(ops::toggle_path(c, v)?);
                if v {
                    r.enabled_count += 1
                } else {
                    r.disabled_count += 1
                }
            } else {
                r.unchanged_count += 1
            }
        }
        r.save_content_risks = save_content::risks_for_disabling(&suites, &disabling);
        r.missing_components = states.into_keys().collect();
        r.missing_components.sort();
        r.job_id = self.perform(&pairs, p.dry_run, "switch_profile", Some(&p.profile_id))?;
        if !p.dry_run {
            r.npc_look_cleaned_choices = self.sync_npc_looks_if_installed().unwrap_or_default();
            self.emit(
                "profile_switched",
                r.job_id.as_deref().unwrap_or_default(),
                1,
                1,
                "预设已切换",
                Some(json!(r)),
            )
        }
        Ok(r)
    }
    pub fn list_save_backups(
        &self,
        p: OptionalSaveFolderPayload,
    ) -> AppResult<Vec<SaveBackupRecord>> {
        Ok(self
            .db
            .all::<SaveBackupRecord>("save_backups")?
            .into_iter()
            .filter(|x| p.save_folder.as_ref().is_none_or(|f| *f == x.save_folder))
            .collect())
    }
    fn save_path(&self, name: &str) -> AppResult<PathBuf> {
        checked(Path::new(&self.cfg.public.saves_dir), leaf(name)?)
    }
    pub fn list_saves(&self) -> AppResult<Vec<SaveGameInfo>> {
        let root = Path::new(&self.cfg.public.saves_dir);
        let mut result = vec![];
        if !root.is_dir() {
            return Ok(result);
        }
        let ps = self.list_profiles()?;
        let backups = self.list_save_backups(Default::default())?;
        for e in fs::read_dir(root)?.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let folder = txt(e.file_name());
            let Ok(path) = self.save_path(&folder) else {
                continue;
            };
            let Ok(info) = checked(&path, "SaveGameInfo") else {
                continue;
            };
            let (Ok(xml), Ok(last_played_at), Ok(files)) = (
                fs::read_to_string(&info),
                stamp(&info),
                staging::files(&path),
            ) else {
                continue;
            };
            let doc = roxmltree::Document::parse(&xml).ok();
            let field = |name: &str| {
                doc.as_ref()
                    .and_then(|d| {
                        d.root_element()
                            .children()
                            .find(|n| n.has_tag_name(name))
                            .or_else(|| d.descendants().find(|n| n.has_tag_name(name)))
                    })
                    .and_then(|n| n.text())
                    .map(String::from)
            };
            result.push(SaveGameInfo {
                folder_name: folder.clone(),
                path: txt(&path),
                farm_name: field("farmName").unwrap_or_else(|| folder.clone()),
                farmer_name: field("name").unwrap_or_default(),
                days_played: field("daysPlayed")
                    .or_else(|| field("DaysPlayed"))
                    .and_then(|x| x.parse().ok()),
                game_version: field("gameVersion"),
                size_bytes: files
                    .iter()
                    .map(|x| long_path(x).metadata().map(|m| m.len()).unwrap_or(0))
                    .sum(),
                last_played_at,
                backup_count: backups.iter().filter(|x| x.save_folder == folder).count() as _,
                bound_profile_ids: ps
                    .iter()
                    .filter(|x| x.bound_save_folder.as_ref() == Some(&folder))
                    .map(|x| x.id.clone())
                    .collect(),
                bound_profile_names: ps
                    .iter()
                    .filter(|x| x.bound_save_folder.as_ref() == Some(&folder))
                    .map(|x| x.name.clone())
                    .collect(),
            })
        }
        result.sort_by(|a, b| b.last_played_at.cmp(&a.last_played_at));
        Ok(result)
    }
    pub fn backup_save(&self, p: BackupSaveRequest) -> AppResult<SaveBackupRecord> {
        let path = self.save_path(&p.save_folder)?;
        let backup_id = id();
        let out = checked(&self.root, &format!("save_backups/{backup_id}.zip"))?;
        let farm_name = checked(&path, "SaveGameInfo")
            .ok()
            .and_then(|f| fs::read_to_string(f).ok())
            .and_then(|xml| {
                roxmltree::Document::parse(&xml)
                    .ok()?
                    .descendants()
                    .find(|n| n.has_tag_name("farmName"))?
                    .text()
                    .map(String::from)
            })
            .unwrap_or_else(|| p.save_folder.clone());
        staging::zip_tree(&path, &out)?;
        let r = SaveBackupRecord {
            backup_id,
            save_folder: p.save_folder,
            farm_name,
            label: p.label.unwrap_or_default(),
            archive_path: txt(&out),
            size_bytes: out.metadata()?.len(),
            created_at: now(),
        };
        self.db.put("save_backups", &r.backup_id, &r)?;
        Ok(r)
    }
    pub fn restore_save_backup(&self, p: SaveBackupIdPayload) -> AppResult<SimpleOk> {
        self.guard()?;
        let b: SaveBackupRecord = self.db.need("save_backups", &p.backup_id)?;
        let path = self.save_path(&b.save_folder)?;
        let temp = LongTempDir::new_in(".sdv-mm-", path.parent().ok_or_else(invalid)?)?;
        let new = temp.path().join("new");
        staging::extract_backup(Path::new(&b.archive_path), &new)?;
        let mut moves = vec![];
        if long_path(&path).exists() {
            self.backup_save(BackupSaveRequest {
                save_folder: b.save_folder,
                label: Some("还原前自动备份".into()),
            })?;
            moves.push((path.clone(), temp.path().join("old")))
        }
        moves.push((new, path));
        let res = self.execute(&moves, ok)?;
        // 存档已由 execute 还原到位，旧存档临时副本尽力清理、失败只忽略，不能让已完成的还原报错
        let _ = temp.close();
        Ok(res)
    }
    pub fn launch_game(&self, p: LaunchGameRequest) -> AppResult<LaunchGameResult> {
        self.guard()?;
        let cfg = &self.cfg.public;
        let game = Path::new(&cfg.game_dir);
        let exe = checked(game, "StardewModdingAPI.exe")?;
        if !exe.is_file() {
            return Err(AppError::not_found("找不到 StardewModdingAPI.exe"));
        }
        let folder = p.save_folder_override.or(self
            .list_profiles()?
            .into_iter()
            .find(|p| p.is_active)
            .and_then(|p| p.bound_save_folder));
        let mut result = LaunchGameResult::default();
        // 闪退排查期间每轮都要启动游戏：开始排查时已经给所有存档备份过，不再每轮重复备份。
        let bisecting = self.db.get::<Value>("bisect", "current")?.is_some();
        if (p.backup_bound_save || cfg.auto_backup_save_on_launch) && !bisecting {
            if let Some(f) = folder {
                result.backup_created = Some(self.backup_save(BackupSaveRequest {
                    save_folder: f,
                    label: Some("启动前备份".into()),
                })?)
            } else {
                result.warning = Some("未绑定存档，跳过备份".into())
            }
        }
        let args = shell_words::split(p.extra_args.as_deref().unwrap_or(&cfg.launch_args))
            .map_err(|_| invalid())?;
        let app = self.app.clone();
        let log = self.logs.join("SMAPI-latest.txt");
        let (root, logs) = (self.root.clone(), self.logs.clone());
        let mut last = stamp(&log).ok();
        let launched = std::time::SystemTime::now();
        let started = Instant::now();
        let mut child = std::process::Command::new(exe)
            .current_dir(game)
            .args(args)
            .spawn()?;
        result.launched = true;
        result.pid = Some(child.id());
        event(
            &app,
            "game_status_changed",
            "",
            1,
            1,
            "SMAPI 已启动",
            Some(json!({"game_running":true,"running":true,"pid":result.pid})),
        );
        tauri::async_runtime::spawn(async move {
            let mut following = true;
            let exit_code;
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                match child.try_wait() {
                    Ok(None) => {}
                    Ok(Some(status)) => {
                        exit_code = status.code().map(i64::from);
                        break;
                    }
                    Err(_) => {
                        exit_code = None;
                        break;
                    }
                }
                if following && stamp(&log).ok() != last {
                    last = stamp(&log).ok();
                    if let Ok(r) = smapi_log::parse(&log, &[]) {
                        following = r.total_load_ms.is_none();
                        event(
                            &app,
                            "smapi_launch_update",
                            "",
                            usize::from(!following),
                            1,
                            "SMAPI 加载进度",
                            Some(
                                json!({"mods":r.loaded_mod_count,"packs":r.content_pack_count,"errors":r.errors.len(),"warnings":r.warnings.len(),"load_ms":r.total_load_ms,
                                "phase":if following {"loading"} else {"ready"}}),
                            ),
                        )
                    }
                }
            }
            // V1.4：判断这次是正常退出、闪退还是说不准，结果随事件发给前端，也存一份供二分排查读取。
            let verdict = crash::record_exit(
                &root,
                &logs,
                exit_code,
                launched,
                started.elapsed().as_secs(),
            );
            event(
                &app,
                "game_status_changed",
                "",
                0,
                1,
                &verdict.title_zh,
                Some(json!({"game_running":false,"running":false,"exit":verdict})),
            )
        });
        Ok(result)
    }
}
