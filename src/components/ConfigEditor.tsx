import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Braces, FileCog, FormInput, History, Save, Undo2 } from "lucide-react";
import type { ConfigFieldItem, ModConfigFile, SuiteConfigsResponse } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { cx } from "../lib/format";
import { useApp } from "../lib/app-context";
import { useConfirm, useToast } from "./overlays";
import { Badge, Button, EmptyState, ErrorState, LoadingBlock, SearchBox, Segmented, Toggle } from "./ui";

/** Mod 详情抽屉内的 config.json 可视化配置中心 */
export function ConfigEditor({ suiteKey }: { suiteKey: string }) {
  const { gameRunning } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const [data, setData] = useState<SuiteConfigsResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [active, setActive] = useState<string | null>(null);
  const [mode, setMode] = useState<"form" | "json">("form");
  const [draft, setDraft] = useState<Record<string, unknown>>({});
  const [rawDraft, setRawDraft] = useState("");
  const [jsonErrors, setJsonErrors] = useState<Record<string, string>>({});
  const [filter, setFilter] = useState("");
  const [saving, setSaving] = useState(false);
  const [resetN, setResetN] = useState(0);

  useEffect(() => {
    let alive = true;
    setData(null);
    setError(null);
    api
      .getModConfigs({ suite_key: suiteKey })
      .then((r) => {
        if (!alive) return;
        setData(r);
        const first = r.configs.find((c) => c.exists) ?? r.configs[0];
        setActive(first?.unique_id ?? null);
      })
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
  }, [suiteKey]);

  const file = data?.configs.find((c) => c.unique_id === active) ?? null;

  useEffect(() => {
    setDraft({});
    setJsonErrors({});
    setRawDraft(file?.raw_json ?? "");
    setFilter("");
  }, [file?.unique_id, file?.raw_json]);

  const dirty = mode === "form" ? Object.keys(draft).length > 0 : rawDraft !== (file?.raw_json ?? "");

  const replaceFile = (f: ModConfigFile) =>
    setData((d) => (d ? { ...d, configs: d.configs.map((c) => (c.unique_id === f.unique_id ? f : c)) } : d));

  const save = async () => {
    if (!file) return;
    if (mode === "form" && Object.keys(jsonErrors).length > 0) {
      toast.warning("存在 JSON 格式错误的字段", "请修正标红的数组 / 对象字段后再保存");
      return;
    }
    setSaving(true);
    try {
      const f =
        mode === "form"
          ? await api.saveModConfig({ unique_id: file.unique_id, entries: draft, raw_json: null })
          : await api.saveModConfig({ unique_id: file.unique_id, entries: null, raw_json: rawDraft });
      replaceFile(f);
      toast.success("配置已保存", `${f.component_name} · config.json（已自动备份上一版本）`);
    } catch (e) {
      toast.error("保存配置失败", e);
    } finally {
      setSaving(false);
    }
  };

  const restore = async () => {
    if (!file) return;
    const ok = await confirm({
      title: "恢复 config.json 备份？",
      message: "将用上一次保存前的备份覆盖当前 config.json（当前内容会成为新的备份，可再次切换回来）。",
      confirmText: "恢复备份",
    });
    if (!ok) return;
    try {
      const f = await api.restoreModConfigBackup({ unique_id: file.unique_id });
      replaceFile(f);
      toast.success("已恢复备份", f.component_name);
    } catch (e) {
      toast.error("恢复备份失败", e);
    }
  };

  const fields = useMemo(() => {
    if (!file) return [];
    const q = filter.trim().toLowerCase();
    if (!q) return file.fields;
    return file.fields.filter(
      (f) => f.key.toLowerCase().includes(q) || (f.label_zh ?? "").toLowerCase().includes(q) || (f.desc_zh ?? "").toLowerCase().includes(q),
    );
  }, [file, filter]);

  if (error) return <ErrorState error={error} title="读取 config.json 失败" />;
  if (!data) return <LoadingBlock rows={4} label="读取 config.json…" />;
  if (data.configs.length === 0) return <EmptyState icon={<FileCog className="size-5" />} title="该模组没有组件" />;

  return (
    <div className="flex h-full min-h-0 flex-col">
      {data.configs.length > 1 && (
        <div className="flex flex-wrap gap-1.5 border-b border-line px-4 py-2.5">
          {data.configs.map((c) => (
            <button
              key={c.unique_id}
              type="button"
              onClick={() => {
                if (dirty && !window.confirm("当前组件有未保存的修改，确定切换吗？")) return;
                setActive(c.unique_id);
              }}
              className={cx(
                "flex h-7 max-w-[240px] items-center gap-1.5 rounded-full border px-2.5 text-[12px] font-medium transition-colors",
                c.unique_id === active ? "border-pine bg-pine text-n-on-accent" : "border-line bg-surface text-ink-soft hover:border-line-strong",
              )}
              title={c.rel_path}
            >
              <span className={cx("size-1.5 shrink-0 rounded-full", c.exists ? (c.unique_id === active ? "bg-n-on-accent" : "bg-pine") : "bg-ink-faint")} />
              <span className="truncate">{c.component_name}</span>
              {c.exists && <span className="num text-[10.5px] opacity-75">{c.fields.length}</span>}
            </button>
          ))}
        </div>
      )}

      {!file ? null : !file.exists ? (
        <EmptyState
          className="flex-1"
          icon={<FileCog className="size-5" />}
          title="该组件尚未生成 config.json"
          description="首次进游戏运行一次后即可生成配置（SMAPI 会写出默认 config.json），之后即可在这里可视化修改。"
        />
      ) : (
        <>
          <div className="flex items-center gap-2 border-b border-line px-4 py-2">
            <Segmented
              size="sm"
              value={mode}
              onChange={(m) => {
                if (dirty && !window.confirm("切换模式将丢弃未保存的修改，确定吗？")) return;
                setDraft({});
                setJsonErrors({});
                setRawDraft(file.raw_json);
                setMode(m);
              }}
              items={[
                { value: "form", label: <span className="flex items-center gap-1"><FormInput className="size-3.5" />可视化表单</span> },
                { value: "json", label: <span className="flex items-center gap-1"><Braces className="size-3.5" />JSON 源码</span> },
              ]}
            />
            {mode === "form" && file.fields.length >= 8 && (
              <SearchBox value={filter} onChange={setFilter} placeholder="搜索配置项 / 中文说明" className="ml-auto w-[220px]" />
            )}
          </div>
          <p className="num truncate border-b border-line bg-canvas px-4 py-1.5 text-[10.5px] text-ink-faint" title={file.config_path}>
            {file.config_path}
          </p>

          <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
            {mode === "form" ? (
              <ul className="divide-y divide-line">
                {fields.map((f) => (
                  <ConfigRow
                    key={`${f.key}:${JSON.stringify(f.value)}:${resetN}`}
                    field={f}
                    value={f.key in draft ? draft[f.key] : f.value}
                    dirty={f.key in draft}
                    jsonError={jsonErrors[f.key]}
                    onChange={(v) => setDraft((d) => ({ ...d, [f.key]: v }))}
                    onJsonError={(msg) =>
                      setJsonErrors((m) => {
                        const n = { ...m };
                        if (msg) n[f.key] = msg;
                        else delete n[f.key];
                        return n;
                      })
                    }
                  />
                ))}
                {fields.length === 0 && <EmptyState title="没有匹配的配置项" />}
              </ul>
            ) : (
              <textarea
                value={rawDraft}
                onChange={(e) => setRawDraft(e.target.value)}
                spellCheck={false}
                className="num block h-full min-h-[320px] w-full resize-none bg-[#fdfbf7] p-4 text-[12px] leading-relaxed text-ink outline-none select-text"
              />
            )}
          </div>

          <div className="flex items-center gap-2 border-t border-line bg-surface px-4 py-2.5">
            {dirty ? (
              <Badge tone="amber" dot>
                未保存的修改{mode === "form" ? ` · ${Object.keys(draft).length} 项` : ""}
              </Badge>
            ) : (
              <span className="text-[11.5px] text-ink-mute">无未保存修改</span>
            )}
            {gameRunning && <Badge tone="clay">游戏运行中，暂不可写入</Badge>}
            <div className="flex-1" />
            {dirty && (
              <Button
                size="sm"
                variant="ghost"
                icon={<Undo2 className="size-3.5" />}
                onClick={() => {
                  setDraft({});
                  setJsonErrors({});
                  setRawDraft(file.raw_json);
                  setResetN((n) => n + 1);
                }}
              >
                撤销修改
              </Button>
            )}
            {file.has_backup && (
              <Button size="sm" variant="secondary" icon={<History className="size-3.5" />} onClick={restore}>
                恢复备份
              </Button>
            )}
            <Button size="sm" variant="primary" disabled={!dirty || gameRunning} loading={saving} icon={<Save className="size-3.5" />} onClick={save}>
              保存配置
            </Button>
          </div>
        </>
      )}
    </div>
  );
}

function ConfigRow({
  field,
  value,
  dirty,
  jsonError,
  onChange,
  onJsonError,
}: {
  field: ConfigFieldItem;
  value: unknown;
  dirty: boolean;
  jsonError?: string;
  onChange: (v: unknown) => void;
  onJsonError: (msg: string | null) => void;
}) {
  const [text, setText] = useState(() => (typeof value === "object" ? JSON.stringify(value) : ""));
  const t = field.value_type;
  let control: ReactNode;
  if (t === "boolean") {
    control = <Toggle checked={!!value} onChange={onChange} label={field.label_zh ?? field.key} />;
  } else if (t === "number") {
    control = (
      <input
        type="number"
        className="field num h-8 w-[140px] text-right"
        value={typeof value === "number" ? String(value) : String(value ?? "")}
        step="any"
        onChange={(e) => onChange(e.target.value === "" ? 0 : Number(e.target.value))}
      />
    );
  } else if (t === "string" || t === "null") {
    control = (
      <input
        className="field h-8 w-[220px]"
        value={value === null ? "" : String(value)}
        placeholder={t === "null" ? "null" : undefined}
        onChange={(e) => onChange(e.target.value)}
      />
    );
  } else {
    control = (
      <div className="w-[260px]">
        <input
          className={cx("field num h-8 text-[11.5px]", jsonError && "border-clay")}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            try {
              onChange(JSON.parse(e.target.value));
              onJsonError(null);
            } catch (err) {
              onJsonError(err instanceof Error ? err.message : "JSON 错误");
            }
          }}
        />
        {jsonError && <p className="mt-0.5 truncate text-[10.5px] text-clay">JSON 格式错误</p>}
      </div>
    );
  }
  return (
    <li className={cx("flex items-start gap-4 px-4 py-2.5", dirty && "bg-amber-soft/40")}>
      <div className="min-w-0 flex-1">
        <p className="flex items-center gap-2 text-[13px] font-medium text-ink">
          {field.label_zh ?? field.key}
          {dirty && <span className="size-1.5 rounded-full bg-amber" title="已修改" />}
        </p>
        <p className="num mt-0.5 flex items-center gap-1.5 text-[10.5px] text-ink-faint">
          {field.key}
          <span className="rounded bg-linen px-1 text-ink-mute">{t}</span>
        </p>
        {field.desc_zh && <p className="mt-0.5 text-[11.5px] text-ink-mute">{field.desc_zh}</p>}
      </div>
      <div className="flex shrink-0 items-center pt-0.5">{control}</div>
    </li>
  );
}
