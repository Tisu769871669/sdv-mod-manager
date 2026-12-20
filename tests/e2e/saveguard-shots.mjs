// V1.6.1 进存档保护「真实就绪状态」截图 + 布局审计（浏览器 + 开发环境 IPC mock）
// 用法：SHOTS_DIR=shots/v161-saveguard node tests/e2e/saveguard-shots.mjs
//   可选：CHROME_PATH；SG_FONT=system（系统字体，Windows 上是微软雅黑）
// 9 种状态（按 guard_reason）：就绪 / 程序文件缺失（含补回失败）/ 开关关闭 / 读不出开关 / 清单损坏 / 清单停在排查 / 排查暂停 / 版本过低；另拍「去打开保护开关」跳到的设置页
// 4 组窗口：1000×720、1280×800 各 125%、150% 缩放。每张图之后用 layout-audit.mjs 查文字重叠、截断、按钮挤压，有问题退出码 1。
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { auditLayout } from "./layout-audit.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const out = path.resolve(root, process.env.SHOTS_DIR || "tests/e2e/shots/saveguard");
fs.mkdirSync(out, { recursive: true });
const FONT = process.env.SG_FONT === "system" ? "system" : "bundled";
const CONFIGS = [
  { w: 1000, h: 720, dsf: 1.25 },
  { w: 1000, h: 720, dsf: 1.5 },
  { w: 1280, h: 800, dsf: 1.25 },
  { w: 1280, h: 800, dsf: 1.5 },
];
const STATES = [
  { name: "01-ready-已开启", set: {}, wait: "save-guard-ready" },
  { name: "02-dll_missing-程序文件缺失", set: { not_ready: "dll_missing" }, wait: "save-guard-repair" },
  {
    name: "03-dll_missing-补回失败",
    set: { builtin_version: "1.3.0", not_ready: "dll_missing" },
    wait: "save-guard-repair",
    after: async (page) => {
      await page.getByTestId("save-guard-repair").click();
      await page.getByTestId("save-guard-repair-error").waitFor();
      // 只留卡片上的报错，toast 不进截图
      await page.waitForTimeout(200);
      for (const b of await page.locator("[role=status] button[aria-label=关闭]").all()) await b.click().catch(() => {});
    },
  },
  { name: "04-switch_off-开关关闭", set: { not_ready: "switch_off" }, wait: "save-guard-open-settings" },
  { name: "05-switch_unknown-读不出开关", set: { not_ready: "switch_unknown" }, wait: "save-guard-open-settings" },
  { name: "06-manifest_corrupt-清单损坏", set: { not_ready: "manifest_corrupt" }, wait: "save-guard-regen" },
  { name: "07-manifest_bisect_stale-清单停在排查", set: { not_ready: "manifest_bisect_stale" }, wait: "save-guard-regen" },
  { name: "08-bisect_paused-排查暂停", set: { bisect_active: true }, wait: "save-guard-bisect" },
  { name: "09-version_too_low-版本过低", set: { builtin_version: "1.1.0" }, wait: "save-guard-builtin" },
];
const RESET = { builtin_version: "1.2.1", builtin_enabled: true, bisect_active: null, not_ready: null, unscanned: false, builtin_parent_disabled: false };

const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1", strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });
const NO_MOTION = "*,*::before,*::after{animation-duration:0s!important;transition-duration:0s!important;caret-color:transparent!important}";
const problems = [];
const errors = [];

for (const c of CONFIGS) {
  const tag = `${c.w}x${c.h}@${c.dsf}${FONT === "system" ? "-system" : ""}`;
  const ctx = await browser.newContext({ viewport: { width: c.w, height: c.h }, deviceScaleFactor: c.dsf, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
  await ctx.addInitScript((font) => {
    localStorage.setItem("sdv.onboarded.v1", "x");
    localStorage.setItem("sdv.appearance.v1", JSON.stringify({ mode: "light", season: "spring", cjkFont: font }));
  }, FONT);
  const page = await ctx.newPage();
  page.setDefaultTimeout(15000);
  page.on("pageerror", (e) => errors.push(`${tag}: ${e.message}`));
  await page.goto(url, { timeout: 60000 });
  await page.addStyleTag({ content: NO_MOTION });
  await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: 60000 });
  await page.evaluate(() => document.fonts.ready);
  const mockCall = (cmd, payload) =>
    page.evaluate(
      async ([cm, p]) => {
        const { mockInvoke } = await import("/src/lib/mock-backend.ts");
        return mockInvoke(cm, p);
      },
      [cmd, payload ?? {}],
    );
  const nav = async (label) => {
    await page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
    await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
  };
  for (const s of STATES) {
    // 先单独复位：mock 里 not_ready 设成 manifest_* 等值时不会把上一个 switch_* 场景改坏的开关恢复
    await mockCall("mock_v16_save_guard", RESET);
    await mockCall("mock_v16_save_guard", s.set);
    await nav("首页");
    await nav("玩法方案");
    await page.locator("main").getByRole("tab", { name: /^存档与备份/ }).first().click();
    await page.getByTestId(s.wait).waitFor();
    await page.getByTestId("save-guard-line").first().waitFor();
    if (s.after) await s.after(page);
    await page.waitForTimeout(300);
    const file = path.join(out, `${tag}-${s.name}.png`);
    await page.screenshot({ path: file });
    // 保护卡 + 第一个存档卡的元素截图，方便对比文字有没有挤
    await page.getByTestId("save-guard-overview").screenshot({ path: path.join(out, `${tag}-${s.name}-保护卡.png`) });
    const r = await page.evaluate(auditLayout);
    await page.evaluate(() => document.querySelectorAll("[data-li]").forEach((el) => el.removeAttribute("data-li")));
    const playDisabled = await page.getByTestId("save-play").first().isDisabled();
    const ready = await page.getByTestId("save-guard-overview").getAttribute("data-ready");
    const shownReady = await page.getByTestId("save-guard-ready").count();
    console.log(`📸 ${path.relative(root, file)}  data-ready=${ready} 已开启=${shownReady ? "显示" : "不显示"} 按存档启动=${playDisabled ? "禁用" : "可用"} 审计问题=${r.issues.length}`);
    for (const x of r.issues) problems.push({ tag, state: s.name, ...x });
    if (s.name.startsWith("01-") !== (ready === "true" && shownReady === 1)) problems.push({ tag, state: s.name, kind: "state", where: `data-ready=${ready} 已开启=${shownReady}` });
    if (s.name.startsWith("08-") !== playDisabled) problems.push({ tag, state: s.name, kind: "state", where: `按存档启动禁用=${playDisabled}` });
  }
  // 「去打开保护开关」跳到的内置模组设置页
  await mockCall("mock_v16_save_guard", RESET);
  await mockCall("mock_v16_save_guard", { not_ready: "switch_off" });
  await nav("首页");
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /^存档与备份/ }).first().click();
  await page.getByTestId("save-guard-open-settings").click();
  await page.getByRole("dialog", { name: "模组详情" }).getByRole("switch", { name: /读档时检查缺失模组与方案绑定/ }).waitFor();
  await page.waitForTimeout(400);
  const sfile = path.join(out, `${tag}-10-switch_off-跳到设置页.png`);
  await page.screenshot({ path: sfile });
  const sr = await page.evaluate(auditLayout);
  console.log(`📸 ${path.relative(root, sfile)}  审计问题=${sr.issues.length}`);
  for (const x of sr.issues) problems.push({ tag, state: "10-设置页", ...x });
  await page.keyboard.press("Escape");
  await mockCall("mock_v16_save_guard", RESET);
  await ctx.close();
}

await browser.close();
await server.close();
fs.writeFileSync(path.join(out, "audit.json"), JSON.stringify({ problems, errors }, null, 2));
if (errors.length) console.log("页面报错：\n" + errors.join("\n"));
if (problems.length) {
  console.log(`共 ${problems.length} 个问题：`);
  for (const p of problems) console.log(`  ✗ ${p.tag} ${p.state} [${p.kind}] ${p.where ?? ""} ${p.text ?? ""}`);
  process.exit(1);
}
console.log(`全部 ${CONFIGS.length * (STATES.length + 1)} 张整页截图通过布局审计`);
