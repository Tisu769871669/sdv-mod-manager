use super::*;
use rayon::prelude::*;
use scanner::field;
use std::io::Read;

pub(super) fn seed_exclusive_groups(db: &db::Db) -> AppResult<()> {
    const SEEDED: &str = "seeded_extra_exclusive_groups";
    db.transaction(|| {
        let insert = |id: &str, name: &str, description: &str, icon: &str, is_builtin| {
            let group = ExclusiveGroup {
                id: id.into(),
                name: name.into(),
                description: description.into(),
                icon: icon.into(),
                allow_none: true,
                is_builtin,
                ..Default::default()
            };
            db.0.execute(
                "INSERT OR IGNORE INTO exclusive_groups(id,body) VALUES (?1,?2)",
                [id, &serde_json::to_string(&group)?],
            )?;
            Ok::<_, AppError>(())
        };
        insert("farm_maps", "农场地图", "", "map", true)?;
        // 只在首次升级时补齐可删除的组，保留同名 ID 下已有的成员和设置。
        if db.get::<bool>("meta", SEEDED)? != Some(true) {
            insert(
                "greenhouses",
                "温室地图",
                "同时仅启用一个温室替换地图（避免 Maps/Greenhouse 互相覆盖）",
                "home",
                false,
            )?;
            insert(
                "ui_themes",
                "UI 美化",
                "同时仅启用一套界面/菜单皮肤美化（避免 LooseSprites UI 贴图冲突）",
                "palette",
                false,
            )?;
            db.put("meta", SEEDED, &true)?;
        }
        Ok(())
    })
}

// 同一套件内合并 CP 组件。键用于去重，值保留目标的原始大小写供界面展示。
#[derive(Default)]
struct Patches {
    loads: BTreeMap<String, String>,
    images: BTreeMap<String, String>,
    full_ui_target: bool,
    additional_farms: bool,
    custom_farm: bool,
    names: Vec<String>,
    farm_folder: bool,
    pif: bool,
    expansion: bool,
}

type Match = Option<(f64, String)>;

fn ui_target(key: &str) -> bool {
    let core = re!(
        r"^(?:loosesprites/(?:cursors2?|billboard|dialogbox|letterbg|junimonote|book_animation|font_.*|daybg|chatbox)|maps/menutiles|minigames/titlebuttons)$"
    );
    core.is_match(key)
}

fn static_includes(paths: &mut Vec<String>, from: &str) {
    // 动态表达式内部也可包含逗号，不能把其中的备选项当成独立静态路径。
    let from = re!(r"\{\{[^}]*\}\}").replace_all(from, "{{}}");
    for rel in from.split(',').map(str::trim) {
        if paths.len() >= 12 {
            break;
        }
        if rel.contains("{{") || rel.contains("}}") || !rel.to_ascii_lowercase().ends_with(".json")
        {
            continue;
        }
        let rel = rel.replace('\\', "/");
        let rel = rel.trim_start_matches("./");
        if !paths.iter().any(|p| p.eq_ignore_ascii_case(rel)) {
            paths.push(rel.to_owned());
        }
    }
}

impl Patches {
    fn inspect(root: &Path, suite: &ModSuite, farm: bool) -> Option<Self> {
        if suite.priority_tier == "framework"
            || suite.localization_mode == "standalone_translation_mod"
        {
            return None;
        }
        let at = re!(r"(?i)^\.*(?:\[at\]|\(at\))");
        if !farm && at.is_match(suite.display_name.trim()) {
            return None;
        }
        let mut patches = Self {
            expansion: matches!(
                suite.category.as_str(),
                "[1]SVE" | "[1]东斯卡普" | "[1]里村" | "[1]阳莓村"
            ),
            pif: re!("(?i)pif|personal indoor farm").is_match(&suite.category),
            ..Default::default()
        };
        for c in &suite.components {
            let Ok(dir) = checked(root, &c.rel_path) else {
                continue;
            };
            let Ok(manifest) = checked(&dir, "manifest.json").and_then(jsonc::read) else {
                continue;
            };
            let has_entry_dll = field(&manifest, "EntryDll")
                .as_str()
                .is_some_and(|dll| !dll.trim().is_empty());
            let pack = field(field(&manifest, "ContentPackFor"), "UniqueID")
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let cp = pack == "pathoschild.contentpatcher";
            // 同一套件可能包含辅助 DLL 和 CP 包，跳过 DLL，继续检查其余组件。
            if has_entry_dll && !cp {
                continue;
            }
            if !farm
                && (pack == "peacefulend.alternativetextures"
                    || at.is_match(c.name.trim())
                    || at.is_match(c.folder_name.trim()))
            {
                return None;
            }
            if !cp {
                continue;
            }
            patches
                .names
                .extend([c.name.clone(), c.folder_name.clone()]);
            patches.farm_folder |= re!(r"(?i)农场地图|farm[ _-]*maps?").is_match(&c.rel_path);
            patches.pif |= re!("(?i)pif|personal indoor farm").is_match(&c.category);
            patches.read_component(&dir);
        }
        if patches.names.is_empty() {
            return None;
        }
        patches.names.push(suite.display_name.clone());
        Some(patches)
    }

    fn read_component(&mut self, dir: &Path) {
        const LIMIT: u64 = 2 * 1024 * 1024;
        let Ok(doc) = checked(dir, "content.json").and_then(jsonc::read) else {
            return;
        };
        let mut includes = Vec::new();
        self.collect(&doc, Some(&mut includes));
        // 只展开根文件的静态引用。对实际读取的字节数也设限，防止检查后文件变大。
        for rel in includes {
            let Ok(path) = checked(dir, &rel) else {
                continue;
            };
            let Ok(file) = fs::File::open(path) else {
                continue;
            };
            if !file
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= LIMIT)
            {
                continue;
            }
            let mut bytes = Vec::new();
            if file.take(LIMIT + 1).read_to_end(&mut bytes).is_ok() && bytes.len() as u64 <= LIMIT {
                if let Ok(doc) = jsonc::parse(bytes) {
                    self.collect(&doc, None);
                }
            }
        }
    }

    fn collect(&mut self, doc: &Value, mut includes: Option<&mut Vec<String>>) {
        let Some(changes) = field(doc, "Changes").as_array() else {
            return;
        };
        for change in changes {
            let Some(action) = field(change, "Action").as_str() else {
                continue;
            };
            let action = action.trim().to_ascii_lowercase();
            if action == "include" {
                if let (Some(paths), Some(from)) =
                    (includes.as_deref_mut(), field(change, "FromFile").as_str())
                {
                    static_includes(paths, from);
                }
                continue;
            }
            let Some(targets) = field(change, "Target").as_str() else {
                continue;
            };
            for raw in targets.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let target = raw.replace('\\', "/");
                let key = target.to_ascii_lowercase();
                match action.as_str() {
                    "load" | "editimage" => {
                        if action == "load" {
                            self.loads
                                .entry(key.clone())
                                .or_insert_with(|| target.clone());
                        }
                        // 角色补丁可能在多张 UI 图集上各改一个小图标（如 Rasmodia）。
                        if ui_target(&key)
                            && (action == "load" || field(change, "ToArea").is_null())
                        {
                            self.full_ui_target = true;
                        }
                        self.images.entry(key).or_insert(target);
                    }
                    "editdata" => self.additional_farms |= key == "data/additionalfarms",
                    "editmap" => {
                        // 仅在现有地图添加传送点或改瓦片的补丁不提供新农场。
                        let local_edit = (!field(change, "MapTiles").is_null()
                            || !field(change, "AddWarps").is_null())
                            && field(change, "MapProperties").is_null()
                            && field(change, "FromFile").is_null();
                        self.custom_farm |=
                            key.starts_with("maps/custom_") && key.contains("farm") && !local_edit;
                    }
                    _ => {}
                }
            }
        }
    }

    fn named(&self, regex: &regex::Regex) -> bool {
        self.names.iter().any(|s| regex.is_match(s))
    }

    fn farm_map(&self) -> Match {
        if self.pif
            || self.named(re!("(?i)pif|personal indoor farm"))
            || self.loads.keys().any(|t| {
                t.starts_with("maps/farmhouse")
                    || matches!(
                        t.as_str(),
                        "maps/greenhouse" | "maps/farmcave" | "maps/cellar"
                    )
            })
        {
            return None;
        }
        let farm = re!(
            r"^maps/(?:farm(?:_(?:standard|combat|fishing|foraging|mining|fourcorners|beach|meadowlands|wilderness|hilltop|riverland))?|\{\{[^}]*farm[^}]*\}\})$"
        );
        if let Some((_, target)) = self.loads.iter().find(|(t, _)| farm.is_match(t)) {
            Some((0.95, format!("整图覆盖原版农场 ({target}，强互斥)")))
        } else if self.additional_farms {
            Some((0.88, "新增额外农场槽位 (Data/AdditionalFarms)".into()))
        } else if self.custom_farm
            || (self.farm_folder
                && self.named(re!("(?i)farm"))
                && !self.named(re!(
                    "(?i)greenhouse|farmhouse|farmcave|cellar|cave|glade|pif|温室|农舍|洞穴|酒窖"
                )))
        {
            Some((0.82, "自定义农场地图包".into()))
        } else {
            None
        }
    }

    fn greenhouse(&self) -> Match {
        self.loads
            .contains_key("maps/greenhouse")
            .then(|| (0.95, "整图覆盖原版温室 (Maps/Greenhouse，强互斥)".into()))
    }

    fn interior(&self) -> Match {
        let reason = if self
            .loads
            .keys()
            .any(|t| re!(r"^maps/farmhouse(?:1|2|_.*)?$").is_match(t))
        {
            "整图覆盖农舍室内 (Maps/FarmHouse)"
        } else if self.loads.contains_key("maps/farmcave") {
            "整图覆盖农场洞穴 (Maps/FarmCave)"
        } else if self.loads.contains_key("maps/cellar") {
            "整图覆盖酒窖 (Maps/Cellar)"
        } else {
            return None;
        };
        Some((0.95, reason.into()))
    }

    fn ui_theme(&self) -> Match {
        let named = self.named(re!(r"(?i)(?:^|[\s_\-\[\(])ui(?:$|[\s_\-\]\)])|interface|界面美化|菜单美化|复古界面|哥特.*ui"));

        let hits: Vec<_> = self
            .images
            .iter()
            .filter(|(t, _)| ui_target(t))
            .take(2)
            .map(|(_, t)| t.as_str())
            .collect();
        if (hits.len() >= 2 && self.full_ui_target) || (named && !hits.is_empty()) {
            Some((
                0.95,
                format!("覆盖游戏界面贴图 ({}，强互斥)", hits.join("、")),
            ))
        } else if named {
            Some((0.82, "UI 界面美化包（名称匹配）".into()))
        } else {
            None
        }
    }

    fn recolor(&self) -> Match {
        let named = self.named(re!(
            "(?i)recolou?r|调色|色调|重染|earthy|vibrant pastoral|starblue|daisyniko|wittily"
        ));
        let outdoor = re!(
            r"^(?:maps/(?:.*outdoorstilesheet|.*_(?:town|beach|mountain)|paths)|terrainfeatures/(?:grass|tree).*)$"
        );
        let hits = self
            .images
            .keys()
            .filter(|t| outdoor.is_match(t))
            .take(2)
            .count();
        let tilesheet = self
            .images
            .keys()
            .any(|key| key.starts_with("maps/") && key.ends_with("outdoorstilesheet"));
        if (hits >= 2 && tilesheet) || (named && hits > 0) {
            Some((0.95, "大地图/地面重色调覆盖（强互斥）".into()))
        } else if named {
            Some((0.85, "重色调美化包（名称匹配）".into()))
        } else {
            None
        }
    }

    fn portrait(&self) -> Match {
        const NPCS: [&str; 34] = [
            "abigail",
            "alex",
            "caroline",
            "clint",
            "demetrius",
            "dwarf",
            "elliott",
            "emily",
            "evelyn",
            "george",
            "gus",
            "haley",
            "harvey",
            "jas",
            "jodi",
            "kent",
            "krobus",
            "leah",
            "leo",
            "lewis",
            "linus",
            "marnie",
            "maru",
            "pam",
            "penny",
            "pierre",
            "robin",
            "sam",
            "sandy",
            "sebastian",
            "shane",
            "vincent",
            "willy",
            "wizard",
        ];
        let mut villagers = BTreeMap::new();
        for (key, original) in &self.images {
            if let Some(name) = key.strip_prefix("portraits/") {
                let base = re!(r"(?:_(?:winter|beach|spring|summer|fall|makeup|flowerdance))+$")
                    .replace(name, "");
                if NPCS.contains(&base.as_ref()) {
                    villagers.entry(base).or_insert_with(|| {
                        original["portraits/".len()..]
                            .split('_')
                            .next()
                            .unwrap_or_default()
                    });
                }
            }
        }
        let n = villagers.len();
        if n >= 3 {
            Some((
                0.95,
                format!("批量原版 NPC 立绘替换（命中 {n} 位村民，强互斥）"),
            ))
        } else if self
            .images
            .contains_key("aedenthorn.farmerportraits/portrait")
        {
            Some((0.90, "农夫主角头像替换（FarmerPortraits 互斥）".into()))
        } else if n > 0 && (!self.expansion || self.named(re!("(?i)portrait|redraw|立绘|肖像")))
        {
            let names = villagers.into_values().collect::<Vec<_>>().join("、");
            Some((0.78, format!("单人原版村民立绘重绘（{names}）")))
        } else {
            None
        }
    }

    fn building(&self) -> Match {
        let town = self.named(re!("(?i)building|town|建筑"));
        let mut hits = vec![];
        let mut strong = false;
        for (key, target) in &self.images {
            if key.starts_with("buildings/")
                || re!(r"^maps/(?:barn|coop)[0-9]*$").is_match(key)
                || (town
                    && re!(r"^maps/(?:\{\{[^}]+\}\}|spring|summer|fall|winter)_town$")
                        .is_match(key))
            {
                strong |= matches!(key.as_str(), "buildings/houses" | "maps/barn" | "maps/coop");
                hits.push(target.as_str());
                if hits.len() == 2 {
                    break;
                }
            }
        }
        if hits.len() >= 2 || strong {
            Some((0.95, format!("CP 替换原版建筑外观 ({})", hits.join("、"))))
        } else {
            hits.first()
                .map(|t| (0.82, format!("CP 替换单类建筑外观 ({t})")))
        }
    }
}

impl Engine {
    pub fn list_exclusive_groups(&mut self) -> AppResult<Vec<ExclusiveGroup>> {
        seed_exclusive_groups(&self.db)?;
        let mut gs: Vec<ExclusiveGroup> = self.db.all("exclusive_groups")?;
        gs.sort_by_key(|g| !g.is_builtin);
        self.invalidate_library();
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
        self.invalidate_library();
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
        let classify: fn(&Patches) -> Match = match p.preset_kind.as_str() {
            "farm_map" => Patches::farm_map,
            "greenhouse" => Patches::greenhouse,
            "interior" => Patches::interior,
            "ui_theme" => Patches::ui_theme,
            "recolor" => Patches::recolor,
            "portrait" => Patches::portrait,
            "building" => Patches::building,
            _ => return Err(invalid()),
        };
        let root = self.mods().to_owned();
        let mut result: Vec<_> = self
            .lib()?
            .suites
            .par_iter()
            .filter_map(|s| {
                let patches = Patches::inspect(&root, s, p.preset_kind == "farm_map")?;
                let (confidence, reason) = classify(&patches)?;
                Some(ExclusiveCandidate {
                    suite_key: s.suite_key.clone(),
                    display_name: s.display_name.clone(),
                    category: s.category.clone(),
                    reason,
                    confidence,
                })
            })
            .collect();
        result.sort_by(|a, b| {
            b.confidence
                .total_cmp(&a.confidence)
                .then_with(|| a.display_name.cmp(&b.display_name))
        });
        Ok(result)
    }
    pub fn create_playthrough_profile(
        &mut self,
        p: CreatePlaythroughRequest,
    ) -> AppResult<PlaythroughCreateResult> {
        if p.activate_now {
            self.guard()?
        }
        self.invalidate_library();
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
