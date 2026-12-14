import { useEffect, useRef, useState } from "react";
import { FileArchive, PackageOpen } from "lucide-react";
import { api, isTauriRuntime, subscribeNativeDragDrop } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { useToast } from "./overlays";

const ARCHIVE_RE = /\.(zip|7z|rar)$/i;

/**
 * 全局原生拖拽蒙层：
 * - Tauri 运行时：getCurrentWebview().onDragDropEvent 拿到本地绝对路径 → stage_archive_paths
 * - 浏览器预览：HTML5 拖拽仅能拿到文件名，交给 Mock 后端模拟下载目录路径
 */
export function DropOverlay() {
  const { navigate, bump, settings } = useApp();
  const toast = useToast();
  const [active, setActive] = useState(false);
  const [names, setNames] = useState<string[]>([]);
  const [importing, setImporting] = useState(false);
  const ctx = useRef({ navigate, bump, toast, settings });
  ctx.current = { navigate, bump, toast, settings };

  const stage = async (paths: string[]) => {
    const archives = paths.filter((p) => ARCHIVE_RE.test(p));
    const { toast: t, navigate: nav, bump: b, settings: st } = ctx.current;
    if (archives.length === 0) {
      t.warning("未识别到模组压缩包", "仅支持 .zip / .7z / .rar 格式");
      return;
    }
    setImporting(true);
    try {
      const items = await api.stageArchivePaths({ paths: archives, default_category: st?.default_new_mod_category ?? null });
      t.push({
        tone: "success",
        title: `已导入 ${items.length} 个压缩包到待安装`,
        message: items.map((i) => i.filename).slice(0, 3).join("、") + (items.length > 3 ? " 等" : ""),
        action: { label: "前往待安装", onClick: () => nav("updates", { tab: "staging" }) },
      });
      nav("updates", { tab: "staging" });
      b();
    } catch (e) {
      t.error("导入压缩包失败", e);
    } finally {
      setImporting(false);
    }
  };
  const stageRef = useRef(stage);
  stageRef.current = stage;

  useEffect(() => {
    if (isTauriRuntime()) {
      let un: (() => void) | null = null;
      let disposed = false;
      subscribeNativeDragDrop((ev) => {
        if (ev.type === "enter") {
          const arch = ev.paths.filter((p) => ARCHIVE_RE.test(p));
          setNames(arch.map((p) => p.split(/[\\/]/).pop() ?? p));
          setActive(true);
        } else if (ev.type === "leave") {
          setActive(false);
        } else if (ev.type === "drop") {
          setActive(false);
          void stageRef.current(ev.paths);
        }
      })
        .then((u) => (disposed ? u() : (un = u)))
        .catch(() => undefined);
      return () => {
        disposed = true;
        un?.();
      };
    }
    // 浏览器预览模式：HTML5 拖拽
    let depth = 0;
    const hasFiles = (e: DragEvent) => !!e.dataTransfer && Array.from(e.dataTransfer.types).includes("Files");
    const onEnter = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth++;
      setNames([]);
      setActive(true);
    };
    const onOver = (e: DragEvent) => {
      if (hasFiles(e)) e.preventDefault();
    };
    const onLeave = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      depth = Math.max(0, depth - 1);
      if (depth === 0) setActive(false);
    };
    const onDrop = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth = 0;
      setActive(false);
      const files = Array.from(e.dataTransfer?.files ?? []);
      const dir = ctx.current.settings?.downloads_dir ?? "C:\\Users\\Player\\Downloads";
      void stageRef.current(files.map((f) => `${dir}\\${f.name}`));
    };
    window.addEventListener("dragenter", onEnter);
    window.addEventListener("dragover", onOver);
    window.addEventListener("dragleave", onLeave);
    window.addEventListener("drop", onDrop);
    return () => {
      window.removeEventListener("dragenter", onEnter);
      window.removeEventListener("dragover", onOver);
      window.removeEventListener("dragleave", onLeave);
      window.removeEventListener("drop", onDrop);
    };
  }, []);

  if (!active && !importing) return null;
  return (
    <div className="pointer-events-none fixed inset-0 z-[100] flex animate-fade-in items-center justify-center bg-[#2b2620]/35 p-10 backdrop-blur-[3px]">
      <div className="paper relative flex w-full max-w-[620px] animate-pop-in flex-col items-center rounded-[28px] border-[3px] border-dashed border-pine bg-canvas/95 px-10 py-12 text-center shadow-raised">
        <div className="absolute inset-3 rounded-[20px] border border-pine-line/70" />
        <div className="relative mb-5 flex size-20 items-center justify-center rounded-[22px] bg-pine text-n-on-accent shadow-[0_10px_30px_-8px_rgba(47,107,79,0.6)]">
          <PackageOpen className="size-10" />
          <span className="absolute -right-2 -bottom-2 flex size-8 items-center justify-center rounded-xl border-2 border-canvas bg-amber text-n-on-warn">
            <FileArchive className="size-4" />
          </span>
        </div>
        <p className="relative text-[20px] font-semibold tracking-tight text-ink">
          {importing ? "正在导入待安装…" : "松开鼠标即可导入模组压缩包到待安装"}
        </p>
        <p className="relative mt-2 text-[13px] text-ink-soft">支持多选与自动拆平嵌套目录 · .zip / .7z / .rar</p>
        <p className="relative mt-1 text-[12px] text-ink-mute">自动识别：本体更新 → 独立汉化 → 覆盖汉化 → 新模组，安装前可逐项确认</p>
        {names.length > 0 && (
          <div className="relative mt-5 flex max-w-full flex-wrap justify-center gap-1.5">
            {names.slice(0, 6).map((n) => (
              <span key={n} className="num max-w-[260px] truncate rounded-lg border border-pine-line bg-pine-soft px-2 py-1 text-[11.5px] text-pine">
                {n}
              </span>
            ))}
            {names.length > 6 && <span className="text-[12px] text-ink-mute">+{names.length - 6}</span>}
          </div>
        )}
      </div>
    </div>
  );
}
