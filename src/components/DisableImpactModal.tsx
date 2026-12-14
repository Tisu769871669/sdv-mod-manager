import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from "react";
import { ArrowRight, GitBranch, PowerOff, Trash2 } from "lucide-react";
import type { DependentSummary, DisableImpactRequest, ModSuite } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { Modal, ModalIcon, useConfirm, useToast } from "./overlays";
import { Badge, Button, Checkbox } from "./ui";

type TargetType = DisableImpactRequest["target_type"];

interface ToggleArgs {
  target_type: TargetType;
  targets: string[];
  enable: boolean;
  /** 用于弹窗与提示的人类可读目标名 */
  label: string;
}

interface ImpactState {
  args: ToggleArgs;
  targetCount: number;
  affected: DependentSummary[];
  resolve: (choice: "target_only" | "cascade" | "cancel") => void;
}

interface ModActions {
  /** 启用/禁用：禁用前必定调用 preview_disable_impact，存在下游依赖时弹出级联确认 */
  toggle: (args: ToggleArgs) => Promise<boolean>;
  uninstall: (suites: Pick<ModSuite, "suite_key" | "display_name">[]) => Promise<boolean>;
  pending: Set<string>;
}

const Ctx = createContext<ModActions | null>(null);

export function ModActionsProvider({ children }: { children: ReactNode }) {
  const toast = useToast();
  const confirm = useConfirm();
  const { bump, navigate } = useApp();
  const [impact, setImpact] = useState<ImpactState | null>(null);
  const [pending, setPending] = useState<Set<string>>(new Set());
  const pendingRef = useRef(pending);
  pendingRef.current = pending;

  const mark = (keys: string[], on: boolean) =>
    setPending((p) => {
      const n = new Set(p);
      keys.forEach((k) => (on ? n.add(k) : n.delete(k)));
      return n;
    });

  const toggle = useCallback(
    async (args: ToggleArgs): Promise<boolean> => {
      mark(args.targets, true);
      try {
        let cascade = false;
        if (!args.enable) {
          const preview = await api.previewDisableImpact({ target_type: args.target_type, targets: args.targets });
          if (preview.affected_dependents.length > 0) {
            const choice = await new Promise<"target_only" | "cascade" | "cancel">((resolve) =>
              setImpact({ args, targetCount: preview.target_component_count, affected: preview.affected_dependents, resolve }),
            );
            setImpact(null);
            if (choice === "cancel") return false;
            cascade = choice === "cascade";
          }
        }
        const res = await api.toggleMods({
          target_type: args.target_type,
          targets: args.targets,
          enable: args.enable,
          cascade_dependents: cascade,
          dry_run: false,
        });
        toast.push({
          tone: "success",
          title: `${args.enable ? "已启用" : "已禁用"}：${args.label}`,
          message: `原地重命名 ${res.changed_count} 个组件目录（${args.enable ? "移除" : "添加"} . 前缀）${res.skipped_count ? `，跳过 ${res.skipped_count} 个已处于目标状态` : ""}${cascade ? `，含下游 ${res.affected_dependents.length} 个` : ""}`,
          action: res.job_id ? { label: "查看事务", onClick: () => navigate("history", { tab: "jobs" }) } : undefined,
        });
        bump();
        return true;
      } catch (e) {
        toast.error(`${args.enable ? "启用" : "禁用"}失败：${args.label}`, e);
        return false;
      } finally {
        mark(args.targets, false);
      }
    },
    [bump, navigate, toast],
  );

  const uninstall = useCallback(
    async (suites: Pick<ModSuite, "suite_key" | "display_name">[]) => {
      if (suites.length === 0) return false;
      const ok = await confirm({
        title: `软卸载 ${suites.length} 个 Mod 到回收站？`,
        tone: "danger",
        confirmText: "移入回收站",
        message: (
          <div className="space-y-2">
            <p>以下 Suite 的全部组件目录将移入便携 <code className="num rounded bg-linen px-1">./data/trash/</code>，可在「时光机与回收站」一键原样还原。</p>
            <ul className="scroll-thin max-h-40 space-y-1 overflow-y-auto rounded-lg border border-line bg-canvas p-2 text-[12.5px]">
              {suites.map((s) => (
                <li key={s.suite_key} className="flex items-center gap-2">
                  <Trash2 className="size-3.5 text-clay" />
                  {s.display_name}
                </li>
              ))}
            </ul>
          </div>
        ),
      });
      if (!ok) return false;
      try {
        const keys = suites.map((s) => s.suite_key);
        const rep = await api.uninstallSuites({ suite_keys: keys, include_orphan_translations: false });
        const orphans = rep.orphan_translations ?? [];
        toast.push({
          tone: "success",
          title: `已软卸载 ${rep.affected_count} 个 Suite`,
          message: rep.message,
          action: { label: "打开回收站", onClick: () => navigate("history", { tab: "trash" }) },
        });
        bump();
        if (orphans.length > 0) {
          const also = await confirm({
            title: `检测到 ${orphans.length} 个孤儿独立汉化 Mod`,
            message: (
              <div className="space-y-2">
                <p>本体已卸载，以下独立汉化 Mod 将无法加载（SMAPI 会跳过）。是否一并移入回收站？</p>
                <ul className="space-y-1 rounded-lg border border-plum-line bg-plum-soft/50 p-2 text-[12.5px] text-plum">
                  {orphans.map((o) => (
                    <li key={o.suite_key}>· {o.display_name}</li>
                  ))}
                </ul>
              </div>
            ),
            confirmText: "一并卸载",
            cancelText: "保留",
          });
          if (also) {
            await api.uninstallSuites({ suite_keys: orphans.map((o) => o.suite_key), include_orphan_translations: false });
            toast.success(`已一并卸载 ${orphans.length} 个孤儿汉化`);
            bump();
          }
        }
        return true;
      } catch (e) {
        toast.error("软卸载失败", e);
        return false;
      }
    },
    [bump, confirm, navigate, toast],
  );

  return (
    <Ctx.Provider value={{ toggle, uninstall, pending }}>
      {children}
      <DisableImpactModal state={impact} />
    </Ctx.Provider>
  );
}

export function useModActions(): ModActions {
  const c = useContext(Ctx);
  if (!c) throw new Error("useModActions must be used inside ModActionsProvider");
  return c;
}

const TARGET_LABEL: Record<TargetType, string> = { suite: "Mod 套件", component: "组件", category: "分类目录" };

function DisableImpactModal({ state }: { state: ImpactState | null }) {
  const [ack, setAck] = useState(false);
  const { openSuite } = useApp();
  if (!state) return null;
  const n = state.affected.length;
  const byCat = new Map<string, DependentSummary[]>();
  for (const d of state.affected) byCat.set(d.category, [...(byCat.get(d.category) ?? []), d]);
  const close = (c: "target_only" | "cascade" | "cancel") => {
    setAck(false);
    state.resolve(c);
  };
  return (
    <Modal
      open
      onClose={() => close("cancel")}
      tone="warning"
      width="max-w-2xl"
      icon={
        <ModalIcon tone="amber">
          <GitBranch className="size-4" />
        </ModalIcon>
      }
      title={`禁用将影响 ${n} 个下游已启用 Mod`}
      subtitle={`目标${TARGET_LABEL[state.args.target_type]}：${state.args.label}（${state.targetCount} 个组件）`}
      footer={
        <>
          <Button variant="ghost" onClick={() => close("cancel")}>
            取消
          </Button>
          <Button variant="secondary" icon={<PowerOff className="size-4" />} onClick={() => close("target_only")}>
            仅禁用目标
          </Button>
          <Button variant="amber" icon={<GitBranch className="size-4" />} disabled={!ack} onClick={() => close("cascade")}>
            连同下游 {n} 个一起禁用
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <p className="text-[13px] leading-relaxed text-ink-soft">
          以下 Mod 把目标列为<b className="text-ink">必需前置</b>。若仅禁用目标，它们会在下次启动时被 SMAPI 跳过并产生红字报错；
          选择级联禁用可保持日志干净（全部操作均记录事务，可一键回滚）。
        </p>
        <div className="scroll-thin max-h-[46vh] space-y-3 overflow-y-auto rounded-xl border border-line bg-canvas p-3">
          {[...byCat.entries()].map(([cat, list]) => (
            <div key={cat}>
              <div className="mb-1.5 flex items-center gap-2 text-[11.5px] font-semibold text-ink-mute">
                <span>{cat}</span>
                <span className="num">{list.length}</span>
              </div>
              <ul className="space-y-1">
                {list.map((d) => (
                  <li key={d.unique_id} className="flex items-center gap-2 rounded-lg border border-line bg-surface px-3 py-1.5 text-[12.5px]">
                    <span className="size-1.5 shrink-0 rounded-full bg-pine" />
                    <button
                      type="button"
                      className="min-w-0 truncate text-left font-medium text-ink hover:text-pine hover:underline"
                      onClick={() => openSuite(d.suite_key)}
                    >
                      {d.display_name}
                    </button>
                    <span className="num hidden truncate text-[11px] text-ink-faint md:inline">{d.unique_id}</span>
                    <span className="ml-auto flex shrink-0 items-center gap-1 text-[11px] text-ink-mute">
                      依赖
                      <ArrowRight className="size-3" />
                      <Badge size="xs" tone="amber">
                        {d.via_dependency_id}
                      </Badge>
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </div>
        <div className="rounded-lg border border-amber-line bg-amber-soft/60 px-3 py-2">
          <Checkbox checked={ack} onChange={setAck} label={<span className="text-[12.5px] text-amber-ink">我已确认要连同上述 {n} 个下游 Mod 一起禁用</span>} />
        </div>
      </div>
    </Modal>
  );
}
