// 首页：现在能不能玩 + 需要处理（紧凑编号清单）+ 开始游戏 + 有新版本货架 + 农场概况 / 常用操作
import { useMemo, type ReactNode } from "react";
import { ArrowRight, ArrowUpRight, Check, FileArchive, FileText, FolderOpen, Play, Sparkles, Vault, Wand2 } from "lucide-react";
import { api, isTauriRuntime, openExternalUrl, pickArchiveFiles } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatBytes, formatNumber, formatRelative } from "../lib/format";
import { useToast } from "../components/overlays";
import { ModAvatar } from "../components/ModAvatar";
import { dayPhase, greeting, useAppearance } from "./theme";
import { NBtn, NSwitch, Skeleton } from "./kit";
import { enabledSuites, hasUpdate, prettyCategory, useAllSuites, useHomeModel, useLaunch, type Todo } from "./model";
import { Landscape } from "./Landscape";

const KIND_NUM: Record<Todo["kind"], string> = {
  fix: "text-n-danger",
  update: "text-n-info",
  install: "text-n-warn-ink",
  tip: "text-n-text-3",
};
const KIND_WORD: Record<Todo["kind"], string> = { fix: "需要修", update: "可更新", install: "待安装", tip: "可选" };

export default function HomePage() {
  const { navigate, openSuite } = useApp();
  const toast = useToast();
  const m = useHomeModel();
  const L = useLaunch();
  const ap = useAppearance();
  const list = useAllSuites();
  const o = m.o;
  const c = o?.counts;
  const running = L.gameRunning || L.launch.phase === "starting";
  const updatable = useMemo(() => (list.data?.items ?? []).filter(hasUpdate).sort((a, b) => Number(!!b.thumbnail_url) - Number(!!a.thumbnail_url)), [list.data]);
  const blockers = m.blockers ?? [];

  const headline =
    m.status === "loading"
      ? "正在看看你的农场…"
      : running
        ? L.launch.phase === "ready"
          ? "游戏进行中，玩得开心！"
          : "正在进入星露谷…"
        : m.status === "blocked"
          ? "暂时还开不了游戏"
          : m.status === "attention"
            ? `可以开玩，有 ${m.fixCount} 件事建议先处理`
            : "一切就绪，可以开玩啦";

  const openPath = (path: string) =>
    api
      .openPathInExplorer({ path })
      .then((r) => !isTauriRuntime() && r.message && toast.info("资源管理器", r.message))
      .catch((e) => toast.error("打不开文件夹", e));
  const importArchives = async () => {
    const paths = await pickArchiveFiles();
    if (!paths.length) {
      if (!isTauriRuntime()) toast.info("在桌面版中可以选择文件", "也可以直接把压缩包拖进窗口");
      return;
    }
    try {
      const items = await api.stageArchivePaths({ paths, default_category: null });
      toast.success(`已加入 ${items.length} 个压缩包，确认一下就能安装`);
      navigate("updates", { tab: "staging" });
    } catch (e) {
      toast.error("没能读取压缩包", e);
    }
  };

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-6 pb-8">
      {/* ── Hero ── */}
      <section className="relative overflow-hidden rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface shadow-[var(--n-shadow-2)]" aria-labelledby="home-h">
        <Landscape season={ap.resolvedSeason} phase={dayPhase()} dark={ap.resolvedMode === "dark"} className="absolute inset-y-0 right-0 h-full w-[60%] max-w-[820px]" />
        <div className="absolute inset-y-0 right-0 w-[60%] max-w-[820px] bg-gradient-to-r from-n-surface via-n-surface/30 to-transparent" />
        <div className="relative flex min-h-[184px] flex-col justify-center gap-3 px-8 py-6 2xl:min-h-[230px]">
          <p className="text-[14px] font-medium text-n-season-ink">{greeting()}，农场主</p>
          <h1 id="home-h" className="max-w-[600px] text-[28px] leading-[1.25] font-bold tracking-tight 2xl:text-[32px]">
            {headline}
          </h1>
          {o && c ? (
            <p className="max-w-[560px] text-[14px] text-n-text-2">
              这次会加载 <b className="num text-n-text">{formatNumber(enabledSuites(c))}</b> 个模组
              {m.active ? (
                <>
                  ，玩法方案「<b className="text-n-text">{m.active.name}</b>」
                </>
              ) : null}
              {blockers.length ? `。${blockers.join("、")}` : "。"}
            </p>
          ) : (
            <Skeleton className="h-5 w-80" />
          )}
          <div className="mt-1 flex flex-wrap items-center gap-3">
            {running ? (
              <div className="flex h-14 min-w-[280px] items-center gap-3 rounded-[var(--n-radius)] bg-n-accent-soft px-5" role="status">
                <span className="size-2.5 animate-pulse rounded-full bg-n-accent" />
                <div className="min-w-0 flex-1">
                  <p className="text-[14px] font-semibold text-n-accent">
                    {L.launch.phase === "ready" ? "游戏已就绪" : L.launch.phase === "starting" ? "正在启动游戏…" : `正在加载模组 ${L.pct}%`}
                  </p>
                  <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-n-accent-line" role="progressbar" aria-valuenow={L.launch.phase === "ready" ? 100 : L.pct} aria-valuemin={0} aria-valuemax={100} aria-label="加载进度">
                    <div className="h-full rounded-full bg-n-accent transition-[width] duration-500" style={{ width: `${L.launch.phase === "ready" ? 100 : L.pct}%` }} />
                  </div>
                </div>
                {L.launch.phase === "ready" && L.launch.errors > 0 && (
                  <NBtn size="sm" variant="danger" onClick={() => navigate("diagnostics", { tab: "log" })}>
                    {L.launch.errors} 处报错
                  </NBtn>
                )}
              </div>
            ) : (
              <NBtn variant="primary" size="xl" data-testid="home-play" icon={<Play className="size-5 fill-current" />} loading={L.launching} disabled={m.status === "blocked"} onClick={L.start} className="min-w-[200px]">
                开始游戏
              </NBtn>
            )}
            <label className="flex cursor-pointer items-center gap-2.5 rounded-full bg-n-bg/85 py-2 pr-4 pl-2 text-[13px] text-n-text-2 backdrop-blur">
              <NSwitch size="sm" checked={L.backupOn} onChange={L.setBackupPref} label="开玩前自动备份存档" />
              开玩前自动备份存档
            </label>
          </div>
        </div>
      </section>

      <div className="mt-5 grid items-start gap-5 xl:grid-cols-[minmax(0,1fr)_320px]">
        {/* ── 需要处理：紧凑编号清单 ── */}
        <section aria-labelledby="todo-h" className="overflow-hidden rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface shadow-[var(--n-shadow-1)]">
          <header className="flex items-baseline gap-2 px-5 pt-3.5 pb-2.5">
            <h2 id="todo-h" className="text-[16px] font-bold">
              需要处理
            </h2>
            <span className="text-[12.5px] text-n-text-3">{m.todos.length ? `${m.todos.length} 件 · 从上往下处理最省心` : ""}</span>
          </header>
          {m.status === "loading" ? (
            <div className="space-y-2 px-5 pb-4">
              {[0, 1, 2, 3].map((i) => (
                <Skeleton key={i} className="h-10" />
              ))}
            </div>
          ) : m.todos.length === 0 ? (
            <div className="flex items-center gap-4 border-t border-n-line px-5 py-6">
              <span className="grid size-11 place-items-center rounded-full bg-n-accent text-n-on-accent">
                <Check className="size-5" />
              </span>
              <div>
                <p className="text-[15px] font-semibold">今天没有要处理的事</p>
                <p className="text-[13px] text-n-text-2">所有模组都正常，安心种田吧。</p>
              </div>
            </div>
          ) : (
            <ul className="divide-y divide-n-line border-t border-n-line" data-testid="todo-list">
              {m.todos.map((t) => (
                <li key={t.id}>
                  <button
                    type="button"
                    onClick={() => (t.url ? openExternalUrl(t.url) : navigate(t.go[0], t.go[1]))}
                    className="group flex h-[48px] w-full items-center gap-4 px-5 text-left transition-colors hover:bg-n-bg/70"
                  >
                    <span className={cx("num w-10 shrink-0 text-right text-[22px] leading-none font-bold", KIND_NUM[t.kind])}>{t.count}</span>
                    <span className="min-w-0 flex-1 truncate">
                      <span className="text-[14px] font-semibold">{t.title.replace(/^\d+\s*/, "")}</span>
                      <span className="ml-2 text-[12.5px] text-n-text-3 max-[1250px]:hidden">{t.detail}</span>
                    </span>
                    <span className="hidden shrink-0 text-[11.5px] text-n-text-3 lg:inline">{KIND_WORD[t.kind]}</span>
                    <span
                      className={cx(
                        "flex shrink-0 items-center gap-1 rounded-full px-3 py-1 text-[12.5px] font-semibold transition-colors",
                        t.kind === "fix" ? "bg-n-accent text-n-on-accent group-hover:bg-n-accent-hover" : "bg-n-sunk text-n-text group-hover:bg-n-line",
                      )}
                    >
                      {t.action}
                      {t.url ? <ArrowUpRight className="size-3.5" /> : <ArrowRight className="size-3.5" />}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        {/* ── 右栏：农场概况 / 方案 / 常用操作 ── */}
        <aside className="space-y-4">
          <section className="rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface p-4 shadow-[var(--n-shadow-1)]" aria-labelledby="farm-h">
            <h2 id="farm-h" className="mb-3 text-[15px] font-bold">
              我的农场
            </h2>
            {c && o ? (
              <dl className="grid grid-cols-2 gap-2">
                <Stat label="模组总数" value={formatNumber(c.total_suites)} onClick={() => navigate("library", { bucket: "all" })} />
                <Stat label="已启用" value={formatNumber(enabledSuites(c))} tone="accent" onClick={() => navigate("library", { bucket: "enabled" })} />
                <Stat label="已停用" value={formatNumber(c.disabled_suites)} onClick={() => navigate("library", { bucket: "disabled" })} />
                <Stat label="占用空间" value={formatBytes(o.categories.reduce((n, x) => n + x.disk_bytes, 0))} onClick={() => openPath(o.mods_dir)} />
              </dl>
            ) : (
              <Skeleton className="h-28" />
            )}
            {o && (
              <p className="mt-3 text-[12.5px] leading-relaxed text-n-text-3">
                游戏 {o.game_version ?? "未找到"} · SMAPI {o.smapi_installed_version ?? "未安装"}
                {o.smapi_update_available && o.smapi_update_url && (
                  <button type="button" className="ml-1 font-medium text-n-warn-ink hover:underline" onClick={() => openExternalUrl(o.smapi_update_url!)}>
                    （可升级到 {o.smapi_latest_version}）
                  </button>
                )}
                <br />
                上次检查更新 {formatRelative(o.last_check_at)}
              </p>
            )}
            {m.active && c && (
              <button type="button" onClick={() => navigate("profiles")} className="mt-3 flex w-full items-center gap-3 rounded-[12px] bg-n-bg px-3 py-2.5 text-left hover:bg-n-sunk">
                <span className="h-8 w-1.5 shrink-0 rounded-full" style={{ background: m.active.color }} />
                <span className="min-w-0 flex-1">
                  <span className="block text-[11.5px] text-n-text-3">当前玩法方案</span>
                  <span className="block truncate text-[14px] font-semibold">{m.active.name}</span>
                </span>
                <span className="text-[12.5px] font-medium text-n-accent">换一套</span>
              </button>
            )}
          </section>
          <section className="rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface p-2 shadow-[var(--n-shadow-1)]" aria-label="常用操作">
            <Quick icon={<FileArchive className="size-4" />} label="安装下载好的压缩包" onClick={importArchives} />
            <Quick icon={<FileText className="size-4" />} label="看看上次游戏的报错" onClick={() => navigate("diagnostics", { tab: "log" })} />
            <Quick icon={<Sparkles className="size-4" />} label="自动识别汉化来源" onClick={() => navigate("workshop", { tab: "pairings" })} />
            <Quick icon={<Wand2 className="size-4" />} label="为新存档建一套方案" onClick={() => navigate("profiles", { tab: "wizard" })} />
            <Quick icon={<Vault className="size-4" />} label="大更新前存个里程碑" onClick={() => navigate("history", { tab: "vault" })} />
            {o && <Quick icon={<FolderOpen className="size-4" />} label="打开 Mods 文件夹" onClick={() => openPath(o.mods_dir)} />}
          </section>
        </aside>
      </div>

      {/* ── 有新版本：封面货架 ── */}
      {(updatable.length > 0 || !list.data) && (
        <section className="mt-6" aria-labelledby="shelf-h">
          <div className="mb-3 flex items-baseline gap-2">
            <h2 id="shelf-h" className="text-[16px] font-bold">
              有新版本
            </h2>
            <span className="text-[12.5px] text-n-text-3">{updatable.length ? `${updatable.length} 个` : ""}</span>
            <span className="flex-1" />
            <button type="button" onClick={() => navigate("updates", { tab: "queue" })} className="flex items-center gap-1 text-[13px] font-semibold text-n-accent hover:underline">
              全部更新 <ArrowRight className="size-3.5" />
            </button>
          </div>
          <div className="scroll-thin -mx-1 flex gap-3 overflow-x-auto px-1 pb-2" data-testid="update-shelf">
            {(list.data ? updatable.slice(0, 14) : Array.from({ length: 6 }, () => null)).map((s, i) =>
              s ? (
                <button
                  key={s.suite_key}
                  type="button"
                  onClick={() => navigate("updates", { tab: "queue", suiteKey: s.suite_key })}
                  onContextMenu={(e) => (e.preventDefault(), openSuite(s.suite_key))}
                  className="group w-[200px] shrink-0 overflow-hidden rounded-[var(--n-radius)] border border-n-line bg-n-surface text-left shadow-[var(--n-shadow-1)] transition-[transform,border-color] hover:-translate-y-0.5 hover:border-n-line-strong"
                  title={`更新 ${s.display_name}`}
                >
                  <span className="block aspect-[16/9] overflow-hidden bg-n-sunk">
                    <ModAvatar suite={s} cover className="transition-transform duration-500 group-hover:scale-[1.04]" />
                  </span>
                  <span className="block px-3 py-2.5">
                    <span className="block truncate text-[13.5px] font-semibold">{s.display_name}</span>
                    <span className="num mt-0.5 block truncate text-[12px] text-n-text-3">
                      {s.installed_version} → <b className="text-n-info">{s.latest_version ?? "汉化新版"}</b>
                    </span>
                  </span>
                </button>
              ) : (
                <Skeleton key={i} className="h-[170px] w-[200px] shrink-0 rounded-[var(--n-radius)]" />
              ),
            )}
          </div>
        </section>
      )}

      {/* ── 按分类 ── */}
      {o && (
        <section className="mt-5" aria-labelledby="cat-h">
          <h2 id="cat-h" className="mb-3 text-[16px] font-bold">
            按分类看看
          </h2>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-2.5">
            {o.categories.map((cat) => (
              <button
                key={cat.name}
                type="button"
                onClick={() => navigate("library", { category: cat.name })}
                className="rounded-[14px] border border-n-line bg-n-surface px-4 py-3 text-left transition-colors hover:border-n-line-strong"
              >
                <span className="flex items-center gap-2">
                  <span className="min-w-0 flex-1 truncate text-[14px] font-semibold">{prettyCategory(cat.name)}</span>
                  {cat.issues > 0 && <span className="num rounded-full bg-n-danger-soft px-2 text-[11.5px] leading-5 font-semibold text-n-danger-ink">{cat.issues} 个问题</span>}
                </span>
                <span className="mt-2 flex h-1.5 overflow-hidden rounded-full bg-n-sunk" aria-hidden>
                  <span className="bg-n-accent" style={{ width: `${cat.total ? ((cat.total - cat.disabled) / cat.total) * 100 : 0}%` }} />
                </span>
                <span className="num mt-1.5 block text-[12px] text-n-text-3">
                  {cat.total - cat.disabled}/{cat.total} 启用 · {formatBytes(cat.disk_bytes)}
                  {cat.updatable > 0 && <span className="text-n-info"> · {cat.updatable} 可更新</span>}
                </span>
              </button>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

function Stat({ label, value, tone, onClick }: { label: string; value: ReactNode; tone?: "accent"; onClick?: () => void }) {
  return (
    <button type="button" onClick={onClick} className="rounded-[12px] bg-n-bg px-3 py-2 text-left transition-colors hover:bg-n-sunk">
      <dt className="text-[12px] text-n-text-3">{label}</dt>
      <dd className={cx("num mt-0.5 text-[19px] font-bold", tone === "accent" ? "text-n-accent" : "text-n-text")}>{value}</dd>
    </button>
  );
}

function Quick({ icon, label, onClick }: { icon: ReactNode; label: string; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className="group flex h-10 w-full items-center gap-3 rounded-[10px] px-3 text-left text-[13.5px] font-medium text-n-text-2 hover:bg-n-sunk hover:text-n-text">
      <span className="text-n-text-3 group-hover:text-n-season-ink">{icon}</span>
      <span className="min-w-0 flex-1 truncate">{label}</span>
      <ArrowRight className="size-3.5 text-n-text-3 opacity-0 transition-opacity group-hover:opacity-100" />
    </button>
  );
}
