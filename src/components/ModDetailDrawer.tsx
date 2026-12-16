import { useEffect, useState } from "react";
import {
  ArrowDownLeft,
  ArrowUpRight,
  Boxes,
  CircleAlert,
  ExternalLink,
  FileCog,
  FileText,
  FolderOpen,
  GitBranch,
  ImagePlus,
  Images,
  Info,
  Languages,
  Plus,
  RotateCcw,
  Search,
  ShieldAlert,
  Sparkles,
  Tag,
  Trash2,
  X,
} from "lucide-react";
import type { DependencyRef, ModSuiteDetail, PairingCandidate } from "../lib/ipc-types";
import { api, isTauriRuntime, openExternalUrl, pickImageFile } from "../lib/tauri-bridge";
import { useApp, type DrawerTab } from "../lib/app-context";
import { cx, formatBeijing, formatBytes, formatMs } from "../lib/format";
import { DUAL_TRACK, LOCALIZATION, PRIORITY, SOURCE_TYPE, TRANSLATION_KIND } from "../lib/labels";
import { Drawer, useToast } from "./overlays";
import { useModActions } from "./DisableImpactModal";
import { avatarStore, ModAvatar } from "./ModAvatar";
import { ConfigEditor } from "./ConfigEditor";
import { PairingModal, type PairingDraft } from "./PairingModal";
import { AssetPreviewTab } from "./AssetPreviewTab";
import { SuiteGuideTab } from "./SuiteGuideTab";
import { CompatBadge, CompatPanel } from "./CompatInfo";
import { compatNeedsAttention } from "../lib/labels";
import { riskSummary } from "./SaveSafety";
import { parentDisabledHint } from "../next/words";
import { Badge, Button, Chip, EmptyState, ErrorState, IconButton, LoadingBlock, Segmented, Select, SourcePill, Spinner, Switch, TONE_TEXT, VersionJump } from "./ui";

type Tab = DrawerTab;

export function ModDetailDrawer() {
  const { drawerSuite, closeSuite } = useApp();
  return (
    <Drawer open={!!drawerSuite} onClose={closeSuite} width="w-[720px]">
      {drawerSuite && <DrawerBody key={drawerSuite} suiteKey={drawerSuite} />}
    </Drawer>
  );
}

function DrawerBody({ suiteKey }: { suiteKey: string }) {
  const { closeSuite, version, logVersion, bump, overview, navigate, openSuite, gameRunning, drawerTabIntent } = useApp();
  const { toggle, uninstall, pending } = useModActions();
  const toast = useToast();
  const [detail, setDetail] = useState<ModSuiteDetail | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [tab, setTab] = useState<Tab>(drawerTabIntent?.tab ?? "guide");

  // 外部「去改键」等跳转：同一模组已打开时也能切到指定页签
  useEffect(() => {
    if (drawerTabIntent) setTab(drawerTabIntent.tab);
  }, [drawerTabIntent]);
  const [tagInput, setTagInput] = useState("");
  const [avatarUrl, setAvatarUrl] = useState<string | null | undefined>(undefined);

  useEffect(() => {
    let alive = true;
    api
      .getSuiteDetail({ suite_key: suiteKey })
      .then((d) => {
        if (!alive) return;
        setDetail(d);
        setError(null);
      })
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
  }, [suiteKey, version, logVersion]);

  if (error)
    return (
      <>
        <DrawerClose onClose={closeSuite} />
        <ErrorState error={error} title="无法读取模组详情" />
      </>
    );
  if (!detail)
    return (
      <>
        <DrawerClose onClose={closeSuite} />
        <LoadingBlock rows={6} />
      </>
    );

  const s = detail.suite;
  const enabled = s.enabled_state !== "disabled" && !s.parent_disabled;
  const busy = pending.has(s.suite_key);
  const dual = DUAL_TRACK[s.dual_track_status];
  const loc = LOCALIZATION[s.localization_mode];
  const firstPath = s.components[0]?.rel_path;
  const modsDir = overview?.mods_dir ?? "";
  const absPath = (rel: string) => `${modsDir}\\${rel.replace(/\//g, "\\")}`;
  const errCount = detail.suite.smapi_log_error_count;

  const saveTags = async (tags: string[]) => {
    try {
      await api.setSuiteTags({ suite_key: s.suite_key, tags });
      setDetail({ ...detail, suite: { ...s, tags } });
      bump();
    } catch (e) {
      toast.error("保存标签失败", e);
    }
  };

  const move = async (target: string) => {
    if (target === s.category) return;
    try {
      const ns = await api.moveSuiteCategory({ suite_key: s.suite_key, target_category: target });
      toast.success("已移动分类", `${s.display_name} → ${ns.category}`);
      bump();
    } catch (e) {
      toast.error("移动分类失败", e);
    }
  };

  const setDefer = async (v: boolean) => {
    try {
      await api.setSuiteDefer({ suite_key: s.suite_key, deferred: v });
      toast.success(v ? "已标记暂缓更新（等汉化跟进）" : "已取消暂缓更新");
      bump();
    } catch (e) {
      toast.error("设置失败", e);
    }
  };

  const openExplorer = async (path: string) => {
    try {
      const r = await api.openPathInExplorer({ path });
      if (!isTauriRuntime() && r.message) toast.info("资源管理器", r.message);
    } catch (e) {
      toast.error("打开资源管理器失败", e);
    }
  };

  const changeAvatar = async () => {
    let path = await pickImageFile();
    if (!path && !isTauriRuntime()) path = `C:\\Users\\Player\\Pictures\\${s.display_name.replace(/[^\w]/g, "")}-cover.png`;
    if (!path) return;
    try {
      const r = await api.setSuiteAvatar({ suite_key: s.suite_key, source_path: path });
      avatarStore.set(s.suite_key, r.data_url);
      setAvatarUrl(r.data_url);
      toast.success("已更换封面头像");
      bump();
    } catch (e) {
      toast.error("更换头像失败", e);
    }
  };
  const resetAvatar = async () => {
    try {
      const r = await api.setSuiteAvatar({ suite_key: s.suite_key, source_path: null });
      avatarStore.set(s.suite_key, r.data_url);
      setAvatarUrl(r.data_url ?? null);
      toast.success("已恢复自动封面", r.source === "none" ? "将使用 Nexus 缩略图或分类字母徽标" : "已使用本地缓存的 Nexus 封面");
      bump();
    } catch (e) {
      toast.error("恢复失败", e);
    }
  };

  return (
    <>
      {/* ── Header ── */}
      <div className="shrink-0 border-b border-sep px-6 pt-5 pb-3">
        <div className="flex items-start gap-3.5">
          <div className="group relative shrink-0">
            <ModAvatar suite={s} size="lg" localDataUrl={avatarUrl === undefined ? undefined : avatarUrl} />
            <div className="absolute inset-0 hidden flex-col items-stretch justify-center gap-0.5 rounded-card bg-overlay p-1 group-hover:flex">
              <button type="button" onClick={changeAvatar} className="flex items-center justify-center gap-0.5 rounded-xs bg-on-media/90 py-0.5 text-caption font-semibold text-ink">
                <ImagePlus className="size-2.5" />
                更换头像
              </button>
              <button type="button" onClick={resetAvatar} className="flex items-center justify-center gap-0.5 rounded-xs bg-on-media/25 py-0.5 text-caption font-semibold text-on-media">
                <RotateCcw className="size-2.5" />
                恢复自动
              </button>
            </div>
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2">
              <h2 className="truncate text-title2 font-semibold text-ink" title={s.display_name}>
                {s.display_name}
              </h2>
              {s.update_source && <SourcePill source={s.update_source} />}
            </div>
            <div className="mt-1 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-caption text-ink-3">
              <VersionJump from={s.installed_version} to={s.latest_version} />
              <span className="max-w-full min-w-0 truncate" title={s.author}>
                · {s.author}
              </span>
            </div>
            <div className="mt-2 flex flex-wrap items-center gap-x-2.5 gap-y-1.5 text-caption text-ink-3">
              <span>{PRIORITY[s.priority_tier].label}</span>
              <span title={loc.hint} className={cx(loc.tone !== "neutral" && TONE_TEXT[loc.tone])}>
                {loc.label}
              </span>
              {dual.tone === "neutral" ? (
                <span title={dual.hint}>{dual.label}</span>
              ) : (
                <Badge size="xs" tone={dual.tone} title={dual.hint}>
                  {dual.label}
                </Badge>
              )}
              {s.direct_cn_risk && (
                <Badge size="xs" tone="neutral" title="可能把中文直接写进了原文件。这只是扫描时的初步判断，更新时管家会逐个文件再核对一次，真会丢中文才会停下来问你">
                  可能直改了中文
                </Badge>
              )}
              {s.missing_dep_count > 0 && (
                <Badge size="xs" tone="danger">
                  缺前置 {s.missing_dep_count}
                </Badge>
              )}
              <CompatBadge compat={s.compat} />
              <span className="num">{formatBytes(s.disk_bytes)}</span>
              {s.last_load_ms != null && <span className="num">加载 {formatMs(s.last_load_ms)}</span>}
            </div>
            {/* V1.5 F1：会往存档里加东西 */}
            {s.adds_to_save && (s.save_content?.length ?? 0) > 0 && (
              <p className="mt-2 flex items-start gap-1.5 text-caption text-ink-2" data-testid="drawer-save-content" title="停用或卸载它之前，管家会先提醒你备份存档">
                <ShieldAlert className="mt-px size-3.5 shrink-0 text-warning" />
                <span className="min-w-0 break-words">
                  <b className="font-medium text-ink">会往存档里加东西：</b>
                  {riskSummary({ save_content: s.save_content ?? [] })}
                </span>
              </p>
            )}
            {/* V1.5 F5-2：随父模组停用 */}
            {s.parent_disabled && (
              <p className="mt-2 flex items-start gap-1.5 text-caption text-ink-2" data-testid="drawer-parent-disabled">
                <CircleAlert className="mt-px size-3.5 shrink-0 text-warning" />
                <span className="min-w-0 break-words">
                  <b className="font-medium text-ink">随父模组停用：</b>
                  {parentDisabledHint(s.disabled_parent_name)}。
                </span>
              </p>
            )}
          </div>
          <div className="flex shrink-0 flex-col items-end gap-2">
            <div className="flex items-center gap-1">
              <IconButton label="在资源管理器中打开" onClick={() => firstPath && openExplorer(absPath(firstPath))}>
                <FolderOpen className="size-4" />
              </IconButton>
              {s.base_url && (
                <IconButton label="打开模组页面" onClick={() => openExternalUrl(s.base_url!)}>
                  <ExternalLink className="size-4" />
                </IconButton>
              )}
              <IconButton label="关闭" onClick={closeSuite}>
                <X className="size-4" />
              </IconButton>
            </div>
            <div className="flex items-center gap-2">
              <span className={cx("text-caption font-medium", enabled ? "text-accent-ink" : "text-ink-3")}>
                {s.parent_disabled ? "随父模组停用" : s.enabled_state === "partial" ? `部分启用 ${s.enabled_count}/${s.component_count}` : enabled ? "已启用" : "已停用"}
              </span>
              <Switch
                checked={s.enabled_state === "enabled"}
                partial={s.enabled_state === "partial"}
                loading={busy}
                disabled={gameRunning}
                label="启用 / 停用整个模组"
                onChange={(v) => toggle({ target_type: "suite", targets: [s.suite_key], enable: s.enabled_state === "partial" ? true : v, label: s.display_name })}
              />
            </div>
          </div>
        </div>

        {/* 操作行：标签 / 分类 / 暂缓 / 卸载 */}
        <div className="mt-4 mb-3 flex flex-wrap items-center gap-2 border-t border-sep pt-3">
          <Tag className="size-3.5 text-ink-4" />
          {s.tags.map((t) => (
            <span key={t} className="inline-flex h-6 items-center gap-1 rounded-full bg-fill-2 pr-1 pl-2.5 text-caption text-ink-2">
              {t}
              <button type="button" aria-label={`移除标签 ${t}`} onClick={() => saveTags(s.tags.filter((x) => x !== t))} className="rounded-full p-0.5 hover:bg-sep/60">
                <X className="size-3" />
              </button>
            </span>
          ))}
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const t = tagInput.trim();
              if (t && !s.tags.includes(t)) void saveTags([...s.tags, t]);
              setTagInput("");
            }}
          >
            <input
              value={tagInput}
              onChange={(e) => setTagInput(e.target.value)}
              placeholder="+ 标签"
              aria-label="添加标签"
              className="h-6 w-[78px] rounded-full bg-transparent px-2.5 text-caption shadow-keyline transition-[width,box-shadow] duration-200 outline-none placeholder:text-ink-4 focus:w-[120px] focus:shadow-focus-ring"
            />
          </form>
          <div className="flex-1" />
          <label className="flex items-center gap-1.5 text-caption text-ink-2" title="本体有更新但汉化未跟进时，暂不更新本体">
            暂缓更新等汉化
            <Switch size="sm" checked={s.deferred_until_translation} onChange={setDefer} />
          </label>
          <Select fieldSize="sm" className="w-auto min-w-[150px] max-w-[240px]" value={s.category} onChange={(e) => move(e.target.value)} disabled={gameRunning} title={`移动到中文分类目录 · 当前：${s.category}`}>
            {(overview?.categories ?? [{ name: s.category }]).map((c) => (
              <option key={c.name} value={c.name}>
                {c.name}
              </option>
            ))}
          </Select>
          <Button size="xs" variant="danger-ghost" icon={<Trash2 className="size-3.5" />} disabled={gameRunning} onClick={() => uninstall([s]).then((ok) => ok && closeSuite())}>
            卸载
          </Button>
        </div>

        <Segmented
          value={tab}
          onChange={setTab}
          items={[
            { value: "guide", label: "简介", icon: <Info className="size-3.5" /> },
            { value: "preview", label: "素材预览", icon: <Images className="size-3.5" /> },
            { value: "config", label: "模组配置", icon: <FileCog className="size-3.5" /> },
            { value: "components", label: "组件", icon: <Boxes className="size-3.5" />, count: s.component_count },
            { value: "deps", label: "前置", icon: <GitBranch className="size-3.5" />, count: s.missing_dep_count || undefined, alert: s.missing_dep_count > 0 },
            { value: "pairing", label: "汉化", icon: <Languages className="size-3.5" />, count: s.translation_pairings.length || undefined },
            { value: "log", label: "日志", icon: <FileText className="size-3.5" />, count: errCount || undefined, alert: errCount > 0 },
          ]}
        />
      </div>

      {/* ── Body ── */}
      <div className={cx("min-h-0 flex-1", tab === "config" ? "flex flex-col" : "scroll-thin overflow-y-auto")}>
        {tab === "guide" && s.compat && (compatNeedsAttention(s.compat.status) || s.compat.status === "optional") && (
          <CompatPanel suiteKey={s.suite_key} compat={s.compat} onChanged={bump} className="mx-5 mt-5" />
        )}
        {tab === "guide" && (
          <SuiteGuideTab suiteKey={s.suite_key} nexusModId={s.nexus_mod_id} suiteEnabled={enabled} onJumpConfig={() => setTab("config")} />
        )}

        {tab === "preview" && <AssetPreviewTab suiteKey={s.suite_key} />}
        {tab === "components" && (
          <div className="space-y-2.5 p-5">
            {s.components.map((c) => (
              <div key={c.unique_id + c.rel_path} className={cx("px-4 py-3", c.enabled ? "card" : "rounded-card bg-fill")}>
                <div className="flex items-center gap-3">
                  <Switch
                    size="sm"
                    checked={c.enabled}
                    disabled={gameRunning}
                    loading={pending.has(c.unique_id)}
                    label={`启用 / 停用组件 ${c.name}`}
                    onChange={(v) => toggle({ target_type: "component", targets: [c.unique_id], enable: v, label: c.name })}
                  />
                  <div className="min-w-0 flex-1">
                    <p className={cx("truncate text-footnote font-medium", c.enabled ? "text-ink" : "text-ink-3")} title={c.name}>
                      {c.name}
                      {c.is_subordinate && <span className="ml-1.5 text-caption font-normal text-ink-4">从属组件</span>}
                      {c.parent_disabled && c.enabled && (
                        <span className="ml-1.5 text-caption font-normal text-warning" title={parentDisabledHint(c.disabled_parent_name)}>
                          随父模组停用
                        </span>
                      )}
                    </p>
                    <p className="num truncate text-caption text-ink-3" title={c.rel_path}>
                      {c.rel_path}
                    </p>
                  </div>
                  <span className="num shrink-0 text-caption text-ink-2">{c.installed_version}</span>
                  <IconButton size="sm" label="在资源管理器中打开组件目录" onClick={() => openExplorer(absPath(c.rel_path))}>
                    <FolderOpen className="size-3.5" />
                  </IconButton>
                </div>
                <div className="mt-2 flex flex-wrap items-center gap-1.5 pl-[44px]">
                  <Chip mono>{c.unique_id}</Chip>
                  <Chip mono>{formatBytes(c.disk_bytes)}</Chip>
                  {c.has_config && (
                    <button type="button" onClick={() => setTab("config")}>
                      <Chip className="text-accent-ink hover:underline">config.json</Chip>
                    </button>
                  )}
                  {c.has_i18n_default && <Chip>i18n{c.has_i18n_zh ? " · zh" : " · 无中文"}</Chip>}
                  {c.zh_newer_than_manifest && <Chip>zh 比 manifest 新</Chip>}
                  {c.cjk_in_content_or_manifest && <Chip>含中文内容</Chip>}
                  {c.minimum_api_version && <Chip mono>SMAPI ≥ {c.minimum_api_version}</Chip>}
                  {c.raw_update_keys.length > 0 && (
                    <Chip mono title={`原始：${c.raw_update_keys.join(", ")}\n归一化：${c.normalized_update_keys.join(", ") || "（从属，继承主组件）"}`}>
                      {c.normalized_update_keys[0] ?? c.raw_update_keys[0] ?? "—"}
                    </Chip>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}

        {tab === "deps" && (
          <div className="space-y-6 p-5">
            <section>
              <h4 className="mb-2.5 flex items-center gap-1.5 text-callout font-semibold text-ink">
                <ArrowUpRight className="size-3.5" /> 它需要的模组
              </h4>
              {s.components.every((c) => c.dependencies.length === 0) ? (
                <p className="rounded-sm bg-fill px-3.5 py-3 text-footnote text-ink-3">无声明的前置依赖</p>
              ) : (
                <div className="space-y-1.5">
                  {s.components.flatMap((c) =>
                    c.dependencies.map((d, di) => <DepRow key={`${c.unique_id}|${d.unique_id}|${di}`} dep={d} from={s.component_count > 1 ? c.name : null} onOpen={openSuite} />),
                  )}
                </div>
              )}
            </section>
            <section>
              <h4 className="mb-2.5 flex items-center gap-1.5 text-callout font-semibold text-ink">
                <ArrowDownLeft className="size-3.5" /> 需要它的模组（{detail.dependents.length}）
              </h4>
              {detail.dependents.length === 0 ? (
                <p className="rounded-sm bg-fill px-3.5 py-3 text-footnote text-ink-3">没有其他模组依赖此模组，可放心停用</p>
              ) : (
                <div className="grid grid-cols-2 gap-1.5">
                  {detail.dependents.map((d) => (
                    <button
                      key={d.unique_id}
                      type="button"
                      onClick={() => openSuite(d.suite_key)}
                      className="flex min-w-0 items-center gap-2 rounded-sm bg-fill px-3 py-2 text-left transition-colors hover:bg-fill-2"
                    >
                      <span className={cx("size-1.5 shrink-0 rounded-full", d.enabled ? "bg-accent" : "bg-ink-4")} />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-footnote font-medium text-ink" title={d.display_name}>
                          {d.display_name}
                        </span>
                        <span className="block truncate text-caption text-ink-3">
                          {d.category} · 经由 {d.via_dependency_id}
                        </span>
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </section>
            <Button size="sm" variant="secondary" icon={<GitBranch className="size-3.5" />} onClick={() => navigate("diagnostics", { tab: "deps", suiteKey: s.suite_key })}>
              在关系图里看
            </Button>
          </div>
        )}

        {tab === "pairing" && <PairingTab detail={detail} onChanged={bump} />}

        {tab === "config" && <ConfigEditor suiteKey={s.suite_key} />}

        {tab === "log" && (
          <div className="space-y-2.5 p-5">
            {detail.smapi_log_entries.length === 0 ? (
              <EmptyState icon={<FileText className="size-5" />} title="最近的 SMAPI 日志中没有此模组的报错、警告或提醒" description="干净！" />
            ) : (
              detail.smapi_log_entries.map((e) => (
                <div key={e.line_number} className={cx("rounded-card px-4 py-3", e.level === "error" ? "bg-danger-soft" : e.level === "alert" ? "bg-fill" : "bg-warning-soft")}>
                  <div className="flex items-center gap-2 text-caption">
                    <Badge size="xs" tone={e.level === "error" ? "danger" : e.level === "alert" ? "neutral" : "warning"}>
                      {e.level === "error" ? "红字报错" : e.level === "alert" ? "提醒" : "黄字警告"}
                    </Badge>
                    <span className="min-w-0 truncate font-medium text-ink-2" title={e.source}>[{e.source}]</span>
                    <span className="num ml-auto shrink-0 whitespace-nowrap text-ink-4">
                      第 {e.line_number} 行 · {formatBeijing(e.timestamp)}
                    </span>
                  </div>
                  {e.zh_hint && <p className="mt-1.5 text-footnote font-medium text-ink">{e.zh_hint}</p>}
                  <p className="num mt-1 text-caption leading-relaxed break-words text-ink-3 select-text">{e.message}</p>
                </div>
              ))
            )}
            <Button size="sm" variant="secondary" icon={<FileText className="size-3.5" />} onClick={() => navigate("diagnostics", { tab: "log" })}>
              打开 SMAPI 日志医生
            </Button>
          </div>
        )}
      </div>
    </>
  );
}

function DrawerClose({ onClose }: { onClose: () => void }) {
  return (
    <div className="flex justify-end p-2">
      <IconButton label="关闭" onClick={onClose}>
        <X className="size-4" />
      </IconButton>
    </div>
  );
}

const DEP_STATUS: Record<DependencyRef["status"], { label: string; tone: "accent" | "danger" | "warning" | "neutral" }> = {
  ok: { label: "正常", tone: "neutral" },
  missing: { label: "缺失", tone: "danger" },
  disabled: { label: "已停用", tone: "danger" },
  outdated: { label: "版本过低", tone: "warning" },
};

function DepRow({ dep, from, onOpen }: { dep: DependencyRef; from: string | null; onOpen: (k: string) => void }) {
  const st = DEP_STATUS[dep.status];
  const soft = !dep.is_required && dep.status !== "ok";
  return (
    <div className="flex items-center gap-2.5 rounded-sm px-3 py-1.5 bg-fill">
      <Badge size="xs" tone={soft ? "neutral" : st.tone}>
        {st.label}
      </Badge>
      <button
        type="button"
        disabled={!dep.resolved_suite_key}
        onClick={() => dep.resolved_suite_key && onOpen(dep.resolved_suite_key)}
        className="num min-w-0 flex-1 truncate text-left text-footnote text-ink enabled:hover:text-accent-ink enabled:hover:underline"
        title={dep.unique_id}
      >
        {dep.unique_id}
      </button>
      {dep.minimum_version && <Chip mono>≥ {dep.minimum_version}</Chip>}
      {dep.is_content_pack_for ? <Chip title="它是这个模组的内容包">内容包</Chip> : <Chip>{dep.is_required ? "必需" : "可选"}</Chip>}
      {from && (
        <span className="max-w-[120px] truncate text-caption text-ink-4" title={from}>
          ← {from}
        </span>
      )}
      {dep.status === "missing" && (
        <IconButton
          size="sm"
          label="在 Nexus 搜索该前置"
          onClick={() => openExternalUrl(`https://www.nexusmods.com/stardewvalley/search/?gsearch=${encodeURIComponent(dep.unique_id)}`)}
        >
          <Search className="size-3.5" />
        </IconButton>
      )}
    </div>
  );
}

function PairingTab({ detail, onChanged }: { detail: ModSuiteDetail; onChanged: () => void }) {
  const s = detail.suite;
  const toast = useToast();
  const { navigate } = useApp();
  const [discovering, setDiscovering] = useState(false);
  const [candidates, setCandidates] = useState<PairingCandidate[] | null>(null);
  const [draft, setDraft] = useState<PairingDraft | null>(null);

  const discover = async () => {
    setDiscovering(true);
    try {
      const r = await api.discoverPairings({ suite_key: s.suite_key });
      setCandidates(r.candidates);
      if (r.candidates.length === 0) toast.info("未发现中文汉化候选", "可尝试手动绑定汉化链接");
    } catch (e) {
      toast.error("自动搜索汉化失败", e);
    } finally {
      setDiscovering(false);
    }
  };
  const remove = async (id: number) => {
    try {
      await api.deletePairing({ pairing_id: id });
      toast.success("已解除配对");
      onChanged();
    } catch (e) {
      toast.error("解除配对失败", e);
    }
  };

  return (
    <div className="space-y-4 p-4">
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant="primary" icon={<Sparkles className="size-3.5" />} loading={discovering} onClick={discover}>
          自动搜中文汉化
        </Button>
        <Button size="sm" variant="secondary" icon={<Plus className="size-3.5" />} onClick={() => setDraft({ suite_key: s.suite_key, suite_name: s.display_name })}>
          手动绑定
        </Button>
        <Button size="sm" variant="ghost" icon={<Languages className="size-3.5" />} onClick={() => navigate("workshop", { tab: "i18n", suiteKey: s.suite_key })}>
          打开 i18n 词条编辑器
        </Button>
        {(s.missing_zh_keys > 0 || s.changed_en_keys > 0) && (
          <span className="ml-auto text-caption text-warning">
            缺 {s.missing_zh_keys} 键 · 英文变更 {s.changed_en_keys}
          </span>
        )}
      </div>

      {s.translation_pairings.length === 0 ? (
        <div className="rounded-card border border-dashed border-sep-strong bg-canvas px-4 py-6 text-center text-footnote text-ink-3">
          {s.localization_mode === "overlay_translation"
            ? "这是外部覆盖汉化，但尚未绑定汉化来源 —— 本体更新后中文可能被覆盖。建议自动搜索并绑定。"
            : "还没有绑定汉化来源"}
        </div>
      ) : (
        s.translation_pairings.map((p) => {
          const lag = p.latest_version && p.installed_version && p.latest_version !== p.installed_version;
          return (
            <div key={p.id} className="card p-3.5">
              <div className="flex items-start gap-3">
                <div className="flex size-9 shrink-0 items-center justify-center rounded-sm bg-fill-2 text-ink-2">
                  <Languages className="size-4" />
                </div>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-callout font-semibold text-ink" title={p.translation_name}>
                    {p.translation_name}
                  </p>
                  <p className="mt-0.5 flex flex-wrap items-center gap-1.5 text-caption text-ink-3">
                    <SourcePill source={p.source_type} />
                    {TRANSLATION_KIND[p.translation_kind]}
                    <span className="num">#{p.source_id}</span>
                    {p.verified_by_user && <Badge size="xs" tone="accent">已确认</Badge>}
                  </p>
                </div>
                <div className="text-right">
                  <VersionJump from={p.installed_version} to={p.latest_version} tone={lag ? "warning" : "accent"} />
                  <p className="text-caption text-ink-4">更新于 {formatBeijing(p.updated_at)}</p>
                </div>
              </div>
              {p.notes && <p className="mt-2 rounded-sm bg-canvas px-2.5 py-1.5 text-caption text-ink-2">{p.notes}</p>}
              <div className="mt-2.5 flex items-center gap-1.5">
                <Button size="xs" variant="secondary" icon={<ExternalLink className="size-3" />} onClick={() => openExternalUrl(p.translation_url)}>
                  汉化页面
                </Button>
                {p.latest_file_id && p.source_type === "nexus" && (
                  <Button size="xs" variant="tinted" onClick={() => openExternalUrl(`${p.translation_url}?tab=files&file_id=${p.latest_file_id}`)}>
                    直达最新文件
                  </Button>
                )}
                <div className="flex-1" />
                <Button size="xs" variant="danger-ghost" onClick={() => remove(p.id)}>
                  解除配对
                </Button>
              </div>
            </div>
          );
        })
      )}

      {candidates && candidates.length > 0 && (
        <section>
          <h4 className="mb-2 text-footnote font-semibold text-ink-2">发现的中文汉化候选</h4>
          <div className="space-y-1.5">
            {candidates.map((c) => (
              <div key={c.source_type + c.source_id} className="flex items-center gap-3 rounded-card px-3 py-2 bg-fill">
                <span className="num w-10 shrink-0 text-center text-footnote font-semibold text-accent-ink">{Math.round(c.confidence * 100)}%</span>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-footnote font-medium text-ink" title={c.name}>
                    {c.name}
                  </p>
                  <p className="truncate text-caption text-ink-3">
                    {SOURCE_TYPE[c.source_type]} · {c.author} · 👍 {c.endorsements} · {c.match_reason}
                  </p>
                </div>
                <IconButton size="sm" label="打开页面" onClick={() => openExternalUrl(c.url)}>
                  <ExternalLink className="size-3.5" />
                </IconButton>
                <Button size="xs" variant="tinted" onClick={() => setDraft({ suite_key: s.suite_key, suite_name: s.display_name, candidate: c })}>
                  绑定
                </Button>
              </div>
            ))}
          </div>
        </section>
      )}
      {discovering && <Spinner label="正在通过 Nexus GraphQL v2 检索中文候选…" />}
      <PairingModal draft={draft} onClose={() => setDraft(null)} onSaved={onChanged} />
      {s.direct_cn_risk && (
        <div className="flex items-start gap-2 rounded-card bg-fill px-3 py-2.5 text-caption text-ink-2">
          <CircleAlert className="mt-0.5 size-4 shrink-0 text-ink-3" />
          这个模组可能把中文直接写进了原文件（比如 content.json）。这只是扫描时的初步判断：更新时管家会逐个文件核对，真会丢中文才会停下来问你，不用提前担心。
        </div>
      )}
    </div>
  );
}
