// 待安装的压缩包：确定的只留一行；拿不准的才展开选择；合集汉化包走三段式确认卡。
import { useMemo, useState, type ReactNode } from "react";
import { Check, ChevronDown, FileArchive, ImageIcon, Layers, PackageCheck, Trash2, TriangleAlert } from "lucide-react";
import type { ModSuite, StagingItem, StagingRole, StagingSubTarget } from "../../lib/ipc-types";
import { api } from "../../lib/tauri-bridge";
import { useApp } from "../../lib/app-context";
import { cx, formatBytes } from "../../lib/format";
import { STAGE_ROLE } from "../../lib/labels";
import { useToast } from "../overlays";
import { Badge, Button, Checkbox, IconButton, Input, Select } from "../ui";
import { cleanFilename } from "./names";

const ROLES: StagingRole[] = ["base_update", "standalone_translation", "overlay_translation", "mixed_bundle", "new_mod", "portraiture_pack", "unknown"];

/** 技术详情：manifest、汉化文件、目标目录、原始文件名都收在这里 */
function TechDetails({ it }: { it: StagingItem }) {
  return (
    <details className="mt-1.5 text-caption text-ink-3">
      <summary className="cursor-pointer select-none">技术详情</summary>
      <dl className="mt-1 space-y-0.5 break-all">
        <div>
          <dt className="inline text-ink-4">文件：</dt>
          <dd className="num inline">{it.filename}</dd>
        </div>
        {it.manifests_found.length > 0 && (
          <div>
            <dt className="inline text-ink-4">包含的模组 ID：</dt>
            <dd className="num inline">{it.manifests_found.join("、")}</dd>
          </div>
        )}
        {it.zh_files_found.length > 0 && (
          <div>
            <dt className="inline text-ink-4">中文文件：</dt>
            <dd className="num inline">{it.zh_files_found.length} 个</dd>
          </div>
        )}
        {it.target_dirs.length > 0 && (
          <div>
            <dt className="inline text-ink-4">会写到：</dt>
            <dd className="num inline">{it.target_dirs.join("、")}</dd>
          </div>
        )}
        <div>
          <dt className="inline text-ink-4">大小：</dt>
          <dd className="num inline">{formatBytes(it.size_bytes)}</dd>
        </div>
      </dl>
    </details>
  );
}

function headline(it: StagingItem) {
  return it.matched_suite_name ? `${it.matched_suite_name}` : cleanFilename(it.filename);
}

/** 已就绪：一行，名字 + 类型 + 版本 + 移除 */
export function ReadyRow({ it, onRemove, onInstall, busy }: { it: StagingItem; onRemove: () => void; onInstall: () => void; busy: boolean }) {
  const role = STAGE_ROLE[it.role];
  return (
    <li className="flex items-start gap-3 px-5 py-3" data-testid="ready-stage">
      <FileArchive className="mt-0.5 size-4 shrink-0 text-ink-3" />
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 flex-wrap items-center gap-1.5">
          <span className="min-w-0 truncate text-callout font-medium text-ink" title={headline(it)}>
            {headline(it)}
          </span>
          <Badge size="xs" plain>
            {role.label}
          </Badge>
          {it.detected_version && <span className="num shrink-0 text-caption text-accent-ink">v{it.detected_version}</span>}
          {it.nested_flattened && <Badge size="xs" plain icon={<Layers className="size-3" />}>多层文件夹已理顺</Badge>}
        </div>
        {it.matched_suite_name && (
          <p className="truncate text-caption text-ink-3" title={cleanFilename(it.filename)}>
            {cleanFilename(it.filename)}
          </p>
        )}
        <TechDetails it={it} />
      </div>
      <Button size="xs" variant="secondary" loading={busy} onClick={onInstall}>
        装上
      </Button>
      <IconButton label="从待安装里移除" onClick={onRemove}>
        <Trash2 className="size-4" />
      </IconButton>
    </li>
  );
}

/** 需要确认的普通压缩包：只有新模组（选分类）或拿不准的才展开选择 */
export function ReviewCard({
  it,
  suites,
  categories,
  onChanged,
  onInstall,
  onRemove,
  busy,
}: {
  it: StagingItem;
  suites: ModSuite[];
  categories: string[];
  onChanged: () => void;
  onInstall: (allowDirect: boolean) => void;
  onRemove: () => void;
  busy: boolean;
}) {
  const toast = useToast();
  const [allow, setAllow] = useState(false);
  const role = STAGE_ROLE[it.role];
  const isNew = it.role === "new_mod";
  const uncertain = it.role === "unknown" || (!isNew && !it.matched_suite_key);
  const update = async (patch: { role?: StagingRole; matched_suite_key?: string | null; target_category?: string | null }) => {
    try {
      await api.updateStagingItem({ stage_id: it.stage_id, ...patch });
      onChanged();
    } catch (e) {
      toast.error("没能改好", e);
    }
  };
  const blocked = (isNew && !it.target_category) || uncertain;
  return (
    <li className="card px-5 py-4" data-testid="review-card">
      <div className="flex min-w-0 items-start gap-3">
        <FileArchive className="mt-0.5 size-5 shrink-0 text-ink-3" />
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 flex-wrap items-center gap-1.5">
            <span className="min-w-0 truncate text-callout font-semibold text-ink" title={headline(it)}>
              {headline(it)}
            </span>
            <Badge size="xs" plain>
              {role.label}
            </Badge>
            {it.detected_version && <span className="num shrink-0 text-caption text-accent-ink">v{it.detected_version}</span>}
            {it.direct_cn_warning && (
              <Badge size="xs" tone="danger" icon={<TriangleAlert className="size-3" />}>
                会覆盖现有汉化
              </Badge>
            )}
          </div>
          <p className="mt-0.5 text-footnote break-words text-ink-2">
            {isNew && !it.target_category
              ? "这是一个新模组，选一下放进哪个分类就能装。"
              : uncertain
                ? "认不出这是哪个模组的更新或汉化，帮忙指一下。"
                : it.direct_cn_warning
                  ? "这个模组的中文是直接改在原文件里的，装新版会把中文覆盖掉。"
                  : it.conflict_note ?? "装之前需要你看一眼。"}
          </p>
          {(isNew || uncertain) && (
            <div className="mt-2 grid grid-cols-1 gap-2 md:grid-cols-3">
              {uncertain && (
                <Select fieldSize="sm" aria-label="这是什么" value={it.role} onChange={(e) => update({ role: e.target.value as StagingRole })}>
                  {ROLES.map((r) => (
                    <option key={r} value={r}>
                      这是：{STAGE_ROLE[r].label}
                    </option>
                  ))}
                </Select>
              )}
              {uncertain && it.role !== "new_mod" && (
                <Select fieldSize="sm" aria-label="是哪个模组的" value={it.matched_suite_key ?? ""} onChange={(e) => update({ matched_suite_key: e.target.value || null })}>
                  <option value="">是哪个已装模组的？</option>
                  {suites.map((s) => (
                    <option key={s.suite_key} value={s.suite_key}>
                      {s.display_name}
                    </option>
                  ))}
                </Select>
              )}
              {(isNew || it.role === "new_mod") && (
                <Select
                  fieldSize="sm"
                  aria-label="装到哪个分类"
                  modified={!it.target_category}
                  value={it.target_category ?? ""}
                  onChange={(e) => update({ target_category: e.target.value || null })}
                >
                  <option value="">装到哪个分类？</option>
                  {categories.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </Select>
              )}
            </div>
          )}
          {it.direct_cn_warning && (
            <Checkbox className="mt-2" checked={allow} onChange={setAllow} label={<span className="text-footnote text-danger">我知道会丢掉现在的中文，仍然要装</span>} />
          )}
          <TechDetails it={it} />
        </div>
      </div>
      <div className="mt-3 flex flex-wrap items-center justify-end gap-2">
        <Button size="sm" variant="ghost" icon={<Trash2 className="size-3.5" />} onClick={onRemove}>
          移除
        </Button>
        <Button size="sm" variant="primary" icon={<PackageCheck className="size-3.5" />} loading={busy} disabled={blocked || (it.direct_cn_warning && !allow)} onClick={() => onInstall(allow)}>
          装上
        </Button>
      </div>
    </li>
  );
}

type GroupKey = "suggest" | "fresh" | "better" | "same" | "absent" | "unsure";
const GROUPS: { key: GroupKey; title: string; hint: string }[] = [
  { key: "suggest", title: "建议更新", hint: "你装了这些模组，合集里的汉化比你本地的新" },
  { key: "unsure", title: "拿不准", hint: "本地有好几个像它的文件夹，选一个装到哪，或者不装" },
  { key: "fresh", title: "新增的独立汉化（默认不勾）", hint: "你本地没有这些汉化，要装请自己勾选" },
  { key: "better", title: "已有更好的独立汉化（默认不勾）", hint: "你另外装了专门的汉化，或本地版本更新，一般不用合集里的" },
  { key: "same", title: "和本地一致", hint: "和你现在的中文一样，不用装" },
  { key: "absent", title: "你没装（自动忽略）", hint: "合集里有，但你没装这些模组" },
];
function groupOf(st: StagingSubTarget): GroupKey {
  switch (st.match_status) {
    case "matched":
      return "suggest";
    case "skipped_other_pairing":
    case "skipped_older":
      return "better";
    case "new_standalone":
      return "fresh";
    case "skipped_identical":
      return "same";
    case "skipped_not_installed":
      return "absent";
    default:
      return "unsure";
  }
}

/** 合集汉化包确认卡：①这是什么 ②会装到哪 ③你只需要选一个 */
export function CollectionCard({
  it,
  suites,
  onChanged,
  onInstall,
  onRemove,
  busy,
}: {
  it: StagingItem;
  suites: ModSuite[];
  onChanged: () => void;
  onInstall: () => Promise<void>;
  onRemove: () => void;
  busy: string | null;
}) {
  const toast = useToast();
  const { bump } = useApp();
  const subs = it.sub_targets ?? [];
  const [checks, setChecks] = useState<Record<string, boolean>>(() => Object.fromEntries(subs.map((s) => [s.sub_id, s.selected])));
  const [work, setWork] = useState<string | null>(null);
  const installedCount = subs.filter((s) => s.matched_suite_key).length;
  const groups = useMemo(() => {
    const m = new Map<GroupKey, StagingSubTarget[]>();
    for (const s of subs) m.set(groupOf(s), [...(m.get(groupOf(s)) ?? []), s]);
    return m;
  }, [subs]);
  const checkable = (s: StagingSubTarget) =>
    s.match_status === "matched" || s.match_status === "skipped_other_pairing" || s.match_status === "skipped_older" || s.match_status === "new_standalone";
  const chosen = subs.filter((s) => checkable(s) && checks[s.sub_id]).length;

  const installChecked = async () => {
    setWork("install");
    try {
      const selections: Record<string, boolean> = {};
      for (const s of subs) {
        if (checkable(s)) selections[s.sub_id] = !!checks[s.sub_id];
        else if (s.match_status === "ambiguous") selections[s.sub_id] = false;
      }
      await api.updateStagingItem({ stage_id: it.stage_id, sub_target_selections: selections });
      await onInstall();
    } catch (e) {
      toast.error("没装上", e);
    } finally {
      setWork(null);
    }
  };
  const keepMine = async () => {
    setWork("keep");
    try {
      const r = await api.markStagingPairingsUpToDate({ stage_id: it.stage_id, remove_stage: true });
      toast.success("已保留你现在的汉化", r.updated_count ? `${r.updated_count} 个模组的汉化标为已最新，不会再提示更新` : "这个合集包已从待安装里移除");
      bump();
    } catch (e) {
      toast.error("没能标记", e);
    } finally {
      setWork(null);
    }
  };
  const pickTarget = async (s: StagingSubTarget, target: string) => {
    if (!target) return;
    try {
      await api.updateStagingItem({ stage_id: it.stage_id, sub_target_overrides: { [s.sub_id]: target } });
      setChecks((c) => ({ ...c, [s.sub_id]: true }));
      onChanged();
    } catch (e) {
      toast.error("没能指定", e);
    }
  };

  return (
    <li className="card overflow-hidden" data-testid="collection-card">
      <div className="flex min-w-0 items-start gap-3 border-b border-sep px-5 py-4">
        <Step n={1} />
        <div className="min-w-0 flex-1">
          <p className="text-callout font-semibold text-ink">这是什么</p>
          <p className="mt-0.5 text-footnote break-words text-ink-2" data-testid="collection-what">
            一个包含 <b className="num">{subs.length}</b> 个模组汉化的合集包，对应你已装的 <b className="num">{installedCount}</b> 个。
          </p>
          <p className="mt-0.5 truncate text-caption text-ink-3" title={cleanFilename(it.filename)}>
            {cleanFilename(it.filename)}
            {it.detected_version ? ` · v${it.detected_version}` : ""}
          </p>
        </div>
      </div>
      <div className="flex min-w-0 items-start gap-3 border-b border-sep px-5 py-4">
        <Step n={2} />
        <div className="min-w-0 flex-1">
          <p className="text-callout font-semibold text-ink">会装到哪</p>
          <div className="mt-2 space-y-2">
            {GROUPS.map((g) => {
              const xs = groups.get(g.key) ?? [];
              if (!xs.length) return null;
              const open = g.key === "suggest" || g.key === "unsure";
              return (
                <details key={g.key} open={open} className="group rounded-ctl bg-fill" data-testid={`collection-group-${g.key}`}>
                  <summary className="flex cursor-pointer list-none items-center gap-2 px-3 py-2 select-none">
                    <ChevronDown className="size-3.5 shrink-0 text-ink-3 transition-transform group-open:rotate-0 [details:not([open])_&]:-rotate-90" />
                    <span className="min-w-0 truncate text-footnote font-semibold text-ink">{g.title}</span>
                    <span className="num shrink-0 text-caption text-ink-3">{xs.length}</span>
                    <span className="hidden min-w-0 flex-1 truncate text-caption text-ink-4 md:block">{g.hint}</span>
                  </summary>
                  <ul className="space-y-1 px-3 pb-2">
                    {xs.map((s) => (
                      <SubRow
                        key={s.sub_id}
                        s={s}
                        checked={!!checks[s.sub_id]}
                        checkable={checkable(s)}
                        suites={suites}
                        onCheck={(v) => setChecks((c) => ({ ...c, [s.sub_id]: v }))}
                        onPick={(t) => pickTarget(s, t)}
                      />
                    ))}
                  </ul>
                </details>
              );
            })}
          </div>
        </div>
      </div>
      <div className="flex min-w-0 items-start gap-3 px-5 py-4">
        <Step n={3} />
        <div className="min-w-0 flex-1">
          <p className="text-callout font-semibold text-ink">你只需要选一个</p>
          <div className="mt-2 flex flex-wrap items-center gap-2">
            <Button size="sm" variant="primary" icon={<PackageCheck className="size-3.5" />} loading={work === "install" || busy === it.stage_id} disabled={chosen === 0} onClick={installChecked} data-testid="collection-install">
              只装勾选的（{chosen} 个）
            </Button>
            <Button size="sm" variant="secondary" loading={work === "keep"} onClick={keepMine} data-testid="collection-keep">
              保留现有汉化，只标为已最新
            </Button>
            <Button size="sm" variant="ghost" icon={<Trash2 className="size-3.5" />} onClick={onRemove} data-testid="collection-remove">
              移除
            </Button>
          </div>
        </div>
      </div>
    </li>
  );
}

function Step({ n }: { n: number }) {
  return <span className="num flex size-6 shrink-0 items-center justify-center rounded-full bg-accent-soft text-caption font-semibold text-accent-ink">{n}</span>;
}

function SubRow({
  s,
  checked,
  checkable,
  suites,
  onCheck,
  onPick,
}: {
  s: StagingSubTarget;
  checked: boolean;
  checkable: boolean;
  suites: ModSuite[];
  onCheck: (v: boolean) => void;
  onPick: (target: string) => void;
}) {
  const unsure = s.match_status === "ambiguous" || s.match_status === "skipped_by_user";
  const candidates = useMemo(() => {
    if (!unsure) return [];
    const words = s.label.toLowerCase().split(/\s+/).filter((w) => w.length > 2);
    const score = (x: ModSuite) => words.filter((w) => x.display_name.toLowerCase().includes(w)).length;
    return [...suites]
      .sort((a, b) => score(b) - score(a))
      .slice(0, 40)
      .flatMap((x) => x.components.map((c) => ({ value: c.rel_path, label: x.components.length > 1 ? `${x.display_name}（${c.name}）` : x.display_name })));
  }, [unsure, s.label, suites]);
  const detail: ReactNode =
    s.match_status === "matched"
      ? s.diff_summary ?? "有更新的中文"
      : s.note ?? (s.match_status === "skipped_identical" ? "和你本地的中文一样" : s.match_status === "skipped_not_installed" ? "你没装这个模组" : null);
  return (
    <li className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1 py-1">
      {checkable ? (
        <Checkbox checked={checked} onChange={onCheck} ariaLabel={`装 ${s.label} 的汉化`} />
      ) : s.match_status === "skipped_identical" ? (
        <Check className="size-4 shrink-0 text-ink-4" />
      ) : (
        <span className="size-4 shrink-0" />
      )}
      <span className="min-w-0 max-w-full truncate text-footnote font-medium text-ink" title={s.matched_suite_name ?? s.label}>
        {s.matched_suite_name ?? s.label}
      </span>
      {detail && (
        <span className={cx("min-w-0 flex-1 truncate text-caption", unsure ? "text-warning" : "text-ink-3")} title={typeof detail === "string" ? detail : undefined}>
          {detail}
        </span>
      )}
      {s.wording_diff_keys > 0 && s.match_status === "matched" && (
        <Badge size="xs" plain title="这些词条你本地已有不同的中文，装的时候会保留你的">
          {s.wording_diff_keys} 条措辞不同
        </Badge>
      )}
      {unsure && (
        <Select fieldSize="sm" aria-label={`${s.label} 装到哪个模组`} className="w-auto min-w-[160px] max-w-full" value="" onChange={(e) => onPick(e.target.value)}>
          <option value="">{s.match_status === "skipped_by_user" ? "不装（可改为装到…）" : "不装，或选装到哪个模组…"}</option>
          {candidates.map((x) => (
            <option key={x.value} value={x.value}>
              {x.label}
            </option>
          ))}
        </Select>
      )}
    </li>
  );
}

// ─────────────────────────── V1.5 P.4：Portraiture 立绘包 ───────────────────────────

/** NPC 内部名 → 中文名（只放常见原版角色；认不出的照原样显示） */
const NPC_ZH: Record<string, string> = {
  Abigail: "阿比盖尔", Alex: "亚历克斯", Caroline: "卡洛琳", Clint: "克林特", Demetrius: "德米特里厄斯", Elliott: "艾利欧特", Emily: "艾米丽",
  Evelyn: "艾芙琳", George: "乔治", Gus: "格斯", Haley: "海莉", Harvey: "哈维", Jas: "贾斯", Jodi: "乔迪", Kent: "肯特", Krobus: "科罗布斯",
  Leah: "莉亚", Lewis: "刘易斯", Linus: "莱纳斯", Marnie: "玛妮", Maru: "玛鲁", Pam: "潘姆", Penny: "潘妮", Pierre: "皮埃尔", Robin: "罗宾",
  Sam: "山姆", Sandy: "桑迪", Sebastian: "塞巴斯蒂安", Shane: "谢恩", Vincent: "文森特", Willy: "威利", Wizard: "法师",
};
const npcName = (id: string) => NPC_ZH[id] ?? id;

/** 无 manifest 的散图立绘包：写清装到哪、认出了哪些角色、凭什么这么认；点确认才装，也可以当普通模组处理或删掉 */
export function PortraiturePackCard({
  it,
  onChanged,
  onConfirmInstall,
  onRemove,
  busy,
}: {
  it: StagingItem;
  onChanged: () => void;
  onConfirmInstall: () => Promise<void>;
  onRemove: () => void;
  busy: boolean;
}) {
  const toast = useToast();
  const pp = it.portraiture_pack!;
  const [names, setNames] = useState<Record<string, string>>(() => Object.fromEntries(pp.folders.map((f) => [f.sub_id, f.target_folder])));
  const [sel, setSel] = useState<Record<string, boolean>>(() => Object.fromEntries(pp.folders.map((f) => [f.sub_id, f.selected])));
  const [allow, setAllow] = useState(pp.allow_without_portraiture);
  const [working, setWorking] = useState(false);
  const base = pp.portraiture_rel_path || "Portraiture";
  const chosen = pp.folders.filter((f) => sel[f.sub_id]);
  const needAllow = !pp.portraiture_installed && !allow;
  const multi = pp.folders.length > 1;

  const confirmInstall = async () => {
    setWorking(true);
    try {
      await api.updateStagingItem({
        stage_id: it.stage_id,
        portraiture_folder_names: Object.fromEntries(pp.folders.map((f) => [f.sub_id, (names[f.sub_id] ?? f.target_folder).trim()])),
        portraiture_folder_selections: sel,
        allow_without_portraiture: pp.portraiture_installed ? null : allow,
        confirm_portraiture_pack: true,
      });
      await onConfirmInstall();
    } catch (e) {
      toast.error("没能确认这个立绘包", e);
      onChanged();
    } finally {
      setWorking(false);
    }
  };
  const asNormal = async () => {
    try {
      await api.updateStagingItem({ stage_id: it.stage_id, role: "new_mod", confirm_portraiture_pack: false });
      toast.info("改成当普通模组处理了", "选一下装到哪个分类就能装");
      onChanged();
    } catch (e) {
      toast.error("没改成", e);
    }
  };

  return (
    <li className="card px-5 py-4" data-testid="portraiture-pack-card">
      <div className="flex min-w-0 items-start gap-3">
        <ImageIcon className="mt-0.5 size-5 shrink-0 text-ink-3" />
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 flex-wrap items-center gap-1.5">
            <span className="min-w-0 truncate text-callout font-semibold text-ink" title={cleanFilename(it.filename)}>
              {cleanFilename(it.filename)}
            </span>
            <Badge size="xs" tone="accent">
              {STAGE_ROLE.portraiture_pack.label}
            </Badge>
            <span className="num shrink-0 text-caption text-ink-3" title="综合文件名、图片尺寸和目录结构打的分，60 分以上才认成立绘包">
              把握 {pp.confidence_score} 分
            </span>
          </div>
          <p className="mt-0.5 text-footnote break-words text-ink-2">
            这个压缩包里没有模组清单，只有角色立绘图片，看起来是给 Portraiture 用的高清立绘包。确认后会把图片放进 Portraiture 的立绘文件夹，装好后在角色图鉴里就能按角色选这套高清立绘。
          </p>
          <ul className="mt-2 space-y-2" data-testid="portraiture-pack-folders">
            {pp.folders.map((f) => (
              <li key={f.sub_id} className="rounded-ctl bg-fill px-3 py-2.5">
                <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1.5">
                  {multi && <Checkbox checked={!!sel[f.sub_id]} onChange={(v) => setSel((x) => ({ ...x, [f.sub_id]: v }))} ariaLabel={`装 ${f.source_subdir || "这一套"}`} />}
                  <span className="shrink-0 text-footnote text-ink-3">装到</span>
                  <span className="num min-w-0 truncate text-footnote text-ink-2" title={`Mods/${base}/Portraits/`}>
                    Mods/{base}/Portraits/
                  </span>
                  <Input
                    fieldSize="sm"
                    className="w-[220px] max-w-full min-w-[120px] flex-1"
                    value={names[f.sub_id] ?? ""}
                    onChange={(e) => setNames((x) => ({ ...x, [f.sub_id]: e.target.value }))}
                    aria-label="立绘文件夹名"
                    title="在 Portraiture 里显示的套名，可以改"
                  />
                  {f.already_exists && (
                    <Badge size="xs" tone="warning" title="装的时候会先把原来的文件夹备份到里程碑存档，能撤销">
                      已有同名文件夹
                    </Badge>
                  )}
                </div>
                <p className="mt-1.5 text-caption leading-relaxed break-words text-ink-2">
                  认出 <span className="num font-medium text-ink">{f.matched_npcs.length}</span> 位角色：{f.matched_npcs.map(npcName).join("、") || "无"}
                  <span className="text-ink-3">
                    {" "}
                    · {f.valid_image_count} 张立绘
                    {f.sample_tile_size ? ` · ${f.sample_tile_size >= 128 ? `高清（单格 ${f.sample_tile_size} 像素）` : "普通分辨率"}` : ""}
                    {f.ignored_file_count ? ` · 跳过 ${f.ignored_file_count} 个说明或预览图` : ""}
                  </span>
                </p>
                {f.planned_renames.length > 0 && (
                  <details className="mt-1 text-caption text-ink-3">
                    <summary className="cursor-pointer select-none">装的时候会顺手改 {f.planned_renames.length} 个文件名，Portraiture 才认得</summary>
                    <ul className="mt-1 space-y-0.5">
                      {f.planned_renames.map((r) => (
                        <li key={r.from_rel_path} className="flex flex-wrap items-baseline gap-x-1">
                          <span className="num min-w-0 break-all">{r.from_rel_path}</span>
                          <span className="shrink-0">→</span>
                          <span className="num whitespace-nowrap text-ink-2">{r.to_filename}</span>
                          <span className="min-w-0">（{r.reason}）</span>
                        </li>
                      ))}
                    </ul>
                  </details>
                )}
              </li>
            ))}
          </ul>
          <details className="mt-2 text-caption text-ink-3" data-testid="portraiture-pack-reasons">
            <summary className="cursor-pointer select-none">为什么认成 Portraiture 立绘包</summary>
            <ul className="mt-1 list-disc space-y-0.5 pl-4">
              {pp.reasons.map((r) => (
                <li key={r}>{r}</li>
              ))}
            </ul>
          </details>
          {pp.warnings.map((w) => (
            <p key={w} className="mt-1.5 flex items-start gap-1 text-caption break-words text-warning">
              <TriangleAlert className="mt-px size-3 shrink-0" />
              <span className="min-w-0">{w}</span>
            </p>
          ))}
          {!pp.portraiture_installed ? (
            <div className="mt-2 rounded-ctl bg-warning-soft px-3 py-2 text-footnote text-ink">
              <p>还没装 Portraiture，装了它这些高清立绘才会在游戏里显示。</p>
              <Checkbox className="mt-1" checked={allow} onChange={setAllow} label={<span className="text-footnote">先放进 Mods/Portraiture/Portraits/，之后再装 Portraiture</span>} />
            </div>
          ) : !pp.portraiture_enabled ? (
            <p className="mt-1.5 text-caption text-warning">Portraiture 现在是停用的，启用后这些高清立绘才会显示。</p>
          ) : null}
        </div>
      </div>
      <div className="mt-3 flex flex-wrap items-center justify-end gap-2">
        <Button size="sm" variant="ghost" icon={<Trash2 className="size-3.5" />} onClick={onRemove}>
          删掉
        </Button>
        <Button size="sm" variant="secondary" onClick={() => void asNormal()} data-testid="portraiture-pack-as-mod">
          当普通模组处理
        </Button>
        <Button
          size="sm"
          variant="primary"
          icon={<PackageCheck className="size-3.5" />}
          loading={working || busy}
          disabled={chosen.length === 0 || needAllow || chosen.some((f) => !(names[f.sub_id] ?? "").trim())}
          onClick={() => void confirmInstall()}
          data-testid="portraiture-pack-confirm"
        >
          确认，装成 Portraiture 立绘包
        </Button>
      </div>
    </li>
  );
}
