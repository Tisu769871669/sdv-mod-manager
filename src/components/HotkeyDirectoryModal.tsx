import { Fragment, useEffect, useMemo, useState } from "react";
import { Keyboard, Radar, Wrench, Zap } from "lucide-react";
import type { GlobalHotkeyEntry, GlobalHotkeysResponse } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatNumber } from "../lib/format";
import { Modal, ModalIcon } from "./overlays";
import { Badge, Button, EmptyState, ErrorState, LoadingBlock, SearchBox, Segmented, Stat } from "./ui";

/** 把 SMAPI KeybindList 字符串（"LeftShift + F1, ControllerBack"）拆成实体键盘帽。 */
export function Keycaps({
  binding,
  tone = "default",
  size = "md",
}: {
  binding: string;
  tone?: "default" | "danger" | "mute";
  size?: "sm" | "md";
}) {
  const alts = binding
    .split(",")
    .map((a) => a.split("+").map((t) => t.trim()).filter(Boolean))
    .filter((a) => a.length > 0);
  const cap = cx("keycap", tone === "danger" && "keycap-danger", tone === "mute" && "keycap-mute", size === "sm" && "!h-[21px] !min-w-[21px] !px-1.5 !text-caption");
  if (alts.length === 0 || (alts.length === 1 && alts[0].length === 1 && /^none$/i.test(alts[0][0])))
    return <kbd className={cx("keycap keycap-mute", size === "sm" && "!h-[21px] !text-caption")}>未绑定</kbd>;
  return (
    <span className="inline-flex flex-wrap items-center gap-1">
      {alts.map((combo, i) => (
        <Fragment key={i}>
          {i > 0 && <span className="px-0.5 text-caption text-ink-4">或</span>}
          {combo.map((k, j) => (
            <Fragment key={j}>
              {j > 0 && <span className="text-caption font-semibold text-ink-4">+</span>}
              <kbd className={cap}>{k}</kbd>
            </Fragment>
          ))}
        </Fragment>
      ))}
    </span>
  );
}

type Filter = "all" | "conflicts" | "enabled";

/** 单字符查询只匹配按键本身（避免搜 "P" 命中所有带 p 的模组名）。 */
function matches(e: GlobalHotkeyEntry, q: string): boolean {
  if (!q) return true;
  const tokens = e.binding.split(/[,+]/).map((t) => t.trim().toLowerCase());
  if (tokens.includes(q)) return true;
  if (q.length === 1) return false;
  return [e.binding, e.display_name, e.label_zh ?? "", e.config_key, e.component_name].some((x) => x.toLowerCase().includes(q));
}

/** 全局快捷键速查 & 冲突雷达 */
export function HotkeyDirectoryModal({ open, onClose, onLoaded }: { open: boolean; onClose: () => void; onLoaded?: (r: GlobalHotkeysResponse) => void }) {
  const { openSuite, version } = useApp();
  const [data, setData] = useState<GlobalHotkeysResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [tick, setTick] = useState(0);

  useEffect(() => {
    if (!open) return;
    let alive = true;
    setError(null);
    api
      .listAllHotkeys()
      .then((r) => {
        if (!alive) return;
        setData(r);
        onLoaded?.(r);
      })
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, version, tick]);

  const q = query.trim().toLowerCase();
  const rows = useMemo(() => {
    if (!data) return [];
    return data.items.filter((e) => (filter === "conflicts" ? e.has_conflict : filter === "enabled" ? e.enabled : true) && matches(e, q));
  }, [data, filter, q]);
  const conflictCards = useMemo(() => {
    if (!data || filter === "enabled") return [];
    return data.conflicts.filter((g) => !q || g.entries.some((e) => matches(e, q)));
  }, [data, filter, q]);

  const goRebind = (suiteKey: string) => {
    onClose();
    openSuite(suiteKey, "config");
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      width="max-w-[960px]"
      icon={
        <ModalIcon tone="warning">
          <Keyboard className="size-4" />
        </ModalIcon>
      }
      title="全局快捷键速查 & 冲突雷达"
      subtitle="扫描全部模组的 config.json 中的 SMAPI 按键绑定 · 同一按键被多个已启用模组占用即为冲突"
    >
      {error && !data ? (
        <ErrorState error={error} title="读取快捷键失败" onRetry={() => setTick((t) => t + 1)} />
      ) : !data ? (
        <LoadingBlock rows={5} label="正在扫描 config.json 中的快捷键…" />
      ) : (
        <div className="space-y-4">
          <div className="grid grid-cols-3 gap-3">
            <Stat label="总快捷键数" icon={<Keyboard className="size-3.5" />} value={formatNumber(data.total_hotkeys)} hint="含已停用模组" />
            <Stat label="已启用模组按键数" icon={<Zap className="size-3.5" />} value={formatNumber(data.enabled_hotkeys)} tone="accent" hint="进游戏即生效" />
            <Stat
              label="按键冲突组数"
              icon={<Radar className="size-3.5" />}
              value={formatNumber(data.conflict_count)}
              tone={data.conflict_count > 0 ? "danger" : "accent"}
              hint={data.conflict_count > 0 ? "同一按键会同时触发多个模组" : "没有抢键，放心玩"}
              onClick={data.conflict_count > 0 ? () => setFilter("conflicts") : undefined}
            />
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Segmented
              value={filter}
              onChange={setFilter}
              items={[
                { value: "all", label: "全部快捷键", count: data.total_hotkeys },
                { value: "conflicts", label: "仅按键冲突", count: data.conflict_count },
                { value: "enabled", label: "仅已启用模组", count: data.enabled_hotkeys },
              ]}
            />
            <SearchBox value={query} onChange={setQuery} placeholder="按键（F1 / P / Tab）或模组名…" className="ml-auto w-[260px]" />
          </div>

          {conflictCards.length > 0 && (
            <section className="space-y-2.5" aria-label="按键冲突">
              {conflictCards.map((g) => (
                <div key={g.normalized_binding} className="overflow-hidden rounded-card bg-surface shadow-card">
                  <div className="flex items-center gap-2.5 border-b border-sep bg-danger-soft px-3.5 py-2">
                    <Keycaps binding={g.display_binding} tone="danger" />
                    <span className="shrink-0 whitespace-nowrap text-footnote font-semibold text-danger">被 {g.entries.length} 个已启用模组同时占用</span>
                    <span className="ml-auto min-w-0 truncate text-caption text-danger/80" title="按下时会同时触发，建议只保留一个">按下时会同时触发，建议只保留一个</span>
                  </div>
                  <ul className="divide-y divide-sep">
                    {g.entries.map((e) => (
                      <li key={e.unique_id + e.config_key} className="flex items-center gap-3 px-3.5 py-2">
                        <span className="size-1.5 shrink-0 rounded-full bg-danger" />
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-footnote font-medium text-ink">
                            {e.display_name}
                            <span className="ml-2 text-caption font-normal text-ink-2">{e.label_zh ?? e.config_key}</span>
                          </p>
                          <p className="num truncate text-caption text-ink-3">
                            {e.component_name} · {e.config_key}
                          </p>
                        </div>
                        <Button size="xs" variant="danger" icon={<Wrench className="size-3" />} onClick={() => goRebind(e.suite_key)}>
                          去改键
                        </Button>
                      </li>
                    ))}
                  </ul>
                </div>
              ))}
            </section>
          )}

          {filter !== "conflicts" &&
            (rows.length === 0 ? (
              <EmptyState icon={<Keyboard className="size-5" />} title="没有匹配的快捷键" description={q ? `没有找到与「${query}」相关的按键` : undefined} />
            ) : (
              <div className="overflow-hidden rounded-card border border-sep">
                <table className="w-full text-left text-footnote">
                  <thead className="bg-canvas text-caption text-ink-3">
                    <tr>
                      <th className="w-[190px] px-3 py-2 font-medium">按键</th>
                      <th className="px-3 py-2 font-medium">功能</th>
                      <th className="px-3 py-2 font-medium">所属模组</th>
                      <th className="w-[150px] px-3 py-2 text-right font-medium">状态</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-sep bg-surface">
                    {rows.map((e) => (
                      <tr key={e.unique_id + e.config_key} className={cx(!e.enabled && "bg-canvas/60", e.has_conflict && "bg-danger-soft/30")}>
                        <td className="px-3 py-2">
                          <Keycaps binding={e.binding} size="sm" tone={e.has_conflict ? "danger" : e.enabled ? "default" : "mute"} />
                        </td>
                        <td className="px-3 py-2">
                          <p className="text-ink">{e.label_zh ?? e.config_key}</p>
                          {e.label_zh && <p className="num text-caption text-ink-4">{e.config_key}</p>}
                        </td>
                        <td className="max-w-[260px] px-3 py-2">
                          <button type="button" onClick={() => goRebind(e.suite_key)} className="block max-w-full truncate text-left font-medium text-ink hover:text-accent-ink hover:underline">
                            {e.display_name}
                          </button>
                          <p className="truncate text-caption text-ink-3" title={e.category}>{e.category}</p>
                        </td>
                        <td className="px-3 py-2">
                          <div className="flex items-center justify-end gap-1.5">
                            {e.has_conflict ? (
                              <Badge size="xs" tone="danger">
                                抢键
                              </Badge>
                            ) : (
                              <Badge size="xs" tone={e.enabled ? "accent" : "neutral"}>
                                {e.enabled ? "已启用" : "已停用"}
                              </Badge>
                            )}
                            <Button size="xs" variant="ghost" onClick={() => goRebind(e.suite_key)}>
                              改键
                            </Button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}
          {filter === "conflicts" && conflictCards.length === 0 && (
            <EmptyState icon={<Radar className="size-5" />} title="没有按键冲突" description="所有已启用模组的快捷键互不重叠" />
          )}
        </div>
      )}
    </Modal>
  );
}
