// 缺前置一键装：确认分类 → 会员直接下载安装；免费账号按顺序引导打开 N 网文件页（nxm:// 接管）。
import { useMemo, useState, type ReactNode } from "react";
import { Check, CircleAlert, CloudDownload, ExternalLink, PackagePlus, RotateCcw } from "lucide-react";
import type { InstallMissingDepsResponse, MissingDepItem } from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { Badge, Button, Field, Select } from "./ui";

const SOURCE_LABEL: Record<string, string> = { nexus: "N 网", github: "GitHub", other: "其他网站" };

export function sourceLabel(i: MissingDepItem) {
  return i.source ? SOURCE_LABEL[i.source] ?? "其他网站" : "";
}

/** 「给谁用」的人话 */
export function requiredByText(i: MissingDepItem) {
  const who = i.required_by.slice(0, 2).map((x) => `「${x}」`).join("、") + (i.required_by.length > 2 ? ` 等 ${i.required_by.length} 个` : "");
  if (i.reason === "transitive") return `${who}自己也要它（前置的前置）`;
  if (i.reason === "outdated") return `${who}要求至少 ${i.minimum_version ?? "新版"}，你装的是 ${i.installed_version ?? "旧版"}`;
  return `${who}需要它`;
}

export function usePrereqInstaller(nxmRegistered: boolean, premium: boolean) {
  const { overview, settings, bump, gameRunning } = useApp();
  const toast = useToast();
  const [items, setItems] = useState<MissingDepItem[] | null>(null);
  const [category, setCategory] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<InstallMissingDepsResponse | null>(null);
  const [opened, setOpened] = useState<Set<string>>(new Set());
  const [registered, setRegistered] = useState(nxmRegistered);
  const [undoing, setUndoing] = useState(false);
  const [undone, setUndone] = useState(false);

  const categories = useMemo(() => {
    const xs = (overview?.categories ?? []).map((c) => c.name);
    const def = xs.find((x) => /前置/.test(x)) ?? settings?.default_new_mod_category ?? xs[0] ?? "[1]前置";
    return { list: xs.includes(def) ? xs : [def, ...xs], def };
  }, [overview, settings]);

  const start = (xs: MissingDepItem[]) => {
    const ok = xs.filter((x) => x.found);
    if (!ok.length) return;
    // 前置的前置先装
    setItems([...ok].sort((a, b) => b.depth - a.depth));
    setCategory((c) => c || categories.def);
    setResult(null);
    setUndone(false);
    setOpened(new Set());
    setRegistered(nxmRegistered);
  };
  const close = () => {
    setItems(null);
    setResult(null);
  };

  const run = async () => {
    if (!items) return;
    if (premium && gameRunning) {
      toast.warning("游戏还开着", "先退出星露谷，再来安装");
      return;
    }
    setBusy(true);
    try {
      const r = await api.installMissingDeps({
        target_category: category,
        items: items.map((i) => ({ key: i.key, name: i.name, nexus_mod_id: i.nexus_mod_id, file_id: i.file_id, github_repo: i.source === "github" ? i.github_repo : null })),
      });
      setResult(r);
      if (r.installed_count) {
        toast.success(`已装好 ${r.installed_count} 个前置`, r.failed_count ? `${r.failed_count} 个没装上，看看弹窗里的原因` : "重新进游戏试试吧");
        bump();
      } else if (r.failed_count && !r.pages_to_open.length) toast.error("前置没装上", r.results.map((x) => `${x.name}：${x.message}`).join("；"));
    } catch (e) {
      toast.error("前置没装上", e);
    } finally {
      setBusy(false);
    }
  };

  // M8：这一批前置是一个可以整体撤销的操作（整批装失败退回逐项装时会有多个事务，一起撤）
  const jobIds = result?.job_ids?.length ? result.job_ids : result?.job_id ? [result.job_id] : [];
  const undoAll = async () => {
    if (!jobIds.length) return;
    setUndoing(true);
    try {
      const r = await api.rollbackJobs({ job_ids: jobIds });
      if (r.failed_job_id) toast.warning(r.rolled_back.length ? "只撤掉了一部分" : "没能撤销", r.message || "可以在「后悔药」里逐条撤销");
      else {
        toast.success("这批前置都撤掉了", "模组目录恢复到装前置之前的样子");
        setUndone(true);
      }
      bump();
    } catch (e) {
      toast.error("没能撤销", e);
    } finally {
      setUndoing(false);
    }
  };

  const pages = result?.pages_to_open ?? [];
  const next = pages.find((p) => !opened.has(p.key));
  const openPage = async (key: string, url: string | null) => {
    if (!url) return;
    await openExternalUrl(url);
    setOpened((s) => new Set(s).add(key));
  };
  const registerNxm = async () => {
    try {
      const r = await api.registerNxmProtocol();
      setRegistered(r.registered);
      toast.success("已开启：N 网下载按钮会直接下到这里", r.message);
    } catch (e) {
      toast.error("没能开启", e);
    }
  };

  let body: ReactNode = null;
  let footer: ReactNode = null;
  if (items && !result) {
    body = (
      <div className="space-y-3">
        <ul className="space-y-1.5" data-testid="prereq-install-list">
          {items.map((i, idx) => (
            <li key={i.key} className="flex min-w-0 items-center gap-2 rounded-ctl bg-fill px-3 py-2">
              <span className="num w-5 shrink-0 text-caption text-ink-4">{idx + 1}</span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-footnote font-medium text-ink" title={i.name}>{i.name}</span>
                <span className="block truncate text-caption text-ink-3" title={requiredByText(i)}>{requiredByText(i)}</span>
              </span>
              <Badge size="xs" plain>{sourceLabel(i)}</Badge>
              {i.latest_version && <span className="num shrink-0 text-caption text-ink-3">v{i.latest_version}</span>}
            </li>
          ))}
        </ul>
        <Field label="新装的前置放进哪个分类" hint="已经装过、只是版本太旧的前置会原地更新，不受这里影响">
          <Select value={category} onChange={(e) => setCategory(e.target.value)} className="w-full">
            {categories.list.map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </Select>
        </Field>
        {!premium && (
          <p className="rounded-ctl bg-warning-soft px-3 py-2 text-footnote text-ink-2">
            N 网免费账号不能直接下载。点「开始」后会按顺序帮你打开每个前置的官方文件页，在网页上点「Mod Manager Download」，下载好会自动装进上面选的分类。
          </p>
        )}
      </div>
    );
    footer = (
      <>
        <Button variant="ghost" onClick={close}>
          取消
        </Button>
        <Button variant="primary" loading={busy} disabled={!category} icon={<CloudDownload className="size-4" />} onClick={run} data-testid="prereq-install-confirm">
          {premium ? `下载并装好（${items.length} 个）` : `开始（按顺序打开 ${items.length} 个下载页）`}
        </Button>
      </>
    );
  } else if (result) {
    body = (
      <div className="space-y-3">
        {pages.length > 0 && !registered && (
          <div className="flex flex-wrap items-center gap-2 rounded-ctl bg-warning-soft px-3 py-2 text-footnote text-ink-2">
            <span className="min-w-0 flex-1">还没开启「N 网下载按钮直接下到这里」，网页上的下载不会自动装好。</span>
            <Button size="xs" variant="secondary" onClick={registerNxm}>
              开启
            </Button>
          </div>
        )}
        {jobIds.length > 0 && (
          <div className="flex flex-wrap items-center gap-2 rounded-ctl bg-fill px-3 py-2 text-footnote text-ink-2" data-testid="prereq-undo-row">
            <span className="min-w-0 flex-1">
              {undone ? "这批前置已经撤掉了。" : `这次装的 ${result.installed_count} 个前置算一次操作，装坏了可以一起撤掉。`}
            </span>
            {!undone && (
              <Button size="xs" variant="secondary" icon={<RotateCcw className="size-3" />} loading={undoing} disabled={gameRunning} title={gameRunning ? "先退出游戏" : undefined} onClick={undoAll} data-testid="prereq-undo">
                撤销这批前置
              </Button>
            )}
          </div>
        )}
        <ul className="space-y-1.5" data-testid="prereq-install-result">
          {result.results.map((r, idx) => {
            const done = r.status === "installed" || opened.has(r.key);
            return (
              <li key={r.key} className="flex min-w-0 items-center gap-2 rounded-ctl bg-fill px-3 py-2">
                <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full", done ? "bg-accent text-on-accent" : r.status === "failed" ? "bg-danger-soft text-danger" : "bg-fill-3 text-ink-3")}>
                  {done ? <Check className="size-3" /> : r.status === "failed" ? <CircleAlert className="size-3" /> : <span className="num text-caption">{idx + 1}</span>}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-footnote font-medium text-ink" title={r.name}>{r.name}</span>
                  <span className={cx("block text-caption break-words", r.status === "failed" ? "text-danger" : "text-ink-3")}>
                    {r.status === "open_page" && opened.has(r.key) ? "已打开下载页，在网页上点「Mod Manager Download」" : r.message}
                  </span>
                </span>
                {r.status === "open_page" && r.url && (
                  <Button size="xs" variant={next?.key === r.key ? "primary" : "secondary"} icon={<ExternalLink className="size-3" />} onClick={() => openPage(r.key, r.url)}>
                    {opened.has(r.key) ? "再打开" : "打开"}
                  </Button>
                )}
              </li>
            );
          })}
        </ul>
      </div>
    );
    footer = (
      <>
        <Button variant={next ? "ghost" : "primary"} onClick={close}>
          {next ? "稍后再说" : "完成"}
        </Button>
        {next && (
          <Button variant="primary" icon={<ExternalLink className="size-4" />} onClick={() => openPage(next.key, next.url)} data-testid="prereq-open-next" className="max-w-[320px]">
            <span className="min-w-0 truncate">
              打开第 {pages.indexOf(next) + 1} 个：{next.name}
            </span>
          </Button>
        )}
      </>
    );
  }

  const modal = (
    <Modal
      open={!!items}
      onClose={close}
      width="max-w-[600px]"
      icon={
        <ModalIcon tone="accent">
          <PackagePlus className="size-4" />
        </ModalIcon>
      }
      title={result ? (pages.length ? "按顺序打开下载页" : "前置安装结果") : "把缺的前置装上"}
      subtitle={result ? (pages.length ? `共 ${pages.length} 个，打开一个、在网页上点下载，再打开下一个` : undefined) : premium ? "N 网会员：自动下载并装好" : "N 网免费账号：按顺序在网页上点下载"}
      footer={footer}
    >
      {body}
    </Modal>
  );
  return { start, modal, busy };
}
