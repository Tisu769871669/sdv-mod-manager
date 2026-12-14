import { useEffect, useState } from "react";
import { Check, Columns2, ImageOff, RotateCcw } from "lucide-react";
import type { CompareSampleTile, ExclusiveComparisonResponse, ExclusiveCompareMember, ExclusiveGroup } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatNumber } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { AssetThumb, ImageLightbox, PortraitCrop, type LightboxImage } from "./AssetPreviewTab";
import { Badge, Button, ErrorState, LoadingBlock } from "./ui";

/** 互斥画风并排 PK：立绘矩阵（portrait_matrix）/ 封面大卡（cover_cards） */
export function StyleCompareModal({ group, onClose }: { group: ExclusiveGroup | null; onClose: () => void }) {
  const { bump, gameRunning } = useApp();
  const toast = useToast();
  const [data, setData] = useState<ExclusiveComparisonResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState<string | null>(null);
  const [lightbox, setLightbox] = useState<LightboxImage | null>(null);
  const groupId = group?.id ?? null;

  useEffect(() => {
    if (!groupId) return;
    let alive = true;
    setError(null);
    api
      .getExclusiveComparison({ group_id: groupId })
      .then((r) => alive && setData(r))
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
  }, [groupId, tick]);

  useEffect(() => {
    if (!groupId) setData(null);
  }, [groupId]);

  if (!group) return null;

  const select = async (key: string | null) => {
    if (gameRunning) {
      toast.warning("游戏运行中", "请先退出星露谷再切换");
      return;
    }
    setBusy(key ?? "__none");
    try {
      const r = await api.selectExclusiveOption({ group_id: group.id, selected_suite_key: key, dry_run: false });
      const name = key ? data?.members.find((m) => m.suite_key === key)?.display_name ?? key : "原版默认";
      toast.success(`「${group.name}」已选用：${name}`, `启用 ${r.enabled_suite_keys.length} 个 · 停用 ${r.disabled_suite_keys.length} 个（可在后悔药撤销）`);
      bump();
      setTick((t) => t + 1);
    } catch (e) {
      toast.error("切换失败", e);
    } finally {
      setBusy(null);
    }
  };

  const enabledCount = data?.members.filter((m) => m.enabled).length ?? 0;
  const openTile = (m: ExclusiveCompareMember, t: CompareSampleTile) =>
    setLightbox({
      src: t.data_url,
      title: `${m.display_name} · ${t.subject}`,
      subtitle: t.is_portrait_sheet ? "完整表情表" : "素材原图",
      width: t.width,
      height: t.height,
      isPixelArt: t.is_pixel_art,
      isPortraitSheet: t.is_portrait_sheet,
    });

  return (
    <>
      <Modal
        open
        onClose={onClose}
        width="max-w-[1120px]"
        icon={
          <ModalIcon tone="mist">
            <Columns2 className="size-4" />
          </ModalIcon>
        }
        title={`画风并排对比 · ${group.name}`}
        subtitle={
          data
            ? data.compare_mode === "portrait_matrix"
              ? `立绘矩阵 · ${data.members.length} 套立绘 × ${data.shared_subjects.length} 位共同角色，一眼对比画风后直接选用`
              : `封面大卡 · ${data.members.length} 个选项并排，对比封面与本地素材后直接选用`
            : "正在读取各选项的本地素材…"
        }
        footer={
          <>
            {enabledCount > 1 && (
              <span className="mr-auto text-[12px] font-medium text-clay">● 当前同时启用了 {enabledCount} 个选项，会互相覆盖，请选用一套</span>
            )}
            {group.allow_none && (
              <Button size="sm" variant="ghost" icon={<RotateCcw className="size-3.5" />} loading={busy === "__none"} disabled={!!busy} onClick={() => select(null)}>
                全部停用（原版）
              </Button>
            )}
            <Button size="sm" variant="secondary" onClick={onClose}>
              关闭
            </Button>
          </>
        }
      >
        {error && !data ? (
          <ErrorState error={error} title="读取对比素材失败" onRetry={() => setTick((t) => t + 1)} />
        ) : !data ? (
          <LoadingBlock rows={5} label="正在读取对比素材…" />
        ) : data.members.length < 2 ? (
          <p className="rounded-xl bg-canvas px-4 py-6 text-center text-[12.5px] text-ink-mute">该互斥组少于 2 个选项，无需对比</p>
        ) : data.compare_mode === "portrait_matrix" ? (
          <PortraitMatrix data={data} busy={busy} onSelect={select} onOpen={openTile} />
        ) : (
          <CoverCards data={data} busy={busy} onSelect={select} onOpen={openTile} />
        )}
      </Modal>
      <ImageLightbox image={lightbox} onClose={() => setLightbox(null)} />
    </>
  );
}

function SelectButton({ m, busy, onSelect, label }: { m: ExclusiveCompareMember; busy: string | null; onSelect: (k: string) => void; label: string }) {
  return (
    <Button
      size="xs"
      variant={m.enabled ? "soft" : "primary"}
      icon={m.enabled ? <Check className="size-3" /> : undefined}
      loading={busy === m.suite_key}
      disabled={!!busy}
      onClick={() => onSelect(m.suite_key)}
      className="w-full"
    >
      {m.enabled ? "已启用 · 设为唯一" : label}
    </Button>
  );
}

function PortraitMatrix({
  data,
  busy,
  onSelect,
  onOpen,
}: {
  data: ExclusiveComparisonResponse;
  busy: string | null;
  onSelect: (k: string) => void;
  onOpen: (m: ExclusiveCompareMember, t: CompareSampleTile) => void;
}) {
  const cols = data.members.length;
  const multi = data.members.filter((m) => m.enabled).length > 1;
  const grid = { gridTemplateColumns: `88px repeat(${cols}, minmax(120px, 1fr))` };
  return (
    <div data-testid="portrait-matrix">
      <div>
        {/* 表头：每套立绘一列 */}
        <div className="sticky top-0 z-10 grid gap-2 bg-surface pb-2" style={grid}>
          <div className="flex items-end pb-1 text-[11px] font-medium text-ink-mute">角色 ＼ 立绘包</div>
          {data.members.map((m) => (
            <div key={m.suite_key} className={cx("rounded-xl border p-2", m.enabled ? (multi ? "border-clay-line bg-clay-soft/50" : "border-pine-line bg-pine-soft/60") : "border-line bg-canvas")}>
              <p className="truncate text-[12.5px] font-semibold text-ink" title={m.display_name}>
                {m.display_name}
              </p>
              <div className="mt-0.5 mb-1.5 flex items-center gap-1.5">
                {m.enabled ? (
                  <Badge size="xs" tone={multi ? "clay" : "pine"}>
                    {multi ? "冲突 · 已启用" : "当前启用"}
                  </Badge>
                ) : (
                  <Badge size="xs">未启用</Badge>
                )}
                <span className="num truncate text-[10.5px] text-ink-mute">{formatNumber(m.total_png_count)} 张</span>
              </div>
              <SelectButton m={m} busy={busy} onSelect={onSelect} label="选用这套" />
            </div>
          ))}
        </div>
        {/* 行：共同角色 */}
        <div className="space-y-2">
          {data.shared_subjects.map((subj) => (
            <div key={subj} className="grid items-center gap-2" style={grid}>
              <div className="text-[12.5px] font-semibold text-ink-soft">{subj}</div>
              {data.members.map((m) => {
                const t = m.samples.find((x) => x.subject === subj);
                return t ? (
                  <button
                    key={m.suite_key}
                    type="button"
                    onClick={() => onOpen(m, t)}
                    title={`${m.display_name} · ${subj}（点击查看完整表情表）`}
                    className="group relative mx-auto block w-full max-w-[148px] overflow-hidden rounded-xl border border-line bg-surface shadow-card transition-all hover:-translate-y-0.5 hover:border-line-strong hover:shadow-raised"
                  >
                    {t.is_portrait_sheet ? <PortraitCrop src={t.data_url} pixel={t.is_pixel_art} /> : <AssetThumb src={t.data_url} isPortraitSheet={false} isPixelArt={t.is_pixel_art} alt={subj} />}
                  </button>
                ) : (
                  <div key={m.suite_key} className="mx-auto flex aspect-square w-full max-w-[148px] flex-col items-center justify-center gap-1 rounded-xl border border-dashed border-line-strong bg-canvas text-[11px] text-ink-faint">
                    <ImageOff className="size-4" />
                    未包含（保留原版）
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function CoverCards({
  data,
  busy,
  onSelect,
  onOpen,
}: {
  data: ExclusiveComparisonResponse;
  busy: string | null;
  onSelect: (k: string) => void;
  onOpen: (m: ExclusiveCompareMember, t: CompareSampleTile) => void;
}) {
  const multi = data.members.filter((m) => m.enabled).length > 1;
  const cols = Math.min(data.members.length, 4);
  return (
    <div className="grid gap-3" style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))` }} data-testid="cover-cards">
      {data.members.map((m) => {
        const cover = m.local_cover_data_url ?? m.cover_url;
        return (
          <article
            key={m.suite_key}
            className={cx("flex flex-col overflow-hidden rounded-xl border-2 bg-surface shadow-card", m.enabled ? (multi ? "border-clay" : "border-pine") : "border-line")}
          >
            <div className="relative aspect-[4/3] bg-linen">
              {cover ? (
                <img src={cover} alt={`${m.display_name} 封面`} className="size-full object-cover" draggable={false} />
              ) : (
                <div className="flex size-full items-center justify-center text-ink-faint">
                  <ImageOff className="size-6" />
                </div>
              )}
              {m.enabled && (
                <span className={cx("absolute top-2 left-2 rounded px-1.5 text-[10.5px] font-semibold text-n-on-accent", multi ? "bg-clay" : "bg-pine")}>
                  {multi ? "冲突 · 已启用" : "当前启用"}
                </span>
              )}
            </div>
            <div className="flex flex-1 flex-col gap-2 p-3">
              <div className="min-w-0">
                <p className="truncate text-[13px] font-semibold text-ink" title={m.display_name}>
                  {m.display_name}
                </p>
                <p className="num truncate text-[11px] text-ink-mute">
                  {m.category} · {formatNumber(m.total_png_count)} 张 PNG
                </p>
              </div>
              {m.samples.length > 0 ? (
                <div className="grid grid-cols-4 gap-1.5">
                  {m.samples.slice(0, 4).map((t) => (
                    <button
                      key={t.asset_id}
                      type="button"
                      onClick={() => onOpen(m, t)}
                      title={t.subject}
                      className="overflow-hidden rounded-lg border border-line transition-colors hover:border-line-strong"
                    >
                      <AssetThumb src={t.data_url} isPortraitSheet={t.is_portrait_sheet} isPixelArt={t.is_pixel_art} alt={t.subject} className="!p-1" />
                    </button>
                  ))}
                </div>
              ) : (
                <p className="rounded-lg bg-canvas px-2 py-2 text-center text-[11px] text-ink-faint">没有本地 PNG 素材</p>
              )}
              <div className="mt-auto pt-1">
                <SelectButton m={m} busy={busy} onSelect={onSelect} label="选用这一套" />
              </div>
            </div>
          </article>
        );
      })}
    </div>
  );
}
