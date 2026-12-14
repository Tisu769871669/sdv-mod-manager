import { useEffect, useState } from "react";
import { Link2 } from "lucide-react";
import type { PairingCandidate, SavePairingRequest, SourceType, TranslationKind } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { SOURCE_TYPE, TRANSLATION_KIND } from "../lib/labels";
import { Modal, ModalIcon, useToast } from "./overlays";
import { Button, Field } from "./ui";

export interface PairingDraft {
  suite_key: string;
  suite_name?: string;
  candidate?: PairingCandidate | null;
}

function parseSource(url: string): { source_type: SourceType; source_id: string } | null {
  const nx = url.match(/nexusmods\.com\/stardewvalley\/mods\/(\d+)/i);
  if (nx) return { source_type: "nexus", source_id: nx[1] };
  const gh = url.match(/github\.com\/([\w.-]+\/[\w.-]+)/i);
  if (gh) return { source_type: "github", source_id: gh[1].replace(/\.git$/, "") };
  return null;
}

/** 手动绑定 / 编辑双轨汉化配对（save_pairing） */
export function PairingModal({
  draft,
  suites,
  onClose,
  onSaved,
}: {
  draft: PairingDraft | null;
  suites?: { suite_key: string; display_name: string }[];
  onClose: () => void;
  onSaved: () => void;
}) {
  const toast = useToast();
  const [form, setForm] = useState<SavePairingRequest>({
    suite_key: "",
    translation_kind: "nexus_overlay",
    source_type: "nexus",
    source_id: "",
    translation_name: "",
    translation_url: "",
    translation_unique_id: null,
    installed_version: null,
    notes: "",
  });
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!draft) return;
    const c = draft.candidate;
    setForm({
      suite_key: draft.suite_key,
      translation_kind: c?.translation_kind ?? "nexus_overlay",
      source_type: c?.source_type ?? "nexus",
      source_id: c?.source_id ?? "",
      translation_name: c?.name ?? "",
      translation_url: c?.url ?? "",
      translation_unique_id: null,
      installed_version: c?.version ?? null,
      notes: c ? `自动发现：${c.match_reason}（置信度 ${Math.round(c.confidence * 100)}%）` : "",
    });
  }, [draft]);

  if (!draft) return null;
  const set = <K extends keyof SavePairingRequest>(k: K, v: SavePairingRequest[K]) => setForm((f) => ({ ...f, [k]: v }));
  const valid = form.suite_key && form.source_id.trim() && form.translation_name.trim();

  const save = async () => {
    setSaving(true);
    try {
      const p = await api.savePairing({
        ...form,
        translation_unique_id: form.translation_unique_id?.trim() || null,
        installed_version: form.installed_version?.trim() || null,
        notes: form.notes?.trim() || null,
      });
      toast.success("已绑定双轨汉化", `${p.translation_name} · 最新 ${p.latest_version ?? "—"}`);
      onSaved();
      onClose();
    } catch (e) {
      toast.error("绑定失败", e);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-xl"
      icon={
        <ModalIcon tone="mist">
          <Link2 className="size-4" />
        </ModalIcon>
      }
      title={draft.candidate ? "确认绑定汉化候选" : "手动绑定双轨汉化"}
      subtitle={draft.suite_name ? `本体：${draft.suite_name}` : "选择本体 Mod 与汉化来源"}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" disabled={!valid} loading={saving} onClick={save}>
            保存配对
          </Button>
        </>
      }
    >
      <div className="grid grid-cols-2 gap-3">
        {!draft.suite_name && suites && (
          <Field label="本体 Mod" className="col-span-2">
            <select className="field" value={form.suite_key} onChange={(e) => set("suite_key", e.target.value)}>
              <option value="">选择 Mod…</option>
              {suites.map((s) => (
                <option key={s.suite_key} value={s.suite_key}>
                  {s.display_name}
                </option>
              ))}
            </select>
          </Field>
        )}
        <Field label="汉化页面链接" className="col-span-2" hint="粘贴 Nexus / GitHub 链接可自动识别来源与 ID">
          <input
            className="field"
            value={form.translation_url}
            placeholder="https://www.nexusmods.com/stardewvalley/mods/12345"
            onChange={(e) => {
              const url = e.target.value;
              const src = parseSource(url);
              setForm((f) => ({ ...f, translation_url: url, ...(src ?? {}) }));
            }}
          />
        </Field>
        <Field label="汉化名称" className="col-span-2">
          <input className="field" value={form.translation_name} onChange={(e) => set("translation_name", e.target.value)} placeholder="例如：SVE 简体中文汉化" />
        </Field>
        <Field label="汉化类型">
          <select className="field" value={form.translation_kind} onChange={(e) => set("translation_kind", e.target.value as TranslationKind)}>
            {(Object.keys(TRANSLATION_KIND) as TranslationKind[]).map((k) => (
              <option key={k} value={k}>
                {TRANSLATION_KIND[k]}
              </option>
            ))}
          </select>
        </Field>
        <Field label="来源">
          <select className="field" value={form.source_type} onChange={(e) => set("source_type", e.target.value as SourceType)}>
            {(Object.keys(SOURCE_TYPE) as SourceType[]).map((k) => (
              <option key={k} value={k}>
                {SOURCE_TYPE[k]}
              </option>
            ))}
          </select>
        </Field>
        <Field label="来源 ID" hint="Nexus Mod ID 或 GitHub owner/repo">
          <input className="field num" value={form.source_id} onChange={(e) => set("source_id", e.target.value)} />
        </Field>
        <Field label="已安装汉化版本（可选）">
          <input className="field num" value={form.installed_version ?? ""} onChange={(e) => set("installed_version", e.target.value)} />
        </Field>
        {form.translation_kind === "standalone_mod" && (
          <Field label="独立汉化 UniqueID" className="col-span-2">
            <input className="field num" value={form.translation_unique_id ?? ""} onChange={(e) => set("translation_unique_id", e.target.value)} />
          </Field>
        )}
        <Field label="备注" className="col-span-2">
          <input className="field" value={form.notes ?? ""} onChange={(e) => set("notes", e.target.value)} />
        </Field>
      </div>
    </Modal>
  );
}
