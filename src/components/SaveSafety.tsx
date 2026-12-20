// V1.5 存档安全：
//   F1 停用 / 卸载 / 切换方案 / 多选一换选前，提醒「会往存档里加东西」的模组（可先备份存档）
//   F2 「开始游戏」遇到游戏或 SMAPI 版本变化时先弹检查框
//   F3 从存档启动（多方案时让玩家选、没绑定时提示绑定）与「存档和方案不一致」提醒条
// 所有弹窗只在后端返回了风险 / 拦截结果时才出现；没有风险时原流程完全不变。
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ArchiveRestore, ArrowRight, CircleAlert, CloudDownload, Gamepad2, HardDriveDownload, Link2, Play, ShieldAlert, TriangleAlert, X } from "lucide-react";
import type {
  ExclusiveSelectResult,
  LaunchForSaveRequest,
  LaunchForSaveResponse,
  LaunchGameResult,
  ModProfile,
  SaveContentRiskItem,
  SaveGameInfo,
  SaveProfileMismatchNotice,
  VersionAffectedMod,
  VersionChangeCheck,
} from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatRelative } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { Badge, Button, RadioRow, Select, Spinner } from "./ui";
import { ProfileSwitchDialog } from "./ProfileSwitchDialog";

// ─────────────────────────── 类型 ───────────────────────────

/** 风险确认框里按钮用的动词：停用 / 卸载 / 切换 */
export type RiskVerb = "停用" | "卸载" | "切换";

export interface SaveRiskOptions {
  risks: SaveContentRiskItem[];
  verb?: RiskVerb;
  /** 一句话交代这次要做什么（如「要切到方案「X」」）；可选 */
  context?: string;
  /** 后端给的当前方案绑定存档（null = 没绑定）；undefined（老后端没这个字段）时用当前方案自己的绑定 */
  boundFolder?: string | null;
  boundFarmName?: string | null;
  /** false：只把玩家选的存档交回去，由调用方或后端去备份（按存档启动时用） */
  performBackup?: boolean;
}
export type SaveRiskAnswer = { backupFolder: string | null } | null;
export type VersionChoice = "backup_all" | "launch" | "updates" | "cancel";

interface SaveSafetyCtx {
  /** F1：有风险时弹确认框；返回 null 表示取消。风险为空时立即返回，不弹任何东西 */
  confirmSaveRisk: (o: SaveRiskOptions) => Promise<SaveRiskAnswer>;
  /** F2：版本变化检查框 */
  confirmVersionChange: (v: VersionChangeCheck) => Promise<VersionChoice>;
  /** 开始游戏（含 F2 拦截）；backupOn = 开玩前自动备份存档 */
  startGame: (backupOn: boolean) => Promise<void>;
  /** F3：用这个存档的方案开始游戏 */
  startFromSave: (save: Pick<SaveGameInfo, "folder_name" | "farm_name">, backupOn?: boolean) => Promise<void>;
  /** 多选一换选：先预览，有存档风险就先确认 */
  selectExclusive: (groupId: string, key: string | null) => Promise<ExclusiveSelectResult | null>;
  launching: boolean;
  /** 正在按哪个存档启动（存档卡按钮转圈用） */
  launchingSave: string | null;
  /** 闪退排查进行中（含已出结果、还没恢复）：后端拒绝按存档切方案启动，按钮先禁用；普通开始游戏不受影响 */
  bisectActive: boolean;
}

/** 闪退排查中「按存档启动」不可用时给玩家看的话 */
export const BISECT_SAVE_LAUNCH_HINT = "闪退排查中先不能按存档换方案开始游戏，请用闪退排查页里的开始按钮，排查结束后就能用了";

const Ctx = createContext<SaveSafetyCtx | null>(null);

export function useSaveSafety(): SaveSafetyCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("useSaveSafety must be used inside SaveSafetyProvider");
  return c;
}

// ─────────────────────────── Provider ───────────────────────────

export function SaveSafetyProvider({ children }: { children: ReactNode }) {
  const { profiles, settings, setLaunch, bump, navigate, overview, version: appVersion } = useApp();
  const toast = useToast();
  const [risk, setRisk] = useState<(SaveRiskOptions & { resolve: (a: SaveRiskAnswer) => void }) | null>(null);
  const [version, setVersion] = useState<{ v: VersionChangeCheck; resolve: (c: VersionChoice) => void } | null>(null);
  const [choose, setChoose] = useState<{ r: LaunchForSaveResponse; resolve: (id: string | null) => void } | null>(null);
  const [launching, setLaunching] = useState(false);
  const [launchingSave, setLaunchingSave] = useState<string | null>(null);
  const [bisectActive, setBisectActive] = useState(false);
  const bisectRef = useRef(false);
  bisectRef.current = bisectActive;
  // 排查开始 / 每轮 / 结束都会 bump()，跟着 version 重新读一次
  useEffect(() => {
    let alive = true;
    api
      .bisectStatus()
      .then((b) => alive && setBisectActive(!!b))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [appVersion]);
  const active = profiles.find((p) => p.is_active) ?? null;
  const activeRef = useRef(active);
  activeRef.current = active;
  const enabled = overview ? overview.counts.enabled_suites + overview.counts.partial_suites : 0;

  const confirmSaveRisk = useCallback((o: SaveRiskOptions): Promise<SaveRiskAnswer> => {
    if (!o.risks.length) return Promise.resolve({ backupFolder: null });
    return new Promise<SaveRiskAnswer>((resolve) => setRisk({ ...o, resolve }));
  }, []);
  const confirmVersionChange = useCallback((v: VersionChangeCheck) => new Promise<VersionChoice>((resolve) => setVersion({ v, resolve })), []);

  const afterLaunch = useCallback(
    (r: LaunchGameResult | null) => {
      if (r?.backups_created?.length) toast.success(`已备份全部 ${r.backups_created.length} 个存档`, "在「玩法方案 · 存档与备份」里能找到");
      if (r?.backup_created) toast.success("已自动备份存档", `${r.backup_created.farm_name} · ${r.backup_created.label}`);
      if (r?.warning) toast.warning("启动提示", r.warning);
      toast.info("游戏启动中", "正在加载模组，稍等片刻就能进游戏");
      setLaunch({ phase: "loading", message: "正在加载模组…" });
      bump();
    },
    [toast, setLaunch, bump],
  );

  const startGame = useCallback(
    async (backupOn: boolean) => {
      setLaunching(true);
      const req = { backup_bound_save: backupOn, extra_args: settings?.launch_args || null, acknowledge_version_change: false, backup_all_saves: false };
      try {
        for (;;) {
          setLaunch({ phase: "starting", message: "正在启动游戏…", current: 0, total: enabled, errors: 0, warnings: 0, subPhaseZh: null, startedAt: Date.now(), titleReadyMs: null, bootRunId: null });
          const r = await api.launchGame(req);
          if (!r.launched && r.version_change) {
            setLaunch({ phase: "idle" });
            const c = await confirmVersionChange(r.version_change);
            if (c === "cancel") return;
            if (c === "updates") return navigate("updates", { tab: "queue" });
            req.acknowledge_version_change = true;
            req.backup_all_saves = c === "backup_all";
            continue;
          }
          if (!r.launched) {
            setLaunch({ phase: "idle" });
            toast.warning("游戏没有启动", r.warning ?? undefined);
            return;
          }
          afterLaunch(r);
          return;
        }
      } catch (e) {
        setLaunch({ phase: "idle" });
        toast.error("没能启动游戏", e);
      } finally {
        setLaunching(false);
      }
    },
    [settings, setLaunch, enabled, confirmVersionChange, navigate, toast, afterLaunch],
  );

  const offerBind = useCallback(
    (folder: string, farm: string) => {
      const ap = activeRef.current;
      if (!ap) {
        toast.info(`「${farm}」还没绑定玩法方案`, "可以在「玩法方案」里把一套方案绑定给它，以后从这个存档开始游戏会自动换成那套模组");
        return;
      }
      toast.push({
        tone: "accent",
        title: `「${farm}」还没绑定玩法方案`,
        message: `要把当前方案「${ap.name}」绑定给它吗？以后从这个存档开始游戏，会自动换成这套模组${ap.bound_save_folder && ap.bound_save_folder !== folder ? "（这套方案原来绑定的存档会解绑）" : ""}。`,
        duration: 12000,
        action: {
          label: "绑定",
          onClick: () =>
            void api
              .updateProfile({ profile_id: ap.id, bound_save_folder: folder })
              .then(() => {
                toast.success(`已把方案「${ap.name}」绑定给「${farm}」`);
                bump();
              })
              .catch((e) => toast.error("没能绑定", e)),
        },
      });
    },
    [toast, bump],
  );

  const startFromSave = useCallback(
    async (save: Pick<SaveGameInfo, "folder_name" | "farm_name">, backupOn?: boolean) => {
      if (bisectRef.current) {
        toast.push({
          tone: "warning",
          title: "闪退排查中，先不能按存档开始游戏",
          message: BISECT_SAVE_LAUNCH_HINT,
          action: { label: "去闪退排查", onClick: () => navigate("diagnostics", { tab: "crash" }) },
        });
        return;
      }
      setLaunching(true);
      setLaunchingSave(save.folder_name);
      const req: LaunchForSaveRequest = { save_folder: save.folder_name, extra_args: settings?.launch_args || null, backup_save: backupOn ?? null };
      try {
        for (let guard = 0; guard < 8; guard++) {
          const r = await api.launchForSave(req);
          if (r.status === "choose_profile") {
            const id = await new Promise<string | null>((resolve) => setChoose({ r, resolve }));
            if (!id) return;
            req.chosen_profile_id = id;
            continue;
          }
          if (r.status === "needs_save_risk_confirm") {
            const rep = r.switch_report;
            const a = await confirmSaveRisk({
              risks: rep?.save_content_risks ?? [],
              verb: "切换",
              context: r.applied_profile ? `从「${r.farm_name}」开始游戏要先换成方案「${r.applied_profile.name}」。` : undefined,
              boundFolder: rep?.active_bound_save_folder,
              boundFarmName: rep?.active_bound_save_farm_name,
              performBackup: false,
            });
            if (!a) return;
            req.confirm_save_risk = true;
            req.extra_backup_save_folder = a.backupFolder;
            continue;
          }
          if (r.status === "needs_version_confirm" && r.version_change) {
            const c = await confirmVersionChange(r.version_change);
            if (c === "cancel") return;
            if (c === "updates") return navigate("updates", { tab: "queue" });
            req.acknowledge_version_change = true;
            req.backup_all_saves = c === "backup_all";
            continue;
          }
          if (r.status === "launched" || r.status === "launched_unbound") {
            if (r.extra_backup_created) toast.success("已先备份存档", `${r.extra_backup_created.farm_name} · ${r.extra_backup_created.label}`);
            if (r.status === "launched" && r.switch_report && r.switch_report.enabled_count + r.switch_report.disabled_count > 0)
              toast.success(`已换成方案「${r.switch_report.profile_name}」`, `启用 ${r.switch_report.enabled_count} 个、停用 ${r.switch_report.disabled_count} 个组件`);
            afterLaunch(r.launch_result);
            if (r.status === "launched_unbound") offerBind(r.save_folder, r.farm_name);
            return;
          }
          toast.warning("游戏没有启动", r.message || undefined);
          return;
        }
      } catch (e) {
        setLaunch({ phase: "idle" });
        toast.error("没能从这个存档开始游戏", e);
      } finally {
        setLaunching(false);
        setLaunchingSave(null);
      }
    },
    [settings, confirmSaveRisk, confirmVersionChange, navigate, toast, afterLaunch, offerBind, setLaunch],
  );

  const selectExclusive = useCallback(
    async (groupId: string, key: string | null) => {
      const pre = await api.selectExclusiveOption({ group_id: groupId, selected_suite_key: key, dry_run: true });
      const a = await confirmSaveRisk({ risks: pre.save_content_risks ?? [], verb: "切换" });
      if (!a) return null;
      return api.selectExclusiveOption({ group_id: groupId, selected_suite_key: key, dry_run: false });
    },
    [confirmSaveRisk],
  );

  const value = useMemo<SaveSafetyCtx>(
    () => ({ confirmSaveRisk, confirmVersionChange, startGame, startFromSave, selectExclusive, launching, launchingSave, bisectActive }),
    [confirmSaveRisk, confirmVersionChange, startGame, startFromSave, selectExclusive, launching, launchingSave, bisectActive],
  );

  return (
    <Ctx.Provider value={value}>
      {children}
      {risk && (
        <SaveRiskModal
          opts={risk}
          active={active}
          onDone={(a) => {
            risk.resolve(a);
            setRisk(null);
          }}
        />
      )}
      {version && (
        <VersionChangeModal
          v={version.v}
          onDone={(c) => {
            version.resolve(c);
            setVersion(null);
          }}
        />
      )}
      {choose && (
        <ChooseProfileModal
          r={choose.r}
          onDone={(id) => {
            choose.resolve(id);
            setChoose(null);
          }}
        />
      )}
    </Ctx.Provider>
  );
}

// ─────────────────────────── F1 风险确认框 ───────────────────────────

export function riskSummary(r: Pick<SaveContentRiskItem, "save_content">) {
  return r.save_content.map((x) => x.summary_zh).join("；");
}

function SaveRiskModal({ opts, active, onDone }: { opts: SaveRiskOptions; active: ModProfile | null; onDone: (a: SaveRiskAnswer) => void }) {
  const toast = useToast();
  const verb = opts.verb ?? "停用";
  const bound = opts.boundFolder !== undefined ? opts.boundFolder : (active?.bound_save_folder ?? null);
  const [saves, setSaves] = useState<SaveGameInfo[] | null>(null);
  const [pick, setPick] = useState<string>("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let alive = true;
    api
      .listSaves()
      .then((xs) => {
        if (!alive) return;
        const sorted = [...xs].sort((a, b) => b.last_played_at.localeCompare(a.last_played_at));
        setSaves(sorted);
        setPick((p) => p || sorted[0]?.folder_name || "");
      })
      .catch(() => alive && setSaves([]));
    return () => {
      alive = false;
    };
  }, []);
  const boundFarm = opts.boundFarmName ?? saves?.find((s) => s.folder_name === bound)?.farm_name ?? bound?.replace(/_\d+$/, "") ?? null;
  const target = bound ?? (pick || null);
  const n = opts.risks.length;
  const direct = opts.risks.filter((r) => r.reason_kind !== "cascade");
  const cascade = opts.risks.filter((r) => r.reason_kind === "cascade");

  const backupThen = async () => {
    if (!target) return;
    if (opts.performBackup === false) return onDone({ backupFolder: target });
    setBusy(true);
    try {
      const rec = await api.backupSave({ save_folder: target, label: `${verb}模组前备份` });
      toast.success(`已备份存档「${rec.farm_name}」`, "在「玩法方案 · 存档与备份」里能找到");
      onDone({ backupFolder: target });
    } catch (e) {
      toast.error("存档没备份成功，这次先不动模组", e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open
      onClose={() => !busy && onDone(null)}
      tone="warning"
      width="max-w-xl"
      icon={
        <ModalIcon tone="warning">
          <ShieldAlert className="size-4" />
        </ModalIcon>
      }
      title={n === 1 ? `「${opts.risks[0].display_name}」会往存档里加东西` : `有 ${n} 个模组会往存档里加东西`}
      subtitle={`${verb}后，存档里用到它们的东西可能会出问题`}
      footer={
        <>
          <Button variant="ghost" disabled={busy} onClick={() => onDone(null)}>
            取消
          </Button>
          <Button variant="secondary" disabled={busy} onClick={() => onDone({ backupFolder: null })} data-testid="save-risk-continue">
            仍然{verb}
          </Button>
          <Button variant="primary" icon={<ArchiveRestore className="size-4" />} loading={busy} disabled={!target} onClick={backupThen} data-testid="save-risk-backup">
            先备份存档再{verb}
          </Button>
        </>
      }
    >
      <div className="space-y-3" data-testid="save-risk-dialog">
        {opts.context && <p className="text-footnote text-ink-2">{opts.context}</p>}
        <ul className="scroll-thin max-h-[34vh] space-y-1.5 overflow-y-auto rounded-card bg-fill p-2.5">
          {[...direct, ...cascade].map((r) => (
            <li key={r.suite_key} className="rounded-sm bg-surface px-3 py-2">
              <p className="flex min-w-0 items-center gap-2">
                <span className="min-w-0 truncate text-footnote font-medium text-ink" title={r.display_name}>
                  {r.display_name}
                </span>
                {r.reason_kind === "cascade" && (
                  <Badge size="xs" tone="warning" className="shrink-0" title={r.via_suite_name ? `它要用到「${r.via_suite_name}」，那个停了它也会跟着失效` : "它要用到的前置被停了，它也会跟着失效"}>
                    跟着失效
                  </Badge>
                )}
              </p>
              <p className="mt-0.5 text-caption leading-relaxed break-words text-ink-2">{riskSummary(r)}</p>
              {r.reason_kind === "cascade" && r.via_suite_name && (
                <p className="mt-0.5 truncate text-caption text-ink-3" title={r.via_suite_name}>
                  因为它要用到「{r.via_suite_name}」
                </p>
              )}
            </li>
          ))}
        </ul>
        <div className="flex items-start gap-2 rounded-card bg-warning-soft px-3.5 py-2.5 text-footnote text-ink">
          <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" />
          <div className="min-w-0 space-y-1">
            <p>
              <b>{verb}期间别读用到它们的存档，至少别存档</b>（睡觉过夜也会自动存档）。
            </p>
            <p className="text-ink-2">这时候存了档，存档里这些模组加的物品、地点、角色等可能会消失、变成错误物品，严重时读档会报错。等把它们重新启用后再玩就没事。</p>
          </div>
        </div>
        <div className="text-footnote text-ink-2">
          {bound ? (
            <p>
              「先备份存档再{verb}」会备份当前玩法方案绑定的存档「<span className="font-medium text-ink">{boundFarm}</span>」。
            </p>
          ) : saves === null ? (
            <Spinner label="正在读取存档…" />
          ) : saves.length === 0 ? (
            <p className="text-ink-3">没找到存档，没法先备份。</p>
          ) : (
            <label className="flex flex-wrap items-center gap-x-2 gap-y-1.5">
              <span>当前方案没有绑定存档，选一个要备份的：</span>
              <Select fieldSize="sm" className="w-auto max-w-full min-w-[180px]" value={pick} onChange={(e) => setPick(e.target.value)} aria-label="要备份的存档">
                {saves.map((s) => (
                  <option key={s.folder_name} value={s.folder_name}>
                    {s.farm_name} · {formatRelative(s.last_played_at)}玩过
                  </option>
                ))}
              </Select>
            </label>
          )}
        </div>
      </div>
    </Modal>
  );
}

// ─────────────────────────── F2 版本变化检查框 ───────────────────────────

function VerRow({ label, from, to, changed }: { label: string; from: string | null; to: string | null; changed: boolean }) {
  return (
    <div className="flex min-w-0 items-center gap-3 rounded-sm bg-fill px-3 py-2">
      <span className="w-14 shrink-0 text-footnote text-ink-3">{label}</span>
      {changed ? (
        from || to ? (
          <span className="num flex min-w-0 items-center gap-1.5 text-callout font-medium text-ink">
            <span className="truncate">{from ?? "未知"}</span>
            <ArrowRight className="size-3.5 shrink-0 text-ink-3" />
            <span className="truncate text-accent-ink">{to ?? "未知"}</span>
          </span>
        ) : (
          <span className="text-callout font-medium text-ink">检测到文件变了，读不出版本号</span>
        )
      ) : (
        <span className="num truncate text-callout text-ink-2">{to ?? from ?? "未知"}（没变）</span>
      )}
    </div>
  );
}

const AFFECTED_TITLE: [keyof Pick<VersionChangeCheck, "unmet_api_mods" | "unmet_game_mods" | "compat_problem_mods">, string][] = [
  ["unmet_api_mods", "要求更新的 SMAPI"],
  ["unmet_game_mods", "要求更新的游戏版本"],
  ["compat_problem_mods", "兼容列表说有问题"],
];

function VersionChangeModal({ v, onDone }: { v: VersionChangeCheck; onDone: (c: VersionChoice) => void }) {
  const total = v.unmet_api_mods.length + v.unmet_game_mods.length + v.compat_problem_mods.length;
  return (
    <Modal
      open
      onClose={() => onDone("cancel")}
      tone="warning"
      width="max-w-xl"
      icon={
        <ModalIcon tone="warning">
          <CircleAlert className="size-4" />
        </ModalIcon>
      }
      title={v.game_changed && v.smapi_changed ? "游戏和 SMAPI 都更新过了" : v.smapi_changed ? "SMAPI 更新过了" : "游戏更新过了"}
      subtitle="开玩前先看一眼，免得进不去或闪退"
      footer={
        <>
          <Button variant="ghost" icon={<CloudDownload className="size-4" />} onClick={() => onDone("updates")}>
            去检查更新
          </Button>
          <Button variant="secondary" icon={<Play className="size-4" />} onClick={() => onDone("launch")} data-testid="version-launch">
            仍然启动
          </Button>
          <Button variant="primary" icon={<HardDriveDownload className="size-4" />} onClick={() => onDone("backup_all")} data-testid="version-backup-launch">
            先备份全部存档再启动
          </Button>
        </>
      }
    >
      <div className="space-y-3" data-testid="version-change-dialog">
        <p className="text-callout font-medium text-ink">{v.summary_zh}</p>
        <div className="space-y-1.5">
          <VerRow label="星露谷" from={v.old_game_version} to={v.new_game_version} changed={v.game_changed} />
          <VerRow label="SMAPI" from={v.old_smapi_version} to={v.new_smapi_version} changed={v.smapi_changed} />
        </div>
        {v.smapi_lagging_behind_game && (
          <div className="flex items-start gap-2 rounded-card bg-warning-soft px-3.5 py-2.5 text-footnote text-ink">
            <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" />
            <p className="min-w-0">游戏更新了，但 SMAPI 还是老版本。老版本 SMAPI 配新版游戏，很可能进不去或者闪退。</p>
          </div>
        )}
        {v.advice_zh.length > 0 && (
          <ul className="space-y-1 text-footnote text-ink-2">
            {v.advice_zh.map((a) => (
              <li key={a} className="flex gap-2">
                <span className="mt-[7px] size-1 shrink-0 rounded-full bg-ink-3" />
                <span className="min-w-0">{a}</span>
              </li>
            ))}
          </ul>
        )}
        <section>
          <h3 className="mb-1.5 text-footnote font-semibold text-ink">{total ? `可能有问题的模组（${total} 个）` : "没发现明显有问题的模组"}</h3>
          {total > 0 && (
            <div className="scroll-thin max-h-[30vh] space-y-2.5 overflow-y-auto rounded-card bg-fill p-2.5">
              {AFFECTED_TITLE.filter(([k]) => v[k].length > 0).map(([k, title]) => (
                <div key={k}>
                  <p className="mb-1 text-caption font-semibold text-ink-3">{title}</p>
                  <ul className="space-y-1">
                    {v[k].map((m) => (
                      <AffectedRow key={`${k}-${m.suite_key}`} m={m} />
                    ))}
                  </ul>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </Modal>
  );
}

function AffectedRow({ m }: { m: VersionAffectedMod }) {
  return (
    <li className="rounded-sm bg-surface px-3 py-1.5">
      <p className="flex min-w-0 items-center gap-2">
        <span className="min-w-0 truncate text-footnote font-medium text-ink" title={m.display_name}>
          {m.display_name}
        </span>
        <span className="num shrink-0 text-caption text-ink-4">v{m.installed_version}</span>
        {m.has_update && (
          <Badge size="xs" tone="accent" className="ml-auto shrink-0">
            有新版
          </Badge>
        )}
      </p>
      <p className="mt-0.5 text-caption break-words text-ink-2">{m.reason_zh}</p>
    </li>
  );
}

// ─────────────────────────── F3 多方案时选一个 ───────────────────────────

function ChooseProfileModal({ r, onDone }: { r: LaunchForSaveResponse; onDone: (id: string | null) => void }) {
  const list = r.candidate_profiles;
  const [pick, setPick] = useState(() => list.find((p) => p.is_active)?.id ?? list[0]?.id ?? "");
  return (
    <Modal
      open
      onClose={() => onDone(null)}
      width="max-w-md"
      icon={
        <ModalIcon>
          <Gamepad2 className="size-4" />
        </ModalIcon>
      }
      title={`「${r.farm_name}」绑定了 ${list.length} 套方案`}
      subtitle="这次用哪一套模组开始游戏？"
      footer={
        <>
          <Button variant="ghost" onClick={() => onDone(null)}>
            取消
          </Button>
          <Button variant="primary" icon={<Play className="size-4" />} disabled={!pick} onClick={() => onDone(pick)} data-testid="choose-profile-go">
            用这套方案开始游戏
          </Button>
        </>
      }
    >
      <div className="space-y-2" role="radiogroup" aria-label="选择玩法方案" data-testid="choose-profile-dialog">
        {list.map((p) => (
          <RadioRow key={p.id} checked={pick === p.id} onSelect={() => setPick(p.id)}>
            <span className="flex min-w-0 items-center gap-2">
              <span className="size-2 shrink-0 rounded-full" style={{ background: p.color }} />
              <span className="min-w-0 truncate text-callout font-medium text-ink" title={p.name}>
                {p.name}
              </span>
              {p.is_active && (
                <Badge size="xs" tone="accent" className="shrink-0">
                  正在使用
                </Badge>
              )}
            </span>
            <span className="mt-0.5 block truncate text-caption text-ink-3" title={p.description || undefined}>
              {p.description || "没有备注"}
            </span>
          </RadioRow>
        ))}
        <p className="pt-1 text-caption text-ink-3">选的不是正在用的方案时，会先换成那套模组；有会往存档里加东西的模组要停用，还会先问你。</p>
      </div>
    </Modal>
  );
}

// ─────────────────────────── F3 不一致提醒条 ───────────────────────────

export function MismatchBanner({ notice, className }: { notice: SaveProfileMismatchNotice; className?: string }) {
  const { profiles, bump } = useApp();
  const toast = useToast();
  const [busy, setBusy] = useState<"dismiss" | "rebind" | null>(null);
  const [switchTo, setSwitchTo] = useState<ModProfile | null>(null);
  const bound = notice.bound_profile_ids.map((id, i) => {
    const p = profiles.find((x) => x.id === id) ?? null;
    return { p, name: notice.bound_profile_names[i] ?? p?.name ?? "" };
  });
  const played = notice.played_profile_id ? profiles.find((p) => p.id === notice.played_profile_id) : null;
  const playedOther = played?.bound_save_folder && played.bound_save_folder !== notice.save_folder ? played.bound_save_folder : null;
  const resolve = async (action: "dismiss" | "rebind_to_played") => {
    setBusy(action === "dismiss" ? "dismiss" : "rebind");
    try {
      await api.resolveSaveProfileMismatch({ action });
      if (action === "rebind_to_played") toast.success(`「${notice.farm_name}」改成绑定方案「${notice.played_profile_name}」了`);
      bump();
    } catch (e) {
      toast.error("没处理成功", e);
    } finally {
      setBusy(null);
    }
  };
  return (
    <section className={cx("card flex items-start gap-3 px-5 py-4", className)} role="region" aria-label="存档和方案不一致" data-testid="mismatch-banner">
      <span className="grid size-9 shrink-0 place-items-center rounded-full bg-warning-soft text-warning">
        <Link2 className="size-4" />
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-callout font-medium break-words text-ink">{notice.message_zh}</p>
        <p className="mt-0.5 text-footnote text-ink-3">
          存档里可能少了另一套方案的东西。可以换回存档绑定的方案，或者把这个存档改成绑定你上次用的方案。
          {playedOther && `（改绑后，「${notice.played_profile_name}」原来绑定的存档会解绑）`}
        </p>
        <div className="mt-2.5 flex flex-wrap items-center gap-2">
          {bound
            .filter((b) => b.p)
            .slice(0, 2)
            .map((b) => (
              <Button key={b.p!.id} size="sm" variant="primary" className="max-w-[260px]" disabled={!!busy} onClick={() => setSwitchTo(b.p)} title={`切到方案「${b.name}」`}>
                <span className="truncate">切到方案「{b.name}」</span>
              </Button>
            ))}
          {notice.played_profile_id && (
            <Button size="sm" variant="secondary" className="max-w-[260px]" loading={busy === "rebind"} disabled={!!busy} onClick={() => resolve("rebind_to_played")} title={`改成绑定方案「${notice.played_profile_name}」`}>
              <span className="truncate">改成绑定方案「{notice.played_profile_name}」</span>
            </Button>
          )}
          <Button size="sm" variant="ghost" loading={busy === "dismiss"} disabled={!!busy} icon={<X className="size-3.5" />} onClick={() => resolve("dismiss")}>
            不再提醒
          </Button>
        </div>
      </div>
      <ProfileSwitchDialog profile={switchTo} onClose={() => setSwitchTo(null)} />
    </section>
  );
}
