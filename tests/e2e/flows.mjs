// 前端关键流程端到端验收（浏览器 + 开发环境 IPC mock）
// 用法：npm run e2e    （可选环境变量 CHROME_PATH 指定 Chromium 可执行文件；SHOTS_DIR 保存每步截图）
// 自动启动 vite 开发服务器（mock 仅在开发环境存在），依次跑：首次引导 → 一键下载并更新 → 撤销 → 合集汉化包确认卡 → 搜索并连同汉化安装一个模组
// → 停用 / 撤销 / 启用 → 缺前置一键装 → 日志医生与分享日志 → 兼容状态筛选 → 开始游戏；最后输出性能数据。
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

// fileURLToPath：Windows 上 URL.pathname 是 /C:/...，直接拼会变成 C:\C:\... 导致 ENOENT
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const shots = process.env.SHOTS_DIR;
if (shots) fs.mkdirSync(shots, { recursive: true });

const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1", strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });
const ctx = await browser.newContext({ viewport: { width: 1366, height: 768 }, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
const page = await ctx.newPage();
page.setDefaultTimeout(12000);
const FIRST_LOAD_MS = Number(process.env.E2E_FIRST_LOAD_MS || 60000);
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));

const results = [];
let step = 0;
async function flow(name, fn) {
  const t0 = Date.now();
  try {
    await fn();
    results.push({ name, ok: true, ms: Date.now() - t0 });
    console.log(`✔ ${name}（${Date.now() - t0}ms）`);
  } catch (e) {
    results.push({ name, ok: false, error: String(e?.message ?? e).split("\n")[0] });
    console.log(`✘ ${name}: ${String(e?.message ?? e).split("\n")[0]}`);
  }
  if (shots) await page.screenshot({ path: path.join(shots, `${String(++step).padStart(2, "0")}-${name}.png`) });
}
const nav = (label) => page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
const toast = (re) => page.getByRole("status").filter({ hasText: re }).first().waitFor({ timeout: 10000 });

// 首次加载要等 Vite 冷编译，Windows 上会超过平时的操作超时，单独放宽
await page.goto(url, { timeout: FIRST_LOAD_MS });

await flow("首次启动引导（含填写 N 网会员 Key）", async () => {
  const dlg = page.getByRole("dialog", { name: "首次设置" });
  await dlg.waitFor();
  await dlg.getByRole("button", { name: "开始" }).click();
  await dlg.getByText(/找到星露谷/).waitFor();
  await dlg.getByRole("button", { name: "路径没问题" }).click();
  await dlg.locator("input[type=password]").fill("premium-demo-key");
  await dlg.getByRole("button", { name: "保存并继续" }).click();
  await dlg.getByText(/找到 \d+ 个模组/).waitFor({ timeout: 10000 });
  await dlg.getByRole("button", { name: "进入首页" }).click();
  await dlg.waitFor({ state: "detached" });
});

await flow("首页回答能不能玩 + 待办清单", async () => {
  await page.getByRole("heading", { level: 1 }).filter({ hasText: /开玩|开不了/ }).waitFor();
  const n = await page.getByTestId("todo-list").locator("li").count();
  if (n < 3) throw new Error(`待办只有 ${n} 条`);
});

const updCount = async () => Number((await page.getByTestId("update-all").innerText()).match(/（(\d+) 个）/)[1]);
let beforeUpdate = 0;
let afterUpdate = 0;
await flow("一键下载并更新（会员：能确定的直接装好，结果条一句话，不弹窗）", async () => {
  await page.getByRole("button", { name: /检查更新/ }).first().click();
  await toast(/个模组有新版本|都是最新/);
  await nav("更新与安装");
  await page.waitForFunction(() => { const b = document.querySelector("[data-testid=update-all]"); return b && !b.disabled; });
  beforeUpdate = await updCount();
  await page.getByTestId("update-all").click();
  const bar = page.getByTestId("result-bar");
  await bar.waitFor({ timeout: 90000 });
  const summary = await page.getByTestId("result-summary").innerText();
  if (!/^已更新 \d+ 个/.test(summary)) throw new Error(`结果条应写「已更新 N 个」，实际：${summary}`);
  if (await page.getByRole("dialog").count()) throw new Error("一键更新不应再弹二次确认或全屏报告");
  // 需要手动选文件的汉化不能静默跳过
  await bar.getByTestId("result-manual").getByText("需手动选文件").first().waitFor();
  await bar.getByTestId("result-manual").getByText(/Rodney O'Brien/).first().waitFor();
  await page.waitForTimeout(500);
  afterUpdate = await updCount();
  if (!(afterUpdate < beforeUpdate)) throw new Error(`可更新数没有减少：${beforeUpdate} → ${afterUpdate}`);
  // 措辞差异：逐条对比 + 采用新版
  await bar.getByTestId("wording-diff-note").getByRole("button", { name: "对比一下" }).click();
  const dlg = page.getByRole("dialog", { name: "这次装了什么" });
  await dlg.getByTestId("wording-diffs").waitFor();
  await dlg.getByTestId("wording-diff").first().getByRole("button", { name: "采用新版" }).click();
  await toast(/已采用新版措辞 1 条/);
  await dlg.getByTestId("wording-diff").first().getByText("已采用新版").waitFor();
  await dlg.getByRole("button", { name: "知道了" }).click();
  await dlg.waitFor({ state: "detached" });
});

await flow("结果条离开页面后仍在（直到手动关掉）", async () => {
  await nav("首页");
  await page.getByTestId("todo-list").waitFor();
  await nav("更新与安装");
  await page.getByTestId("result-bar").waitFor();
  const summary = await page.getByTestId("result-summary").innerText();
  if (!/^已更新 \d+ 个/.test(summary)) throw new Error(`回到页面后结果条内容不对：${summary}`);
});

await flow("撤销刚才的一键更新", async () => {
  await page.getByTestId("result-undo").click();
  await toast(/已撤销这次更新/);
  await page.getByTestId("result-summary").getByText(/已撤销这次更新/).waitFor();
  await page.waitForTimeout(500);
  const n = await updCount();
  if (!(n > afterUpdate)) throw new Error(`撤销后可更新数应回升：${afterUpdate} → ${n}`);
  await page.getByRole("button", { name: "关闭结果" }).click();
});

await flow("合集汉化包确认卡：只装勾选的", async () => {
  const card = page.getByTestId("collection-card");
  await card.scrollIntoViewIfNeeded();
  const what = await card.getByTestId("collection-what").innerText();
  if (!/包含 29 个模组汉化的合集包，对应你已装的 \d+ 个/.test(what)) throw new Error(`第一段说明不对：${what}`);
  await card.getByTestId("collection-group-absent").waitFor();
  // 已有更好的独立汉化默认不勾
  await card.getByTestId("collection-group-better").locator("summary").click();
  if (await card.getByTestId("collection-group-better").locator("input[type=checkbox]").first().isChecked()) throw new Error("已有独立汉化的子项不应默认勾选");
  const btn = card.getByTestId("collection-install");
  const n = Number((await btn.innerText()).match(/（(\d+) 个）/)[1]);
  await btn.click();
  await page.getByTestId("result-summary").getByText(/^已装好 1 个/).waitFor({ timeout: 15000 });
  if (n !== 1) throw new Error(`应只装勾选的 1 个，按钮显示 ${n}`);
  await page.getByTestId("collection-card").waitFor({ state: "detached" });
});

await flow("搜索并安装一个模组（连同汉化）", async () => {
  await nav("发现新模组");
  const box = page.getByLabel("N 网在线检索");
  await box.fill("Automate");
  await box.press("Enter");
  await page.getByRole("button", { name: /选文件 · 连汉化一起装/ }).first().click();
  const dlg = page.getByRole("dialog").last();
  await dlg.getByRole("radiogroup", { name: "中文汉化" }).waitFor();
  const zh = dlg.getByRole("radiogroup", { name: "中文汉化" }).getByRole("radio").first();
  if (!(await zh.getAttribute("aria-checked")).includes("true")) await zh.click();
  await dlg.getByRole("button", { name: /下载并安装（连同汉化）|下载到待安装/ }).click();
  await dlg.getByText(/已记住这个汉化/).waitFor({ timeout: 15000 });
  if (shots) await page.screenshot({ path: path.join(shots, "04b-安装结果.png") });
  await dlg.getByRole("button", { name: "完成" }).click();
  await dlg.waitFor({ state: "detached" });
});

await flow("停用 → 撤销 → 再停用 → 启用", async () => {
  await nav("我的模组");
  const search = page.getByLabel(/搜索我的模组/);
  await search.fill("djl"); // 拼音首字母：多角恋（duo jiao lian）甜蜜
  const sw = page.getByRole("switch", { name: /多角恋甜蜜/ }).first();
  await sw.waitFor();
  await sw.click();
  await toast(/已停用：多角恋甜蜜/);
  await page.locator("[data-toast-action]").filter({ hasText: "撤销" }).first().click();
  await toast(/已撤销/);
  await page.waitForFunction(() => document.querySelector('[role=switch][aria-label*="多角恋甜蜜"]')?.getAttribute("aria-checked") === "true");
  await page.getByRole("switch", { name: /多角恋甜蜜/ }).first().click();
  await page.waitForFunction(() => document.querySelector('[role=switch][aria-label*="多角恋甜蜜"]')?.getAttribute("aria-checked") === "false");
  await page.getByRole("switch", { name: /多角恋甜蜜/ }).first().click();
  await page.waitForFunction(() => document.querySelector('[role=switch][aria-label*="多角恋甜蜜"]')?.getAttribute("aria-checked") === "true");
});

await flow("缺前置一键装（准确名字 + 会员直接装好）", async () => {
  await nav("首页");
  await page.getByTestId("todo-list").getByRole("button", { name: /缺少前置/ }).click();
  await page.getByTestId("prereq-panel").waitFor();
  const card = page.getByTestId("issue-list").locator("li").filter({ hasText: "缺少前置" }).filter({ has: page.getByRole("button", { name: /^一键装上「/ }) }).first();
  await card.waitFor();
  const fixBtn = card.getByRole("button", { name: /^一键装上「/ });
  const want = (await fixBtn.innerText()).match(/「(.+)」/)[1];
  if (/\./.test(want)) throw new Error(`按钮里应是准确的模组名，实际「${want}」`);
  const all = await page.getByTestId("prereq-install-all").innerText();
  if (!/把缺的前置全部装上（\d+ 个）/.test(all)) throw new Error(`顶部按钮文字不对：${all}`);
  await fixBtn.click();
  const dlg = page.getByRole("dialog", { name: "把缺的前置装上" });
  await dlg.getByTestId("prereq-install-list").getByText(want, { exact: true }).waitFor();
  await dlg.getByTestId("prereq-install-confirm").click();
  await page.getByRole("dialog", { name: "前置安装结果" }).getByText("已下载并装好").waitFor({ timeout: 15000 });
  // M8：这一批前置是一个可以整体撤销的操作
  await page.getByRole("dialog", { name: "前置安装结果" }).getByTestId("prereq-undo").waitFor();
  await page.getByRole("dialog", { name: "前置安装结果" }).getByRole("button", { name: "完成" }).click();
  await page.waitForTimeout(500);
  const left = await page.getByTestId("issue-list").locator("li").filter({ hasText: `「${want}」` }).count();
  if (left) throw new Error(`装好后「${want}」的缺前置提示还在`);
});

await flow("日志医生：大白话 + 修法按钮 + 分享日志二次确认", async () => {
  await page.getByRole("tab", { name: /上次游戏的报错/ }).click();
  const issues = page.getByTestId("log-issues");
  await issues.getByTestId("log-issue").first().waitFor();
  const more = issues.getByRole("button", { name: /^展开全部/ });
  if (await more.count()) await more.click();
  const conflict = issues.locator('[data-rule="asset_conflict"]');
  await conflict.getByText(/怎么修/).waitFor();
  if ((await conflict.getByTestId("log-fix").count()) < 2) throw new Error("资源冲突应给出两个「停用」按钮");
  // 打开设置页的修法：直接进模组配置
  await issues.locator('[data-rule="config_error"]').getByTestId("log-fix").click();
  await page.getByRole("dialog", { name: "模组详情" }).getByRole("tab", { name: /模组配置/, selected: true }).waitFor();
  await page.keyboard.press("Escape");
  await page.getByRole("dialog", { name: "模组详情" }).waitFor({ state: "detached" });
  // 分享日志：必须勾选知情后才能上传
  await page.getByTestId("share-log").click();
  const dlg = page.getByRole("dialog", { name: "把日志上传到 smapi.io？" });
  await dlg.getByText(/电脑用户名/).first().waitFor();
  if (await dlg.getByTestId("share-log-confirm").isEnabled()) throw new Error("没勾选知情就能上传");
  await dlg.getByText("我知道上传后").click();
  await dlg.getByTestId("share-log-confirm").click();
  const url = await page.getByTestId("share-log-url").inputValue();
  if (!/^https:\/\/smapi\.io\/log\/\w+$/.test(url)) throw new Error(`分享链接不对：${url}`);
  await page.getByRole("dialog", { name: "分享链接拿到了" }).getByRole("button", { name: "完成" }).click();
});

await flow("兼容状态：首页待办 → 资产库筛出已损坏 → 详情说明", async () => {
  await nav("首页");
  await page.getByTestId("todo-list").getByRole("button", { name: /已损坏或停更/ }).click();
  await page.getByTestId("filter-compat-problem").and(page.locator("[aria-pressed=true]")).waitFor();
  const rows = page.locator("[data-testid=library] [data-row-index]");
  await rows.first().waitFor();
  const n = await rows.count();
  if (n < 1) throw new Error("已损坏筛选没有结果");
  await page.getByTestId("filter-compat-unofficial").click();
  await page.locator("main").getByRole("button", { name: /^Better Junimos/ }).first().click();
  const panel = page.getByRole("dialog", { name: "模组详情" }).getByTestId("compat-panel");
  await panel.getByText(/非官方修复版/).first().waitFor();
  await page.keyboard.press("Escape");
  await nav("更新与安装");
  await page.locator("[data-queue-key]").filter({ hasText: "Better Junimos" }).getByText("非官方修复版").waitFor();
});

await flow("角色图鉴：筛选有冲突 → 打开详情 → 停用一个美化模组", async () => {
  await nav("角色图鉴");
  const gallery = page.getByTestId("npc-gallery");
  await gallery.locator("[data-row-index]").first().waitFor();
  await gallery.getByRole("tab", { name: /^有冲突/ }).click();
  const cards = gallery.locator("[data-row-index] [data-row-focus]");
  await cards.first().waitFor();
  const labels = await cards.evaluateAll((els) => els.map((e) => e.getAttribute("aria-label")));
  if (!labels.length || labels.some((l) => !l.includes("有冲突"))) throw new Error(`「有冲突」筛选结果不对：${labels.join(" / ")}`);
  await cards.first().click();
  const d = page.getByRole("dialog", { name: "角色详情" });
  await d.getByTestId("npc-conflict").first().waitFor();
  const text = await d.getByTestId("npc-conflict").first().innerText();
  if (!/都想整个替换这个角色的.+游戏只会用其中一个/.test(text)) throw new Error(`冲突说明不是大白话：${text}`);
  // 停用一个正在生效的美化模组（走 toggle_mods；有下游依赖时会先弹停用影响预检）
  const look = d.getByTestId("npc-look").filter({ has: page.getByRole("switch", { checked: true }) }).first();
  const sw = look.getByRole("switch");
  const name = (await sw.getAttribute("aria-label")).replace(/^停用 /, "");
  await sw.click();
  const impact = page.getByRole("dialog", { name: /个模组依赖/ });
  if (await impact.waitFor({ timeout: 1500 }).then(() => true, () => false)) await impact.getByRole("button", { name: "只停用这一个" }).click();
  await toast(new RegExp(`已停用：${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`));
  await page.waitForFunction((n) => [...document.querySelectorAll('[role=dialog] [role=switch]')].some((el) => el.getAttribute("aria-label") === `启用 ${n}` && el.getAttribute("aria-checked") === "false"), name);
  // 撤销，恢复原状
  await page.locator("[data-toast-action]").filter({ hasText: "撤销" }).first().click();
  await toast(/已撤销/);
  await page.keyboard.press("Escape");
  await d.waitFor({ state: "detached" });
});

await flow("角色图鉴：剧情/幕后角色默认不显示、不计数 → 打开开关 → 打开剧情角色详情", async () => {
  await nav("角色图鉴");
  const gallery = page.getByTestId("npc-gallery");
  await gallery.locator("[data-row-index]").first().waitFor();
  await gallery.getByRole("tab", { name: /^全部/ }).click();
  const before = await gallery.getByTestId("npc-stats").innerText();
  const sw = gallery.getByRole("switch", { name: "显示剧情/幕后角色" });
  if ((await sw.getAttribute("aria-checked")) !== "false") throw new Error("「显示剧情/幕后角色」应默认关闭");
  const label = await sw.locator("xpath=..").innerText();
  const n = Number(/（(\d+)）/.exec(label)?.[1]);
  if (!(n > 0)) throw new Error(`开关上没有剧情/幕后角色人数：${label}`);
  await page.getByLabel("搜索角色").fill("RelicSpirit");
  await gallery.getByText("没有符合条件的角色").waitFor();
  await sw.click();
  const card = gallery.locator("[data-row-focus]").first();
  await card.waitFor();
  if (!(await card.getAttribute("aria-label")).includes("幕后角色")) throw new Error("幕后角色卡片缺少分组标注");
  const after = await gallery.getByTestId("npc-stats").innerText();
  if (after !== before) throw new Error(`打开开关后总人数变了：${before} → ${after}`);
  await page.getByLabel("搜索角色").fill("Ebb");
  await gallery.locator("[data-row-focus]").first().click();
  const d = page.getByRole("dialog", { name: "角色详情" });
  await d.getByText("剧情角色", { exact: true }).waitFor();
  await d.getByTestId("npc-group-portrait").waitFor();
  await page.keyboard.press("Escape");
  await d.waitFor({ state: "detached" });
  await page.getByLabel("搜索角色").fill("");
  await sw.click();
});

// ── 角色换装（NPC 外观选择） ──
const mockCall = (cmd, payload) =>
  page.evaluate(
    async ([c, p]) => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      return mockInvoke(c, p);
    },
    [cmd, payload ?? {}],
  );
const lookSummary = () => mockCall("get_npc_look_summary");
const openGallery = async () => {
  await nav("首页");
  await nav("角色图鉴");
  await page.getByTestId("npc-look-status").waitFor();
};
const openNpc = async (q) => {
  await page.getByLabel("搜索角色").fill(q);
  await page.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
  const d = page.getByRole("dialog", { name: "角色详情" });
  await d.getByTestId("npc-look-section").waitFor();
  return d;
};
const closeNpc = async () => {
  await page.keyboard.press("Escape");
  await page.getByRole("dialog", { name: "角色详情" }).waitFor({ state: "detached" });
  await page.getByLabel("搜索角色").fill("");
};
const optionCard = (scope, name) => scope.getByTestId("npc-look-option").filter({ has: page.getByText(name, { exact: true }) }).first();

await flow("角色换装：没装内置模组时的说明 → 安装 → 撤销 → 再装上", async () => {
  await mockCall("mock_npc_look_state", { state: "missing" });
  await openGallery();
  const bar = page.getByTestId("npc-look-status");
  await page.waitForFunction(() => document.querySelector("[data-testid=npc-look-status]")?.getAttribute("data-state") === "missing");
  if (!(await page.getByTestId("npc-look-bulk").isDisabled())) throw new Error("没装模组时「全员换成…」应该置灰");
  await bar.getByTestId("npc-look-mod-action").filter({ hasText: "安装内置模组" }).click();
  await toast(/换装模组装好了/);
  await page.waitForFunction(() => document.querySelector("[data-testid=npc-look-status]")?.getAttribute("data-state") === "ready");
  // 能撤销：toast 上的「撤销」走 rollback_job，和「后悔药」是同一条记录
  await page.locator("[data-toast-action]").filter({ hasText: "撤销" }).first().click();
  await toast(/已撤销/);
  await page.waitForFunction(() => document.querySelector("[data-testid=npc-look-status]")?.getAttribute("data-state") === "missing");
  await bar.getByTestId("npc-look-mod-action").click();
  await page.waitForFunction(() => document.querySelector("[data-testid=npc-look-status]")?.getAttribute("data-state") === "ready");
  // 有新版 → 更新
  await mockCall("mock_npc_look_state", { state: "update" });
  await openGallery();
  await bar.getByTestId("npc-look-mod-action").filter({ hasText: "更新" }).click();
  await toast(/换装模组更新好了/);
  await page.waitForFunction(() => document.querySelector("[data-testid=npc-look-status]")?.getAttribute("data-state") === "ready");
});

await flow("角色换装：详情里整套切换（立绘 + 行走图一起）", async () => {
  await openGallery();
  const d = await openNpc("Abigail");
  const sec = d.getByTestId("npc-look-section");
  await sec.getByText("游戏里也可以按 F6 切换，选择会同步到这里").waitFor();
  const sets = sec.getByTestId("npc-look-sets");
  await sets.waitFor();
  // 默认卡写明现在生效的是哪一套；每套写「立绘和行走图 / 只有立绘 / 只有行走图」
  await optionCard(sets, "默认").getByText(/现在生效的是/).waitFor();
  await optionCard(sets, "游戏原版").getByText("立绘和行走图").waitFor();
  await optionCard(sets, "OhoDavi 二次元立绘").getByText("只有立绘").waitFor();
  if (/option_id|suite_key|nexus:/.test(await sec.innerText())) throw new Error("外观一节露出了内部字段");
  await optionCard(sets, "游戏原版").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「游戏原版」").waitFor();
  await page.waitForFunction(() => document.querySelector("[data-testid=npc-look-sets] [data-selected]")?.textContent?.includes("游戏原版"));
  const ab = (await lookSummary()).items.find((x) => x.npc_id === "Abigail");
  if (ab.selected_portrait_id !== "vanilla" || ab.selected_sprite_id !== "vanilla") throw new Error(`整套切换没写进去：${ab.selected_portrait_id} / ${ab.selected_sprite_id}`);
  // 顶部「现在游戏里用的」直接显示选的那一套
  await d.getByText("现在游戏里用的（你选的）").waitFor();
  await closeNpc();
  const card = page.getByTestId("npc-gallery").locator("[data-row-focus]").filter({ hasText: "阿比盖尔" }).first();
  if (!(await card.getAttribute("aria-label")).includes("换装：游戏原版")) throw new Error("卡片角标没显示当前用的那一套");
});

await flow("角色换装：分开选（立绘一行、行走图一行）", async () => {
  const d = await openNpc("Abigail");
  const sec = d.getByTestId("npc-look-section");
  await sec.getByRole("tab", { name: "分开选" }).click();
  const portrait = sec.getByTestId("npc-look-row-portrait");
  const sprite = sec.getByTestId("npc-look-row-sprite");
  await optionCard(portrait, "OhoDavi 二次元立绘").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「OhoDavi 二次元立绘」").waitFor();
  await optionCard(sprite, "Peach yogurt 行走图美化").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「Peach yogurt 行走图美化」").waitFor();
  const ab = (await lookSummary()).items.find((x) => x.npc_id === "Abigail");
  if (ab.selected_portrait_id !== "nexus:1839" || ab.selected_sprite_id !== "nexus:30139") throw new Error(`分开选结果不对：${ab.selected_portrait_id} / ${ab.selected_sprite_id}`);
  if ((await optionCard(portrait, "OhoDavi 二次元立绘").getAttribute("aria-checked")) !== "true") throw new Error("立绘一行没标出正在用的");
  // 整套模式下：两边用了不同的套，提示切到分开选
  await sec.getByRole("tab", { name: "整套换" }).click();
  await sec.getByText(/分别用了不同的套/).waitFor();
  await closeNpc();
  const card = page.getByTestId("npc-gallery").locator("[data-row-focus]").filter({ hasText: "阿比盖尔" }).first();
  if (!(await card.getAttribute("aria-label")).includes("换装：自己搭配")) throw new Error("立绘行走图分开选后卡片应显示「自己搭配」");
  // 不完整的套写中文说明；Portraiture 接管的角色有提示
  const j = await openNpc("Jas");
  await j.getByTestId("npc-look-section").getByRole("tab", { name: "分开选" }).click();
  await j.getByTestId("npc-look-partial").getByText(/只画了部分季节的衣服/).first().waitFor();
  await closeNpc();
  const so = await openNpc("Sophia");
  await so.getByTestId("npc-look-portraiture").getByText(/对话时显示的是 Portraiture 的高清立绘/).waitFor();
  await closeNpc();
});

await flow("角色换装：全员换成某一套（确认框写明改几个、几个不变）", async () => {
  const before = await lookSummary();
  const covered = before.items.filter((x) => x.sets.some((s) => s.id === "nexus:1839")).length;
  const total = before.items.length;
  const alissa = before.items.find((x) => x.npc_id === "Alissa");
  await page.getByTestId("npc-look-bulk").click();
  const row = page.getByTestId("npc-look-bulk-list").getByRole("menuitem").filter({ hasText: "OhoDavi 二次元立绘" });
  const rowText = await row.innerText();
  if (!rowText.includes(`${covered} 位`)) throw new Error(`列表里的覆盖人数不对：${rowText}（应为 ${covered}）`);
  await row.click();
  const dlg = page.getByRole("dialog", { name: "全员换成「OhoDavi 二次元立绘」？" });
  const counts = await dlg.getByTestId("npc-look-bulk-counts").innerText();
  if (!counts.includes(`会把 ${covered} 位角色`) || !counts.includes(`另有 ${total - covered} 位没有这一套，保持不变`)) throw new Error(`确认框人数不对：${counts}`);
  await dlg.getByTestId("npc-look-bulk-confirm").click();
  await toast(new RegExp(`已把 ${covered} 位角色换成「OhoDavi 二次元立绘」`));
  const after = await lookSummary();
  for (const it of after.items) {
    const has = it.sets.find((s) => s.id === "nexus:1839");
    if (has && it.selected_portrait_id !== "nexus:1839") throw new Error(`${it.npc_id} 没换过去`);
    if (has && !has.has_sprite && it.selected_sprite_id !== null) throw new Error(`${it.npc_id} 的行走图应回到默认`);
  }
  const al = after.items.find((x) => x.npc_id === "Alissa");
  if (al.selected_portrait_id !== alissa.selected_portrait_id || al.selected_sprite_id !== alissa.selected_sprite_id) throw new Error("没有这一套的角色被改了");
});

await flow("角色换装：全部恢复默认（二次确认）", async () => {
  const n = (await lookSummary()).customized_npc_count;
  if (!(n > 0)) throw new Error("前面应该已经有自定义的角色");
  await page.getByTestId("npc-look-reset-all").click();
  const dlg = page.getByRole("dialog", { name: "全部恢复默认？" });
  await dlg.getByText(new RegExp(`${n}\\s*位角色`)).waitFor();
  await dlg.getByRole("button", { name: "取消" }).click();
  if ((await lookSummary()).customized_npc_count !== n) throw new Error("取消后不应该改动");
  await page.getByTestId("npc-look-reset-all").click();
  await page.getByRole("dialog", { name: "全部恢复默认？" }).getByRole("button", { name: "全部恢复默认" }).click();
  await toast(new RegExp(`已把 ${n} 位角色恢复默认`));
  if ((await lookSummary()).customized_npc_count !== 0) throw new Error("恢复默认后还有自定义");
  await page.waitForFunction(() => document.querySelector("[data-testid=npc-look-reset-all]")?.disabled);
});

await flow("角色换装：选的那一套所在模组被停用 → 提示哪些角色回到了默认", async () => {
  await mockCall("set_npc_look_choice", { npc_id: "Alissa", kind: "both", option_id: "nexus:7286" });
  const rsv = (await mockCall("list_suites", { search: "Ridgeside Village" })).items.find((s) => s.nexus_mod_id === "7286").suite_key;
  // 不在图鉴页时：弹一条提示，能直接去图鉴
  await nav("我的模组");
  await mockCall("toggle_mods", { target_type: "suite", targets: [rsv], enable: false, dry_run: false, cascade_dependents: false });
  await toast(/1 位角色的外观回到了默认/);
  await page.getByRole("status").filter({ hasText: "艾莉莎" }).first().waitFor();
  await page.locator("[data-toast-action]").filter({ hasText: "去角色图鉴看看" }).first().click();
  const note = page.getByTestId("npc-look-cleaned");
  await note.getByText(/艾莉莎（立绘、行走图）/).waitFor();
  if ((await lookSummary()).items.some((x) => x.npc_id === "Alissa" && x.has_custom_choice)) throw new Error("失效的选择应该被清掉");
  await note.getByRole("button", { name: "知道了" }).click();
  await note.waitFor({ state: "detached" });
  await mockCall("toggle_mods", { target_type: "suite", targets: [rsv], enable: true, dry_run: false, cascade_dependents: false });
});

await flow("闪退提示：看日志医生 / 开始二分排查两个入口", async () => {
  await nav("我的模组");
  await page.evaluate(() => localStorage.setItem("sdv.mock.crash", "1"));
  await page.getByTitle(/^开始游戏/).click();
  const dlg = page.getByTestId("crash-dialog");
  await dlg.waitFor({ timeout: 30000 });
  await dlg.getByText(/SMAPI-crash\.txt/).waitFor();
  await page.getByTestId("crash-open-log").waitFor();
  await page.getByTestId("crash-start-bisect").click();
  await page.getByTestId("bisect-setup").waitFor();
});

await flow("闪退二分排查：备份存档 → 每轮启动并确认 → 找到嫌疑 → 嫌疑保持停用、其余恢复", async () => {
  await page.getByTestId("bisect-estimate").waitFor();
  await page.getByTestId("bisect-start").click();
  await toast(/排查开始了/);
  let rounds = 0;
  while (!(await page.getByTestId("bisect-result").count())) {
    if (++rounds > 24) throw new Error("排查没有收敛");
    await page.getByTestId("bisect-round").waitFor();
    await page.getByTestId("bisect-launch").click();
    await page.getByTestId("bisect-exit").waitFor({ timeout: 30000 });
    // 管家根据退出方式预选答案（闪退 → 还出问题，正常退出 → 正常）
    const picked = await page.locator("[data-testid^=bisect-answer-]").filter({ hasText: "管家预选" }).count();
    if (picked !== 1) throw new Error("游戏退出后应预选一个答案");
    await page.getByTestId("bisect-confirm").click();
    // 进入下一轮后上一轮的退出判断会消失；出结果时换成结果页
    await page.waitForFunction(() => document.querySelector("[data-testid=bisect-result]") || !document.querySelector("[data-testid=bisect-exit]"));
  }
  const head = await page.getByTestId("bisect-result").locator("h2").first().innerText();
  if (!/找到了/.test(head)) throw new Error(`结果不对：${head}`);
  await page.getByTestId("bisect-suspect").waitFor();
  await page.getByTestId("bisect-finish-keep").click();
  await page.getByTestId("bisect-finished").getByText(/保持停用/).waitFor();
  await nav("后悔药");
  await page.getByText(/闪退排查结束：恢复/).first().waitFor();
});

await flow("开始游戏", async () => {
  await nav("首页");
  await page.getByTestId("home-play").click();
  await toast(/游戏启动中/);
  await page.getByText(/游戏已就绪|正在加载模组|正在启动游戏/).first().waitFor();
});

// ── 性能 ──
const perf = {};
await flow("性能：我的模组首屏 / 搜索延迟 / 滚动帧", async () => {
  await nav("首页");
  await page.waitForTimeout(300);
  perf.firstRenderMs = await page.evaluate(async () => {
    const t0 = performance.now();
    const btn = [...document.querySelectorAll('nav[aria-label="主导航"] button')].find((b) => b.textContent?.startsWith("我的模组"));
    btn.click();
    await new Promise((r) => {
      const check = () => (document.querySelectorAll('[data-testid=library] [data-row-index]').length > 5 ? r() : requestAnimationFrame(check));
      check();
    });
    return Math.round(performance.now() - t0);
  });
  perf.renderedRows = await page.locator("[data-testid=library] [data-row-index]").count();
  perf.totalRows = Number(await page.locator("[data-testid=library] [data-row-index]").first().getAttribute("aria-setsize"));
  const search = page.getByLabel(/搜索我的模组/);
  await search.fill("");
  const lat = [];
  for (const q of ["s", "sv", "sve", "c", "co", "con", "lc", "复古"]) {
    await search.fill("");
    await page.waitForTimeout(120);
    lat.push(
      await page.evaluate(async (q) => {
        const input = document.querySelector("[data-mod-search]");
        const list = document.querySelector("[data-testid=library] [role=list]");
        const before = list?.getAttribute("style");
        const t0 = performance.now();
        const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
        setter.call(input, q);
        input.dispatchEvent(new Event("input", { bubbles: true }));
        await new Promise((r) => {
          const check = () => (document.querySelector("[data-testid=library] [role=list]")?.getAttribute("style") !== before || performance.now() - t0 > 500 ? r() : requestAnimationFrame(check));
          check();
        });
        await new Promise((r) => requestAnimationFrame(() => r()));
        return performance.now() - t0;
      }, q),
    );
  }
  perf.searchLatencyMs = { avg: Math.round(lat.reduce((a, b) => a + b, 0) / lat.length), max: Math.round(Math.max(...lat)) };
  // 输入回显延迟：按键到输入框显示出新字符的那一帧（搜索结果用 useDeferredValue 在其后异步更新，不阻塞打字）
  const echo = [];
  await search.fill("");
  for (const ch of "stardew") {
    echo.push(
      await page.evaluate(async (ch) => {
        const input = document.querySelector("[data-mod-search]");
        const t0 = performance.now();
        const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
        setter.call(input, input.value + ch);
        input.dispatchEvent(new Event("input", { bubbles: true }));
        await new Promise((r) => requestAnimationFrame(() => r()));
        return performance.now() - t0;
      }, ch),
    );
  }
  perf.inputEchoMs = { avg: Math.round(echo.reduce((a, b) => a + b, 0) / echo.length), max: Math.round(Math.max(...echo)) };
  // 纯计算：在 454 个模组里做一次过滤（含拼音首字母）的耗时
  perf.filterComputeMs = await page.evaluate(async () => {
    const { matchSuite } = await import("/src/next/search.ts");
    const { mockInvoke } = await import("/src/lib/mock-backend.ts");
    const { items } = await mockInvoke("list_suites", { sort: "name" });
    for (const s of items) matchSuite(s, "warmup");
    const t0 = performance.now();
    for (let i = 0; i < 100; i++) for (const q of ["sve", "复古", "lc", "content"]) items.filter((s) => matchSuite(s, q));
    return +((performance.now() - t0) / 400).toFixed(2);
  });
  await search.fill("");
  await page.waitForTimeout(300);
  perf.scroll = await page.evaluate(async () => {
    const el = document.querySelector("[data-testid=library] [role=list]").parentElement;
    const gaps = [];
    let last = performance.now();
    const end = last + 2000;
    await new Promise((r) => {
      const tick = (t) => {
        gaps.push(t - last);
        last = t;
        el.scrollTop += 120;
        if (el.scrollTop + el.clientHeight >= el.scrollHeight - 2) el.scrollTop = 0;
        if (t < end) requestAnimationFrame(tick);
        else r();
      };
      requestAnimationFrame(tick);
    });
    gaps.shift();
    gaps.sort((a, b) => a - b);
    return { frames: gaps.length, avgFrameMs: +(gaps.reduce((a, b) => a + b, 0) / gaps.length).toFixed(1), p95FrameMs: +gaps[Math.floor(gaps.length * 0.95)].toFixed(1), maxFrameMs: +gaps.at(-1).toFixed(1) };
  });
});

await flow("角色图鉴：316 人压力数据下虚拟滚动 + 头像按可见区懒加载", async () => {
  const sctx = await browser.newContext({ viewport: { width: 1000, height: 720 }, deviceScaleFactor: 1.5, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
  await sctx.addInitScript(() => {
    localStorage.setItem("sdv.onboarded.v1", "x");
    localStorage.setItem("sdv.mock.npcStress", "1");
  });
  const p = await sctx.newPage();
  p.on("pageerror", (e) => errors.push(e.message));
  try {
    await p.goto(url, { timeout: FIRST_LOAD_MS });
    await p.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: /^角色图鉴/ }).first().click();
    const grid = p.getByTestId("npc-gallery");
    await grid.locator("[data-row-index]").first().waitFor();
    const total = Number(await grid.locator("[data-row-index]").first().getAttribute("aria-setsize"));
    if (total < 300) throw new Error(`压力数据只有 ${total} 人`);
    await p.waitForFunction(() => window.__npcImageStats?.images > 0);
    await p.waitForTimeout(600);
    const first = await p.evaluate(() => ({ ...window.__npcImageStats, rendered: document.querySelectorAll("[data-testid=npc-gallery] [data-row-index]").length }));
    if (first.rendered >= total / 3) throw new Error(`没有虚拟化：渲染了 ${first.rendered}/${total} 张卡片`);
    if (first.images > first.rendered) throw new Error(`首屏读了 ${first.images} 张图，比渲染的卡片（${first.rendered}）还多`);
    // 一路滚到底：滚动帧 + 最后一屏的头像也能出来
    const scroll = await p.evaluate(async () => {
      const el = document.querySelector("[data-testid=npc-gallery] [role=list]").closest("[style*=overflow]");
      const gaps = [];
      let last = performance.now();
      await new Promise((r) => {
        const tick = (t) => {
          gaps.push(t - last);
          last = t;
          el.scrollTop += 160;
          if (el.scrollTop + el.clientHeight >= el.scrollHeight - 2) r();
          else requestAnimationFrame(tick);
        };
        requestAnimationFrame(tick);
      });
      gaps.shift();
      gaps.sort((a, b) => a - b);
      return { frames: gaps.length, avgFrameMs: +(gaps.reduce((a, b) => a + b, 0) / gaps.length).toFixed(1), p95FrameMs: +gaps[Math.floor(gaps.length * 0.95)].toFixed(1) };
    });
    await p.waitForFunction(() => {
      const cells = [...document.querySelectorAll("[data-testid=npc-gallery] [data-row-index]")];
      const lastCell = cells.sort((a, b) => Number(b.dataset.rowIndex) - Number(a.dataset.rowIndex))[0];
      return lastCell && !lastCell.querySelector(".animate-pulse");
    });
    const end = await p.evaluate(() => ({ ...window.__npcImageStats }));
    perf.npcGallery = { total, firstScreen: first, afterScrollToEnd: end, scroll };
    if (end.images >= total) throw new Error(`滚到底读了 ${end.images} 张，懒加载没生效（总 ${total} 人）`);
    if (end.calls > Math.ceil(end.images / 2) + 20) throw new Error(`请求没有合并成批：${end.calls} 次请求读 ${end.images} 张`);
  } finally {
    await sctx.close();
  }
});

console.log("\n性能数据：", JSON.stringify(perf, null, 2));
if (errors.length) console.log("页面错误：", errors);
const failed = results.filter((r) => !r.ok);
console.log(`\n共 ${results.length} 个流程，通过 ${results.length - failed.length}，失败 ${failed.length}`);
fs.writeFileSync(path.join(root, "tests/e2e/last-run.json"), JSON.stringify({ at: new Date().toISOString(), results, perf, errors }, null, 2));
await browser.close();
await server.close();
process.exit(failed.length || errors.length ? 1 : 0);
