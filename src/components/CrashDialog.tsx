// 游戏闪退后的提示：管家的判断依据 + 两个入口（看日志医生怎么说 / 开始二分排查）。
import { Bug, FileText, SearchCheck } from "lucide-react";
import { useApp } from "../lib/app-context";
import { formatBeijingShort } from "../lib/format";
import { Modal, ModalIcon } from "./overlays";
import { Button } from "./ui";

export function CrashDialog() {
  const { crashNotice: v, dismissCrashNotice, navigate } = useApp();
  if (!v) return null;
  const go = (tab: "log" | "crash") => {
    dismissCrashNotice();
    navigate("diagnostics", { tab });
  };
  return (
    <Modal
      open
      onClose={dismissCrashNotice}
      width="max-w-[560px]"
      tone="warning"
      icon={
        <ModalIcon tone="warning">
          <Bug className="size-4" />
        </ModalIcon>
      }
      title={v.title_zh}
      subtitle={`${formatBeijingShort(v.exited_at)} 退出 · 管家根据退出方式和 SMAPI 日志判断`}
      footer={
        <>
          <Button variant="ghost" onClick={dismissCrashNotice}>
            知道了
          </Button>
          <Button variant="secondary" icon={<FileText className="size-4" />} onClick={() => go("log")} data-testid="crash-open-log">
            看日志医生怎么说
          </Button>
          <Button variant="primary" icon={<SearchCheck className="size-4" />} onClick={() => go("crash")} data-testid="crash-start-bisect">
            开始二分排查
          </Button>
        </>
      }
    >
      <div className="space-y-3" data-testid="crash-dialog">
        <ul className="space-y-1 text-footnote text-ink-2">
          {v.reasons.map((r) => (
            <li key={r} className="flex gap-2">
              <span className="mt-[7px] size-1 shrink-0 rounded-full bg-ink-4" />
              <span className="min-w-0 break-words">{r}</span>
            </li>
          ))}
        </ul>
        {v.excerpt.length > 0 && (
          <div className="rounded-ctl bg-fill px-3 py-2">
            <p className="mb-1 text-caption text-ink-3">日志最后几条报错</p>
            <pre className="mono max-h-[140px] overflow-auto text-caption break-words whitespace-pre-wrap text-ink-2">{v.excerpt.slice(-4).join("\n")}</pre>
          </div>
        )}
        <p className="text-footnote text-ink-3">
          先看看日志医生能不能直接认出原因；认不出来，就用二分排查：每次停掉一半模组试一下，十来轮就能找出是哪个模组，结束后一键恢复原样。
        </p>
      </div>
    </Modal>
  );
}
