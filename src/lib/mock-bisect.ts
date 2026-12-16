// 浏览器预览用的闪退二分排查 Mock：状态机与 Rust 端 bisect.rs 同构（第一半 / 第二半 / 确认）。
import type {
  BisectFinishResult,
  BisectPreview,
  BisectReport,
  BisectRoundView,
  BisectSaveBackup,
  BisectState,
  BisectSymptom,
  BisectScope,
  BisectUnitView,
  GameExitVerdict,
  ModComponent,
  ModSuite,
  SmapiLogIssue,
} from "./ipc-types";

interface Step {
  kind: "first_half" | "second_half" | "confirm";
  test: number[];
  other: number[];
}
type Outcome = { kind: "found"; unit: number } | { kind: "conflict"; a: number[]; b: number[] } | { kind: "not_in_scope" };
export interface Machine {
  deps: number[][];
  pos: number[];
  candidates: number[];
  base: number[];
  excluded: number[];
  step: Step | null;
  seenGood: boolean;
  outcome: Outcome | null;
  completed: number;
}

function log2ceil(n: number) {
  return n <= 1 ? 0 : Math.ceil(Math.log2(n));
}
export function estimate(n: number, seenGood: boolean): [number, number] {
  if (n === 0) return [0, 0];
  const h = log2ceil(n);
  const c = seenGood ? 0 : 1;
  return [h + c, Math.max(2 * h, h + c)];
}
function topo(deps: number[][]): number[] {
  const n = deps.length;
  const indeg = deps.map((d) => d.length);
  const users: number[][] = deps.map(() => []);
  deps.forEach((ds, u) => ds.forEach((d) => users[d].push(u)));
  const ready = indeg.map((d, i) => (d === 0 ? i : -1)).filter((i) => i >= 0);
  const done = new Array(n).fill(false);
  const order: number[] = [];
  while (ready.length) {
    const u = ready.shift()!;
    order.push(u);
    done[u] = true;
    for (const x of users[u]) if (--indeg[x] === 0) ready.push(x);
  }
  for (let i = 0; i < n; i++) if (!done[i]) order.push(i);
  const pos = new Array(n).fill(0);
  order.forEach((u, i) => (pos[u] = i));
  return pos;
}
function advance(m: Machine) {
  const c = [...m.candidates].sort((a, b) => m.pos[a] - m.pos[b]);
  m.candidates = c;
  m.step = null;
  if (c.length === 0) m.outcome = { kind: "not_in_scope" };
  else if (c.length === 1 && m.seenGood) m.outcome = { kind: "found", unit: c[0] };
  else if (c.length === 1) m.step = { kind: "confirm", test: [], other: c };
  else {
    const mid = Math.ceil(c.length / 2);
    m.step = { kind: "first_half", test: c.slice(0, mid), other: c.slice(mid) };
  }
}
export function newMachine(deps: number[][], candidates: number[], base: number[]): Machine {
  const m: Machine = { deps, pos: topo(deps), candidates, base, excluded: [], step: null, seenGood: false, outcome: null, completed: 0 };
  advance(m);
  return m;
}
export function onSet(m: Machine): Set<number> {
  if (!m.step) return new Set();
  const on = new Set([...m.base, ...m.step.test]);
  const stack = [...m.step.test];
  while (stack.length) {
    const u = stack.pop()!;
    for (const d of m.deps[u]) if (!on.has(d)) (on.add(d), stack.push(d));
  }
  for (;;) {
    const broken = [...on].filter((u) => m.deps[u].some((d) => !on.has(d)));
    if (!broken.length) break;
    broken.forEach((u) => on.delete(u));
  }
  return on;
}
function answer(m: Machine, a: "bad" | "good" | "skip") {
  const step = m.step;
  if (!step) throw new Error("done");
  if (a === "skip") return;
  m.completed++;
  if (a === "bad" && step.kind !== "confirm") {
    m.excluded.push(...step.other);
    m.candidates = step.test;
    advance(m);
  } else if (a === "good" && step.kind === "first_half") {
    m.seenGood = true;
    m.step = { kind: "second_half", test: step.other, other: step.test };
  } else if (a === "good" && step.kind === "second_half") {
    m.step = null;
    m.outcome = { kind: "conflict", a: step.other, b: step.test };
  } else if (step.kind === "confirm") {
    m.step = null;
    m.outcome = a === "good" ? { kind: "found", unit: step.other[0] } : { kind: "not_in_scope" };
  }
}
function remaining(m: Machine): [number, number] {
  if (!m.step) return [0, 0];
  if (m.step.kind === "second_half") {
    const [a, b] = estimate(m.step.test.length, true);
    return [1 + a, 1 + b];
  }
  return estimate(m.candidates.length, m.seenGood);
}

// ─────────────────────────── 会话 ───────────────────────────

interface Unit {
  suite_key: string;
  name: string;
  category: string;
  uids: string[];
}
interface RoundRec {
  number: number;
  kind: Step["kind"];
  testing_count: number;
  answer: "bad" | "good" | "skip";
  verdict: GameExitVerdict | null;
}
interface Session {
  id: string;
  started_at: string;
  symptom: BisectSymptom;
  scope: BisectScope;
  recent_days: number | null;
  units: Unit[];
  m: Machine;
  snapshot: Map<string, boolean>;
  save_backups: BisectSaveBackup[];
  round_started_at: string;
  rounds: RoundRec[];
  culprit: number;
}

export interface BisectHost {
  suites: () => ModSuite[];
  setEnabled: (c: ModComponent, on: boolean) => boolean;
  commit: (changed: number, kind: "bisect" | "bisect_restore") => string | null;
  lastExit: () => GameExitVerdict | null;
  saves: () => { folder_name: string; farm_name: string }[];
  backup: (folder: string) => string;
  /** 最近 N 天装过的套件 */
  recent: (days: number) => Set<string>;
}

let session: Session | null = null;
const builtin = (c: ModComponent) => c.unique_id.toLowerCase().startsWith("smapi.");
const iso = () => new Date().toISOString();

function buildUnits(suites: ModSuite[]) {
  const units: Unit[] = [];
  const byUid = new Map<string, number>();
  const comps: ModComponent[][] = [];
  for (const s of suites) {
    const cs = s.components.filter((c) => c.enabled && !builtin(c));
    if (!cs.length) continue;
    cs.forEach((c) => byUid.set(c.unique_id.toLowerCase(), units.length));
    units.push({ suite_key: s.suite_key, name: s.display_name, category: s.category, uids: cs.map((c) => c.unique_id) });
    comps.push(cs);
  }
  const deps = comps.map((cs, i) => [
    ...new Set(
      cs
        .flatMap((c) => c.dependencies)
        .filter((d) => d.is_required || d.is_content_pack_for)
        .map((d) => byUid.get(d.unique_id.toLowerCase()))
        .filter((d): d is number => d !== undefined && d !== i),
    ),
  ]);
  return { units, deps };
}

function compsByUid(host: BisectHost) {
  const m = new Map<string, ModComponent>();
  for (const s of host.suites()) for (const c of s.components) m.set(c.unique_id, c);
  return m;
}
function applyTargets(host: BisectHost, targets: Map<string, boolean>, kind: "bisect" | "bisect_restore") {
  const cs = compsByUid(host);
  let n = 0;
  for (const [uid, on] of targets) {
    const c = cs.get(uid);
    if (c && host.setEnabled(c, on)) n++;
  }
  return { job: n ? host.commit(n, kind) : null, n };
}
function roundTargets(s: Session) {
  const on = onSet(s.m);
  const t = new Map<string, boolean>();
  s.units.forEach((u, i) => u.uids.forEach((uid) => t.set(uid, on.has(i))));
  return t;
}
function view(s: Session, i: number): BisectUnitView {
  const u = s.units[i];
  return { suite_key: u.suite_key, display_name: u.name, category: u.category, component_count: u.uids.length };
}
const sortViews = (v: BisectUnitView[]) => v.sort((a, b) => a.display_name.localeCompare(b.display_name, "zh-CN"));

/** 当前这一轮要测的模组里，Mock 设定的「元凶」是否开着 */
export function mockCulpritEnabled(host: BisectHost): boolean | null {
  if (!session) return null;
  const cs = compsByUid(host);
  return session.units[session.culprit].uids.some((uid) => cs.get(uid)?.enabled);
}
export function mockBisectActive() {
  return !!session && !session.m.outcome;
}

function state(host: BisectHost, s: Session): BisectState {
  const m = s.m;
  const views = (xs: number[]) => sortViews(xs.map((i) => view(s, i)));
  const on = onSet(m);
  const cand = m.step ? new Set([...m.step.test, ...m.step.other]) : new Set<number>();
  const testing = [...cand].filter((u) => on.has(u));
  const paused = [...cand].filter((u) => !on.has(u));
  const cascade = s.units.filter((_, u) => !cand.has(u) && !on.has(u) && !m.excluded.includes(u)).length;
  const [rmin, rmax] = remaining(m);
  const last = host.lastExit();
  const o = m.outcome;
  const changed = typeof localStorage !== "undefined" && localStorage.getItem("sdv.mock.savesChanged") === "1" && s.save_backups.length ? [s.save_backups[0].save_folder] : [];
  const cs = compsByUid(host);
  const targets = roundTargets(s);
  return {
    session_id: s.id,
    started_at: s.started_at,
    symptom: s.symptom,
    scope: s.scope,
    recent_days: s.recent_days,
    status: !o ? "testing" : o.kind,
    round_number: m.completed + 1,
    round_kind: m.step?.kind ?? null,
    testing: views(testing),
    paused: views(paused),
    cascade_off_count: cascade,
    candidate_count: m.candidates.length,
    total_units: s.units.length,
    remaining_rounds_min: rmin,
    remaining_rounds_max: rmax,
    history: s.rounds.map(
      (r): BisectRoundView => ({ number: r.number, kind: r.kind, testing_count: r.testing_count, answer: r.answer, verdict_kind: r.verdict?.kind ?? null, verdict_title: r.verdict?.title_zh ?? null }),
    ),
    suspects: o?.kind === "found" ? [view(s, o.unit)] : [],
    conflict_a: o?.kind === "conflict" ? views(o.a) : [],
    conflict_b: o?.kind === "conflict" ? views(o.b) : [],
    save_backups: s.save_backups,
    saves_changed: changed,
    last_exit: m.step && last && last.launched_at >= s.round_started_at ? last : null,
    state_mismatch: !!m.step && [...targets].some(([uid, want]) => (cs.get(uid)?.enabled ?? want) !== want),
    skipped_paths: [],
  };
}

export function mockBisect(host: BisectHost) {
  const need = () => {
    if (!session) throw { error: "NOT_FOUND", message: "没有进行中的排查", details: null };
    return session;
  };
  return {
    bisect_preview: (p: { recent_days?: number | null }): BisectPreview => {
      const days = p.recent_days ?? 7;
      const { units } = buildUnits(host.suites());
      const rec = host.recent(days);
      const recent = units.filter((u) => rec.has(u.suite_key));
      const [ea, ma] = estimate(units.length, false);
      const [er, mr] = estimate(recent.length, false);
      return {
        all_count: units.length,
        recent_count: recent.length,
        recent_days: days,
        recent_names: recent.slice(0, 30).map((u) => u.name),
        default_scope: recent.length ? "recent" : "all",
        estimated_rounds_all: ea,
        max_rounds_all: ma,
        estimated_rounds_recent: er,
        max_rounds_recent: mr,
        saves_count: host.saves().length,
        builtin_names: host
          .suites()
          .flatMap((s) => s.components)
          .filter((c) => c.enabled && builtin(c))
          .map((c) => c.name),
      };
    },
    bisect_start: (p: { symptom: BisectSymptom; scope: BisectScope; recent_days?: number | null }): BisectState => {
      if (session) throw { error: "INVALID_INPUT", message: "已经有一次排查在进行，请先在问题修复页继续或结束它", details: null };
      const days = p.recent_days ?? 7;
      const suites = host.suites();
      const { units, deps } = buildUnits(suites);
      const rec = host.recent(days);
      const idx = units.map((_, i) => i);
      const candidates = p.scope === "all" ? idx : idx.filter((i) => rec.has(units[i].suite_key));
      const base = idx.filter((i) => !candidates.includes(i));
      if (!candidates.length) throw { error: "INVALID_INPUT", message: "最近没有新装或更新的模组，请选「全部启用的模组」", details: null };
      const snapshot = new Map<string, boolean>();
      for (const s of suites) for (const c of s.components) snapshot.set(c.unique_id, c.enabled);
      // Mock 的「元凶」：范围里有日志报错、又没人依赖的模组；没有就取中间偏后的一个
      const used = new Set(deps.flat());
      const errKeys = new Set(suites.filter((s) => s.smapi_log_error_count > 0).map((s) => s.suite_key));
      const culprit = candidates.find((i) => errKeys.has(units[i].suite_key) && !used.has(i)) ?? candidates[Math.floor(candidates.length * 0.62)];
      const s: Session = {
        id: `bisect-${Date.now().toString(36)}`,
        started_at: iso(),
        symptom: p.symptom,
        scope: p.scope,
        recent_days: p.scope === "recent" ? days : null,
        units,
        m: newMachine(deps, candidates, base),
        snapshot,
        save_backups: host.saves().map((sv) => ({ save_folder: sv.folder_name, farm_name: sv.farm_name, backup_id: host.backup(sv.folder_name) })),
        round_started_at: "",
        rounds: [],
        culprit,
      };
      applyTargets(host, roundTargets(s), "bisect");
      s.round_started_at = iso();
      session = s;
      return state(host, s);
    },
    bisect_status: (): BisectState | null => (session ? state(host, session) : null),
    bisect_answer: (p: { answer: "bad" | "good" | "skip" | "reapply" }): BisectState => {
      const s = need();
      if (p.answer === "reapply") {
        applyTargets(host, roundTargets(s), "bisect");
        s.round_started_at = iso();
        return state(host, s);
      }
      const step = s.m.step;
      if (!step) throw { error: "INVALID_INPUT", message: "排查已经有结果了", details: null };
      const on = onSet(s.m);
      const last = host.lastExit();
      s.rounds.push({
        number: s.m.completed + 1,
        kind: step.kind,
        testing_count: [...step.test, ...step.other].filter((u) => on.has(u)).length,
        answer: p.answer,
        verdict: last && last.launched_at >= s.round_started_at ? last : null,
      });
      answer(s.m, p.answer);
      if (p.answer !== "skip" && s.m.step) applyTargets(host, roundTargets(s), "bisect");
      s.round_started_at = iso();
      return state(host, s);
    },
    bisect_restore_saves: (): BisectState => {
      const s = need();
      if (typeof localStorage !== "undefined") localStorage.removeItem("sdv.mock.savesChanged");
      return state(host, s);
    },
    bisect_report: (): BisectReport => {
      const s = need();
      const o = s.m.outcome;
      const suites = host.suites();
      const suspects =
        o?.kind === "found"
          ? [o.unit].map((i) => {
              const v = view(s, i);
              const su = suites.find((x) => x.suite_key === v.suite_key);
              return {
                unit: v,
                installed_version: su?.installed_version ?? "",
                has_update: !!su?.has_base_update,
                latest_version: su?.latest_version ?? null,
                base_url: su?.base_url ?? null,
                compat_status: su?.compat?.status ?? "unknown",
                compat_explain_zh: su?.compat?.explain_zh ?? "",
                unofficial_url: su?.compat?.unofficial_url ?? null,
                unofficial_version: su?.compat?.unofficial_version ?? null,
                log_lines: [
                  `[20:03:40 ERROR ${v.display_name}] This mod failed in the GameLoop.UpdateTicked event. Technical details:`,
                  `NullReferenceException: Object reference not set to an instance of an object.`,
                  `   at ${v.display_name.replace(/\W/g, "")}.ModEntry.OnUpdateTicked(Object sender, UpdateTickedEventArgs e)`,
                ],
              };
            })
          : [];
      const issues: SmapiLogIssue[] = suspects.map((x) => ({
        rule_id: "event_error",
        severity: "error",
        title_zh: `「${x.unit.display_name}」在游戏运行中反复出错`,
        what_zh: "它在每一帧的更新里都抛出了错误，SMAPI 多次尝试恢复失败后关掉了游戏。",
        cause_zh: "常见原因是模组版本和当前游戏或前置不匹配。",
        fix_zh: "先看看有没有新版或非官方修复版；没有的话先停用它。",
        fix_kind: "view_compat",
        fix_suite_keys: [x.unit.suite_key],
        suite_keys: [x.unit.suite_key],
        mod_names: [x.unit.display_name],
        target_ids: ["GameLoop.UpdateTicked"],
        count: 3,
        line_numbers: [812, 815, 818],
        sample: x.log_lines[0],
      }));
      return {
        status: !o ? "testing" : o.kind,
        rounds_used: s.m.completed,
        suspects,
        conflict_a: o?.kind === "conflict" ? o.a.map((i) => view(s, i)) : [],
        conflict_b: o?.kind === "conflict" ? o.b.map((i) => view(s, i)) : [],
        log_excerpt: o?.kind === "found" ? ["[20:03:41 CRITICAL SMAPI] The game crashed when updating, and SMAPI was unable to recover the game."] : [],
        issues,
      };
    },
    /** 仅浏览器预览/测试用：按 Mock 设定的元凶自动答完所有轮次 */
    mock_bisect_autoplay: (): BisectState => {
      const s = need();
      for (let i = 0; i < 64 && s.m.step; i++) {
        const step = s.m.step;
        const on = onSet(s.m);
        const a = on.has(s.culprit) ? "bad" : "good";
        s.rounds.push({ number: s.m.completed + 1, kind: step.kind, testing_count: [...step.test, ...step.other].filter((u) => on.has(u)).length, answer: a, verdict: null });
        answer(s.m, a);
      }
      if (s.m.step) applyTargets(host, roundTargets(s), "bisect");
      return state(host, s);
    },
    bisect_finish: (p: { mode: "restore" | "keep_suspects_disabled" }): BisectFinishResult => {
      const s = need();
      const targets = new Map(s.snapshot);
      const kept: BisectUnitView[] = [];
      if (p.mode === "keep_suspects_disabled") {
        const o = s.m.outcome;
        if (o?.kind !== "found") throw { error: "INVALID_INPUT", message: "还没找到嫌疑模组", details: null };
        const off = new Set([o.unit]);
        for (;;) {
          const more = s.units.map((_, u) => u).filter((u) => !off.has(u) && s.m.deps[u].some((d) => off.has(d)));
          if (!more.length) break;
          more.forEach((u) => off.add(u));
        }
        for (const u of off) {
          s.units[u].uids.forEach((uid) => targets.set(uid, false));
          kept.push(view(s, u));
        }
      }
      const { job, n } = applyTargets(host, targets, "bisect_restore");
      session = null;
      return { restored_count: n, kept_disabled: kept, skipped_paths: [], job_id: job };
    },
  };
}
