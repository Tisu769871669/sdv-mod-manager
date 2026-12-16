// 角色详情抽屉：大立绘（推测生效）与原版并排、所有美化并排可直接启停、按 7 类列出改动它的模组并解释冲突。
import { useMemo, useState, type ReactNode } from "react";
import { ChevronRight, Gift, Images, Maximize2, Sparkles, TriangleAlert, X } from "lucide-react";
import type { NpcDetailResponse, NpcEditCategoryGroup, NpcModEditItem, PreviewAssetItem } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatNumber } from "../lib/format";
import { ACTION_WORD, BACKSTAGE, NPC_KIND, NPC_KINDS, ROUGH_HINT, WINNER_HINT, conditionText, conflictLines, kindOf, npcNames, plainSummary, shortSource, type NpcKind } from "../lib/npc-words";
import { Drawer } from "./overlays";
import { useModActions } from "./DisableImpactModal";
import { ImageLightbox, type LightboxImage } from "./AssetPreviewTab";
import { NpcFace, useNpcImage, type NpcFaceRef } from "./NpcFace";
import { NpcLookSection, chosenPortrait, useLookCandidates } from "./NpcLook";
import { Badge, Button, ErrorState, IconButton, LoadingBlock, Switch } from "./ui";

export function NpcDetailDrawer({ npcId, onClose, showDisabled }: { npcId: string | null; onClose: () => void; showDisabled: boolean }) {
  const { drawerSuite } = useApp();
  // 从这里点开模组详情时两层抽屉叠在一起：Esc 只关上面那层（模组详情）
  const close = () => {
    if (!drawerSuite) onClose();
  };
  return (
    <Drawer open={!!npcId} onClose={close} width="w-[880px]" label="角色详情">
      {npcId && <Body key={npcId} npcId={npcId} onClose={onClose} showDisabledDefault={showDisabled} />}
    </Drawer>
  );
}

type Shot = { item: NpcModEditItem; asset: PreviewAssetItem };

const faceOf = (suite: string, a: PreviewAssetItem): NpcFaceRef => ({ suite_key: suite, asset_id: a.asset_id, is_portrait_sheet: a.is_portrait_sheet, is_pixel_art: a.is_pixel_art });

function Body({ npcId, onClose, showDisabledDefault }: { npcId: string; onClose: () => void; showDisabledDefault: boolean }) {
  const { version } = useApp();
  const detail = useAsync(() => api.getNpcDetail({ npc_id: npcId }), [npcId, version]);
  const [showOff, setShowOff] = useState(showDisabledDefault);
  const [lightbox, setLightbox] = useState<LightboxImage | null>(null);

  if (detail.error && !detail.data)
    return (
      <>
        <CloseBar onClose={onClose} />
        <ErrorState error={detail.error} title="这个角色的详情没读出来" onRetry={detail.reload} />
      </>
    );
  if (!detail.data)
    return (
      <>
        <CloseBar onClose={onClose} />
        <LoadingBlock rows={6} label="正在读取改动这个角色的模组…" />
      </>
    );
  return <Content d={detail.data} onClose={onClose} showOff={showOff} setShowOff={setShowOff} openLightbox={setLightbox} lightbox={lightbox} />;
}

function CloseBar({ onClose }: { onClose: () => void }) {
  return (
    <div className="flex justify-end px-4 pt-3">
      <IconButton label="关闭" onClick={onClose}>
        <X className="size-4" />
      </IconButton>
    </div>
  );
}

function Content({
  d,
  onClose,
  showOff,
  setShowOff,
  openLightbox,
  lightbox,
}: {
  d: NpcDetailResponse;
  onClose: () => void;
  showOff: boolean;
  setShowOff: (v: boolean) => void;
  openLightbox: (l: LightboxImage | null) => void;
  lightbox: LightboxImage | null;
}) {
  const npc = d.npc;
  const names = npcNames(npc);
  const vanilla = npc.source === "vanilla";
  const groups = useMemo(() => {
    const byKind = new Map<NpcKind, NpcEditCategoryGroup>();
    for (const g of d.groups) byKind.set(kindOf(g.kind), g);
    return NPC_KINDS.map((k) => byKind.get(k)).filter((g): g is NpcEditCategoryGroup => !!g);
  }, [d.groups]);
  const offCount = useMemo(() => new Set(d.groups.flatMap((g) => g.items.filter((i) => !i.enabled).map((i) => i.suite_key))).size, [d.groups]);
  const visible = (i: NpcModEditItem) => showOff || i.enabled;

  // 美化：立绘 / 外观类里带预览图的模组，每个模组一张
  const looks = useMemo(() => {
    const out: { kind: NpcKind; item: NpcModEditItem }[] = [];
    for (const g of groups) {
      const k = kindOf(g.kind);
      if (k !== "portrait" && k !== "appearance") continue;
      for (const it of g.items) if (it.preview_assets.length > 0) out.push({ kind: k, item: it });
    }
    // 启用的在前（同类里后端已按「推测生效 → 冲突 → 名称」排好）
    return [...out.filter((l) => l.item.enabled), ...out.filter((l) => !l.item.enabled)];
  }, [groups]);
  const portraitGroup = groups.find((g) => g.kind === "portrait");
  const winner: Shot | null = useMemo(() => {
    const items = portraitGroup?.items ?? [];
    const it = items.find((i) => i.enabled && i.is_effective_winner && i.preview_assets.length) ?? items.find((i) => i.enabled && i.preview_assets.length);
    return it ? { item: it, asset: it.preview_assets[0] } : null;
  }, [portraitGroup]);
  // 在「外观」里给它选过立绘：游戏里用的就是选的那一套（不用再推测）
  const look = useLookCandidates(npc.id);
  const chosen = chosenPortrait(look);
  const current: NpcFaceRef | null = chosen?.preview ?? (winner ? faceOf(winner.item.suite_key, winner.asset) : npc.avatar);
  const vanillaFace: NpcFaceRef | null = d.vanilla_portrait_data_url
    ? { suite_key: null, asset_id: null, data_url: d.vanilla_portrait_data_url, is_portrait_sheet: d.vanilla_is_portrait_sheet, is_pixel_art: true }
    : null;
  const usingVanilla = !winner && npc.avatar?.source === "vanilla";
  const untouched = NPC_KINDS.filter((k) => !groups.some((g) => kindOf(g.kind) === k && g.items.some(visible)));
  const src = vanilla ? "原版角色" : `来自「${shortSource(npc.source_suite_name)}」`;

  return (
    <>
      <div className="flex items-start gap-3 border-b border-sep px-6 pt-4 pb-3.5">
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-baseline gap-2">
            <h2 className="truncate text-title2 font-semibold text-ink" title={names.main}>
              {names.main}
            </h2>
            {names.sub && (
              <span className="min-w-0 truncate text-callout text-ink-3" title={names.sub}>
                {names.sub}
              </span>
            )}
          </div>
          <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
            <Badge size="xs" tone={vanilla ? "neutral" : "accent"} title={vanilla ? "游戏自带的角色" : (npc.source_suite_name ?? undefined)}>
              {src}
            </Badge>
            {!npc.source_enabled && (
              <Badge size="xs" tone="warning" title="新增这个角色的模组现在是停用状态，进游戏不会出现">
                来源模组已停用
              </Badge>
            )}
            {npc.backstage_kind && (
              <Badge size="xs" title={BACKSTAGE[npc.backstage_kind].hint}>
                {BACKSTAGE[npc.backstage_kind].label}
              </Badge>
            )}
            {!npc.can_receive_gifts && (
              <Badge size="xs" icon={<Gift />} title="不能和这个角色交朋友或送礼">
                不能送礼
              </Badge>
            )}
            {npc.has_conflict && (
              <Badge size="xs" tone="danger" icon={<TriangleAlert />}>
                有冲突
              </Badge>
            )}
            <span className="num text-caption text-ink-3">
              {formatNumber(npc.enabled_mod_count)} 个模组改了它
              {npc.disabled_mod_count > 0 && `，另有 ${formatNumber(npc.disabled_mod_count)} 个已停用`}
            </span>
          </div>
        </div>
        <IconButton label="关闭" onClick={onClose}>
          <X className="size-4" />
        </IconButton>
      </div>

      <div className="scroll-thin min-h-0 flex-1 space-y-7 overflow-y-auto px-6 pt-5 pb-8" data-testid="npc-detail">
        {/* 大立绘对比 */}
        <section aria-label="立绘对比" className="grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-4">
          <BigPortrait
            title={chosen ? "现在游戏里用的（你选的）" : usingVanilla ? "现在游戏里用的是原版立绘" : "现在游戏里用的（推测）"}
            caption={chosen ? chosen.name : winner ? winner.item.display_name : usingVanilla ? "没有立绘模组" : current ? "角色自带立绘" : "没找到立绘"}
            hint={chosen ? "在下面「外观」里给它选的立绘" : WINNER_HINT}
            face={current}
            name={names.main}
            onZoom={(s) =>
              current &&
              openLightbox({
                src: s,
                title: `${names.main} · ${chosen ? chosen.name : winner ? winner.item.display_name : "当前立绘"}`,
                subtitle: chosen ? undefined : winner?.asset.label,
                width: (chosen ? chosen.preview?.width : winner?.asset.width) ?? npc.avatar?.width ?? 128,
                height: (chosen ? chosen.preview?.height : winner?.asset.height) ?? npc.avatar?.height ?? 192,
                isPixelArt: current.is_pixel_art,
                isPortraitSheet: current.is_portrait_sheet,
              })
            }
            accent
          />
          {vanillaFace ? (
            <BigPortrait
              title="原版立绘"
              caption="游戏自带的样子"
              face={vanillaFace}
              name={`${names.main}（原版）`}
              onZoom={(s) =>
                openLightbox({
                  src: s,
                  title: `${names.main} · 原版立绘`,
                  width: d.vanilla_portrait_width || 128,
                  height: d.vanilla_portrait_height || 192,
                  isPixelArt: true,
                  isPortraitSheet: d.vanilla_is_portrait_sheet,
                })
              }
            />
          ) : (
            <div className="flex flex-col justify-center rounded-card bg-fill px-5 py-4 text-footnote text-ink-3">
              <p className="text-callout font-medium text-ink-2">{vanilla ? "没读到原版立绘" : "原版游戏里没有这个角色"}</p>
              <p className="mt-1 leading-relaxed">
                {vanilla ? "游戏文件夹里的原版立绘文件没找到或读不出来，不影响其它功能。" : `这是「${npc.source_suite_name ?? "某个模组"}」新增的角色，所以没有原版立绘可以对比。`}
              </p>
            </div>
          )}
        </section>

        {/* 外观：给这个角色单独选一套美化（内置换装模组） */}
        <NpcLookSection c={look} />

        {/* 美化 */}
        <section aria-labelledby="npc-looks">
          <SectionHead id="npc-looks" icon={<Sparkles />} title="美化" hint="所有换了这个角色立绘或外观的模组，并排看看；可以直接启用或停用。" />
          {/* 美化区总是列出已停用的美化模组（灰色），方便直接换着启用对比 */}
          {looks.length === 0 ? (
            <p className="rounded-card bg-fill px-4 py-3 text-footnote text-ink-3">
              {vanilla ? "没有模组换过这个角色的立绘或外观，游戏里是原版的样子。" : "除了角色本身的模组，没有别的模组换过它的立绘或外观。"}
            </p>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(176px,1fr))] gap-3.5" data-testid="npc-looks">
              {looks.map((l) => (
                  <LookCard key={`${l.kind}:${l.item.suite_key}`} kind={l.kind} item={l.item} npcName={names.main} openLightbox={openLightbox} />
                ))}
            </div>
          )}
        </section>

        {/* 改动 */}
        <section aria-labelledby="npc-edits">
          <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
            <SectionHead id="npc-edits" title="改动" hint="按类别列出改了这个角色的模组。点模组名可以打开它的详情。" />
            {offCount > 0 && (
              <label className="mb-3 flex shrink-0 cursor-pointer items-center gap-2 text-footnote text-ink-2">
                <Switch size="sm" checked={showOff} onChange={setShowOff} label="显示已停用的模组" />
                <span className="whitespace-nowrap">显示已停用的模组</span>
                <span className="num text-caption text-ink-4">{offCount}</span>
              </label>
            )}
          </div>
          <div className="space-y-4">
            {groups.map((g) => (
              <GroupBlock key={g.kind} g={g} visible={visible} />
            ))}
            {untouched.length > 0 && (
              <p className="px-1 text-footnote text-ink-3">
                没有{showOff ? "" : "启用的"}模组改它的：{untouched.map((k) => NPC_KIND[k].title).join("、")}
              </p>
            )}
          </div>
        </section>
      </div>
      <ImageLightbox image={lightbox} onClose={() => openLightbox(null)} />
    </>
  );
}

function SectionHead({ id, icon, title, hint }: { id: string; icon?: ReactNode; title: string; hint?: string }) {
  return (
    <div className="mb-3 min-w-0">
      <h3 id={id} className="flex items-center gap-1.5 text-title3 font-semibold text-ink [&_svg]:size-4 [&_svg]:text-ink-3">
        {icon}
        {title}
      </h3>
      {hint && <p className="mt-0.5 text-footnote text-ink-3">{hint}</p>}
    </div>
  );
}

function BigPortrait({
  title,
  caption,
  hint,
  face,
  name,
  onZoom,
  accent,
}: {
  title: string;
  caption: string;
  hint?: string;
  face: NpcFaceRef | null;
  name: string;
  onZoom: (src: string) => void;
  accent?: boolean;
}) {
  const src = useNpcImage(face);
  return (
    <figure className={cx("flex min-w-0 items-center gap-4 rounded-card p-3", accent ? "bg-accent-soft" : "bg-fill")}>
      <button
        type="button"
        disabled={!src}
        onClick={() => src && onZoom(src)}
        className="group relative block w-[148px] shrink-0 overflow-hidden rounded-ctl bg-surface shadow-card disabled:cursor-default"
        aria-label={`${title}：看全部表情`}
      >
        <NpcFace image={face} name={name} />
        {src && (
          <span className="absolute right-1.5 bottom-1.5 grid size-6 place-items-center rounded-full bg-overlay text-on-media opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100">
            <Maximize2 className="size-3" />
          </span>
        )}
      </button>
      <figcaption className="min-w-0 flex-1">
        <p className={cx("text-footnote font-medium", accent ? "text-accent-ink" : "text-ink-2")} title={hint}>
          {title}
        </p>
        <p className="mt-1 line-clamp-2 text-callout font-medium break-words text-ink" title={caption}>
          {caption}
        </p>
        {src && (
          <button type="button" onClick={() => onZoom(src)} className="mt-2 inline-flex items-center gap-1 text-footnote font-medium text-accent-ink hover:underline">
            <Images className="size-3.5" />
            看全部表情
          </button>
        )}
      </figcaption>
    </figure>
  );
}

function LookCard({ kind, item, npcName, openLightbox }: { kind: NpcKind; item: NpcModEditItem; npcName: string; openLightbox: (l: LightboxImage) => void }) {
  const { openSuite, gameRunning } = useApp();
  const { toggle, pending } = useModActions();
  const [pick, setPick] = useState(0);
  const asset = item.preview_assets[Math.min(pick, item.preview_assets.length - 1)];
  const face = faceOf(item.suite_key, asset);
  const src = useNpcImage(face);
  const cond = conditionText(item);
  const zoom = () =>
    src &&
    openLightbox({
      src,
      title: `${npcName} · ${item.display_name}`,
      subtitle: asset.label,
      width: asset.width,
      height: asset.height,
      isPixelArt: asset.is_pixel_art,
      isPortraitSheet: asset.is_portrait_sheet,
      relPath: asset.rel_path,
      sizeBytes: asset.size_bytes,
    });
  return (
    <div className={cx("flex min-w-0 flex-col overflow-hidden rounded-card bg-surface shadow-card", item.is_effective_winner && item.enabled && "ring-2 ring-accent")} data-testid="npc-look">
      <button type="button" onClick={zoom} disabled={!src} className="group relative block bg-fill" aria-label={`${item.display_name}：看大图`}>
        <NpcFace image={face} name={item.display_name} full={!asset.is_portrait_sheet} dim={!item.enabled} />
        {item.is_effective_winner && item.enabled && (
          <span className="absolute inset-x-2 bottom-2 truncate rounded-full bg-accent px-2 py-0.5 text-center text-caption font-medium text-on-accent shadow-btn" title={WINNER_HINT}>
            游戏里用的是这张（推测）
          </span>
        )}
        <span className="absolute top-1.5 left-1.5 rounded-full bg-raised/90 px-1.5 text-caption leading-5 text-ink-2">{NPC_KIND[kind].short}</span>
      </button>
      {item.preview_assets.length > 1 && (
        <div className="scroll-thin flex gap-1 overflow-x-auto border-b border-sep px-2 py-1.5" role="group" aria-label="这个模组里的其它版本">
          {item.preview_assets.slice(0, 8).map((a, i) => (
            <button
              key={a.asset_id}
              type="button"
              onClick={() => setPick(i)}
              title={a.label}
              aria-label={`看 ${a.label}`}
              aria-pressed={i === pick}
              className={cx("block size-8 shrink-0 overflow-hidden rounded-xs bg-fill", i === pick ? "ring-2 ring-accent" : "opacity-80 hover:opacity-100")}
            >
              <NpcFace image={faceOf(item.suite_key, a)} name={a.label} full={!a.is_portrait_sheet} />
            </button>
          ))}
        </div>
      )}
      <div className="flex min-w-0 flex-1 items-start gap-2 px-3 pt-2.5 pb-3">
        <div className="min-w-0 flex-1">
          <button type="button" onClick={() => openSuite(item.suite_key)} className="block max-w-full truncate text-left text-footnote font-medium text-ink hover:text-accent-ink hover:underline" title={`${item.display_name}（打开模组详情）`}>
            {item.display_name}
          </button>
          <p className="mt-0.5 truncate text-caption text-ink-3" title={cond ? cond.long : asset.label}>
            {!item.enabled ? "已停用" : cond ? cond.short : item.is_source_mod ? "角色自带" : plainSummary(item, kind)}
          </p>
        </div>
        {!item.is_source_mod && (
          <Switch
            size="sm"
            checked={item.enabled}
            busy={pending.has(item.suite_key)}
            disabled={gameRunning}
            label={`${item.enabled ? "停用" : "启用"} ${item.display_name}`}
            onChange={(v) => void toggle({ target_type: "suite", targets: [item.suite_key], enable: v, label: item.display_name })}
          />
        )}
      </div>
    </div>
  );
}

function GroupBlock({ g, visible }: { g: NpcEditCategoryGroup; visible: (i: NpcModEditItem) => boolean }) {
  const kind = kindOf(g.kind);
  const meta = NPC_KIND[kind];
  const items = g.items.filter(visible);
  const conflicts = conflictLines(g.items, kind);
  if (items.length === 0) return null;
  return (
    <div className="card overflow-hidden" data-testid={`npc-group-${kind}`}>
      <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 px-4 pt-3 pb-2">
        <h4 className="text-callout font-semibold text-ink">{meta.title}</h4>
        <span className="num text-caption text-ink-3">
          {g.enabled_count} 个模组{g.disabled_count > 0 && `（另有 ${g.disabled_count} 个已停用）`}
        </span>
        <span className="min-w-0 basis-full text-caption text-ink-3">{kind === "events" ? ROUGH_HINT : meta.hint}</span>
      </div>
      {conflicts.map((c) => (
        <ConflictBox key={c.names.join("|")} line={c} />
      ))}
      <ul className="divide-y divide-sep px-4">
        {items.map((it) => (
          <EditRow key={it.suite_key} it={it} kind={kind} />
        ))}
      </ul>
      <details className="border-t border-sep px-4 py-2 text-caption text-ink-3">
        <summary className="cursor-pointer select-none hover:text-ink-2">技术详情</summary>
        <ul className="mt-2 space-y-2 pb-1">
          {items.map((it) => (
            <li key={it.suite_key} className="min-w-0">
              <p className="truncate font-medium text-ink-2" title={it.display_name}>
                {it.display_name}
              </p>
              <p className="mt-0.5 break-words">
                方式：{it.actions.map((a) => (ACTION_WORD[a] ? `${ACTION_WORD[a]}（${a}）` : a)).join("、") || "—"} · 优先级：<span className="num">{it.priority || "—"}</span>
                {it.condition_note && <> · 条件：{it.condition_note}</>}
              </p>
              <p className="num mt-0.5 break-all select-text">{it.targets.join("，")}</p>
              {it.conflict_targets.length > 0 && <p className="num mt-0.5 break-all text-danger select-text">冲突资源：{it.conflict_targets.join("，")}</p>}
            </li>
          ))}
        </ul>
      </details>
    </div>
  );
}

function ConflictBox({ line }: { line: ReturnType<typeof conflictLines>[number] }) {
  const { gameRunning } = useApp();
  const { toggle, pending } = useModActions();
  const source = line.items.find((i) => i.is_source_mod);
  return (
    <div className="mx-4 mb-2 rounded-ctl bg-danger-soft px-3.5 py-3" role="note" data-testid="npc-conflict">
      <p className="flex items-start gap-2 text-footnote leading-relaxed text-ink">
        <TriangleAlert className="mt-0.5 size-4 shrink-0 text-danger" />
        <span className="min-w-0 break-words">
          {line.text}
          {source ? `「${source.display_name}」是这个角色本身的来源，不能停用；想用它自带的样子，就停用另一个。` : "留一个就好，想用哪个就停用另一个。"}
        </span>
      </p>
      <div className="mt-2 flex flex-wrap gap-1.5 pl-6">
        {line.items.filter((it) => !it.is_source_mod).map((it) => (
          <Button
            key={it.suite_key}
            size="xs"
            variant="secondary"
            className="max-w-full"
            disabled={gameRunning}
            loading={pending.has(it.suite_key)}
            title={`停用「${it.display_name}」，保留其它的`}
            onClick={() => void toggle({ target_type: "suite", targets: [it.suite_key], enable: false, label: it.display_name })}
          >
            <span className="min-w-0 truncate">停用「{it.display_name}」</span>
          </Button>
        ))}
      </div>
    </div>
  );
}

function EditRow({ it, kind }: { it: NpcModEditItem; kind: NpcKind }) {
  const { openSuite, gameRunning } = useApp();
  const { toggle, pending } = useModActions();
  const cond = conditionText(it);
  return (
    <li className="flex items-start gap-3 py-2.5" data-testid="npc-edit-row">
      <div className="min-w-0 flex-1">
        <button
          type="button"
          onClick={() => openSuite(it.suite_key)}
          className={cx("group inline-flex max-w-full items-center gap-0.5 text-left text-footnote font-medium hover:text-accent-ink", it.enabled ? "text-ink" : "text-ink-3")}
          title={`${it.display_name}（打开模组详情）`}
        >
          <span className="min-w-0 truncate">{it.display_name}</span>
          <ChevronRight className="size-3.5 shrink-0 text-ink-4 group-hover:text-accent-ink" />
        </button>
        <p className={cx("mt-0.5 text-footnote break-words", it.enabled ? "text-ink-2" : "text-ink-3")}>{plainSummary(it, kind)}</p>
        {(it.is_source_mod || it.is_effective_winner || cond || it.has_conflict || !it.enabled) && (
          <div className="mt-1.5 flex flex-wrap gap-1.5">
            {!it.enabled && <Badge size="xs">已停用</Badge>}
            {it.is_source_mod && (
              <Badge size="xs" title="新增这个角色的模组本身">
                角色本体
              </Badge>
            )}
            {it.is_effective_winner && it.enabled && (
              <Badge size="xs" tone="accent" title={WINNER_HINT}>
                游戏里用这个（推测）
              </Badge>
            )}
            {cond && (
              <Badge size="xs" tone="warning" title={cond.long}>
                {cond.short}
              </Badge>
            )}
            {it.has_conflict && (
              <Badge size="xs" tone="danger" title="和别的模组抢同一样东西，见上方说明">
                冲突
              </Badge>
            )}
          </div>
        )}
        {cond && <p className="mt-1 text-caption break-words text-ink-3">{cond.long}</p>}
      </div>
      {/* 角色本体模组不在这里开关：停用它，这个角色会整个从游戏里消失 */}
      {!it.is_source_mod && (
        <Switch
          size="sm"
          checked={it.enabled}
          busy={pending.has(it.suite_key)}
          disabled={gameRunning}
          label={`${it.enabled ? "停用" : "启用"} ${it.display_name}`}
          onChange={(v) => void toggle({ target_type: "suite", targets: [it.suite_key], enable: v, label: it.display_name })}
        />
      )}
    </li>
  );
}
