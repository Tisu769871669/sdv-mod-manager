//! V1.4 闪退二分排查。
//!
//! 每轮停掉一半嫌疑模组，玩家启动游戏试一下，告诉管家「还出问题 / 正常 / 说不准」，范围减半。
//! - 单位是“套件”（一个模组的所有组件一起开关）；SMAPI 自带组件和管家内置模组不参与，也不进快照；
//! - 开着的模组，它必需的前置（含内容包的框架）一定开着；前置被停掉时，依赖它的模组一起停；
//! - 开始时把所有组件的启用状态、所有存档的备份记进数据库，管家重启后能继续，随时能恢复原样；
//! - 启用/停用都走现有的事务切换（`.` 前缀改名），不删任何文件。
//!
//! 状态机（`Machine`）是纯数据，不碰文件系统，便于单测：
//! - 嫌疑集合 C、始终开着的基础集合 E、已排除（保持停用）的集合 X；
//! - 第一半：开 E∪A（A 是按“前置在前”排序后的前一半，前置都在 A 里），停 B。
//!   还出问题 → C=A；正常 → 再试第二半；
//! - 第二半：开 E∪B（B 需要的前置照样开），停 A。还出问题 → C=B；正常 → 两半单独都正常，
//!   多半是两组之间相互冲突，如实报告这两组；
//! - 只剩一个时：如果中途有过“正常”的一轮，E 已知没问题，直接得出结论；否则再试一轮
//!   “只停它”确认，还出问题说明问题不在排查范围里。
use super::*;
use serde::{Deserialize, Serialize};

/// 单元之间的必需依赖：`deps[u]` 是 u 开着时必须开着的单元。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Step {
    /// `first_half` / `second_half` / `confirm`
    pub kind: String,
    /// 这一轮要试的（开着的）嫌疑单元
    pub test: Vec<usize>,
    /// 这一轮停掉的嫌疑单元
    pub other: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Found { unit: usize },
    Conflict { a: Vec<usize>, b: Vec<usize> },
    NotInScope,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Machine {
    pub deps: Vec<Vec<usize>>,
    /// 拓扑位置：前置排在前面
    pub pos: Vec<usize>,
    pub candidates: Vec<usize>,
    pub base: Vec<usize>,
    pub excluded: Vec<usize>,
    pub step: Option<Step>,
    pub seen_good: bool,
    pub outcome: Option<Outcome>,
    /// 已经算数的轮数（不含“说不准”）
    pub completed: u32,
}

fn log2_ceil(n: usize) -> u32 {
    if n <= 1 {
        0
    } else {
        usize::BITS - (n - 1).leading_zeros()
    }
}
/// 从 n 个嫌疑开始，预计还要几轮（最少、最多）。
pub fn estimate(n: usize, seen_good: bool) -> (u32, u32) {
    if n == 0 {
        return (0, 0);
    }
    let h = log2_ceil(n);
    let confirm = u32::from(!seen_good);
    (h + confirm, (2 * h).max(h + confirm))
}

/// 按依赖排拓扑序（前置在前）；有环时剩下的按原顺序接在后面。
fn topo(deps: &[Vec<usize>]) -> Vec<usize> {
    let n = deps.len();
    let mut indeg = vec![0usize; n];
    let mut users = vec![vec![]; n];
    for (u, ds) in deps.iter().enumerate() {
        for &d in ds {
            indeg[u] += 1;
            users[d].push(u);
        }
    }
    let mut ready: std::collections::VecDeque<usize> = (0..n).filter(|&u| indeg[u] == 0).collect();
    let mut order = vec![];
    let mut done = vec![false; n];
    while let Some(u) = ready.pop_front() {
        order.push(u);
        done[u] = true;
        for &x in &users[u] {
            indeg[x] -= 1;
            if indeg[x] == 0 {
                ready.push_back(x);
            }
        }
    }
    order.extend((0..n).filter(|&u| !done[u]));
    let mut pos = vec![0; n];
    for (i, u) in order.into_iter().enumerate() {
        pos[u] = i;
    }
    pos
}

impl Machine {
    pub fn new(deps: Vec<Vec<usize>>, candidates: Vec<usize>, base: Vec<usize>) -> Self {
        let pos = topo(&deps);
        let mut m = Machine {
            deps,
            pos,
            candidates,
            base,
            ..Default::default()
        };
        m.advance();
        m
    }
    fn advance(&mut self) {
        let mut c = self.candidates.clone();
        c.sort_by_key(|&u| self.pos[u]);
        self.candidates = c.clone();
        self.step = None;
        match c.len() {
            0 => self.outcome = Some(Outcome::NotInScope),
            1 if self.seen_good => self.outcome = Some(Outcome::Found { unit: c[0] }),
            1 => {
                self.step = Some(Step {
                    kind: "confirm".into(),
                    test: vec![],
                    other: c,
                })
            }
            n => {
                let mid = n.div_ceil(2);
                self.step = Some(Step {
                    kind: "first_half".into(),
                    test: c[..mid].to_vec(),
                    other: c[mid..].to_vec(),
                })
            }
        }
    }
    /// 这一轮应当开着的单元：基础集合 + 要试的 + 它们需要的前置；前置没开的再连带停掉。
    pub fn on_set(&self) -> HashSet<usize> {
        let Some(step) = &self.step else {
            return HashSet::new();
        };
        let mut on: HashSet<usize> = self.base.iter().chain(&step.test).copied().collect();
        let mut stack = step.test.clone();
        while let Some(u) = stack.pop() {
            for &d in &self.deps[u] {
                if on.insert(d) {
                    stack.push(d);
                }
            }
        }
        loop {
            let broken: Vec<usize> = on
                .iter()
                .copied()
                .filter(|&u| self.deps[u].iter().any(|d| !on.contains(d)))
                .collect();
            if broken.is_empty() {
                break;
            }
            for u in broken {
                on.remove(&u);
            }
        }
        on
    }
    /// 玩家的回答：`bad` 还出问题 / `good` 正常 / `skip` 这轮不算
    pub fn answer(&mut self, answer: &str) -> AppResult<()> {
        let Some(step) = self.step.clone() else {
            return Err(AppError::invalid("排查已经有结果了"));
        };
        match (step.kind.as_str(), answer) {
            (_, "skip") => return Ok(()),
            ("first_half" | "second_half", "bad") => {
                self.completed += 1;
                self.excluded.extend(&step.other);
                self.candidates = step.test;
                self.advance();
            }
            ("first_half", "good") => {
                self.completed += 1;
                self.seen_good = true;
                self.step = Some(Step {
                    kind: "second_half".into(),
                    test: step.other,
                    other: step.test,
                });
            }
            ("second_half", "good") => {
                self.completed += 1;
                self.step = None;
                self.outcome = Some(Outcome::Conflict {
                    a: step.other,
                    b: step.test,
                });
            }
            ("confirm", "good") => {
                self.completed += 1;
                self.step = None;
                self.outcome = Some(Outcome::Found {
                    unit: step.other[0],
                });
            }
            ("confirm", "bad") => {
                self.completed += 1;
                self.step = None;
                self.outcome = Some(Outcome::NotInScope);
            }
            _ => return Err(invalid()),
        }
        Ok(())
    }
    /// 预计还要几轮（含当前这一轮）
    pub fn remaining(&self) -> (u32, u32) {
        let Some(step) = &self.step else {
            return (0, 0);
        };
        if step.kind == "second_half" {
            let (a, b) = estimate(step.test.len(), true);
            return (1 + a, 1 + b);
        }
        estimate(self.candidates.len(), self.seen_good)
    }
}

// ─────────────────────────── 引擎部分 ───────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct UnitRec {
    suite_key: String,
    name: String,
    category: String,
    /// 组件的规范路径（去掉 `.` 前缀，小写），开关时据此找到当前目录
    paths: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RoundRec {
    number: u32,
    kind: String,
    testing_count: u64,
    answer: String,
    verdict: Option<GameExitVerdict>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Session {
    id: String,
    started_at: String,
    symptom: String,
    scope: String,
    recent_days: Option<u32>,
    units: Vec<UnitRec>,
    machine: Machine,
    /// 开始时所有组件的启用状态（规范路径 → 是否启用）
    snapshot: Vec<(String, bool)>,
    save_backups: Vec<BisectSaveBackup>,
    /// 存档指纹（文件夹 → 文件数/大小/最晚修改时间）
    save_prints: BTreeMap<String, String>,
    /// 本轮切换完成的时间：这之后启动的游戏才算这一轮
    round_started_at: String,
    rounds: Vec<RoundRec>,
    skipped_paths: Vec<String>,
}

/// 组件目录的规范路径：每一段都去掉停用用的 `.` 前缀，统一小写（父目录被停用后嵌套子组件仍能对上快照键）。
fn canonical(rel: &str) -> String {
    rel.split(['/', '\\'])
        .map(|part| part.trim_start_matches('.').to_lowercase())
        .collect::<Vec<_>>()
        .join("/")
}
/// 组件在磁盘上是否实际会被 SMAPI 加载：Mods 根以下任意一层目录以 `.` 开头时 SMAPI 都不会进入。
fn effectively_enabled(c: &ModComponent) -> bool {
    c.enabled && !c.rel_path.split(['/', '\\']).any(|s| s.starts_with('.'))
}
/// SMAPI 自带的组件（ConsoleCommands、SaveBackup）和管家内置模组（NPC 外观选择）不参与排查：
/// 不进候选、不进快照，排查期间和收尾时都不会去开关它们。
fn builtin(c: &ModComponent) -> bool {
    c.is_builtin || c.unique_id.to_ascii_lowercase().starts_with("smapi.")
}
const DEFAULT_RECENT_DAYS: u32 = 7;
const KEY: &str = "current";

struct Units {
    units: Vec<UnitRec>,
    deps: Vec<Vec<usize>>,
}
fn build_units(suites: &[ModSuite]) -> Units {
    let mut units = vec![];
    let mut by_uid: HashMap<String, usize> = HashMap::new();
    let mut comps: Vec<Vec<&ModComponent>> = vec![];
    for s in suites {
        let cs: Vec<&ModComponent> = s
            .components
            .iter()
            .filter(|c| effectively_enabled(c) && !builtin(c))
            .collect();
        if cs.is_empty() {
            continue;
        }
        let i = units.len();
        for c in &cs {
            by_uid.insert(c.unique_id.to_lowercase(), i);
        }
        units.push(UnitRec {
            suite_key: s.suite_key.clone(),
            name: s.display_name.clone(),
            category: s.category.clone(),
            paths: cs.iter().map(|c| canonical(&c.rel_path)).collect(),
        });
        comps.push(cs);
    }
    let deps = comps
        .iter()
        .enumerate()
        .map(|(i, cs)| {
            let mut ds: Vec<usize> = cs
                .iter()
                .flat_map(|c| &c.dependencies)
                .filter(|d| d.is_required || d.is_content_pack_for)
                .filter_map(|d| by_uid.get(&d.unique_id.to_lowercase()).copied())
                // 子组件目录嵌在另一单元的父目录里面时，父目录停用后 SMAPI 不会扫描子目录，视同隐式必需前置
                .chain(units[i].paths.iter().flat_map(|p| {
                    units
                        .iter()
                        .enumerate()
                        .filter(move |(_, u)| {
                            u.paths
                                .iter()
                                .any(|anc| p.len() > anc.len() && p.starts_with(&format!("{anc}/")))
                        })
                        .map(|(j, _)| j)
                }))
                .filter(|&d| d != i)
                .collect();
            ds.sort();
            ds.dedup();
            ds
        })
        .collect();
    Units { units, deps }
}

impl Engine {
    fn bisect_session(&self) -> AppResult<Option<Session>> {
        self.db.get("bisect", KEY)
    }
    /// 管家记录里最近 N 天装过或更新过的组件（规范路径）
    fn recent_paths(&self, days: u32) -> AppResult<HashSet<String>> {
        let cutoff = (chrono::Utc::now() - chrono::Duration::days(days as i64)).to_rfc3339();
        let mut out = HashSet::new();
        for j in self.db.all::<JobRecord>("jobs")? {
            if j.job_type != "install" || j.status == "rolled_back" || j.created_at < cutoff {
                continue;
            }
            let Some(u) = j
                .details_json
                .as_deref()
                .and_then(|d| serde_json::from_str::<Value>(d).ok())
            else {
                continue;
            };
            for rel in u["install"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p[0].as_str())
                .chain(
                    u["installed_ids"]
                        .as_object()
                        .into_iter()
                        .flat_map(|m| m.keys().map(String::as_str)),
                )
            {
                out.insert(canonical(rel));
            }
        }
        Ok(out)
    }
    fn bisect_folders(&self, require_complete: bool) -> AppResult<Vec<String>> {
        // 从未存过档的玩家可能还没有 Saves 目录；已存在但不可读时仍需报错。
        let root = Path::new(&self.cfg.public.saves_dir);
        if root.is_absolute() && !long_path(root).try_exists()? {
            return Ok(Vec::new());
        }
        self.save_folders_on_disk(require_complete)
    }
    fn save_prints(&self) -> AppResult<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        for name in self.bisect_folders(false)? {
            let files = staging::files(&self.save_path(&name)?)?;
            let mut size = 0;
            let mut latest = std::time::UNIX_EPOCH;
            for f in &files {
                let m = long_path(f).metadata()?;
                size += m.len();
                latest = latest.max(m.modified()?);
            }
            let ms = latest
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            out.insert(name, format!("{}|{size}|{ms}", files.len()));
        }
        Ok(out)
    }
    pub fn bisect_preview(&mut self, p: BisectPreviewRequest) -> AppResult<BisectPreview> {
        let days = p.recent_days.unwrap_or(DEFAULT_RECENT_DAYS).clamp(1, 90);
        let recent = self.recent_paths(days)?;
        let suites = self.lib()?.suites.clone();
        let u = build_units(&suites);
        let recent_units: Vec<&UnitRec> = u
            .units
            .iter()
            .filter(|x| x.paths.iter().any(|p| recent.contains(p)))
            .collect();
        let (est_all, max_all) = estimate(u.units.len(), false);
        let (est_recent, max_recent) = estimate(recent_units.len(), false);
        Ok(BisectPreview {
            all_count: u.units.len() as _,
            recent_count: recent_units.len() as _,
            recent_days: days,
            recent_names: recent_units
                .iter()
                .take(30)
                .map(|x| x.name.clone())
                .collect(),
            default_scope: if recent_units.is_empty() {
                "all"
            } else {
                "recent"
            }
            .into(),
            estimated_rounds_all: est_all,
            max_rounds_all: max_all,
            estimated_rounds_recent: est_recent,
            max_rounds_recent: max_recent,
            saves_count: self.bisect_folders(true)?.len() as _,
            builtin_names: suites
                .iter()
                .flat_map(|s| &s.components)
                .filter(|c| c.enabled && builtin(c))
                .map(|c| c.name.clone())
                .collect(),
        })
    }
    pub fn bisect_start(&mut self, p: BisectStartRequest) -> AppResult<BisectState> {
        self.guard()?;
        if self.bisect_session()?.is_some() {
            return Err(AppError::invalid(
                "已经有一次排查在进行，请先在问题修复页继续或结束它",
            ));
        }
        if !matches!(p.symptom.as_str(), "launch_crash" | "save_crash" | "other")
            || !matches!(p.scope.as_str(), "all" | "recent")
        {
            return Err(invalid());
        }
        let days = p.recent_days.unwrap_or(DEFAULT_RECENT_DAYS).clamp(1, 90);
        let recent = if p.scope == "recent" {
            self.recent_paths(days)?
        } else {
            HashSet::new()
        };
        let suites = self.lib()?.suites.clone();
        let Units { units, deps } = build_units(&suites);
        let (candidates, base): (Vec<usize>, Vec<usize>) = (0..units.len())
            .partition(|&i| p.scope == "all" || units[i].paths.iter().any(|x| recent.contains(x)));
        if candidates.is_empty() {
            return Err(AppError::invalid(if p.scope == "recent" {
                "最近没有新装或更新的模组，请选「全部启用的模组」"
            } else {
                "没有启用的模组可以排查"
            }));
        }
        let snapshot = suites
            .iter()
            .flat_map(|s| &s.components)
            .filter(|c| !builtin(c))
            .map(|c| (canonical(&c.rel_path), c.enabled))
            .collect();
        // 开始前给所有存档各备份一次
        let mut save_backups = vec![];
        for name in self.bisect_folders(true)? {
            let b = self.backup_save(BackupSaveRequest {
                save_folder: name,
                label: Some("闪退排查前自动备份".into()),
            })?;
            save_backups.push(BisectSaveBackup {
                save_folder: b.save_folder,
                farm_name: b.farm_name,
                backup_id: b.backup_id,
            });
        }
        let mut s = Session {
            id: id(),
            started_at: now(),
            symptom: p.symptom,
            scope: p.scope.clone(),
            recent_days: (p.scope == "recent").then_some(days),
            units,
            machine: Machine::new(deps, candidates, base),
            snapshot,
            save_backups,
            save_prints: self.save_prints()?,
            ..Default::default()
        };
        self.apply_round(&mut s)?;
        self.db.put("bisect", KEY, &s)?;
        self.sync_npc_looks_during_bisect();
        self.bisect_view(&s)
    }
    /// 有没有进行中（或待收尾）的排查。排查期间同步 NPC 外观时不清理 choices.json，
    /// 免得被暂时停掉的美化模组上的选择被当成失效删掉。
    pub(crate) fn bisect_in_progress(&self) -> bool {
        matches!(self.db.get::<serde_json::Value>("bisect", KEY), Ok(Some(_)))
    }
    /// 每轮切换后让 looks.json 与 save-guard.json（含 bisectActive=true）跟上当前状态；失败不影响排查。
    fn sync_npc_looks_during_bisect(&mut self) {
        let _ = self.sync_npc_looks_if_installed();
        let _ = self.sync_save_guard_after_mutation();
    }
    /// 本轮每个组件应有的启用状态（规范路径 → 是否启用）
    fn round_targets(s: &Session) -> HashMap<String, bool> {
        let on = s.machine.on_set();
        let mut out = HashMap::new();
        for (i, u) in s.units.iter().enumerate() {
            for p in &u.paths {
                out.insert(p.clone(), on.contains(&i));
            }
        }
        out
    }
    /// 把组件切换到目标状态，返回事务号；找不到的组件记进 `skipped`。
    fn apply_targets(
        &mut self,
        targets: &HashMap<String, bool>,
        kind: &str,
        skipped: &mut Vec<String>,
    ) -> AppResult<(Option<String>, usize)> {
        let comps: HashMap<String, ModComponent> = self
            .lib()?
            .suites
            .iter()
            .flat_map(|s| &s.components)
            .map(|c| (canonical(&c.rel_path), c.clone()))
            .collect();
        let mut pairs = vec![];
        let mut keys: Vec<&String> = targets.keys().collect();
        keys.sort();
        for k in keys {
            match comps.get(k) {
                Some(c) if c.enabled != targets[k] => pairs.push(ops::toggle_path(c, targets[k])?),
                Some(_) => {}
                None => {
                    if !skipped.contains(k) {
                        skipped.push(k.clone())
                    }
                }
            }
        }
        let n = pairs.len();
        Ok((self.perform(&pairs, false, kind, None)?, n))
    }
    fn apply_round(&mut self, s: &mut Session) -> AppResult<()> {
        if s.machine.step.is_none() {
            return Ok(());
        }
        let targets = Self::round_targets(s);
        self.apply_targets(&targets, "bisect", &mut s.skipped_paths)?;
        s.round_started_at = now();
        Ok(())
    }
    fn round_mismatch(&mut self, s: &Session) -> AppResult<bool> {
        if s.machine.step.is_none() {
            return Ok(false);
        }
        let targets = Self::round_targets(s);
        Ok(self
            .lib()?
            .suites
            .iter()
            .flat_map(|x| &x.components)
            .any(|c| {
                targets
                    .get(&canonical(&c.rel_path))
                    .is_some_and(|&on| on != effectively_enabled(c))
            }))
    }
    /// 本轮切换完成之后的那次游戏退出
    fn round_exit(&self, s: &Session) -> AppResult<Option<GameExitVerdict>> {
        Ok(self
            .get_last_game_exit()?
            .filter(|v| !s.round_started_at.is_empty() && v.launched_at >= s.round_started_at))
    }
    fn unit_view(&self, s: &Session, i: usize) -> BisectUnitView {
        let u = &s.units[i];
        BisectUnitView {
            suite_key: u.suite_key.clone(),
            display_name: u.name.clone(),
            category: u.category.clone(),
            component_count: u.paths.len() as _,
        }
    }
    fn bisect_view(&mut self, s: &Session) -> AppResult<BisectState> {
        let m = &s.machine;
        let views = |list: &[usize]| -> Vec<BisectUnitView> {
            let mut v: Vec<_> = list.iter().map(|&i| self.unit_view(s, i)).collect();
            v.sort_by(|a, b| {
                a.display_name
                    .to_lowercase()
                    .cmp(&b.display_name.to_lowercase())
            });
            v
        };
        let (status, suspects, conflict_a, conflict_b) = match &m.outcome {
            None => ("testing", vec![], vec![], vec![]),
            Some(Outcome::Found { unit }) => ("found", views(&[*unit]), vec![], vec![]),
            Some(Outcome::Conflict { a, b }) => ("conflict", vec![], views(a), views(b)),
            Some(Outcome::NotInScope) => ("not_in_scope", vec![], vec![], vec![]),
        };
        let on = m.on_set();
        let (testing, paused, cascade) = match &m.step {
            Some(step) => {
                let cand: HashSet<usize> = step.test.iter().chain(&step.other).copied().collect();
                let testing: Vec<usize> = cand.iter().copied().filter(|u| on.contains(u)).collect();
                let paused: Vec<usize> = cand.iter().copied().filter(|u| !on.contains(u)).collect();
                let cascade = (0..s.units.len())
                    .filter(|u| !cand.contains(u) && !on.contains(u) && !m.excluded.contains(u))
                    .count();
                (views(&testing), views(&paused), cascade)
            }
            None => (vec![], vec![], 0),
        };
        let (rmin, rmax) = m.remaining();
        let prints = self.save_prints()?;
        let saves_changed = s
            .save_prints
            .iter()
            .filter(|(k, v)| prints.get(*k) != Some(*v))
            .map(|(k, _)| k.clone())
            .collect();
        Ok(BisectState {
            session_id: s.id.clone(),
            started_at: s.started_at.clone(),
            symptom: s.symptom.clone(),
            scope: s.scope.clone(),
            recent_days: s.recent_days,
            status: status.into(),
            round_number: m.completed + 1,
            round_kind: m.step.as_ref().map(|x| x.kind.clone()),
            testing,
            paused,
            cascade_off_count: cascade as _,
            candidate_count: m.candidates.len() as _,
            total_units: s.units.len() as _,
            remaining_rounds_min: rmin,
            remaining_rounds_max: rmax,
            history: s
                .rounds
                .iter()
                .map(|r| BisectRoundView {
                    number: r.number,
                    kind: r.kind.clone(),
                    testing_count: r.testing_count,
                    answer: r.answer.clone(),
                    verdict_kind: r.verdict.as_ref().map(|v| v.kind.clone()),
                    verdict_title: r.verdict.as_ref().map(|v| v.title_zh.clone()),
                })
                .collect(),
            suspects,
            conflict_a,
            conflict_b,
            save_backups: s.save_backups.clone(),
            saves_changed,
            last_exit: if m.step.is_some() {
                self.round_exit(s)?
            } else {
                None
            },
            state_mismatch: self.round_mismatch(s)?,
            skipped_paths: s.skipped_paths.clone(),
        })
    }
    pub fn bisect_status(&mut self) -> AppResult<Option<BisectState>> {
        match self.bisect_session()? {
            Some(s) => self.bisect_view(&s).map(Some),
            None => Ok(None),
        }
    }
    pub fn bisect_answer(&mut self, p: BisectAnswerRequest) -> AppResult<BisectState> {
        self.guard()?;
        let mut s = self
            .bisect_session()?
            .ok_or_else(|| AppError::not_found("没有进行中的排查"))?;
        if p.answer == "reapply" {
            self.apply_round(&mut s)?;
            self.db.put("bisect", KEY, &s)?;
            self.sync_npc_looks_during_bisect();
            return self.bisect_view(&s);
        }
        if !matches!(p.answer.as_str(), "bad" | "good" | "skip") {
            return Err(invalid());
        }
        let step = s
            .machine
            .step
            .clone()
            .ok_or_else(|| AppError::invalid("排查已经有结果了"))?;
        let testing_count = s
            .machine
            .on_set()
            .iter()
            .filter(|u| step.test.contains(u) || step.other.contains(u))
            .count() as u64;
        let verdict = self.round_exit(&s)?;
        let mut next = s.clone();
        next.machine.answer(&p.answer)?;
        next.rounds.push(RoundRec {
            number: s.machine.completed + 1,
            kind: step.kind,
            testing_count,
            answer: p.answer.clone(),
            verdict,
        });
        if p.answer == "skip" {
            // 这轮不算：模组状态不变，下一次启动重新算这一轮
            next.round_started_at = now();
        } else {
            self.apply_round(&mut next)?;
        }
        self.db.put("bisect", KEY, &next)?;
        if p.answer != "skip" {
            self.sync_npc_looks_during_bisect();
        }
        self.bisect_view(&next)
    }
    /// 把排查期间被改过的存档恢复到排查前的备份
    pub fn bisect_restore_saves(&mut self) -> AppResult<BisectState> {
        self.guard()?;
        let mut s = self
            .bisect_session()?
            .ok_or_else(|| AppError::not_found("没有进行中的排查"))?;
        let prints = self.save_prints()?;
        for b in &s.save_backups {
            if s.save_prints.get(&b.save_folder) != prints.get(&b.save_folder) {
                self.restore_save_backup(SaveBackupIdPayload {
                    backup_id: b.backup_id.clone(),
                })?;
            }
        }
        s.save_prints = self.save_prints()?;
        self.db.put("bisect", KEY, &s)?;
        self.bisect_view(&s)
    }
    pub fn bisect_finish(&mut self, p: BisectFinishRequest) -> AppResult<BisectFinishResult> {
        self.guard()?;
        let s = self
            .bisect_session()?
            .ok_or_else(|| AppError::not_found("没有进行中的排查"))?;
        let mut targets: HashMap<String, bool> = s.snapshot.iter().cloned().collect();
        let mut kept = vec![];
        match p.mode.as_str() {
            "restore" => {}
            "keep_suspects_disabled" => {
                let Some(Outcome::Found { unit }) = s.machine.outcome else {
                    return Err(AppError::invalid("还没找到嫌疑模组"));
                };
                // 嫌疑模组 + 依赖它的模组一起保持停用，免得“前置停了、内容包还开着”。
                let mut off: HashSet<usize> = HashSet::from([unit]);
                loop {
                    let more: Vec<usize> = (0..s.units.len())
                        .filter(|u| !off.contains(u))
                        .filter(|&u| s.machine.deps[u].iter().any(|d| off.contains(d)))
                        .collect();
                    if more.is_empty() {
                        break;
                    }
                    off.extend(more);
                }
                let mut off: Vec<usize> = off.into_iter().collect();
                off.sort_by_key(|&u| (u != unit, s.units[u].name.to_lowercase()));
                for u in off {
                    for path in &s.units[u].paths {
                        targets.insert(path.clone(), false);
                    }
                    kept.push(self.unit_view(&s, u));
                }
            }
            _ => return Err(invalid()),
        }
        let mut skipped = s.skipped_paths.clone();
        let (job_id, n) = self.apply_targets(&targets, "bisect_restore", &mut skipped)?;
        self.db.del("bisect", KEY)?;
        // 排查结束：按恢复后的启用状态重新生成 looks.json，这时才清理真正失效的外观选择
        // （例如保持停用的嫌疑模组上的选择），并照常发 npc_looks_updated 通知界面。
        let _ = self.sync_npc_looks_if_installed();
        let _ = self.sync_save_guard_after_mutation();
        Ok(BisectFinishResult {
            restored_count: n as _,
            kept_disabled: kept,
            skipped_paths: skipped,
            job_id,
        })
    }
    pub fn bisect_report(&mut self) -> AppResult<BisectReport> {
        let s = self
            .bisect_session()?
            .ok_or_else(|| AppError::not_found("没有进行中的排查"))?;
        let (status, suspect_units, a, b): (&str, Vec<usize>, Vec<usize>, Vec<usize>) =
            match &s.machine.outcome {
                Some(Outcome::Found { unit }) => ("found", vec![*unit], vec![], vec![]),
                Some(Outcome::Conflict { a, b }) => ("conflict", vec![], a.clone(), b.clone()),
                Some(Outcome::NotInScope) => ("not_in_scope", vec![], vec![], vec![]),
                None => ("testing", vec![], vec![], vec![]),
            };
        // 出问题的最近一轮留下的日志副本
        let bad = s
            .rounds
            .iter()
            .rev()
            .filter(|r| r.answer == "bad")
            .find_map(|r| r.verdict.as_ref().filter(|v| v.log_snapshot.is_some()));
        let log = bad.and_then(|v| self.exit_log(v));
        let suites = self.lib()?.suites.clone();
        let related: HashSet<String> = suspect_units
            .iter()
            .chain(&a)
            .chain(&b)
            .map(|&u| s.units[u].suite_key.clone())
            .collect();
        let mut issues = vec![];
        if let Some(text) = &log {
            let r = smapi_log::parse_text(text, &suites);
            issues = r
                .issues
                .into_iter()
                .filter(|i| {
                    i.suite_keys.iter().any(|k| related.contains(k))
                        || i.fix_suite_keys.iter().any(|k| related.contains(k))
                })
                .collect();
        }
        let suspects = suspect_units
            .iter()
            .map(|&u| {
                let unit = self.unit_view(&s, u);
                let suite = suites.iter().find(|x| x.suite_key == unit.suite_key);
                let mut names: Vec<String> = vec![unit.display_name.to_lowercase()];
                if let Some(x) = suite {
                    names.extend(
                        x.components
                            .iter()
                            .flat_map(|c| [c.name.to_lowercase(), c.unique_id.to_lowercase()]),
                    );
                }
                names.retain(|n| n.chars().count() >= 3);
                let mut log_lines: Vec<String> = log
                    .as_deref()
                    .unwrap_or_default()
                    .lines()
                    .filter(|l| {
                        let l = l.to_lowercase();
                        names.iter().any(|n| l.contains(n.as_str()))
                    })
                    .map(|l| l.chars().take(300).collect())
                    .collect();
                let n = log_lines.len();
                if n > 8 {
                    log_lines.drain(..n - 8);
                }
                BisectSuspect {
                    installed_version: suite
                        .map(|x| x.installed_version.clone())
                        .unwrap_or_default(),
                    has_update: suite.is_some_and(|x| x.has_base_update),
                    latest_version: suite.and_then(|x| x.latest_version.clone()),
                    base_url: suite.and_then(|x| x.base_url.clone()),
                    compat_status: suite.map(|x| x.compat.status.clone()).unwrap_or_default(),
                    compat_explain_zh: suite
                        .map(|x| x.compat.explain_zh.clone())
                        .unwrap_or_default(),
                    unofficial_url: suite.and_then(|x| x.compat.unofficial_url.clone()),
                    unofficial_version: suite.and_then(|x| x.compat.unofficial_version.clone()),
                    log_lines,
                    unit,
                }
            })
            .collect();
        let views = |list: &[usize]| -> Vec<BisectUnitView> {
            list.iter().map(|&i| self.unit_view(&s, i)).collect()
        };
        Ok(BisectReport {
            status: status.into(),
            rounds_used: s.machine.completed,
            suspects,
            conflict_a: views(&a),
            conflict_b: views(&b),
            log_excerpt: bad.map(|v| v.excerpt.clone()).unwrap_or_default(),
            issues,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 模拟玩家：只要嫌疑单元开着就出问题
    fn run(m: &mut Machine, bad: impl Fn(&HashSet<usize>) -> bool) -> u32 {
        let mut rounds = 0;
        while m.step.is_some() {
            let on = m.on_set();
            m.answer(if bad(&on) { "bad" } else { "good" }).unwrap();
            rounds += 1;
            assert!(rounds < 64, "排查没有收敛");
        }
        rounds
    }

    #[test]
    fn finds_single_culprit_within_estimated_rounds() {
        for n in [2usize, 3, 7, 16, 450] {
            for culprit in [0, n / 3, n - 1] {
                let mut m = Machine::new(vec![vec![]; n], (0..n).collect(), vec![]);
                let (_, max) = estimate(n, false);
                let rounds = run(&mut m, |on| on.contains(&culprit));
                assert_eq!(m.outcome, Some(Outcome::Found { unit: culprit }), "n={n}");
                assert!(rounds <= max, "n={n} rounds={rounds} max={max}");
            }
        }
        // 450 个模组：最多 2×9 轮
        assert_eq!(estimate(450, false), (10, 18));
    }

    #[test]
    fn dependency_closure_keeps_frameworks_and_content_packs_consistent() {
        // 0=框架；1、2=它的内容包；3=独立模组；4=依赖 2 的扩展
        let deps = vec![vec![], vec![0], vec![0], vec![], vec![2]];
        let m = Machine::new(deps.clone(), (0..5).collect(), vec![]);
        let check = |m: &Machine| {
            let on = m.on_set();
            for u in &on {
                for d in &m.deps[*u] {
                    assert!(on.contains(d), "{u} 开着但前置 {d} 停了：{on:?}");
                }
            }
            on
        };
        // 第一半按“前置在前”切：框架和内容包不会被拆成“框架停了、内容包开着”
        let step = m.step.clone().unwrap();
        assert_eq!(step.kind, "first_half");
        for u in &step.test {
            for d in &deps[*u] {
                assert!(step.test.contains(d), "前一半应当包含自己的前置");
            }
        }
        check(&m);
        // 第二半：内容包需要的框架照样开着
        let mut m2 = m.clone();
        m2.answer("good").unwrap();
        assert_eq!(m2.step.as_ref().unwrap().kind, "second_half");
        let on = check(&m2);
        for u in &m2.step.as_ref().unwrap().test {
            assert!(on.contains(u));
        }
        // 基础集合里的内容包，前置被停时跟着停
        let mut base = Machine::new(vec![vec![], vec![0]], vec![0], vec![1]);
        assert_eq!(base.step.as_ref().unwrap().kind, "confirm");
        assert!(
            base.on_set().is_empty(),
            "框架停了，基础集合里的内容包也要停"
        );
        base.answer("good").unwrap();
        assert_eq!(base.outcome, Some(Outcome::Found { unit: 0 }));
        // 内容包出问题：框架当前置开着，最后找出的是内容包
        let mut m3 = Machine::new(deps, (0..5).collect(), vec![]);
        run(&mut m3, |on| on.contains(&4));
        assert_eq!(m3.outcome, Some(Outcome::Found { unit: 4 }));
    }

    #[test]
    fn both_halves_good_reports_conflict() {
        // 0 和 7 同时开着才出问题，第一刀正好把它们分开
        let mut m = Machine::new(vec![vec![]; 8], (0..8).collect(), vec![]);
        run(&mut m, |on| on.contains(&0) && on.contains(&7));
        match m.outcome {
            Some(Outcome::Conflict { a, b }) => {
                assert!(a.contains(&0) && b.contains(&7), "{a:?} {b:?}");
                assert_eq!(a.len() + b.len(), 8);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(m.completed, 2);
    }

    #[test]
    fn problem_outside_scope_is_reported_honestly() {
        // 只查最近装的 0..4，问题其实在基础集合里的 9
        let mut m = Machine::new(vec![vec![]; 10], (0..4).collect(), (4..10).collect());
        run(&mut m, |on| on.contains(&9));
        assert_eq!(m.outcome, Some(Outcome::NotInScope));
    }

    #[test]
    fn skip_keeps_the_same_round() {
        let mut m = Machine::new(vec![vec![]; 6], (0..6).collect(), vec![]);
        let before = m.clone();
        m.answer("skip").unwrap();
        assert_eq!(m, before);
        assert!(m.answer("nonsense").is_err());
        assert_eq!(m.remaining(), estimate(6, false));
    }
}
