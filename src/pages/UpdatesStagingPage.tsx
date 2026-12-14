import { useMemo, useState } from "react";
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
  HardDriveDownload,
  Layers,
  Link2,
  MessageSquareText,
  PackageCheck,
  PackageOpen,
  RefreshCw,
  ShieldAlert,
  Trash2,
  TriangleAlert,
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
import {
  Badge,
  Button,
  Checkbox,
  EmptyState,
  ErrorState,
  IconButton,
  LoadingBlock,
  SourcePill,
  SubTabs,
  Toggle,
  VersionJump,
  ViewHeader,
} from "../components/ui";

type Tab = "queue" | "staging";

export default function UpdatesStagingPage() {
  const { overview } = useApp();
  const [tab, setTab] = useState<Tab>("queue");
  useIntent("updates", (i) => {
    if (i.tab === "queue" || i.tab === "staging") setTab(i.tab);
  });
  const c = overview?.counts;
  return (
    <>
      <ViewHeader
        title="双轨更新与暂存台"
        icon={<HardDriveDownload className="size-[18px]" />}
        description="本体 + 汉化双轨同步更新 · 拖拽 / nxm:// / GitHub 自动下载 → 暂存台 → 事务安装（可回滚）"
      >
        <SubTabs
          value={tab}
          onChange={setTab}
          items={[
            { value: "queue", label: "分级更新队列", icon: <CloudDownload className="size-3.5" />, count: c ? c.base_updatable + c.translation_only_update : undefined },
            { value: "staging", label: "安装暂存台", icon: <PackageOpen className="size-3.5" />, count: c?.staged_archives },
          ]}
        />
      </ViewHeader>
      {tab === "queue" ? <QueueTab onGoStaging={() => setTab("staging")} /> : <StagingTab />}
    </>
  );
}

// ─────────────────────────── 分级更新队列 ───────────────────────────

function QueueTab({ onGoStaging }: { onGoStaging: () => void }) {
  const { version, bump, overview, openSuite } = useApp();
  const toast = useToast();
  const queue = useAsync(() => api.getUpdateQueue(), [version]);
  const [ghBusy, setGhBusy] = useState(false);
  const [nxBusy, setNxBusy] = useState(false);
  const premium = overview?.nexus_account_mode === "premium";
  const items = queue.data?.items ?? [];
  const ghCount = items.filter((i) => i.auto_download_via === "github").length;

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
        message: r.errors.join("；") || `${r.staged_items.length} 个归档已进入暂存台`,
        action: r.staged_items.length ? { label: "前往暂存台", onClick: onGoStaging } : undefined,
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
        message: `${r.staged_items.length} 个归档已进入暂存台`,
        action: { label: "前往暂存台", onClick: onGoStaging },
      });
      bump();
    } catch (e) {
      if (errorCode(e) === "PREMIUM_REQUIRED") {
        toast.push({
          tone: "warning",
          title: "免费账户请使用 nxm:// 流程",
          message: "逐个点击下方「本体直达」/「汉化直达」，在 Nexus 页面点「Mod Manager Download」，本程序会自动接管 nxm:// 并下载到暂存台。",
          duration: 9000,
          action: { label: "去注册 nxm:// 协议", onClick: onGoStaging },
        });
      } else toast.error("Nexus 批量下载失败", e);
    } finally {
      setNxBusy(false);
    }
  };

  const defer = async (i: QueueItem, v: boolean) => {
    try {
      await api.setSuiteDefer({ suite_key: i.suite_key, deferred: v });
      bump();
    } catch (e) {
      toast.error("设置暂缓失败", e);
    }
  };

  if (queue.error && !queue.data) return <ErrorState error={queue.error} onRetry={queue.reload} />;
  if (!queue.data) return <LoadingBlock rows={8} />;
  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-5">
      <div className="card mb-4 flex flex-wrap items-center gap-3 px-4 py-3">
        <div className="min-w-0 flex-1">
          <p className="text-[13.5px] font-semibold text-ink">
            共 <span className="num text-mist">{queue.data.total}</span> 项待更新 · 按 前置 → 扩展 → 常规 → 美化 顺序安装最安全
          </p>
          <p className="mt-0.5 text-[11.5px] text-ink-mute">本体与配对汉化成对下载，暂存台会自动按 本体 → 独立汉化 → 覆盖汉化 排序安装</p>
        </div>
        <Button variant="secondary" icon={<Github className="size-4" />} loading={ghBusy} disabled={ghCount === 0} onClick={github}>
          GitHub 全自动下载 <span className="num text-ink-mute">{ghCount}</span>
        </Button>
        <div className="flex flex-col items-end">
          <Button variant={premium ? "amber" : "secondary"} icon={<ArrowDownToLine className="size-4" />} loading={nxBusy} disabled={nexusTargets.length === 0} onClick={nexus}>
            Nexus Premium 批量下载 <span className="num opacity-75">{nexusTargets.length}</span>
          </Button>
          {!premium && <span className="mt-0.5 text-[10.5px] text-ink-mute">免费账户：将引导走 nxm:// 手动流程</span>}
        </div>
      </div>

      {queue.data.groups.length === 0 ? (
        <EmptyState icon={<CircleCheck className="size-5" />} title="全部已是最新" description="点击顶部「检查更新」重新查询 SMAPI / Nexus / GitHub" />
      ) : (
        TIER_ORDER.map((tier) => {
          const g = queue.data!.groups.find((x) => x.priority_tier === tier);
          if (!g) return null;
          const meta = PRIORITY[tier];
          return (
            <section key={tier} className="mb-5">
              <div className="mb-2 flex items-baseline gap-2 px-1">
                <h3 className="text-[14px] font-semibold text-ink">{meta.groupTitle}</h3>
                <span className="num text-[12px] text-ink-mute">{g.items.length}</span>
                <span className="text-[11.5px] text-ink-faint">{meta.groupHint}</span>
              </div>
              <div className="card divide-y divide-line">
                {g.items.map((i) => (
                  <QueueRow key={i.suite_key} item={i} onOpen={() => openSuite(i.suite_key)} onDefer={(v) => defer(i, v)} />
                ))}
              </div>
            </section>
          );
        })
      )}
    </div>
  );
}

function QueueRow({ item: i, onOpen, onDefer }: { item: QueueItem; onOpen: () => void; onDefer: (v: boolean) => void }) {
  const dual = DUAL_TRACK[i.dual_track_status];
  const via = i.auto_download_via;
  return (
    <div className={cx("flex items-start gap-3 px-4 py-3", i.deferred_until_translation && "bg-amber-soft/25")}>
      <button type="button" onClick={onOpen}>
        <ModAvatar suite={{ suite_key: i.suite_key, display_name: i.display_name, category: i.category }} size="md" />
      </button>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-1.5">
          <button type="button" onClick={onOpen} className="truncate text-[13.5px] font-semibold text-ink hover:text-pine hover:underline">
            {i.display_name}
          </button>
          <Badge size="xs" tone={dual.tone} title={dual.hint}>
            {dual.label}
          </Badge>
          {i.direct_cn_risk && (
            <Badge size="xs" tone="clay" icon={<ShieldAlert className="size-3" />} title="直改 content.json 汉化，更新本体会覆盖中文">
              直改汉化风险
            </Badge>
          )}
          {via === "github" && <Badge size="xs" tone="stone" icon={<Github className="size-3" />}>可自动</Badge>}
          {via === "nexus_premium" && <Badge size="xs" tone="amber">Premium 直链</Badge>}
          {via === "nxm_manual" && <Badge size="xs" tone="stone">nxm:// 手动</Badge>}
        </div>
        <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px]">
          <span className="flex items-center gap-1 text-ink-mute">
            本体 <VersionJump from={i.installed_version} to={i.latest_version} />
          </span>
          <span className="text-ink-faint">{i.category}</span>
          {(i.base_direct_file_url || i.base_url) && (
            <button
              type="button"
              onClick={() => openExternalUrl(i.base_direct_file_url ?? i.base_url!)}
              className="inline-flex items-center gap-1 rounded-md border border-pine-line bg-pine-soft px-1.5 py-px text-[11px] font-medium text-pine hover:bg-[#d9e9df]"
            >
              <ExternalLink className="size-3" />
              {i.base_direct_file_url ? "本体直达文件" : "本体页面"}
            </button>
          )}
        </div>
        {i.translation_links.length > 0 && (
          <div className="mt-1.5 space-y-1">
            {i.translation_links.map((t) => {
              const lag = !!t.latest_version && t.latest_version !== t.installed_version;
              return (
                <div key={t.pairing_id}>
                  <div className="flex flex-wrap items-center gap-2 text-[12px]">
                    <span className="text-ink-faint">└ 汉化</span>
                    <SourcePill source={t.source_type} />
                    <span className="truncate text-ink-soft">{t.name}</span>
                    <VersionJump from={t.installed_version} to={t.latest_version} tone="amber" />
                    {!lag && <span className="text-[11px] text-amber-ink">（汉化尚未跟进）</span>}
                    <button
                      type="button"
                      onClick={() => openExternalUrl(t.direct_file_url ?? t.url)}
                      className="inline-flex items-center gap-1 rounded-md border border-mist-line bg-mist-soft px-1.5 py-px text-[11px] font-medium text-mist"
                    >
                      <ExternalLink className="size-3" />
                      {t.direct_file_url ? "汉化直达文件" : "汉化页面"}
                    </button>
                  </div>
                  {t.changelog_note?.trim() && (
                    <p
                      className="mt-0.5 ml-[42px] flex w-fit max-w-[calc(100%-42px)] items-center gap-1 rounded-md bg-pine-soft/70 px-1.5 py-0.5 text-[11.5px] text-pine"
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
        {i.latest_version && i.latest_version !== i.installed_version && <QueueChangelogPanel key={`${i.suite_key}@${i.latest_version}`} item={i} />}
      </div>
      <label className="flex shrink-0 items-center gap-1.5 pt-1 text-[11.5px] text-ink-mute" title="本体更新但汉化未跟进时暂缓">
        暂缓
        <Toggle size="sm" tone="amber" checked={i.deferred_until_translation} onChange={onDefer} />
      </label>
    </div>
  );
}

// ─────────────────────────── 安装暂存台 ───────────────────────────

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
        toast.success(r.length ? `从下载目录导入 ${r.length} 个新压缩包` : "下载目录中没有新的 Mod 压缩包", staging.data?.watch_dir);
        bump();
      } catch (e) {
        toast.error("扫描下载目录失败", e);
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
        toast.success("nxm:// 下载已进入暂存台", it.filename);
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
          title: `事务安装 ${sel.size} 个暂存项？`,
          message: (
            <div className="space-y-1.5">
              <p>安装前将自动打包 Vault 备份到 ./data/backups/，任何失败将整体回滚。</p>
              <p>
                顺序：本体 → 独立汉化 → 覆盖汉化 → 新 Mod · {settings?.preserve_config_json !== false ? "保留 config.json" : "覆盖 config.json"} · i18n 策略：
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
        toast.error(dry ? "预演失败" : "事务安装失败", e);
      }
    });

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-5">
        {/* 入口区 */}
        <div className="grid gap-3 xl:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)]">
          <div className="rounded-2xl border-2 border-dashed border-pine-line bg-pine-soft/40 px-5 py-4">
            <div className="flex items-center gap-3">
              <div className="flex size-11 items-center justify-center rounded-xl bg-pine text-white">
                <FileArchive className="size-5" />
              </div>
              <div className="min-w-0 flex-1">
                <p className="text-[14px] font-semibold text-ink">把 .zip / .7z / .rar 拖进窗口任意位置即可导入</p>
                <p className="text-[11.5px] text-ink-mute">自动识别角色、匹配已安装 Mod、拆平嵌套目录、检测直改汉化风险</p>
              </div>
            </div>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              <Button size="sm" variant="primary" icon={<FileArchive className="size-3.5" />} loading={busy === "pick"} onClick={pick}>
                选择压缩包 (.zip/.7z/.rar)
              </Button>
              <Button size="sm" variant="secondary" icon={<FolderSearch className="size-3.5" />} loading={busy === "scan"} onClick={scanDl}>
                扫描下载目录
              </Button>
              <span className="num truncate text-[11px] text-ink-mute" title={staging.data?.watch_dir}>
                {staging.data?.watch_dir}
                {staging.data?.watch_enabled ? " · 自动监听中" : ""}
              </span>
            </div>
          </div>
          <div className="card px-4 py-3">
            <div className="flex items-center gap-2">
              <Link2 className="size-4 text-mist" />
              <p className="text-[13px] font-semibold text-ink">nxm:// 协议接管</p>
              <Badge size="xs" tone={overview?.nxm_registered ? "pine" : "stone"} dot>
                {overview?.nxm_registered ? "已注册（HKCU 便携）" : "未注册"}
              </Badge>
              <span className="flex-1" />
              <Toggle checked={!!overview?.nxm_registered} loading={busy === "nxm"} onChange={toggleNxm} label="注册 / 卸载 nxm:// 协议" />
            </div>
            <p className="mt-1 text-[11.5px] text-ink-mute">注册后在 Nexus 点「Mod Manager Download」会自动唤起本程序下载到暂存台。也可手动粘贴：</p>
            <form
              className="mt-2 flex gap-1.5"
              onSubmit={(e) => {
                e.preventDefault();
                if (nxmUrl.trim()) ingest();
              }}
            >
              <input
                className="field num h-8 text-[11.5px]"
                placeholder="nxm://stardewvalley/mods/3753/files/132010?key=…&expires=…&user_id=…"
                value={nxmUrl}
                onChange={(e) => setNxmUrl(e.target.value)}
              />
              <Button size="sm" variant="mist" type="submit" disabled={!nxmUrl.trim()} loading={busy === "ingest"}>
                导入
              </Button>
            </form>
          </div>
        </div>

        {/* 暂存列表 */}
        <section className="card mt-4">
          <div className="flex items-center gap-2 border-b border-line px-4 py-2.5">
            <h3 className="text-[13px] font-semibold text-ink">
              暂存归档 <span className="num text-ink-mute">{pendingItems.length}</span>
            </h3>
            <span className="text-[11.5px] text-ink-faint">安装顺序：① 本体 → ② 独立汉化 → ③ 覆盖汉化 → ⑤ 新 Mod</span>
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
            <EmptyState icon={<PackageOpen className="size-5" />} title="暂存台是空的" description="拖入压缩包、扫描下载目录，或通过 nxm:// / GitHub 自动下载" />
          ) : (
            <div className="divide-y divide-line">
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
                      <span className="num flex size-7 items-center justify-center rounded-lg bg-linen text-[12px] font-semibold text-ink-soft" title="安装顺序">
                        {it.order_index}
                      </span>
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Badge size="xs" tone={role.tone}>
                          {role.step} {role.label}
                        </Badge>
                        <span className="num truncate text-[12.5px] font-semibold text-ink" title={it.source_path}>
                          {it.filename}
                        </span>
                        <span className="num text-[11px] text-ink-faint">{formatBytes(it.size_bytes)}</span>
                        <Badge size="xs" tone={st.tone} dot>
                          {st.label}
                        </Badge>
                        {it.nested_flattened && <Badge size="xs" tone="mist" icon={<Layers className="size-3" />}>已拆平嵌套</Badge>}
                        {it.direct_cn_warning && (
                          <Badge size="xs" tone="clay" icon={<TriangleAlert className="size-3" />}>
                            直改汉化将被覆盖
                          </Badge>
                        )}
                        {it.detected_version && <span className="num text-[11px] text-pine">v{it.detected_version}</span>}
                      </div>
                      <div className="mt-2 grid grid-cols-1 gap-2 md:grid-cols-3">
                        <select className="field h-8 text-[12px]" disabled={installed} value={it.role} onChange={(e) => update(it, { role: e.target.value as StagingRole })}>
                          {ROLES.map((r) => (
                            <option key={r} value={r}>
                              角色：{STAGE_ROLE[r].step} {STAGE_ROLE[r].label}
                            </option>
                          ))}
                        </select>
                        <select
                          className="field h-8 text-[12px]"
                          disabled={installed || it.role === "new_mod"}
                          value={it.matched_suite_key ?? ""}
                          onChange={(e) => update(it, { matched_suite_key: e.target.value || null })}
                        >
                          <option value="">{it.role === "new_mod" ? "（新 Mod，无需匹配）" : "匹配已安装 Mod…"}</option>
                          {(suites.data?.items ?? []).map((s) => (
                            <option key={s.suite_key} value={s.suite_key}>
                              {s.display_name}
                            </option>
                          ))}
                        </select>
                        <select
                          className={cx("field h-8 text-[12px]", it.role === "new_mod" && !it.target_category && "border-amber bg-amber-soft/40")}
                          disabled={installed}
                          value={it.target_category ?? ""}
                          onChange={(e) => update(it, { target_category: e.target.value || null })}
                        >
                          <option value="">{it.role === "new_mod" ? "⚠ 选择目标中文分类…" : "目标分类（随匹配 Mod）"}</option>
                          {categories.map((c) => (
                            <option key={c} value={c}>
                              {c}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="mt-1.5 flex flex-wrap gap-x-3 gap-y-0.5 text-[11px] text-ink-mute">
                        {it.manifests_found.length > 0 && <span className="num">manifest：{it.manifests_found.join("、")}</span>}
                        {it.zh_files_found.length > 0 && <span className="num text-mist">zh：{it.zh_files_found.length} 个</span>}
                        {it.target_dirs.length > 0 && <span className="num truncate">→ {it.target_dirs.slice(0, 2).join("、")}{it.target_dirs.length > 2 ? " …" : ""}</span>}
                      </div>
                      {it.conflict_note && (
                        <p className={cx("mt-1 text-[11.5px]", it.direct_cn_warning || it.status === "needs_review" ? "text-amber-ink" : "text-ink-soft")}>ℹ {it.conflict_note}</p>
                      )}
                    </div>
                    <IconButton label="移出暂存台" onClick={() => remove(it)}>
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
      <div className="flex shrink-0 flex-wrap items-center gap-3 border-t border-line bg-surface px-5 py-2.5">
        <span className="text-[12.5px] text-ink-soft">
          已选 <b className="num text-ink">{sel.size}</b> 项
        </span>
        <label className="flex items-center gap-1.5 text-[12px] text-ink-mute">
          i18n 合并策略
          <select className="field h-8 w-[170px] text-[12px]" value={strat} onChange={(e) => setStrategy(e.target.value as I18nStrategy)} title={I18N_STRATEGY[strat].hint}>
            {(Object.keys(I18N_STRATEGY) as I18nStrategy[]).map((k) => (
              <option key={k} value={k}>
                {I18N_STRATEGY[k].label} · {k}
              </option>
            ))}
          </select>
        </label>
        {hasDirect && <Checkbox tone="clay" checked={allowDirect} onChange={setAllowDirect} label={<span className="text-[12px] text-clay-ink">允许覆盖直改汉化</span>} />}
        <span className="flex-1" />
        <Button variant="secondary" icon={<FlaskConical className="size-4" />} disabled={sel.size === 0} loading={busy === "dry"} onClick={() => apply(true)}>
          预演 Dry-Run
        </Button>
        <Button variant="primary" icon={<PackageCheck className="size-4" />} disabled={sel.size === 0} loading={busy === "apply"} onClick={() => apply(false)}>
          事务安装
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
      icon={<ModalIcon tone={report.dry_run ? "mist" : ok ? "pine" : "amber"}>{report.dry_run ? <FlaskConical className="size-4" /> : <PackageCheck className="size-4" />}</ModalIcon>}
      title={report.dry_run ? "预演报告（未写入任何文件）" : "事务安装报告"}
      subtitle={`事务 ${report.job_id}${report.backup_path ? ` · 备份 ${report.backup_path}` : ""}`}
      footer={
        <>
          {!report.dry_run && (
            <Button variant="ghost" onClick={onHistory}>
              查看事务 / 回滚
            </Button>
          )}
          <Button variant="primary" onClick={onClose}>
            完成
          </Button>
        </>
      }
    >
      <div className="mb-3 grid grid-cols-3 gap-2">
        <div className="rounded-xl border border-pine-line bg-pine-soft px-3 py-2">
          <p className="text-[11px] text-pine">{report.dry_run ? "可安装" : "已安装"}</p>
          <p className="num text-[22px] font-semibold text-pine">{formatNumber(report.installed_count)}</p>
        </div>
        <div className="rounded-xl border border-amber-line bg-amber-soft px-3 py-2">
          <p className="text-[11px] text-amber-ink">被拦截</p>
          <p className="num text-[22px] font-semibold text-amber-ink">{report.blocked_count}</p>
        </div>
        <div className="rounded-xl border border-clay-line bg-clay-soft px-3 py-2">
          <p className="text-[11px] text-clay-ink">错误</p>
          <p className="num text-[22px] font-semibold text-clay">{report.error_count}</p>
        </div>
      </div>
      <ul className="space-y-1.5">
        {report.results.map((r) => (
          <li key={r.stage_id} className="rounded-lg border border-line bg-canvas px-3 py-2">
            <div className="flex items-center gap-2">
              {r.status === "installed" || r.status === "dry_run" ? (
                <CircleCheck className="size-4 shrink-0 text-pine" />
              ) : r.status === "blocked" ? (
                <ShieldAlert className="size-4 shrink-0 text-amber" />
              ) : (
                <CircleAlert className="size-4 shrink-0 text-clay" />
              )}
              <Badge size="xs" tone={STAGE_ROLE[r.role].tone}>
                {STAGE_ROLE[r.role].label}
              </Badge>
              <span className="num min-w-0 truncate text-[12.5px] font-medium text-ink">{r.filename}</span>
              <span className="ml-auto flex shrink-0 gap-2 text-[10.5px] text-ink-mute">
                {r.preserved_configs > 0 && <span>保留 config {r.preserved_configs}</span>}
                {r.merged_i18n_keys > 0 && <span>合并 i18n {r.merged_i18n_keys}</span>}
              </span>
            </div>
            <p className="mt-1 pl-6 text-[11.5px] text-ink-soft">{r.message}</p>
            {r.target_dirs.length > 0 && <p className="num mt-0.5 truncate pl-6 text-[10.5px] text-ink-faint">→ {r.target_dirs.join("、")}</p>}
          </li>
        ))}
      </ul>
    </Modal>
  );
}
