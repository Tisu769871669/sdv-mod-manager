// V1.5 新界面截图（浏览器 + 开发环境 IPC mock）
// 用法：SHOTS_DIR=shots/v15 node tests/e2e/v15-shots.mjs
//   可选：CHROME_PATH；V15_SHOT_W / V15_SHOT_H / V15_SHOT_DSF（默认 1000×720 @1.25）；V15_SHOT_FONT=system（微软雅黑等系统字体）；V15_STRESS=1（极端长名字数据）
// 覆盖：P 节高清立绘（角色详情高清一行、整套联动说明、全员高清、状态条、失效回退、暂存区立绘包）；F1 停用 / 卸载 / 切换方案 / 多选一前的「会往存档里加东西」确认框、筛选与详情；F2 版本变化检查框；
//      F3 存档列表按钮、首页最近存档下拉、多方案选择框、不一致提醒条；F4 汉化总览；F5 随父模组停用与单独启用提醒。
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const out = path.resolve(root, process.env.SHOTS_DIR || "shots/v15");
fs.mkdirSync(out, { recursive: true });
const W = Number(process.env.V15_SHOT_W || 1000);
const H = Number(process.env.V15_SHOT_H || 720);
const DSF = Number(process.env.V15_SHOT_DSF || 1.25);
const FONT = process.env.V15_SHOT_FONT === "system" ? "system" : "bundled";
const ONLY = process.env.V15_ONLY;

const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1", strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });
const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: DSF, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
await ctx.addInitScript(
  ([font, stress]) => {
    localStorage.setItem("sdv.onboarded.v1", "x");
    if (stress) localStorage.setItem("sdv.mock.stress", "1");
    localStorage.setItem("sdv.appearance.v1", JSON.stringify({ mode: "light", season: "spring", cjkFont: font }));
  },
  [FONT, !!process.env.V15_STRESS],
);
const page = await ctx.newPage();
page.setDefaultTimeout(15000);
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url, { timeout: 60000 });
await page.addStyleTag({ content: "*,*::before,*::after{animation-duration:0s!important;transition-duration:0s!important;caret-color:transparent!important}" });
await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: 60000 });
await page.evaluate(() => document.fonts.ready);

const tag = `${W}x${H}@${DSF}${FONT === "system" ? "-yahei" : ""}`;
/** 截图前关掉无关的提示（keepToast=true 时保留，比如「单独启用提醒」那张就是要拍提示） */
const clearToasts = async () => {
  for (let i = 0; i < 6; i++) {
    const b = page.locator("[role=status] button[aria-label=关闭]").first();
    if (!(await b.count())) break;
    await b.click().catch(() => {});
    await page.waitForTimeout(60);
  }
};
const shot = async (name, keepToast = false) => {
  if (!keepToast) await clearToasts();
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
const dialog = () => page.getByRole("dialog").last();
const esc = async () => {
  for (let i = 0; i < 3; i++) {
    if (!(await page.locator("[role=dialog], [role=menu]").count())) break;
    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
  }
};
/** 触发一次全局刷新（检查更新会 bump 总览与方案） */
const refresh = async () => {
  await page.getByTitle("查询所有模组、汉化和 SMAPI 有没有新版本").click();
  await page.getByRole("status").filter({ hasText: /新版本|最新/ }).first().waitFor();
};
const run = async (name, fn) => {
  if (ONLY && !name.includes(ONLY)) return;
  try {
    await fn();
  } catch (e) {
    console.log("✘", name, String(e?.message ?? e).split("\n")[0]);
    await page.screenshot({ path: path.join(out, `${tag}-ERROR-${name}.png`) });
  }
  await esc();
};
const searchLib = async (q) => {
  await nav("我的模组");
  await page.getByLabel(/搜索我的模组/).fill(q);
  await page.locator("main [data-row-index]").first().waitFor();
};

await run("F3-首页最近存档下拉", async () => {
  await nav("首页");
  await page.getByTestId("home-play-saves").click();
  await page.getByRole("menu", { name: "最近的存档" }).getByRole("menuitem").first().waitFor();
  await shot("F3-首页最近存档下拉");
});

await run("F3-首页不一致提醒条", async () => {
  await mockCall("mock_v15_scenario", { mismatch: true });
  await nav("首页");
  await refresh();
  await page.getByTestId("mismatch-banner").waitFor();
  await page.getByTestId("mismatch-banner").scrollIntoViewIfNeeded();
  await shot("F3-首页不一致提醒条");
  await mockCall("mock_v15_scenario", { mismatch: false });
  await refresh();
});

await run("F3-存档列表按钮", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /存档与备份/ }).click();
  await page.getByTestId("save-play").first().waitFor();
  await shot("F3-存档列表按钮");
});

await run("F3-多方案选择框", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /存档与备份/ }).click();
  const card = page.locator("main article").filter({ hasText: /向日葵农场|超长农场名称/ }).first();
  await card.getByTestId("save-play").click();
  await page.getByTestId("choose-profile-dialog").waitFor();
  await shot("F3-多方案选择框");
});

await run("F1-切换方案确认框（从存档启动）", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /存档与备份/ }).click();
  const card = page.locator("main article").filter({ hasText: "溪谷农场" }).first();
  await card.getByTestId("save-play").click();
  await page.getByTestId("save-risk-dialog").waitFor();
  await shot("F1-切换方案确认框_从存档启动");
});

await run("F2-版本变化检查框", async () => {
  await mockCall("mock_v15_scenario", { version_change: "game_only" });
  await nav("首页");
  await page.getByTestId("home-play").click();
  await page.getByTestId("version-change-dialog").waitFor();
  await shot("F2-版本变化检查框");
  await esc();
  await mockCall("mock_v15_scenario", { version_change: null });
});

await run("F1-停用确认框", async () => {
  await searchLib("Stardew Valley Expanded");
  await page.locator("main").getByRole("switch", { name: /^停用 Stardew Valley Expanded$/ }).click();
  const impact = page.getByRole("dialog").filter({ hasText: /依赖/ });
  if (await impact.waitFor({ timeout: 2500 }).then(() => true, () => false)) {
    await impact.getByRole("checkbox").check();
    await impact.getByRole("button", { name: /连同这/ }).click();
  }
  await page.getByTestId("save-risk-dialog").waitFor();
  await shot("F1-停用确认框");
});

await run("F1-卸载确认框（没绑定存档时选一个）", async () => {
  await mockCall("update_profile", { profile_id: "profile_full", bound_save_folder: "" });
  await refresh();
  await searchLib("Sunberry Village");
  await page.locator("main [data-row-index]").first().locator("button[data-row-focus]").click();
  await page.getByRole("dialog").getByRole("button", { name: "卸载" }).click();
  await page.getByTestId("save-risk-dialog").waitFor();
  await page.getByLabel("要备份的存档").waitFor();
  await shot("F1-卸载确认框_选存档备份");
  await esc();
  await mockCall("update_profile", { profile_id: "profile_full", bound_save_folder: "Sunflower_352718935" });
  await refresh();
});

await run("F1-切换方案对话框", async () => {
  await nav("我的模组");
  await page.getByTitle("当前玩法方案：点击切换").click();
  await page.getByRole("menuitem", { name: /原版\+功能/ }).click();
  await page.getByTestId("switch-save-risk").waitFor();
  await shot("F1-切换方案对话框提示");
  await dialog().getByRole("button", { name: /应用切换/ }).click();
  await page.getByTestId("save-risk-dialog").waitFor();
  await shot("F1-切换方案确认框");
});

await run("F1-多选一换选确认框", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /多选一/ }).click();
  const grp = page.locator("main section, main article").filter({ hasText: "农场地图" }).first();
  await grp.getByRole("radio", { name: /Immersive Farm 2/ }).first().click();
  await page.getByTestId("save-risk-dialog").waitFor();
  await shot("F1-多选一换选确认框");
});

await run("F1-我的模组筛选", async () => {
  await nav("我的模组");
  await page.getByTestId("filter-adds-to-save").click();
  await page.locator("main [data-row-index]").first().waitFor();
  await shot("F1-我的模组筛选");
  await page.getByTestId("filter-adds-to-save").click();
});

await run("F1-详情抽屉", async () => {
  await searchLib("Ridgeside Village");
  await page.locator("main").getByRole("button", { name: /^Ridgeside Village，/ }).first().click();
  await page.getByTestId("drawer-save-content").waitFor();
  await shot("F1-详情抽屉");
});

await run("F5-随父模组停用", async () => {
  await searchLib("AHM Extra Treats");
  await page.locator("main").getByText("随父模组停用").first().waitFor();
  await shot("F5-随父模组停用列表");
  await page.locator("main [data-row-index]").first().locator("button[data-row-focus]").click();
  await page.getByTestId("drawer-parent-disabled").waitFor();
  await shot("F5-随父模组停用详情");
});

await run("F5-单独启用提醒", async () => {
  await searchLib("AHM Extra Treats");
  await page.locator("main").getByRole("switch", { name: /AHM Extra Treats/ }).click();
  await page.getByRole("status").filter({ hasText: "已停用" }).first().waitFor();
  await page.waitForFunction(() => {
    const sw = [...document.querySelectorAll("main [role=switch]")].find((x) => /AHM Extra Treats/.test(x.getAttribute("aria-label") ?? ""));
    return sw && sw.getAttribute("aria-checked") === "false" && !sw.disabled;
  });
  await clearToasts();
  await page.locator("main").getByRole("switch", { name: /AHM Extra Treats/ }).click();
  await page.getByRole("status").filter({ hasText: "父模组" }).first().waitFor();
  await shot("F5-单独启用提醒", true);
});

await run("F4-汉化总览", async () => {
  await nav("汉化中心");
  await page.getByTestId("l10n-overview").waitFor();
  await shot("F4-汉化总览");
  await page.locator("[data-l10n-group=untranslated_with_text] button[aria-expanded]").click();
  await page.locator("[data-l10n-group=untranslated_with_text]").scrollIntoViewIfNeeded();
  await shot("F4-汉化总览_第8类展开");
  await page.locator("[data-l10n-group=untranslated_with_text] button[aria-expanded]").click();
  await page.locator("[data-l10n-group=overlay_unpaired] button[aria-expanded]").click();
  await page.locator("[data-l10n-group=overlay_unpaired]").scrollIntoViewIfNeeded();
  await shot("F4-汉化总览_第4类展开");
});

await run("F1-闪退排查开始页", async () => {
  await nav("问题修复");
  await page.locator("main").getByRole("tab", { name: /闪退排查/ }).click();
  await page.getByText(/会往存档里加东西的模组/).first().waitFor();
  await shot("F1-闪退排查开始页提醒");
});

// ── P 节：高清立绘 ──
const openNpcShot = async (q) => {
  await nav("角色图鉴");
  await page.getByLabel("搜索角色").fill(q);
  await page.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
  const d = page.getByRole("dialog", { name: "角色详情" });
  await d.getByTestId("npc-look-section").waitFor();
  return d;
};
await run("HD-角色详情高清立绘", async () => {
  const d = await openNpcShot("Sophia");
  await d.getByTestId("npc-look-section").getByRole("tab", { name: "分开选" }).click();
  await d.getByTestId("npc-look-hd-warnings").locator("summary").click();
  await d.getByTestId("npc-look-row-hd").scrollIntoViewIfNeeded();
  await shot("HD-角色详情高清立绘_分开选与文件提示");
  await d.getByTestId("npc-look-portraiture").scrollIntoViewIfNeeded();
  await shot("HD-角色详情_Portraiture提示改写");
  await page.keyboard.press("Escape");
  await page.getByLabel("搜索角色").fill("");
});
await run("HD-整套换与PortraiturePlus提醒", async () => {
  const d = await openNpcShot("Haley");
  await d.getByTestId("npc-look-section").getByRole("tab", { name: "整套换" }).click();
  await d.getByTestId("npc-look-row-hd").scrollIntoViewIfNeeded();
  await shot("HD-整套换联动说明与PortraiturePlus提醒");
  await page.keyboard.press("Escape");
  await page.getByLabel("搜索角色").fill("");
});
await run("HD-高清盖住普通立绘提示", async () => {
  const d = await openNpcShot("Abigail");
  await d.getByTestId("npc-look-section").getByRole("tab", { name: "分开选" }).click();
  await d.getByTestId("npc-look-row-portrait").getByTestId("npc-look-option").nth(2).click();
  await page.getByRole("status").filter({ hasText: "对话里还是会显示高清立绘" }).first().waitFor();
  await shot("HD-高清盖住普通立绘时的提示", true);
  await page.keyboard.press("Escape");
  await page.getByLabel("搜索角色").fill("");
});
await run("HD-全员高清", async () => {
  await nav("角色图鉴");
  await page.getByTestId("npc-look-bulk").click();
  await page.getByTestId("npc-look-bulk-hd").first().scrollIntoViewIfNeeded();
  await shot("HD-全员换成_高清立绘列表", true);
  await page.getByTestId("npc-look-bulk-hd").first().click();
  await page.getByTestId("npc-look-bulk-hd-dialog").waitFor();
  await shot("HD-全员不用高清确认框");
});
await run("HD-状态条有新版", async () => {
  await mockCall("mock_npc_look_state", { state: "update" });
  await nav("首页");
  await nav("角色图鉴");
  await page.getByTestId("npc-look-status").getByText(/新版支持按角色选高清立绘/).waitFor();
  await shot("HD-状态条_1.0.0到1.1.0");
  await mockCall("mock_npc_look_state", { state: "ready" });
});
await run("HD-失效回退提示", async () => {
  await nav("角色图鉴");
  await mockCall("set_npc_look_choice", { npc_id: "Sophia", kind: "hd", option_id: "LemurKat.SophiaHD" });
  const key = (await mockCall("list_suites", { search: "10612" })).items.find((x) => x.nexus_mod_id === "10612").suite_key;
  await mockCall("toggle_mods", { target_type: "suite", targets: [key], enable: false, dry_run: false, cascade_dependents: false });
  await page.getByTestId("npc-look-cleaned").waitFor();
  await shot("HD-失效回退提示");
  await mockCall("toggle_mods", { target_type: "suite", targets: [key], enable: true, dry_run: false, cascade_dependents: false });
  await page.getByTestId("npc-look-cleaned").getByRole("button", { name: "知道了" }).click();
});
await run("HD-暂存区立绘包", async () => {
  await nav("更新与安装");
  const card = page.getByTestId("portraiture-pack-card");
  await card.waitFor();
  for (const d of await card.locator("details").all()) await d.locator("summary").click();
  await card.scrollIntoViewIfNeeded();
  await shot("HD-暂存区Portraiture立绘包");
});

if (errors.length) console.log("页面错误：", errors);
await browser.close();
await server.close();
