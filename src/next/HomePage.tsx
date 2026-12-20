// 首页：现在能不能玩 + 开始游戏（封面模糊拼贴 + 季节色调渐变网格）、需要处理（紧凑编号清单）、
// 我的农场 / 常用操作、有新版本货架、按分类浏览。
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ArrowUpRight, Check, ChevronDown, ChevronRight, FileArchive, FileText, FolderOpen, Play, Sparkles, Vault, Wand2, Wheat } from "lucide-react";
import type { ModSuite } from "../lib/ipc-types";
import { api, isTauriRuntime, openExternalUrl, pickArchiveFiles } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatBytes, formatNumber, formatRelative } from "../lib/format";
import { Popover, useToast } from "../components/overlays";
import { BISECT_SAVE_LAUNCH_HINT, MismatchBanner } from "../components/SaveSafety";
import { BootReadyLine, LaunchElapsed } from "../components/BootPerf";
import { useAsync } from "../lib/hooks";
import { ModAvatar } from "../components/ModAvatar";
import { Button, Menu, MenuItem, Num, Skeleton, Switch } from "../components/ui";
import { greeting, useAmbientMotion } from "./theme";
import { enabledSuites, hasUpdate, isLoadingPhase, launchLabel, prettyCategory, useAllSuites, useHomeModel, useLaunch, type Todo } from "./model";

/** 分区进入视口时轻微上浮渐入（只用在首页和发现页） */
export function Reveal({ children, className, delay = 0 }: { children: ReactNode; className?: string; delay?: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => e.isIntersecting && (setShown(true), io.disconnect()), { rootMargin: "0px 0px -40px 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return (
    <div ref={ref} className={cx(className, shown ? "animate-rise" : "opacity-0")} style={{ animationDelay: `${delay}ms` }}>
      {children}
    </div>
  );
}

/**
 * 首页大图背景：季节色调渐变网格打底；封面足够多（≥6 张）时，右侧叠一层用自己模组封面做的大尺寸模糊拼贴，
 * 再用季节色统一色相（避免几十种颜色糊在一起发灰发脏），四周清晰渐隐；封面不够时只用渐变网格。
 * 渐变缓慢流动，失焦 / 游戏中 / 减少动态时暂停。
 */
function HeroBackdrop({ covers, running }: { covers: ModSuite[]; running: boolean }) {
  const motion = useAmbientMotion(running);
  const collage = covers.length >= 6;
  return (
    <div className="grain absolute inset-0 -z-10 overflow-hidden [mask-image:linear-gradient(to_bottom,black_60%,transparent)]" aria-hidden>
      <div className={cx("hero-mesh absolute inset-[-30%]", !motion && "[animation-play-state:paused]")} />
      {collage && (
        <div className="hero-collage-mask absolute inset-y-0 right-0 w-[72%]">
          <div className="hero-collage absolute inset-[-8%] grid grid-cols-4 grid-rows-2">
            {covers.slice(0, 8).map((s) => (
              <div key={s.suite_key} className="overflow-hidden">
                <ModAvatar suite={s} cover />
              </div>
            ))}
          </div>
          <div className="hero-tint absolute inset-0" />
        </div>
      )}
      <div className="absolute inset-0 bg-[linear-gradient(90deg,var(--c-canvas)_18%,color-mix(in_srgb,var(--c-canvas)_55%,transparent)_45%,transparent_75%)]" />
    </div>
  );
}

const KIND_NUM: Record<Todo["kind"], string> = { fix: "text-danger", update: "text-ink", install: "text-ink", tip: "text-ink-3" };

export default function HomePage() {
  const { navigate, version } = useApp();
  const toast = useToast();
  const m = useHomeModel();
  const L = useLaunch();
  const list = useAllSuites();
  const saves = useAsync(() => api.listSaves(), [version]);
  const [savesOpen, setSavesOpen] = useState(false);
  const recentSaves = useMemo(() => [...(saves.data ?? [])].sort((a, b) => b.last_played_at.localeCompare(a.last_played_at)).slice(0, 5), [saves.data]);
  const o = m.o;
  const c = o?.counts;
  const running = L.playing;
  const all = list.data?.items;
  const covers = useMemo(() => (all ?? []).filter((s) => s.thumbnail_url && s.enabled_state !== "disabled").slice(0, 12), [all]);
  const updatable = useMemo(() => (all ?? []).filter(hasUpdate).sort((a, b) => Number(!!b.thumbnail_url) - Number(!!a.thumbnail_url)), [all]);
  const blockers = m.blockers ?? [];

  const headline =
    m.status === "loading"
      ? "正在看看你的农场…"
      : running
        ? L.launch.phase === "ready"
          ? "游戏进行中，玩得开心。"
          : "正在进入星露谷…"
        : m.status === "blocked"
          ? "暂时还开不了游戏。"
          : m.status === "attention"
            ? `可以开玩了，有 ${m.fixCount} 件事建议先处理。`
            : "一切就绪，可以开玩了。";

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
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
      {/* ── Hero（顶栏压在上面，内容从顶栏下滚过） ── */}
      <section className="relative isolate z-10 pt-[var(--bar-h)]" aria-labelledby="home-h">
        <HeroBackdrop covers={covers} running={running} />
        <div className="mx-auto flex min-h-[250px] w-full max-w-[1440px] flex-col justify-center gap-3 px-10 pt-8 pb-10 2xl:min-h-[300px]">
          <p className="text-footnote font-medium text-ink-3">{greeting()}，农场主</p>
          <h1 id="home-h" className="max-w-[640px] text-display font-semibold text-ink">
            {headline}
          </h1>
          {o && c ? (
            <p className="max-w-[560px] text-body text-ink-2">
              这次会加载 <span className="num font-medium text-ink">{formatNumber(enabledSuites(c))}</span> 个模组
              {m.active ? <>，玩法方案「{m.active.name}」</> : null}
              {blockers.length ? `。${blockers.join("、")}` : "。"}
            </p>
          ) : (
            <Skeleton className="h-5 w-80" />
          )}
          <div className="mt-3 flex flex-wrap items-center gap-5">
            {running ? (
              <div className="flex h-12 min-w-[300px] items-center gap-4 rounded-full bg-surface px-5 shadow-card" role="status">
                <span className={cx("size-2 rounded-full", L.launch.phase === "timeout" ? "bg-warning" : "bg-accent", isLoadingPhase(L.launch) && "animate-pulse")} />
                <div className="min-w-0 flex-1">
                  <div className="flex min-w-0 items-baseline gap-2">
                    <p className="min-w-0 flex-1 truncate text-footnote font-medium text-ink" data-testid="home-launch-state" title={launchLabel(L.launch, L.pct)}>
                      {launchLabel(L.launch, L.pct)}
                    </p>
                    {isLoadingPhase(L.launch) && <LaunchElapsed launch={L.launch} />}
                  </div>
                  {L.launch.phase === "ready" ? (
                    <BootReadyLine launch={L.launch} />
                  ) : L.launch.phase === "timeout" ? (
                    // V1.6 Q：后端 600 秒还没等到标题画面，停止计时（游戏可能还在加载，也可能卡住了）
                    <p className="mt-0.5 truncate text-caption text-ink-3" data-testid="home-launch-timeout">
                      已停止计时，游戏可能卡住了，可以去「问题修复」看看
                    </p>
                  ) : isLoadingPhase(L.launch) ? (
                    <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-fill-3" role="progressbar" aria-valuenow={L.pct} aria-valuemin={0} aria-valuemax={100} aria-label="加载进度">
                      <div className="h-full rounded-full bg-accent transition-[width] duration-500" style={{ width: `${L.pct}%` }} />
                    </div>
                  ) : null}
                </div>
                {L.launch.phase === "ready" && L.launch.errors > 0 && (
                  <Button size="xs" variant="ghost" className="text-danger" onClick={() => navigate("diagnostics", { tab: "log" })}>
                    {L.launch.errors} 处报错
                  </Button>
                )}
              </div>
            ) : (
              <div className="relative flex rounded-full shadow-accent">
                <Button
                  variant="primary"
                  size="xl"
                  data-testid="home-play"
                  className="rounded-l-full rounded-r-none pr-6 pl-6"
                  icon={<Play className="size-4 fill-current" />}
                  loading={L.launching}
                  disabled={m.status === "blocked"}
                  onClick={L.start}
                >
                  开始游戏
                </Button>
                {/* V1.5 F3：从最近的存档开始游戏（自动换成存档绑定的方案） */}
                <Button
                  variant="primary"
                  size="xl"
                  className="rounded-l-none rounded-r-full pr-4 pl-2.5 shadow-split"
                  aria-label="从最近的存档开始游戏"
                  aria-expanded={savesOpen}
                  aria-haspopup="menu"
                  title={L.bisectActive ? BISECT_SAVE_LAUNCH_HINT : "从最近的存档开始游戏"}
                  disabled={m.status === "blocked" || L.launching || L.bisectActive}
                  data-testid="home-play-saves"
                  onClick={() => setSavesOpen((v) => !v)}
                >
                  <ChevronDown className="size-4" />
                </Button>
                <Popover open={savesOpen} onClose={() => setSavesOpen(false)} anchorClass="left-0 top-full mt-2" className="w-[340px] max-w-[calc(100vw-48px)]">
                  <p className="px-4 pt-3 text-caption text-ink-3">用存档绑定的玩法方案开始游戏，需要时会先换好模组</p>
                  <Menu label="最近的存档">
                    {saves.data == null ? (
                      <Skeleton className="m-2 h-10" />
                    ) : recentSaves.length === 0 ? (
                      <p className="px-3 py-2 text-footnote text-ink-3">没找到存档</p>
                    ) : (
                      recentSaves.map((s) => (
                        <MenuItem
                          key={s.folder_name}
                          icon={<Wheat />}
                          hint={
                            <span className="block truncate" title={s.bound_profile_names?.join("、") || undefined}>
                              {s.bound_profile_names?.length ? `方案「${s.bound_profile_names.join("」「")}」` : "没绑定方案"} · {formatRelative(s.last_played_at)}玩过
                            </span>
                          }
                          onClick={() => {
                            setSavesOpen(false);
                            void L.startFromSave(s, L.backupOn);
                          }}
                        >
                          <span className="block truncate" title={s.farm_name}>
                            {s.farm_name}
                          </span>
                        </MenuItem>
                      ))
                    )}
                  </Menu>
                </Popover>
              </div>
            )}
            <label className="flex cursor-pointer items-center gap-2.5 text-footnote text-ink-2">
              <Switch size="sm" checked={L.backupOn} onChange={L.setBackupPref} label="开玩前自动备份存档" />
              开玩前自动备份存档
            </label>
          </div>
        </div>
      </section>

      <div className="mx-auto w-full max-w-[1440px]">
      {o?.save_profile_mismatch && (
        <div className="px-10 pb-8">
          <MismatchBanner notice={o.save_profile_mismatch} />
        </div>
      )}
      <div className="grid items-start gap-8 px-10 pb-10 xl:grid-cols-[minmax(0,1fr)_300px] 2xl:grid-cols-[minmax(0,1fr)_340px] 2xl:gap-12">
        {/* ── 需要处理：紧凑编号清单 ── */}
        <Reveal>
          <section aria-labelledby="todo-h">
            <header className="mb-3 flex items-baseline gap-3">
              <h2 id="todo-h" className="text-title2 text-ink">
                需要处理
              </h2>
              <span className="text-footnote text-ink-3">{m.todos.length ? `${m.todos.length} 件，从上往下处理最省心` : ""}</span>
            </header>
            <div className="card overflow-hidden">
              {m.status === "loading" ? (
                <div className="space-y-3 p-5">
                  {[0, 1, 2, 3].map((i) => (
                    <Skeleton key={i} className="h-7" />
                  ))}
                </div>
              ) : m.todos.length === 0 ? (
                <div className="flex items-center gap-4 px-5 py-6">
                  <span className="grid size-10 place-items-center rounded-full bg-success-soft text-success">
                    <Check className="size-5" />
                  </span>
                  <div>
                    <p className="text-callout font-medium">今天没有要处理的事</p>
                    <p className="text-footnote text-ink-3">所有模组都正常，安心种田吧。</p>
                  </div>
                </div>
              ) : (
                <ul data-testid="todo-list">
                  {m.todos.map((t) => (
                    <li key={t.id} className="relative after:absolute after:right-0 after:bottom-0 after:left-[80px] after:h-px after:bg-sep last:after:hidden">
                      <button
                        type="button"
                        onClick={() => (t.url ? openExternalUrl(t.url) : navigate(t.go[0], t.go[1]))}
                        className="group flex h-[48px] w-full items-center gap-4 px-5 text-left transition-colors duration-150 hover:bg-fill"
                      >
                        <span className={cx("num min-w-11 shrink-0 text-right text-title3 font-semibold", KIND_NUM[t.kind])}>{t.count}</span>
                        <span className="min-w-0 flex-1 truncate">
                          <span className="text-callout font-medium text-ink">{t.title.replace(/^\d+\s*/, "")}</span>
                          <span className="ml-2 text-footnote text-ink-3 max-[1250px]:hidden">{t.detail}</span>
                        </span>
                        <span className="flex shrink-0 items-center gap-0.5 text-footnote font-medium text-accent-ink">
                          {t.action}
                          {t.url ? <ArrowUpRight className="size-3.5" /> : <ChevronRight className="size-4 transition-transform duration-200 group-hover:translate-x-0.5" />}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </section>
        </Reveal>

        {/* ── 右栏：我的农场 / 常用操作 ── */}
        <Reveal delay={80}>
          <aside className="space-y-6">
            <section aria-labelledby="farm-h">
              <h2 id="farm-h" className="mb-3 text-title2 text-ink">
                我的农场
              </h2>
              {c && o ? (
                <dl className="grid grid-cols-2 gap-x-6 gap-y-4">
                  <Stat label="模组" value={formatNumber(c.total_suites)} onClick={() => navigate("library", { bucket: "all" })} />
                  <Stat label="已启用" value={formatNumber(enabledSuites(c))} onClick={() => navigate("library", { bucket: "enabled" })} />
                  <Stat label="已停用" value={formatNumber(c.disabled_suites)} onClick={() => navigate("library", { bucket: "disabled" })} />
                  <Stat label="占用空间" value={formatBytes(o.categories.reduce((n, x) => n + x.disk_bytes, 0))} onClick={() => openPath(o.mods_dir)} />
                </dl>
              ) : (
                <Skeleton className="h-28" />
              )}
              {o && (
                <p className="mt-4 text-footnote leading-relaxed text-ink-3">
                  游戏 {o.game_version ?? "未找到"} · SMAPI {o.smapi_installed_version ?? "未安装"}
                  {o.smapi_update_available && o.smapi_update_url && (
                    <button type="button" className="ml-1 text-accent-ink hover:underline" onClick={() => openExternalUrl(o.smapi_update_url!)}>
                      可升级到 {o.smapi_latest_version}
                    </button>
                  )}
                  <br />
                  上次检查更新 {formatRelative(o.last_check_at)}
                </p>
              )}
              {m.active && (
                <button type="button" onClick={() => navigate("profiles")} className="group mt-3 flex w-full items-center gap-2 py-1 text-left">
                  <span className="size-2 shrink-0 rounded-full" style={{ background: m.active.color }} />
                  <span className="min-w-0 flex-1 truncate text-footnote">
                    <span className="text-ink-3">当前玩法方案 </span>
                    <span className="font-medium text-ink">{m.active.name}</span>
                  </span>
                  <span className="text-footnote font-medium text-accent-ink">换一套</span>
                </button>
              )}
            </section>
            <section aria-label="常用操作" className="card overflow-hidden">
              <Quick icon={<FileArchive />} label="安装下载好的压缩包" onClick={importArchives} />
              <Quick icon={<FileText />} label="看看上次游戏的报错" onClick={() => navigate("diagnostics", { tab: "log" })} />
              <Quick icon={<Sparkles />} label="自动识别汉化来源" onClick={() => navigate("workshop", { tab: "pairings" })} />
              <Quick icon={<Wand2 />} label="为新存档建一套方案" onClick={() => navigate("profiles", { tab: "wizard" })} />
              <Quick icon={<Vault />} label="大更新前存个里程碑" onClick={() => navigate("history", { tab: "vault" })} />
              {o && <Quick icon={<FolderOpen />} label="打开 Mods 文件夹" onClick={() => openPath(o.mods_dir)} />}
            </section>
          </aside>
        </Reveal>
      </div>

      {/* ── 有新版本：封面货架 ── */}
      {(updatable.length > 0 || !list.data) && (
        <Reveal className="pb-10">
          <section aria-labelledby="shelf-h">
            <div className="mb-3 flex items-baseline gap-3 px-10">
              <h2 id="shelf-h" className="text-title2 text-ink">
                有新版本
              </h2>
              <span className="num text-footnote text-ink-3">{updatable.length ? `${updatable.length} 个` : ""}</span>
              <span className="flex-1" />
              <button type="button" onClick={() => navigate("updates", { tab: "queue" })} className="flex items-center text-footnote font-medium text-accent-ink hover:underline">
                全部更新 <ChevronRight className="size-4" />
              </button>
            </div>
            <div className="scroll-thin flex gap-5 overflow-x-auto px-10 pt-1 pb-3" data-testid="update-shelf">
              {(list.data ? updatable.slice(0, 14) : Array.from({ length: 6 }, () => null)).map((s, i) =>
                s ? (
                  <button key={s.suite_key} type="button" onClick={() => navigate("updates", { tab: "queue", suiteKey: s.suite_key })} className="group w-[208px] shrink-0 text-left" title={`更新 ${s.display_name}`}>
                    <span className="lift block aspect-[16/10] overflow-hidden rounded-card shadow-card">
                      <ModAvatar suite={s} cover className="transition-transform duration-500 group-hover:scale-[1.03]" />
                    </span>
                    <span className="mt-2.5 block truncate text-callout font-medium text-ink" title={s.display_name}>{s.display_name}</span>
                    <span className="num mt-0.5 block truncate text-footnote text-ink-3">
                      {s.installed_version} → <span className="text-accent-ink">{s.latest_version ?? "汉化新版"}</span>
                    </span>
                  </button>
                ) : (
                  <Skeleton key={i} className="aspect-[16/10] w-[208px] shrink-0 rounded-card" />
                ),
              )}
            </div>
          </section>
        </Reveal>
      )}

      {/* ── 按分类 ── */}
      {o && (
        <Reveal className="px-10 pb-12">
          <section aria-labelledby="cat-h">
            <h2 id="cat-h" className="mb-3 text-title2 text-ink">
              按分类看看
            </h2>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-3">
              {o.categories.map((cat) => (
                <button key={cat.name} type="button" onClick={() => navigate("library", { category: cat.name })} className="press rounded-card bg-fill px-4 py-3 text-left transition-colors duration-150 hover:bg-fill-2">
                  <span className="block truncate text-callout font-medium text-ink" title={prettyCategory(cat.name)}>{prettyCategory(cat.name)}</span>
                  <span className="num mt-0.5 block text-footnote text-ink-3">
                    {cat.total} 个 · {formatBytes(cat.disk_bytes)}
                  </span>
                </button>
              ))}
            </div>
          </section>
        </Reveal>
      )}
      </div>
    </div>
  );
}

function Stat({ label, value, onClick }: { label: string; value: ReactNode; onClick?: () => void }) {
  return (
    <button type="button" onClick={onClick} className="group text-left">
      <dt className="text-footnote text-ink-3 group-hover:text-ink-2">{label}</dt>
      <dd className="mt-0.5 text-title2 font-semibold text-ink">
        <Num value={value} />
      </dd>
    </button>
  );
}

function Quick({ icon, label, onClick }: { icon: ReactNode; label: string; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="group relative flex h-11 w-full items-center gap-3 px-4 text-left text-callout text-ink transition-colors duration-150 after:absolute after:right-0 after:bottom-0 after:left-11 after:h-px after:bg-sep last:after:hidden hover:bg-fill [&_svg]:size-[18px]"
    >
      <span className="text-ink-3 group-hover:text-accent-ink">{icon}</span>
      <span className="min-w-0 flex-1 truncate" title={label}>{label}</span>
      <ChevronRight className="!size-4 text-ink-4" />
    </button>
  );
}
