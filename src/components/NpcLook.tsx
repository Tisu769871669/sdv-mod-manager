// 角色换装（NPC 外观选择）：图鉴顶部的内置模组状态条、工具栏的批量操作、失效选择提示条、详情抽屉里的「外观」一节。
// 选择写进内置模组的 choices.json，游戏开着也能换（模组每 2 秒读一次），游戏里按 F6 切的也会同步回来。
import { useMemo, useRef, useState, type ReactNode } from "react";
import { Check, CircleAlert, Info, RotateCcw, Shirt, Sparkles, TriangleAlert, X } from "lucide-react";
import type { NpcLookCandidatesResponse, NpcLookHdFolderSummary, NpcLookHdOptionView, NpcLookModAction, NpcLookNpcSummary, NpcLookOptionView, NpcLookSetSummary, NpcLookStatus, NpcLookSummaryResponse } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { useAsync, type AsyncState } from "../lib/hooks";
import { errorCode, errorMessage } from "../lib/errors";
import { cx, formatNumber } from "../lib/format";
import { bulkCount, bulkSets, cmpVersion, hdSourceText, lookCleanedNames, setCoverText, variantChips, type BulkSet, type LookKind } from "../lib/npc-look-words";
import { Modal, ModalIcon, Popover, useConfirm, useToast } from "./overlays";
import { NpcFace, NpcHdFace } from "./NpcFace";
import { Badge, Button, Segmented } from "./ui";

/* ══════════════════════════ 数据 ══════════════════════════ */

/** 图鉴用的换装汇总：模组启停（version）和换装（lookVersion）后都重新读 */
export function useLookSummary(): AsyncState<NpcLookSummaryResponse> {
  const { version, lookVersion } = useApp();
  return useAsync(() => api.getNpcLookSummary(), [version, lookVersion]);
}

/** 安装 / 启用 / 更新 / 停用内置模组；装好、更新后给一个能撤销的提示 */
export function useLookModAction() {
  const { bump, bumpLooks } = useApp();
  const toast = useToast();
  const [busy, setBusy] = useState(false);
  // 内置模组放在被停用的父文件夹里时，安装 / 启用会被后端以 INVALID_INPUT 拒绝：
  // 原样显示后端的话（告诉玩家先启用外层文件夹或挪到 Mods 根目录），处理好后可以重试
  const [blocked, setBlocked] = useState<string | null>(null);
  const run = async (what: "install" | "disable") => {
    setBusy(true);
    try {
      const r = what === "install" ? await api.installNpcLookMod() : await api.disableNpcLookMod();
      const titles: Partial<Record<NpcLookModAction, string>> = {
        installed: "换装模组装好了",
        updated: "换装模组更新好了",
        updated_and_enabled: "换装模组更新好了",
        repaired: "内置模组的程序文件已补回",
        repaired_and_enabled: "内置模组的程序文件已补回，也重新启用了",
        enabled: "换装模组已启用",
        disabled: "换装模组已停用",
      };
      const title = titles[r.action as NpcLookModAction] ?? "换装模组已经是最新的";
      const jobId = r.job_id;
      toast.push({
        tone: "success",
        title,
        message: jobId ? "选过的外观都还在。后悔了可以点撤销，也可以在「后悔药」里撤销。" : undefined,
        action: jobId
          ? {
              label: "撤销",
              onClick: () =>
                void api
                  .rollbackJob({ job_id: jobId })
                  .then(() => {
                    toast.success("已撤销");
                    bump();
                    bumpLooks();
                  })
                  .catch((e) => toast.error("没能撤销", e)),
            }
          : undefined,
      });
      bump();
      bumpLooks();
      setBlocked(null);
    } catch (e) {
      if (what === "install" && errorCode(e) === "INVALID_INPUT") {
        const msg = errorMessage(e);
        setBlocked(msg);
        toast.push({ tone: "warning", title: "内置模组没能启用", message: msg, duration: 12000, action: { label: "重试", onClick: () => void run("install") } });
      } else toast.error(what === "install" ? "换装模组没装上" : "换装模组没能停用", e);
    } finally {
      setBusy(false);
    }
  };
  return { busy, blocked, install: () => run("install"), disable: () => run("disable") };
}

type ModState = "missing" | "disabled" | "update" | "ready";
const modState = (s: NpcLookStatus): ModState => (!s.installed ? "missing" : !s.enabled ? "disabled" : s.update_available ? "update" : "ready");

/** 内置模组装不上 / 启用不了时（比如外层文件夹被停用），原样显示后端的话，处理好后重试 */
export function LookModBlockedNote({ message, busy, onRetry, disabled }: { message: string; busy: boolean; onRetry: () => void; disabled?: boolean }) {
  return (
    <div className="flex w-full flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl bg-warning-soft px-3 py-2" data-testid="look-mod-blocked">
      <TriangleAlert className="size-4 shrink-0 text-warning" />
      <p className="min-w-[200px] flex-1 text-footnote leading-relaxed [overflow-wrap:anywhere] text-ink">{message}</p>
      <Button size="sm" variant="secondary" loading={busy} disabled={disabled} onClick={onRetry} data-testid="look-mod-retry">
        处理好了，重试
      </Button>
    </div>
  );
}

/* ══════════════════════════ 状态条 ══════════════════════════ */

export function NpcLookStatusBar({ summary }: { summary: NpcLookSummaryResponse | null }) {
  const { gameRunning } = useApp();
  const { busy, blocked, install, disable } = useLookModAction();
  if (!summary) return null;
  const s = summary.status;
  const state = modState(s);
  const n = summary.items.length;
  const gameNote = gameRunning && state !== "ready" ? "游戏开着，先退出游戏再" + (state === "missing" ? "安装" : state === "disabled" ? "启用" : "更新") : null;

  // 说明写成一整句纯文本：窄窗口换行时不会把「现在有」这类短片段单独挤到下一行
  const text: Record<ModState, { title: string; body: string; btn?: string }> = {
    missing: {
      title: "给每个角色单独选美化",
      body: `装了好几套立绘 / 行走图美化时，可以让每个角色各用各的。需要先装一个管家自带的小模组（只在游戏里换贴图，不改别的模组）。${n > 0 ? `现在有 ${formatNumber(n)} 位角色能换。` : ""}`,
      btn: "安装内置模组",
    },
    disabled: {
      title: "换装模组停用了",
      body: "选好的外观都还在，但进游戏不会生效。启用后就能继续换。",
      btn: "启用",
    },
    update: {
      title: "换装模组有新版本",
      body: `v${s.installed_version ?? "?"} → v${s.bundled_version}。${cmpVersion(s.installed_version, "1.1.0") < 0 && cmpVersion(s.bundled_version, "1.1.0") >= 0 ? "新版支持按角色选高清立绘。" : ""}更新只换模组本身，选好的外观和设置都会保留。`,
      btn: "更新",
    },
    ready: {
      title: "换装模组已就绪",
      body: `${formatNumber(n)} 位角色能换装${(summary.hd_switchable_count ?? 0) > 0 ? `（其中 ${formatNumber(summary.hd_switchable_count)} 位还能选高清立绘）` : ""}${summary.customized_npc_count > 0 ? `，已经给 ${formatNumber(summary.customized_npc_count)} 位选了外观` : ""}。点角色卡片就能换；游戏里也可以按 F6 切换。`,
    },
  };
  const t = text[state];
  return (
    <div
      className={cx("flex flex-wrap items-center gap-x-4 gap-y-2 rounded-card px-4 py-2.5", state === "ready" ? "bg-fill" : "bg-accent-soft")}
      data-testid="npc-look-status"
      data-state={state}
    >
      <Shirt className={cx("size-4 shrink-0", state === "ready" ? "text-ink-3" : "text-accent-ink")} />
      <div className="min-w-[240px] flex-1">
        <p className={cx("text-footnote font-semibold", state === "ready" ? "text-ink-2" : "text-ink")}>{t.title}</p>
        <p className="mt-0.5 text-footnote leading-relaxed text-ink-2">{t.body}</p>
        {gameNote && <p className="mt-0.5 text-caption text-warning">{gameNote}</p>}
      </div>
      {blocked && state !== "ready" && <LookModBlockedNote message={blocked} busy={busy} disabled={gameRunning} onRetry={() => void install()} />}
      {t.btn ? (
        <Button size="sm" variant="primary" loading={busy} disabled={gameRunning} title={gameNote ?? undefined} onClick={() => void install()} data-testid="npc-look-mod-action">
          {t.btn}
        </Button>
      ) : (
        <Button size="sm" variant="ghost" loading={busy} disabled={gameRunning} title={gameRunning ? "游戏开着，先退出游戏再停用" : "停用后选好的外观都还在，进游戏不生效"} onClick={() => void disable()}>
          停用
        </Button>
      )}
    </div>
  );
}

/* ══════════════════════════ 失效提示 ══════════════════════════ */

export function NpcLookCleanedNote() {
  const { lookCleaned, dismissLookCleaned } = useApp();
  if (!lookCleaned.length) return null;
  const names = lookCleanedNames(lookCleaned);
  const hdGone = lookCleaned.some((x) => x.kind === "hd");
  return (
    <div className="flex items-start gap-3 rounded-card bg-warning-soft px-4 py-2.5" role="note" data-testid="npc-look-cleaned">
      <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" />
      <p className="min-w-0 flex-1 text-footnote leading-relaxed break-words text-ink">
        <span className="font-semibold">{formatNumber(names.length)} 位角色的外观回到了默认：</span>
        {names.join("、")}。它们选的那一套所在的模组被停用或删除了{hdGone ? "（高清立绘也可能是 Portraiture 被停用了，选的高清立绘回到了跟随 Portraiture）" : ""}，重新启用模组后可以再选回来。
      </p>
      <button type="button" aria-label="知道了" title="知道了" onClick={dismissLookCleaned} className="grid size-6 shrink-0 place-items-center rounded-full text-ink-3 hover:bg-fill-2 hover:text-ink">
        <X className="size-3.5" />
      </button>
    </div>
  );
}

/* ══════════════════════════ 批量操作 ══════════════════════════ */

const KIND_TEXT: Record<LookKind, string> = { both: "立绘和行走图", portrait: "只换立绘", sprite: "只换行走图" };

export function NpcLookBulkActions({ summary }: { summary: NpcLookSummaryResponse | null }) {
  const { bumpLooks } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const [open, setOpen] = useState(false);
  // 窄窗口时按钮会换行到左边：弹出列表朝放得下的一侧展开，免得被侧栏挡住
  const [alignLeft, setAlignLeft] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const [picked, setPicked] = useState<BulkSet | null>(null);
  const [pickedHd, setPickedHd] = useState<{ id: string; name: string; count: number } | null>(null);
  const [resetting, setResetting] = useState(false);
  const items = useMemo(() => summary?.items ?? [], [summary]);
  const sets = useMemo(() => bulkSets(items), [items]);
  if (!summary || items.length === 0) return null;
  const installed = summary.status.installed;
  const why = installed ? undefined : "先在上面安装内置模组";
  const customized = summary.customized_npc_count;

  const resetAll = async () => {
    const ok = await confirm({
      title: "全部恢复默认？",
      message: (
        <p>
          给 <span className="num font-medium text-ink">{formatNumber(customized)}</span> 位角色选的外观都会清掉，立绘和行走图回到默认（也就是不用换装时游戏里本来的样子）
          {(summary.hd_switchable_count ?? 0) > 0 ? "，高清立绘回到「跟随 Portraiture」" : ""}。不会启用或停用任何模组。
        </p>
      ),
      confirmText: "全部恢复默认",
      tone: "danger",
    });
    if (!ok) return;
    setResetting(true);
    try {
      const r = await api.resetNpcLookChoices({ kind: "all" });
      toast.success(r.reset_count ? `已把 ${r.reset_count} 位角色恢复默认` : "本来就都是默认");
      bumpLooks();
    } catch (e) {
      toast.error("没能恢复默认", e);
    } finally {
      setResetting(false);
    }
  };

  return (
    <>
      <div className="relative" ref={anchor}>
        <Button
          size="sm"
          variant="secondary"
          icon={<Shirt />}
          disabled={!installed}
          title={why ?? "把所有有这一套的角色都换成它"}
          onClick={() => {
            const r = anchor.current?.getBoundingClientRect();
            const edge = anchor.current?.closest("main")?.getBoundingClientRect().left ?? 0;
            if (r) setAlignLeft(r.right - 340 < edge + 8);
            setOpen((v) => !v);
          }}
          aria-expanded={open}
          data-testid="npc-look-bulk"
        >
          全员换成…
        </Button>
        <Popover open={open} onClose={() => setOpen(false)} anchorClass={cx(alignLeft ? "left-0" : "right-0", "top-full mt-1.5")} className="w-[340px] max-w-[calc(100vw-48px)]">
          <div className="px-4 pt-3 pb-2">
            <p className="text-footnote font-semibold text-ink">全员换成哪一套？</p>
            <p className="mt-0.5 text-caption text-ink-3">没有这一套的角色保持不变。</p>
          </div>
          <ul className="scroll-thin max-h-[min(360px,60vh)] overflow-y-auto px-1.5 pb-1.5" role="menu" aria-label="选一套美化" data-testid="npc-look-bulk-list">
            {sets.map((s) => (
              <li key={s.id}>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setOpen(false);
                    setPicked(s);
                  }}
                  className="flex w-full min-w-0 items-center gap-3 rounded-ctl px-2.5 py-2 text-left hover:bg-fill-2 focus-visible:bg-fill-2"
                >
                  <span className="min-w-0 flex-1 truncate text-footnote font-medium text-ink" title={s.name}>
                    {s.name}
                  </span>
                  <span className="num shrink-0 text-caption whitespace-nowrap text-ink-3">{formatNumber(s.both)} 位</span>
                </button>
              </li>
            ))}
            {(summary.hd_folders?.length ?? 0) > 0 && (
              <>
                <li role="separator" className="mx-2 my-1.5 h-px bg-sep" />
                <li className="px-2.5 pt-0.5 pb-1 text-caption font-semibold text-ink-3">高清立绘（Portraiture）</li>
                {[{ id: "vanilla", name: "不用高清（显示普通立绘）", npc_count: summary.hd_switchable_count } as Pick<NpcLookHdFolderSummary, "id" | "name" | "npc_count">, ...summary.hd_folders].map((f) => (
                  <li key={`hd:${f.id}`}>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setOpen(false);
                        setPickedHd({ id: f.id, name: f.name, count: f.npc_count });
                      }}
                      className="flex w-full min-w-0 items-center gap-3 rounded-ctl px-2.5 py-2 text-left hover:bg-fill-2 focus-visible:bg-fill-2"
                      data-testid="npc-look-bulk-hd"
                    >
                      <Sparkles className="size-3.5 shrink-0 text-ink-3" />
                      <span className="min-w-0 flex-1 truncate text-footnote font-medium text-ink" title={f.name}>
                        {f.name}
                      </span>
                      <span className="num shrink-0 text-caption whitespace-nowrap text-ink-3">{formatNumber(f.npc_count)} 位</span>
                    </button>
                  </li>
                ))}
              </>
            )}
          </ul>
        </Popover>
      </div>
      <Button size="sm" variant="ghost" icon={<RotateCcw />} loading={resetting} disabled={!installed || customized === 0} title={why ?? (customized ? "把所有角色的外观选择清掉" : "现在都是默认")} onClick={() => void resetAll()} data-testid="npc-look-reset-all">
        全部恢复默认
      </Button>
      <BulkConfirm key={picked?.id ?? ""} set={picked} total={items.length} hdFolders={summary.hd_folders ?? []} onClose={() => setPicked(null)} />
      <HdBulkConfirm pick={pickedHd} total={summary.hd_switchable_count ?? 0} onClose={() => setPickedHd(null)} />
    </>
  );
}

/** 全员高清立绘换成某一套 / 全员不用高清（契约 P.3 apply_npc_look_set_to_all kind = hd） */
function HdBulkConfirm({ pick, total, onClose }: { pick: { id: string; name: string; count: number } | null; total: number; onClose: () => void }) {
  const { bumpLooks } = useApp();
  const toast = useToast();
  const [busy, setBusy] = useState(false);
  if (!pick) return null;
  const vanilla = pick.id === "vanilla";
  const skip = Math.max(0, total - pick.count);
  const apply = async () => {
    setBusy(true);
    try {
      const r = await api.applyNpcLookSetToAll({ set_id: pick.id, kind: "hd" });
      toast.success(vanilla ? `已把 ${r.applied_count} 位角色改成不用高清` : `已把 ${r.applied_count} 位角色的高清立绘换成「${r.set_name}」`, r.skipped_count ? `另有 ${r.skipped_count} 位没有这一套，保持不变` : undefined);
      bumpLooks();
      onClose();
    } catch (e) {
      toast.error("没能全员换高清立绘", e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      title={vanilla ? "全员不用高清立绘？" : `全员高清立绘换成「${pick.name}」？`}
      icon={
        <ModalIcon>
          <Sparkles />
        </ModalIcon>
      }
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={busy} disabled={pick.count === 0} onClick={() => void apply()} data-testid="npc-look-bulk-hd-confirm">
            {vanilla ? "都不用高清" : "换成这一套"}
          </Button>
        </>
      }
    >
      <div className="space-y-3 text-callout leading-relaxed text-ink-2" data-testid="npc-look-bulk-hd-dialog">
        <p>
          {vanilla ? (
            <>
              有高清立绘可选的 <span className="num font-semibold text-ink">{formatNumber(pick.count)}</span> 位角色，对话和资料页里都改成显示普通立绘（就是各自在「外观」里选的那一套）。
            </>
          ) : (
            <>
              会把 <span className="num font-semibold text-ink">{formatNumber(pick.count)}</span> 位角色的高清立绘固定成这一套
              {skip > 0 && (
                <>
                  ；另有 <span className="num font-semibold text-ink">{formatNumber(skip)}</span> 位没有这一套，保持不变
                </>
              )}
              。
            </>
          )}
        </p>
        <p className="text-footnote text-ink-3">只改高清立绘这一项，普通立绘和行走图不变。之后还能一个个单独改，也可以「全部恢复默认」。</p>
      </div>
    </Modal>
  );
}

function BulkConfirm({ set, total, hdFolders, onClose }: { set: BulkSet | null; total: number; hdFolders: NpcLookHdFolderSummary[]; onClose: () => void }) {
  const { bumpLooks } = useApp();
  const toast = useToast();
  const [kind, setKind] = useState<LookKind>("both");
  const [busy, setBusy] = useState(false);
  if (!set) return null;
  const n = bulkCount(set, kind);
  const skip = total - n;
  const apply = async () => {
    setBusy(true);
    try {
      const r = await api.applyNpcLookSetToAll({ set_id: set.id, kind });
      const notes: string[] = [];
      if (r.hd_auto_disabled_count > 0) notes.push(`其中 ${r.hd_auto_disabled_count} 位的高清立绘已自动改成不用高清，可在角色详情里改回`);
      if (r.skipped_count > 0) notes.push(`另有 ${r.skipped_count} 位没有这一套，保持不变`);
      toast.success(`已把 ${r.applied_count} 位角色换成「${r.set_name}」`, notes.length ? notes.join("；") : undefined);
      bumpLooks();
      onClose();
    } catch (e) {
      toast.error("没能全员换装", e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      title={`全员换成「${set.name}」？`}
      icon={
        <ModalIcon>
          <Shirt />
        </ModalIcon>
      }
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={busy} disabled={n === 0} onClick={() => void apply()} data-testid="npc-look-bulk-confirm">
            换成这一套
          </Button>
        </>
      }
    >
      <div className="space-y-3 text-callout leading-relaxed text-ink-2" data-testid="npc-look-bulk-dialog">
        <Segmented
          size="sm"
          ariaLabel="换哪些"
          value={kind}
          onChange={setKind}
          items={(Object.keys(KIND_TEXT) as LookKind[]).map((k) => ({ value: k, label: KIND_TEXT[k], count: bulkCount(set, k) }))}
        />
        <p data-testid="npc-look-bulk-counts">
          会把 <span className="num font-semibold text-ink">{formatNumber(n)}</span> 位角色的{kind === "both" ? "外观" : kind === "portrait" ? "立绘" : "行走图"}换成这一套
          {skip > 0 && (
            <>
              ；另有 <span className="num font-semibold text-ink">{formatNumber(skip)}</span> 位没有这一套，保持不变
            </>
          )}
          。
        </p>
        {kind === "both" && set.oneSided > 0 && (
          <p className="text-footnote text-ink-3">其中 {formatNumber(set.oneSided)} 位在这一套里只有立绘或只有行走图，缺的那一类会回到默认。</p>
        )}
        {kind === "both" && hdFolders.length > 0 && (
          <p className="text-footnote text-ink-3" data-testid="npc-look-bulk-hd-linked">
            {hdFolders.some((f) => f.suite_key === set.id)
              ? "装了高清立绘的角色会按整套联动（和游戏内 F6 一致）：这一套自带唯一高清的会一起换上；有普通立绘但没对应高清的会自动改成「不用高清」（以免盖住普通立绘，之后可改回）；只有行走图的，高清回到「跟随 Portraiture」。"
              : "装了高清立绘的角色会按整套联动（和游戏内 F6 一致）：这一套有普通立绘的，高清会自动改成「不用高清」（以免盖住普通立绘，之后可在角色详情里改回）；只有行走图的，高清回到「跟随 Portraiture」。"}
          </p>
        )}
        <p className="text-footnote text-ink-3">之后还能一个个单独改，也可以「全部恢复默认」。</p>
      </div>
    </Modal>
  );
}

/* ══════════════════════════ 卡片角标 ══════════════════════════ */

export function LookBadge({ look, custom }: { look: NpcLookNpcSummary; custom: string | null }) {
  return (
    <span
      className={cx(
        "absolute bottom-2 left-2 inline-flex h-[22px] max-w-[calc(100%-16px)] items-center gap-1 rounded-full px-2 text-caption font-medium whitespace-nowrap shadow-btn",
        custom ? "bg-accent text-on-accent" : "bg-raised/90 text-ink-2",
      )}
      title={custom ? `换装：现在用的是「${custom}」` : `能换装：${look.sets.length} 套可选`}
      data-testid="npc-look-badge"
    >
      <Shirt className="size-3 shrink-0" />
      <span className="min-w-0 truncate">{custom ?? "可换装"}</span>
    </span>
  );
}

/* ══════════════════════════ 详情抽屉：外观 ══════════════════════════ */

type Mode = "set" | "split";

/** 整套模式下哪一套是当前选中的：null = 默认；undefined = 立绘和行走图分别选了不同的套 */
function currentSet(c: NpcLookCandidatesResponse): string | null | undefined {
  const p = c.portrait.selected_option_id;
  const s = c.sprite.selected_option_id;
  if (!p && !s) return null;
  const id = (p ?? s)!;
  const set = c.sets.find((x) => x.id === id);
  if (!set) return undefined;
  const okP = set.has_portrait ? p === id : p === null;
  const okS = set.has_sprite ? s === id : s === null;
  return okP && okS ? id : undefined;
}

/** 详情抽屉用：这个角色的换装候选；没有可换的外观时为 null */
export function useLookCandidates(npcId: string): NpcLookCandidatesResponse | null {
  const { version, lookVersion } = useApp();
  const data = useAsync(async () => {
    try {
      const c = await api.getNpcLookCandidates({ npc_id: npcId });
      return c.portrait.options.length < 2 && c.sprite.options.length < 2 && (c.hd?.options.length ?? 0) === 0 ? null : c;
    } catch (e) {
      if (errorCode(e) === "NOT_FOUND") return null;
      throw e;
    }
  }, [npcId, version, lookVersion]);
  return data.data ?? null;
}

/** 玩家自己选了立绘时，详情顶部「现在游戏里用的」直接显示选的那一套 */
export function chosenPortrait(c: NpcLookCandidatesResponse | null): NpcLookOptionView | null {
  if (!c || !c.mod_installed || !c.mod_enabled || !c.portrait.selected_option_id) return null;
  return c.portrait.options.find((o) => o.id === c.portrait.selected_option_id) ?? null;
}

export function NpcLookSection({ c }: { c: NpcLookCandidatesResponse | null }) {
  if (!c) return null;
  return <LookBody key={c.npc_id} c={c} />;
}

function LookBody({ c }: { c: NpcLookCandidatesResponse }) {
  const { bumpLooks, gameRunning } = useApp();
  const toast = useToast();
  const { busy: modBusy, install } = useLookModAction();
  const cur = currentSet(c);
  const hasHd = (c.hd?.options.length ?? 0) > 0;
  const [mode, setMode] = useState<Mode>(cur === undefined ? "split" : "set");
  const [pending, setPending] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const canPick = c.mod_installed;

  const pick = async (kind: LookKind | "hd", optionId: string | null, label: string, key: string) => {
    if (!canPick || pending) return;
    setPending(key);
    try {
      const r = await api.setNpcLookChoice({ npc_id: c.npc_id, kind, option_id: optionId });
      setSaved(`已换成「${label}」${gameRunning ? "，游戏里大约 2 秒后生效" : ""}`);
      // V1.6 P.3：
      // 1) 整套换切到无对应高清的普通立绘时，后端已自动把高清改成「不用高清」（与游戏内 F6 一致），弹提示并允许一键「改回高清」
      // 2) 分开选模式只换普通立绘时不动高清，若会被高清盖住仍照旧顺手问一句
      if (r.hd_auto_disabled) {
        const prevId = r.previous_hd_id ?? null;
        const prevOpt = prevId ? c.hd.options.find((o) => o.id === prevId) : null;
        const prevLabel = prevId ? `「${prevOpt?.name ?? prevId}」` : "「跟随 Portraiture」";
        toast.push({
          tone: "accent",
          title: "高清已改成不用高清",
          message: `为了显示刚选的普通立绘，「${c.display_name}」的高清立绘已自动从${prevLabel}改成不用高清，随时可以改回。`,
          duration: 10000,
          action: {
            label: "改回高清",
            onClick: () =>
              void api
                .setNpcLookChoice({ npc_id: c.npc_id, kind: "hd", option_id: prevId })
                .then(() => {
                  toast.success(prevId ? `已改回高清立绘${prevLabel}` : "已改回跟随 Portraiture", "对话里会继续优先显示高清立绘");
                  bumpLooks();
                })
                .catch((e) => toast.error("没改回", e)),
          },
        });
      } else if (r.hd_occluding_portrait && !r.applied_hd)
        toast.push({
          tone: "accent",
          title: "对话里还是会显示高清立绘",
          message: `「${c.display_name}」现在用着 Portraiture 的高清立绘，它会盖住刚选的普通立绘。要改成不用高清吗？`,
          duration: 10000,
          action: {
            label: "改成不用高清",
            onClick: () =>
              void api
                .setNpcLookChoice({ npc_id: c.npc_id, kind: "hd", option_id: "vanilla" })
                .then(() => {
                  toast.success("已改成不用高清", "对话里会显示你选的普通立绘");
                  bumpLooks();
                })
                .catch((e) => toast.error("没改成", e)),
          },
        });
      bumpLooks();
    } catch (e) {
      toast.error("没换成", e);
    } finally {
      setPending(null);
    }
  };

  const optName = (list: NpcLookOptionView[], id: string | null) => (id ? (list.find((o) => o.id === id)?.name ?? null) : null);
  const defP = optName(c.portrait.options, c.portrait.default_option_id);
  const defS = optName(c.sprite.options, c.sprite.default_option_id);
  const defaultNow = defP && defS && defP !== defS ? `立绘「${defP}」，行走图「${defS}」` : `「${defP ?? defS ?? "游戏原版"}」`;

  return (
    <section aria-labelledby="npc-look-title" data-testid="npc-look-section">
      <div className="mb-3 flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <div className="min-w-0">
          <h3 id="npc-look-title" className="flex items-center gap-1.5 text-title3 font-semibold text-ink [&_svg]:size-4 [&_svg]:text-ink-3">
            <Shirt />
            外观
          </h3>
          <p className="mt-0.5 text-footnote text-ink-3">选这个角色在游戏里用哪一套美化。只换贴图，不会启用或停用任何模组。</p>
        </div>
        <Segmented
          size="sm"
          ariaLabel="怎么选"
          value={mode}
          onChange={setMode}
          items={[
            { value: "set", label: "整套换" },
            { value: "split", label: "分开选" },
          ]}
        />
      </div>

      <div className="space-y-2.5">
        {!c.mod_installed ? (
          <Note tone="accent" icon={<Info />} testId="npc-look-need-mod">
            <span className="min-w-0 flex-1">要先装管家自带的换装模组，才能给角色换外观。</span>
            <Button size="xs" variant="primary" loading={modBusy} disabled={gameRunning} title={gameRunning ? "游戏开着，先退出游戏再安装" : undefined} onClick={() => void install()}>
              安装内置模组
            </Button>
          </Note>
        ) : !c.mod_enabled ? (
          <Note tone="warning" icon={<TriangleAlert />}>
            换装模组停用了：这里还能选，但进游戏不会生效。可以在角色图鉴顶部启用它。
          </Note>
        ) : null}
        {hasHd ? (
          <Note tone="neutral" icon={<Info />} testId="npc-look-portraiture">
            这个角色装了 Portraiture 高清立绘，对话和资料页里会优先显示高清的。可以在下面选这个角色用哪套高清立绘，或者不用高清（那样对话里就显示这里选的普通立绘）。行走图不受影响。
          </Note>
        ) : c.portraiture_managed ? (
          <Note tone="neutral" icon={<Info />} testId="npc-look-portraiture">
            这个角色的立绘由 Portraiture 接管：对话时显示的是 Portraiture 的高清立绘，这里换的立绘在对话里看不到；行走图照常换。
          </Note>
        ) : null}
        {mode === "set" && cur === undefined && (
          <Note tone="neutral" icon={<Info />}>
            现在立绘和行走图分别用了不同的套，切到「分开选」能看清楚；点下面任意一套会整套换掉。
          </Note>
        )}
      </div>

      <div className="mt-3" aria-live="polite">
        {mode === "set" ? (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-3" role="radiogroup" aria-label="整套换" data-testid="npc-look-sets">
            <OptionCard
              title="默认"
              subtitle={`现在生效的是${defaultNow}`}
              face={(c.portrait.options.find((o) => o.id === c.portrait.default_option_id) ?? c.sprite.options.find((o) => o.id === c.sprite.default_option_id))?.preview ?? null}
              selected={cur === null}
              busy={pending === "set:default"}
              disabled={!canPick}
              onPick={() => void pick("both", null, "默认", "set:default")}
            />
            {c.sets.map((s) => (
              <SetCard key={s.id} c={c} s={s} selected={cur === s.id} busy={pending === `set:${s.id}`} disabled={!canPick} onPick={() => void pick("both", s.id, s.name, `set:${s.id}`)} />
            ))}
          </div>
        ) : (
          <div className="space-y-4" data-testid="npc-look-split">
            {(["portrait", "sprite"] as const).map((k) => {
              const slot = c[k];
              const label = k === "portrait" ? "立绘" : "行走图";
              if (slot.options.length === 0)
                return (
                  <p key={k} className="text-footnote text-ink-3">
                    {label}：没有可换的，一直用游戏里本来的。
                  </p>
                );
              const def = optName(slot.options, slot.default_option_id);
              return (
                <div key={k} data-testid={`npc-look-row-${k}`}>
                  <p className="mb-2 text-footnote font-semibold text-ink-2">{label}</p>
                  <div className="grid grid-cols-[repeat(auto-fill,minmax(136px,1fr))] gap-3" role="radiogroup" aria-label={label}>
                    <OptionCard
                      title="默认"
                      subtitle={`现在生效的是「${def ?? "游戏原版"}」`}
                      face={slot.options.find((o) => o.id === slot.default_option_id)?.preview ?? null}
                      selected={slot.selected_option_id === null}
                      busy={pending === `${k}:default`}
                      disabled={!canPick}
                      sprite={k === "sprite"}
                      onPick={() => void pick(k, null, `默认${label}`, `${k}:default`)}
                    />
                    {slot.options.map((o) => (
                      <OptionCard
                        key={o.id}
                        title={o.name}
                        face={o.preview}
                        chips={variantChips(o.variant_labels)}
                        notes={o.partial ? o.notes : []}
                        selected={slot.selected_option_id === o.id}
                        busy={pending === `${k}:${o.id}`}
                        disabled={!canPick}
                        sprite={k === "sprite"}
                        onPick={() => void pick(k, o.id, o.name, `${k}:${o.id}`)}
                      />
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {hasHd && <HdRow c={c} mode={mode} pending={pending} canPick={canPick} onPick={(id, label) => void pick("hd", id, label, `hd:${id ?? "follow"}`)} />}

      <p className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-footnote text-ink-3" data-testid="npc-look-footer">
        {saved && (
          <span className="inline-flex items-center gap-1 font-medium text-success" data-testid="npc-look-saved">
            <Check className="size-3.5" />
            {saved}
          </span>
        )}
        <span>游戏里也可以按 F6 切换，选择会同步到这里。</span>
      </p>
    </section>
  );
}

/** V1.5 P 节：「高清立绘」一行——不用高清 / 各高清文件夹 / 跟随 Portraiture 三种状态 */
function HdRow({ c, mode, pending, canPick, onPick }: { c: NpcLookCandidatesResponse; mode: Mode; pending: string | null; canPick: boolean; onPick: (id: string | null, label: string) => void }) {
  const hd = c.hd;
  const sel = hd.selected_option_id;
  const vanilla = hd.options.find((o) => o.id === "vanilla");
  const folders = hd.options.filter((o) => o.id !== "vanilla");
  // 「不用高清」的缩略图 = 这个角色现在选的普通立绘（没选就是默认的那一套）
  const normal = c.portrait.options.find((o) => o.id === (c.portrait.selected_option_id ?? c.portrait.default_option_id)) ?? c.portrait.options[0] ?? null;
  const active = c.portraiture_active_folder;
  const activeOpt = folders.find((o) => o.folder === active || o.id === active) ?? null;
  const showPlus = !c.portraiture_plus_enabled;
  return (
    <div className="mt-4 border-t border-sep pt-3" data-testid="npc-look-row-hd">
      <p className="text-footnote font-semibold text-ink-2">高清立绘（Portraiture）</p>
      <p className="mt-0.5 mb-2 text-caption leading-relaxed text-ink-3">
        「不用高清」= 对话里显示上面选的普通立绘；选某一套 = 这个角色固定用这套高清立绘；「跟随 Portraiture」= 管家不插手，由 Portraiture 自己的设置决定。
        {mode === "set" &&
          " 整套换会和游戏内 F6 一样联动高清：同模组刚好带唯一一套高清时会一起换上；有普通立绘但没对应高清时会自动改成「不用高清」（以免盖住普通立绘，随时可以改回）；选「默认」或只有行走图的套时，高清回到「跟随 Portraiture」。"}
      </p>
      {hd.warnings.length > 0 && (
        <details className="mb-2 rounded-ctl bg-warning-soft px-3.5 py-2 text-footnote text-ink" data-testid="npc-look-hd-warnings">
          <summary className="cursor-pointer select-none text-warning">
            <TriangleAlert className="mr-1 inline size-3.5 align-[-2px]" />有 {hd.warnings.length} 个高清立绘文件 Portraiture 读不了，或者会让它加载中断（点开看是哪些）
          </summary>
          <ul className="mt-1.5 space-y-1">
            {hd.warnings.map((w) => (
              <li key={w.rel_path} className="text-caption leading-snug break-words text-ink-2">
                <span className="num text-ink">{w.rel_path}</span>：{w.reason}
              </li>
            ))}
          </ul>
        </details>
      )}
      <div className="grid grid-cols-[repeat(auto-fill,minmax(136px,1fr))] gap-3" role="radiogroup" aria-label="高清立绘">
        {vanilla && (
          <OptionCard
            title="不用高清（显示普通立绘）"
            subtitle={normal ? `对话里显示「${normal.name}」` : "对话里显示游戏原版立绘"}
            face={normal?.preview ?? null}
            selected={sel === "vanilla"}
            busy={pending === "hd:vanilla"}
            disabled={!canPick}
            onPick={() => onPick("vanilla", "不用高清")}
          />
        )}
        {folders.map((o) => (
          <HdCard key={o.id} o={o} selected={sel === o.id} busy={pending === `hd:${o.id}`} disabled={!canPick} showPlus={showPlus} onPick={() => onPick(o.id, o.name)} />
        ))}
        <OptionCard
          title="跟随 Portraiture"
          subtitle={`管家不插手${active ? `，Portraiture 全局用的是「${activeOpt?.name ?? active}」` : ""}`}
          face={activeOpt?.preview ?? null}
          hdTile={activeOpt?.tile_size ?? null}
          placeholder={activeOpt ? undefined : <Sparkles className="size-7" />}
          selected={sel === null}
          busy={pending === "hd:follow"}
          disabled={!canPick}
          onPick={() => onPick(null, "跟随 Portraiture")}
        />
      </div>
    </div>
  );
}

function HdCard({ o, selected, busy, disabled, showPlus, onPick }: { o: NpcLookHdOptionView; selected: boolean; busy: boolean; disabled: boolean; showPlus: boolean; onPick: () => void }) {
  return (
    <OptionCard
      title={o.name}
      subtitle={hdSourceText(o.source_kind)}
      face={o.preview}
      hdTile={o.tile_size}
      chips={variantChips(o.variant_labels)}
      notes={o.requires_portraiture_plus && showPlus ? o.notes : []}
      selected={selected}
      busy={busy}
      disabled={disabled}
      onPick={onPick}
    />
  );
}

function SetCard({ c, s, selected, busy, disabled, onPick }: { c: NpcLookCandidatesResponse; s: NpcLookSetSummary; selected: boolean; busy: boolean; disabled: boolean; onPick: () => void }) {
  const p = c.portrait.options.find((o) => o.id === s.id);
  const sp = c.sprite.options.find((o) => o.id === s.id);
  const chips = variantChips([...(p?.variant_labels ?? []), ...(sp?.variant_labels ?? [])]);
  const notes = [...new Set([...(p?.partial ? p.notes : []), ...(sp?.partial ? sp.notes : [])])];
  return (
    <OptionCard
      title={s.name}
      subtitle={setCoverText(s)}
      face={(p ?? sp)?.preview ?? null}
      sprite={!p}
      chips={chips}
      notes={notes}
      selected={selected}
      busy={busy}
      disabled={disabled}
      onPick={onPick}
    />
  );
}

function OptionCard({
  title,
  subtitle,
  face,
  chips = [],
  notes = [],
  selected,
  busy,
  disabled,
  sprite,
  hdTile,
  placeholder,
  onPick,
}: {
  title: string;
  subtitle?: string;
  face: NpcLookOptionView["preview"];
  /** 高清立绘：按单格边长裁左上角第一格 */
  hdTile?: number | null;
  /** 没有图时放一个图标（比如「跟随 Portraiture」） */
  placeholder?: ReactNode;
  chips?: string[];
  notes?: string[];
  selected: boolean;
  busy: boolean;
  disabled: boolean;
  /** 行走图：整张图等比显示，不裁头像 */
  sprite?: boolean;
  onPick: () => void;
}) {
  const shown = chips.slice(0, 5);
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      aria-label={`${title}${subtitle ? `，${subtitle}` : ""}${selected ? "，正在用" : ""}`}
      disabled={disabled || busy}
      onClick={onPick}
      className={cx(
        "flex min-w-0 flex-col overflow-hidden rounded-card bg-surface text-left shadow-card transition-shadow disabled:cursor-default",
        selected ? "ring-2 ring-accent" : !disabled && "hover:ring-1 hover:ring-sep",
        disabled && !selected && "opacity-70",
      )}
      data-testid="npc-look-option"
      data-selected={selected ? "1" : undefined}
    >
      <span className="relative block bg-fill">
        {placeholder ? (
          <span className="grid aspect-square w-full place-items-center bg-fill-2 text-ink-3" aria-hidden>
            {placeholder}
          </span>
        ) : hdTile ? (
          <NpcHdFace image={face} name={title} tile={hdTile} />
        ) : (
          <NpcFace image={face} name={title} full={sprite} />
        )}
        {selected && (
          <span className="absolute inset-x-2 bottom-2 inline-flex items-center justify-center gap-1 truncate rounded-full bg-accent px-2 py-0.5 text-caption font-medium text-on-accent shadow-btn">
            <Check className="size-3 shrink-0" />
            正在用
          </span>
        )}
        {busy && <span className="absolute inset-0 animate-pulse bg-surface/40" />}
      </span>
      <span className="flex min-w-0 flex-1 flex-col gap-1 px-2.5 pt-2 pb-2.5">
        <span className="line-clamp-2 text-footnote leading-snug font-medium break-words text-ink" title={title}>
          {title}
        </span>
        {subtitle && <span className="text-caption leading-snug break-words text-ink-3">{subtitle}</span>}
        {shown.length > 0 && (
          <span className="flex flex-wrap gap-1" title={chips.join("、")}>
            {shown.map((l) => (
              <Badge key={l} size="xs">
                {l}
              </Badge>
            ))}
            {chips.length > shown.length && <span className="num text-caption leading-5 text-ink-4">等 {chips.length} 种</span>}
          </span>
        )}
        {notes.map((n) => (
          <span key={n} className="flex items-start gap-1 text-caption leading-snug break-words text-warning" data-testid="npc-look-partial">
            <CircleAlert className="mt-px size-3 shrink-0" />
            <span className="min-w-0">{n}</span>
          </span>
        ))}
      </span>
    </button>
  );
}

function Note({ tone, icon, children, testId }: { tone: "accent" | "warning" | "neutral"; icon: ReactNode; children: ReactNode; testId?: string }) {
  return (
    <div
      className={cx(
        "flex flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl px-3.5 py-2.5 text-footnote leading-relaxed text-ink [&>svg]:size-4 [&>svg]:shrink-0",
        tone === "accent" ? "bg-accent-soft [&>svg]:text-accent-ink" : tone === "warning" ? "bg-warning-soft [&>svg]:text-warning" : "bg-fill [&>svg]:text-ink-3",
      )}
      role="note"
      data-testid={testId}
    >
      {icon}
      {typeof children === "string" ? <span className="min-w-0 flex-1">{children}</span> : children}
    </div>
  );
}
