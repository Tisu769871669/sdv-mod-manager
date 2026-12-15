// 日志医生：规则库归并后的问题清单（大白话 + 可点的修法）与「分享日志」二次确认上传。
import { useState } from "react";
import { Bell, CircleAlert, Copy, ExternalLink, Link2, Share2, Stethoscope, TriangleAlert, Wrench } from "lucide-react";
import type { SmapiLogIssue, UploadSmapiLogResponse } from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatNumber } from "../lib/format";
import { LOG_FIX } from "../lib/labels";
import { Modal, ModalIcon, useToast } from "./overlays";
import { useModActions } from "./DisableImpactModal";
import { Badge, Button, Checkbox } from "./ui";

interface FixAction {
  label: string;
  run: () => unknown;
  needsGameClosed?: boolean;
}

function useFixActions(i: SmapiLogIssue): FixAction[] {
  const { openSuite, navigate, overview } = useApp();
  const { toggle, uninstall } = useModActions();
  const keys = i.fix_suite_keys.length ? i.fix_suite_keys : i.suite_keys;
  const first = keys[0];
  const name = i.mod_names[0] ?? "这个模组";
  const search: FixAction = { label: `手动搜索「${name}」`, run: () => navigate("search", { tab: "online", search: name }) };
  const nameOf = (k: number) => (i.suite_keys.length === i.mod_names.length || i.fix_suite_keys.length === i.mod_names.length ? i.mod_names[k] : null) ?? `第 ${k + 1} 个`;
  switch (i.fix_kind) {
    case "enable_dependency":
      return keys.length
        ? [{ label: LOG_FIX.enable_dependency, needsGameClosed: true, run: () => toggle({ target_type: "suite", targets: keys, enable: true, label: i.target_ids.join("、") || "前置" }) }]
        : [{ label: LOG_FIX.install_dependency, run: () => navigate("diagnostics", { tab: "deps" }) }];
    case "install_dependency":
      return [{ label: LOG_FIX.install_dependency, run: () => navigate("diagnostics", { tab: "deps" }) }];
    case "update_mod":
      return first ? [{ label: LOG_FIX.update_mod, run: () => navigate("updates", { tab: "queue", suiteKey: first }) }] : [search];
    case "update_smapi":
      return [{ label: LOG_FIX.update_smapi, run: () => openExternalUrl(overview?.smapi_update_url || "https://smapi.io") }];
    case "update_game":
      return [];
    case "disable_duplicate":
      return first ? [{ label: LOG_FIX.disable_duplicate, run: () => openSuite(first, "components") }] : [search];
    case "disable_conflict":
      return i.fix_suite_keys.slice(0, 2).map((k, idx) => ({
        label: `停用「${nameOf(idx)}」`,
        needsGameClosed: true,
        run: () => toggle({ target_type: "suite", targets: [k], enable: false, label: nameOf(idx) }),
      }));
    case "open_config":
      return first ? [{ label: LOG_FIX.open_config, run: () => openSuite(first, "config") }] : [search];
    case "view_compat":
      return first ? [{ label: LOG_FIX.view_compat, run: () => openSuite(first, "guide") }] : [search];
    case "reinstall_mod":
      return [{ label: LOG_FIX.reinstall_mod, run: () => navigate("search", { tab: "online", search: name }) }];
    case "remove_mod":
      return first ? [{ label: LOG_FIX.remove_mod, needsGameClosed: true, run: () => uninstall([{ suite_key: first, display_name: name }]) }] : [search];
    case "open_mod":
    default:
      return first ? [{ label: LOG_FIX.open_mod, run: () => openSuite(first) }] : [search];
  }
}

function IssueRow({ issue: i }: { issue: SmapiLogIssue }) {
  const { openSuite, gameRunning } = useApp();
  const actions = useFixActions(i);
  const [busy, setBusy] = useState<number | null>(null);
  const tone = i.severity === "error" ? "danger" : i.severity === "warning" ? "warning" : "neutral";
  const extraOpen = i.fix_kind !== "open_mod" && i.suite_keys[0] && !["view_compat", "open_config", "disable_duplicate"].includes(i.fix_kind);
  return (
    <li className={cx("rounded-card px-4 py-3", tone === "danger" ? "bg-danger-soft" : tone === "warning" ? "bg-warning-soft" : "bg-fill")} data-testid="log-issue" data-rule={i.rule_id}>
      <div className="flex min-w-0 items-center gap-2">
        {tone === "danger" ? <CircleAlert className="size-4 shrink-0 text-danger" /> : tone === "warning" ? <TriangleAlert className="size-4 shrink-0 text-warning" /> : <Bell className="size-4 shrink-0 text-ink-3" />}
        <span className="min-w-0 truncate text-footnote font-semibold text-ink" title={i.title_zh}>{i.title_zh}</span>
        {i.count > 1 && (
          <Badge size="xs" tone={tone} title={`同一个问题在日志里出现了 ${i.count} 次`}>
            {formatNumber(i.count)} 次
          </Badge>
        )}
      </div>
      <p className="mt-1.5 text-callout break-words text-ink">{i.what_zh}</p>
      <dl className="mt-1 space-y-0.5 text-footnote break-words text-ink-2">
        <div className="flex gap-1">
          <dt className="shrink-0 text-ink-3">原因：</dt>
          <dd className="min-w-0">{i.cause_zh}</dd>
        </div>
        <div className="flex gap-1">
          <dt className="shrink-0 text-ink-3">怎么修：</dt>
          <dd className="min-w-0">{i.fix_zh}</dd>
        </div>
      </dl>
      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        {actions.map((a, idx) => (
          <Button
            key={a.label}
            size="xs"
            variant={idx === 0 ? (tone === "danger" ? "tinted" : "secondary") : "secondary"}
            icon={<Wrench className="size-3" />}
            loading={busy === idx}
            disabled={!!a.needsGameClosed && gameRunning}
            title={a.needsGameClosed && gameRunning ? "游戏还开着，先退出游戏" : a.label}
            className="max-w-full"
            data-testid="log-fix"
            onClick={async () => {
              setBusy(idx);
              try {
                await a.run();
              } finally {
                setBusy(null);
              }
            }}
          >
            <span className="min-w-0 truncate">{a.label}</span>
          </Button>
        ))}
        {extraOpen && (
          <Button size="xs" variant="ghost" onClick={() => openSuite(i.suite_keys[0])}>
            打开这个模组
          </Button>
        )}
      </div>
      <details className="mt-1.5">
        <summary className="cursor-pointer text-caption text-ink-3 select-none">
          查看日志原文（第 {i.line_numbers.slice(0, 5).join("、")}
          {i.line_numbers.length > 5 ? " 等" : ""} 行）
        </summary>
        <p className="num mt-1 text-caption leading-relaxed break-words whitespace-pre-wrap text-ink-3 select-text">{i.sample}</p>
      </details>
    </li>
  );
}

export function LogIssueList({ issues }: { issues: SmapiLogIssue[] }) {
  const [all, setAll] = useState(false);
  const errors = issues.filter((i) => i.severity === "error").length;
  const shown = all ? issues : issues.slice(0, 6);
  return (
    <section className="card mb-4" aria-label="日志医生的诊断" data-testid="log-issues">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-sep px-5 py-3">
        <Stethoscope className="size-5 shrink-0 text-ink-3" />
        <div className="min-w-[180px] flex-1">
          <p className="text-callout font-semibold text-ink">诊断结果：{issues.length ? `${issues.length} 个问题` : "没发现问题"}</p>
          <p className="text-footnote text-ink-3">{issues.length ? `其中 ${errors} 个会让模组失效；同一个问题多次出现已合并` : "上次游戏的日志里没有需要处理的问题"}</p>
        </div>
      </div>
      {issues.length > 0 && (
        <ul className="grid grid-cols-1 gap-2.5 p-3 xl:grid-cols-2">
          {shown.map((i, idx) => (
            <IssueRow key={`${i.rule_id}-${idx}`} issue={i} />
          ))}
        </ul>
      )}
      {issues.length > 6 && (
        <div className="border-t border-sep px-5 py-2">
          <Button size="xs" variant="ghost" onClick={() => setAll((v) => !v)}>
            {all ? "收起" : `展开全部 ${issues.length} 个问题`}
          </Button>
        </div>
      )}
    </section>
  );
}

/** 分享日志：点击 → 弹窗说明 + 勾选知情 → 确认后才上传到 smapi.io/log */
export function ShareLogButton({ logPath }: { logPath: string | null }) {
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [redact, setRedact] = useState(true);
  const [agree, setAgree] = useState(false);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<UploadSmapiLogResponse | null>(null);
  const close = () => {
    setOpen(false);
    setAgree(false);
    setResult(null);
  };
  const upload = async () => {
    setBusy(true);
    try {
      const r = await api.uploadSmapiLog({ log_path: logPath, confirmed: true, redact_username: redact });
      setResult(r);
    } catch (e) {
      toast.error("日志没传上去", e);
    } finally {
      setBusy(false);
    }
  };
  const copy = () =>
    void navigator.clipboard?.writeText(result!.url).then(
      () => toast.success("链接已复制", "发给帮你看问题的人就行"),
      () => toast.warning("复制失败，请手动选中链接复制"),
    );
  return (
    <>
      <Button size="sm" variant="secondary" icon={<Share2 className="size-3.5" />} onClick={() => setOpen(true)} data-testid="share-log">
        分享日志
      </Button>
      <Modal
        open={open}
        onClose={close}
        width="max-w-[560px]"
        tone={result ? "default" : "warning"}
        icon={
          <ModalIcon tone={result ? "accent" : "warning"}>
            <Link2 className="size-4" />
          </ModalIcon>
        }
        title={result ? "分享链接拿到了" : "把日志上传到 smapi.io？"}
        subtitle={result ? "把链接发给群友或模组作者，他们就能看到完整日志" : "只会在你点「确认上传」后上传，不会自动上传"}
        footer={
          result ? (
            <>
              <Button variant="ghost" onClick={close}>
                完成
              </Button>
              <Button variant="secondary" icon={<ExternalLink className="size-4" />} onClick={() => openExternalUrl(result.url)}>
                在浏览器打开
              </Button>
              <Button variant="primary" icon={<Copy className="size-4" />} onClick={copy}>
                复制链接
              </Button>
            </>
          ) : (
            <>
              <Button variant="ghost" onClick={close}>
                取消
              </Button>
              <Button variant="primary" loading={busy} disabled={!agree} onClick={upload} data-testid="share-log-confirm">
                确认上传
              </Button>
            </>
          )
        }
      >
        {result ? (
          <div className="space-y-2">
            <input
              readOnly
              value={result.url}
              aria-label="分享链接"
              onFocus={(e) => e.currentTarget.select()}
              className="num h-9 w-full rounded-ctl bg-fill px-3 text-footnote text-ink shadow-keyline outline-none focus:shadow-focus-ring"
              data-testid="share-log-url"
            />
            <p className="text-footnote text-ink-3">{result.retention_note}</p>
            {result.redacted && <p className="text-footnote text-ink-3">上传前已把日志里的电脑用户名换成了「&lt;用户名&gt;」。</p>}
          </div>
        ) : (
          <div className="space-y-3 text-callout text-ink-2">
            <p>会把这份游戏日志上传到 smapi.io（SMAPI 官方的日志分析网站），得到一个分享链接。拿到链接的人都能看到日志全文，网站说明日志会保存约 30 天。</p>
            <p className="rounded-ctl bg-warning-soft px-3 py-2 text-footnote">注意：日志里的文件路径可能带着你的电脑用户名（例如 C:\Users\你的名字\…），以及你装了哪些模组。日志里也可能还有你自定义文件夹的名字（例如 D:\小明的文档），这部分不会自动隐藏。</p>
            <Checkbox checked={redact} onChange={setRedact} label="上传前隐藏电脑用户名（推荐）" />
            <Checkbox checked={agree} onChange={setAgree} label="我知道上传后，拿到链接的人都能看到这份日志" />
          </div>
        )}
      </Modal>
    </>
  );
}
