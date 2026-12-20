import { PROFILE_SWATCHES } from "../styles/swatches";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Archive,
  ArrowLeft,
  ArrowRight,
  ArrowRightLeft,
  Camera,
  Check,
  ChevronDown,
  ChevronRight,
  CircleAlert,
  Play,
  Columns2,
  Copy,
  Home,
  Layers,
  Map as MapIcon,
  Palette,
  Pencil,
  Plus,
  RotateCcw,
  Save,
  Sparkles,
  Trash2,
  Wand2,
  Wheat,
} from "lucide-react";
import type { ExclusiveCandidate, ExclusiveGroup, ModProfile, ModSuite, SaveGameInfo, SuggestExclusiveRequest } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatBeijing, formatBytes, formatNumber, formatRelative } from "../lib/format";
import { Modal, ModalIcon, useConfirm, useToast } from "../components/overlays";
import { ProfileSwitchDialog } from "../components/ProfileSwitchDialog";
import { ModAvatar } from "../components/ModAvatar";
import { StyleCompareModal } from "../components/StyleCompareModal";
import { SaveGuardDetail, SaveGuardLine, SaveGuardOverview, useSaveGuardStatus } from "../components/SaveGuard";
import { BISECT_SAVE_LAUNCH_HINT, useSaveSafety } from "../components/SaveSafety";
import { Badge, Button, Checkbox, EmptyState, ErrorState, Field, IconButton, Input, LoadingBlock, ProgressBar, SearchBox, Segmented, Select, Spinner, ViewHeader } from "../components/ui";

type Tab = "profiles" | "exclusive" | "saves";

const COLORS = PROFILE_SWATCHES;

export default function ProfilesSavesPage() {
  const { profiles, version } = useApp();
  const [tab, setTab] = useState<Tab>("profiles");
  const [wizard, setWizard] = useState(false);
  // V1.6 Q：从启动体检「去界面美化单选组」跳过来时，滚到那一组并高亮
  const [focusGroup, setFocusGroup] = useState<string | null>(null);
  const groups = useAsync(() => api.listExclusiveGroups(), [version]);
  const saves = useAsync(() => api.listSaves(), [version]);
  const suites = useAsync(() => api.listSuites({ sort: "name" }), [version]);
  const suiteMap = useMemo(() => new Map((suites.data?.items ?? []).map((s) => [s.suite_key, s])), [suites.data]);

  useIntent("profiles", (i) => {
    if (i.tab === "wizard") setWizard(true);
    else if (i.tab === "profiles" || i.tab === "exclusive" || i.tab === "saves") setTab(i.tab);
    setFocusGroup(i.tab === "exclusive" && i.search ? i.search : null);
  });

  const conflicts = (groups.data ?? []).filter((g) => g.conflict_suite_keys.length > 1).length;

  return (
    <>
      <ViewHeader
        title="玩法方案"
        description="不同存档可以用不同的模组组合；农场地图这类只能选一个的，也在这里挑。存档备份也在这儿"
        actions={
          <Button size="sm" variant="primary" icon={<Wand2 className="size-3.5" />} onClick={() => setWizard(true)}>
            新建存档方案向导
          </Button>
        }
      >
        <Segmented
          value={tab}
          onChange={setTab}
          items={[
            { value: "profiles", label: "模组组合", icon: <Layers className="size-3.5" />, count: profiles.length },
            { value: "exclusive", label: "多选一（农场地图等）", icon: <MapIcon className="size-3.5" />, count: conflicts || groups.data?.length, alert: conflicts > 0 },
            { value: "saves", label: "存档与备份", icon: <Archive className="size-3.5" />, count: saves.data?.length },
          ]}
        />
      </ViewHeader>
      {tab === "profiles" && <ProfilesTab saves={saves.data ?? []} onWizard={() => setWizard(true)} />}
      {tab === "exclusive" && (
        <ExclusiveTab groups={groups.data} error={groups.error} reload={groups.reload} suiteMap={suiteMap} allSuites={suites.data?.items ?? []} focusGroup={focusGroup} />
      )}
      {tab === "saves" && <SavesTab saves={saves.data} error={saves.error} reload={saves.reload} />}
      {wizard && <PlaythroughWizard onClose={() => setWizard(false)} groups={groups.data ?? []} saves={saves.data ?? []} suiteMap={suiteMap} />}
    </>
  );
}

// ─────────────────────────── Profiles ───────────────────────────

function ProfilesTab({ saves, onWizard }: { saves: SaveGameInfo[]; onWizard: () => void }) {
  const { profiles, bump } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const [switchTarget, setSwitchTarget] = useState<ModProfile | null>(null);
  const [edit, setEdit] = useState<ModProfile | "new" | null>(null);
  const saveName = (folder: string | null) => saves.find((s) => s.folder_name === folder)?.farm_name ?? folder;

  const recapture = async (p: ModProfile) => {
    const ok = await confirm({ title: `重新快照「${p.name}」？`, message: "将用当前 Mods/ 中全部组件的启停状态覆盖此方案。", confirmText: "重新快照" });
    if (!ok) return;
    try {
      const r = await api.updateProfile({ profile_id: p.id, recapture_current_state: true });
      toast.success("已重新快照当前状态", `${r.enabled_count} 启用 / ${r.disabled_count} 停用`);
      bump();
    } catch (e) {
      toast.error("快照失败", e);
    }
  };
  const cloneP = async (p: ModProfile) => {
    try {
      const r = await api.createProfile({ name: `${p.name}（副本）`, description: p.description, color: p.color, clone_from_profile_id: p.id, bound_save_folder: null });
      toast.success("已克隆方案", r.name);
      bump();
    } catch (e) {
      toast.error("克隆失败", e);
    }
  };
  const del = async (p: ModProfile) => {
    const ok = await confirm({ title: `删除方案「${p.name}」？`, message: "仅删除方案记录，不会删除或改动任何模组文件。", tone: "danger", confirmText: "删除方案" });
    if (!ok) return;
    try {
      const r = await api.deleteProfile({ profile_id: p.id });
      toast.success("已删除方案", r.message ?? undefined);
      bump();
    } catch (e) {
      toast.error("删除失败", e);
    }
  };

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8">
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2 2xl:grid-cols-3">
        {profiles.map((p) => (
          <article key={p.id} className={cx("card lift relative overflow-hidden", p.is_active && "ring-2 ring-accent")}>
            <div className="p-5">
              <div className="flex items-start gap-2">
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="size-2.5 shrink-0 rounded-full" style={{ background: p.color }} aria-hidden />
                    <h3 className="truncate text-title3 font-semibold text-ink" title={p.name}>{p.name}</h3>
                    {p.is_active && (
                      <Badge size="xs" tone="accent">
                        正在使用
                      </Badge>
                    )}
                  </div>
                  <p className="mt-1 line-clamp-2 text-footnote text-ink-3">{p.description || "无备注"}</p>
                </div>
                <IconButton size="sm" label="编辑 / 绑定存档" onClick={() => setEdit(p)}>
                  <Pencil className="size-3.5" />
                </IconButton>
              </div>
              <div className="mt-4 flex items-end gap-6">
                <div>
                  <p className="num text-title2 font-semibold text-ink">{formatNumber(p.enabled_count)}</p>
                  <p className="text-caption text-ink-3" title="一个模组可能包含多个组件文件夹（比如 SVE 有 3 个），这里按组件数统计">启用的组件</p>
                </div>
                <div>
                  <p className="num text-title2 font-semibold text-ink-3">{formatNumber(p.disabled_count)}</p>
                  <p className="text-caption text-ink-3" title="一个模组可能包含多个组件文件夹，这里按组件数统计">停用的组件</p>
                </div>
                <ProgressBar className="mb-2 flex-1" label="启用比例" value={p.enabled_count} max={Math.max(1, p.enabled_count + p.disabled_count)} />
              </div>
              <div className="mt-4 flex flex-wrap items-center gap-1.5 text-footnote">
                {p.bound_save_folder ? (
                  <span className="inline-flex items-center gap-1.5 text-ink-2">
                    <Wheat className="size-3.5 text-ink-3" />
                    绑定存档「{saveName(p.bound_save_folder)}」
                  </span>
                ) : (
                  <span className="text-ink-4">未绑定存档</span>
                )}
                <span className="num ml-auto text-caption text-ink-4">更新于 {formatBeijing(p.updated_at).slice(0, 16)}</span>
              </div>
              <div className="mt-4 flex flex-wrap items-center gap-1.5 border-t border-sep pt-3">
                <Button size="xs" variant={p.is_active ? "secondary" : "primary"} disabled={p.is_active} icon={<ArrowRightLeft className="size-3.5" />} onClick={() => setSwitchTarget(p)}>
                  {p.is_active ? "使用中" : "切换方案"}
                </Button>
                <Button size="xs" variant="ghost" icon={<Camera className="size-3.5" />} onClick={() => recapture(p)}>
                  用现在的状态覆盖
                </Button>
                <Button size="xs" variant="ghost" icon={<Copy className="size-3.5" />} onClick={() => cloneP(p)}>
                  复制一份
                </Button>
                <span className="flex-1" />
                <IconButton size="sm" label="删除方案" disabled={p.is_active} onClick={() => del(p)}>
                  <Trash2 className="size-3.5" />
                </IconButton>
              </div>
            </div>
          </article>
        ))}
        <div className="flex min-h-[200px] flex-col gap-2">
          <button
            type="button"
            onClick={() => setEdit("new")}
            className="press flex flex-1 flex-col items-center justify-center gap-1.5 rounded-card border border-dashed border-sep-strong text-ink-3 transition-colors hover:bg-fill hover:text-ink"
          >
            <Plus className="size-6" />
            <span className="text-callout font-medium">新建方案</span>
            <span className="text-caption">快照当前 Mods/ 启停状态</span>
          </button>
          <button
            type="button"
            onClick={onWizard}
            className="press flex h-14 items-center justify-center gap-2 rounded-card bg-fill text-footnote font-medium text-ink-2 transition-colors hover:bg-fill-2"
          >
            <Wand2 className="size-4" /> 新建存档方案向导（选农场地图 / 美化）
          </button>
        </div>
      </div>
      <ProfileSwitchDialog profile={switchTarget} onClose={() => setSwitchTarget(null)} />
      {edit && <ProfileEditModal profile={edit === "new" ? null : edit} saves={saves} onClose={() => setEdit(null)} />}
    </div>
  );
}

function ColorPicker({ value, onChange }: { value: string; onChange: (c: string) => void }) {
  return (
    <div className="flex flex-wrap gap-1.5">
      {COLORS.map((c) => (
        <button
          key={c}
          type="button"
          aria-label={`颜色 ${c}`}
          onClick={() => onChange(c)}
          className={cx("press flex size-7 items-center justify-center rounded-full ring-offset-2 ring-offset-surface transition-transform hover:scale-105", value === c && "ring-2 ring-ink-3")}
          style={{ background: c }}
        >
          {value === c && <Check className="size-3.5 text-on-media" />}
        </button>
      ))}
    </div>
  );
}

function ProfileEditModal({ profile, saves, onClose }: { profile: ModProfile | null; saves: SaveGameInfo[]; onClose: () => void }) {
  const { bump } = useApp();
  const toast = useToast();
  const [name, setName] = useState(profile?.name ?? "");
  const [desc, setDesc] = useState(profile?.description ?? "");
  const [color, setColor] = useState(profile?.color ?? COLORS[3]);
  const [bound, setBound] = useState(profile?.bound_save_folder ?? "");
  const [saving, setSaving] = useState(false);
  const save = async () => {
    setSaving(true);
    try {
      if (profile) {
        await api.updateProfile({ profile_id: profile.id, name, description: desc, color, bound_save_folder: bound || "" });
        toast.success("已保存方案", name);
      } else {
        await api.createProfile({ name, description: desc, color, bound_save_folder: bound || null, clone_from_profile_id: null });
        toast.success("已新建方案", `${name}（已快照当前启停状态）`);
      }
      bump();
      onClose();
    } catch (e) {
      toast.error("保存方案失败", e);
    } finally {
      setSaving(false);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-md"
      icon={
        <ModalIcon>
          <Layers className="size-4" />
        </ModalIcon>
      }
      title={profile ? "编辑方案 / 绑定存档" : "新建模组组合方案"}
      subtitle={profile ? undefined : "将快照当前 Mods/ 中全部组件的启停状态"}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" disabled={!name.trim()} loading={saving} onClick={save}>
            {profile ? "保存" : "创建方案"}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <Field label="方案名称">
          <Input autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder="例如：SVE + 里村 二周目" />
        </Field>
        <Field label="备注">
          <Input value={desc} onChange={(e) => setDesc(e.target.value)} />
        </Field>
        <Field label="颜色">
          <ColorPicker value={color} onChange={setColor} />
        </Field>
        <Field label="绑定存档" hint="启动 SMAPI 时可自动备份绑定的存档">
          <Select value={bound} onChange={(e) => setBound(e.target.value)}>
            <option value="">不绑定</option>
            {saves.map((s) => (
              <option key={s.folder_name} value={s.folder_name}>
                {s.farm_name}（{s.farmer_name}）· {s.folder_name}
              </option>
            ))}
          </Select>
        </Field>
      </div>
    </Modal>
  );
}

// ─────────────────────────── 互斥单选组 ───────────────────────────

const GROUP_ICON_KEYS = ["map", "sparkles", "home", "palette", "layers"] as const;
type GroupIconKey = (typeof GROUP_ICON_KEYS)[number];

/** 兼容后端 / 旧数据里的图标别名（greenhouse、ui_theme 等），统一映射到 5 个内置图标。 */
const ICON_ALIAS: Record<string, GroupIconKey> = {
  farm: "map",
  farm_map: "map",
  farm_maps: "map",
  greenhouse: "sparkles",
  greenhouses: "sparkles",
  sprout: "sparkles",
  portrait: "sparkles",
  interior: "home",
  farmhouse: "home",
  house: "home",
  building: "home",
  ui: "palette",
  ui_theme: "palette",
  ui_themes: "palette",
  interface: "palette",
  recolor: "palette",
};

function normalizeIcon(icon: string | null | undefined): GroupIconKey {
  const k = (icon ?? "").trim().toLowerCase();
  if ((GROUP_ICON_KEYS as readonly string[]).includes(k)) return k as GroupIconKey;
  return ICON_ALIAS[k] ?? "layers";
}

function groupIcon(icon: string | null | undefined, className = "size-4"): ReactNode {
  switch (normalizeIcon(icon)) {
    case "map":
      return <MapIcon className={className} />;
    case "sparkles":
      return <Sparkles className={className} />;
    case "home":
      return <Home className={className} />;
    case "palette":
      return <Palette className={className} />;
    default:
      return <Layers className={className} />;
  }
}

const ICON_LABEL: Record<GroupIconKey, string> = { map: "地图", sparkles: "温室 / 立绘", home: "室内 / 建筑", palette: "UI / 色调", layers: "通用" };

function ExclusiveTab({
  groups,
  error,
  reload,
  suiteMap,
  allSuites,
  focusGroup,
}: {
  focusGroup?: string | null;
  groups: ExclusiveGroup[] | undefined;
  error: unknown;
  reload: () => void;
  suiteMap: Map<string, ModSuite>;
  allSuites: ModSuite[];
}) {
  const loaded = !!groups;
  useEffect(() => {
    if (!focusGroup || !loaded) return;
    document.querySelector(`[data-group-id="${CSS.escape(focusGroup)}"]`)?.scrollIntoView({ block: "start" });
  }, [focusGroup, loaded]);
  const { bump, gameRunning } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const { selectExclusive } = useSaveSafety();
  const [busy, setBusy] = useState<string | null>(null);
  const [editing, setEditing] = useState<ExclusiveGroup | "new" | null>(null);
  const [suggestOpen, setSuggestOpen] = useState(false);
  const [comparing, setComparing] = useState<ExclusiveGroup | null>(null);

  const select = async (g: ExclusiveGroup, key: string | null) => {
    if (gameRunning) {
      toast.warning("游戏运行中", "请先退出星露谷再切换");
      return;
    }
    setBusy(`${g.id}:${key ?? "none"}`);
    try {
      const r = await selectExclusive(g.id, key);
      if (!r) return;
      const name = key ? suiteMap.get(key)?.display_name : "原版默认";
      toast.success(`「${g.name}」已切换为：${name}`, `启用 ${r.enabled_suite_keys.length} 个 · 停用 ${r.disabled_suite_keys.length} 个（可在后悔药撤销）`);
      bump();
    } catch (e) {
      toast.error("切换失败", e);
    } finally {
      setBusy(null);
    }
  };

  const del = async (g: ExclusiveGroup) => {
    const ok = await confirm({ title: `删除多选一分组「${g.name}」？`, message: "只删除分组规则，不会启用 / 停用任何模组。", tone: "danger", confirmText: "删除" });
    if (!ok) return;
    try {
      await api.deleteExclusiveGroup({ group_id: g.id });
      toast.success("已删除多选一分组");
      reload();
    } catch (e) {
      toast.error("删除失败", e);
    }
  };

  if (error && !groups) return <ErrorState error={error} onRetry={reload} />;
  if (!groups) return <LoadingBlock rows={6} />;
  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8">
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <p className="min-w-0 flex-1 text-footnote text-ink-3">同一存档只能使用一个的 Mod（如农场地图、全局重色调）放进多选一分组，点选即原子化「启用一个 + 停用其余」。</p>
        <Button size="sm" variant="secondary" icon={<Sparkles className="size-3.5" />} onClick={() => setSuggestOpen(true)}>
          自动找出只能选一个的模组
        </Button>
        <Button size="sm" variant="secondary" icon={<Plus className="size-3.5" />} onClick={() => setEditing("new")}>
          新建多选一分组
        </Button>
      </div>
      <div className="space-y-4">
        {groups.length === 0 && <EmptyState icon={<MapIcon className="size-5" />} title="还没有多选一分组" />}
        {groups.map((g) => (
          <section
            key={g.id}
            data-group-id={g.id}
            className={cx("card overflow-hidden", g.id === focusGroup && "ring-2 ring-accent")}
          >
            <div className="flex items-center gap-3 border-b border-sep px-5 py-3.5">
              <span className="flex size-8 items-center justify-center rounded-sm bg-fill-2 text-ink-2">{groupIcon(g.icon)}</span>
              <div className="min-w-0 flex-1">
                <h3 className="flex min-w-0 items-center gap-2 text-title3 font-semibold text-ink">
                  <span className="min-w-0 truncate" title={g.name}>{g.name}</span>
                  {g.is_builtin && <Badge size="xs" className="shrink-0">内置</Badge>}
                  <span className="num shrink-0 whitespace-nowrap text-caption font-normal text-ink-3">{g.member_suite_keys.length} 个选项</span>
                </h3>
                <p className="truncate text-caption text-ink-3" title={g.description}>{g.description}</p>
              </div>
              {g.member_suite_keys.length >= 2 && (
                <Button size="xs" variant="secondary" icon={<Columns2 className="size-3" />} onClick={() => setComparing(g)}>
                  画风并排对比
                </Button>
              )}
              <Button size="xs" variant="secondary" icon={<Plus className="size-3" />} onClick={() => setEditing(g)}>
                管理组成员
              </Button>
              {!g.is_builtin && (
                <IconButton size="sm" label="删除多选一分组" onClick={() => del(g)}>
                  <Trash2 className="size-3.5" />
                </IconButton>
              )}
            </div>
            {g.conflict_suite_keys.length > 1 && (
              <div className="flex items-center gap-2 border-b border-sep bg-danger-soft px-5 py-2 text-footnote text-danger">
                <CircleAlert className="size-4 shrink-0" />
                <b>检测到同时启用了多个「{g.name}」选项，请单选一个！</b>
                <span className="truncate">当前：{g.conflict_suite_keys.map((k) => suiteMap.get(k)?.display_name ?? k).join("、")}</span>
              </div>
            )}
            <div className="grid grid-cols-2 gap-5 p-5 md:grid-cols-3 xl:grid-cols-4 2xl:grid-cols-5" role="radiogroup" aria-label={g.name}>
              {g.allow_none && (
                <OptionCard
                  title="原版默认（全部停用）"
                  subtitle="不使用该组任何模组"
                  active={g.conflict_suite_keys.length === 0 && g.active_suite_key === null}
                  busy={busy === `${g.id}:none`}
                  onClick={() => select(g, null)}
                  cover={
                    <div className="flex size-full items-center justify-center bg-[repeating-linear-gradient(135deg,var(--c-fill)_0_10px,var(--c-canvas)_10px_20px)] text-ink-3">
                      <RotateCcw className="size-7" />
                    </div>
                  }
                />
              )}
              {g.member_suite_keys.map((k) => {
                const s = suiteMap.get(k);
                if (!s) return null;
                const on = s.enabled_state !== "disabled";
                return (
                  <OptionCard
                    key={k}
                    title={s.display_name}
                    subtitle={`v${s.installed_version} · ${s.category}`}
                    active={g.active_suite_key === k}
                    conflict={g.conflict_suite_keys.includes(k)}
                    enabledHint={on}
                    busy={busy === `${g.id}:${k}`}
                    onClick={() => select(g, k)}
                    cover={<ModAvatar suite={s} cover />}
                  />
                );
              })}
            </div>
          </section>
        ))}
      </div>
      {editing && (
        <GroupEditModal group={editing === "new" ? null : editing} allSuites={allSuites} onClose={() => setEditing(null)} onSaved={reload} />
      )}
      {suggestOpen && <SuggestModal groups={groups} onClose={() => setSuggestOpen(false)} onSaved={reload} />}
      {comparing && <StyleCompareModal group={comparing} onClose={() => setComparing(null)} />}
    </div>
  );
}

function OptionCard({
  title,
  subtitle,
  active,
  conflict,
  enabledHint,
  busy,
  onClick,
  cover,
}: {
  title: string;
  subtitle: string;
  active: boolean;
  conflict?: boolean;
  enabledHint?: boolean;
  busy?: boolean;
  onClick: () => void;
  cover: ReactNode;
}) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={active}
      onClick={onClick}
      className="group relative text-left"
    >
      <div className={cx("lift relative aspect-[4/3] overflow-hidden rounded-card bg-fill shadow-card", active ? "ring-2 ring-accent ring-offset-2 ring-offset-surface" : conflict && "ring-2 ring-danger ring-offset-2 ring-offset-surface")}>
        {cover}
        <span
          className={cx(
            "absolute top-2 right-2 flex size-6 items-center justify-center rounded-full border-2 transition-colors",
            active ? "border-on-media bg-accent text-on-accent" : "border-on-media/90 bg-overlay/30",
          )}
        >
          {busy ? <Spinner className="text-on-media" /> : active ? <Check className="size-3.5" /> : null}
        </span>
        {conflict && <span className="absolute top-2 left-2 rounded-xs bg-danger px-1.5 text-caption font-medium text-on-accent">冲突 · 已启用</span>}
      </div>
      <div className="px-0.5 pt-2.5">
        <p className={cx("truncate text-callout font-medium", active ? "text-accent-ink" : "text-ink")} title={title}>{title}</p>
        <p className="truncate text-caption text-ink-3">
          {subtitle}
          {enabledHint && !active && !conflict ? " · 已启用" : ""}
        </p>
      </div>
    </button>
  );
}

function GroupEditModal({ group, allSuites, onClose, onSaved }: { group: ExclusiveGroup | null; allSuites: ModSuite[]; onClose: () => void; onSaved: () => void }) {
  const toast = useToast();
  const [name, setName] = useState(group?.name ?? "");
  const [desc, setDesc] = useState(group?.description ?? "");
  const [icon, setIcon] = useState<GroupIconKey>(normalizeIcon(group?.icon));
  const [allowNone, setAllowNone] = useState(group?.allow_none ?? true);
  const [members, setMembers] = useState<Set<string>>(new Set(group?.member_suite_keys ?? []));
  const [q, setQ] = useState("");
  const [saving, setSaving] = useState(false);
  const shown = allSuites.filter((s) => !q || s.display_name.toLowerCase().includes(q.toLowerCase()) || s.category.includes(q)).slice(0, 200);
  const save = async () => {
    setSaving(true);
    try {
      await api.saveExclusiveGroup({ id: group?.id ?? null, name, description: desc, icon, allow_none: allowNone, member_suite_keys: [...members] });
      toast.success(group ? "已更新多选一分组" : "已新建多选一分组", name);
      onSaved();
      onClose();
    } catch (e) {
      toast.error("保存多选一分组失败", e);
    } finally {
      setSaving(false);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-2xl"
      icon={
        <ModalIcon>
          <Layers className="size-4" />
        </ModalIcon>
      }
      title={group ? `管理多选一分组「${group.name}」` : "新建多选一分组"}
      footer={
        <>
          <span className="mr-auto text-caption text-ink-3">已选 {members.size} 个成员</span>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={saving} disabled={!name.trim()} onClick={save}>
            保存
          </Button>
        </>
      }
    >
      <div className="grid grid-cols-2 gap-3">
        <Field label="组名称">
          <Input value={name} onChange={(e) => setName(e.target.value)} disabled={group?.is_builtin} placeholder="例如：建筑外观风格" />
        </Field>
        <Field label="图标">
          <Segmented
            size="sm"
            value={icon}
            onChange={setIcon}
            items={GROUP_ICON_KEYS.map((k) => ({
              value: k,
              label: (
                <span title={ICON_LABEL[k]} aria-label={ICON_LABEL[k]}>
                  {groupIcon(k)}
                </span>
              ),
            }))}
          />
        </Field>
        <Field label="说明" className="col-span-2">
          <Input value={desc} onChange={(e) => setDesc(e.target.value)} />
        </Field>
        <div className="col-span-2">
          <Checkbox checked={allowNone} onChange={setAllowNone} label="允许「原版默认（全部停用）」选项" />
        </div>
      </div>
      <div className="mt-4">
        <SearchBox value={q} onChange={setQ} placeholder="搜索要加入的模组" />
        <ul className="scroll-thin mt-2 max-h-[300px] divide-y divide-sep overflow-y-auto rounded-card border border-sep">
          {shown.map((s) => (
            <li key={s.suite_key}>
              <label className="flex cursor-pointer items-center gap-2.5 px-3 py-1.5 hover:bg-fill">
                <Checkbox
                  checked={members.has(s.suite_key)}
                  onChange={(v) =>
                    setMembers((m) => {
                      const n = new Set(m);
                      if (v) n.add(s.suite_key);
                      else n.delete(s.suite_key);
                      return n;
                    })
                  }
                />
                <ModAvatar suite={s} size="xs" />
                <span className="min-w-0 flex-1 truncate text-footnote text-ink" title={s.display_name}>{s.display_name}</span>
                <span className="text-caption text-ink-4">{s.category}</span>
              </label>
            </li>
          ))}
        </ul>
      </div>
    </Modal>
  );
}

type PresetKind = SuggestExclusiveRequest["preset_kind"];

/** 7 类 Content Patcher 精准方案：标签 / 新建组时的默认图标 / 匹配已有多选一分组的规则。 */
const PRESETS: { value: PresetKind; label: string; icon: GroupIconKey; ids: string[]; names: RegExp; desc: string }[] = [
  { value: "farm_map", label: "农场地图", icon: "map", ids: ["farm_maps", "builtin_farm_map"], names: /农场地图/, desc: "整张替换 Maps/Farm 的农场地图只能启用一张" },
  { value: "greenhouse", label: "温室地图", icon: "sparkles", ids: ["greenhouses"], names: /温室/, desc: "整张替换 Maps/Greenhouse 的温室地图只能启用一个" },
  { value: "interior", label: "农舍/洞穴/酒窖", icon: "home", ids: ["interiors", "farmhouse_interiors"], names: /农舍|室内|酒窖|洞穴/, desc: "替换农舍、农场洞穴、酒窖室内地图的模组只能启用一个" },
  { value: "ui_theme", label: "UI 美化", icon: "palette", ids: ["ui_themes"], names: /UI\s*美化|界面/i, desc: "替换 LooseSprites/Cursors 等界面贴图的主题只能启用一套" },
  { value: "recolor", label: "重色调", icon: "palette", ids: ["recolors", "group_recolor"], names: /重色调/, desc: "全局地图色调美化包只能启用一个" },
  { value: "portrait", label: "人物立绘", icon: "sparkles", ids: ["portraits"], names: /立绘/, desc: "批量替换 Portraits/* 的立绘包只能启用一套" },
  { value: "building", label: "建筑外观 (CP)", icon: "home", ids: ["buildings"], names: /建筑/, desc: "整图替换 Buildings/* 的 CP 建筑外观包只能启用一套" },
];

const CREATE_NEW = "__create_new__";
const AUTO_PICK = 0.85;

function matchPresetGroup(groups: ExclusiveGroup[], kind: PresetKind): ExclusiveGroup | undefined {
  const p = PRESETS.find((x) => x.value === kind)!;
  return groups.find((g) => p.ids.includes(g.id)) ?? groups.find((g) => p.names.test(g.name));
}

function ConfidenceBadge({ value }: { value: number }) {
  const pct = `${Math.round(value * 100)}%`;
  if (value >= 0.9)
    return (
      <Badge size="xs" tone="accent" title="Content Patcher Action / Target 精准命中">
        强互斥 · <span className="num">{pct}</span>
      </Badge>
    );
  if (value >= 0.8)
    return (
      <Badge size="xs" tone="warning" title="高度疑似互相覆盖，建议加入">
        推荐 · <span className="num">{pct}</span>
      </Badge>
    );
  return (
    <Badge size="xs" tone="neutral" title="仅供参考，请确认后再加入">
      参考 · <span className="num">{pct}</span>
    </Badge>
  );
}

function SuggestModal({ groups, onClose, onSaved }: { groups: ExclusiveGroup[]; onClose: () => void; onSaved: () => void }) {
  const toast = useToast();
  const [kind, setKind] = useState<PresetKind>("farm_map");
  const [cands, setCands] = useState<ExclusiveCandidate[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [target, setTarget] = useState<string>(CREATE_NEW);
  const [saving, setSaving] = useState(false);
  const preset = PRESETS.find((p) => p.value === kind)!;
  const matched = matchPresetGroup(groups, kind);

  useEffect(() => {
    let alive = true;
    setCands(null);
    setPicked(new Set());
    api
      .suggestExclusiveCandidates({ preset_kind: kind })
      .then((r) => {
        if (!alive) return;
        // 保持后端按置信度降序返回的顺序，不在前端重排
        setCands(r);
        setPicked(new Set(r.filter((c) => c.confidence >= AUTO_PICK).map((c) => c.suite_key)));
      })
      .catch((e) => {
        if (!alive) return;
        setCands([]);
        toast.error("智能识别失败", e);
      });
    return () => {
      alive = false;
    };
  }, [kind, toast]);

  // 切换分类时自动预选对应的已有多选一分组；没有则默认「一键新建」
  useEffect(() => {
    setTarget(matched?.id ?? CREATE_NEW);
  }, [kind, matched?.id]);

  const targetGroup = target === CREATE_NEW ? undefined : groups.find((g) => g.id === target);
  const existing = new Set(targetGroup?.member_suite_keys ?? []);
  const added = [...picked].filter((k) => !existing.has(k)).length;

  const save = async () => {
    setSaving(true);
    try {
      const g = targetGroup;
      await api.saveExclusiveGroup({
        id: g?.id ?? null,
        name: g?.name ?? preset.label,
        description: g?.description ?? preset.desc,
        icon: g?.icon ?? preset.icon,
        allow_none: g?.allow_none ?? true,
        member_suite_keys: [...new Set([...(g?.member_suite_keys ?? []), ...picked])],
      });
      toast.success(g ? `已加入 ${added} 个候选到「${g.name}」` : `已新建「${preset.label}」多选一分组`, g ? undefined : `包含 ${picked.size} 个成员`);
      onSaved();
      onClose();
    } catch (e) {
      toast.error("保存失败", e);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-3xl"
      icon={
        <ModalIcon tone="warning">
          <Sparkles className="size-4" />
        </ModalIcon>
      }
      title="智能识别只能选一个的模组"
      subtitle="基于 Content Patcher 真实 Action / Target 精准解析，已自动排除 FTM 等前置框架、纯汉化包与 AT 不冲突贴图包"
      footer={
        <>
          <Select
            aria-label="目标多选一分组"
            className="mr-auto h-8 w-[300px] max-w-[45%] text-caption"
            value={target}
            onChange={(e) => setTarget(e.target.value)}
          >
            <option value={CREATE_NEW}>+ 新建「{preset.label}」多选一分组并加入</option>
            {groups.map((g) => (
              <option key={g.id} value={g.id}>
                加入「{g.name}」{g.id === matched?.id ? "（推荐）" : ""}
              </option>
            ))}
          </Select>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={saving} disabled={picked.size === 0 || (!!targetGroup && added === 0)} onClick={save}>
            {targetGroup ? `加入 ${added} 个` : `新建并加入 ${picked.size} 个`}
          </Button>
        </>
      }
    >
      <Segmented
        size="sm"
        className="flex w-full flex-wrap"
        value={kind}
        onChange={setKind}
        items={PRESETS.map((p) => ({
          value: p.value,
          label: (
            <span className="inline-flex items-center gap-1.5">
              {groupIcon(p.icon, "size-3.5")}
              {p.label}
            </span>
          ),
        }))}
      />
      <div className="mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-caption text-ink-3">
        <span>
          {matched ? (
            <>
              已自动匹配多选一分组 <b className="text-ink">「{matched.name}」</b>
            </>
          ) : (
            <>
              尚无「{preset.label}」多选一分组，确认后将<b className="text-ink">一键新建</b>
            </>
          )}
        </span>
        <span className="ml-auto inline-flex items-center gap-1.5">
          置信度 ≥ {Math.round(AUTO_PICK * 100)}% 自动勾选 ·
          <ConfidenceBadge value={0.95} />
          <ConfidenceBadge value={0.85} />
          <ConfidenceBadge value={0.7} />
        </span>
      </div>
      <div className="mt-3">
        {!cands ? (
          <div className="py-10">
            <Spinner label="正在解析 Content Patcher 补丁…" />
          </div>
        ) : cands.length === 0 ? (
          <EmptyState
            icon={groupIcon(preset.icon, "size-5")}
            title="未检测到此类互相覆盖的 Mod（AT 贴图包与功能前置已自动排除）"
            description={`当前模组库中没有整图替换「${preset.label}」相关资源的 Content Patcher 包。`}
          />
        ) : (
          <ul className="space-y-1.5">
            {cands.map((c) => {
              const inGroup = existing.has(c.suite_key);
              return (
                <li key={c.suite_key}>
                  <label className="flex cursor-pointer items-center gap-3 rounded-sm px-3 py-2 bg-fill">
                    <Checkbox
                      checked={picked.has(c.suite_key)}
                      onChange={(v) =>
                        setPicked((p) => {
                          const n = new Set(p);
                          if (v) n.add(c.suite_key);
                          else n.delete(c.suite_key);
                          return n;
                        })
                      }
                    />
                    <ModAvatar suite={c} size="sm" />
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center gap-1.5">
                        <span className="truncate text-footnote font-semibold text-ink" title={c.display_name}>{c.display_name}</span>
                        {inGroup && (
                          <Badge size="xs" tone="accent">
                            已在组内
                          </Badge>
                        )}
                      </span>
                      <span className="block truncate text-caption text-ink-3" title={c.reason}>
                        {c.category} · {c.reason}
                      </span>
                    </span>
                    <ConfidenceBadge value={c.confidence} />
                  </label>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </Modal>
  );
}

// ─────────────────────────── 建档向导 ───────────────────────────

function PlaythroughWizard({ onClose, groups, saves, suiteMap }: { onClose: () => void; groups: ExclusiveGroup[]; saves: SaveGameInfo[]; suiteMap: Map<string, ModSuite> }) {
  const { profiles, bump } = useApp();
  const toast = useToast();
  const [step, setStep] = useState<1 | 2>(1);
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLORS[3]);
  const [desc, setDesc] = useState("");
  const [base, setBase] = useState<string>("");
  const [bound, setBound] = useState("");
  const [sel, setSel] = useState<Record<string, string | null>>(() => Object.fromEntries(groups.map((g) => [g.id, g.active_suite_key ?? (g.allow_none ? null : g.member_suite_keys[0] ?? null)])));
  const [activate, setActivate] = useState(true);
  const [saving, setSaving] = useState(false);
  const usable = groups.filter((g) => g.member_suite_keys.length > 0);

  const finish = async () => {
    setSaving(true);
    try {
      const r = await api.createPlaythroughProfile({
        name: name.trim(),
        description: desc,
        color,
        bound_save_folder: bound || null,
        clone_from_profile_id: base || null,
        exclusive_selections: Object.fromEntries(usable.map((g) => [g.id, sel[g.id] ?? null])),
        activate_now: activate,
      });
      toast.success(
        `已创建存档方案「${r.profile.name}」`,
        r.switch_report ? `已切换：+${r.switch_report.enabled_count} 启用 / -${r.switch_report.disabled_count} 停用` : `${r.profile.enabled_count} 个组件启用`,
      );
      bump();
      onClose();
    } catch (e) {
      toast.error("创建方案失败", e);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-4xl"
      icon={
        <ModalIcon tone="warning">
          <Wand2 className="size-4" />
        </ModalIcon>
      }
      title="新建存档方案向导"
      subtitle={step === 1 ? "第 1 步 / 共 2 步 · 方案信息" : "第 2 步 / 共 2 步 · 为本存档选择多选一选项"}
      footer={
        step === 1 ? (
          <>
            <Button variant="ghost" onClick={onClose}>
              取消
            </Button>
            <Button variant="primary" disabled={!name.trim()} iconRight={<ArrowRight className="size-4" />} onClick={() => setStep(2)}>
              下一步：选择农场地图 / 美化
            </Button>
          </>
        ) : (
          <>
            <Button variant="ghost" icon={<ArrowLeft className="size-4" />} onClick={() => setStep(1)} className="mr-auto">
              上一步
            </Button>
            <Checkbox checked={activate} onChange={setActivate} label="创建后立即切换到此方案" />
            <Button variant="primary" loading={saving} icon={<Save className="size-4" />} onClick={finish}>
              完成创建
            </Button>
          </>
        )
      }
    >
      <div className="mb-4 flex items-center gap-2">
        {[1, 2].map((n) => (
          <div key={n} className="flex flex-1 items-center gap-2">
            <span className={cx("num flex size-6 items-center justify-center rounded-full text-caption font-semibold", step >= n ? "bg-accent text-on-accent" : "bg-fill text-ink-3")}>{n}</span>
            <span className={cx("text-footnote", step === n ? "font-semibold text-ink" : "text-ink-3")}>{n === 1 ? "方案信息" : "多选一选项"}</span>
            {n === 1 && <span className={cx("h-0.5 flex-1 rounded-xs", step > 1 ? "bg-accent" : "bg-fill-2")} />}
          </div>
        ))}
      </div>
      {step === 1 ? (
        <div className="grid grid-cols-2 gap-3">
          <Field label="方案名称" className="col-span-2">
            <Input autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder="例如：边境农场 · SVE 全扩展二周目" />
          </Field>
          <Field label="颜色">
            <ColorPicker value={color} onChange={setColor} />
          </Field>
          <Field label="备注">
            <Input value={desc} onChange={(e) => setDesc(e.target.value)} />
          </Field>
          <Field label="继承基础方案" hint="新方案以此为起点，再应用下一步的互斥选择">
            <Select value={base} onChange={(e) => setBase(e.target.value)}>
              <option value="">当前 Mods/ 启停状态</option>
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="绑定存档（可选）" hint="新开档可先不绑定，进游戏建档后再绑定">
            <Select value={bound} onChange={(e) => setBound(e.target.value)}>
              <option value="">暂不绑定</option>
              {saves.map((s) => (
                <option key={s.folder_name} value={s.folder_name}>
                  {s.farm_name}（{s.farmer_name}）
                </option>
              ))}
            </Select>
          </Field>
        </div>
      ) : usable.length === 0 ? (
        <EmptyState title="还没有配置多选一分组" description="可直接完成创建，或稍后在「互斥单选组」中添加农场地图等分组" />
      ) : (
        <div className="space-y-5">
          {usable.map((g) => (
            <section key={g.id}>
              <h4 className="mb-2 flex min-w-0 items-center gap-2 text-callout font-semibold text-ink">
                <span className="shrink-0 text-accent-ink">{groupIcon(g.icon)}</span>
                <span className="min-w-0 truncate" title={`请选择本存档使用的${g.name}`}>请选择本存档使用的{g.name}</span>
                {g.conflict_suite_keys.length > 1 && <Badge size="xs" tone="danger" className="shrink-0">当前存在冲突</Badge>}
              </h4>
              <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
                {g.allow_none && (
                  <OptionCard
                    title="原版默认"
                    subtitle="不使用该组模组"
                    active={sel[g.id] === null}
                    onClick={() => setSel((s) => ({ ...s, [g.id]: null }))}
                    cover={
                      <div className="flex size-full items-center justify-center bg-[repeating-linear-gradient(135deg,var(--c-fill)_0_10px,var(--c-canvas)_10px_20px)] text-ink-3">
                        <RotateCcw className="size-7" />
                      </div>
                    }
                  />
                )}
                {g.member_suite_keys.map((k) => {
                  const s = suiteMap.get(k);
                  if (!s) return null;
                  return (
                    <OptionCard
                      key={k}
                      title={s.display_name}
                      subtitle={`v${s.installed_version}`}
                      active={sel[g.id] === k}
                      onClick={() => setSel((x) => ({ ...x, [g.id]: k }))}
                      cover={<ModAvatar suite={s} cover />}
                    />
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      )}
    </Modal>
  );
}

// ─────────────────────────── 存档 ───────────────────────────

const SEASONS = ["春", "夏", "秋", "冬"];
function gameDate(days: number | null): string {
  if (days == null) return "—";
  const d = Math.max(0, days - 1);
  const year = Math.floor(d / 112) + 1;
  const season = SEASONS[Math.floor((d % 112) / 28)];
  const day = (d % 28) + 1;
  return `第 ${year} 年 ${season} ${day} 日`;
}

function SavesTab({ saves, error, reload }: { saves: SaveGameInfo[] | undefined; error: unknown; reload: () => void }) {
  const { profiles } = useApp();
  // V1.6 R：进存档保护的整体状态和每个存档的保护状态
  const guard = useSaveGuardStatus();
  const [detail, setDetail] = useState<SaveGameInfo | null>(null);
  if (error && !saves) return <ErrorState error={error} onRetry={reload} />;
  if (!saves) return <LoadingBlock rows={4} />;
  return (
    <div className="scroll-thin min-h-0 flex-1 space-y-4 overflow-y-auto px-8 pt-1 pb-8">
      <SaveGuardOverview status={guard} />
      {saves.length === 0 ? (
        <EmptyState icon={<Archive className="size-5" />} title="没有检测到星露谷存档" description="请在设置中确认 Saves 目录" />
      ) : (
        saves.map((s) => (
          <SaveCard
            key={s.folder_name}
            save={s}
            profiles={profiles}
            bisect={!!guard.data?.bisect_active}
            guard={<SaveGuardLine summary={guard.data?.saves.find((x) => x.save_folder === s.folder_name)} guardReady={!!guard.data?.guard_ready} onOpen={() => setDetail(s)} />}
          />
        ))
      )}
      {detail && <SaveGuardDetail saveFolder={detail.folder_name} farmName={detail.farm_name} onClose={() => setDetail(null)} />}
    </div>
  );
}

function SaveCard({ save: s, profiles, bisect, guard }: { save: SaveGameInfo; profiles: ModProfile[]; bisect?: boolean; guard?: ReactNode }) {
  const { version, bump, gameRunning } = useApp();
  const { startFromSave, launching, launchingSave, bisectActive } = useSaveSafety();
  // 闪退排查中后端会拒绝按存档切方案启动：这里先禁用，普通「开始游戏」和排查页的启动不受影响
  const bisecting = bisect || bisectActive;
  const playing = gameRunning;
  const toast = useToast();
  const confirm = useConfirm();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const backups = useAsync(() => (open ? api.listSaveBackups({ save_folder: s.folder_name }) : Promise.resolve([])), [open, version, s.folder_name]);

  const backup = async () => {
    setBusy(true);
    try {
      const r = await api.backupSave({ save_folder: s.folder_name, label: "手动备份" });
      toast.success("存档已备份", `${r.farm_name} · ${formatBytes(r.size_bytes)}`);
      bump();
    } catch (e) {
      toast.error("备份失败", e);
    } finally {
      setBusy(false);
    }
  };
  const restore = async (id: string, label: string, at: string) => {
    const ok = await confirm({
      title: `还原「${s.farm_name}」到此备份？`,
      tone: "danger",
      confirmText: "还原此备份",
      message: (
        <div className="space-y-1.5">
          <p>
            备份：<b>{label}</b>（{formatBeijing(at)}）
          </p>
          <p>还原前会先自动备份当前存档，可随时再还原回来。游戏运行中将被拒绝。</p>
        </div>
      ),
      acknowledge: "我已退出游戏，并确认用此备份覆盖当前存档",
    });
    if (!ok) return;
    try {
      const r = await api.restoreSaveBackup({ backup_id: id });
      toast.success("存档已还原", r.message ?? undefined);
      bump();
    } catch (e) {
      toast.error("还原失败", e);
    }
  };

  return (
    <article className="card overflow-hidden">
      <div className="flex items-center gap-4 px-5 py-4">
        <div className="flex size-11 shrink-0 items-center justify-center rounded-ctl bg-fill-2 text-ink-2">
          <Wheat className="size-5" />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-baseline gap-2">
            <h3 className="min-w-0 shrink truncate text-title3 font-semibold text-ink" title={s.farm_name}>
              {s.farm_name}
            </h3>
            <span className="max-w-[40%] shrink-0 truncate text-footnote text-ink-2" title={s.farmer_name}>
              · {s.farmer_name}
            </span>
            <span className="num min-w-16 shrink truncate text-caption text-ink-4" title={s.folder_name}>
              {s.folder_name}
            </span>
          </div>
          <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-caption text-ink-3">
            <span>
              {gameDate(s.days_played)}（已玩 <span className="num">{s.days_played ?? "—"}</span> 天）
            </span>
            <span className="num">v{s.game_version ?? "?"}</span>
            <span className="num">{formatBytes(s.size_bytes)}</span>
            <span>
              最后游玩 <span className="num">{formatBeijing(s.last_played_at)}</span>
              <span className="whitespace-nowrap">（{formatRelative(s.last_played_at)}）</span>
            </span>
          </div>
          <div className="mt-1.5 flex flex-wrap gap-1.5">
            {s.bound_profile_ids.length === 0 ? (
              <span className="text-caption text-ink-4">未绑定方案</span>
            ) : (
              s.bound_profile_ids.map((id, i) => {
                const p = profiles.find((x) => x.id === id);
                const name = p?.name ?? s.bound_profile_names?.[i] ?? "已删除的方案";
                return (
                  <span key={id} className="inline-flex max-w-full min-w-0 items-center gap-1.5 text-caption text-ink-2" title={name}>
                    <span className="size-2 shrink-0 rounded-full" style={{ background: p?.color ?? "var(--c-ink-4)" }} />
                    <span className="truncate">{name}</span>
                  </span>
                );
              })
            )}
          </div>
        </div>
        {/* V1.5 F3：用这个存档绑定的方案开始游戏 */}
        <Button
          size="sm"
          variant="primary"
          icon={<Play className="size-3.5 fill-current" />}
          loading={launchingSave === s.folder_name}
          disabled={playing || launching || bisecting}
          title={playing ? "游戏正在运行" : bisecting ? BISECT_SAVE_LAUNCH_HINT : s.bound_profile_ids.length === 0 ? "这个存档没绑定方案，会按现在的模组开始游戏" : s.bound_profile_ids.length > 1 ? "这个存档绑定了多套方案，开始前会让你选一套" : "会先换成这个存档绑定的方案，再开始游戏"}
          onClick={() => startFromSave(s)}
          data-testid="save-play"
        >
          用这个存档的方案开始游戏
        </Button>
        <Button size="sm" variant="secondary" icon={<Archive className="size-3.5" />} loading={busy} onClick={backup}>
          立即备份
        </Button>
        <Button size="sm" variant="ghost" icon={open ? <ChevronDown className="size-3.5" /> : <ChevronRight className="size-3.5" />} onClick={() => setOpen((v) => !v)}>
          备份历史 <span className="num">{s.backup_count}</span>
        </Button>
      </div>
      {guard}
      {open && (
        <div className="border-t border-sep">
          {!backups.data ? (
            <Spinner className="px-5 py-3" label="读取备份…" />
          ) : backups.data.length === 0 ? (
            <p className="px-5 py-3 text-footnote text-ink-3">还没有备份</p>
          ) : (
            <ul>
              {backups.data.map((b) => (
                <li key={b.backup_id} className="relative flex items-center gap-3 px-5 py-2.5 after:absolute after:right-5 after:bottom-0 after:left-12 after:h-px after:bg-sep last:after:hidden">
                  <Archive className="size-4 shrink-0 text-ink-3" />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-footnote font-medium text-ink" title={b.label}>
                      {b.label}
                    </p>
                    <p className="num truncate text-caption text-ink-4" title={b.archive_path}>
                      {formatBeijing(b.created_at)} · {formatBytes(b.size_bytes)} · {b.archive_path}
                    </p>
                  </div>
                  <Button size="xs" variant="danger-ghost" icon={<RotateCcw className="size-3" />} disabled={gameRunning} onClick={() => restore(b.backup_id, b.label, b.created_at)}>
                    还原此备份
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </article>
  );
}
