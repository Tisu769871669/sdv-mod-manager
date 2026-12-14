import { useEffect, useState, type ReactNode } from "react";
import { ArrowRightLeft, CircleMinus, CirclePlus, Layers, TriangleAlert } from "lucide-react";
import type { ModProfile, ProfileSwitchReport } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { formatNumber } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { Button, ErrorState, Spinner } from "./ui";

/** 切换预设：先 dry_run 预览最小差分（+N 启用 / -M 禁用），确认后执行。 */
export function ProfileSwitchDialog({ profile, onClose }: { profile: ModProfile | null; onClose: () => void }) {
  const { bump, gameRunning } = useApp();
  const toast = useToast();
  const [preview, setPreview] = useState<ProfileSwitchReport | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [applying, setApplying] = useState(false);

  useEffect(() => {
    setPreview(null);
    setError(null);
    if (!profile) return;
    let alive = true;
    api
      .switchProfile({ profile_id: profile.id, dry_run: true })
      .then((r) => alive && setPreview(r))
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
  }, [profile]);

  if (!profile) return null;
  const apply = async () => {
    setApplying(true);
    try {
      const r = await api.switchProfile({ profile_id: profile.id, dry_run: false });
      toast.success(`已切换到预设「${r.profile_name}」`, `+${r.enabled_count} 启用 / -${r.disabled_count} 禁用，${r.unchanged_count} 个保持不变`);
      bump();
      onClose();
    } catch (e) {
      toast.error("切换预设失败", e);
    } finally {
      setApplying(false);
    }
  };
  const noop = preview && preview.enabled_count + preview.disabled_count === 0;
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-md"
      icon={
        <ModalIcon>
          <ArrowRightLeft className="size-4" />
        </ModalIcon>
      }
      title="切换 Mod 组合预设"
      subtitle="Dry-Run 预演：计算最小差分，仅重命名需变化的 . 前缀"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={applying} disabled={!preview || gameRunning} onClick={apply} icon={<Layers className="size-4" />}>
            {noop ? "设为当前预设" : "应用切换"}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <div className="flex items-center gap-3 rounded-xl border border-line bg-canvas px-3 py-2.5">
          <span className="h-9 w-1.5 rounded-full" style={{ background: profile.color }} />
          <div className="min-w-0">
            <p className="truncate text-[14px] font-semibold text-ink">{profile.name}</p>
            <p className="truncate text-[12px] text-ink-mute">{profile.description || "无备注"}</p>
          </div>
        </div>
        {error ? (
          <ErrorState compact error={error} title="预演失败" />
        ) : !preview ? (
          <div className="py-6 text-center">
            <Spinner label="正在计算最小差分…" />
          </div>
        ) : (
          <>
            <div className="grid grid-cols-3 gap-2">
              <DiffCell icon={<CirclePlus className="size-4 text-pine" />} label="将启用" value={preview.enabled_count} cls="text-pine" />
              <DiffCell icon={<CircleMinus className="size-4 text-clay" />} label="将禁用" value={preview.disabled_count} cls="text-clay" />
              <DiffCell icon={<Layers className="size-4 text-ink-mute" />} label="保持不变" value={preview.unchanged_count} cls="text-ink-soft" />
            </div>
            {preview.missing_components.length > 0 && (
              <div className="rounded-lg border border-amber-line bg-amber-soft/60 px-3 py-2 text-[12px] text-amber-ink">
                <p className="flex items-center gap-1.5 font-semibold">
                  <TriangleAlert className="size-3.5" />
                  预设中有 {preview.missing_components.length} 个组件已不在 Mods/ 中（将被忽略）
                </p>
                <p className="num mt-1 truncate text-[11px]">{preview.missing_components.slice(0, 4).join("、")}</p>
              </div>
            )}
            {gameRunning && (
              <p className="rounded-lg border border-clay-line bg-clay-soft px-3 py-2 text-[12px] text-clay-ink">游戏运行中，无法切换预设。请先退出星露谷。</p>
            )}
          </>
        )}
      </div>
    </Modal>
  );
}

function DiffCell({ icon, label, value, cls }: { icon: ReactNode; label: string; value: number; cls: string }) {
  return (
    <div className="rounded-xl border border-line bg-surface px-3 py-2.5">
      <p className="flex items-center gap-1.5 text-[11.5px] text-ink-mute">
        {icon}
        {label}
      </p>
      <p className={`num mt-0.5 text-[22px] font-semibold ${cls}`}>{formatNumber(value)}</p>
    </div>
  );
}
