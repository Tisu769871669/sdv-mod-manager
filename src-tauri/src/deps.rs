use super::*;
pub fn newer(a: &str, b: &str) -> bool {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum Part {
        Number(u64),
        Word(String),
    }
    fn parse(s: &str) -> ([u64; 4], bool, Vec<Part>) {
        let s = s
            .trim()
            .trim_start_matches(['v', 'V'])
            .split('+')
            .next()
            .unwrap_or_default()
            .trim();
        let (main, pre) = s.split_once('-').unwrap_or((s, ""));
        let mut nums = [0; 4];
        let mut suffix = vec![];
        for (slot, part) in nums.iter_mut().zip(main.split('.')) {
            let n = part.bytes().take_while(u8::is_ascii_digit).count();
            *slot = part[..n].parse().unwrap_or_default();
            let rest = part[n..].trim();
            if !rest.is_empty() {
                suffix.push(Part::Word(rest.to_lowercase()))
            }
        }
        // 连写的修订后缀（如 4b）不能把 4 判为更新；显式的 -rc 则低于正式版。
        suffix.extend(pre.split('.').filter(|x| !x.is_empty()).map(|x| {
            x.parse()
                .map(Part::Number)
                .unwrap_or_else(|_| Part::Word(x.to_lowercase()))
        }));
        (nums, pre.is_empty(), suffix)
    }
    parse(a) > parse(b)
}
fn suggest(uid: &str) -> Option<String> {
    Some(
        scanner::known(uid)
            .map(nexus_client::page)
            .unwrap_or_else(|| "https://smapi.io/mods".into()),
    )
}
pub fn build(
    suites: &mut [ModSuite],
    mut issues: Vec<DependencyIssue>,
    api: Option<&str>,
) -> DependencyGraphResponse {
    let mut nodes = BTreeMap::new();
    let mut edges = vec![];
    for s in suites.iter() {
        for c in &s.components {
            let k = c.unique_id.to_lowercase();
            let node = DepGraphNode {
                id: c.unique_id.clone(),
                suite_key: Some(s.suite_key.clone()),
                display_name: c.name.clone(),
                category: Some(c.category.clone()),
                enabled: c.enabled,
                installed: true,
                version: Some(c.installed_version.clone()),
                priority_tier: Some(s.priority_tier.clone()),
                nexus_url: s.base_url.clone(),
                ..Default::default()
            };
            if nodes.contains_key(&k) {
                issues.push(DependencyIssue {
                    issue_type: "duplicate_unique_id".into(),
                    severity: "error".into(),
                    unique_id: c.unique_id.clone(),
                    mod_name: c.name.clone(),
                    suite_key: node.suite_key.clone(),
                    message: format!("重复 UniqueID，检查 {}", c.rel_path),
                    ..Default::default()
                });
                if !c.enabled {
                    continue;
                }
            }
            nodes.insert(k, node);
        }
    }
    for s in suites {
        for c in &mut s.components {
            let mut report = |kind: &str, msg: &str, target: Option<String>| {
                issues.push(DependencyIssue {
                    issue_type: kind.into(),
                    severity: if c.enabled { "error" } else { "warning" }.into(),
                    suite_key: Some(s.suite_key.clone()),
                    mod_name: c.name.clone(),
                    unique_id: c.unique_id.clone(),
                    message: msg.into(),
                    suggested_url: if kind == "unmet_minimum_api" {
                        Some("https://smapi.io".into())
                    } else {
                        target.as_deref().and_then(suggest)
                    },
                    target_id: target,
                })
            };
            if c.minimum_api_version
                .as_deref()
                .zip(api)
                .is_some_and(|(a, b)| newer(a, b))
            {
                report("unmet_minimum_api", "需要更高版本的 SMAPI", None)
            }
            for d in &mut c.dependencies {
                let node =
                    nodes
                        .entry(d.unique_id.to_lowercase())
                        .or_insert_with(|| DepGraphNode {
                            id: d.unique_id.clone(),
                            display_name: d.unique_id.clone(),
                            nexus_url: suggest(&d.unique_id),
                            ..Default::default()
                        });
                node.in_degree += 1;
                d.resolved_suite_key = node.suite_key.clone();
                let (status, kind, msg) = if !node.installed {
                    ("missing", "missing_required", "未安装所需前置")
                } else if !node.enabled {
                    ("disabled", "disabled_required", "前置已禁用")
                } else if d
                    .minimum_version
                    .as_deref()
                    .zip(node.version.as_deref())
                    .is_some_and(|(a, b)| newer(a, b))
                {
                    ("outdated", "outdated_dep", "前置版本过低")
                } else {
                    ("ok", "", "")
                };
                d.status = status.into();
                if status != "ok" && d.is_required {
                    report(kind, msg, Some(d.unique_id.clone()));
                    s.missing_dep_count += 1;
                    if s.localization_mode == "standalone_translation_mod"
                        && !d.is_content_pack_for
                        && !node.installed
                    {
                        report(
                            "orphan_translation",
                            "独立汉化缺少本体",
                            Some(d.unique_id.clone()),
                        )
                    }
                }
                edges.push(DepGraphEdge {
                    from_id: c.unique_id.clone(),
                    to_id: node.id.clone(),
                    is_required: d.is_required,
                    is_content_pack_for: d.is_content_pack_for,
                    minimum_version: d.minimum_version.clone(),
                    status: d.status.clone(),
                });
                if let Some(n) = nodes.get_mut(&c.unique_id.to_lowercase()) {
                    n.out_degree += 1
                }
            }
        }
    }
    DependencyGraphResponse {
        nodes: nodes.into_values().collect(),
        edges,
        issues,
    }
}
pub fn select(suites: &[ModSuite], kind: &str, targets: &[String]) -> AppResult<Vec<ModComponent>> {
    let mut selected = vec![];
    if targets.is_empty() {
        return Err(invalid());
    }
    for t in targets {
        let mut found = false;
        for s in suites {
            for c in &s.components {
                if match kind {
                    "component" => c.unique_id.eq_ignore_ascii_case(t) || c.rel_path == *t,
                    "suite" => s.suite_key == *t,
                    "category" => c.category == *t,
                    _ => return Err(invalid()),
                } {
                    found = true;
                    selected.push(c.clone())
                }
            }
        }
        if !found {
            return Err(AppError::not_found(t));
        }
    }
    selected.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    selected.dedup_by(|a, b| a.rel_path == b.rel_path);
    Ok(selected)
}
pub fn impact(
    suites: &[ModSuite],
    selected: &[ModComponent],
    cascade: bool,
) -> Vec<DependentSummary> {
    let mut ids: HashSet<_> = selected
        .iter()
        .map(|c| c.unique_id.to_lowercase())
        .collect();
    let mut result = vec![];
    loop {
        let mut added = vec![];
        for s in suites {
            for c in &s.components {
                if ids.contains(&c.unique_id.to_lowercase()) || cascade && !c.enabled {
                    continue;
                }
                if let Some(d) = c.dependencies.iter().find(|d| {
                    (!cascade || d.is_required) && ids.contains(&d.unique_id.to_lowercase())
                }) {
                    added.push(c.unique_id.to_lowercase());
                    result.push(DependentSummary {
                        suite_key: s.suite_key.clone(),
                        display_name: s.display_name.clone(),
                        unique_id: c.unique_id.clone(),
                        category: c.category.clone(),
                        enabled: c.enabled,
                        via_dependency_id: d.unique_id.clone(),
                    })
                }
            }
        }
        if !cascade || added.is_empty() {
            break;
        }
        ids.extend(added)
    }
    result
}
impl Engine {
    pub fn preview_disable_impact(
        &mut self,
        p: DisableImpactRequest,
    ) -> AppResult<DisableImpactResponse> {
        let (active_bound_save_folder, active_bound_save_farm_name) =
            self.active_bound_save_info()?;
        let ss = &self.lib()?.suites;
        let cs = select(ss, &p.target_type, &p.targets)?;
        let enabled_targets: Vec<ModComponent> = cs.iter().filter(|c| c.enabled).cloned().collect();
        let save_content_risks = save_content::risks_for_disabling(ss, &enabled_targets);
        Ok(DisableImpactResponse {
            target_component_count: cs.len() as _,
            affected_dependents: impact(ss, &cs, true),
            save_content_risks,
            active_bound_save_folder,
            active_bound_save_farm_name,
        })
    }
    pub fn get_dependency_graph(&mut self) -> AppResult<DependencyGraphResponse> {
        Ok(self.lib()?.graph.clone())
    }
    pub fn component(&mut self, uid: &str) -> AppResult<ModComponent> {
        let mut cs = self
            .lib()?
            .suites
            .iter()
            .flat_map(|s| &s.components)
            .filter(|c| c.unique_id.eq_ignore_ascii_case(uid));
        let c = cs.next().ok_or_else(|| AppError::not_found(uid))?;
        if cs.next().is_some() {
            return Err(AppError::invalid("组件 ID 重复，请先消除冲突"));
        }
        Ok(c.clone())
    }
}
