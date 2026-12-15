// Ctrl+K 命令面板：搜模组（中文名 / 英文名 / 作者 / 拼音首字母）、跳页面、执行常用操作；完整键盘操作。
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ArrowRight, CornerDownLeft, FileArchive, FolderOpen, Keyboard, Moon, Play, RefreshCw, Search, Sparkles, Wand2 } from "lucide-react";
import type { ModSuite } from "../lib/ipc-types";
import { api, isTauriRuntime, pickArchiveFiles } from "../lib/tauri-bridge";
import { useApp, type ViewId } from "../lib/app-context";
import { cx } from "../lib/format";
import { useToast } from "../components/overlays";
import { ModAvatar } from "../components/ModAvatar";
import { initials, matchSuite, scoreSuite } from "./search";
import { setAppearance, resolvedMode } from "./theme";
import { useAllSuites, useLaunch, prettyCategory } from "./model";
import { setUi, useUi } from "./ui-store";
import { NAV_LABEL } from "./Shell";
import { Kbd } from "../components/ui";
import { stateWord } from "./words";

interface Cmd {
  id: string;
  group: "模组" | "页面" | "操作";
  label: string;
  hint?: string;
  icon: ReactNode;
  keywords?: string;
  run: () => void;
  suite?: ModSuite;
}

/** 页面的额外搜索词（玩家可能这么叫它） */
const PAGE_KEYWORDS: Partial<Record<ViewId, string>> = {
  npcs: "npc 角色 人物 村民 立绘 头像 美化 换装 图鉴 对话 日程 冲突",
};

export function CommandPalette() {
  const { palette } = useUi();
  if (!palette) return null;
  return createPortal(<Palette onClose={() => setUi({ palette: false })} />, document.body);
}

function Palette({ onClose }: { onClose: () => void }) {
  const { navigate, openSuite, overview, bump, setLastScanMs } = useApp();
  const toast = useToast();
  const L = useLaunch();
  const list = useAllSuites();
  const [q, setQ] = useState("");
  // 直接用输入值计算结果（过滤很便宜），避免快速输入后立刻回车命中旧结果
  const dq = q;
  const [idx, setIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => inputRef.current?.focus(), []);

  const commands = useMemo<Cmd[]>(() => {
    const go = (v: ViewId, tab?: string) => () => navigate(v, tab ? { tab } : undefined);
    const pages: Cmd[] = (Object.keys(NAV_LABEL) as ViewId[]).map((v) => ({
      id: `page:${v}`,
      group: "页面",
      label: NAV_LABEL[v],
      keywords: PAGE_KEYWORDS[v],
      icon: <ArrowRight className="size-4" />,
      run: go(v),
    }));
    const actions: Cmd[] = [
      { id: "act:play", group: "操作", label: "开始游戏", icon: <Play className="size-4" />, keywords: "启动 smapi 开玩", run: () => void L.start() },
      {
        id: "act:scan",
        group: "操作",
        label: "重新扫描模组文件夹",
        hint: "手动往 Mods 文件夹里放了东西后用",
        icon: <RefreshCw className="size-4" />,
        keywords: "刷新 扫描",
        run: () => {
          api
            .scanMods({ check_remote: false, check_paired_translations: false, check_smapi: false })
            .then((r) => {
              setLastScanMs(r.scan_ms);
              toast.success("扫描完成", `共 ${r.overview.counts.total_suites} 个模组`);
              bump();
            })
            .catch((e) => toast.error("扫描没成功", e));
        },
      },
      { id: "act:updates", group: "操作", label: "检查更新 / 一键更新", icon: <RefreshCw className="size-4" />, keywords: "更新 升级", run: go("updates", "queue") },
      {
        id: "act:import",
        group: "操作",
        label: "安装下载好的模组压缩包…",
        hint: "也可以直接把 .zip 拖进窗口",
        icon: <FileArchive className="size-4" />,
        keywords: "导入 zip 7z rar 安装",
        run: async () => {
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
        },
      },
      { id: "act:find", group: "操作", label: "去 N 网找新模组", icon: <Search className="size-4" />, keywords: "发现 下载 nexus", run: () => navigate("search", { tab: "online" }) },
      { id: "act:hotkeys", group: "操作", label: "模组按键速查 / 按键冲突", icon: <Keyboard className="size-4" />, keywords: "快捷键 按键 冲突", run: () => setUi({ hotkeys: true }) },
      { id: "act:wizard", group: "操作", label: "为新存档建一套方案", icon: <Wand2 className="size-4" />, keywords: "向导 农场地图 预设", run: go("profiles", "wizard") },
      { id: "act:pair", group: "操作", label: "自动识别汉化来源", icon: <Sparkles className="size-4" />, keywords: "汉化 配对", run: go("workshop", "pairings") },
      {
        id: "act:mods-folder",
        group: "操作",
        label: "打开 Mods 文件夹",
        icon: <FolderOpen className="size-4" />,
        keywords: "目录 资源管理器",
        run: () => overview && api.openPathInExplorer({ path: overview.mods_dir }).then((r) => !isTauriRuntime() && r.message && toast.info("资源管理器", r.message)).catch((e) => toast.error("打不开文件夹", e)),
      },
      {
        id: "act:theme",
        group: "操作",
        label: resolvedMode() === "dark" ? "切换到白天（浅色）" : "切换到夜晚（深色）",
        icon: <Moon className="size-4" />,
        keywords: "深色 浅色 主题 夜间",
        run: () => setAppearance({ mode: resolvedMode() === "dark" ? "light" : "dark" }),
      },
      { id: "act:onboard", group: "操作", label: "重新运行首次设置向导", icon: <Wand2 className="size-4" />, keywords: "引导 路径", run: () => setUi({ onboarding: true }) },
    ];
    return [...actions, ...pages];
  }, [navigate, L, toast, bump, setLastScanMs, overview]);

  const results = useMemo<Cmd[]>(() => {
    const t = dq.trim().toLowerCase();
    const cmdHit = (c: Cmd) => !t || `${c.label} ${c.keywords ?? ""} ${c.hint ?? ""}`.toLowerCase().includes(t) || initials(c.label).includes(t);
    const cmds = commands.filter(cmdHit);
    const mods: Cmd[] = t
      ? (list.data?.items ?? [])
          .filter((s) => matchSuite(s, t))
          .map((s) => [scoreSuite(s, t), s] as const)
          .sort((a, b) => a[0] - b[0])
          .slice(0, 8)
          .map(([, s]) => s)
          .map((s) => ({
            id: `mod:${s.suite_key}`,
            group: "模组" as const,
            label: s.display_name,
            hint: `${stateWord(s)} · ${prettyCategory(s.category)} · ${s.author}`,
            icon: null,
            suite: s,
            run: () => openSuite(s.suite_key),
          }))
      : [];
    return t ? [...mods, ...cmds.slice(0, 8)] : cmds.slice(0, 10);
  }, [dq, commands, list.data, openSuite]);

  useEffect(() => setIdx(0), [dq]);
  useEffect(() => {
    listRef.current?.querySelector<HTMLElement>(`[data-idx="${idx}"]`)?.scrollIntoView({ block: "nearest" });
  }, [idx]);

  const exec = (c: Cmd | undefined) => {
    if (!c) return;
    onClose();
    c.run();
  };

  let lastGroup = "";
  return (
    <div className="fixed inset-0 z-[80] flex items-start justify-center px-4 pt-[12vh]" onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="absolute inset-0 animate-fade-in bg-scrim backdrop-blur-[2px]" onClick={onClose} />
      <div role="dialog" aria-modal="true" aria-label="搜索模组或功能" className="material-float relative w-full max-w-[620px] animate-pop-in overflow-hidden rounded-sheet shadow-sheet">
        <div className="flex items-center gap-3 border-b border-sep px-5">
          <Search className="size-5 shrink-0 text-ink-3" />
          <input
            ref={inputRef}
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setIdx((i) => Math.min(results.length - 1, i + 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setIdx((i) => Math.max(0, i - 1));
              } else if (e.key === "Enter") {
                e.preventDefault();
                exec(results[idx]);
              } else if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              }
            }}
            placeholder="搜模组（中文 / 英文 / 作者 / 拼音首字母），或输入想做的事"
            aria-label="搜索模组或功能"
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            aria-activedescendant={results[idx] ? `pal-${idx}` : undefined}
            className="h-14 flex-1 bg-transparent text-title3 text-ink placeholder:text-ink-4 focus:outline-none focus-visible:outline-none"
          />
          <Kbd>Esc</Kbd>
        </div>
        <div ref={listRef} id="palette-list" role="listbox" className="scroll-thin max-h-[min(60vh,460px)] overflow-y-auto p-2">
          {results.length === 0 ? (
            <div className="px-4 py-10 text-center">
              <p className="text-body font-semibold">没找到「{q}」</p>
              <button type="button" onClick={() => exec({ id: "x", group: "操作", label: "", icon: null, run: () => navigate("search", { tab: "online", search: q }) })} className="mt-2 text-callout font-medium text-accent-ink hover:underline">
                去 N 网搜搜看 →
              </button>
            </div>
          ) : (
            results.map((c, i) => {
              const head = c.group !== lastGroup ? c.group : null;
              lastGroup = c.group;
              return (
                <div key={c.id}>
                  {head && <p className="px-3 pt-2 pb-1 text-caption font-semibold text-ink-3">{head}</p>}
                  <button
                    type="button"
                    id={`pal-${i}`}
                    data-idx={i}
                    role="option"
                    aria-selected={i === idx}
                    onMouseMove={() => setIdx(i)}
                    onClick={() => exec(c)}
                    className={cx("flex w-full items-center gap-3 rounded-ctl px-3 py-2.5 text-left", i === idx ? "bg-accent-soft" : "")}
                  >
                    {c.suite ? (
                      <ModAvatar suite={c.suite} size="sm" className="!size-8 !rounded-sm" />
                    ) : (
                      <span className="grid size-8 shrink-0 place-items-center rounded-sm bg-fill-2 text-ink-2">{c.icon}</span>
                    )}
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-callout font-medium text-ink" title={c.label}>{c.label}</span>
                      {c.hint && <span className="block truncate text-caption text-ink-3" title={c.hint}>{c.hint}</span>}
                    </span>
                    {i === idx && <CornerDownLeft className="size-4 shrink-0 text-ink-3" />}
                  </button>
                </div>
              );
            })
          )}
        </div>
        <div className="flex items-center gap-4 border-t border-sep px-5 py-2 text-caption text-ink-3">
          <span className="flex items-center gap-1">
            <Kbd>↑</Kbd>
            <Kbd>↓</Kbd> 选择
          </span>
          <span className="flex items-center gap-1">
            <Kbd>Enter</Kbd> 打开
          </span>
          <span className="flex items-center gap-1">
            <Kbd>Alt</Kbd>+<Kbd>1-9</Kbd> 切换页面
          </span>
        </div>
      </div>
    </div>
  );
}
