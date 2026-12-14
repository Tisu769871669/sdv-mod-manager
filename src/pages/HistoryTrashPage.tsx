import { useMemo, useState } from "react";
import { Archive, Clock, History, PackageCheck, Plus, RotateCcw, Trash2, Undo2, Vault } from "lucide-react";
import type { JobRecord } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatBeijing, formatBeijingDate, formatBytes, formatMs, formatNumber, formatRelative } from "../lib/format";
import { JOB_STATUS, JOB_TYPE } from "../lib/labels";
import { useConfirm, useToast } from "../components/overlays";
import { Badge, Button, EmptyState, ErrorState, LoadingBlock, Segmented, SubTabs, ViewHeader } from "../components/ui";
import { JobChangelogList, JobChangelogToggle, parseJobChangelogs } from "../components/ChangelogPanel";

type Tab = "jobs" | "vault" | "trash";

export default function HistoryTrashPage() {
  const { version, overview } = useApp();
  const [tab, setTab] = useState<Tab>("jobs");
  useIntent("history", (i) => {
    if (i.tab === "jobs" || i.tab === "vault" || i.tab === "trash") setTab(i.tab);
  });
  const jobs = useAsync(() => api.listJobs(), [version]);
  return (
    <>
      <ViewHeader title="时光机与回收站" icon={<History className="size-[18px]" />} description="所有写操作均为可回滚事务 · Vault 里程碑快照 · 软卸载回收站（./data/）">
        <SubTabs
          value={tab}
          onChange={setTab}
          items={[
            { value: "jobs", label: "操作事务与回滚", icon: <Undo2 className="size-3.5" />, count: jobs.data?.length },
            { value: "vault", label: "Vault 里程碑快照", icon: <Vault className="size-3.5" /> },
            { value: "trash", label: "软卸载回收站", icon: <Trash2 className="size-3.5" />, count: overview?.counts.trash_count },
          ]}
        />
      </ViewHeader>
      {tab === "jobs" && <JobsTab jobs={jobs.data} error={jobs.error} reload={jobs.reload} />}
      {tab === "vault" && <VaultTab />}
      {tab === "trash" && <TrashTab />}
    </>
  );
}

function JobsTab({ jobs, error, reload }: { jobs: JobRecord[] | undefined; error: unknown; reload: () => void }) {
  const { bump, gameRunning } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const [type, setType] = useState<"all" | JobRecord["job_type"]>("all");
  const grouped = useMemo(() => {
    const m = new Map<string, JobRecord[]>();
    for (const j of (jobs ?? []).filter((x) => type === "all" || x.job_type === type)) {
      const d = formatBeijingDate(j.created_at);
      m.set(d, [...(m.get(d) ?? []), j]);
    }
    return [...m.entries()];
  }, [jobs, type]);

  const rollback = async (j: JobRecord) => {
    const ok = await confirm({
      title: "回滚此操作？",
      tone: "danger",
      confirmText: "回滚",
      message: (
        <div className="space-y-1.5">
          <p>
            <b>{j.summary}</b>
          </p>
          <p>
            执行于 {formatBeijing(j.created_at)}，影响 {j.affected_count} 项。回滚会原样恢复该事务前的文件状态（自身也会记录为一条「回滚」事务）。
          </p>
        </div>
      ),
    });
    if (!ok) return;
    try {
      const r = await api.rollbackJob({ job_id: j.job_id });
      toast.success("回滚完成", r.message);
      bump();
    } catch (e) {
      toast.error("回滚失败", e);
    }
  };

  if (error && !jobs) return <ErrorState error={error} onRetry={reload} />;
  if (!jobs) return <LoadingBlock rows={8} />;
  const types = [...new Set(jobs.map((j) => j.job_type))];
  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-5">
      <div className="mb-3 flex items-center gap-2">
        <Segmented
          size="sm"
          value={type}
          onChange={setType}
          items={[{ value: "all" as const, label: "全部", count: jobs.length }, ...types.map((t) => ({ value: t, label: JOB_TYPE[t].label, count: jobs.filter((j) => j.job_type === t).length }))]}
        />
        <span className="flex-1" />
        <span className="text-[11.5px] text-ink-faint">时间均为北京时间（UTC+8）</span>
      </div>
      {grouped.length === 0 ? (
        <EmptyState icon={<Clock className="size-5" />} title="没有事务记录" />
      ) : (
        grouped.map(([date, list]) => (
          <section key={date} className="mb-4">
            <h3 className="num mb-1.5 px-1 text-[12px] font-semibold text-ink-mute">{date}</h3>
            <div className="card divide-y divide-line">
              {list.map((j) => (
                <JobRow key={j.job_id} j={j} locked={gameRunning} onRollback={() => rollback(j)} />
              ))}
            </div>
          </section>
        ))
      )}
    </div>
  );
}

function JobRow({ j, locked, onRollback }: { j: JobRecord; locked: boolean; onRollback: () => void }) {
  const t = JOB_TYPE[j.job_type];
  const st = JOB_STATUS[j.status];
  const logs = useMemo(() => parseJobChangelogs(j), [j]);
  const [open, setOpen] = useState(false);
  return (
    <div className={cx("px-4 py-2.5", j.status === "rolled_back" && "opacity-60")}>
      <div className="flex items-center gap-3">
        <span className="num w-[64px] shrink-0 text-[12px] text-ink-soft">{formatBeijing(j.created_at).slice(11)}</span>
        <Badge size="xs" tone={t.tone}>
          {t.label}
        </Badge>
        <div className="min-w-0 flex-1">
          <p className={cx("truncate text-[13px] text-ink", j.status === "rolled_back" && "line-through decoration-ink-faint")}>{j.summary}</p>
          <p className="num text-[10.5px] text-ink-faint">
            {j.job_id} · 影响 {formatNumber(j.affected_count)} 项 · 耗时 {formatMs(j.duration_ms)} · {formatRelative(j.created_at)}
          </p>
          {logs.length > 0 && <JobChangelogToggle count={logs.length} open={open} onToggle={() => setOpen((v) => !v)} />}
        </div>
        <Badge size="xs" tone={st.tone} dot>
          {st.label}
        </Badge>
        <Button size="xs" variant="secondary" icon={<RotateCcw className="size-3" />} disabled={!j.can_rollback || locked} onClick={onRollback}>
          回滚此操作
        </Button>
      </div>
      {open && logs.length > 0 && (
        <div className="mt-2 ml-[76px]">
          <JobChangelogList logs={logs} />
        </div>
      )}
    </div>
  );
}

function VaultTab() {
  const { version } = useApp();
  const toast = useToast();
  const snaps = useAsync(() => api.listVaultSnapshots(), [version]);
  const [label, setLabel] = useState("");
  const [busy, setBusy] = useState(false);
  const create = async () => {
    setBusy(true);
    try {
      const s = await api.createVaultSnapshot({ label: label.trim() });
      toast.success("已打里程碑快照", `${s.label} · ${s.file_count} 个文件 · ${formatBytes(s.size_bytes)}`);
      setLabel("");
      snaps.reload();
    } catch (e) {
      toast.error("创建快照失败", e);
    } finally {
      setBusy(false);
    }
  };
  const list = snaps.data ?? [];
  const manager = list.filter((s) => s.source === "manager_vault");
  const legacy = list.filter((s) => s.source === "sdvmodtool_legacy");
  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-5">
      <form
        className="card mb-4 flex items-center gap-2 px-4 py-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (label.trim()) void create();
        }}
      >
        <PackageCheck className="size-5 text-pine" />
        <div className="min-w-0 flex-1">
          <p className="text-[13px] font-semibold text-ink">创建命名里程碑快照</p>
          <p className="text-[11.5px] text-ink-mute">全量保存 i18n / config.json / manifest，大版本更新前强烈推荐</p>
        </div>
        <input className="field h-9 w-[280px]" placeholder="例如：SVE 1.15.12 更新前" value={label} onChange={(e) => setLabel(e.target.value)} />
        <Button type="submit" variant="primary" icon={<Plus className="size-4" />} loading={busy} disabled={!label.trim()}>
          打快照
        </Button>
      </form>
      {snaps.error && !snaps.data ? (
        <ErrorState error={snaps.error} onRetry={snaps.reload} />
      ) : !snaps.data ? (
        <LoadingBlock rows={4} />
      ) : (
        <>
          <SnapList title="管理器 Vault 快照" list={manager} />
          <SnapList title="历史 SDVModTool 快照（只读识别）" list={legacy} legacy />
        </>
      )}
    </div>
  );
}

function SnapList({ title, list, legacy }: { title: string; list: import("../lib/ipc-types").VaultSnapshotSummary[]; legacy?: boolean }) {
  return (
    <section className="mb-5">
      <h3 className="mb-1.5 px-1 text-[12.5px] font-semibold text-ink-mute">
        {title} <span className="num">{list.length}</span>
      </h3>
      {list.length === 0 ? (
        <p className="rounded-xl border border-dashed border-line-strong px-4 py-5 text-center text-[12px] text-ink-mute">暂无快照</p>
      ) : (
        <div className="grid grid-cols-1 gap-2.5 lg:grid-cols-2">
          {list.map((s) => (
            <div key={s.snapshot_id} className={cx("card flex items-center gap-3 px-4 py-3", legacy && "bg-canvas")}>
              <span className={cx("flex size-9 shrink-0 items-center justify-center rounded-xl border", legacy ? "border-line bg-linen text-ink-mute" : "border-pine-line bg-pine-soft text-pine")}>
                <Vault className="size-4" />
              </span>
              <div className="min-w-0 flex-1">
                <p className="flex items-center gap-1.5 truncate text-[13px] font-semibold text-ink">
                  {s.label}
                  {legacy && <Badge size="xs">只读</Badge>}
                </p>
                <p className="num truncate text-[11px] text-ink-mute">
                  {formatBeijing(s.created_at)} · {formatNumber(s.mod_count)} Mod · {formatNumber(s.file_count)} 文件 · {formatBytes(s.size_bytes)}
                </p>
                <p className="num truncate text-[10.5px] text-ink-faint" title={s.path}>
                  {s.path}
                </p>
              </div>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function TrashTab() {
  const { version, bump, gameRunning } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const trash = useAsync(() => api.listTrash(), [version]);
  const restore = async (id: string, name: string) => {
    try {
      const r = await api.restoreTrash({ trash_id: id });
      toast.success(`已还原「${name}」`, r.message);
      bump();
    } catch (e) {
      toast.error("还原失败", e);
    }
  };
  const purge = async (id: string, name: string, size: number) => {
    const ok = await confirm({
      title: `永久清除「${name}」？`,
      tone: "danger",
      confirmText: "永久清除",
      message: `将从 ./data/trash/ 中彻底删除，释放 ${formatBytes(size)}，此操作不可恢复。`,
      acknowledge: "我确认永久删除，无法再还原",
    });
    if (!ok) return;
    try {
      const r = await api.purgeTrash({ trash_id: id });
      toast.success("已永久清除", r.message ?? undefined);
      bump();
    } catch (e) {
      toast.error("清除失败", e);
    }
  };
  if (trash.error && !trash.data) return <ErrorState error={trash.error} onRetry={trash.reload} />;
  if (!trash.data) return <LoadingBlock rows={4} />;
  const total = trash.data.reduce((n, t) => n + t.size_bytes, 0);
  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-5">
      <p className="mb-3 text-[12px] text-ink-mute">
        共 <span className="num">{trash.data.length}</span> 条 · 占用 <span className="num">{formatBytes(total)}</span> · 软卸载的 Mod 保存在便携 ./data/trash/，可原样还原到原分类目录
      </p>
      {trash.data.length === 0 ? (
        <EmptyState icon={<Trash2 className="size-5" />} title="回收站是空的" />
      ) : (
        <div className="card divide-y divide-line">
          {trash.data.map((t) => (
            <div key={t.trash_id} className="flex items-start gap-3 px-4 py-3">
              <span className="flex size-9 shrink-0 items-center justify-center rounded-xl border border-clay-line bg-clay-soft text-clay">
                <Archive className="size-4" />
              </span>
              <div className="min-w-0 flex-1">
                <p className="truncate text-[13.5px] font-semibold text-ink">{t.display_name}</p>
                <p className="text-[11.5px] text-ink-mute">
                  原分类 <b className="text-amber-ink">{t.original_category}</b> · {formatBytes(t.size_bytes)} · 删除于 <span className="num">{formatBeijing(t.deleted_at)}</span>
                </p>
                {t.original_paths.map((p) => (
                  <p key={p} className="num truncate text-[10.5px] text-ink-faint" title={p}>
                    {p}
                  </p>
                ))}
              </div>
              <Button size="xs" variant="soft" icon={<RotateCcw className="size-3" />} disabled={gameRunning} onClick={() => restore(t.trash_id, t.display_name)}>
                原样还原
              </Button>
              <Button size="xs" variant="danger-ghost" icon={<Trash2 className="size-3" />} onClick={() => purge(t.trash_id, t.display_name, t.size_bytes)}>
                永久清除
              </Button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
