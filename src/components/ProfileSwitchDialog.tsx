import { useEffect, useState, type ReactNode } from "react";
import { ArrowRightLeft, CircleMinus, CirclePlus, Layers, TriangleAlert } from "lucide-react";
import type { ModProfile, ProfileSwitchReport } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { formatNumber } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { Button, ErrorState, Spinner } from "./ui";
import { riskSummary, useSaveSafety } from "./SaveSafety";

/** 切换方案：先 dry_run 预览最小差分（+N 启用 / -M 停用），确认后执行。 */
export function ProfileSwitchDialog({ profile, onClose }: { profile: ModProfile | null; onClose: () => void }) {
  const { bump, gameRunning } = useApp();
  const toast = useToast();
  const { confirmSaveRisk } = useSaveSafety();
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
    // V1.5 F1：切换会停用会往存档里加东西的模组 → 先提醒（可先备份切换前方案绑定的存档）
    const risks = preview?.save_content_risks ?? [];
    if (risks.length > 0) {
      const ok = await confirmSaveRisk({
        risks,
        verb: "切换",
        context: `要切到方案「${profile.name}」。`,
        boundFolder: preview?.active_bound_save_folder,
        boundFarmName: preview?.active_bound_save_farm_name,
      });
      if (!ok) return;
    }
    setApplying(true);
    try {
      const r = await api.switchProfile({ profile_id: profile.id, dry_run: false });
      toast.success(`已切换到方案「${r.profile_name}」`, `+${r.enabled_count} 启用 / -${r.disabled_count} 停用，${r.unchanged_count} 个保持不变`);
      bump();
      onClose();
    } catch (e) {
      toast.error("切换方案失败", e);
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
      title="切换模组组合方案"
      subtitle="先预览：计算最小差分，仅重命名需变化的 . 前缀"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={applying} disabled={!preview || gameRunning} onClick={apply} icon={<Layers className="size-4" />}>
            {noop ? "设为当前方案" : "应用切换"}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <div className="flex items-center gap-3 rounded-card px-3 py-2.5 bg-fill">
          <span className="h-9 w-1.5 rounded-full" style={{ background: profile.color }} />
          <div className="min-w-0">
            <p className="truncate text-callout font-semibold text-ink" title={profile.name}>{profile.name}</p>
            <p className="truncate text-caption text-ink-3">{profile.description || "无备注"}</p>
          </div>
        </div>
        {error ? (
          <ErrorState compact error={error} title="预览失败" />
        ) : !preview ? (
          <div className="py-6 text-center">
            <Spinner label="正在计算最小差分…" />
          </div>
        ) : (
          <>
            <div className="grid grid-cols-3 gap-2">
              <DiffCell icon={<CirclePlus className="size-4 text-accent-ink" />} label="将启用" value={preview.enabled_count} cls="text-accent-ink" />
              <DiffCell icon={<CircleMinus className="size-4 text-danger" />} label="将停用" value={preview.disabled_count} cls="text-danger" />
              <DiffCell icon={<Layers className="size-4 text-ink-3" />} label="保持不变" value={preview.unchanged_count} cls="text-ink-2" />
            </div>
            {preview.missing_components.length > 0 && (
              <div className="rounded-sm bg-warning-soft/60 px-3 py-2 text-caption text-warning">
                <p className="flex items-center gap-1.5 font-semibold">
                  <TriangleAlert className="size-3.5" />
                  方案中有 {preview.missing_components.length} 个组件已不在 Mods/ 中（将被忽略）
                </p>
                <p className="num mt-1 truncate text-caption">{preview.missing_components.slice(0, 4).join("、")}</p>
              </div>
            )}
            {(preview.save_content_risks?.length ?? 0) > 0 && (
              <div className="rounded-sm bg-warning-soft/60 px-3 py-2 text-caption text-ink-2" data-testid="switch-save-risk">
                <p className="flex items-center gap-1.5 font-semibold text-warning">
                  <TriangleAlert className="size-3.5" />
                  要停用的里有 {preview.save_content_risks!.length} 个会往存档里加东西
                </p>
                <p className="mt-1 line-clamp-2 break-words" title={preview.save_content_risks!.map((r) => `${r.display_name}：${riskSummary(r)}`).join("\n")}>
                  {preview.save_content_risks!.map((r) => r.display_name).join("、")}。应用前会再问你一次，可以先备份存档。
                </p>
              </div>
            )}
            {gameRunning && (
              <p className="rounded-sm bg-danger-soft px-3 py-2 text-caption text-danger">游戏运行中，无法切换方案。请先退出星露谷。</p>
            )}
          </>
        )}
      </div>
    </Modal>
  );
}

function DiffCell({ icon, label, value, cls }: { icon: ReactNode; label: string; value: number; cls: string }) {
  return (
    <div className="rounded-card px-3 py-2.5 bg-fill">
      <p className="flex items-center gap-1.5 text-caption text-ink-3">
        {icon}
        {label}
      </p>
      <p className={`num mt-0.5 text-title2 font-semibold ${cls}`}>{formatNumber(value)}</p>
    </div>
  );
}
