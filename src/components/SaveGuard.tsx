// V1.6 R 节：进存档保护。
// 进存档时，如果这个存档用到的「会往存档里加东西」的模组没加载，内置模组会在游戏里先拦下来提醒你别存档，
// 可以选「返回标题画面（不存档）」。这里负责：整体状态（内置模组版本 / 闪退排查中）、每个存档一行保护状态、存档详情。
import { useEffect, useRef, useState } from "react";
import { LoaderCircle, RefreshCw, Settings2, ShieldAlert, ShieldCheck, ShieldOff, ShieldQuestion, TriangleAlert, Wrench } from "lucide-react";
import type { SaveGuardReason, SaveGuardSaveSummary, SaveGuardStatusResponse, SaveUsedModItem } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { useAsync, type AsyncState } from "../lib/hooks";
import { cmpVersion } from "../lib/npc-look-words";
import { errorMessage } from "../lib/errors";
import { formatBeijing } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { LookModBlockedNote, useLookModAction } from "./NpcLook";
import { Badge, Button, ErrorState, LoadingBlock } from "./ui";

export const SAVE_GUARD_MIN = "1.2.0";

/** 游戏里 / 设置页里那个开关显示的名字（smapi-mod/NpcLook/ModEntry.cs 的 GMCM 选项，配置项 EnableSaveGuard） */
const GUARD_SWITCH_NAME = "读档时检查缺失模组与方案绑定";

/**
 * 每个原因码怎么跟玩家说、给什么按钮。只认后端的 guard_reason，不再从 hint_zh 里猜；
 * Record 保证 12 个原因码都写到了（后端新增原因时这里会类型报错）。
 *   builtin  安装 / 启用 / 更新内置模组（复用换装页同一套动作）
 *   bisect   去闪退排查页
 *   repair   一键补回程序文件（install_npc_look_mod 的修复路径）
 *   settings 用 builtin_suite_key 打开内置模组的设置页；没有键时只给文字说明
 *   regen    重新检查全部存档，重写保护清单
 */
type GuardAction = "none" | "builtin" | "bisect" | "repair" | "settings" | "regen";
interface ReasonCopy {
  title: (s: SaveGuardStatusResponse) => string;
  todo: (s: SaveGuardStatusResponse) => string;
  action: GuardAction;
  /** regen 按钮上的字 */
  regenLabel?: string;
}

const GUARD_REASON_COPY: Record<SaveGuardReason, ReasonCopy> = {
  ready: {
    title: () => "已开启",
    todo: () => "",
    action: "none",
  },
  not_installed: {
    title: () => `进存档保护需要内置模组 ${SAVE_GUARD_MIN}`,
    todo: () => "现在还没装「模组管家·换装与存档保护」，装好就能开启保护。",
    action: "builtin",
  },
  disabled: {
    title: () => `进存档保护需要内置模组 ${SAVE_GUARD_MIN}`,
    todo: () => "现在这个内置模组被停用了，重新启用后就能恢复保护。",
    action: "builtin",
  },
  version_too_low: {
    title: () => `进存档保护需要内置模组 ${SAVE_GUARD_MIN}`,
    todo: (s) => `现在装的是 v${s.builtin_version ?? "?"}，更新后就能开启保护，选好的外观和设置都会保留。`,
    action: "builtin",
  },
  bisect_paused: {
    title: () => "正在闪退排查：排查期间进存档不弹提醒，排查结束后自动恢复。",
    todo: () => "这段时间「用这个存档的方案开始游戏」先停用，要开游戏请用闪退排查页里的开始按钮。",
    action: "bisect",
  },
  dll_missing: {
    title: () => "进存档保护没生效：内置模组的程序文件不见了",
    todo: () => "常见原因是杀毒软件把它当成可疑文件隔离了。点「一键补回程序文件」，管家会重新放一份并核对完整，你选好的外观和设置都不会动。",
    action: "repair",
  },
  switch_off: {
    title: () => "进存档保护没生效：保护开关被关掉了",
    todo: (s) =>
      s.builtin_suite_key
        ? `点「去打开保护开关」，在内置模组的设置里把「${GUARD_SWITCH_NAME}」打开并保存，下次进游戏就生效。`
        : `在游戏标题画面打开模组设置（Generic Mod Config Menu），找到「模组管家·换装与存档保护」，把「${GUARD_SWITCH_NAME}」打开，保存后重启游戏。`,
    action: "settings",
  },
  switch_unknown: {
    title: () => "进存档保护可能没生效：读不出保护开关",
    todo: (s) =>
      s.builtin_suite_key
        ? `内置模组的设置可能写坏了。点「去打开保护开关」，确认「${GUARD_SWITCH_NAME}」是打开的并保存，再点「重新检查全部存档」。`
        : `内置模组的设置可能写坏了。在游戏标题画面打开模组设置（Generic Mod Config Menu），把「${GUARD_SWITCH_NAME}」重新打开一次并保存，再回来点「重新检查全部存档」。`,
    action: "settings",
  },
  manifest_missing: {
    title: () => "进存档保护还没生效：保护清单还没生成",
    todo: () => "点「生成保护清单」，或者直接开一次游戏，管家会自动生成。",
    action: "regen",
    regenLabel: "生成保护清单",
  },
  manifest_corrupt: {
    title: () => "进存档保护没生效：保护清单坏了",
    todo: () => "游戏里读不懂这份清单，所以现在不会拦。点「重新生成清单」，管家会重新写一份。",
    action: "regen",
    regenLabel: "重新生成清单",
  },
  manifest_unsupported: {
    title: () => "进存档保护没生效：保护清单的格式对不上",
    todo: () => "这份清单可能是别的版本的管家写的，内置模组认不出来。点「重新生成清单」，管家会按现在的版本重新写一份。",
    action: "regen",
    regenLabel: "重新生成清单",
  },
  manifest_bisect_stale: {
    title: () => "进存档保护没生效：保护清单还停在排查状态",
    todo: () => "闪退排查已经结束了，但清单还没跟上，游戏里仍然不弹提醒。点「重新生成清单」就能恢复。",
    action: "regen",
    regenLabel: "重新生成清单",
  },
};

/** 前端不认识的原因码（后端更新了而前端没跟上）：原样显示 hint_zh，给一个重新检查 */
const UNKNOWN_REASON: ReasonCopy = {
  title: () => "进存档保护现在没生效",
  todo: (s) => s.hint_zh || "点「重新检查全部存档」再试一次。",
  action: "regen",
  regenLabel: "重新检查",
};

export function guardReasonCopy(s: SaveGuardStatusResponse): { reason: string; copy: ReasonCopy; known: boolean } {
  const known = Object.prototype.hasOwnProperty.call(GUARD_REASON_COPY, s.guard_reason);
  // 原因码说 ready 但 guard_ready 不是 true（两边对不上）时不能显示「已开启」，按不认识处理
  if (!known || (s.guard_reason === "ready" && !s.guard_ready)) return { reason: String(s.guard_reason), copy: UNKNOWN_REASON, known: false };
  return { reason: s.guard_reason, copy: GUARD_REASON_COPY[s.guard_reason], known: true };
}

/** 存档页用的整体状态：模组启停 / 收到 save_guard_updated 后重新读 */
export function useSaveGuardStatus(): AsyncState<SaveGuardStatusResponse> {
  const { version, guardVersion } = useApp();
  return useAsync(() => api.getSaveGuardStatus(), [version, guardVersion]);
}

/* ══════════════════════════ 整体状态卡 ══════════════════════════ */

export function SaveGuardOverview({ status }: { status: AsyncState<SaveGuardStatusResponse> }) {
  const { gameRunning, bump, bumpLooks, navigate, openSuite, drawerSuite } = useApp();
  const playing = gameRunning;
  const toast = useToast();
  const look = useLookModAction();
  const [syncing, setSyncing] = useState(false);
  const [repairing, setRepairing] = useState(false);
  const repairingRef = useRef(false);
  const [repairError, setRepairError] = useState<string | null>(null);
  const s = status.data;

  // 从这里打开内置模组的设置页，关掉设置抽屉时重新读一次保护状态（改了开关要马上反映出来）
  const openedSettings = useRef<string | null>(null);
  const reload = status.reload;
  useEffect(() => {
    if (openedSettings.current && drawerSuite !== openedSettings.current) {
      openedSettings.current = null;
      reload();
    }
  }, [drawerSuite, reload]);

  const sync = async () => {
    setSyncing(true);
    try {
      const r = await api.syncSaveGuard({ force_rescan: true });
      // 游戏开着时后端不写盘、只记下待办（deferred），这不是失败
      if (r.deferred) toast.info("游戏正在运行，先不检查", "游戏退出后会自动检查。");
      else toast.success("全部存档检查完了", `检查了 ${r.total_saves} 个存档`);
      status.reload();
    } catch (e) {
      toast.error("检查没成功", e);
    } finally {
      setSyncing(false);
    }
  };
  const fixBuiltin = async () => {
    await look.install();
    bump();
  };
  // 程序文件缺失：同一个安装命令在同版本缺文件时只补文件，不动外观选择和设置
  const repair = async () => {
    if (repairingRef.current) return;
    repairingRef.current = true;
    setRepairing(true);
    setRepairError(null);
    try {
      const r = await api.installNpcLookMod();
      if (r.action === "repaired") toast.success("程序文件已补回", "选好的外观和设置都没动。");
      else if (r.action === "repaired_and_enabled") toast.success("程序文件已补回，内置模组也重新启用了", "选好的外观和设置都没动。");
      else toast.success("内置模组已处理好");
      bumpLooks();
      bump(); // 重新请求保护状态（useSaveGuardStatus 跟着 version 走）
    } catch (e) {
      setRepairError(errorMessage(e));
      toast.error("程序文件没补回来", e);
    } finally {
      repairingRef.current = false;
      setRepairing(false);
    }
  };
  const openSettings = () => {
    if (!s?.builtin_suite_key) return;
    openedSettings.current = s.builtin_suite_key;
    openSuite(s.builtin_suite_key, "config");
  };

  const lowVersion = !!s && s.builtin_installed && !!s.builtin_version && cmpVersion(s.builtin_version, SAVE_GUARD_MIN) < 0;
  const g = s ? guardReasonCopy(s) : null;
  const ready = !!g && g.reason === "ready";
  const action = g?.copy.action ?? "none";
  const needsBuiltin = action === "builtin";
  const showReasonBox = !!s && !!g && !ready && action !== "builtin" && action !== "bisect";

  return (
    <section className="card p-5" data-testid="save-guard-overview" data-ready={s ? String(ready) : undefined} data-reason={g?.reason}>
      <div className="flex flex-wrap items-start gap-x-4 gap-y-3">
        <span className={ready ? "text-success" : action === "bisect" || !s ? "text-ink-3" : "text-warning"} data-testid="save-guard-icon">
          {ready ? <ShieldCheck className="size-5" /> : action === "bisect" ? <ShieldOff className="size-5" /> : s ? <ShieldAlert className="size-5" /> : <ShieldQuestion className="size-5" />}
        </span>
        <div className="min-w-[260px] flex-1">
          <p className="text-callout font-medium text-ink">进存档保护</p>
          <p className="mt-0.5 text-footnote leading-relaxed text-ink-2">
            进存档时，如果它用到的模组没加载，游戏里会先提醒你别存档；可以选「返回标题画面（不存档）」，存档一点不会动。
          </p>
          {s && g && needsBuiltin && (
            <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl bg-warning-soft px-3 py-2" data-testid="save-guard-builtin" data-reason={g.reason}>
              <TriangleAlert className="size-4 shrink-0 text-warning" />
              <p className="min-w-[200px] flex-1 text-footnote text-ink-2">
                <b className="font-medium text-ink">{g.copy.title(s)}</b>
                <span className="block">{g.copy.todo(s)}</span>
              </p>
              <Button size="sm" variant="primary" loading={look.busy} disabled={playing} onClick={fixBuiltin} data-testid="save-guard-fix-builtin">
                {g.reason === "not_installed" ? "安装内置模组" : g.reason === "disabled" && !lowVersion ? "启用内置模组" : `更新到 v${s.bundled_version}`}
              </Button>
              {playing && <span className="w-full text-caption text-warning">游戏开着时不能装模组，先退出游戏</span>}
              {look.blocked && <LookModBlockedNote message={look.blocked} busy={look.busy} disabled={playing} onRetry={fixBuiltin} />}
            </div>
          )}
          {s && (s.bisect_active || action === "bisect") && (
            <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl bg-fill px-3 py-2" data-testid="save-guard-bisect">
              <div className="min-w-[200px] flex-1 space-y-0.5 text-footnote text-ink-2">
                <p>{GUARD_REASON_COPY.bisect_paused.title(s)}</p>
                <p className="text-ink-3">{GUARD_REASON_COPY.bisect_paused.todo(s)}</p>
              </div>
              <Button size="sm" variant="secondary" onClick={() => navigate("diagnostics", { tab: "crash" })} data-testid="save-guard-to-bisect">
                去闪退排查
              </Button>
            </div>
          )}
          {s && g && showReasonBox && (
            <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl bg-warning-soft px-3 py-2" data-testid="save-guard-not-ready" data-reason={g.reason}>
              <TriangleAlert className="mt-0.5 size-4 shrink-0 self-start text-warning" />
              <div className="min-w-[200px] flex-1 space-y-0.5 text-footnote text-ink-2 [overflow-wrap:anywhere]">
                <p className="font-medium text-ink" data-testid="save-guard-not-ready-title">
                  {g.copy.title(s)}
                </p>
                <p data-testid="save-guard-not-ready-todo">{g.copy.todo(s)}</p>
              </div>
              {action === "repair" && (
                <Button size="sm" variant="primary" icon={<Wrench className="size-3.5" />} loading={repairing} disabled={playing || repairing} onClick={repair} data-testid="save-guard-repair">
                  一键补回程序文件
                </Button>
              )}
              {action === "settings" && s.builtin_suite_key && (
                <Button size="sm" variant="primary" icon={<Settings2 className="size-3.5" />} onClick={openSettings} data-testid="save-guard-open-settings">
                  去打开保护开关
                </Button>
              )}
              {action === "regen" && (
                <Button size="sm" variant="primary" loading={syncing} disabled={playing} onClick={sync} data-testid="save-guard-regen">
                  {g.copy.regenLabel ?? "重新检查"}
                </Button>
              )}
              {playing && (action === "regen" || action === "repair") && (
                <span className="w-full text-caption text-warning">{action === "repair" ? "游戏开着时不能补文件，先退出游戏" : "游戏开着时先不检查，退出游戏后会自动检查"}</span>
              )}
              {action === "repair" && repairError && (
                <p className="w-full rounded-ctl bg-danger-soft px-2.5 py-1.5 text-footnote text-danger [overflow-wrap:anywhere]" role="alert" data-testid="save-guard-repair-error">
                  没补回来：{repairError}
                </p>
              )}
            </div>
          )}
          {s && ready && (
            <p className="mt-1 text-caption text-ink-3" data-testid="save-guard-ready">
              已开启{s.expectation_generated_at ? `，清单更新于 ${formatBeijing(s.expectation_generated_at)}（北京时间）` : ""}
            </p>
          )}
        </div>
        <Button size="sm" variant="secondary" icon={<RefreshCw className="size-3.5" />} loading={syncing} disabled={playing} onClick={sync} data-testid="save-guard-sync">
          重新检查全部存档
        </Button>
      </div>
      {!!status.error && !s && <ErrorState compact className="mt-3" error={status.error} onRetry={status.reload} title="保护状态没读出来" />}
    </section>
  );
}

/* ══════════════════════════ 每个存档一行 ══════════════════════════ */

/** guardReady=false 时不能再说「会被拦下提醒」：保护没生效，游戏里不会拦 */
export function SaveGuardLine({ summary, guardReady, onOpen }: { summary: SaveGuardSaveSummary | undefined; guardReady: boolean; onOpen: () => void }) {
  const { gameRunning } = useApp();
  if (!summary) return null;
  const unscanned = summary.status_kind === "unscanned";
  const names = summary.missing_mod_names;
  const more = summary.missing_mod_count > names.length;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-sep px-5 py-2.5" data-testid="save-guard-line" data-status={summary.status_kind}>
      <div className="min-w-[240px] flex-1 space-y-0.5 text-footnote">
        {unscanned ? (
          <p className="flex items-center gap-1.5 text-ink-3">
            {gameRunning ? <ShieldQuestion className="size-4 shrink-0" /> : <LoaderCircle className="size-4 shrink-0 animate-spin" />}
            还没检查{gameRunning ? "，退出游戏后会自动检查" : "，管家正在后台检查…"}
          </p>
        ) : (
          <>
            <p className="flex items-center gap-1.5 text-ink-2">
              <ShieldCheck className="size-4 shrink-0 text-ink-3" />
              这个存档用到 <span className="num font-medium text-ink">{summary.used_mod_count}</span> 个会往存档里加东西的模组
            </p>
            {summary.missing_mod_count > 0 && (
              <p className="pl-[22px] [overflow-wrap:anywhere] text-danger" data-testid="save-guard-missing">
                缺 {summary.missing_mod_count} 个：{names.join("、")}
                {more ? " 等" : ""}
                {guardReady ? "，进这个存档时会被拦下提醒" : "。进存档保护现在没生效，游戏里不会拦，进这个存档前先把它们装好、启用"}
              </p>
            )}
          </>
        )}
        {summary.profile_mismatch && (
          <p className="pl-[22px] text-ink-3" data-testid="save-guard-mismatch">
            这个存档绑定的是「{summary.bound_profile_names.join("、")}」，和现在用的方案不一样
          </p>
        )}
      </div>
      {!unscanned && summary.used_mod_count > 0 && (
        <Button size="xs" variant="ghost" onClick={onOpen} data-testid="save-guard-open">
          看看是哪些
        </Button>
      )}
    </div>
  );
}

/* ══════════════════════════ 存档详情 ══════════════════════════ */

const SOURCE_ZH: Record<string, string> = {
  save_scan: "从存档里找到",
  manager_history: "管家记录（上次玩这个存档时它在）",
  both: "从存档里找到，管家也有记录",
};

function modState(m: SaveUsedModItem): { label: string; tone: "success" | "warning" | "danger" } {
  if (!m.installed) return { label: "没装", tone: "danger" };
  if (m.parent_disabled) return { label: "随上级文件夹停用了", tone: "warning" };
  if (!m.currently_enabled) return { label: "停用了", tone: "warning" };
  return { label: "启用中", tone: "success" };
}

export function SaveGuardDetail({ saveFolder, farmName, onClose }: { saveFolder: string; farmName: string; onClose: () => void }) {
  const { version, guardVersion } = useApp();
  const toast = useToast();
  const [force, setForce] = useState(0);
  const d = useAsync(() => api.inspectSaveMods({ save_folder: saveFolder, force_rescan: force > 0 }), [saveFolder, force, version, guardVersion]);
  const r = d.data;
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-2xl"
      icon={
        <ModalIcon>
          <ShieldCheck className="size-4" />
        </ModalIcon>
      }
      title={`「${farmName}」用到的模组`}
      subtitle="这些模组会往存档里加东西；进存档时没加载的话，游戏里会先提醒你别存档"
      footer={
        <>
          <Button
            variant="secondary"
            icon={<RefreshCw className="size-4" />}
            loading={d.loading && force > 0}
            onClick={() => {
              setForce((x) => x + 1);
              toast.info("正在重新检查这个存档");
            }}
            data-testid="save-guard-rescan"
          >
            重新检查这个存档
          </Button>
          <Button variant="primary" onClick={onClose}>
            知道了
          </Button>
        </>
      }
    >
      <div data-testid="save-guard-detail">
        {d.error && !r ? (
          <ErrorState compact error={d.error} onRetry={d.reload} />
        ) : !r ? (
          <LoadingBlock rows={4} />
        ) : (
          <div className="space-y-3">
            <p className="text-footnote text-ink-3" data-testid="save-guard-scanned">
              {r.from_cache ? "上次检查" : "刚刚重新检查"}：{formatBeijing(r.scanned_at)}（北京时间） · 用到 <span className="num">{r.used_mods.length}</span> 个，缺{" "}
              <span className="num">{r.missing_mod_count}</span> 个
            </p>
            {r.profile_mismatch && (
              <p className="rounded-ctl bg-fill px-3 py-2 text-footnote text-ink-2">
                这个存档绑定的是「{r.bound_profile_names.join("、")}」，现在用的是「{r.active_profile_name ?? "未命名方案"}」。
              </p>
            )}
            <ul className="space-y-2">
              {r.used_mods.map((m) => {
                const st = modState(m);
                const bad = !m.installed || !m.currently_enabled;
                return (
                  <li key={m.suite_key} className="rounded-ctl bg-fill px-3.5 py-2.5" data-used-mod={m.suite_key}>
                    <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                      <span className="min-w-0 text-callout font-medium [overflow-wrap:anywhere] text-ink">{m.display_name}</span>
                      <Badge size="xs" tone={st.tone}>
                        {st.label}
                      </Badge>
                    </div>
                    {m.save_evidence_zh && <p className="mt-1 text-footnote text-ink-2">加了什么：{m.save_evidence_zh}</p>}
                    <p className="mt-0.5 text-caption text-ink-3">怎么认出来的：{SOURCE_ZH[m.source] ?? "管家记录"}</p>
                    {bad && <p className="mt-1 text-footnote text-danger">缺了会怎样：{m.consequence_zh}</p>}
                  </li>
                );
              })}
            </ul>
          </div>
        )}
      </div>
    </Modal>
  );
}
