import { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  CircleCheck,
  CloudDownload,
  Download,
  ExternalLink,
  FileCog,
  FolderTree,
  Globe,
  HardDrive,
  ImageOff,
  Info,
  Languages,
  Link2,
  PackageCheck,
  Search,
  ThumbsUp,
} from "lucide-react";
import type {
  InstallNexusBundleResponse,
  ModSuite,
  NexusModBundleResponse,
  NexusSearchRequest,
  NexusSearchResponse,
  NexusSearchResultItem,
  SuiteListResponse,
} from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useDebounced } from "../lib/hooks";
import { cx, formatBeijingDate, formatBytes, formatNumber, formatRelative } from "../lib/format";
import { Modal, ModalIcon, useToast } from "../components/overlays";
import { useModActions } from "../components/DisableImpactModal";
import { SummaryLine } from "../components/SummaryTools";
import { ModAvatar } from "../components/ModAvatar";
import { Badge, Button, Checkbox, Chip, EmptyState, ErrorState, LoadingBlock, Spinner, SubTabs, Toggle, ViewHeader } from "../components/ui";

type Mode = "local" | "online";
type Sort = NonNullable<NexusSearchRequest["sort"]>;

const LOCAL_LIMIT = 60;
const PAGE_SIZE = 10;
const LOCAL_EXAMPLES = ["3753", "Automate", "人物立绘", "Pathoschild", "F1"];
const ONLINE_EXAMPLES = ["Automate", "3753", "自动化", "https://www.nexusmods.com/stardewvalley/mods/541"];

export default function SearchHubPage() {
  const [mode, setMode] = useState<Mode>("local");
  const [localQuery, setLocalQuery] = useState("");
  const [onlineSeed, setOnlineSeed] = useState<{ q: string; nonce: number } | null>(null);

  useIntent("search", (i) => {
    if (i.tab === "online" || i.tab === "local") setMode(i.tab);
    if (i.search) {
      if (i.tab === "online") setOnlineSeed({ q: i.search, nonce: Date.now() });
      else setLocalQuery(i.search);
    }
  });

  const goOnline = (q: string) => {
    setMode("online");
    setOnlineSeed({ q, nonce: Date.now() });
  };

  return (
    <>
      <ViewHeader
        title="搜索与发现"
        icon={<Search className="size-[18px]" />}
        description="本地 Mod 库秒搜 · N 网在线检索 · 本体 + 适配中文汉化一键联动下载解压"
      >
        <SubTabs
          value={mode}
          onChange={setMode}
          items={[
            { value: "local", label: "本地 Mod 库检索", icon: <HardDrive className="size-3.5" /> },
            { value: "online", label: "N 网在线检索与一键装", icon: <Globe className="size-3.5" /> },
          ]}
        />
      </ViewHeader>
      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
        {mode === "local" ? <LocalSearch query={localQuery} setQuery={setLocalQuery} onGoOnline={goOnline} /> : <OnlineSearch seed={onlineSeed} />}
      </div>
    </>
  );
}

/* ═════════════════════════ 本地 Mod 库检索 ═════════════════════════ */

function LocalSearch({ query, setQuery, onGoOnline }: { query: string; setQuery: (q: string) => void; onGoOnline: (q: string) => void }) {
  const { version, openSuite, gameRunning } = useApp();
  const { toggle, pending } = useModActions();
  const q = useDebounced(query.trim(), 150);
  const [data, setData] = useState<SuiteListResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!q) {
      setData(null);
      return;
    }
    let alive = true;
    setLoading(true);
    api
      .listSuites({ search: q, sort: "name" })
      .then((r) => {
        if (!alive) return;
        setData(r);
        setError(null);
      })
      .catch((e) => alive && setError(e))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [q, version]);

  const items = data?.items ?? [];
  const nexusHit = /^\d{1,7}$/.test(q);

  return (
    <div className="mx-auto max-w-[1180px] space-y-4 p-5">
      <div className="card p-4">
        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-3.5 size-5 -translate-y-1/2 text-ink-faint" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜本地已安装 Mod：名称 / 中文简介 / N 网尾号 / UniqueID / 作者 / 分类 / 标签 / 我的笔记"
            aria-label="本地 Mod 检索"
            spellCheck={false}
            className="field h-12 pr-24 pl-11 text-[15px]"
          />
          <span className="absolute top-1/2 right-3 -translate-y-1/2">
            {loading ? <Spinner /> : data && q ? <span className="num text-[12px] text-ink-mute">{formatNumber(data.total)} 个结果</span> : null}
          </span>
        </div>
        <div className="mt-2.5 flex flex-wrap items-center gap-1.5 text-[11.5px] text-ink-mute">
          <Info className="size-3.5 text-ink-faint" />
          支持中英文名、N 网尾号（如 3753）、UniqueID、作者、分类、标签或我的笔记 · 试试：
          {LOCAL_EXAMPLES.map((x) => (
            <button key={x} type="button" onClick={() => setQuery(x)} className="rounded-full border border-line bg-canvas px-2 py-0.5 font-medium text-ink-soft hover:border-pine-line hover:bg-pine-soft hover:text-pine">
              {x}
            </button>
          ))}
        </div>
      </div>

      {!q ? (
        <EmptyState icon={<Search className="size-5" />} title="输入关键词，秒搜本地 Mod 库" description="结果按名称排序；N 网尾号会精确命中同一 Nexus 页面下的全部 Suite" />
      ) : error && !data ? (
        <ErrorState error={error} title="本地检索失败" />
      ) : !data ? (
        <LoadingBlock rows={4} />
      ) : items.length === 0 ? (
        <EmptyState
          icon={<Search className="size-5" />}
          title={`本地没有找到「${q}」`}
          description="可能还没安装，可以直接去 N 网在线检索并一键下载（含适配中文汉化）"
          action={
            <Button variant="primary" iconRight={<ArrowRight className="size-4" />} onClick={() => onGoOnline(q)}>
              本地未找到，直接去 N 网搜「{q}」
            </Button>
          }
        />
      ) : (
        <>
          {nexusHit && (
            <p className="flex items-center gap-1.5 text-[12px] text-pine">
              <CircleCheck className="size-3.5" />按 N 网尾号 #{q} 精确命中 {items.filter((s) => s.nexus_mod_id === q).length} 个 Suite
            </p>
          )}
          <div className="grid grid-cols-1 gap-2.5 xl:grid-cols-2" data-testid="local-results">
            {items.slice(0, LOCAL_LIMIT).map((s) => (
              <LocalCard
                key={s.suite_key}
                s={s}
                busy={pending.has(s.suite_key)}
                locked={gameRunning}
                onToggle={(v) => toggle({ target_type: "suite", targets: [s.suite_key], enable: s.enabled_state === "partial" ? true : v, label: s.display_name })}
                onOpen={() => openSuite(s.suite_key, "guide")}
                onConfig={() => openSuite(s.suite_key, "config")}
              />
            ))}
          </div>
          {items.length > LOCAL_LIMIT && <p className="text-center text-[12px] text-ink-mute">仅显示前 {LOCAL_LIMIT} 条，请输入更具体的关键词</p>}
          <button type="button" onClick={() => onGoOnline(q)} className="mx-auto flex items-center gap-1 text-[12px] font-medium text-mist hover:underline">
            没找到想要的？去 N 网搜「{q}」 <ArrowRight className="size-3.5" />
          </button>
        </>
      )}
    </div>
  );
}

function LocalCard({
  s,
  busy,
  locked,
  onToggle,
  onOpen,
  onConfig,
}: {
  s: ModSuite;
  busy: boolean;
  locked: boolean;
  onToggle: (v: boolean) => void;
  onOpen: () => void;
  onConfig: () => void;
}) {
  const on = s.enabled_state !== "disabled";
  return (
    <article className={cx("card flex items-center gap-3 px-3.5 py-3", !on && "bg-canvas")}>
      <ModAvatar suite={s} size="md" />
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-center gap-1.5">
          <p className={cx("truncate text-[13.5px] font-semibold", on ? "text-ink" : "text-ink-mute")} title={s.display_name}>
            {s.display_name}
          </p>
          {s.nexus_mod_id && (
            <Chip mono className="bg-[#fdf0e6] text-[#b4581a]">
              #{s.nexus_mod_id}
            </Chip>
          )}
        </div>
        <div className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[11.5px] text-ink-mute">
          <Badge size="xs" tone="stone">
            {s.category}
          </Badge>
          <span className="num shrink-0">v{s.installed_version}</span>
          <span className="truncate">· {s.author}</span>
        </div>
        <SummaryLine text={s.summary_zh} />
      </div>
      <div className="flex shrink-0 items-center gap-1.5">
        <Button size="xs" variant="secondary" icon={<Info className="size-3" />} onClick={onOpen}>
          查看详情/简介
        </Button>
        <Button size="xs" variant="ghost" icon={<FileCog className="size-3" />} onClick={onConfig}>
          去配置
        </Button>
        <Toggle
          size="sm"
          checked={s.enabled_state === "enabled"}
          partial={s.enabled_state === "partial"}
          loading={busy}
          disabled={locked}
          label={`启用 / 禁用 ${s.display_name}`}
          onChange={onToggle}
        />
      </div>
    </article>
  );
}

/* ═════════════════════════ N 网在线检索 ═════════════════════════ */

function OnlineSearch({ seed }: { seed: { q: string; nonce: number } | null }) {
  const [input, setInput] = useState(seed?.q ?? "");
  const [req, setReq] = useState<{ query: string; sort: Sort; page: number; nonce: number } | null>(seed ? { query: seed.q, sort: "endorsements", page: 1, nonce: seed.nonce } : null);
  const [sort, setSort] = useState<Sort>("endorsements");
  const [data, setData] = useState<NexusSearchResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [loading, setLoading] = useState(false);
  const [bundleFor, setBundleFor] = useState<NexusSearchResultItem | null>(null);
  const { openSuite } = useApp();

  useEffect(() => {
    if (seed) {
      setInput(seed.q);
      setReq({ query: seed.q, sort, page: 1, nonce: seed.nonce });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seed?.nonce]);

  useEffect(() => {
    if (!req) return;
    let alive = true;
    setLoading(true);
    setError(null);
    api
      .searchNexusMods({ query: req.query, sort: req.sort, page: req.page, page_size: PAGE_SIZE })
      .then((r) => alive && setData(r))
      .catch((e) => alive && setError(e))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [req]);

  const run = (q = input, page = 1, s = sort) => {
    const t = q.trim();
    if (!t) return;
    setReq({ query: t, sort: s, page, nonce: Date.now() });
  };
  const pages = data ? Math.max(1, Math.ceil(data.total_count / data.page_size)) : 1;

  return (
    <div className="mx-auto max-w-[1180px] space-y-4 p-5">
      <form
        className="card space-y-2.5 p-4"
        onSubmit={(e) => {
          e.preventDefault();
          run();
        }}
      >
        <div className="flex items-center gap-2">
          <div className="relative min-w-0 flex-1">
            <Globe className="pointer-events-none absolute top-1/2 left-3.5 size-5 -translate-y-1/2 text-ink-faint" />
            <input
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder="输入英文/中文关键词如 Automate / Farm，或直接输入 N 网尾号如 3753 / N 网链接"
              aria-label="N 网在线检索"
              spellCheck={false}
              className="field h-12 pl-11 text-[15px]"
            />
          </div>
          <select
            className="field h-12 w-[124px] text-[13px]"
            value={sort}
            aria-label="排序"
            onChange={(e) => {
              const s = e.target.value as Sort;
              setSort(s);
              if (req) run(req.query, 1, s);
            }}
          >
            <option value="endorsements">最多点赞</option>
            <option value="downloads">最多下载</option>
            <option value="updated">最近更新</option>
          </select>
          <Button type="submit" size="lg" variant="primary" icon={<Search className="size-4" />} loading={loading} className="h-12">
            搜索 N 网
          </Button>
        </div>
        <div className="flex flex-wrap items-center gap-1.5 text-[11.5px] text-ink-mute">
          <Info className="size-3.5 text-ink-faint" />
          经由 Nexus GraphQL v2 检索，结果自动标注本地已安装状态 · 试试：
          {ONLINE_EXAMPLES.map((x) => (
            <button
              key={x}
              type="button"
              onClick={() => {
                setInput(x);
                run(x);
              }}
              className="max-w-[260px] truncate rounded-full border border-line bg-canvas px-2 py-0.5 font-medium text-ink-soft hover:border-mist-line hover:bg-mist-soft hover:text-mist"
            >
              {x}
            </button>
          ))}
        </div>
      </form>

      {!req ? (
        <EmptyState icon={<Globe className="size-5" />} title="在 N 网上找 Mod" description="搜到后可同时挑选本体文件与适配的中文汉化，一键下载解压到指定中文分类" />
      ) : error && !data ? (
        <ErrorState error={error} title="N 网检索失败" onRetry={() => run(req.query, req.page, req.sort)} />
      ) : !data ? (
        <LoadingBlock rows={4} label="正在检索 N 网…" />
      ) : data.items.length === 0 ? (
        <EmptyState icon={<Search className="size-5" />} title={`N 网上没有找到「${data.query}」`} description={data.is_id_lookup ? "该尾号不存在或已被隐藏" : "换个英文关键词试试（N 网以英文名为主）"} />
      ) : (
        <>
          <div className="flex items-center gap-2 text-[12px] text-ink-mute">
            {data.is_id_lookup ? (
              <span className="flex items-center gap-1 text-pine">
                <Link2 className="size-3.5" /> 按 N 网尾号精确查找
              </span>
            ) : (
              <span className="num">
                「{data.query}」共 {formatNumber(data.total_count)} 个结果
              </span>
            )}
            {loading && <Spinner />}
          </div>
          <div className={cx("grid grid-cols-1 gap-3 xl:grid-cols-2", loading && "opacity-60")} data-testid="nexus-results">
            {data.items.map((it) => (
              <NexusCard key={it.mod_id} it={it} onBundle={() => setBundleFor(it)} onOpenLocal={() => it.installed_suite_key && openSuite(it.installed_suite_key, "guide")} />
            ))}
          </div>
          {pages > 1 && (
            <div className="flex items-center justify-center gap-2">
              <Button size="sm" variant="secondary" disabled={data.page <= 1 || loading} onClick={() => run(data.query, data.page - 1, req.sort)}>
                上一页
              </Button>
              <span className="num text-[12px] text-ink-mute">
                第 {data.page} / {pages} 页 · 共 {formatNumber(data.total_count)} 个
              </span>
              <Button size="sm" variant="secondary" disabled={data.page >= pages || loading} onClick={() => run(data.query, data.page + 1, req.sort)}>
                下一页
              </Button>
            </div>
          )}
        </>
      )}

      {bundleFor && (
        <BundleModal
          item={bundleFor}
          onClose={() => setBundleFor(null)}
          onInstalled={() => {
            if (req) setReq({ ...req, nonce: Date.now() });
          }}
        />
      )}
    </div>
  );
}

function Thumb({ src, alt, className }: { src: string | null; alt: string; className?: string }) {
  const [broken, setBroken] = useState(false);
  if (!src || broken)
    return (
      <div className={cx("flex items-center justify-center bg-[repeating-linear-gradient(135deg,#f3ede2_0_10px,#ebe3d5_10px_20px)] text-ink-faint", className)}>
        <ImageOff className="size-6" />
      </div>
    );
  return <img src={src} alt={alt} draggable={false} onError={() => setBroken(true)} className={cx("object-cover", className)} />;
}

function NexusCard({ it, onBundle, onOpenLocal }: { it: NexusSearchResultItem; onBundle: () => void; onOpenLocal: () => void }) {
  const updatable = it.installed_version && it.version && it.installed_version !== it.version;
  return (
    <article className="card flex gap-3.5 p-3">
      <Thumb src={it.thumbnail_url} alt={it.name} className="h-[104px] w-[138px] shrink-0 rounded-lg border border-line" />
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex min-w-0 items-center gap-1.5">
          <p className="truncate text-[14px] font-semibold text-ink" title={it.name}>
            {it.name}
          </p>
          <Chip mono className="bg-[#fdf0e6] text-[#b4581a]">
            #{it.mod_id}
          </Chip>
          {it.version && (
            <Chip mono className="bg-linen">
              v{it.version}
            </Chip>
          )}
        </div>
        <p className="num mt-0.5 flex flex-wrap items-center gap-x-2.5 text-[11.5px] text-ink-mute">
          <span className="font-sans">{it.author}</span>
          <span className="inline-flex items-center gap-0.5" title="点赞">
            <ThumbsUp className="size-3" /> {formatNumber(it.endorsements)}
          </span>
          <span className="inline-flex items-center gap-0.5" title="下载">
            <Download className="size-3" /> {formatNumber(it.downloads)}
          </span>
          <span title={`北京时间 ${formatBeijingDate(it.updated_at)}`}>更新于 {formatBeijingDate(it.updated_at)}</span>
        </p>
        <p className="mt-1 line-clamp-2 text-[12px] leading-relaxed text-ink-soft">{it.summary}</p>
        <div className="mt-auto flex flex-wrap items-center gap-1.5 pt-2">
          {it.installed_suite_key && (
            <>
              <Badge size="xs" tone={updatable ? "amber" : "pine"} icon={<PackageCheck className="size-3" />}>
                已安装 v{it.installed_version}
                {updatable ? ` · 可更新` : ""}
              </Badge>
              <Button size="xs" variant="ghost" onClick={onOpenLocal}>
                打开本地详情
              </Button>
            </>
          )}
          <Button size="xs" variant="primary" icon={<CloudDownload className="size-3" />} className="ml-auto" onClick={onBundle}>
            查看文件与适配汉化 / 下载
          </Button>
        </div>
      </div>
    </article>
  );
}

/* ═════════════════════════ 本体 + 适配汉化联动安装弹窗 ═════════════════════════ */

function StepTitle({ n, title, hint }: { n: number; title: string; hint?: string }) {
  return (
    <h4 className="mb-2 flex items-center gap-2 text-[13px] font-semibold text-ink">
      <span className="num flex size-5 items-center justify-center rounded-full bg-pine text-[11px] text-white">{n}</span>
      {title}
      {hint && <span className="text-[11.5px] font-normal text-ink-mute">{hint}</span>}
    </h4>
  );
}

function Radio({ checked }: { checked: boolean }) {
  return (
    <span className={cx("mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border-2", checked ? "border-pine" : "border-line-strong")}>
      {checked && <span className="size-2 rounded-full bg-pine" />}
    </span>
  );
}

function confidenceTone(c: number) {
  return c >= 0.85 ? "pine" : c >= 0.7 ? "amber" : "stone";
}

function BundleModal({ item, onClose, onInstalled }: { item: NexusSearchResultItem; onClose: () => void; onInstalled: () => void }) {
  const { overview, settings, bump, openSuite, gameRunning } = useApp();
  const toast = useToast();
  const [bundle, setBundle] = useState<NexusModBundleResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [tick, setTick] = useState(0);
  const [fileId, setFileId] = useState<number | null>(null);
  const [transId, setTransId] = useState<string | null>(null);
  const [savePairing, setSavePairing] = useState(true);
  const [category, setCategory] = useState("");
  const [autoInstall, setAutoInstall] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [result, setResult] = useState<InstallNexusBundleResponse | null>(null);
  const [nxmRegistered, setNxmRegistered] = useState(true);

  useEffect(() => {
    let alive = true;
    setError(null);
    api
      .getNexusModBundle({ mod_id: item.mod_id })
      .then((b) => {
        if (!alive) return;
        setBundle(b);
        setFileId(b.recommended_file_id ?? b.files[0]?.file_id ?? null);
        const top = b.chinese_translations[0];
        setTransId(top && top.confidence >= 0.85 && top.recommended_file_id ? top.mod_id : null);
        setAutoInstall(b.nexus_account_mode === "premium");
        setNxmRegistered(b.nxm_registered);
      })
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
  }, [item.mod_id, tick]);

  const installed = bundle?.mod_info.installed_suite_key ?? item.installed_suite_key;
  const categories = useMemo(() => {
    const xs = (overview?.categories ?? []).map((c) => c.name);
    const def = settings?.default_new_mod_category || "[2]New";
    return xs.includes(def) ? xs : [def, ...xs];
  }, [overview, settings]);
  useEffect(() => {
    if (!category && categories.length) setCategory(settings?.default_new_mod_category || "[2]New");
  }, [categories, category, settings]);

  const premium = bundle?.nexus_account_mode === "premium";
  const trans = bundle?.chinese_translations.find((t) => t.mod_id === transId) ?? null;
  const file = bundle?.files.find((f) => f.file_id === fileId) ?? null;
  const withTrans = !!trans;

  const submit = async () => {
    if (!bundle || !file) return;
    if (premium && gameRunning) {
      toast.warning("游戏运行中", "请先退出星露谷再安装");
      return;
    }
    setSubmitting(true);
    try {
      const r = await api.installNexusBundle({
        base_mod_id: bundle.mod_info.mod_id,
        base_file_id: file.file_id,
        base_name: bundle.mod_info.name,
        translation_mod_id: trans?.mod_id ?? null,
        translation_file_id: trans?.recommended_file_id ?? null,
        translation_name: trans?.name ?? null,
        translation_kind: trans ? (/\[CP\]|standalone/i.test(trans.name) ? "standalone_mod" : "nexus_overlay") : null,
        target_category: category,
        auto_install: premium && autoInstall,
        auto_save_pairing: withTrans && savePairing,
        i18n_strategy: settings?.default_i18n_strategy ?? null,
      });
      setResult(r);
      if (r.mode === "free_nxm_guided") {
        for (const u of r.nxm_urls_to_open) await openExternalUrl(u);
        toast.info("已打开 N 网直达下载页", `${r.nxm_urls_to_open.length} 个页面 · 点 Slow Download 后由 nxm:// 拉入暂存台`);
      } else {
        toast.success(r.install_report ? "下载并安装完成" : "已下载到暂存台", r.message);
        bump();
        onInstalled();
        setTick((t) => t + 1); // 刷新「已安装」状态，便于直接打开本地详情
      }
    } catch (e) {
      toast.error(premium ? "一键安装失败" : "打开下载页失败", e);
    } finally {
      setSubmitting(false);
    }
  };

  const registerNxm = async () => {
    try {
      const r = await api.registerNxmProtocol();
      setNxmRegistered(r.registered);
      toast.success("已注册 nxm:// 协议", r.message);
    } catch (e) {
      toast.error("注册 nxm:// 失败", e);
    }
  };

  const info = bundle?.mod_info ?? item;
  const installedSuiteKey = result?.mode === "premium_auto" ? installed : null;

  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-[820px]"
      icon={
        <ModalIcon tone="mist">
          <CloudDownload className="size-4" />
        </ModalIcon>
      }
      title={`${info.name} · 下载与适配汉化`}
      subtitle={`N 网 #${info.mod_id} · ${info.author}${info.version ? ` · v${info.version}` : ""}`}
      footer={
        bundle && (
          <>
            <span className={cx("mr-auto flex items-center gap-1.5 text-[11.5px]", premium ? "text-pine" : "text-amber-ink")}>
              <Badge size="xs" tone={premium ? "pine" : "amber"}>
                {premium ? "Nexus Premium" : "Nexus 免费账号"}
              </Badge>
              {premium ? "支持 API 直链下载，全程自动" : "需在网页点 Slow Download，由 nxm:// 接管"}
            </span>
            <Button variant="ghost" onClick={onClose}>
              {result ? "完成" : "取消"}
            </Button>
            {premium ? (
              <Button variant="primary" icon={<Download className="size-4" />} loading={submitting} disabled={!file || !category} onClick={submit}>
                {autoInstall ? (withTrans ? "一键下载并解压安装（本体 + 适配汉化）" : "一键下载并解压安装（仅装本体）") : withTrans ? "一键下载到暂存台（本体 + 适配汉化）" : "一键下载到暂存台（仅本体）"}
              </Button>
            ) : (
              <Button variant="amber" icon={<ExternalLink className="size-4" />} loading={submitting} disabled={!file || !category} onClick={submit}>
                打开 N 网直达下载页（nxm:// 接管{withTrans ? "本体 + 汉化" : "本体"}）
              </Button>
            )}
          </>
        )
      }
    >
      {error && !bundle ? (
        <ErrorState error={error} title="读取 N 网文件列表失败" onRetry={() => setTick((t) => t + 1)} />
      ) : !bundle ? (
        <LoadingBlock rows={5} label="正在读取文件列表并联动检索中文汉化…" />
      ) : (
        <div className="space-y-4" data-testid="bundle-modal">
          {/* 封面 + 简介 */}
          <div className="flex gap-3.5">
            <Thumb src={info.picture_url ?? info.thumbnail_url} alt={info.name} className="h-[118px] w-[168px] shrink-0 rounded-xl border border-line" />
            <div className="min-w-0 flex-1">
              <p className="line-clamp-3 text-[12.5px] leading-relaxed text-ink-soft">{info.summary}</p>
              <div className="num mt-1.5 flex flex-wrap items-center gap-x-3 text-[11.5px] text-ink-mute">
                <span className="inline-flex items-center gap-0.5">
                  <ThumbsUp className="size-3" /> {formatNumber(info.endorsements)}
                </span>
                <span className="inline-flex items-center gap-0.5">
                  <Download className="size-3" /> {formatNumber(info.downloads)}
                </span>
                <span>更新于 {formatBeijingDate(info.updated_at)}</span>
              </div>
              <div className="mt-2 flex flex-wrap items-center gap-1.5">
                <Button size="xs" variant="secondary" icon={<ExternalLink className="size-3" />} onClick={() => openExternalUrl(info.url)}>
                  打开 N 网页面
                </Button>
                {installed && (
                  <>
                    <Badge size="xs" tone="pine" icon={<PackageCheck className="size-3" />}>
                      已安装 v{bundle.mod_info.installed_version}
                    </Badge>
                    <Button
                      size="xs"
                      variant="ghost"
                      onClick={() => {
                        onClose();
                        openSuite(installed, "guide");
                      }}
                    >
                      打开本地详情
                    </Button>
                  </>
                )}
              </div>
            </div>
          </div>

          {/* Step 1 */}
          <section>
            <StepTitle n={1} title="选择本体下载文件" hint="已预选 MAIN 推荐文件" />
            <div className="space-y-1.5" role="radiogroup" aria-label="本体文件">
              {bundle.files.map((f) => (
                <button
                  key={f.file_id}
                  type="button"
                  role="radio"
                  aria-checked={fileId === f.file_id}
                  onClick={() => setFileId(f.file_id)}
                  className={cx(
                    "flex w-full items-start gap-2.5 rounded-xl border px-3 py-2 text-left transition-colors",
                    fileId === f.file_id ? "border-pine bg-pine-soft/50" : "border-line bg-surface hover:border-line-strong",
                  )}
                >
                  <Radio checked={fileId === f.file_id} />
                  <span className="min-w-0 flex-1">
                    <span className="flex items-center gap-1.5">
                      <span className="truncate text-[13px] font-medium text-ink">{f.name}</span>
                      <Badge size="xs" tone={f.category === "MAIN" ? "pine" : f.category === "OLD_VERSION" ? "stone" : "mist"}>
                        {f.category}
                      </Badge>
                      {f.is_recommended && (
                        <Badge size="xs" tone="amber">
                          推荐
                        </Badge>
                      )}
                    </span>
                    <span className="num block text-[11px] text-ink-mute">
                      {f.version ? `v${f.version} · ` : ""}
                      {f.size_kb != null ? formatBytes(f.size_kb * 1024) : "大小未知"} · 上传于 {formatBeijingDate(f.uploaded_at)}
                    </span>
                  </span>
                </button>
              ))}
            </div>
          </section>

          {/* Step 2 */}
          <section>
            <StepTitle n={2} title="适配中文汉化" hint="已按本体名自动联动检索 N 网中文汉化" />
            <div className="space-y-1.5" role="radiogroup" aria-label="适配中文汉化">
              {bundle.chinese_translations.map((t) => (
                <button
                  key={t.mod_id}
                  type="button"
                  role="radio"
                  aria-checked={transId === t.mod_id}
                  disabled={!t.recommended_file_id}
                  onClick={() => {
                    setTransId(t.mod_id);
                    setSavePairing(true);
                  }}
                  className={cx(
                    "flex w-full items-start gap-2.5 rounded-xl border px-3 py-2 text-left transition-colors disabled:opacity-50",
                    transId === t.mod_id ? "border-pine bg-pine-soft/50" : "border-line bg-surface hover:border-line-strong",
                  )}
                >
                  <Radio checked={transId === t.mod_id} />
                  <span className="min-w-0 flex-1">
                    <span className="flex items-center gap-1.5">
                      <Languages className="size-3.5 shrink-0 text-mist" />
                      <span className="truncate text-[13px] font-medium text-ink">{t.name}</span>
                      <Badge size="xs" tone={confidenceTone(t.confidence)}>
                        匹配 {Math.round(t.confidence * 100)}%
                      </Badge>
                    </span>
                    <span className="num block text-[11px] text-ink-mute">
                      #{t.mod_id} · {t.author}
                      {t.version ? ` · v${t.version}` : ""} · 👍 {formatNumber(t.endorsements)} · {formatRelative(t.updated_at)}更新
                    </span>
                    <span className="block truncate text-[11.5px] text-ink-soft">
                      {t.summary}
                      {t.recommended_file_name && <span className="num ml-1.5 text-ink-mute">→ {t.recommended_file_name}</span>}
                    </span>
                  </span>
                </button>
              ))}
              <button
                type="button"
                role="radio"
                aria-checked={transId === null}
                onClick={() => setTransId(null)}
                className={cx(
                  "flex w-full items-center gap-2.5 rounded-xl border px-3 py-2 text-left transition-colors",
                  transId === null ? "border-pine bg-pine-soft/50" : "border-dashed border-line-strong bg-canvas hover:border-line-strong",
                )}
              >
                <Radio checked={transId === null} />
                <span className="text-[12.5px] text-ink-soft">
                  暂不下载汉化（仅装本体）
                  {bundle.chinese_translations.length === 0 && <span className="ml-1.5 text-ink-mute">· N 网上暂未找到适配的中文汉化</span>}
                </span>
              </button>
            </div>
            <Checkbox
              className="mt-2"
              checked={withTrans && savePairing}
              disabled={!withTrans}
              onChange={setSavePairing}
              label={<span className="text-[12.5px] text-ink-soft">自动将此汉化写入双轨更新配对库</span>}
            />
          </section>

          {/* Step 3 */}
          <section>
            <StepTitle n={3} title="安装去向" />
            <div className="flex flex-wrap items-center gap-3">
              <label className="flex items-center gap-2 text-[12.5px] text-ink-soft">
                <FolderTree className="size-4 text-ink-faint" />
                目标中文分类目录
                <select className="field h-8 w-[180px] py-0 text-[12.5px]" value={category} onChange={(e) => setCategory(e.target.value)} aria-label="目标中文分类目录">
                  {categories.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </select>
              </label>
              <Checkbox
                checked={premium && autoInstall}
                disabled={!premium}
                onChange={setAutoInstall}
                label={<span className="text-[12.5px] text-ink-soft">下载后自动拆平并直接解压安装（本体 → 汉化顺序）</span>}
              />
            </div>
            {installed && <p className="mt-1.5 text-[11.5px] text-ink-mute">本地已安装：将原位更新到现有目录（保留 config.json，i18n 三路合并），分类选择仅对新 Mod 生效。</p>}
            {!premium && (
              <div className="mt-2.5 rounded-xl border border-amber-line bg-amber-soft/60 px-3 py-2.5 text-[12px] leading-relaxed text-amber-ink">
                当前为 Nexus 免费账号，已记住目标分类并打开官方直达文件页；在网页点 Slow Download 后将由 <code className="num">nxm://</code> 自动拉入暂存台准备解压安装。
                {!nxmRegistered && (
                  <button type="button" onClick={registerNxm} className="ml-1 font-semibold text-pine underline-offset-2 hover:underline">
                    尚未注册 nxm:// 协议，点此一键注册 →
                  </button>
                )}
              </div>
            )}
          </section>

          {/* 结果报告 */}
          {result && (
            <section className={cx("rounded-xl border px-3.5 py-3", result.mode === "premium_auto" ? "border-pine-line bg-pine-soft/60" : "border-amber-line bg-amber-soft/50")} data-testid="bundle-result">
              <p className={cx("flex items-center gap-1.5 text-[13px] font-semibold", result.mode === "premium_auto" ? "text-pine" : "text-amber-ink")}>
                <CircleCheck className="size-4" />
                {result.message}
              </p>
              <div className="num mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-[12px] text-ink-soft">
                {result.mode === "premium_auto" ? (
                  <>
                    <span>暂存 {result.staged_items.length} 个归档</span>
                    {result.install_report && (
                      <>
                        <span className="text-pine">安装成功 {result.install_report.installed_count}</span>
                        {result.install_report.blocked_count > 0 && <span className="text-amber-ink">拦截 {result.install_report.blocked_count}</span>}
                        {result.install_report.error_count > 0 && <span className="text-clay">失败 {result.install_report.error_count}</span>}
                      </>
                    )}
                    <span>{result.pairing_saved ? "✓ 已写入双轨汉化配对" : "未写入配对"}</span>
                  </>
                ) : (
                  <>
                    <span>已打开 {result.nxm_urls_to_open.length} 个官方文件页</span>
                    <span>{result.pairing_saved ? "✓ 已写入双轨汉化配对" : "汉化配对将在安装后写入"}</span>
                  </>
                )}
              </div>
              {result.install_report && (
                <ul className="mt-2 space-y-1">
                  {result.install_report.results.map((r) => (
                    <li key={r.stage_id} className="flex items-center gap-2 text-[11.5px]">
                      <Badge size="xs" tone={r.status === "installed" ? "pine" : r.status === "blocked" ? "amber" : "clay"}>
                        {r.status === "installed" ? "已安装" : r.status === "blocked" ? "已拦截" : r.status === "dry_run" ? "预演" : "失败"}
                      </Badge>
                      <span className="num truncate text-ink-soft">{r.filename}</span>
                      <span className="truncate text-ink-mute">{r.message}</span>
                    </li>
                  ))}
                </ul>
              )}
              {installedSuiteKey && (
                <Button
                  size="xs"
                  variant="soft"
                  className="mt-2"
                  onClick={() => {
                    onClose();
                    openSuite(installedSuiteKey, "guide");
                  }}
                >
                  打开本地详情
                </Button>
              )}
            </section>
          )}
        </div>
      )}
    </Modal>
  );
}
