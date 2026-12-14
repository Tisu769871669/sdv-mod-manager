// V1.2 · 全库简介批量同步 / 批量汉化（Library 工具栏 + 设置页共用）
import { useState } from "react";
import { BookText, CircleCheck, Languages, TriangleAlert } from "lucide-react";
import type { SettingsPublic, TranslateSummariesResult } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatNumber } from "../lib/format";
import { Modal, ModalIcon, useToast } from "./overlays";
import { avatarStore } from "./ModAvatar";
import { Button, Segmented } from "./ui";

export type SummaryEngine = "auto" | "openai_compatible" | "ollama" | "mymemory";

export const ENGINE_OPTIONS: { value: SummaryEngine; label: string; hint: string }[] = [
  { value: "auto", label: "自动优选", hint: "已配置 OpenAI 兼容 API 时优先使用，否则依次尝试本地 Ollama → MyMemory" },
  { value: "openai_compatible", label: "OpenAI 兼容 API", hint: "DeepSeek / 通义 / GPT 等，速度快、译文最通顺（需在设置中填写 API Key）" },
  { value: "ollama", label: "本地 Ollama", hint: "离线本地大模型，免费不限量（需先启动 Ollama）" },
  { value: "mymemory", label: "免费 MyMemory 兜底", hint: "无需配置，但有每日额度限制，译文较生硬" },
];

const ENGINE_SHORT: Record<string, string> = {
  auto: "自动优选",
  openai_compatible: "OpenAI 兼容 API",
  ollama: "本地 Ollama",
  mymemory: "MyMemory",
};

/** engine_used 可能带模型后缀（如 openai_compatible:deepseek-chat） */
export function engineLabel(engineUsed: string | null | undefined): string {
  if (!engineUsed) return "—";
  const [base, model] = engineUsed.split(":", 2);
  const name = ENGINE_SHORT[base] ?? base;
  return model ? `${name} · ${model}` : name;
}

export const SUMMARY_SOURCE: Record<string, { label: string; cls: string }> = {
  manifest_cn: { label: "原版中文", cls: "border-pine-line bg-pine-soft text-pine" },
  translated: { label: "已机翻", cls: "border-mist-line bg-mist-soft text-mist" },
  user: { label: "手动编辑", cls: "border-amber-line bg-amber-soft text-amber-ink" },
};

export function SummarySourcePill({ source, className }: { source: string | null | undefined; className?: string }) {
  if (!source) return null;
  const s = SUMMARY_SOURCE[source] ?? { label: source, cls: "border-line bg-linen text-ink-soft" };
  return <span className={cx("inline-flex h-[18px] shrink-0 items-center rounded border px-1.5 text-[10.5px] font-medium", s.cls, className)}>{s.label}</span>;
}

/** Mod 行下方的一行中文功能简介 */
export function SummaryLine({ text, className }: { text: string | null | undefined; className?: string }) {
  if (!text) return null;
  return (
    <p className={cx("mt-0.5 line-clamp-1 text-[11.5px] leading-[1.45] text-ink-soft/80", className)} title={text} data-testid="summary-zh">
      {text}
    </p>
  );
}

/** 当前机翻引擎配置状态的一句话说明 */
export function engineStatusText(s: SettingsPublic | null | undefined): string {
  if (!s) return "";
  if (s.has_llm_api_key) return `已配置 OpenAI 兼容 API（${s.llm_model}），「自动优选」将优先使用它`;
  if (s.ollama_base_url && s.ollama_model) return `未配置 OpenAI 兼容 API Key；「自动优选」将尝试本地 Ollama（${s.ollama_model}），失败再用 MyMemory`;
  return "未配置 OpenAI 兼容 API 与 Ollama，将使用免费 MyMemory（有限额、较慢）";
}

/**
 * 批量拉简介 / 批量汉化简介的共享逻辑。
 * 返回操作函数与需要挂载到页面中的弹窗节点。
 */
export function useSummaryBatch() {
  const { bump } = useApp();
  const toast = useToast();
  const [syncing, setSyncing] = useState(false);
  const [translateOpen, setTranslateOpen] = useState(false);

  const syncSummaries = async () => {
    setSyncing(true);
    try {
      const r = await api.syncSuiteSummaries({ include_thumbnails: true });
      avatarStore.invalidateAll();
      toast.push({
        tone: r.failed ? "warning" : "success",
        title: `已同步 ${formatNumber(r.fetched_count)} 个 Mod 简介，跳过已缓存 ${formatNumber(r.skipped_cached)} 个`,
        message: `共 ${formatNumber(r.total_targets)} 个 Nexus Mod${r.failed ? ` · ${r.failed} 个失败（可稍后重试）` : ""} · 封面图已一并更新`,
        action: { label: "批量汉化简介", onClick: () => setTranslateOpen(true) },
        duration: 7000,
      });
      bump();
    } catch (e) {
      toast.error("批量拉取简介失败", e);
    } finally {
      setSyncing(false);
    }
  };

  const modal = <TranslateSummariesModal open={translateOpen} onClose={() => setTranslateOpen(false)} onTranslated={bump} />;
  return { syncing, syncSummaries, openTranslate: () => setTranslateOpen(true), modal };
}

type LimitMode = "all" | "50";

export function TranslateSummariesModal({ open, onClose, onTranslated }: { open: boolean; onClose: () => void; onTranslated: () => void }) {
  const { settings } = useApp();
  const toast = useToast();
  const [engine, setEngine] = useState<SummaryEngine>("auto");
  const [limit, setLimit] = useState<LimitMode>("50");
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<TranslateSummariesResult | null>(null);
  const [totalDone, setTotalDone] = useState(0);

  if (!open) return null;

  const close = () => {
    if (running) return;
    setResult(null);
    setTotalDone(0);
    onClose();
  };

  const run = async () => {
    setRunning(true);
    try {
      const r = await api.translateSuiteSummaries({ engine, force: false, limit: limit === "50" ? 50 : null });
      setResult(r);
      setTotalDone((n) => n + r.translated_count);
      onTranslated();
      if (r.translated_count === 0 && r.failed > 0) toast.error("批量汉化失败", r.errors[0] ?? "翻译引擎未返回结果");
    } catch (e) {
      toast.error("批量汉化简介失败", e);
    } finally {
      setRunning(false);
    }
  };

  const engineHint = ENGINE_OPTIONS.find((o) => o.value === engine)?.hint;

  return (
    <Modal
      open
      onClose={close}
      width="max-w-[520px]"
      icon={
        <ModalIcon tone="mist">
          <Languages className="size-4" />
        </ModalIcon>
      }
      title="批量汉化 Mod 英文简介"
      subtitle="把英文功能简介翻译成一句中文，列表与「简介」页签立即显示；原版中文与手动编辑的简介不会被覆盖"
      footer={
        result ? (
          <>
            <Button variant="ghost" onClick={close} disabled={running}>
              完成
            </Button>
            {result.remaining_untranslated > 0 && (
              <Button variant="primary" icon={<Languages className="size-4" />} loading={running} onClick={run} data-testid="translate-continue">
                继续翻译剩余 {formatNumber(result.remaining_untranslated)} 条
              </Button>
            )}
          </>
        ) : (
          <>
            <Button variant="ghost" onClick={close} disabled={running}>
              取消
            </Button>
            <Button variant="primary" icon={<Languages className="size-4" />} loading={running} onClick={run} data-testid="translate-start">
              开始汉化
            </Button>
          </>
        )
      }
    >
      {!result ? (
        <div className="space-y-4">
          <div>
            <p className="mb-1.5 text-[12px] font-semibold text-ink-soft">翻译引擎</p>
            <div className="grid grid-cols-2 gap-1.5">
              {ENGINE_OPTIONS.map((o) => (
                <button
                  key={o.value}
                  type="button"
                  aria-pressed={engine === o.value}
                  onClick={() => setEngine(o.value)}
                  className={cx(
                    "flex h-9 items-center gap-2 rounded-lg border px-2.5 text-left text-[12.5px] transition-colors",
                    engine === o.value ? "border-pine bg-pine-soft font-semibold text-pine" : "border-line bg-surface text-ink-soft hover:border-line-strong",
                  )}
                >
                  <span className={cx("size-3 shrink-0 rounded-full border-2", engine === o.value ? "border-pine bg-pine shadow-[inset_0_0_0_2px_#fff]" : "border-line-strong")} />
                  {o.label}
                </button>
              ))}
            </div>
            <p className="mt-1.5 text-[11.5px] leading-relaxed text-ink-mute">{engineHint}</p>
          </div>
          <div>
            <p className="mb-1.5 text-[12px] font-semibold text-ink-soft">本次数量</p>
            <Segmented
              size="sm"
              value={limit}
              onChange={setLimit}
              items={[
                { value: "50" as const, label: "每次 50 条 · 断点续翻" },
                { value: "all" as const, label: "全部未汉化" },
              ]}
            />
          </div>
          {settings && <p className="rounded-lg border border-line bg-canvas px-3 py-2 text-[11.5px] leading-relaxed text-ink-mute">{engineStatusText(settings)}</p>}
        </div>
      ) : (
        <TranslateResult r={result} totalDone={totalDone} />
      )}
    </Modal>
  );
}

function TranslateResult({ r, totalDone }: { r: TranslateSummariesResult; totalDone: number }) {
  const done = r.remaining_untranslated === 0;
  return (
    <div className="space-y-3" data-testid="translate-result">
      <div className={cx("flex items-center gap-2 rounded-lg border px-3 py-2 text-[12.5px]", done ? "border-pine-line bg-pine-soft text-pine" : "border-mist-line bg-mist-soft text-mist")}>
        {done ? <CircleCheck className="size-4 shrink-0" /> : <BookText className="size-4 shrink-0" />}
        <span className="min-w-0 flex-1">
          {done ? "全部英文简介已汉化完成" : `本批已完成，还剩 ${formatNumber(r.remaining_untranslated)} 条未汉化，可随时继续`}
        </span>
        <span className="shrink-0 text-[11px] opacity-80">引擎：{engineLabel(r.engine_used)}</span>
      </div>
      <div className="grid grid-cols-3 gap-2">
        <ResultStat label="本次已翻译" value={r.translated_count} tone="text-pine" />
        <ResultStat label="跳过原版中文/已有" value={r.skipped_already_cn} />
        <ResultStat label="剩余未汉化" value={r.remaining_untranslated} tone={r.remaining_untranslated > 0 ? "text-amber-ink" : undefined} />
      </div>
      {totalDone > r.translated_count && <p className="num text-[11.5px] text-ink-mute">本次会话累计翻译 {formatNumber(totalDone)} 条</p>}
      {r.failed > 0 && (
        <div className="rounded-lg border border-clay-line bg-clay-soft/60 px-3 py-2 text-[11.5px] text-clay-ink">
          <p className="mb-1 flex items-center gap-1 font-semibold">
            <TriangleAlert className="size-3.5" /> {r.failed} 条翻译失败（下次继续时会重试）
          </p>
          <ul className="scroll-thin max-h-[88px] space-y-0.5 overflow-y-auto">
            {r.errors.slice(0, 8).map((e) => (
              <li key={e} className="truncate" title={e}>
                · {e}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

function ResultStat({ label, value, tone }: { label: string; value: number; tone?: string }) {
  return (
    <div className="rounded-lg border border-line bg-surface px-3 py-2">
      <p className={cx("num text-[20px] leading-tight font-semibold", tone ?? "text-ink")}>{formatNumber(value)}</p>
      <p className="text-[11px] text-ink-mute">{label}</p>
    </div>
  );
}
