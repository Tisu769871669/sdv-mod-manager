import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from "react";
import { ArrowRight, GitBranch, PowerOff } from "lucide-react";
import type { DependentSummary, DisableImpactRequest, ModSuite } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { Modal, ModalIcon, useConfirm, useToast } from "./overlays";
import { Button, Checkbox } from "./ui";
import { useSaveSafety } from "./SaveSafety";

type TargetType = DisableImpactRequest["target_type"];

interface ToggleArgs {
  target_type: TargetType;
  targets: string[];
  enable: boolean;
  /** 用于弹窗与提示的人类可读目标名 */
  label: string;
  /** 成功提示里的补充说明（没有连带停用 / 跳过时显示） */
  doneMessage?: string;
}

interface ImpactState {
  args: ToggleArgs;
  targetCount: number;
  affected: DependentSummary[];
  resolve: (choice: "target_only" | "cascade" | "cancel") => void;
}

interface ModActions {
  /** 启用/停用：停用前必定调用 preview_disable_impact，存在下游依赖时弹出级联确认 */
  toggle: (args: ToggleArgs) => Promise<boolean>;
  uninstall: (suites: Pick<ModSuite, "suite_key" | "display_name">[]) => Promise<boolean>;
  pending: Set<string>;
}

const Ctx = createContext<ModActions | null>(null);

export function ModActionsProvider({ children }: { children: ReactNode }) {
  const toast = useToast();
  const confirm = useConfirm();
  const { bump, navigate } = useApp();
  const { confirmSaveRisk } = useSaveSafety();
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
          // V1.5 F1：要停用的（含连带失效的下游）里有会往存档里加东西的模组 → 先提醒，可先备份存档
          const risks = preview.save_content_risks ?? [];
          if (risks.length > 0) {
            const ok = await confirmSaveRisk({ risks, verb: "停用", boundFolder: preview.active_bound_save_folder, boundFarmName: preview.active_bound_save_farm_name });
            if (!ok) return false;
          }
        }
        const res = await api.toggleMods({
          target_type: args.target_type,
          targets: args.targets,
          enable: args.enable,
          cascade_dependents: cascade,
          dry_run: false,
        });
        const undo = async () => {
          try {
            if (res.job_id) await api.rollbackJob({ job_id: res.job_id });
            else await api.toggleMods({ target_type: args.target_type, targets: args.targets, enable: !args.enable, cascade_dependents: false, dry_run: false });
            toast.success("已撤销", `${args.label} 恢复为${args.enable ? "停用" : "启用"}`);
            bump();
          } catch (e) {
            toast.error("撤销没成功", e);
          }
        };
        toast.push({
          tone: "success",
          title: `${args.enable ? "已启用" : "已停用"}：${args.label}`,
          message: cascade ? `连同依赖它的 ${res.affected_dependents.length} 个模组一起停用了` : res.skipped_count ? `${res.skipped_count} 个本来就是这个状态` : args.doneMessage,
          action: { label: "撤销", onClick: () => void undo() },
          duration: 7000,
        });
        // V1.5 F5-2：单独启用了随父模组停用的子模组
        if (res.parent_disabled_warning) toast.push({ tone: "warning", title: "它还是不会被加载", message: res.parent_disabled_warning, duration: 9000 });
        bump();
        return true;
      } catch (e) {
        toast.error(`${args.enable ? "启用" : "停用"}没成功：${args.label}`, e);
        return false;
      } finally {
        mark(args.targets, false);
      }
    },
    [bump, navigate, toast, confirmSaveRisk],
  );

  const uninstall = useCallback(
    async (suites: Pick<ModSuite, "suite_key" | "display_name">[]) => {
      if (suites.length === 0) return false;
      try {
        const keys = suites.map((s) => s.suite_key);
        // V1.5 F1：先预览，卸载的模组里有会往存档里加东西的 → 先提醒
        const pre = await api.uninstallSuites({ suite_keys: keys, include_orphan_translations: false, dry_run: true });
        let rep = pre;
        // 不支持预览的后端会直接卸载（返回里没有预览标记），这时就当已经卸载完成
        if (pre.dry_run === true) {
          const ok = await confirmSaveRisk({ risks: pre.save_content_risks ?? [], verb: "卸载" });
          if (!ok) return false;
          rep = await api.uninstallSuites({ suite_keys: keys, include_orphan_translations: false });
        }
        const orphans = rep.orphan_translations ?? [];
        const undo = async () => {
          try {
            const trash = await api.listTrash();
            const mine = trash.filter((t) => t.job_id === rep.job_id || keys.includes(t.suite_key));
            for (const t of mine) await api.restoreTrash({ trash_id: t.trash_id });
            toast.success("已撤销卸载", `${mine.length} 个模组已放回原处`);
            bump();
          } catch (e) {
            toast.error("撤销没成功", e);
          }
        };
        toast.push({
          tone: "success",
          title: suites.length === 1 ? `已卸载：${suites[0].display_name}` : `已卸载 ${rep.affected_count} 个模组`,
          message: "放进了回收站，随时能在「后悔药」里找回",
          action: { label: "撤销", onClick: () => void undo() },
          duration: 9000,
        });
        bump();
        if (orphans.length > 0) {
          const also = await confirm({
            title: `还有 ${orphans.length} 个汉化包没用了`,
            message: (
              <div className="space-y-2">
                <p>它们翻译的模组已经卸载，留着也不会生效。要一起放进回收站吗？</p>
                <ul className="space-y-1 rounded-sm bg-fill p-2.5 text-footnote text-ink-3">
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
            toast.success(`已一起卸载 ${orphans.length} 个汉化包`);
            bump();
          }
        }
        return true;
      } catch (e) {
        toast.error("卸载没成功", e);
        return false;
      }
    },
    [bump, confirm, navigate, toast, confirmSaveRisk],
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

const TARGET_LABEL: Record<TargetType, string> = { suite: "模组", component: "组件", category: "分类" };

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
        <ModalIcon tone="warning">
          <GitBranch className="size-4" />
        </ModalIcon>
      }
      title={`有 ${n} 个模组依赖「${state.args.label}」`}
      subtitle={`停用这个${TARGET_LABEL[state.args.target_type]}后，它们也没法正常工作`}
      footer={
        <>
          <Button variant="ghost" onClick={() => close("cancel")}>
            取消
          </Button>
          <Button variant="secondary" icon={<PowerOff className="size-4" />} onClick={() => close("target_only")}>
            只停用这一个
          </Button>
          <Button variant="secondary" icon={<GitBranch className="size-4" />} disabled={!ack} onClick={() => close("cascade")}>
            连同这 {n} 个一起停用
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <p className="text-footnote leading-relaxed text-ink-2">
          下面这些模组<b className="text-ink">必须</b>有它才能运行。只停用它的话，这些模组进游戏后会失效并报错；
          一起停用能保持干净。两种做法都能在「后悔药」里撤销。
        </p>
        <div className="scroll-thin max-h-[46vh] space-y-3 overflow-y-auto rounded-card p-3 bg-fill">
          {[...byCat.entries()].map(([cat, list]) => (
            <div key={cat}>
              <div className="mb-1.5 flex items-center gap-2 text-caption font-semibold text-ink-3">
                <span>{cat}</span>
                <span className="num">{list.length}</span>
              </div>
              <ul className="space-y-1">
                {list.map((d) => (
                  <li key={d.unique_id} className="flex items-center gap-2 rounded-sm px-3 py-1.5 text-footnote bg-fill">
                    <span className="size-1.5 shrink-0 rounded-full bg-accent" />
                    <button
                      type="button"
                      className="min-w-0 truncate text-left font-medium text-ink hover:text-accent-ink hover:underline"
                      onClick={() => openSuite(d.suite_key)}
                    >
                      {d.display_name}
                    </button>
                    <span className="ml-auto flex shrink-0 items-center gap-1 text-caption text-ink-3">
                      需要它
                      <ArrowRight className="size-3" />
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </div>
        <div className="rounded-sm bg-warning-soft/60 px-3 py-2">
          <Checkbox checked={ack} onChange={setAck} label={<span className="text-footnote text-warning">我确认要把这 {n} 个模组也一起停用</span>} />
        </div>
      </div>
    </Modal>
  );
}
