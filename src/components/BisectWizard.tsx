// 闪退二分排查向导：开始前选现象和范围 → 每轮停掉一半、启动游戏、确认结果 → 结果页一键收尾。
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  ArchiveRestore,
  Bug,
  CircleAlert,
  CircleCheck,
  CircleHelp,
  ExternalLink,
  FlaskConical,
  LoaderCircle,
  Play,
  RefreshCw,
  RotateCcw,
  SearchCheck,
  ShieldCheck,
  Split,
  TriangleAlert,
  Undo2,
} from "lucide-react";
import type { BisectFinishResult, BisectReport, BisectScope, BisectState, BisectSymptom, BisectUnitView, GameExitVerdict } from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatNumber } from "../lib/format";
import { useLaunch } from "../next/model";
import { useConfirm, useToast } from "./overlays";
import { LogIssueList } from "./LogDoctor";
import { Badge, Button, ErrorState, LoadingBlock, ProgressBar, RadioRow, Select } from "./ui";

type Answer = "bad" | "good" | "skip";

const SYMPTOMS: { value: BisectSymptom; label: string; hint: string }[] = [
  { value: "launch_crash", label: "一启动就闪退", hint: "还没到标题画面，或者刚到标题画面游戏就关了" },
  { value: "save_crash", label: "进存档后闪退或报错", hint: "能到标题画面，读档后、去某个地方或玩一会儿才出问题" },
  { value: "other", label: "其他问题", hint: "比如画面不对、某个功能失灵、日志里有红字。每轮由你自己判断有没有出现" },
];

const ROUND_KIND: Record<string, string> = {
  first_half: "先试前一半",
  second_half: "再试另一半",
  confirm: "最后确认",
};

const HOW_TO_TEST: Record<BisectSymptom, string> = {
  launch_crash: "看游戏能不能正常进到标题画面。能进就直接关掉游戏。",
  save_crash: "读取你的存档，走到之前出问题的地方看一看，然后不存档、直接关掉游戏。",
  other: "照你平时发现这个问题的方式试一下，然后不存档、直接关掉游戏。",
};

/** 管家根据退出方式预选的答案；“说不准”时不预选 */
function suggested(v: GameExitVerdict | null, symptom: BisectSymptom): Answer | null {
  if (!v) return null;
  if (v.kind === "crash") return "bad";
  if (v.kind === "normal" && symptom !== "other") return "good";
  return null;
}

function names(list: BisectUnitView[], max = 6) {
  const shown = list.slice(0, max).map((x) => `「${x.display_name}」`);
  return shown.join("、") + (list.length > max ? ` 等 ${list.length} 个` : "");
}

export function BisectPanel() {
  const { version, bump } = useApp();
  const status = useAsync(() => api.bisectStatus(), [version]);
  const [local, setLocal] = useState<BisectState | null | undefined>(undefined);
  const [finished, setFinished] = useState<BisectFinishResult | null>(null);
  useEffect(() => {
    setLocal(undefined);
  }, [status.data]);
  const st = local !== undefined ? local : status.data;
  const update = (s: BisectState | null) => {
    setLocal(s);
    bump();
  };

  if (status.error && status.data === undefined) return <ErrorState error={status.error} onRetry={status.reload} />;
  if (st === undefined) return <LoadingBlock rows={6} />;
  if (!st) return finished ? <Finished result={finished} onAgain={() => setFinished(null)} /> : <Setup onStarted={update} />;
  const done = (r: BisectFinishResult) => {
    setFinished(r);
    update(null);
  };
  return st.status === "testing" ? <Round st={st} onChange={update} onFinished={done} /> : <Result st={st} onChange={update} onFinished={done} />;
}

// ─────────────────────────── 开始前 ───────────────────────────

function Setup({ onStarted }: { onStarted: (s: BisectState) => void }) {
  const { gameRunning } = useApp();
  const toast = useToast();
  const [days, setDays] = useState(7);
  const preview = useAsync(() => api.bisectPreview({ recent_days: days }), [days]);
  const [symptom, setSymptom] = useState<BisectSymptom>("launch_crash");
  const [scope, setScope] = useState<BisectScope | null>(null);
  const [busy, setBusy] = useState(false);
  const p = preview.data;
  const sc: BisectScope = scope ?? p?.default_scope ?? "all";
  const est = p ? (sc === "recent" ? [p.estimated_rounds_recent, p.max_rounds_recent] : [p.estimated_rounds_all, p.max_rounds_all]) : null;

  const start = async () => {
    setBusy(true);
    try {
      const s = await api.bisectStart({ symptom, scope: sc, recent_days: days });
      toast.success("排查开始了", s.save_backups.length ? `已给 ${s.save_backups.length} 个存档各备份一次，第 1 轮的模组已经切换好` : "第 1 轮的模组已经切换好");
      onStarted(s);
    } catch (e) {
      toast.error("没能开始排查", e);
    } finally {
      setBusy(false);
    }
  };

  if (preview.error && !p) return <ErrorState error={preview.error} onRetry={preview.reload} />;
  return (
    <div className="grid grid-cols-1 gap-4 min-[1180px]:grid-cols-[minmax(0,1fr)_340px]" data-testid="bisect-setup">
      <section className="card min-w-0 p-5">
        <div className="mb-4 flex items-start gap-3">
          <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-accent-soft text-accent-ink">
            <Split className="size-4" />
          </span>
          <div className="min-w-0">
            <h2 className="text-title3 text-ink">用二分法找出是哪个模组惹的祸</h2>
            <p className="mt-0.5 text-footnote text-ink-3">每一轮停掉一半嫌疑模组，你启动游戏试一下、告诉管家还有没有问题，范围就缩小一半。结束后一键恢复原样。</p>
          </div>
        </div>

        <h3 className="mb-2 text-callout font-semibold text-ink">1. 出了什么问题？</h3>
        <div className="mb-5 space-y-1.5" role="radiogroup" aria-label="出了什么问题">
          {SYMPTOMS.map((x) => (
            <RadioRow key={x.value} checked={symptom === x.value} onSelect={() => setSymptom(x.value)}>
              <span className="block text-callout font-medium text-ink">{x.label}</span>
              <span className="block text-footnote text-ink-3">{x.hint}</span>
            </RadioRow>
          ))}
        </div>

        <h3 className="mb-2 text-callout font-semibold text-ink">2. 在哪些模组里找？</h3>
        {!p ? (
          <LoadingBlock rows={2} />
        ) : (
          <div className="space-y-1.5" role="radiogroup" aria-label="在哪些模组里找">
            <RadioRow checked={sc === "recent"} disabled={p.recent_count === 0} onSelect={() => setScope("recent")}>
              <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
                <span className="text-callout font-medium text-ink">
                  最近
                  <Select
                    fieldSize="sm"
                    value={days}
                    onClick={(e) => e.stopPropagation()}
                    onChange={(e) => setDays(Number(e.target.value))}
                    className="mx-1 inline-block !w-auto align-middle"
                    aria-label="最近几天"
                  >
                    {[3, 7, 14, 30].map((d) => (
                      <option key={d} value={d}>
                        {d} 天
                      </option>
                    ))}
                  </Select>
                  新装或更新的
                </span>
                <Badge size="xs" tone={p.recent_count ? "accent" : "neutral"}>
                  {p.recent_count} 个
                </Badge>
                {p.default_scope === "recent" && <Badge size="xs" plain>推荐，更快</Badge>}
              </span>
              <span className="mt-0.5 block text-footnote break-words text-ink-3">
                {p.recent_count
                  ? `问题多半是最近改动带来的：${p.recent_names.slice(0, 5).join("、")}${p.recent_count > 5 ? ` 等` : ""}。其他模组保持开着。`
                  : "这段时间管家没有装过或更新过模组"}
              </span>
            </RadioRow>
            <RadioRow checked={sc === "all"} onSelect={() => setScope("all")}>
              <span className="flex flex-wrap items-center gap-2">
                <span className="text-callout font-medium text-ink">全部启用的模组</span>
                <Badge size="xs" plain>
                  {formatNumber(p.all_count)} 个
                </Badge>
              </span>
              <span className="mt-0.5 block text-footnote text-ink-3">范围最全，多试几轮。最近没装过新东西、或者上面那种没找到时用它。</span>
            </RadioRow>
          </div>
        )}
        {est && (
          <p className="mt-4 flex items-center gap-2 rounded-ctl bg-fill px-3 py-2 text-footnote text-ink-2" data-testid="bisect-estimate">
            <FlaskConical className="size-4 shrink-0 text-ink-3" />
            <span>
              预计要试 <b className="num text-ink">{est[0]}</b> 轮左右（最多 <span className="num">{est[1]}</span> 轮），每轮启动一次游戏。
            </span>
          </p>
        )}
      </section>

      <aside className="space-y-3">
        <section className="card p-4">
          <h3 className="mb-2 flex items-center gap-2 text-callout font-semibold text-ink">
            <ShieldCheck className="size-4 text-accent-ink" />
            放心，这些都替你做好了
          </h3>
          <ul className="space-y-1.5 text-footnote text-ink-2">
            <Li>开始前把所有模组的开关状态记下来，管家中途关掉也能接着来</Li>
            <Li>{p?.saves_count ? `开始前给你的 ${p.saves_count} 个存档各备份一次` : "开始前给你的存档各备份一次"}</Li>
            <Li>只给模组文件夹改名来开关，不删任何文件；随时可以「中止并恢复原样」</Li>
            <Li>前置和依赖它的模组一起开关，不会出现「前置停了、内容包还开着」</Li>
            <Li>排查时会临时停掉一些会往存档里加东西的模组（新增物品、地点、角色的那种），所以开始前已备份全部存档，排查中存档被改过也会提醒你</Li>
            {p && p.builtin_names.length > 0 && <Li>SMAPI 自带的 {p.builtin_names.join("、")} 不参与</Li>}
          </ul>
        </section>
        <SaveWarning />
        <Button variant="primary" className="w-full" loading={busy} disabled={!p || gameRunning} title={gameRunning ? "先退出游戏" : undefined} icon={<SearchCheck className="size-4" />} onClick={start} data-testid="bisect-start">
          {gameRunning ? "先退出游戏再开始" : "备份存档并开始排查"}
        </Button>
      </aside>
    </div>
  );
}

function Li({ children }: { children: ReactNode }) {
  return (
    <li className="flex gap-2">
      <CircleCheck className="mt-0.5 size-3.5 shrink-0 text-accent-ink" />
      <span className="min-w-0">{children}</span>
    </li>
  );
}

function SaveWarning({ compact }: { compact?: boolean }) {
  return (
    <div className={cx("flex items-start gap-2 rounded-card bg-warning-soft px-4 py-3 text-footnote text-ink", compact && "py-2.5")} data-testid="bisect-save-warning">
      <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" />
      <p className="min-w-0">
        <b>排查期间不要在游戏里存档，也不要睡觉过夜</b>（睡觉会自动存档）。停掉一半模组时存的档，可能会丢掉那些模组的物品和进度。
      </p>
    </div>
  );
}

// ─────────────────────────── 每一轮 ───────────────────────────

function SavesChanged({ st, onChange }: { st: BisectState; onChange: (s: BisectState) => void }) {
  const toast = useToast();
  const { gameRunning } = useApp();
  const [busy, setBusy] = useState(false);
  if (!st.saves_changed.length) return null;
  const farms = st.save_backups.filter((b) => st.saves_changed.includes(b.save_folder)).map((b) => `「${b.farm_name}」`);
  const restore = async () => {
    setBusy(true);
    try {
      onChange(await api.bisectRestoreSaves());
      toast.success("存档已恢复到排查前的备份", "恢复前的存档也另外备份了一份");
    } catch (e) {
      toast.error("没能恢复存档", e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-card bg-danger-soft px-4 py-3 text-footnote text-ink" data-testid="bisect-saves-changed">
      <CircleAlert className="size-4 shrink-0 text-danger" />
      <p className="min-w-[200px] flex-1">
        存档 {farms.join("、") || st.saves_changed.join("、")} 在排查期间被改过了（可能在游戏里存了档或睡觉过夜）。如果是停掉模组时存的，建议恢复到排查前的备份。
      </p>
      <Button size="sm" variant="secondary" icon={<ArchiveRestore className="size-3.5" />} loading={busy} disabled={gameRunning} onClick={restore}>
        恢复到排查前的存档备份
      </Button>
    </div>
  );
}

function useFinish(onFinished: (r: BisectFinishResult) => void) {
  const toast = useToast();
  const confirm = useConfirm();
  const [busy, setBusy] = useState<string | null>(null);
  const finish = async (mode: "restore" | "keep_suspects_disabled", ask?: { title: string; message: ReactNode }) => {
    if (ask && !(await confirm({ title: ask.title, message: ask.message, confirmText: "恢复原样" }))) return;
    setBusy(mode);
    try {
      const r = await api.bisectFinish({ mode });
      toast.success(mode === "restore" ? "已恢复原样" : "已恢复，嫌疑模组保持停用", `切换了 ${r.restored_count} 个组件`);
      onFinished(r);
    } catch (e) {
      toast.error("没能恢复", e);
    } finally {
      setBusy(null);
    }
  };
  return { finish, busy };
}

function Round({ st, onChange, onFinished }: { st: BisectState; onChange: (s: BisectState) => void; onFinished: (r: BisectFinishResult) => void }) {
  const { gameRunning } = useApp();
  const toast = useToast();
  const L = useLaunch();
  const pick = suggested(st.last_exit, st.symptom);
  const [answer, setAnswer] = useState<Answer | null>(pick);
  const [busy, setBusy] = useState(false);
  const { finish, busy: finishing } = useFinish(onFinished);
  // 新的一轮或新的退出判断到达时，重新预选
  const key = `${st.round_number}|${st.history.length}|${st.last_exit?.exit_id ?? ""}`;
  useEffect(() => {
    setAnswer(pick);
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  // 每进入新的一轮回到顶部，先看清这一轮开着哪些
  const topRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    topRef.current?.scrollIntoView({ block: "start" });
  }, [st.round_number]);
  const done = st.round_number - 1;
  const total = done + st.remaining_rounds_max;
  const running = gameRunning || L.launch.phase === "starting";

  const submit = async (a: Answer | "reapply") => {
    setBusy(true);
    try {
      const s = await api.bisectAnswer({ answer: a });
      if (a === "skip") toast.info("这轮不算", "模组保持不变，再启动一次试试");
      else if (a === "reapply") toast.success("已重新应用这一轮的模组开关");
      onChange(s);
    } catch (e) {
      toast.error("没能进入下一轮", e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div ref={topRef} className="scroll-mt-4 space-y-4" data-testid="bisect-round">
      <section className="card p-5">
        <div className="flex flex-wrap items-start gap-x-4 gap-y-2">
          <div className="min-w-0 flex-1">
            <p className="flex flex-wrap items-center gap-2 text-caption text-ink-3">
              <Badge size="xs" tone="accent">
                第 {st.round_number} 轮
              </Badge>
              <span>{ROUND_KIND[st.round_kind ?? ""] ?? ""}</span>
              <span>·</span>
              <span>
                嫌疑范围还剩 <b className="num text-ink">{formatNumber(st.candidate_count)}</b> 个（共 {formatNumber(st.total_units)} 个）
              </span>
            </p>
            <h2 className="mt-1.5 text-title3 text-ink">
              这一轮开着 <span className="num">{formatNumber(st.testing.length)}</span> 个嫌疑模组，暂时停掉 <span className="num">{formatNumber(st.paused.length)}</span> 个
            </h2>
            {st.cascade_off_count > 0 && <p className="mt-0.5 text-footnote text-ink-3">另有 {formatNumber(st.cascade_off_count)} 个模组因为它们的前置被停掉，也跟着暂停了。</p>}
          </div>
          <div className="w-full max-w-[220px] shrink-0 text-right">
            <p className="text-caption text-ink-3">
              预计还要 <b className="num text-ink">{st.remaining_rounds_min === st.remaining_rounds_max ? st.remaining_rounds_min : `${st.remaining_rounds_min}–${st.remaining_rounds_max}`}</b> 轮
            </p>
            <ProgressBar value={done} max={Math.max(total, 1)} className="mt-1.5" label="排查进度" />
          </div>
        </div>
        <div className="mt-3 grid grid-cols-1 gap-2 min-[1100px]:grid-cols-2">
          <UnitList title="这一轮开着的" list={st.testing} tone="accent" />
          <UnitList title="这一轮暂时停掉的" list={st.paused} />
        </div>
      </section>

      <SaveWarning compact />
      <SavesChanged st={st} onChange={onChange} />
      {st.state_mismatch && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-card bg-warning-soft px-4 py-3 text-footnote text-ink" data-testid="bisect-mismatch">
          <CircleAlert className="size-4 shrink-0 text-warning" />
          <p className="min-w-[200px] flex-1">模组的开关状态和这一轮应有的不一样（可能中途手动开关过模组，或者切换时管家被关掉了）。先重新应用一下再启动游戏。</p>
          <Button size="sm" variant="secondary" icon={<RefreshCw className="size-3.5" />} loading={busy} disabled={gameRunning} onClick={() => submit("reapply")}>
            重新应用这一轮
          </Button>
        </div>
      )}

      <section className="card p-5">
        <Step n={1} title="启动游戏试一下">
          <p className="text-footnote text-ink-2">{HOW_TO_TEST[st.symptom]}</p>
          <p className="mt-1 text-caption text-ink-3">如果黑色窗口提示「The game crashed last time you played」，按任意键继续就行。</p>
          <Button className="mt-2.5" variant={st.last_exit ? "secondary" : "primary"} icon={running ? <LoaderCircle className="size-4 animate-spin" /> : <Play className="size-4 fill-current" />} disabled={running || L.launching} onClick={L.start} data-testid="bisect-launch">
            {running ? "游戏运行中…试完关掉游戏就行" : st.last_exit ? "再启动一次" : "启动游戏试一下"}
          </Button>
        </Step>
        <Step n={2} title="管家看到的情况">
          {st.last_exit ? (
            <ExitCard v={st.last_exit} />
          ) : (
            <p className="text-footnote text-ink-3">游戏关掉后，管家会根据退出方式和 SMAPI 日志判断这次是正常退出还是闪退，并帮你预选答案。</p>
          )}
        </Step>
        <Step n={3} title="这一轮还出问题吗？" last>
          <div className="grid grid-cols-1 gap-1.5 min-[1100px]:grid-cols-3" role="radiogroup" aria-label="这一轮的结果">
            <AnswerRow value="bad" pick={pick} answer={answer} setAnswer={setAnswer} label="还出问题" hint="闪退了，或者问题还在" />
            <AnswerRow value="good" pick={pick} answer={answer} setAnswer={setAnswer} label="正常" hint="这次没出问题" />
            <AnswerRow value="skip" pick={pick} answer={answer} setAnswer={setAnswer} label="说不准，这轮不算" hint="模组不变，再试一次" />
          </div>
          <div className="mt-3 flex flex-wrap items-center gap-2">
            <Button variant="primary" disabled={!answer || running} loading={busy} onClick={() => answer && submit(answer)} data-testid="bisect-confirm">
              {answer === "skip" ? "这轮不算，再试一次" : "确认，进入下一步"}
            </Button>
            {!st.last_exit && answer && answer !== "skip" && <span className="text-caption text-ink-3">还没启动过游戏也可以直接选，以你的判断为准</span>}
          </div>
        </Step>
      </section>

      {st.history.length > 0 && <History st={st} />}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-caption text-ink-3">中途不想查了，随时可以恢复：所有模组回到开始排查前的开关状态。</p>
        <Button
          variant="ghost"
          icon={<Undo2 className="size-4" />}
          loading={finishing === "restore"}
          disabled={gameRunning}
          onClick={() =>
            finish("restore", {
              title: "中止排查并恢复原样？",
              message: "所有模组会回到开始排查前的开关状态。已经试过的轮次不会保留。",
            })
          }
          data-testid="bisect-abort"
        >
          中止并恢复原样
        </Button>
      </div>
    </div>
  );
}

function AnswerRow({ value, pick, answer, setAnswer, label, hint }: { value: Answer; pick: Answer | null; answer: Answer | null; setAnswer: (a: Answer) => void; label: string; hint: string }) {
  return (
    <RadioRow checked={answer === value} onSelect={() => setAnswer(value)}>
      <span className="flex flex-wrap items-center gap-1.5" data-testid={`bisect-answer-${value}`}>
        <span className="text-callout font-medium text-ink">{label}</span>
        {pick === value && (
          <Badge size="xs" tone="accent">
            管家预选
          </Badge>
        )}
      </span>
      <span className="block text-caption text-ink-3">{hint}</span>
    </RadioRow>
  );
}

function Step({ n, title, children, last }: { n: number; title: string; children: ReactNode; last?: boolean }) {
  return (
    <div className={cx("relative flex gap-3", !last && "pb-5")}>
      {!last && <span className="absolute top-7 bottom-1 left-[11px] w-px bg-sep" aria-hidden />}
      <span className="num flex size-6 shrink-0 items-center justify-center rounded-full bg-fill-2 text-caption font-semibold text-ink-2">{n}</span>
      <div className="min-w-0 flex-1 pt-0.5">
        <h3 className="mb-1.5 text-callout font-semibold text-ink">{title}</h3>
        {children}
      </div>
    </div>
  );
}

const VERDICT: Record<GameExitVerdict["kind"], { icon: ReactNode; cls: string }> = {
  crash: { icon: <Bug className="size-4 text-danger" />, cls: "bg-danger-soft" },
  normal: { icon: <CircleCheck className="size-4 text-success" />, cls: "bg-accent-soft" },
  uncertain: { icon: <CircleHelp className="size-4 text-ink-3" />, cls: "bg-fill" },
};

function ExitCard({ v }: { v: GameExitVerdict }) {
  const s = VERDICT[v.kind];
  return (
    <div className={cx("rounded-ctl px-3 py-2.5", s.cls)} data-testid="bisect-exit">
      <p className="flex items-center gap-2 text-callout font-medium text-ink">
        {s.icon}
        {v.title_zh}
      </p>
      <p className="mt-1 text-footnote break-words text-ink-2">{v.reasons.join("；")}</p>
      {v.excerpt.length > 0 && <pre className="mono mt-1.5 max-h-[96px] overflow-auto text-caption break-words whitespace-pre-wrap text-ink-3">{v.excerpt.slice(-3).join("\n")}</pre>}
    </div>
  );
}

function UnitList({ title, list, tone }: { title: string; list: BisectUnitView[]; tone?: "accent" }) {
  const [open, setOpen] = useState(false);
  const shown = open ? list : list.slice(0, 8);
  return (
    <div className="min-w-0 rounded-ctl bg-fill px-3 py-2">
      <p className="mb-1 flex items-center gap-1.5 text-caption text-ink-3">
        <span className={cx("size-1.5 rounded-full", tone === "accent" ? "bg-accent" : "bg-ink-4")} />
        {title}（{formatNumber(list.length)}）
      </p>
      {list.length === 0 ? (
        <p className="text-caption text-ink-4">没有</p>
      ) : (
        <p className="text-footnote break-words text-ink-2">
          {shown.map((x) => x.display_name).join("、")}
          {list.length > 8 && (
            <button type="button" className="ml-1.5 text-caption text-accent-ink hover:underline" onClick={() => setOpen((v) => !v)}>
              {open ? "收起" : `…展开全部 ${list.length} 个`}
            </button>
          )}
        </p>
      )}
    </div>
  );
}

const ANSWER_TEXT: Record<Answer, string> = { bad: "还出问题", good: "正常", skip: "这轮不算" };

function History({ st }: { st: BisectState }) {
  return (
    <section className="card px-5 py-3" data-testid="bisect-history">
      <h3 className="mb-1.5 text-footnote font-semibold text-ink-2">已经试过的</h3>
      <ul className="divide-y divide-sep">
        {st.history.map((r, i) => (
          <li key={i} className="flex flex-wrap items-center gap-x-3 gap-y-0.5 py-1.5 text-footnote">
            <span className="num w-[52px] shrink-0 text-ink-3">第 {r.number} 轮</span>
            <span className="min-w-0 flex-1 text-ink-2">
              开着 {formatNumber(r.testing_count)} 个嫌疑模组{r.verdict_title ? ` · 管家判断：${r.verdict_title}` : ""}
            </span>
            <Badge size="xs" tone={r.answer === "bad" ? "danger" : r.answer === "good" ? "accent" : "neutral"}>
              {ANSWER_TEXT[r.answer]}
            </Badge>
          </li>
        ))}
      </ul>
    </section>
  );
}

// ─────────────────────────── 结果 ───────────────────────────

function Result({ st, onChange, onFinished }: { st: BisectState; onChange: (s: BisectState) => void; onFinished: (r: BisectFinishResult) => void }) {
  const { gameRunning, navigate, openSuite } = useApp();
  const report = useAsync(() => api.bisectReport(), [st.session_id, st.status]);
  const { finish, busy } = useFinish(onFinished);
  const r: BisectReport | undefined = report.data;
  const suspect = r?.suspects[0];
  const rounds = st.history.filter((h) => h.answer !== "skip").length;

  const fixLink = useMemo(() => {
    if (!suspect) return null;
    if (suspect.has_update) return { label: `有新版 ${suspect.latest_version ?? ""}，去更新`, run: () => navigate("updates", { tab: "queue", suiteKey: suspect.unit.suite_key }) };
    if (suspect.unofficial_url) return { label: `有非官方修复版${suspect.unofficial_version ? ` ${suspect.unofficial_version}` : ""}，去看看`, run: () => openExternalUrl(suspect.unofficial_url!) };
    return { label: "去看它的兼容情况和说明", run: () => openSuite(suspect.unit.suite_key, "guide") };
  }, [suspect, navigate, openSuite]);

  let head: ReactNode;
  if (st.status === "found") {
    head = (
      <>
        <h2 className="text-title2 text-ink">找到了：多半是「{st.suspects[0]?.display_name}」引起的</h2>
        <p className="mt-1 text-footnote text-ink-2">
          试了 {rounds} 轮。停掉它问题就不出现，开着它就出问题。{st.suspects[0] && <span className="text-ink-3">（分类：{st.suspects[0].category}）</span>}
        </p>
      </>
    );
  } else if (st.status === "conflict") {
    head = (
      <>
        <h2 className="text-title2 text-ink">两半单独都正常：多半是两组模组之间相互冲突</h2>
        <p className="mt-1 text-footnote text-ink-2">只开前一半没问题，只开后一半也没问题，两半一起开才出问题。这一版还不能继续细分到具体哪两个模组，下面是最可疑的两组。</p>
      </>
    );
  } else {
    head = (
      <>
        <h2 className="text-title2 text-ink">在排查范围里没找到</h2>
        <p className="mt-1 text-footnote text-ink-2">
          {st.scope === "recent" ? "把最近新装或更新的模组都停掉后，问题还在。多半是更早装的模组引起的，可以恢复原样后选「全部启用的模组」再查一次。" : "把能停的模组都停掉后，问题还在。可能是 SMAPI、游戏本身或 SMAPI 自带组件的问题，建议看看日志医生怎么说。"}
        </p>
      </>
    );
  }

  return (
    <div className="space-y-4" data-testid="bisect-result">
      <section className={cx("card p-5", st.status === "found" && "ring-1 ring-accent/40")}>
        <div className="flex items-start gap-3">
          <span className={cx("flex size-10 shrink-0 items-center justify-center rounded-full", st.status === "found" ? "bg-accent-soft text-accent-ink" : "bg-warning-soft text-warning")}>
            {st.status === "found" ? <SearchCheck className="size-5" /> : <CircleHelp className="size-5" />}
          </span>
          <div className="min-w-0 flex-1">{head}</div>
        </div>
        {st.status === "conflict" && (
          <div className="mt-3 grid grid-cols-1 gap-2 min-[1100px]:grid-cols-2">
            <UnitList title="第一组" list={st.conflict_a} tone="accent" />
            <UnitList title="第二组" list={st.conflict_b} />
          </div>
        )}
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <Button variant="primary" icon={<RotateCcw className="size-4" />} loading={busy === "restore"} disabled={gameRunning} onClick={() => finish("restore")} data-testid="bisect-finish-restore">
            恢复原样
          </Button>
          {st.status === "found" && (
            <Button variant="secondary" loading={busy === "keep_suspects_disabled"} disabled={gameRunning} onClick={() => finish("keep_suspects_disabled")} data-testid="bisect-finish-keep">
              恢复，但让「{st.suspects[0]?.display_name}」保持停用
            </Button>
          )}
          {fixLink && (
            <Button variant="ghost" icon={<ExternalLink className="size-4" />} onClick={fixLink.run} data-testid="bisect-fix-link">
              {fixLink.label}
            </Button>
          )}
          {st.status !== "found" && (
            <Button variant="ghost" onClick={() => navigate("diagnostics", { tab: "log" })}>
              看日志医生怎么说
            </Button>
          )}
        </div>
        {gameRunning && <p className="mt-2 text-caption text-ink-3">游戏还开着，关掉后才能恢复。</p>}
      </section>

      <SavesChanged st={st} onChange={onChange} />

      {report.loading && !r && <LoadingBlock rows={3} />}
      {suspect && (
        <section className="card p-5" data-testid="bisect-suspect">
          <h3 className="mb-2 text-callout font-semibold text-ink">关于「{suspect.unit.display_name}」</h3>
          <div className="flex flex-wrap gap-2 text-footnote">
            <Badge size="xs" plain>
              装的是 {suspect.installed_version || "未知版本"}
            </Badge>
            {suspect.has_update ? (
              <Badge size="xs" tone="accent">
                有新版 {suspect.latest_version}
              </Badge>
            ) : (
              <Badge size="xs" plain>
                没查到新版
              </Badge>
            )}
            {suspect.unofficial_url && (
              <Badge size="xs" tone="accent">
                有非官方修复版
              </Badge>
            )}
          </div>
          {suspect.compat_explain_zh && !["ok", "unknown", ""].includes(suspect.compat_status) && <p className="mt-2 text-footnote break-words text-ink-2">SMAPI 兼容列表：{suspect.compat_explain_zh}</p>}
          {suspect.log_lines.length > 0 && (
            <div className="mt-3">
              <p className="mb-1 text-caption text-ink-3">出问题那一轮的日志里提到它的地方</p>
              <pre className="mono max-h-[180px] overflow-auto rounded-ctl bg-fill px-3 py-2 text-caption break-words whitespace-pre-wrap text-ink-2">{suspect.log_lines.join("\n")}</pre>
            </div>
          )}
        </section>
      )}
      {r && r.log_excerpt.length > 0 && !suspect?.log_lines.length && (
        <section className="card p-5">
          <p className="mb-1 text-caption text-ink-3">出问题那一轮日志里最后几条报错</p>
          <pre className="mono max-h-[160px] overflow-auto rounded-ctl bg-fill px-3 py-2 text-caption break-words whitespace-pre-wrap text-ink-2">{r.log_excerpt.join("\n")}</pre>
        </section>
      )}
      {r && r.issues.length > 0 && <LogIssueList issues={r.issues} />}
      {st.history.length > 0 && <History st={st} />}
    </div>
  );
}

function Finished({ result, onAgain }: { result: BisectFinishResult; onAgain: () => void }) {
  return (
    <section className="card p-6" data-testid="bisect-finished">
      <div className="flex items-start gap-3">
        <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-accent-soft text-accent-ink">
          <CircleCheck className="size-5" />
        </span>
        <div className="min-w-0 flex-1">
          <h2 className="text-title3 text-ink">{result.kept_disabled.length ? "排查结束：其他模组已恢复原样" : "排查结束：所有模组已恢复原样"}</h2>
          <p className="mt-1 text-footnote text-ink-2">
            {result.kept_disabled.length
              ? `${names(result.kept_disabled)} 保持停用（依赖它的模组也一起停着，免得报缺前置）。以后想再开，在「我的模组」里启用就行。`
              : "所有模组都回到了开始排查前的开关状态。"}
          </p>
          {result.skipped_paths.length > 0 && (
            <p className="mt-1 text-footnote text-warning">这些组件在排查期间被移动或删除了，没能恢复：{result.skipped_paths.slice(0, 5).join("、")}</p>
          )}
          <Button className="mt-3" variant="secondary" onClick={onAgain}>
            再查一次
          </Button>
        </div>
      </div>
    </section>
  );
}
