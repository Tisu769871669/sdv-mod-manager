// V1.6 新界面截图（浏览器 + 开发环境 IPC mock）
// 用法：SHOTS_DIR=shots/v16 node tests/e2e/v16-shots.mjs
//   可选：CHROME_PATH；V16_SHOT_W / V16_SHOT_H / V16_SHOT_DSF（默认 1000×720 @1.25）；V16_SHOT_FONT=system（微软雅黑等系统字体）；V16_ONLY（只拍名字含该子串的）
// 覆盖：R 节进存档保护（存档页状态、详情、内置模组低版本、排查期间）；Q 节启动体检（最近一次、阶段、建议、SinZ 确认框、音乐边播边读、历史、首页加载卡片）；
//      S 节管家自更新——底部状态条胶囊、更新说明弹窗、下载进度、下载完成待替换、校验失败、重启后生效、设置页卡片（已是最新 / 发现新版 / 文件夹不可写 / 游戏运行时）、回到上一版确认框；
//      评审修复后的杀软临时占用、程序只换了一半、重启失败、闪退排查中不能回退、回退失败救援副本、回退成功只能立即重启、启动超时。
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

// ── S 节第四批：评审修复后的新错误码、回退后只能立即重启、排查中不能回退 ──
/** 新开页面（mock 状态从头来）→ 准备一个下载好、待替换的新版本，弹窗开着 */
const readyNew = async () => {
  await open();
  await mockCall("mock_v16_app_update", { error_mode: "none", download_step_ms: 20 });
  await openDialog();
  await page.getByTestId("app-update-download").click();
  await dialog().getByTestId("app-update-ready").waitFor();
};
const applyWith = async (mode) => {
  await mockCall("mock_v16_app_update", { error_mode: mode });
  await page.getByTestId("app-update-apply").click();
  await dialog().getByTestId("app-update-error").waitFor();
  await dialog().getByTestId("app-update-error").scrollIntoViewIfNeeded();
};
await run("杀软临时占用", async () => {
  await readyNew();
  await applyWith("file_locked");
  await shot("S-替换失败-文件被杀软临时占用");
});
await run("程序只换了一半", async () => {
  await readyNew();
  await applyWith("swap_broken_steps");
  await dialog().getByTestId("app-update-rename-steps").waitFor();
  await shot("S-替换失败-程序只换了一半");
});
await run("重启失败", async () => {
  await readyNew();
  await mockCall("mock_v16_app_update", { error_mode: "none" });
  await page.getByTestId("app-update-apply").click();
  await mockCall("mock_v16_app_update", { error_mode: "restart_failed" });
  await dialog().getByTestId("app-update-restart").click();
  await dialog().getByTestId("app-update-error").waitFor();
  await dialog().getByTestId("app-update-error").scrollIntoViewIfNeeded();
  await shot("S-重启失败-当前管家还开着");
});
/** 新开页面，造一个可以回到上一版的状态，停在设置页卡片 */
const rollbackReady = async () => {
  await open();
  const [a, b] = JSON.parse(fs.readFileSync(path.join(root, "package.json"), "utf8")).version.split(".");
  await mockCall("mock_v16_app_update", { error_mode: "none", can_rollback: true, rollback_version: `${a}.${Number(b) - 1}.0` });
  const card = await toCard();
  await card.getByTestId("app-rollback-btn").waitFor();
  return card;
};
await run("排查中不能回退", async () => {
  await rollbackReady();
  await mockCall("mock_v16_app_update", { bisect_active: true });
  await nav("首页");
  const card = await toCard();
  await card.getByTestId("app-rollback-bisect").waitFor();
  await shot("S-设置卡片-闪退排查中不能回退");
  // 状态还没刷新、后端先拒绝：错误码说明 + 去问题修复页
  await mockCall("mock_v16_app_update", { bisect_active: false });
  await nav("首页");
  await toCard();
  await mockCall("mock_v16_app_update", { bisect_active: true });
  await card.getByTestId("app-rollback-btn").click();
  await page.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
  await card.getByTestId("app-update-error").waitFor();
  await card.getByTestId("app-update-error").scrollIntoViewIfNeeded();
  await shot("S-回退被拒-正在闪退排查");
  await mockCall("mock_v16_app_update", { bisect_active: null });
});
await run("回退失败救援副本", async () => {
  const card = await rollbackReady();
  await mockCall("mock_v16_app_update", { error_mode: "rollback_rescue" });
  await card.getByTestId("app-rollback-btn").click();
  await page.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
  await card.getByTestId("app-update-guard-dir").waitFor();
  await card.getByTestId("app-update-error").scrollIntoViewIfNeeded();
  await shot("S-回退失败-留下救援副本");
  await mockCall("mock_v16_app_update", { error_mode: "none" });
});
await run("回退成功只能立即重启", async () => {
  const card = await rollbackReady();
  await card.getByTestId("app-rollback-btn").click();
  await page.getByTestId("app-rollback-confirm").waitFor();
  await shot("S-回到上一版确认框");
  await page.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
  await page.getByRole("dialog", { name: "需要立即重启管家" }).waitFor();
  await shot("S-回退成功-只能立即重启");
});

// ── R 节：进存档保护 ──
const toTab = async (view, tabName) => {
  await closeDialogs();
  await nav("首页");
  await nav(view);
  await page.locator("main").getByRole("tab", { name: new RegExp(`^${tabName}`) }).first().click();
};
await run("R-存档与保护", async () => {
  await open();
  await toTab("玩法方案", "存档与备份");
  await page.getByTestId("save-guard-line").first().waitFor();
  await shot("R-存档页-保护说明与每个存档的状态");
});
await run("R-存档详情", async () => {
  await page.getByTestId("save-guard-open").first().click();
  await page.getByTestId("save-guard-detail").locator("[data-used-mod]").first().waitFor();
  await shot("R-存档详情");
});
await run("R-内置模组低版本", async () => {
  await mockCall("mock_v16_save_guard", { builtin_version: "1.1.0", unscanned: true, scan_ms: 120000 });
  await toTab("玩法方案", "存档与备份");
  await page.getByTestId("save-guard-builtin").waitFor();
  await shot("R-存档页-内置模组低版本与还没检查");
  await mockCall("mock_v16_save_guard", { builtin_version: "1.2.0", unscanned: false, bisect_active: true });
  await toTab("玩法方案", "存档与备份");
  await page.getByTestId("save-guard-bisect").waitFor();
  await shot("R-存档页-闪退排查期间");
  await mockCall("mock_v16_save_guard", { bisect_active: null });
});

// ── Q 节：启动体检 ──
await run("Q-启动体检", async () => {
  await toTab("问题修复", "启动体检");
  await page.getByTestId("boot-latest").waitFor();
  await shot("Q-启动体检-最近一次与和上次比");
  await page.getByTestId("boot-stages").evaluate((el) => el.scrollIntoView({ block: "start" }));
  await shot("Q-启动体检-8个阶段与慢模组");
  await page.getByTestId("boot-advisories").evaluate((el) => el.scrollIntoView({ block: "start" }));
  await shot("Q-启动体检-体检建议");
});
await run("Q-SinZ确认框", async () => {
  await page.getByTestId("sinz-disable").click();
  await page.getByTestId("sinz-confirm").waitFor();
  await shot("Q-停用SinZ确认框");
  await closeDialogs();
});
await run("Q-音乐边播边读", async () => {
  await mockCall("mock_v16_boot", { music_status: "outdated", notes_zh: ["检测到旧版手工包「Streamed Vorbis Music Optimizer」，启用后由管家接管"] });
  await toTab("问题修复", "启动体检");
  await page.getByTestId("music-note").evaluate((el) => el.closest("section").scrollIntoView({ block: "start" }));
  await shot("Q-音乐边播边读-需刷新与旧手工包");
  await mockCall("mock_v16_boot", { music_status: "not_applied", notes_zh: [] });
  await toTab("问题修复", "启动体检");
  await page.getByTestId("music-apply").click();
  await page.getByTestId("music-confirm").waitFor();
  await shot("Q-音乐边播边读-开启前预览");
  await closeDialogs();
});
await run("Q-历史详情", async () => {
  await page.getByTestId("boot-history").evaluate((el) => el.scrollIntoView({ block: "start" }));
  await shot("Q-启动历史");
  await page.getByTestId("boot-history").locator("[data-run]").first().click();
  await page.getByTestId("boot-run-detail").locator("[data-stage]").first().waitFor();
  await shot("Q-某次启动详情");
  await closeDialogs();
});
await run("Q-首页加载卡片", async () => {
  await mockCall("mock_v16_launch_state", { phase: "loading" });
  await nav("首页");
  await page.getByTestId("home-launch-elapsed").waitFor();
  await shot("Q-首页加载卡片-加载中");
  await mockCall("mock_v16_launch_state", { phase: "ready" });
  await page.getByTestId("home-launch-took").waitFor();
  await shot("Q-首页加载卡片-到标题画面");
  await mockCall("mock_v16_launch_state", { phase: "loading" });
  await page.getByTestId("home-launch-elapsed").waitFor();
  await mockCall("mock_v16_launch_state", { phase: "timeout" });
  await page.getByTestId("home-launch-timeout").waitFor();
  await shot("Q-首页加载卡片-超过10分钟已停止计时");
  await mockCall("mock_v16_launch_state", { phase: "exited" });
});

if (errors.length) console.log("页面错误：", errors);
await browser.close();
await server.close();
process.exit(errors.length ? 1 : 0);
