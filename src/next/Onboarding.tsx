// 首次启动引导：欢迎 + 外观 → 找到游戏（自动探测，可手动改）→ N 网账号（可跳过）→ 第一次扫描
import { useEffect, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ArrowLeft, ArrowRight, Check, CircleAlert, FolderOpen, KeyRound, LoaderCircle, Monitor, Moon, Radar, SunMedium } from "lucide-react";
import { Sprout } from "lucide-react";
import type { DetectedPaths } from "../lib/ipc-types";
import { api, isTauriRuntime, openExternalUrl, pickDirectory } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatMs, formatNumber } from "../lib/format";
import { errorMessage } from "../lib/errors";
import { setAppearance, useAppearance, type ModePref } from "./theme";
import { Button, Input } from "../components/ui";
import { setUi, useUi } from "./ui-store";

const KEY = "sdv.onboarded.v1";

export function Onboarding() {
  const { onboarding } = useUi();
  useEffect(() => {
    try {
      if (!localStorage.getItem(KEY)) setUi({ onboarding: true });
    } catch {
      /* ignore */
    }
  }, []);
  if (!onboarding) return null;
  return createPortal(<Wizard />, document.body);
}

function finish() {
  try {
    localStorage.setItem(KEY, new Date().toISOString());
  } catch {
    /* ignore */
  }
  setUi({ onboarding: false });
}

const STEPS = ["欢迎", "找到游戏", "N 网账号", "扫描模组"];

function Wizard() {
  const { settings, setSettings, bump, setLastScanMs, navigate } = useApp();
  const ap = useAppearance();
  const [step, setStep] = useState(0);
  const [detected, setDetected] = useState<DetectedPaths | null>(null);
  const [detecting, setDetecting] = useState(false);
  const [paths, setPaths] = useState({ game_dir: "", mods_dir: "", saves_dir: "" });
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [scan, setScan] = useState<{ ms: number; suites: number; manifests: number } | null>(null);

  useEffect(() => {
    if (settings) setPaths((p) => (p.game_dir ? p : { game_dir: settings.game_dir, mods_dir: settings.mods_dir, saves_dir: settings.saves_dir }));
  }, [settings]);

  const detect = async () => {
    setDetecting(true);
    setErr(null);
    try {
      const d = await api.detectGamePaths();
      setDetected(d);
      setPaths((p) => ({ game_dir: d.game_dir ?? p.game_dir, mods_dir: d.mods_dir ?? p.mods_dir, saves_dir: d.saves_dir ?? p.saves_dir }));
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setDetecting(false);
    }
  };
  useEffect(() => {
    if (step === 1 && !detected && !detecting) void detect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  const savePaths = async () => {
    setBusy(true);
    setErr(null);
    try {
      const s = await api.updateSettings({ game_dir: paths.game_dir, mods_dir: paths.mods_dir, saves_dir: paths.saves_dir });
      setSettings(s);
      setStep(2);
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  const saveKey = async () => {
    if (!key.trim()) return setStep(3);
    setBusy(true);
    setErr(null);
    try {
      setSettings(await api.updateSettings({ nexus_api_key: key.trim() }));
      setStep(3);
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  const runScan = async () => {
    setBusy(true);
    setErr(null);
    try {
      const r = await api.scanMods({ check_remote: false, check_paired_translations: false, check_smapi: false });
      setLastScanMs(r.scan_ms);
      setScan({ ms: r.scan_ms, suites: r.overview.counts.total_suites, manifests: r.overview.counts.total_manifests });
      bump();
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    if (step === 3 && !scan && !busy) void runScan();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  const modes: { v: ModePref; label: string; icon: ReactNode }[] = [
    { v: "system", label: "跟随系统", icon: <Monitor className="size-4" /> },
    { v: "light", label: "白天", icon: <SunMedium className="size-4" /> },
    { v: "dark", label: "夜晚", icon: <Moon className="size-4" /> },
  ];

  return (
    <div className="fixed inset-0 z-[85] flex items-center justify-center bg-scrim p-6 backdrop-blur-sm">
      <div role="dialog" aria-modal="true" aria-label="首次设置" className="flex max-h-[92vh] w-full max-w-[760px] animate-pop-in flex-col overflow-hidden rounded-sheet bg-surface shadow-float">
        <div className="relative h-[150px] shrink-0 overflow-hidden">
          <div className="hero-mesh absolute inset-[-40%]" aria-hidden />
          <div className="absolute inset-0 bg-gradient-to-r from-surface from-40% via-surface/60 to-transparent" />
          <div className="relative flex h-full items-center gap-4 px-8">
            <span className="flex size-14 items-center justify-center rounded-card bg-[linear-gradient(160deg,color-mix(in_srgb,var(--c-accent)_70%,var(--color-on-accent)),var(--c-accent))] text-on-accent shadow-btn">
              <Sprout className="size-7" />
            </span>
            <div>
              <p className="text-title2 font-semibold">欢迎使用星露谷模组管家</p>
              <p className="text-callout text-ink-2">花一分钟设置好，之后开游戏、更新、装汉化都只要点一下。</p>
            </div>
          </div>
        </div>
        <ol className="flex shrink-0 items-center gap-2 border-b border-sep px-8 py-3.5" aria-label="设置步骤">
          {STEPS.map((s, i) => (
            <li key={s} className="flex items-center gap-2" aria-current={i === step ? "step" : undefined}>
              <span className={cx("num grid size-6 place-items-center rounded-full text-caption font-semibold transition-colors duration-200", i <= step ? "bg-accent text-on-accent" : "bg-fill-2 text-ink-3")}>
                {i < step ? <Check className="size-3.5" /> : i + 1}
              </span>
              <span className={cx("text-footnote", i === step ? "font-medium text-ink" : "text-ink-3")}>{s}</span>
              {i < STEPS.length - 1 && <span className="mx-1 h-px w-6 bg-sep" />}
            </li>
          ))}
        </ol>
        <div className="scroll-thin min-h-[260px] flex-1 overflow-y-auto px-8 py-6">
          {step === 0 && (
            <div className="space-y-5">
              <ul className="grid gap-3 sm:grid-cols-3">
                {[
                  ["一眼看懂能不能玩", "首页告诉你现在能不能开玩，还有几件事要处理。"],
                  ["更新连同汉化", "模组有新版时，汉化会成对更新，不会突然变回英文。"],
                  ["出错说人话", "缺前置、报错都翻译成中文，并给出一键修复。"],
                ].map(([t, d]) => (
                  <li key={t} className="rounded-card bg-fill p-4">
                    <p className="text-callout font-semibold text-ink">{t}</p>
                    <p className="mt-1 text-footnote text-ink-2">{d}</p>
                  </li>
                ))}
              </ul>
              <div>
                <p className="mb-2 text-callout font-semibold">界面喜欢白天还是夜晚？</p>
                <div className="flex gap-2" role="radiogroup" aria-label="深浅色">
                  {modes.map((m) => (
                    <button
                      key={m.v}
                      type="button"
                      role="radio"
                      aria-checked={ap.mode === m.v}
                      onClick={() => setAppearance({ mode: m.v })}
                      className={cx("press flex h-11 items-center gap-2 rounded-ctl px-4 text-callout font-medium transition-colors", ap.mode === m.v ? "bg-accent-soft text-accent-ink ring-1 ring-accent" : "bg-fill text-ink-2 hover:bg-fill-2")}
                    >
                      {m.icon}
                      {m.label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          )}
          {step === 1 && (
            <div className="space-y-4">
              <div className="flex items-center gap-3">
                <p className="flex-1 text-callout text-ink-2">我们会自动找星露谷装在哪。找得不对的话，可以手动改。</p>
                <Button size="sm" icon={detecting ? <LoaderCircle className="size-4 animate-spin" /> : <Radar className="size-4" />} disabled={detecting} onClick={detect}>
                  重新查找
                </Button>
              </div>
              {(["game_dir", "mods_dir", "saves_dir"] as const).map((k) => (
                <PathRow
                  key={k}
                  label={k === "game_dir" ? "游戏文件夹" : k === "mods_dir" ? "模组文件夹（Mods）" : "存档文件夹（Saves）"}
                  value={paths[k]}
                  onChange={(v) => setPaths((p) => ({ ...p, [k]: v }))}
                />
              ))}
              {detected && (
                <div className={cx("flex items-start gap-2 rounded-ctl px-4 py-3 text-footnote", detected.smapi_version ? "bg-fill text-ink-2" : "bg-warning-soft text-warning")}>
                  {detected.smapi_version ? <Check className="mt-0.5 size-4 shrink-0 text-success" /> : <CircleAlert className="mt-0.5 size-4 shrink-0" />}
                  <span>
                    {detected.game_version ? `找到星露谷 ${detected.game_version}` : "没找到游戏版本信息"}
                    {detected.smapi_version ? `，模组加载器 SMAPI ${detected.smapi_version} 已安装。` : "，但还没安装模组加载器 SMAPI，模组需要它才能运行。"}
                    {!detected.smapi_version && (
                      <button type="button" className="ml-1 font-semibold underline" onClick={() => openExternalUrl("https://smapi.io/")}>
                        去下载 SMAPI
                      </button>
                    )}
                    {detected.stardrop_path_mismatch.detected && <span className="block">注意：你还在用 Stardrop 管理另一个模组文件夹，建议只用一个管理器。</span>}
                  </span>
                </div>
              )}
            </div>
          )}
          {step === 2 && (
            <div className="space-y-4">
              <p className="text-callout text-ink-2">
                填上 N 网（Nexus Mods）账号的 API Key 后，就能自动检查更新、拉封面和中文简介、找汉化。<b className="text-ink">不填也能用</b>，随时可以在「设置」里补。
              </p>
              <label className="block">
                <span className="mb-1.5 block text-footnote font-medium text-ink-2">N 网 API Key</span>
                <span className="relative flex items-center">
                  <KeyRound className="pointer-events-none absolute left-3 size-4 text-ink-3" />
                  <Input type="password" value={key} onChange={(e) => setKey(e.target.value)} placeholder={settings?.has_nexus_api_key ? "已经保存过，留空表示不修改" : "粘贴 API Key"} className="h-11 pl-9" autoComplete="off" />
                </span>
              </label>
              <button type="button" onClick={() => openExternalUrl("https://www.nexusmods.com/users/myaccount?tab=api")} className="text-footnote font-medium text-accent-ink hover:underline">
                在哪里找 API Key？（打开 N 网账号页面）
              </button>
              <p className="text-footnote text-ink-3">API Key 只保存在本机的 data 文件夹里，界面上不显示明文。</p>
            </div>
          )}
          {step === 3 && (
            <div className="flex flex-col items-center py-6 text-center">
              {busy ? (
                <>
                  <LoaderCircle className="size-10 animate-spin text-accent-ink" />
                  <p className="mt-4 text-title3 font-semibold">正在清点你的模组…</p>
                  <p className="mt-1 text-footnote text-ink-3">几百个模组通常一两秒就好。</p>
                </>
              ) : scan ? (
                <>
                  <span className="grid size-14 place-items-center rounded-full bg-accent text-on-accent">
                    <Check className="size-7" />
                  </span>
                  <p className="mt-4 text-title2 font-semibold">找到 {formatNumber(scan.suites)} 个模组</p>
                  <p className="mt-1 text-footnote text-ink-3">
                    用时 {formatMs(scan.ms)}（共 {formatNumber(scan.manifests)} 个组件文件夹）。设置完成，去首页看看吧。
                  </p>
                </>
              ) : (
                <Button variant="primary" onClick={runScan}>
                  开始扫描
                </Button>
              )}
            </div>
          )}
          {err && (
            <p role="alert" className="mt-4 flex items-start gap-2 rounded-ctl bg-danger-soft px-4 py-3 text-footnote text-danger">
              <CircleAlert className="mt-0.5 size-4 shrink-0" />
              {err}
            </p>
          )}
        </div>
        <div className="flex shrink-0 items-center gap-2 border-t border-sep px-8 py-4">
          {step < 3 && (
            <Button variant="ghost" onClick={finish}>
              跳过设置
            </Button>
          )}
          <span className="flex-1" />
          {step > 0 && step < 3 && (
            <Button variant="ghost" icon={<ArrowLeft className="size-4" />} onClick={() => setStep(step - 1)}>
              上一步
            </Button>
          )}
          {step === 0 && (
            <Button variant="primary" iconRight={<ArrowRight className="size-4" />} onClick={() => setStep(1)}>
              开始
            </Button>
          )}
          {step === 1 && (
            <Button variant="primary" iconRight={<ArrowRight className="size-4" />} loading={busy} disabled={!paths.mods_dir.trim()} onClick={savePaths}>
              路径没问题
            </Button>
          )}
          {step === 2 && (
            <Button variant="primary" iconRight={<ArrowRight className="size-4" />} loading={busy} onClick={saveKey}>
              {key.trim() ? "保存并继续" : "先跳过"}
            </Button>
          )}
          {step === 3 && (
            <Button
              variant="primary"
              disabled={busy}
              onClick={() => {
                finish();
                navigate("overview");
              }}
            >
              进入首页
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

function PathRow({ label, value, onChange }: { label: string; value: string; onChange: (v: string) => void }) {
  return (
    <label className="block">
      <span className="mb-1.5 block text-footnote font-medium text-ink-2">{label}</span>
      <span className="flex gap-2">
        <Input value={value} onChange={(e) => onChange(e.target.value)} className="num h-11 flex-1 text-footnote" spellCheck={false} />
        <Button
          size="md"
          icon={<FolderOpen className="size-4" />}
          onClick={async () => {
            const d = await pickDirectory(`选择${label}`);
            if (d) onChange(d);
            else if (!isTauriRuntime()) onChange(value);
          }}
        >
          浏览
        </Button>
      </span>
    </label>
  );
}
