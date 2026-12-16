// 角色换装（NPC 外观选择）截图：图鉴状态条四种状态、卡片角标、详情「外观」整套 / 分开、全员换成确认框、失效提示，以及 V1.4 的闪退排查页。
// 用法：SHOTS_DIR=shots/npclook node tests/e2e/npclook-shots.mjs
//   可选：CHROME_PATH；SHOT_CONFIGS="1000x720@1.25-yahei,1000x720@1.5-yahei,1100x800@1.25-yahei,1280x800@1.5-noto"
//   yahei = 「设置 → 外观」里的系统字体（Windows 上是微软雅黑；Linux 上没有雅黑时是系统回退字体），noto = 内置思源黑体。
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const out = path.resolve(root, process.env.SHOTS_DIR || "shots/npclook");
fs.mkdirSync(out, { recursive: true });
const CONFIGS = (process.env.SHOT_CONFIGS || "1000x720@1.25-yahei,1000x720@1.5-yahei,1100x800@1.25-yahei,1280x800@1.5-noto").split(",").map((t) => {
  const m = t.trim().match(/^(\d+)x(\d+)@([\d.]+)-(yahei|noto)$/);
  if (!m) throw new Error(`配置写错了：${t}`);
  return { tag: t.trim(), w: +m[1], h: +m[2], dsf: +m[3], font: m[4] === "yahei" ? "system" : "bundled" };
});

const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1", strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });
const errors = [];

const mock = (page, cmd, payload) =>
  page.evaluate(
    async ([c, p]) => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      return mockInvoke(c, p);
    },
    [cmd, payload ?? {}],
  );

for (const cfg of CONFIGS) {
  const ctx = await browser.newContext({ viewport: { width: cfg.w, height: cfg.h }, deviceScaleFactor: cfg.dsf, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
  await ctx.addInitScript((font) => {
    localStorage.setItem("sdv.onboarded.v1", "x");
    localStorage.setItem("sdv.appearance.v1", JSON.stringify({ mode: "light", season: "spring", cjkFont: font }));
  }, cfg.font);
  const page = await ctx.newPage();
  page.setDefaultTimeout(15000);
  page.on("pageerror", (e) => errors.push(`${cfg.tag}: ${e.message}`));
  await page.goto(url, { timeout: 60000 });
  await page.addStyleTag({ content: "*,*::before,*::after{animation-duration:0s!important;transition-duration:0s!important;caret-color:transparent!important}" });
  await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: 60000 });
  await page.evaluate(() => document.fonts.ready);

  const shot = async (name) => {
    await page.waitForFunction(() => ![...document.querySelectorAll("[role=dialog] .animate-pulse, main .animate-pulse")].some((el) => el.getBoundingClientRect().top < innerHeight), null, { timeout: 8000 }).catch(() => {});
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(out, `${cfg.tag}-${name}.png`) });
    console.log(`✔ ${cfg.tag}-${name}`);
  };
  const nav = async (label) => {
    await page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
    await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
  };
  const gallery = async () => {
    await nav("首页");
    await nav("角色图鉴");
    await page.getByTestId("npc-look-status").waitFor();
  };
  const escape = async () => {
    for (let i = 0; i < 3; i++) {
      if (!(await page.locator("[role=dialog]").count())) break;
      await page.keyboard.press("Escape");
      await page.waitForTimeout(80);
    }
  };

  // 状态条四种状态
  for (const [state, label] of [
    ["missing", "状态条_没安装"],
    ["disabled", "状态条_已停用"],
    ["update", "状态条_有新版"],
  ]) {
    await mock(page, "mock_npc_look_state", { state });
    await gallery();
    await shot(`角色图鉴_${label}`);
  }
  await mock(page, "mock_npc_look_state", { state: "ready" });

  // 网格：卡片角标 + 「能换装」筛选
  await gallery();
  await page.locator("main").getByRole("tab", { name: /^能换装/ }).click();
  await page.getByTestId("npc-gallery").locator("[data-row-focus]").first().waitFor();
  await shot("角色图鉴_网格_能换装");
  await page.locator("main").getByRole("tab", { name: /^全部/ }).click();
  await shot("角色图鉴_网格_就绪");

  // 详情：外观 · 整套
  await page.getByLabel("搜索角色").fill("Abigail");
  await page.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
  const d = page.getByRole("dialog", { name: "角色详情" });
  await d.getByTestId("npc-look-section").waitFor();
  await d.getByTestId("npc-look-section").scrollIntoViewIfNeeded();
  await shot("角色详情_外观_整套");
  await d.getByTestId("npc-look-section").getByRole("tab", { name: "分开选" }).click();
  await d.getByTestId("npc-look-split").waitFor();
  await d.getByTestId("npc-look-row-portrait").scrollIntoViewIfNeeded();
  await shot("角色详情_外观_分开选");
  await escape();
  // Portraiture 接管 + 不完整的套
  await page.getByLabel("搜索角色").fill("Sophia");
  await page.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
  await d.getByTestId("npc-look-portraiture").waitFor();
  await d.getByTestId("npc-look-section").scrollIntoViewIfNeeded();
  await shot("角色详情_外观_Portraiture与不完整套");
  await escape();
  await page.getByLabel("搜索角色").fill("");

  // 全员换成…
  await page.getByTestId("npc-look-bulk").click();
  await page.getByTestId("npc-look-bulk-list").waitFor();
  await shot("角色图鉴_全员换成_选套");
  await page.getByTestId("npc-look-bulk-list").getByRole("menuitem").first().click();
  await page.getByTestId("npc-look-bulk-dialog").waitFor();
  await shot("角色图鉴_全员换成_确认框");
  await escape();
  await page.getByTestId("npc-look-reset-all").click();
  await page.getByRole("dialog", { name: "全部恢复默认？" }).waitFor();
  await shot("角色图鉴_全部恢复默认_确认框");
  await escape();

  // 失效选择提示：停用里村后艾莉莎的选择回到默认
  await mock(page, "set_npc_look_choice", { npc_id: "Alissa", kind: "both", option_id: "nexus:7286" });
  const rsv = await page.evaluate(async () => {
    const { mockInvoke } = await import("/src/lib/mock-backend.ts");
    const r = await mockInvoke("list_suites", { search: "Ridgeside Village" }).catch(() => null);
    return r?.items?.find((s) => s.nexus_mod_id === "7286")?.suite_key ?? null;
  });
  if (rsv) {
    await gallery();
    await mock(page, "toggle_mods", { target_type: "suite", targets: [rsv], enable: false, dry_run: false, cascade_dependents: false });
    await page.getByTestId("npc-look-cleaned").waitFor();
    await shot("角色图鉴_失效选择提示");
    await mock(page, "toggle_mods", { target_type: "suite", targets: [rsv], enable: true, dry_run: false, cascade_dependents: false });
    await page.getByTestId("npc-look-cleaned").getByRole("button", { name: "知道了" }).click();
  } else console.log(`✘ ${cfg.tag}: mock 里没找到里村`);

  // V1.4 二分排查页
  await nav("问题修复");
  await page.locator("main").getByRole("tab", { name: /^闪退排查/ }).first().click();
  await page.getByTestId("bisect-setup").waitFor();
  await shot("问题修复_闪退排查_开始前");
  await page.getByTestId("bisect-start").click();
  await page.getByTestId("bisect-round").waitFor();
  await shot("问题修复_闪退排查_每轮");
  await mock(page, "mock_bisect_autoplay", {});
  await nav("首页");
  await nav("问题修复");
  await page.locator("main").getByRole("tab", { name: /^闪退排查/ }).first().click();
  await page.getByTestId("bisect-result").waitFor();
  await shot("问题修复_闪退排查_结果页");
  await mock(page, "bisect_finish", { mode: "restore" });
  await ctx.close();
}

await browser.close();
await server.close();
if (errors.length) {
  console.log("页面报错：\n" + errors.join("\n"));
  process.exit(1);
}
