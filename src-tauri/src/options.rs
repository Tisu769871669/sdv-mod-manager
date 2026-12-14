use super::*;
impl Engine {
    pub fn list_exclusive_groups(&mut self) -> AppResult<Vec<ExclusiveGroup>> {
        if self
            .db
            .get::<ExclusiveGroup>("exclusive_groups", "farm_maps")?
            .is_none()
        {
            self.db.put(
                "exclusive_groups",
                "farm_maps",
                &ExclusiveGroup {
                    id: "farm_maps".into(),
                    name: "农场地图".into(),
                    icon: "map".into(),
                    allow_none: true,
                    is_builtin: true,
                    ..Default::default()
                },
            )?
        }
        let mut gs: Vec<ExclusiveGroup> = self.db.all("exclusive_groups")?;
        self.library = None;
        let ss = &self.lib()?.suites;
        for g in &mut gs {
            let live: Vec<_> = ss
                .iter()
                .filter(|s| s.enabled_count > 0 && g.member_suite_keys.contains(&s.suite_key))
                .map(|s| s.suite_key.clone())
                .collect();
            g.active_suite_key = (live.len() == 1).then(|| live[0].clone());
            g.conflict_suite_keys = if live.len() > 1 { live } else { vec![] };
        }
        Ok(gs)
    }
    pub fn save_exclusive_group(
        &mut self,
        p: SaveExclusiveGroupRequest,
    ) -> AppResult<ExclusiveGroup> {
        if p.name.trim().is_empty() {
            return Err(invalid());
        }
        let id = p.id.unwrap_or_else(id);
        let builtin = id == "farm_maps";
        let mut keys = p.member_suite_keys;
        keys.sort();
        keys.dedup();
        for k in &keys {
            self.suite(k)?;
        }
        let g = ExclusiveGroup {
            id: id.clone(),
            name: if builtin {
                "农场地图".into()
            } else {
                p.name
            },
            description: p.description,
            icon: if builtin { "map".into() } else { p.icon },
            allow_none: builtin || p.allow_none,
            is_builtin: builtin,
            member_suite_keys: keys,
            ..Default::default()
        };
        self.db.put("exclusive_groups", &id, &g)?;
        self.list_exclusive_groups()?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or_else(invalid)
    }
    pub fn delete_exclusive_group(&self, p: ExclusiveGroupIdPayload) -> AppResult<SimpleOk> {
        if p.group_id == "farm_maps" {
            return Err(invalid());
        }
        self.db.del("exclusive_groups", &p.group_id)
    }
    fn choices(&mut self, group: &str, selected: Option<&str>) -> AppResult<Vec<(ModSuite, bool)>> {
        let g: ExclusiveGroup = self.db.need("exclusive_groups", group)?;
        if selected.map_or(!g.allow_none, |k| {
            !g.member_suite_keys.iter().any(|x| x == k)
        }) {
            return Err(invalid());
        }
        g.member_suite_keys
            .iter()
            .map(|k| Ok((self.suite(k)?, Some(k.as_str()) == selected)))
            .collect()
    }
    pub fn select_exclusive_option(
        &mut self,
        p: SelectExclusiveOptionRequest,
    ) -> AppResult<ExclusiveSelectResult> {
        if !p.dry_run {
            self.guard()?
        }
        self.library = None;
        let mut pairs = vec![];
        let mut r = ExclusiveSelectResult {
            group_id: p.group_id,
            selected_suite_key: p.selected_suite_key,
            ..Default::default()
        };
        for (s, on) in self.choices(&r.group_id, r.selected_suite_key.as_deref())? {
            if on {
                r.enabled_suite_keys.push(s.suite_key)
            } else {
                r.disabled_suite_keys.push(s.suite_key)
            }
            for c in s.components.iter().filter(|c| c.enabled != on) {
                pairs.push(ops::toggle_path(c, on)?)
            }
        }
        r.job_id = self.perform(&pairs, p.dry_run, "toggle", None)?;
        Ok(r)
    }
    pub fn suggest_exclusive_candidates(
        &mut self,
        p: SuggestExclusiveRequest,
    ) -> AppResult<Vec<ExclusiveCandidate>> {
        let regex = match p.preset_kind.as_str() {
            "farm_map" => re!(
                r"(?i)农场|farm map|grandpa.s farm|immersive farm|frontier farm|maps[/\\]+farm|farmtype|additionalfarms"
            ),
            "recolor" => re!("(?i)recolou?r|调色|色调|重染"),
            "portrait" => re!("(?i)portrait|肖像|立绘|头像"),
            "building" => re!("(?i)建筑|buildings?|farmhouse|农舍"),
            _ => return Err(invalid()),
        };
        let mut result = vec![];
        let root = self.mods().to_owned();
        for s in &self.lib()?.suites {
            for c in &s.components {
                let names = format!("{} {} {}", c.name, c.category, c.rel_path);
                let hit = regex.is_match(&names);
                if hit
                    || fs::read_to_string(checked(&root, &format!("{}/content.json", c.rel_path))?)
                        .is_ok_and(|v| regex.is_match(&v))
                {
                    result.push(ExclusiveCandidate {
                        suite_key: s.suite_key.clone(),
                        display_name: s.display_name.clone(),
                        category: s.category.clone(),
                        reason: if hit {
                            "名称或路径匹配"
                        } else {
                            "content.json 包含相关资源"
                        }
                        .into(),
                        confidence: if hit { 0.8 } else { 0.65 },
                    });
                    break;
                }
            }
        }
        Ok(result)
    }
    pub fn create_playthrough_profile(
        &mut self,
        p: CreatePlaythroughRequest,
    ) -> AppResult<PlaythroughCreateResult> {
        if p.activate_now {
            self.guard()?
        }
        self.library = None;
        let mut states = HashMap::new();
        for (g, k) in p.exclusive_selections {
            for (s, on) in self.choices(&g, k.as_deref())? {
                for c in s.components {
                    if states
                        .insert(profiles::key(&c), on)
                        .is_some_and(|old| old != on)
                    {
                        return Err(AppError::invalid("互斥组选择冲突"));
                    }
                }
            }
        }
        let mut profile = self.create_with(
            CreateProfileRequest {
                name: p.name,
                description: p.description,
                color: p.color,
                bound_save_folder: p.bound_save_folder,
                clone_from_profile_id: p.clone_from_profile_id,
            },
            states,
        )?;
        let switch_report = if p.activate_now {
            match self.switch_profile(SwitchProfileRequest {
                profile_id: profile.id.clone(),
                dry_run: false,
            }) {
                Ok(r) => {
                    profile.is_active = true;
                    Some(r)
                }
                Err(e) => {
                    self.delete_profile(ProfileIdPayload {
                        profile_id: profile.id,
                    })?;
                    return Err(e);
                }
            }
        } else {
            None
        };
        Ok(PlaythroughCreateResult {
            profile,
            switch_report,
        })
    }
}
