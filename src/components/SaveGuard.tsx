// V1.6 R 节：进存档保护。
// 进存档时，如果这个存档用到的「会往存档里加东西」的模组没加载，内置模组会在游戏里先拦下来提醒你别存档，
// 可以选「返回标题画面（不存档）」。这里负责：整体状态（内置模组版本 / 闪退排查中）、每个存档一行保护状态、存档详情。
import { useState } from "react";
import { LoaderCircle, RefreshCw, ShieldAlert, ShieldCheck, ShieldOff, ShieldQuestion, TriangleAlert } from "lucide-react";
import type { SaveGuardSaveSummary, SaveGuardStatusResponse, SaveUsedModItem } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { useAsync, type AsyncState } from "../lib/hooks";
import { cmpVersion } from "../lib/npc-look-words";
import { formatBeijing } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { LookModBlockedNote, useLookModAction } from "./NpcLook";
import { Badge, Button, ErrorState, LoadingBlock } from "./ui";

export const SAVE_GUARD_MIN = "1.2.0";

/**
 * 保护现在是什么状态。后端只给了 guard_ready + 一句 hint_zh，没有结构化原因：
 * 能从字段判断的先用字段（顺序和后端 get_save_guard_status 拼 hint 的顺序一致），
 * 程序文件缺失 / 开关关闭这两种只能看 hint_zh 里的关键字；认不出来时原样显示 hint_zh。
 */
export type SaveGuardStateKind =
  | "ready"
  | "builtin" // 没装 / 停用 / 版本低于 1.2.0：走安装、启用、升级按钮
  | "bisect" // 闪退排查中，游戏里暂停提醒
  | "dll_missing"
  | "switch_off"
  | "switch_unknown"
  | "manifest_missing"
  | "manifest_broken"
  | "other";

export function saveGuardState(s: SaveGuardStatusResponse): SaveGuardStateKind {
  if (!s.builtin_supports_save_guard) return "builtin";
  if (s.guard_ready) return "ready";
  if (s.bisect_active) return "bisect";
  const hint = s.hint_zh ?? "";
  if (/程序文件/.test(hint)) return "dll_missing";
  if (/EnableSaveGuard|保护开关/.test(hint)) return /已关闭/.test(hint) ? "switch_off" : "switch_unknown";
  if (!s.expectation_file_exists) return "manifest_missing";
  if (/清单/.test(hint)) return "manifest_broken";
  return "other";
}

/** 游戏里那个开关在「模组设置」里显示的名字（smapi-mod/NpcLook/ModEntry.cs 的 GMCM 选项） */
const GUARD_SWITCH_NAME = "读档时检查缺失模组与方案绑定";

/** 没生效时给玩家看的话：为什么没生效（title）+ 该怎么做（todo） */
function notReadyCopy(kind: SaveGuardStateKind, hint: string): { title: string; todo: string; regen?: boolean } {
  switch (kind) {
    case "dll_missing":
      return {
        title: "进存档保护没生效：内置模组的程序文件不见了",
        todo: "多半是被杀毒软件当成可疑文件隔离了。到杀毒软件的隔离区把 SdvModManager.NpcLook.dll 恢复（或把游戏的 Mods 文件夹加进信任），再点「重新检查全部存档」。",
      };
    case "switch_off":
      return {
        title: "进存档保护没生效：保护开关被关掉了",
        todo: `在游戏标题画面打开模组设置（Generic Mod Config Menu），找到「模组管家·换装与存档保护」，把「${GUARD_SWITCH_NAME}」打开，保存后重启游戏。`,
      };
    case "switch_unknown":
      return {
        title: "进存档保护可能没生效：读不出保护开关",
        todo: `内置模组的设置文件可能写坏了。在游戏的模组设置里把「${GUARD_SWITCH_NAME}」重新打开一次并保存，再回来点「重新检查全部存档」。`,
      };
    case "manifest_missing":
      return {
        title: "进存档保护还没生效：保护清单还没生成",
        todo: "点「生成保护清单」，或者直接开一次游戏，管家会自动生成。",
        regen: true,
      };
    case "manifest_broken":
      return {
        title: "进存档保护没生效：保护清单坏了",
        todo: "游戏里读不懂这份清单，所以现在不会拦。点「重新生成清单」，管家会重新写一份。",
        regen: true,
      };
    default:
      return { title: "进存档保护现在没生效", todo: hint || "点「重新检查全部存档」再试一次。", regen: true };
  }
}

/** 存档页用的整体状态：模组启停 / 收到 save_guard_updated 后重新读 */
export function useSaveGuardStatus(): AsyncState<SaveGuardStatusResponse> {
  const { version, guardVersion } = useApp();
  return useAsync(() => api.getSaveGuardStatus(), [version, guardVersion]);
}

/* ══════════════════════════ 整体状态卡 ══════════════════════════ */

export function SaveGuardOverview({ status }: { status: AsyncState<SaveGuardStatusResponse> }) {
  const { gameRunning, bump } = useApp();
  const playing = gameRunning;
  const toast = useToast();
  const look = useLookModAction();
  const [syncing, setSyncing] = useState(false);
  const s = status.data;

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

  const lowVersion = !!s && s.builtin_installed && !!s.builtin_version && cmpVersion(s.builtin_version, SAVE_GUARD_MIN) < 0;
  const kind = s ? saveGuardState(s) : null;
  const needsBuiltin = kind === "builtin";
  const ready = kind === "ready";
  const notReady = !!s && kind !== null && kind !== "ready" && kind !== "builtin" && kind !== "bisect" ? notReadyCopy(kind, s.hint_zh) : null;

  return (
    <section className="card p-5" data-testid="save-guard-overview" data-ready={s ? String(s.guard_ready) : undefined} data-state={kind ?? undefined}>
      <div className="flex flex-wrap items-start gap-x-4 gap-y-3">
        <span className={ready ? "text-success" : kind === "bisect" || !s ? "text-ink-3" : "text-warning"} data-testid="save-guard-icon">
          {ready ? <ShieldCheck className="size-5" /> : kind === "bisect" ? <ShieldOff className="size-5" /> : s ? <ShieldAlert className="size-5" /> : <ShieldQuestion className="size-5" />}
        </span>
        <div className="min-w-[260px] flex-1">
          <p className="text-callout font-medium text-ink">进存档保护</p>
          <p className="mt-0.5 text-footnote leading-relaxed text-ink-2">
            进存档时，如果它用到的模组没加载，游戏里会先提醒你别存档；可以选「返回标题画面（不存档）」，存档一点不会动。
          </p>
          {s && needsBuiltin && (
            <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl bg-warning-soft px-3 py-2" data-testid="save-guard-builtin">
              <TriangleAlert className="size-4 shrink-0 text-warning" />
              <p className="min-w-[200px] flex-1 text-footnote text-ink-2">
                <b className="font-medium text-ink">进存档保护需要内置模组 {SAVE_GUARD_MIN}</b>
                {!s.builtin_installed
                  ? "，现在还没装「模组管家·换装与存档保护」。"
                  : !s.builtin_enabled
                    ? "，现在这个内置模组被停用了。"
                    : lowVersion
                      ? `，现在装的是 v${s.builtin_version}。`
                      : "。"}
              </p>
              <Button size="sm" variant="primary" loading={look.busy} disabled={playing} onClick={fixBuiltin} data-testid="save-guard-fix-builtin">
                {!s.builtin_installed ? "安装内置模组" : !s.builtin_enabled && !lowVersion ? "启用内置模组" : `更新到 v${s.bundled_version}`}
              </Button>
              {playing && <span className="w-full text-caption text-warning">游戏开着时不能装模组，先退出游戏</span>}
              {look.blocked && <LookModBlockedNote message={look.blocked} busy={look.busy} disabled={playing} onRetry={fixBuiltin} />}
            </div>
          )}
          {s && s.bisect_active && (
            <div className="mt-2 space-y-0.5 rounded-ctl bg-fill px-3 py-2 text-footnote text-ink-2" data-testid="save-guard-bisect">
              <p>正在闪退排查：排查期间进存档不弹提醒，排查结束后自动恢复。</p>
              <p className="text-ink-3">这段时间「用这个存档的方案开始游戏」先停用，要开游戏请用闪退排查页里的开始按钮。</p>
            </div>
          )}
          {s && notReady && (
            <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl bg-warning-soft px-3 py-2" data-testid="save-guard-not-ready" data-reason={kind ?? undefined}>
              <TriangleAlert className="mt-0.5 size-4 shrink-0 self-start text-warning" />
              <div className="min-w-[200px] flex-1 space-y-0.5 text-footnote text-ink-2 [overflow-wrap:anywhere]">
                <p className="font-medium text-ink" data-testid="save-guard-not-ready-title">
                  {notReady.title}
                </p>
                <p>{notReady.todo}</p>
              </div>
              {notReady.regen && (
                <Button size="sm" variant="primary" loading={syncing} disabled={playing} onClick={sync} data-testid="save-guard-regen">
                  {kind === "manifest_missing" ? "生成保护清单" : "重新生成清单"}
                </Button>
              )}
              {playing && notReady.regen && <span className="w-full text-caption text-warning">游戏开着时先不检查，退出游戏后会自动检查</span>}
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
