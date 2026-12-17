// V1.6 新界面截图（浏览器 + 开发环境 IPC mock）
// 用法：SHOTS_DIR=shots/v16 node tests/e2e/v16-shots.mjs
//   可选：CHROME_PATH；V16_SHOT_W / V16_SHOT_H / V16_SHOT_DSF（默认 1000×720 @1.25）；V16_SHOT_FONT=system（微软雅黑等系统字体）；V16_ONLY（只拍名字含该子串的）
// 覆盖：S 节管家自更新——底部状态条胶囊、更新说明弹窗、下载进度、下载完成待替换、校验失败、重启后生效、设置页卡片（已是最新 / 发现新版 / 文件夹不可写 / 游戏运行时）、回到上一版确认框。
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const out = path.resolve(root, process.env.SHOTS_DIR || "shots/v16");
fs.mkdirSync(out, { recursive: true });
const W = Number(process.env.V16_SHOT_W || 1000);
const H = Number(process.env.V16_SHOT_H || 720);
const DSF = Number(process.env.V16_SHOT_DSF || 1.25);
const FONT = process.env.V16_SHOT_FONT === "system" ? "system" : "bundled";
const ONLY = process.env.V16_ONLY;

const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1", strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });
const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: DSF, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
await ctx.addInitScript((font) => {
  localStorage.setItem("sdv.onboarded.v1", "x");
  localStorage.setItem("sdv.appearance.v1", JSON.stringify({ mode: "light", season: "spring", cjkFont: font }));
}, FONT);
const page = await ctx.newPage();
page.setDefaultTimeout(15000);
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const NO_MOTION = "*,*::before,*::after{animation-duration:0s!important;transition-duration:0s!important;caret-color:transparent!important}";
const open = async () => {
  await page.goto(url, { timeout: 60000 });
  await page.addStyleTag({ content: NO_MOTION });
  await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: 60000 });
  await page.evaluate(() => document.fonts.ready);
};
await open();

const tag = `${W}x${H}@${DSF}${FONT === "system" ? "-yahei" : ""}`;
const clearToasts = async () => {
  for (let i = 0; i < 6; i++) {
    const b = page.locator("[role=status] button[aria-label=关闭]").first();
    if (!(await b.count())) break;
    await b.click().catch(() => {});
    await page.waitForTimeout(60);
  }
};
const shot = async (name) => {
  await clearToasts();
  await page.waitForTimeout(350);
  const file = path.join(out, `${tag}-${name}.png`);
  await page.screenshot({ path: file });
  console.log("📸", path.relative(root, file));
};
const mockCall = (cmd, payload) =>
  page.evaluate(
    async ([c, p]) => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      return mockInvoke(c, p);
    },
    [cmd, payload ?? {}],
  );
const nav = async (label) => {
  await page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
  await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
};
const dialog = () => page.getByTestId("app-update-dialog");
const toCard = async () => {
  await nav("设置");
  const card = page.getByTestId("app-update-card");
  await card.waitFor();
  await card.evaluate((el) => el.closest("section").scrollIntoView({ block: "start" }));
  await page.waitForTimeout(200);
  return card;
};
async function run(name, fn) {
  if (ONLY && !name.includes(ONLY)) return;
  try {
    await fn();
  } catch (e) {
    console.log(`✘ ${name}: ${String(e?.message ?? e).split("\n")[0]}`);
    errors.push(`${name}: ${e?.message ?? e}`);
  }
}
const closeDialogs = async () => {
  for (let i = 0; i < 3; i++) {
    if (!(await page.locator("[role=dialog]").count())) break;
    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
  }
};
const openDialog = async () => {
  await closeDialogs();
  await page.getByTestId("app-update-pill").click();
  await dialog().waitFor();
};

await run("状态条胶囊", async () => {
  await nav("首页");
  await page.getByTestId("app-update-pill").waitFor();
  await shot("S-状态条新版本胶囊");
});
await run("更新说明弹窗", async () => {
  await openDialog();
  await shot("S-更新说明弹窗");
});
await run("下载进度", async () => {
  await mockCall("mock_v16_app_update", { download_step_ms: 4000 });
  await openDialog();
  await page.getByTestId("app-update-download").click();
  await page.waitForFunction(() => /正在下载新版 [1-9]/.test(document.querySelector("[data-testid=app-update-progress]")?.textContent ?? ""), null, { timeout: 12000 });
  await shot("S-下载进度");
  await page.getByTestId("app-update-cancel").click();
  await page.getByTestId("app-update-download").waitFor({ timeout: 12000 });
  await mockCall("mock_v16_app_update", { download_step_ms: 90 });
});
await run("校验失败", async () => {
  await mockCall("mock_v16_app_update", { error_mode: "checksum_mismatch" });
  await openDialog();
  await page.getByTestId("app-update-download").click();
  await page.getByTestId("app-update-error").waitFor();
  await shot("S-校验失败");
  await mockCall("mock_v16_app_update", { error_mode: "none" });
});
await run("下载完成待替换", async () => {
  await page.getByRole("button", { name: "重新下载" }).click();
  await page.getByTestId("app-update-ready").waitFor();
  await shot("S-下载完成待替换");
});
await run("游戏运行时替换禁用", async () => {
  await mockCall("mock_v16_app_update", { game_running: true });
  await page.getByTestId("app-update-ready").getByTestId("app-update-game-running").waitFor();
  await shot("S-游戏运行时替换禁用");
  await mockCall("mock_v16_app_update", { game_running: false });
});
await run("重启后生效", async () => {
  await closeDialogs();
  await mockCall("apply_app_update");
  await toCard();
  await page.getByTestId("app-update-pending").waitFor();
  await shot("S-设置卡片-已替换待重启");
});
await run("设置卡片已是最新", async () => {
  await page.getByTestId("app-update-restart").click();
  await page.getByTestId("app-update-check").click();
  await page.getByTestId("app-update-latest").waitFor();
  await shot("S-设置卡片-已是最新与回到上一版");
});
await run("回到上一版确认框", async () => {
  await page.getByTestId("app-rollback-btn").click();
  await page.getByTestId("app-rollback-confirm").waitFor();
  await shot("S-回到上一版确认框");
});
await run("游戏运行时回退禁用", async () => {
  await closeDialogs();
  await mockCall("mock_v16_app_update", { game_running: true });
  await page.getByTestId("app-rollback").getByTestId("app-update-game-running").waitFor();
  await shot("S-设置卡片-游戏运行时回退禁用");
  await mockCall("mock_v16_app_update", { game_running: false });
});
await run("发现新版与不可写", async () => {
  await open();
  await mockCall("mock_v16_app_update", { exe_dir_writable: false });
  await toCard();
  await page.getByTestId("app-update-readonly").first().waitFor();
  await shot("S-设置卡片-发现新版且文件夹不可写");
});
await run("检查失败", async () => {
  await mockCall("mock_v16_app_update", { error_mode: "network_error", exe_dir_writable: true });
  await page.getByTestId("app-update-check").click();
  await page.getByTestId("app-update-error").waitFor();
  await shot("S-设置卡片-连不上GitHub");
});

if (errors.length) console.log("页面错误：", errors);
await browser.close();
await server.close();
process.exit(errors.length ? 1 : 0);
