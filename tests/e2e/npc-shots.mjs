// 角色图鉴截图（浏览器 + 开发环境 IPC mock + 341 人压力数据）
// 用法：SHOTS_DIR=shots/npc node tests/e2e/npc-shots.mjs   （可选 CHROME_PATH；NPC_SHOT_W / NPC_SHOT_H / NPC_SHOT_DSF / NPC_SHOT_FONT=system）
// 默认 1000×720 @150%、思源黑体：图鉴网格、筛选「被美化过」、原版角色详情（美化并排 + 原版对照）、冲突说明、模组新增角色详情。
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const out = path.resolve(root, process.env.SHOTS_DIR || "shots/npc");
fs.mkdirSync(out, { recursive: true });
const W = Number(process.env.NPC_SHOT_W || 1000);
const H = Number(process.env.NPC_SHOT_H || 720);
const DSF = Number(process.env.NPC_SHOT_DSF || 1.5);
const FONT = process.env.NPC_SHOT_FONT === "system" ? "system" : "bundled";

const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1", strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });
const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: DSF, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
await ctx.addInitScript((font) => {
  localStorage.setItem("sdv.onboarded.v1", "x");
  localStorage.setItem("sdv.mock.npcStress", "1");
  localStorage.setItem("sdv.appearance.v1", JSON.stringify({ mode: "light", season: "spring", cjkFont: font }));
}, FONT);
const page = await ctx.newPage();
page.setDefaultTimeout(15000);
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url, { timeout: 60000 });
await page.addStyleTag({ content: "*,*::before,*::after{animation-duration:0s!important;transition-duration:0s!important;caret-color:transparent!important}" });
await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: 60000 });
await page.evaluate(() => document.fonts.ready);

const tag = `${W}x${H}@${DSF}`;
const shot = async (name) => {
  // 等可见的头像都加载完（骨架屏消失）
  await page.waitForFunction(() => ![...document.querySelectorAll("[role=dialog] .animate-pulse, main .animate-pulse")].some((el) => el.getBoundingClientRect().top < innerHeight), null, { timeout: 8000 }).catch(() => {});
  await page.waitForTimeout(250);
  const file = path.join(out, `${tag}-${name}.png`);
  await page.screenshot({ path: file });
  console.log("📸", path.relative(root, file));
};
const nav = (label) => page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
const drawer = () => page.getByRole("dialog", { name: "角色详情" });
const closeDrawer = async () => {
  await page.keyboard.press("Escape");
  await drawer().waitFor({ state: "detached" });
};

await nav("角色图鉴");
await page.locator("[data-testid=npc-gallery] [data-row-index]").first().waitFor();
await shot("1-图鉴网格");

await page.locator("main").getByRole("tab", { name: /^被美化过/ }).click();
await shot("2-筛选被美化过");

await page.locator("main").getByRole("tab", { name: /^全部/ }).click();
await page.getByLabel("搜索角色").fill("阿比盖尔");
await page.locator("main [data-row-focus]").first().click();
await drawer().getByTestId("npc-looks").waitFor();
await shot("3-原版角色详情-立绘对比");
await drawer().getByTestId("npc-looks").scrollIntoViewIfNeeded();
await drawer().getByRole("heading", { name: "美化" }).evaluate((el) => el.scrollIntoView({ block: "start" }));
await shot("4-原版角色详情-美化并排");
await drawer().getByTestId("npc-conflict").first().evaluate((el) => el.closest("[data-testid^=npc-group]").scrollIntoView({ block: "start" }));
await shot("5-冲突说明");
await closeDrawer();

await page.getByLabel("搜索角色").fill("Sophia");
await page.locator("main [data-row-focus]").first().click();
await drawer().getByText("原版游戏里没有这个角色").waitFor();
await shot("6-模组新增角色详情");
await drawer().getByRole("heading", { name: "改动" }).evaluate((el) => el.scrollIntoView({ block: "start" }));
await shot("7-模组新增角色详情-改动");
await closeDrawer();

if (errors.length) console.log("页面错误：", errors);
await browser.close();
await server.close();
process.exit(errors.length ? 1 : 0);
