import { useEffect, useMemo, useState } from "react";
import {
  ArrowDownToLine,
  CircleAlert,
  CircleCheck,
  CloudDownload,
  ExternalLink,
  FileArchive,
  FlaskConical,
  FolderSearch,
  GitFork as Github,
  Layers,
  Link2,
  MessageSquareText,
  PackageCheck,
  PackageOpen,
  RefreshCw,
  ShieldAlert,
  Trash2,
  TriangleAlert,
  Wrench,
} from "lucide-react";
import type { I18nStrategy, InstallJobReport, NexusDownloadTarget, QueueItem, StagingItem, StagingRole } from "../lib/ipc-types";
import { api, isTauriRuntime, openExternalUrl, pickArchiveFiles } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatBytes, formatNumber } from "../lib/format";
import { errorCode } from "../lib/errors";
import { DUAL_TRACK, I18N_STRATEGY, PRIORITY, STAGE_ROLE, STAGE_STATUS, TIER_ORDER } from "../lib/labels";
import { Modal, ModalIcon, useConfirm, useToast } from "../components/overlays";
import { ModAvatar } from "../components/ModAvatar";
import { QueueChangelogPanel } from "../components/ChangelogPanel";
import { Badge, Button, Checkbox, EmptyState, ErrorState, IconButton, Input, LoadingBlock, Segmented, Select, SourcePill, Switch, VersionJump, ViewHeader } from "../components/ui";

type Tab = "queue" | "staging";

export default function UpdatesStagingPage() {
  const { overview } = useApp();
  const [tab, setTab] = useState<Tab>("queue");
  const [focusKey, setFocusKey] = useState<string | null>(null);
  useIntent("updates", (i) => {
    if (i.tab === "queue" || i.tab === "staging") setTab(i.tab);
    setFocusKey(i.suiteKey ?? null);
  });
  const c = overview?.counts;
  return (
    <>
      <ViewHeader
        title="更新与安装"
        description="模组和它的汉化会成对更新；下载好的压缩包在「待安装」里确认一下就能装，装坏了也能撤销"
      >
        <Segmented
          value={tab}
          onChange={setTab}
          items={[
            { value: "queue", label: "有新版本", icon: <CloudDownload className="size-3.5" />, count: c ? c.base_updatable + c.translation_only_update : undefined },
            { value: "staging", label: "待安装", icon: <PackageOpen className="size-3.5" />, count: c?.staged_archives },
          ]}
        />
      </ViewHeader>
      {tab === "queue" ? <QueueTab focusKey={focusKey} onGoStaging={() => setTab("staging")} /> : <StagingTab />}
    </>
  );
}

// ─────────────────────────── 分级更新队列 ───────────────────────────

function QueueTab({ onGoStaging, focusKey }: { onGoStaging: () => void; focusKey: string | null }) {
  const { version, bump, overview, openSuite } = useApp();
  const toast = useToast();
  const queue = useAsync(() => api.getUpdateQueue(), [version]);
  const [ghBusy, setGhBusy] = useState(false);
  const [nxBusy, setNxBusy] = useState(false);
  const premium = overview?.nexus_account_mode === "premium";
  const items = queue.data?.items ?? [];
  const ghCount = items.filter((i) => i.auto_download_via === "github").length;
  const unofficialCount = items.filter((i) => i.update_kind === "unofficial").length;

  const nexusTargets: NexusDownloadTarget[] = useMemo(() => {
    const out: NexusDownloadTarget[] = [];
    for (const i of items) {
      if (i.deferred_until_translation) continue;
      if (i.nexus_mod_id && i.base_file_id && i.auto_download_via !== "github") out.push({ nexus_mod_id: i.nexus_mod_id, file_id: i.base_file_id, role: "base", suite_key: i.suite_key });
      for (const t of i.translation_links)
        if (t.source_type === "nexus" && t.file_id && t.latest_version !== t.installed_version)
          out.push({ nexus_mod_id: t.source_id, file_id: t.file_id, role: "translation", suite_key: i.suite_key });
    }
    return out;
  }, [items]);

  const github = async () => {
    setGhBusy(true);
    try {
      const r = await api.downloadAutoGithub({ suite_keys: null, auto_stage: true });
      toast.push({
        tone: r.failed ? "warning" : "success",
        title: `GitHub 自动下载完成：${r.succeeded} 成功${r.failed ? ` / ${r.failed} 失败` : ""}`,
        message: r.errors.join("；") || `${r.staged_items.length} 个归档已进入待安装`,
        action: r.staged_items.length ? { label: "前往待安装", onClick: onGoStaging } : undefined,
      });
      bump();
    } catch (e) {
      toast.error("GitHub 下载失败", e);
    } finally {
      setGhBusy(false);
    }
  };

  const nexus = async () => {
    setNxBusy(true);
    try {
      const r = await api.downloadNexusPremium({ items: nexusTargets });
      toast.push({
        tone: "success",
        title: `Nexus Premium 批量下载：${r.succeeded} 成功`,
        message: `${r.staged_items.length} 个归档已进入待安装`,
        action: { label: "前往待安装", onClick: onGoStaging },
      });
      bump();
    } catch (e) {
      if (errorCode(e) === "PREMIUM_REQUIRED") {
        toast.push({
          tone: "warning",
          title: "免费账户请使用 nxm:// 流程",
          message: "逐个点击下方「本体直达」/「汉化直达」，在 Nexus 页面点「Mod Manager Download」，本程序会自动接管 nxm:// 并下载到待安装。",
          duration: 9000,
          action: { label: "去注册 nxm:// 协议", onClick: onGoStaging },
        });
      } else toast.error("Nexus 批量下载失败", e);
    } finally {
      setNxBusy(false);
    }
  };

  const updateAll = async () => {
    if (ghCount > 0) await github();
    if (nexusTargets.length > 0 && premium) await nexus();
    else if (nexusTargets.length > 0)
      toast.push({
        tone: "accent",
        title: `还有 ${nexusTargets.length} 个在 N 网上，需要你点一下下载`,
        message: "N 网免费账号不能自动批量下载。点每一行的「去 N 网下载」，在网页上点「Mod Manager Download」就行。",
        duration: 10000,
      });
  };
  useEffect(() => {
    if (!focusKey || !queue.data) return;
    const t = window.setTimeout(() => document.querySelector(`[data-queue-key="${CSS.escape(focusKey)}"]`)?.scrollIntoView({ block: "center", behavior: "smooth" }), 80);
    return () => window.clearTimeout(t);
  }, [focusKey, queue.data]);

  const defer = async (i: QueueItem, v: boolean) => {
    try {
      await api.setSuiteDefer({ suite_key: i.suite_key, deferred: v });
      bump();
    } catch (e) {
      toast.error("没能设置", e);
    }
  };

  if (queue.error && !queue.data) return <ErrorState error={queue.error} onRetry={queue.reload} />;
  if (!queue.data) return <LoadingBlock rows={8} />;
  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8">
      <div className="card mb-5 flex flex-wrap items-center gap-4 px-5 py-4">
        <div className="min-w-0 flex-1">
          <p className="text-title3 font-semibold text-ink">
            <span className="num">{queue.data.total - unofficialCount}</span> 个模组有新版本
          </p>
          <p className="mt-0.5 text-footnote text-ink-3">
            会按「前置 → 大型扩展 → 功能 → 美化」的顺序装，最不容易出错；模组和它的汉化会成对下载。
            {unofficialCount > 0 && <span className="text-ink-2">另有 <span className="num">{unofficialCount}</span> 个作者没更新、只有非官方修复版，已在下面标出，需要手动下载。</span>}
          </p>
        </div>
        <Button size="lg" variant="primary" icon={<ArrowDownToLine className="size-4" />} loading={ghBusy || nxBusy} disabled={ghCount === 0 && nexusTargets.length === 0} onClick={updateAll} data-testid="update-all">
          一键下载全部更新
        </Button>
        <details className="w-full text-footnote text-ink-3">
          <summary className="cursor-pointer select-none">分开下载 / 免费账号怎么办</summary>
          <div className="mt-2 flex flex-wrap items-center gap-2">
            <Button size="sm" variant="secondary" icon={<Github className="size-4" />} loading={ghBusy} disabled={ghCount === 0} onClick={github}>
              只下载 GitHub 上的 <span className="num opacity-70">{ghCount}</span>
            </Button>
            <Button size="sm" variant={premium ? "primary" : "secondary"} icon={<ArrowDownToLine className="size-4" />} loading={nxBusy} disabled={nexusTargets.length === 0} onClick={nexus}>
              N 网会员批量下载 <span className="num opacity-70">{nexusTargets.length}</span>
            </Button>
            {!premium && <span>N 网免费账号不能批量下载：点每一行的「去 N 网下载」，在网页上点「Mod Manager Download」，下载好会自动出现在「待安装」里。</span>}
          </div>
        </details>
      </div>

      {queue.data.groups.length === 0 ? (
        <EmptyState icon={<CircleCheck className="size-5" />} title="所有模组都是最新的" description="可以点右上角「检查更新」再查一次" />
      ) : (
        TIER_ORDER.map((tier) => {
          const g = queue.data!.groups.find((x) => x.priority_tier === tier);
          if (!g) return null;
          const meta = PRIORITY[tier];
          return (
            <section key={tier} className="mb-5">
              <div className="mb-2 flex items-baseline gap-2 px-1">
                <h3 className="text-title3 font-semibold text-ink">{meta.groupTitle}</h3>
                <span className="num text-caption text-ink-3">{g.items.length}</span>
                <span className="text-caption text-ink-4">{meta.groupHint}</span>
              </div>
              <div className="card divide-y divide-sep">
                {g.items.map((i) => (
                  <QueueRow key={i.suite_key} item={i} focused={focusKey === i.suite_key} onOpen={() => openSuite(i.suite_key)} onDefer={(v) => defer(i, v)} />
                ))}
              </div>
            </section>
          );
        })
      )}
    </div>
  );
}

function QueueRow({ item: i, onOpen, onDefer, focused }: { item: QueueItem; onOpen: () => void; onDefer: (v: boolean) => void; focused?: boolean }) {
  const dual = DUAL_TRACK[i.dual_track_status];
  const via = i.auto_download_via;
  return (
    <div data-queue-key={i.suite_key} className={cx("flex items-start gap-3.5 px-5 py-3.5 transition-colors", focused && "bg-accent-soft ring-2 ring-accent ring-inset")}>
      <button type="button" onClick={onOpen}>
        <ModAvatar suite={{ suite_key: i.suite_key, display_name: i.display_name, category: i.category }} size="md" />
      </button>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-1.5">
          <button type="button" onClick={onOpen} className="max-w-full min-w-0 truncate text-body font-medium text-ink hover:underline" title={i.display_name}>
            {i.display_name}
          </button>
          {dual.tone !== "neutral" || i.dual_track_status === "translation_only_update" ? (
            <Badge size="xs" tone={dual.tone} title={dual.hint}>
              {dual.label}
            </Badge>
          ) : null}
          {i.direct_cn_risk && (
            <Badge size="xs" tone="danger" icon={<ShieldAlert className="size-3" />} title="汉化直接改在原文件里，更新本体会把中文覆盖掉">
              汉化会被覆盖
            </Badge>
          )}
          {i.update_kind === "unofficial" && (
            <Badge size="xs" tone="warning" icon={<Wrench className="size-3" />} title="作者没有更新，这是别人做的非官方修复版（来自 SMAPI 官方兼容列表），需要手动下载">
              非官方修复版
            </Badge>
          )}
          {via === "github" && <Badge size="xs" plain icon={<Github className="size-3" />}>可自动下载</Badge>}
          {via === "nexus_premium" && <Badge size="xs" plain>会员可直下</Badge>}
          {via === "nxm_manual" && <Badge size="xs" plain>需在 N 网点下载</Badge>}
        </div>
        <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-caption">
          <span className="flex items-center gap-1 text-ink-3">
            版本 <VersionJump from={i.installed_version} to={i.latest_version} />
          </span>
          <span className="text-ink-4">{i.category}</span>
          {i.update_kind === "unofficial" && i.unofficial_url ? (
            <button
              type="button"
              onClick={() => openExternalUrl(i.unofficial_url!)}
              className="inline-flex items-center gap-1 text-caption font-medium text-accent-ink hover:underline"
              title={i.unofficial_url}
            >
              <ExternalLink className="size-3" />
              打开修复版下载页
            </button>
          ) : (
            (i.base_direct_file_url || i.base_url) && (
              <button
                type="button"
                onClick={() => openExternalUrl(i.base_direct_file_url ?? i.base_url!)}
                className="inline-flex items-center gap-1 text-caption font-medium text-accent-ink hover:underline"
              >
                <ExternalLink className="size-3" />
                去 N 网下载
              </button>
            )
          )}
        </div>
        {i.translation_links.length > 0 && (
          <div className="mt-1.5 space-y-1">
            {i.translation_links.map((t) => {
              const lag = !!t.latest_version && t.latest_version !== t.installed_version;
              return (
                <div key={t.pairing_id}>
                  <div className="flex flex-wrap items-center gap-2 text-caption">
                    <span className="text-ink-4">└ 配套汉化</span>
                    <SourcePill source={t.source_type} />
                    <span className="truncate text-ink-2" title={t.name}>{t.name}</span>
                    <VersionJump from={t.installed_version} to={t.latest_version} tone="warning" />
                    {!lag && <span className="text-caption text-warning">（汉化还没出新版）</span>}
                    <button
                      type="button"
                      onClick={() => openExternalUrl(t.direct_file_url ?? t.url)}
                      className="inline-flex items-center gap-1 text-caption font-medium text-accent-ink hover:underline"
                    >
                      <ExternalLink className="size-3" />
                      下载汉化
                    </button>
                  </div>
                  {t.changelog_note?.trim() && (
                    <p
                      className="mt-0.5 ml-[42px] flex w-fit max-w-[calc(100%-42px)] items-center gap-1 rounded-xs bg-fill px-1.5 py-0.5 text-caption text-ink-2"
                      title={t.changelog_note}
                      data-testid="translation-changelog-note"
                    >
                      <MessageSquareText className="size-3 shrink-0" />
                      <span className="line-clamp-1">{t.changelog_note}</span>
                    </p>
                  )}
                </div>
              );
            })}
          </div>
        )}
        {i.update_kind === "unofficial" && (
          <p className="mt-1 text-caption text-ink-3">作者本人没出新版；这个修复版由社区制作，装之前建议先备份存档。</p>
        )}
        {i.update_kind !== "unofficial" && i.latest_version && i.latest_version !== i.installed_version && <QueueChangelogPanel key={`${i.suite_key}@${i.latest_version}`} item={i} />}
      </div>
      <label className="flex shrink-0 items-center gap-1.5 pt-1 text-footnote text-ink-3" title="开着的话先不更新，等汉化出了新版再一起更新">
        等汉化再更新
        <Switch size="sm" checked={i.deferred_until_translation} onChange={onDefer} />
      </label>
    </div>
  );
}

// ─────────────────────────── 安装待安装 ───────────────────────────

const ROLES: StagingRole[] = ["base_update", "standalone_translation", "overlay_translation", "mixed_bundle", "new_mod", "unknown"];

function StagingTab() {
  const { version, bump, overview, settings, navigate } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const staging = useAsync(() => api.listStaging(), [version]);
  const suites = useAsync(() => api.listSuites({ sort: "name" }), []);
  const [selected, setSelected] = useState<Set<string> | null>(null);
  const [strategy, setStrategy] = useState<I18nStrategy | null>(null);
  const [allowDirect, setAllowDirect] = useState(false);
  const [nxmUrl, setNxmUrl] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [report, setReport] = useState<InstallJobReport | null>(null);

  const items = staging.data?.items ?? [];
  const pendingItems = items.filter((i) => i.status !== "installed");
  const sel = selected ?? new Set(pendingItems.filter((i) => i.status === "ready").map((i) => i.stage_id));
  const strat = strategy ?? settings?.default_i18n_strategy ?? "merge_missing";
  const categories = (overview?.categories ?? []).map((c) => c.name);
  const hasDirect = pendingItems.some((i) => sel.has(i.stage_id) && i.direct_cn_warning);

  const run = async (key: string, fn: () => Promise<void>) => {
    setBusy(key);
    try {
      await fn();
    } finally {
      setBusy(null);
    }
  };

  const pick = () =>
    run("pick", async () => {
      const paths = await pickArchiveFiles();
      if (paths.length === 0) {
        if (!isTauriRuntime()) toast.info("浏览器预览模式", "原生文件选择器仅在桌面版可用，可直接把压缩包拖入窗口。");
        return;
      }
      try {
        const r = await api.stageArchivePaths({ paths, default_category: settings?.default_new_mod_category ?? null });
        toast.success(`已导入 ${r.length} 个压缩包`);
        bump();
      } catch (e) {
        toast.error("导入失败", e);
      }
    });

  const scanDl = () =>
    run("scan", async () => {
      try {
        const r = await api.scanDownloadsFolder({ folder: null, days: 7 });
        toast.success(r.length ? `从下载目录导入 ${r.length} 个新压缩包` : "下载目录中没有新的模组压缩包", staging.data?.watch_dir);
        bump();
      } catch (e) {
        toast.error("没能读取下载文件夹", e);
      }
    });

  const toggleNxm = (on: boolean) =>
    run("nxm", async () => {
      try {
        const r = on ? await api.registerNxmProtocol() : await api.unregisterNxmProtocol();
        toast.success(r.registered ? "已接管 nxm:// 协议" : "已移除 nxm:// 协议", r.message);
        bump();
      } catch (e) {
        toast.error("nxm:// 协议操作失败", e);
      }
    });

  const ingest = () =>
    run("ingest", async () => {
      try {
        const it = await api.ingestNxmUrl({ nxm_url: nxmUrl.trim() });
        toast.success("nxm:// 下载已进入待安装", it.filename);
        setNxmUrl("");
        bump();
      } catch (e) {
        toast.error("nxm:// 链接导入失败", e);
      }
    });

  const update = async (it: StagingItem, patch: { role?: StagingRole; matched_suite_key?: string | null; target_category?: string | null }) => {
    try {
      await api.updateStagingItem({ stage_id: it.stage_id, ...patch });
      staging.reload();
    } catch (e) {
      toast.error("更新暂存项失败", e);
    }
  };

  const remove = async (it: StagingItem) => {
    try {
      await api.removeStagingItem({ stage_id: it.stage_id });
      bump();
    } catch (e) {
      toast.error("移除失败", e);
    }
  };

  const apply = (dry: boolean) =>
    run(dry ? "dry" : "apply", async () => {
      if (!dry) {
        const ok = await confirm({
          title: `安装选中的 ${sel.size} 个压缩包？`,
          message: (
            <div className="space-y-1.5">
              <p>装之前会自动备份；中途出任何问题都会整体退回原样，装完也能在「后悔药」里撤销。</p>
              <p>
                {settings?.preserve_config_json !== false ? "会保留你改过的模组设置" : "会用新版的默认设置"} · 汉化：
                <b>{I18N_STRATEGY[strat].label}</b>
              </p>
            </div>
          ),
          confirmText: "开始安装",
        });
        if (!ok) return;
      }
      try {
        const r = await api.applyStaging({ stage_ids: [...sel], dry_run: dry, allow_direct_cn_overwrite: allowDirect, i18n_strategy: strat });
        setReport(r);
        if (!dry) {
          setSelected(null);
          bump();
        }
      } catch (e) {
        toast.error(dry ? "模拟没成功" : "安装没成功", e);
      }
    });

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8">
        {/* 入口区 */}
        <div className="grid grid-cols-1 gap-3 xl:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)]">
          <div className="rounded-card border border-dashed border-sep-strong px-5 py-4">
            <div className="flex items-center gap-3">
              <div className="flex size-10 items-center justify-center rounded-ctl bg-fill-2 text-ink-2">
                <FileArchive className="size-5" />
              </div>
              <div className="min-w-0 flex-1">
                <p className="text-callout font-semibold text-ink">把下载好的 .zip / .7z / .rar 拖进窗口任意位置</p>
                <p className="text-caption text-ink-3">会自动认出是哪个模组的更新、还是汉化，套了好几层文件夹也会自动理顺</p>
              </div>
            </div>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              <Button size="sm" variant="primary" icon={<FileArchive className="size-3.5" />} loading={busy === "pick"} onClick={pick}>
                选择压缩包
              </Button>
              <Button size="sm" variant="secondary" icon={<FolderSearch className="size-3.5" />} loading={busy === "scan"} onClick={scanDl}>
                从下载文件夹找
              </Button>
              <span className="num max-w-full min-w-0 truncate text-caption text-ink-3" title={staging.data?.watch_dir}>
                {staging.data?.watch_dir}
                {staging.data?.watch_enabled ? " · 正在自动留意新下载" : ""}
              </span>
            </div>
          </div>
          <div className="card px-4 py-3">
            <div className="flex items-center gap-2">
              <Link2 className="size-4 text-ink-3" />
              <p className="text-footnote font-semibold text-ink">N 网「Mod Manager Download」按钮</p>
              <Badge size="xs" plain>
                {overview?.nxm_registered ? "已注册（HKCU 便携）" : "未注册"}
              </Badge>
              <span className="flex-1" />
              <Switch checked={!!overview?.nxm_registered} loading={busy === "nxm"} onChange={toggleNxm} label="注册 / 卸载 nxm:// 协议" />
            </div>
            <p className="mt-1 text-caption text-ink-3">打开后，在 N 网点「Mod Manager Download」会直接下载到这里。也可以手动粘贴链接：</p>
            <form
              className="mt-2 flex gap-1.5"
              onSubmit={(e) => {
                e.preventDefault();
                if (nxmUrl.trim()) ingest();
              }}
            >
              <Input
                mono fieldSize="sm"
                placeholder="nxm://stardewvalley/mods/3753/files/132010?key=…&expires=…&user_id=…"
                value={nxmUrl}
                onChange={(e) => setNxmUrl(e.target.value)}
              />
              <Button size="sm" variant="tinted" type="submit" disabled={!nxmUrl.trim()} loading={busy === "ingest"}>
                导入
              </Button>
            </form>
          </div>
        </div>

        {/* 暂存列表 */}
        <section className="card mt-4">
          <div className="flex items-center gap-2 border-b border-sep px-4 py-2.5">
            <h3 className="text-footnote font-semibold text-ink">
              下载好待安装 <span className="num text-ink-3">{pendingItems.length}</span>
            </h3>
            <span className="text-caption text-ink-4">会按 模组 → 汉化 → 新模组 的顺序装</span>
            <span className="flex-1" />
            <IconButton label="刷新" onClick={staging.reload}>
              <RefreshCw className={cx("size-4", staging.loading && "animate-spin")} />
            </IconButton>
          </div>
          {staging.error && !staging.data ? (
            <ErrorState error={staging.error} onRetry={staging.reload} />
          ) : !staging.data ? (
            <LoadingBlock rows={4} />
          ) : items.length === 0 ? (
            <EmptyState icon={<PackageOpen className="size-5" />} title="没有待安装的压缩包" description="拖入压缩包、扫描下载目录，或通过 nxm:// / GitHub 自动下载" />
          ) : (
            <div className="divide-y divide-sep">
              {items.map((it) => {
                const role = STAGE_ROLE[it.role];
                const st = STAGE_STATUS[it.status];
                const installed = it.status === "installed";
                return (
                  <div key={it.stage_id} className={cx("flex items-start gap-3 px-4 py-3", installed && "opacity-55")}>
                    <div className="pt-1">
                      <Checkbox
                        checked={sel.has(it.stage_id)}
                        disabled={installed}
                        onChange={(v) => {
                          const n = new Set(sel);
                          if (v) n.add(it.stage_id);
                          else n.delete(it.stage_id);
                          setSelected(n);
                        }}
                      />
                    </div>
                    <div className="flex w-9 shrink-0 flex-col items-center pt-0.5">
                      <span className="num flex size-7 items-center justify-center rounded-sm bg-fill text-caption font-semibold text-ink-2" title="安装顺序">
                        {it.order_index}
                      </span>
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Badge size="xs" tone={role.tone}>
                          {role.step} {role.label}
                        </Badge>
                        <span className="num truncate text-footnote font-semibold text-ink" title={it.source_path}>
                          {it.filename}
                        </span>
                        <span className="num text-caption text-ink-4">{formatBytes(it.size_bytes)}</span>
                        <Badge size="xs" tone={st.tone} dot>
                          {st.label}
                        </Badge>
                        {it.nested_flattened && <Badge size="xs" tone="accent" icon={<Layers className="size-3" />}>多层文件夹已理顺</Badge>}
                        {it.direct_cn_warning && (
                          <Badge size="xs" tone="danger" icon={<TriangleAlert className="size-3" />}>
                            会覆盖掉现有汉化
                          </Badge>
                        )}
                        {it.detected_version && <span className="num text-caption text-accent-ink">v{it.detected_version}</span>}
                      </div>
                      <div className="mt-2 grid grid-cols-1 gap-2 md:grid-cols-3">
                        <Select fieldSize="sm" disabled={installed} value={it.role} onChange={(e) => update(it, { role: e.target.value as StagingRole })}>
                          {ROLES.map((r) => (
                            <option key={r} value={r}>
                              这是：{STAGE_ROLE[r].label}
                            </option>
                          ))}
                        </Select>
                        <Select
                          fieldSize="sm"
                          disabled={installed || it.role === "new_mod"}
                          value={it.matched_suite_key ?? ""}
                          onChange={(e) => update(it, { matched_suite_key: e.target.value || null })}
                        >
                          <option value="">{it.role === "new_mod" ? "（新模组，不用选）" : "是哪个已装模组的？"}</option>
                          {(suites.data?.items ?? []).map((s) => (
                            <option key={s.suite_key} value={s.suite_key}>
                              {s.display_name}
                            </option>
                          ))}
                        </Select>
                        <Select
                          fieldSize="sm" modified={it.role === "new_mod" && !it.target_category}
                          disabled={installed}
                          value={it.target_category ?? ""}
                          onChange={(e) => update(it, { target_category: e.target.value || null })}
                        >
                          <option value="">{it.role === "new_mod" ? "⚠ 装到哪个分类？" : "分类（跟原模组一样）"}</option>
                          {categories.map((c) => (
                            <option key={c} value={c}>
                              {c}
                            </option>
                          ))}
                        </Select>
                      </div>
                      <div className="mt-1.5 flex flex-wrap gap-x-3 gap-y-0.5 text-caption text-ink-3">
                        {it.manifests_found.length > 0 && (
                          <span className="num max-w-full min-w-0 truncate" title={it.manifests_found.join("\n")}>
                            manifest：{it.manifests_found.join("、")}
                          </span>
                        )}
                        {it.zh_files_found.length > 0 && <span className="num text-accent-ink">zh：{it.zh_files_found.length} 个</span>}
                        {it.target_dirs.length > 0 && (
                          <span className="num max-w-full min-w-0 truncate" title={it.target_dirs.join("\n")}>
                            → {it.target_dirs.slice(0, 2).join("、")}
                            {it.target_dirs.length > 2 ? " …" : ""}
                          </span>
                        )}
                      </div>
                      {it.conflict_note && (
                        <p className={cx("mt-1 text-caption break-words", it.direct_cn_warning || it.status === "needs_review" ? "text-warning" : "text-ink-2")}>ℹ {it.conflict_note}</p>
                      )}
                    </div>
                    <IconButton label="从待安装里移除" onClick={() => remove(it)}>
                      <Trash2 className="size-4" />
                    </IconButton>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>

      {/* 安装操作栏 */}
      <div className="flex shrink-0 flex-wrap items-center gap-3 border-t border-sep bg-surface px-5 py-2.5">
        <span className="text-footnote text-ink-2">
          已选 <b className="num text-ink">{sel.size}</b> 项
        </span>
        <label className="flex min-w-0 max-w-full items-center gap-1.5 whitespace-nowrap text-caption text-ink-3">
          汉化怎么处理
          <Select fieldSize="sm" className="w-auto min-w-[170px] max-w-full" value={strat} onChange={(e) => setStrategy(e.target.value as I18nStrategy)} title={I18N_STRATEGY[strat].hint}>
            {(Object.keys(I18N_STRATEGY) as I18nStrategy[]).map((k) => (
              <option key={k} value={k}>
                {I18N_STRATEGY[k].label}
              </option>
            ))}
          </Select>
        </label>
        {hasDirect && <Checkbox checked={allowDirect} onChange={setAllowDirect} label={<span className="text-caption text-danger">允许覆盖（会丢掉直接改在原文件里的汉化）</span>} />}
        <span className="flex-1" />
        <Button variant="secondary" icon={<FlaskConical className="size-4" />} disabled={sel.size === 0} loading={busy === "dry"} onClick={() => apply(true)}>
          先模拟一遍
        </Button>
        <Button variant="primary" icon={<PackageCheck className="size-4" />} disabled={sel.size === 0} loading={busy === "apply"} onClick={() => apply(false)}>
          安装选中的
        </Button>
      </div>

      <InstallReportModal report={report} onClose={() => setReport(null)} onHistory={() => navigate("history", { tab: "jobs" })} />
    </div>
  );
}

function InstallReportModal({ report, onClose, onHistory }: { report: InstallJobReport | null; onClose: () => void; onHistory: () => void }) {
  if (!report) return null;
  const ok = report.blocked_count + report.error_count === 0;
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-2xl"
      tone={ok ? "default" : "warning"}
      icon={<ModalIcon tone={report.dry_run ? "accent" : ok ? "accent" : "warning"}>{report.dry_run ? <FlaskConical className="size-4" /> : <PackageCheck className="size-4" />}</ModalIcon>}
      title={report.dry_run ? "模拟结果（还没真的装）" : "安装完成"}
      subtitle={`操作 ${report.job_id}${report.backup_path ? ` · 备份 ${report.backup_path}` : ""}`}
      footer={
        <>
          {!report.dry_run && (
            <Button variant="ghost" onClick={onHistory}>
              装坏了？去撤销
            </Button>
          )}
          <Button variant="primary" onClick={onClose}>
            完成
          </Button>
        </>
      }
    >
      <div className="mb-3 grid grid-cols-3 gap-2">
        <div className="rounded-card bg-fill px-3.5 py-2.5">
          <p className="text-caption text-ink-3">{report.dry_run ? "可以装" : "已装好"}</p>
          <p className="num text-title2 font-semibold text-ink">{formatNumber(report.installed_count)}</p>
        </div>
        <div className="rounded-card bg-fill px-3.5 py-2.5">
          <p className="text-caption text-ink-3">被拦下</p>
          <p className={cx("num text-title2 font-semibold", report.blocked_count ? "text-warning" : "text-ink")}>{report.blocked_count}</p>
        </div>
        <div className="rounded-card bg-fill px-3.5 py-2.5">
          <p className="text-caption text-ink-3">错误</p>
          <p className={cx("num text-title2 font-semibold", report.error_count ? "text-danger" : "text-ink")}>{report.error_count}</p>
        </div>
      </div>
      <ul className="space-y-1.5">
        {report.results.map((r) => (
          <li key={r.stage_id} className="rounded-sm px-3 py-2 bg-fill">
            <div className="flex items-center gap-2">
              {r.status === "installed" || r.status === "dry_run" ? (
                <CircleCheck className="size-4 shrink-0 text-success" />
              ) : r.status === "blocked" ? (
                <ShieldAlert className="size-4 shrink-0 text-warning" />
              ) : (
                <CircleAlert className="size-4 shrink-0 text-danger" />
              )}
              <Badge size="xs" tone={STAGE_ROLE[r.role].tone}>
                {STAGE_ROLE[r.role].label}
              </Badge>
              <span className="num min-w-0 truncate text-footnote font-medium text-ink" title={r.filename}>{r.filename}</span>
              <span className="ml-auto flex shrink-0 gap-2 text-caption text-ink-3">
                {r.preserved_configs > 0 && <span>保留了 {r.preserved_configs} 个设置文件</span>}
                {r.merged_i18n_keys > 0 && <span>保住了 {r.merged_i18n_keys} 条中文</span>}
              </span>
            </div>
            <p className="mt-1 pl-6 text-caption text-ink-2">{r.message}</p>
            {r.target_dirs.length > 0 && (
              <p className="num mt-0.5 truncate pl-6 text-caption text-ink-4" title={r.target_dirs.join("\n")}>
                → {r.target_dirs.join("、")}
              </p>
            )}
          </li>
        ))}
      </ul>
    </Modal>
  );
}
