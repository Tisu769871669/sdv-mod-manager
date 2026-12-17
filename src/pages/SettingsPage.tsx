import { setAppearance, useAppearance, type ModePref, type SeasonPref } from "../next/theme";
import { useEffect, useState, type ReactNode } from "react";
import {
  BookText,
  CircleArrowUp,
  Check,
  Bot,
  Crown,
  Eye,
  EyeOff,
  FolderOpen,
  FolderSearch,
  HardDrive,
  Images,
  KeyRound,
  Languages,
  Link2,
  Radar,
  Save,
  SlidersHorizontal,
  TriangleAlert,
  Undo2,
  X,
  Palette,
} from "lucide-react";
import type { DetectedPaths, I18nStrategy, SettingsPublic, UpdateSettingsRequest } from "../lib/ipc-types";
import { api, isTauriRuntime, pickDirectory } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { I18N_STRATEGY } from "../lib/labels";
import { useToast } from "../components/overlays";
import { avatarStore } from "../components/ModAvatar";
import { engineStatusText, useSummaryBatch } from "../components/SummaryTools";
import { AppUpdateCard } from "../components/AppUpdate";
import { Badge, Button, ErrorState, Field, Input, LoadingBlock, Segmented, Select, Switch, ViewHeader } from "../components/ui";

type SecretKey = "nexus_api_key" | "github_token" | "llm_api_key";
type SecretState = { mode: "keep" | "set" | "clear"; value: string };
type Draft = Partial<Omit<SettingsPublic, "has_nexus_api_key" | "has_github_token" | "has_llm_api_key" | "nexus_account_mode">>;

export default function SettingsPage() {
  const { settings, setSettings, overview, bump } = useApp();
  const toast = useToast();
  const [draft, setDraft] = useState<Draft>({});
  const [secrets, setSecrets] = useState<Record<SecretKey, SecretState>>({
    nexus_api_key: { mode: "keep", value: "" },
    github_token: { mode: "keep", value: "" },
    llm_api_key: { mode: "keep", value: "" },
  });
  const [saving, setSaving] = useState(false);
  const [detecting, setDetecting] = useState(false);
  const [detected, setDetected] = useState<DetectedPaths | null>(null);
  const [nxmBusy, setNxmBusy] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [loadErr, setLoadErr] = useState<unknown>(null);
  const summaryBatch = useSummaryBatch();

  useEffect(() => {
    if (!settings) api.getSettings().then(setSettings).catch(setLoadErr);
  }, [settings, setSettings]);

  if (loadErr && !settings) return <ErrorState error={loadErr} onRetry={() => setLoadErr(null)} />;
  if (!settings) return <LoadingBlock rows={8} />;

  const v = <K extends keyof Draft>(k: K): NonNullable<Draft[K]> => (k in draft ? draft[k] : settings[k]) as NonNullable<Draft[K]>;
  const set = <K extends keyof Draft>(k: K, val: Draft[K]) =>
    setDraft((d) => {
      const n = { ...d, [k]: val };
      if (settings[k] === val) delete n[k];
      return n;
    });
  const secretDirty = Object.values(secrets).some((s) => s.mode !== "keep" && (s.mode === "clear" || s.value.trim()));
  const dirty = Object.keys(draft).length > 0 || secretDirty;

  const save = async () => {
    setSaving(true);
    const payload: UpdateSettingsRequest = { ...draft };
    for (const k of Object.keys(secrets) as SecretKey[]) {
      const s = secrets[k];
      payload[k] = s.mode === "clear" ? "" : s.mode === "set" && s.value.trim() ? s.value.trim() : null;
    }
    try {
      const r = await api.updateSettings(payload);
      setSettings(r);
      setDraft({});
      setSecrets({ nexus_api_key: { mode: "keep", value: "" }, github_token: { mode: "keep", value: "" }, llm_api_key: { mode: "keep", value: "" } });
      toast.success("设置已保存到 ./data/settings.json", payload.nexus_api_key ? `Nexus 账户：${r.nexus_account_mode === "premium" ? "Premium" : "免费账户"}` : undefined);
      bump();
    } catch (e) {
      toast.error("保存设置失败", e);
    } finally {
      setSaving(false);
    }
  };

  const detect = async () => {
    setDetecting(true);
    try {
      const d = await api.detectGamePaths();
      setDetected(d);
      if (d.game_dir) set("game_dir", d.game_dir);
      if (d.mods_dir) set("mods_dir", d.mods_dir);
      if (d.saves_dir) set("saves_dir", d.saves_dir);
      if (d.seven_zip_path) set("seven_zip_path", d.seven_zip_path);
      toast.success("自动探测完成", `星露谷 ${d.game_version ?? "?"} · SMAPI ${d.smapi_version ?? "未安装"}，请确认后保存`);
    } catch (e) {
      toast.error("自动探测失败", e);
    } finally {
      setDetecting(false);
    }
  };

  const browse = async (k: "game_dir" | "mods_dir" | "saves_dir" | "downloads_dir", title: string) => {
    const p = await pickDirectory(title);
    if (p) set(k, p);
    else if (!isTauriRuntime()) toast.info("浏览器预览模式", "原生目录选择器仅在桌面版可用，可直接编辑路径");
  };

  const openData = async () => {
    try {
      const r = await api.openPathInExplorer({ path: overview?.portable_data_dir ?? "./data" });
      if (!isTauriRuntime() && r.message) toast.info("资源管理器", r.message);
    } catch (e) {
      toast.error("打开失败", e);
    }
  };

  const toggleNxm = async (on: boolean) => {
    setNxmBusy(true);
    try {
      const r = on ? await api.registerNxmProtocol() : await api.unregisterNxmProtocol();
      toast.success(r.registered ? "已注册 nxm:// 协议" : "已卸载 nxm:// 协议", r.message);
      bump();
    } catch (e) {
      toast.error("nxm:// 协议操作失败", e);
    } finally {
      setNxmBusy(false);
    }
  };

  const syncCovers = async () => {
    setSyncing(true);
    try {
      const r = await api.syncNexusThumbnails({ suite_keys: null, download_local_cache: true });
      avatarStore.invalidateAll();
      toast.success("Nexus 封面图同步完成", `新增 ${r.fetched_urls} 个链接 · 缓存 ${r.downloaded_files} 张 · 失败 ${r.failed}`);
      bump();
    } catch (e) {
      toast.error("同步封面失败", e);
    } finally {
      setSyncing(false);
    }
  };

  const secretProps = (k: SecretKey) => ({
    state: secrets[k],
    onChange: (s: SecretState) => setSecrets((x) => ({ ...x, [k]: s })),
  });

  return (
    <>
      <ViewHeader
        title="设置"
        description="所有设置都存在软件旁边的 data 文件夹里，拷走软件文件夹就能带走全部设置"
        actions={
          <>
            {dirty && (
              <Button size="sm" variant="ghost" icon={<Undo2 className="size-3.5" />} onClick={() => {
                setDraft({});
                setSecrets({ nexus_api_key: { mode: "keep", value: "" }, github_token: { mode: "keep", value: "" }, llm_api_key: { mode: "keep", value: "" } });
              }}>
                放弃修改
              </Button>
            )}
            <Button size="sm" variant="primary" icon={<Save className="size-3.5" />} disabled={!dirty} loading={saving} onClick={save}>
              保存设置
            </Button>
          </>
        }
      />
      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-10">
        <div className="mx-auto max-w-[1100px] space-y-8">
          {/* 外观 */}
          <AppearanceSection />

          {/* 便携数据 */}
          <div className="flex flex-wrap items-center gap-4 rounded-card bg-fill px-5 py-4">
            <div className="flex size-10 items-center justify-center rounded-ctl bg-fill-2 text-ink-2">
              <HardDrive className="size-5" />
            </div>
            <div className="min-w-0 flex-1">
              <p className="text-callout font-medium text-ink">绿色便携版：所有数据都在软件旁边的 data 文件夹</p>
              <p className="mt-0.5 text-footnote text-ink-2">设置、备份、回收站、下载的压缩包都在里面；不往系统盘里乱写东西。</p>
              <details className="mt-1 text-caption text-ink-3">
                <summary className="cursor-pointer select-none">查看详细位置</summary>
                <p className="num mt-1 break-all">{overview?.portable_data_dir ?? "./data/"}</p>
                <p>settings.json · manager.db · staging/ · backups/ · vault/ · trash/ · save_backups/</p>
              </details>
            </div>
            <Button variant="secondary" icon={<FolderOpen className="size-4" />} onClick={openData}>
              打开 data 文件夹
            </Button>
          </div>

          {/* 路径 */}
          <Section
            icon={<FolderSearch className="size-4" />}
            title="游戏和模组文件夹"
            actions={
              <Button size="sm" variant="secondary" icon={<Radar className="size-3.5" />} loading={detecting} onClick={detect}>
                一键自动探测
              </Button>
            }
          >
            {detected?.stardrop_path_mismatch.detected && (
              <div className="mb-3 flex items-start gap-2 rounded-sm bg-warning-soft px-3 py-2 text-caption text-warning">
                <TriangleAlert className="mt-0.5 size-4 shrink-0" />
                <span>
                  检测到 Stardrop 使用另一套模组 目录：<code className="num">{detected.stardrop_path_mismatch.stardrop_path}</code>。本管理器只管理
                  <code className="num"> {detected.stardrop_path_mismatch.active_path}</code>
                </span>
              </div>
            )}
            <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
              <PathField label="游戏文件夹" value={v("game_dir")} changed={"game_dir" in draft} onChange={(x) => set("game_dir", x)} onBrowse={() => browse("game_dir", "选择 Stardew Valley 游戏目录")} />
              <PathField label="模组文件夹（Mods）" value={v("mods_dir")} changed={"mods_dir" in draft} onChange={(x) => set("mods_dir", x)} onBrowse={() => browse("mods_dir", "选择模组 目录")} />
              <PathField label="存档文件夹（Saves）" value={v("saves_dir")} changed={"saves_dir" in draft} onChange={(x) => set("saves_dir", x)} onBrowse={() => browse("saves_dir", "选择 Saves 目录")} />
              <PathField
                label="浏览器下载文件夹"
                value={v("downloads_dir")}
                changed={"downloads_dir" in draft}
                onChange={(x) => set("downloads_dir", x)}
                onBrowse={() => browse("downloads_dir", "选择下载目录")}
                extra={
                  <label className="flex shrink-0 items-center gap-1.5 text-caption text-ink-3">
                    自动监听
                    <Switch size="sm" checked={v("watch_downloads")} onChange={(x) => set("watch_downloads", x)} />
                  </label>
                }
              />
              <PathField label="7-Zip 程序位置（用来解压 .7z / .rar）" value={v("seven_zip_path")} changed={"seven_zip_path" in draft} onChange={(x) => set("seven_zip_path", x)} />
            </div>
          </Section>

          {/* 凭据 */}
          <Section icon={<KeyRound className="size-4" />} title="账号与密钥（只存在本机 data 文件夹，不显示明文）">
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              <SecretField
                label="N 网 API Key"
                saved={settings.has_nexus_api_key}
                hint="用来检查更新、找汉化、拉封面；会员还能直接下载。在 N 网「账号 → API Keys」页面获取"
                badge={
                  settings.has_nexus_api_key ? (
                    settings.nexus_account_mode === "premium" ? (
                      <Badge size="xs" tone="warning" icon={<Crown className="size-3" />}>
                        Premium
                      </Badge>
                    ) : (
                      <Badge size="xs" tone="neutral">
                        Free · 走 nxm://
                      </Badge>
                    )
                  ) : null
                }
                {...secretProps("nexus_api_key")}
              />
              <SecretField label="GitHub Token（可不填）" saved={settings.has_github_token} hint="模组很多时，填了能避免 GitHub 查更新被限速" {...secretProps("github_token")} />
            </div>
            <div className="mt-4 rounded-card p-3.5 bg-fill">
              <p className="mb-2.5 flex items-center gap-1.5 text-footnote font-medium text-ink">
                <Bot className="size-4 text-ink-3" /> 机翻引擎
              </p>
              <div className="grid grid-cols-1 gap-3 lg:grid-cols-3">
                <Field label="AI 翻译服务地址（OpenAI 兼容，如 DeepSeek）">
                  <Input mono modified={"llm_base_url" in draft} value={v("llm_base_url")} onChange={(e) => set("llm_base_url", e.target.value)} />
                </Field>
                <Field label="AI 模型名">
                  <Input mono modified={"llm_model" in draft} value={v("llm_model")} onChange={(e) => set("llm_model", e.target.value)} />
                </Field>
                <SecretField label="AI 翻译 API Key" saved={settings.has_llm_api_key} compact {...secretProps("llm_api_key")} />
                <Field label="本机 AI（Ollama）地址">
                  <Input mono modified={"ollama_base_url" in draft} value={v("ollama_base_url")} onChange={(e) => set("ollama_base_url", e.target.value)} />
                </Field>
                <Field label="本机 AI 模型名">
                  <Input mono modified={"ollama_model" in draft} value={v("ollama_model")} onChange={(e) => set("ollama_model", e.target.value)} />
                </Field>
              </div>
            </div>
          </Section>

          {/* 默认行为 */}
          <Section icon={<SlidersHorizontal className="size-4" />} title="安装与启动">
            <div className="grid grid-cols-1 gap-x-6 gap-y-3 lg:grid-cols-2">
              <Field label="更新模组时，汉化怎么处理" hint={I18N_STRATEGY[v("default_i18n_strategy") as I18nStrategy].hint}>
                <Select modified={"default_i18n_strategy" in draft} value={v("default_i18n_strategy")} onChange={(e) => set("default_i18n_strategy", e.target.value as I18nStrategy)}>
                  {(Object.keys(I18N_STRATEGY) as I18nStrategy[]).map((k) => (
                    <option key={k} value={k}>
                      {I18N_STRATEGY[k].label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="新模组默认放进哪个分类">
                <Select modified={"default_new_mod_category" in draft} value={v("default_new_mod_category")} onChange={(e) => set("default_new_mod_category", e.target.value)}>
                  {(overview?.categories ?? []).map((c) => (
                    <option key={c.name} value={c.name}>
                      {c.name}
                    </option>
                  ))}
                  {!overview?.categories.some((c) => c.name === v("default_new_mod_category")) && <option value={v("default_new_mod_category")}>{v("default_new_mod_category")}</option>}
                </Select>
              </Field>
              <ToggleRow label="更新时保留我改过的模组设置" desc="更新模组时，不会把你调过的设置重置掉" checked={v("preserve_config_json")} onChange={(x) => set("preserve_config_json", x)} />
              <ToggleRow label="开玩前自动备份存档" desc="备份到 data 文件夹，随时能在「玩法方案 → 存档」里还原" checked={v("auto_backup_save_on_launch")} onChange={(x) => set("auto_backup_save_on_launch", x)} />
              <Field label="高级：游戏启动参数" hint="不懂可以不填。例如 --no-terminal 可以不显示黑色命令行窗口">
                <Input mono modified={"launch_args" in draft} value={v("launch_args")} placeholder="（无）" onChange={(e) => set("launch_args", e.target.value)} />
              </Field>
              <ToggleRow
                label="在 N 网点「Mod Manager Download」时用本软件下载"
                desc={overview?.nxm_registered ? `已开启（N 网账号：${overview?.nexus_account_mode === "premium" ? "会员" : "免费"}）` : "开启后，在 N 网网页上点下载会直接下到这里"}
                checked={!!overview?.nxm_registered}
                loading={nxmBusy}
                onChange={toggleNxm}
                icon={<Link2 className="size-3.5 text-ink-3" />}
              />
              <ToggleRow
                label="收到 N 网下载后，能确定的自动安装"
                desc="打开后，从 N 网点下载的更新和汉化，能认出是哪个模组的就直接装好；认不出的仍留在待安装等你确认"
                checked={!!v("auto_install_nxm_ready")}
                onChange={(x) => set("auto_install_nxm_ready", x)}
              />
            </div>
          </Section>

          <Section
            icon={<Images className="size-4" />}
            title="模组封面图"
            actions={
              <Button size="sm" variant="secondary" icon={<Images className="size-3.5" />} loading={syncing} onClick={syncCovers}>
                同步 Nexus 封面图
              </Button>
            }
          >
            <p className="text-footnote text-ink-3">批量获取 Nexus 缩略图并缓存到 ./data/，离线也能显示封面；没有封面的模组按分类显示一张素色封面，也可以在模组详情里自己换一张。</p>
          </Section>

          <Section icon={<BookText className="size-4" />} title="模组简介">
            <div className="flex flex-wrap items-center gap-3" data-testid="summary-maintenance">
              <div className="min-w-[260px] flex-1">
                <p className="text-footnote text-ink-2">
                  一次性拉取全部 Nexus Mod 的作者简介与封面，再批量翻译成一句中文；库列表每行都会显示中文功能说明，并支持用中文关键词搜索（如「自动」「立绘」「礼物」）。
                </p>
                <p className="mt-1.5 text-caption leading-relaxed text-ink-3">
                  提示：在上方「机翻引擎」配置 OpenAI 兼容 API（如 DeepSeek）或本地 Ollama 后，批量汉化会比免费 MyMemory 快得多、译文也更通顺。
                  <span className="mt-0.5 block text-ink-4">当前：{engineStatusText(settings)}</span>
                </p>
              </div>
              <div className="flex shrink-0 flex-wrap gap-2">
                <Button size="sm" variant="secondary" icon={<BookText className="size-3.5" />} loading={summaryBatch.syncing} onClick={summaryBatch.syncSummaries}>
                  批量拉取 Nexus 简介与封面
                </Button>
                <Button size="sm" variant="tinted" icon={<Languages className="size-3.5" />} onClick={summaryBatch.openTranslate}>
                  批量汉化英文简介
                </Button>
              </div>
            </div>
          </Section>

          {/* V1.6 S 节：关于管家与版本更新 */}
          <Section icon={<CircleArrowUp className="size-4" />} title="关于管家与版本更新">
            <AppUpdateCard />
          </Section>
        </div>
      </div>
      {summaryBatch.modal}
    </>
  );
}

function AppearanceSection() {
  const ap = useAppearance();
  const modes: { v: ModePref; label: string }[] = [
    { v: "system", label: "跟随系统" },
    { v: "light", label: "白天（浅色）" },
    { v: "dark", label: "夜晚（深色）" },
  ];
  const seasons: { v: SeasonPref; label: string }[] = [
    { v: "auto", label: "按月份自动" },
    { v: "spring", label: "春" },
    { v: "summer", label: "夏" },
    { v: "autumn", label: "秋" },
    { v: "winter", label: "冬" },
  ];
  return (
    <Section icon={<Palette className="size-4" />} title="外观">
      <div className="grid gap-4 md:grid-cols-2">
        <Field label="深浅色">
          <Segmented value={ap.mode} onChange={(v) => setAppearance({ mode: v })} items={modes.map((m) => ({ value: m.v, label: m.label }))} />
        </Field>
        <Field label={`季节主题（现在是${{ spring: "春", summer: "夏", autumn: "秋", winter: "冬" }[ap.resolvedSeason]}季）`} hint="季节只改变强调色和首页的渐变色调">
          <Segmented value={ap.season} onChange={(v) => setAppearance({ season: v })} items={seasons.map((m) => ({ value: m.v, label: m.label }))} />
        </Field>
        <Field label="中文字体" hint="思源黑体随软件内置，字重更细腻；也可以用 Windows 自带的微软雅黑">
          <Segmented
            ariaLabel="中文字体"
            value={ap.cjkFont}
            onChange={(v) => setAppearance({ cjkFont: v })}
            items={[
              { value: "bundled", label: "思源黑体（内置）" },
              { value: "system", label: "系统字体（微软雅黑）" },
            ]}
          />
        </Field>
      </div>
      <p className="mt-3 text-footnote text-ink-3">系统开启了「减少动画」时，界面会自动关掉动效。</p>
    </Section>
  );
}

function Section({ icon, title, actions, children }: { icon: ReactNode; title: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <section>
      <div className="mb-2.5 flex min-h-8 items-center gap-2 px-1">
        <span className="text-ink-3 [&_svg]:size-4">{icon}</span>
        <h2 className="flex-1 text-title3 font-semibold text-ink">{title}</h2>
        {actions}
      </div>
      <div className="card p-5">{children}</div>
    </section>
  );
}

function PathField({
  label,
  value,
  changed,
  onChange,
  onBrowse,
  extra,
}: {
  label: string;
  value: string;
  changed: boolean;
  onChange: (v: string) => void;
  onBrowse?: () => void;
  extra?: ReactNode;
}) {
  return (
    <div>
      <span className="label flex items-center gap-1.5">
        {label}
        {changed && <span className="size-1.5 rounded-full bg-accent" title="未保存" />}
      </span>
      <div className="flex items-center gap-1.5">
        <Input mono modified={changed} value={value} onChange={(e) => onChange(e.target.value)} spellCheck={false} />
        {onBrowse && (
          <Button variant="secondary" icon={<FolderOpen className="size-3.5" />} onClick={onBrowse}>
            浏览
          </Button>
        )}
        {extra}
      </div>
    </div>
  );
}

function SecretField({
  label,
  saved,
  hint,
  badge,
  compact,
  state,
  onChange,
}: {
  label: string;
  saved: boolean;
  hint?: string;
  badge?: ReactNode;
  compact?: boolean;
  state: SecretState;
  onChange: (s: SecretState) => void;
}) {
  const [show, setShow] = useState(false);
  return (
    <div>
      <span className="label flex items-center gap-1.5">
        {label}
        {saved && state.mode === "keep" && (
          <Badge size="xs" plain icon={<Check className="size-3" />}>
            已保存
          </Badge>
        )}
        {state.mode === "clear" && (
          <Badge size="xs" tone="danger">
            保存后清除
          </Badge>
        )}
        {badge}
      </span>
      <div className="flex items-center gap-1.5">
        <div className="relative flex-1">
              <Input
                type={show ? "text" : "password"}
                autoComplete="off"
                mono
                className="pr-8"
                modified={state.mode === "set" && !!state.value}
                value={state.mode === "set" ? state.value : ""}
                disabled={state.mode === "clear"}
                placeholder={state.mode === "clear" ? "将被清除" : saved ? "•••••••• 已保存（留空保持不变）" : "未设置，粘贴以保存"}
                onChange={(e) => onChange({ mode: e.target.value ? "set" : "keep", value: e.target.value })}
              />
          <button type="button" aria-label={show ? "隐藏" : "显示"} className="absolute top-1/2 right-2 -translate-y-1/2 text-ink-4 hover:text-ink" onClick={() => setShow((x) => !x)}>
            {show ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
          </button>
        </div>
        {saved && (
          <Button
            size="sm"
            variant={state.mode === "clear" ? "secondary" : "danger-ghost"}
            icon={state.mode === "clear" ? <Undo2 className="size-3.5" /> : <X className="size-3.5" />}
            onClick={() => onChange(state.mode === "clear" ? { mode: "keep", value: "" } : { mode: "clear", value: "" })}
          >
            {state.mode === "clear" ? "撤销" : compact ? "清除" : "清除密钥"}
          </Button>
        )}
      </div>
      {hint && <span className="mt-1 block text-caption text-ink-3">{hint}</span>}
    </div>
  );
}

function ToggleRow({
  label,
  desc,
  checked,
  onChange,
  loading,
  icon,
}: {
  label: string;
  desc: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  loading?: boolean;
  icon?: ReactNode;
}) {
  return (
    <div className="flex items-center gap-3 rounded-ctl bg-fill px-3.5 py-2.5">
      <div className="min-w-0 flex-1">
        <p className="flex items-center gap-1.5 text-callout text-ink">
          {icon}
          {label}
        </p>
        <p className="truncate text-caption text-ink-3" title={desc}>{desc}</p>
      </div>
      <Switch checked={checked} onChange={onChange} loading={loading} label={label} />
    </div>
  );
}
