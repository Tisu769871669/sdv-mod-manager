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
  await so.getByTestId("npc-look-portraiture").getByText(/可以在下面选这个角色用哪套高清立绘，或者不用高清/).waitFor();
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

// ── V1.5：存档安全提醒 / 版本变化拦截 / 从存档启动 / 汉化总览 / 嵌套停用 ──
const FIELD_NAMES =
  /\b(save_content(_risks)?|adds_to_save|summary_zh|label_zh|reason_kind|via_suite_name|active_bound_save_\w+|parent_disabled(_warning)?|disabled_parent_name|version_change|acknowledge_version_change|backup_all_saves|unmet_(api|game)(_mods)?|compat_(problem_mods|broken|unofficial)|smapi_lagging_behind_game|advice_zh|launch_for_save|choose_profile|needs_\w+_confirm|launched_unbound|binding_state|candidate_profiles|save_profile_mismatch|rebind_to_played|played_profile_\w+|bound_profile_\w+|message_zh|builtin_i18n|native_cn|overlay_(paired|unpaired)|standalone_translation_mod|direct_content_cn|no_text|untranslated_with_text|has_i18n_default|note_zh|title_zh|description_zh|hint_zh|dry_run|detected_via|loaded_save_folders|null|undefined|NaN)\b/;
/** 界面上不能出现内部字段名（只检查这次新加的弹窗、提醒条和页面） */
async function noFieldNames(scope, where) {
  const text = await scope.innerText();
  const m = text.match(FIELD_NAMES);
  if (m) throw new Error(`${where} 出现了内部字段名「${m[0]}」`);
}
const v15Dialog = (id) => page.getByTestId(id);
const gameRunningNow = async () => (await mockCall("get_health")).game_running;
async function waitGameExit() {
  const t0 = Date.now();
  while (await gameRunningNow()) {
    if (Date.now() - t0 > 20000) throw new Error("游戏 20 秒内没有退出");
    await page.waitForTimeout(200);
  }
  await page.waitForTimeout(400);
}
/** F5-1：退出后首页卡片立即复位：没有「正在加载模组」，开始游戏按钮回来了 */
async function homeResetAfterExit() {
  await nav("首页");
  await page.getByTestId("home-play").waitFor({ timeout: 3000 });
  if (await page.getByTestId("home-launch-state").count()) throw new Error("游戏退出后首页仍显示加载卡片");
  if (/正在加载模组\s*\d+%|游戏加载中/.test(await page.locator("body").innerText())) throw new Error("游戏退出后仍残留「正在加载模组」或「游戏加载中」");
}
const refreshCore = async () => {
  await page.getByRole("button", { name: /检查更新/ }).first().click();
  await toast(/个模组有新版本|都是最新/);
};
const libSearch = async (q) => {
  await nav("我的模组");
  await page.getByLabel(/搜索我的模组/).fill(q);
  await page.locator("main [data-row-index]").first().waitFor();
};
await page.evaluate(() => localStorage.setItem("sdv.mock.quickExit", "1"));

await flow("V1.5 F1 停用会往存档里加东西的模组：确认框 → 先备份存档再停用 → 撤销", async () => {
  await libSearch("Sunberry Village");
  const sw = page.locator("main").getByRole("switch", { name: /^停用 Sunberry Village$/ });
  await sw.click();
  const impact = page.getByRole("dialog").filter({ hasText: /依赖/ });
  if (await impact.waitFor({ timeout: 1500 }).then(() => true, () => false)) await impact.getByRole("button", { name: "只停用这一个" }).click();
  const dlg = v15Dialog("save-risk-dialog");
  await dlg.waitFor();
  await dlg.getByText("Sunberry Village").first().waitFor();
  await dlg.getByText(/新增角色/).first().waitFor();
  await page.getByRole("dialog").last().getByText(/别读用到它们的存档，至少别存档/).waitFor();
  await page.getByRole("dialog").last().getByText(/向日葵农场/).waitFor();
  await noFieldNames(page.getByRole("dialog").last(), "存档风险确认框");
  const before = (await mockCall("list_save_backups", { save_folder: "Sunflower_352718935" })).length;
  await page.getByTestId("save-risk-backup").click();
  await toast(/已备份存档「向日葵农场」/);
  await toast(/已停用：Sunberry Village/);
  const after = await mockCall("list_save_backups", { save_folder: "Sunflower_352718935" });
  if (after.length !== before + 1 || after[0].label !== "停用模组前备份") throw new Error("应先给绑定的存档做一份「停用模组前备份」");
  await page.getByRole("status").filter({ hasText: "已停用：Sunberry Village" }).locator("[data-toast-action]").filter({ hasText: "撤销" }).first().click();
  await toast(/已撤销/);
  await page.waitForFunction(() => document.querySelector('main [role=switch][aria-label="停用 Sunberry Village"]')?.getAttribute("aria-checked") === "true");
});

await flow("V1.5 F1 确认框点「取消」不停用；没有风险时不多弹窗", async () => {
  await libSearch("Sunberry Village");
  await page.locator("main").getByRole("switch", { name: /^停用 Sunberry Village$/ }).click();
  const impact = page.getByRole("dialog").filter({ hasText: /依赖/ });
  if (await impact.waitFor({ timeout: 1500 }).then(() => true, () => false)) await impact.getByRole("button", { name: "只停用这一个" }).click();
  await v15Dialog("save-risk-dialog").waitFor();
  await page.getByRole("dialog").last().getByRole("button", { name: "取消" }).click();
  await v15Dialog("save-risk-dialog").waitFor({ state: "detached" });
  await page.waitForTimeout(300);
  if ((await page.locator("main").getByRole("switch", { name: /^停用 Sunberry Village$/ }).getAttribute("aria-checked")) !== "true") throw new Error("取消后不应停用");
  // 没有风险的模组：和以前一样直接停用，不弹任何确认框
  await libSearch("Lookup Anything");
  await page.locator("main").getByRole("switch", { name: /^停用 Lookup Anything$/ }).click();
  await toast(/已停用：Lookup Anything/);
  if (await page.getByRole("dialog").count()) throw new Error("没有存档风险时不应弹出任何确认框");
  await page.waitForFunction(() => {
    const x = document.querySelector('main [role=switch][aria-label$="Lookup Anything"]');
    return x && x.getAttribute("aria-checked") === "false" && !x.disabled;
  });
  await page.locator("main").getByRole("switch", { name: /Lookup Anything$/ }).click();
  await toast(/已启用：Lookup Anything/);
});

await flow("V1.5 F1 卸载前预览风险 → 仍然卸载 → 撤销", async () => {
  await libSearch("Lurking in the Dark");
  await page.locator("main").getByRole("button", { name: /^Lurking in the Dark，/ }).click();
  await page.getByRole("dialog").getByRole("button", { name: "卸载" }).click();
  await v15Dialog("save-risk-dialog").waitFor();
  await page.getByRole("dialog").last().getByText(/新增地点 3 处/).waitFor();
  if (!(await mockCall("list_suites", { search: "Lurking in the Dark" })).items.length) throw new Error("预览阶段不应真的卸载");
  await page.getByRole("dialog").last().getByRole("button", { name: "仍然卸载" }).click();
  await toast(/已卸载：Lurking in the Dark/);
  await page.getByRole("status").filter({ hasText: "已卸载：Lurking in the Dark" }).locator("[data-toast-action]").filter({ hasText: "撤销" }).first().click();
  await toast(/已撤销卸载/);
});

await flow("V1.5 F1 切换玩法方案：对话框提示 → 确认框 → 仍然切换；切回来没有多余弹窗", async () => {
  await nav("我的模组");
  await page.getByTitle("当前玩法方案：点击切换").click();
  await page.getByRole("menuitem", { name: /原版\+功能/ }).click();
  await page.getByTestId("switch-save-risk").waitFor();
  await page.getByRole("dialog").last().getByRole("button", { name: /应用切换/ }).click();
  await v15Dialog("save-risk-dialog").waitFor();
  await noFieldNames(page.getByRole("dialog").last(), "切换方案风险确认框");
  await page.getByRole("dialog").last().getByRole("button", { name: "仍然切换" }).click();
  await toast(/已切换到方案「原版\+功能/);
  await page.getByTitle("当前玩法方案：点击切换").click();
  await page.getByRole("menuitem", { name: /全量扩展/ }).click();
  await page.getByRole("dialog").last().getByText(/将启用/).waitFor();
  if (await page.getByTestId("switch-save-risk").count()) throw new Error("切回全量扩展不会停用模组，不应提示存档风险");
  await page.getByRole("dialog").last().getByRole("button", { name: /应用切换/ }).click();
  await toast(/已切换到方案「全量扩展/);
  if (await v15Dialog("save-risk-dialog").count()) throw new Error("没有风险时不应弹出存档风险确认框");
});

await flow("V1.5 F1 多选一换选：换下会往存档里加东西的农场地图前先提醒，取消则不变", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /多选一/ }).click();
  await page.locator("main").getByRole("radio", { name: /Immersive Farm 2/ }).first().click();
  await v15Dialog("save-risk-dialog").waitFor();
  await page.getByRole("dialog").last().getByText(/农场类型/).first().waitFor();
  await page.getByRole("dialog").last().getByRole("button", { name: "取消" }).click();
  await page.waitForTimeout(300);
  const g = (await mockCall("list_exclusive_groups")).find((x) => x.id === "farm_maps");
  if (g.conflict_suite_keys.length !== 2) throw new Error("取消后农场地图不应变化");
});

await flow("V1.5 F1 我的模组筛选「会往存档里加东西」+ 详情里写明加了什么", async () => {
  await nav("我的模组");
  await page.getByTestId("filter-adds-to-save").click();
  const n = Number((await page.locator("main").getByText(/清除筛选（\d+ 个结果）/).innerText()).match(/（(\d+)/)[1]);
  const want = (await mockCall("list_suites", { adds_to_save_only: true })).total;
  if (n !== want) throw new Error(`筛选结果 ${n} 个，应为 ${want} 个`);
  await page.getByLabel(/搜索我的模组/).fill("Ridgeside");
  await page.locator("main").getByRole("button", { name: /^Ridgeside Village，/ }).click();
  const d = page.getByTestId("drawer-save-content");
  await d.waitFor();
  if (!/会往存档里加东西：.*新增角色/.test(await d.innerText())) throw new Error("详情里应写明「会往存档里加东西：…」");
  await noFieldNames(d, "详情抽屉");
  await page.keyboard.press("Escape");
  await page.getByTestId("filter-adds-to-save").click();
});

await flow("V1.5 F2 版本变化：先备份全部存档再启动 → 退出后首页立即复位 → 同一变化只拦一次", async () => {
  await mockCall("mock_v15_scenario", { version_change: "game_only" });
  await nav("首页");
  await page.getByTestId("home-play").click();
  const dlg = v15Dialog("version-change-dialog");
  await dlg.waitFor();
  await dlg.getByText(/1\.6\.14/).first().waitFor();
  await dlg.getByText(/可能有问题的模组/).waitFor();
  await noFieldNames(page.getByRole("dialog").last(), "版本变化检查框");
  if (await gameRunningNow()) throw new Error("拦截时不应启动游戏");
  const saves = (await mockCall("list_saves")).length;
  await page.getByTestId("version-backup-launch").click();
  await toast(new RegExp(`已备份全部 ${saves} 个存档`));
  await toast(/游戏启动中/);
  await waitGameExit();
  await homeResetAfterExit();
  await page.getByTestId("home-play").click();
  await toast(/游戏启动中/);
  if (await v15Dialog("version-change-dialog").count()) throw new Error("同一次版本变化不应再拦第二次");
  await waitGameExit();
  await homeResetAfterExit();
});

await flow("V1.5 F2 版本变化：「去检查更新」跳到更新页，「仍然启动」直接启动", async () => {
  await mockCall("mock_v15_scenario", { version_change: "both" });
  await nav("首页");
  await page.getByTestId("home-play").click();
  await v15Dialog("version-change-dialog").waitFor();
  await page.getByRole("dialog").last().getByRole("button", { name: "去检查更新" }).click();
  await page.locator("main").getByRole("heading", { level: 1, name: /更新与安装/ }).waitFor();
  if (await gameRunningNow()) throw new Error("去检查更新时不应启动游戏");
  await page.getByTitle(/^开始游戏/).click();
  await v15Dialog("version-change-dialog").waitFor();
  await page.getByTestId("version-launch").click();
  await toast(/游戏启动中/);
  await waitGameExit();
});

await flow("V1.5 F3 从存档启动：绑定了多个方案 → 选一个 → 备份这个存档并启动", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /存档与备份/ }).click();
  await page.locator("main article").filter({ hasText: "向日葵农场" }).getByTestId("save-play").click();
  const dlg = v15Dialog("choose-profile-dialog");
  await dlg.waitFor();
  if ((await dlg.getByRole("radio").count()) !== 2) throw new Error("向日葵农场绑定了两套方案，应列出 2 个候选");
  await noFieldNames(page.getByRole("dialog").last(), "选择方案弹窗");
  await dlg.getByRole("radio", { name: /全量扩展/ }).click();
  await page.getByTestId("choose-profile-go").click();
  await toast(/已自动备份存档/);
  await toast(/游戏启动中/);
  await waitGameExit();
});

await flow("V1.5 F3 从存档启动：要换方案且会停用存档相关模组 → F1 确认框 → 切换并启动", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /存档与备份/ }).click();
  await page.locator("main article").filter({ hasText: "溪谷农场" }).getByTestId("save-play").click();
  await v15Dialog("save-risk-dialog").waitFor();
  await page.getByRole("dialog").last().getByText(/要先换成方案「原版\+功能/).waitFor();
  await page.getByTestId("save-risk-backup").click();
  await toast(/已先备份存档/);
  await toast(/已换成方案「原版\+功能/);
  await toast(/游戏启动中/);
  await waitGameExit();
  const o = await mockCall("get_overview");
  if (o.active_profile_id !== "profile_vanilla") throw new Error("应已切到存档绑定的方案");
  // 切回主方案（不停用任何模组，没有存档风险）
  await page.getByTitle("当前玩法方案：点击切换").click();
  await page.getByRole("menuitem", { name: /全量扩展/ }).click();
  await page.getByRole("dialog").last().getByRole("button", { name: /应用切换/ }).click();
  await toast(/已切换到方案「全量扩展/);
});

await flow("V1.5 F3 从存档启动：没绑定方案 → 照常启动并提示可以绑定", async () => {
  await nav("玩法方案");
  await page.locator("main").getByRole("tab", { name: /存档与备份/ }).click();
  await page.locator("main article").filter({ hasText: "月光农场" }).getByTestId("save-play").click();
  await toast(/「月光农场」还没绑定玩法方案/);
  await page.getByRole("status").filter({ hasText: "还没绑定玩法方案" }).getByText(/要把当前方案「全量扩展/).waitFor();
  await waitGameExit();
});

await flow("V1.5 F3 首页开始游戏旁的下拉：列出最近的存档", async () => {
  await nav("首页");
  await page.getByTestId("home-play-saves").click();
  const menu = page.getByRole("menu", { name: "最近的存档" });
  await menu.waitFor();
  await menu.getByRole("menuitem", { name: /溪谷农场/ }).waitFor();
  if ((await menu.getByRole("menuitem").count()) < 3) throw new Error("下拉应列出最近的存档");
  await page.keyboard.press("Escape");
});

await flow("V1.5 F3 玩了绑定别的方案的存档 → 首页提醒 → 改成绑定方案 A / 不再提醒 / 切到方案 B", async () => {
  // 用当前方案（全量扩展）玩了绑定「原版+功能」的溪谷农场
  await mockCall("mock_v15_scenario", { loaded_save: "Riverside_418820771" });
  await nav("首页");
  await page.getByTestId("home-play").click();
  await toast(/游戏启动中/);
  await waitGameExit();
  await homeResetAfterExit();
  const banner = page.getByTestId("mismatch-banner");
  await banner.waitFor();
  await banner.getByText(/上次你用「全量扩展 · 主存档」玩了绑定「原版\+功能 · 纯净档」的存档「溪谷农场」/).waitFor();
  await noFieldNames(banner, "不一致提醒条");
  await banner.getByRole("button", { name: /改成绑定方案「全量扩展/ }).click();
  await toast(/改成绑定方案「全量扩展/);
  await banner.waitFor({ state: "detached" });
  const rv = (await mockCall("list_saves")).find((x) => x.folder_name === "Riverside_418820771");
  if (!rv.bound_profile_ids.includes("profile_full") || rv.bound_profile_ids.includes("profile_vanilla")) throw new Error("溪谷农场应改成只绑定「全量扩展」");
  // 还原绑定，再试「不再提醒」和「切到方案 B」
  await mockCall("update_profile", { profile_id: "profile_full", bound_save_folder: "Sunflower_352718935" });
  await mockCall("update_profile", { profile_id: "profile_vanilla", bound_save_folder: "Riverside_418820771" });
  await mockCall("mock_v15_scenario", { mismatch: true });
  await refreshCore();
  await banner.waitFor();
  await banner.getByRole("button", { name: "不再提醒" }).click();
  await banner.waitFor({ state: "detached" });
  await mockCall("mock_v15_scenario", { mismatch: true });
  await refreshCore();
  await banner.getByRole("button", { name: /切到方案「原版\+功能/ }).click();
  await page.getByRole("dialog").last().getByRole("button", { name: /应用切换/ }).click();
  await v15Dialog("save-risk-dialog").waitFor();
  await page.getByRole("dialog").last().getByRole("button", { name: "仍然切换" }).click();
  await toast(/已切换到方案「原版\+功能/);
  await banner.waitFor({ state: "detached" });
  await page.getByTitle("当前玩法方案：点击切换").click();
  await page.getByRole("menuitem", { name: /全量扩展/ }).click();
  await page.getByRole("dialog").last().getByRole("button", { name: /应用切换/ }).click();
  await toast(/已切换到方案「全量扩展/);
});

await flow("V1.5 F4 汉化总览：8 类计数可展开 → 第 8 类「去补翻」带上这个模组 → 第 4 类自动识别", async () => {
  await nav("汉化中心");
  const ov = page.getByTestId("l10n-overview");
  await ov.waitFor();
  const want = await mockCall("get_localization_overview");
  const groups = page.locator("[data-l10n-group]");
  if ((await groups.count()) !== 8) throw new Error("应显示 8 类");
  const sum = want.groups.reduce((n, g) => n + g.count, 0);
  if (sum !== want.total_suites) throw new Error(`8 类加起来 ${sum}，总数 ${want.total_suites}`);
  await page.getByTestId("l10n-hint").getByText("只有装了外部汉化的模组需要登记汉化来源").waitFor();
  const g8 = page.locator("[data-l10n-group=untranslated_with_text]");
  await g8.locator("button[aria-expanded]").click();
  const firstI18n = want.groups.find((g) => g.kind === "untranslated_with_text").items.find((x) => x.has_i18n_default);
  if (want.groups.find((g) => g.kind === "untranslated_with_text").items.some((x) => !x.has_i18n_default)) await page.getByTestId("l10n-no-i18n-note").waitFor();
  await noFieldNames(ov, "汉化总览");
  await g8.locator("li").filter({ hasText: firstI18n.display_name }).getByTestId("l10n-translate").click();
  await page.locator("main").getByRole("tab", { name: /补翻缺的中文/, selected: true }).waitFor();
  await page.locator("main section").getByRole("button", { name: firstI18n.display_name }).first().waitFor();
  await page.locator("main").getByRole("tab", { name: /^总览/ }).click();
  await page.getByTestId("l10n-discover").click();
  await page.getByRole("dialog").last().getByText(/批量发现结果/).waitFor();
  await page.keyboard.press("Escape");
});

await flow("V1.5 F5 随父模组停用：显示并计入停用数；单独启用时提醒", async () => {
  await libSearch("AHM Extra Treats");
  const row = page.locator("main [data-row-index]").first();
  await row.getByText("随父模组停用").waitFor();
  const tip = await row.locator("[title]", { hasText: "随父模组停用" }).first().getAttribute("title");
  if (!/Animal Husbandry Mod/.test(tip ?? "")) throw new Error("悬停说明里应写明是哪个父模组");
  await page.locator("main").getByRole("tab", { name: /已停用/ }).click();
  await row.getByText("AHM Extra Treats").waitFor();
  const o = await mockCall("get_overview");
  const ahm = (await mockCall("list_suites", { search: "AHM Extra Treats" })).items[0];
  if (!ahm.parent_disabled) throw new Error("mock 应把它标为随父模组停用");
  const disabledInList = Number((await page.locator("main").getByRole("tab", { name: /已停用/ }).innerText()).match(/\d+/)[0]);
  if (disabledInList !== o.counts.disabled_suites) throw new Error(`「已停用」${disabledInList} 个，首页口径 ${o.counts.disabled_suites} 个`);
  await page.locator("main").getByRole("tab", { name: /^全部/ }).click();
  const sw = () => page.locator("main").getByRole("switch", { name: /AHM Extra Treats/ });
  await sw().click();
  await toast(/已停用：AHM Extra Treats/);
  await page.waitForFunction(() => {
    const x = [...document.querySelectorAll("main [role=switch]")].find((el) => /AHM Extra Treats/.test(el.getAttribute("aria-label") ?? ""));
    return x && x.getAttribute("aria-checked") === "false" && !x.disabled;
  });
  await sw().click();
  await toast(/父模组「Animal Husbandry Mod」停用中，单独启用它也不会被游戏加载/);
});

await page.evaluate(() => localStorage.removeItem("sdv.mock.quickExit"));

// ── V1.5 P 节：Portraiture 高清立绘 ──
const HD_FIELDS = /\b(portraiture_pack|source_kind|direct_folder|content_pack|hdp_aggregate|hdp_sideload|tile_size|requires_portraiture_plus|selected_hd_id|hd_occluding_portrait|hd_auto_disabled|previous_hd_id|hd_auto_disabled_count|confidence_score|planned_renames|sub_id|target_folder|vanilla|null|undefined|NaN)\b/;
async function noHdFields(scope, where) {
  const m = (await scope.innerText()).match(HD_FIELDS);
  if (m) throw new Error(`${where} 出现了内部字段名「${m[0]}」`);
}
const hdOf = async (id) => (await lookSummary()).items.find((x) => x.npc_id === id)?.selected_hd_id ?? null;

await flow("V1.5 高清立绘：详情里「不用高清 / 某一套 / 跟随 Portraiture」三种状态 + 读不了的文件提示", async () => {
  await openGallery();
  const d = await openNpc("Sophia");
  const sec = d.getByTestId("npc-look-section");
  await sec.getByTestId("npc-look-portraiture").getByText(/可以在下面选这个角色用哪套高清立绘，或者不用高清/).waitFor();
  const row = sec.getByTestId("npc-look-row-hd");
  await row.waitFor();
  const cards = row.getByTestId("npc-look-option");
  const want = (await mockCall("get_npc_look_candidates", { npc_id: "Sophia" })).hd.options.length + 1;
  if ((await cards.count()) !== want) throw new Error(`高清立绘一行应有 ${want} 张卡（不用高清 + 各文件夹 + 跟随 Portraiture）`);
  if (!/不用高清/.test(await cards.first().innerText())) throw new Error("第一张卡应是「不用高清（显示普通立绘）」");
  await row.getByText(/「不用高清」= 对话里显示上面选的普通立绘/).waitFor();
  // 缩略图按单格裁左上角
  const bg = await optionCard(row, "Sophia").locator("[role=img]").first().evaluate((el) => getComputedStyle(el).backgroundSize);
  if (!bg.startsWith("200%")) throw new Error(`高清缩略图应按单格裁第一格，实际 background-size：${bg}`);
  await optionCard(row, "Sophia").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「Sophia」").waitFor();
  if ((await hdOf("Sophia")) !== "Sophia") throw new Error("没选上高清文件夹");
  await optionCard(row, "不用高清（显示普通立绘）").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「不用高清」").waitFor();
  if ((await hdOf("Sophia")) !== "vanilla") throw new Error("没改成不用高清");
  await optionCard(row, "跟随 Portraiture").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「跟随 Portraiture」").waitFor();
  if ((await hdOf("Sophia")) !== null) throw new Error("没改回跟随 Portraiture");
  const warn = sec.getByTestId("npc-look-hd-warnings");
  await warn.locator("summary").click();
  await warn.getByText(/Sophia_Summer\.PNG/).waitFor();
  await noHdFields(sec, "外观一节");
  await closeNpc();
});

await flow("V1.6 高清立绘联动统一：PortraiturePlus 提醒；整套换对齐 F6（同套高清联动 / 无高清普通套自动改不用高清并可改回 / 仅行走图与默认回归跟随）；分开选照旧追问；全员换成同步联动", async () => {
  await openGallery();
  const h = await openNpc("Haley");
  await h.getByTestId("npc-look-row-hd").getByTestId("npc-look-partial").getByText(/PortraiturePlus/).waitFor();
  await closeNpc();
  const d = await openNpc("Abigail");
  const sec = d.getByTestId("npc-look-section");
  await sec.getByRole("tab", { name: "整套换" }).click();
  await sec.getByTestId("npc-look-row-hd").getByText(/整套换会和游戏内 F6 一样联动高清/).waitFor();
  // 1. 整套换到同套件唯一高清：一起换上高清
  await optionCard(sec.getByTestId("npc-look-sets"), "OhoDavi 二次元立绘").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「OhoDavi 二次元立绘」").waitFor();
  if ((await hdOf("Abigail")) !== "OhoDavi.PortraitureHD") throw new Error("同一模组只带一套高清时，整套换应把高清一起换过去");
  // 2. 当前是某套高清 → 整套换到无对应高清的普通立绘：自动改成不用高清，弹提示可一键「改回高清」还原为 OhoDavi.PortraitureHD
  await optionCard(sec.getByTestId("npc-look-sets"), "Manch's Fisharia 二次元立绘（XNB）").click();
  await toast(/高清已改成不用高清/);
  if ((await hdOf("Abigail")) !== "vanilla") throw new Error("整套换到无对应高清的普通立绘时，应自动把高清改成不用高清");
  await page.getByRole("status").filter({ hasText: "高清已改成不用高清" }).last().locator("[data-toast-action]").click();
  await toast(/已改回高清立绘/);
  if ((await hdOf("Abigail")) !== "OhoDavi.PortraitureHD") throw new Error("点「改回高清」应精准还原为切换前的高清套");
  // 3. 整套换到「仅行走图」套：立绘与高清均回归跟随 Portraiture（null）
  await optionCard(sec.getByTestId("npc-look-sets"), "Peach yogurt 行走图美化").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「Peach yogurt 行走图美化」").waitFor();
  if ((await hdOf("Abigail")) !== null) throw new Error("整套换到仅行走图套时，高清应回到跟随 Portraiture");
  // 4. 当前跟随 Portraiture（null）→ 整套换到无对应高清的普通立绘：自动改成不用高清，点「改回高清」还原为跟随 Portraiture
  await optionCard(sec.getByTestId("npc-look-sets"), "Manch's Fisharia 二次元立绘（XNB）").click();
  await toast(/高清已改成不用高清/);
  if ((await hdOf("Abigail")) !== "vanilla") throw new Error("跟随 Portraiture 时整套换普通立绘也应自动改成不用高清");
  await page.getByRole("status").filter({ hasText: "高清已改成不用高清" }).last().locator("[data-toast-action]").click();
  await toast(/已改回跟随 Portraiture/);
  if ((await hdOf("Abigail")) !== null) throw new Error("点「改回高清」应精准还原为跟随 Portraiture");
  // 5. 分开选模式不受影响：单换普通立绘不改高清，仍顺手问要不要改成不用高清
  await sec.getByRole("tab", { name: "分开选" }).click();
  await optionCard(sec.getByTestId("npc-look-row-portrait"), "OhoDavi 二次元立绘").click();
  await toast(/对话里还是会显示高清立绘/);
  if ((await hdOf("Abigail")) !== null) throw new Error("分开选模式换普通立绘不应自动改高清");
  await page.getByRole("status").filter({ hasText: "对话里还是会显示高清立绘" }).last().locator("[data-toast-action]").click();
  await toast(/已改成不用高清/);
  if ((await hdOf("Abigail")) !== "vanilla") throw new Error("分开选模式点「改成不用高清」后应为不用高清");
  // 6. 整套换回「默认」：高清同步回到跟随 Portraiture
  await sec.getByRole("tab", { name: "整套换" }).click();
  await optionCard(sec.getByTestId("npc-look-sets"), "默认").click();
  await sec.getByTestId("npc-look-saved").getByText("已换成「默认」").waitFor();
  if ((await hdOf("Abigail")) !== null) throw new Error("整套换回「默认」后高清应回到跟随 Portraiture");
  await closeNpc();
  // 7. 全员换成普通立绘套（kind = both）：自动联动把有高清选项的覆盖角色改成不用高清，并展示联动说明
  await page.getByTestId("npc-look-bulk").click();
  await page.getByTestId("npc-look-bulk-list").getByRole("menuitem").filter({ hasText: "Manch's Fisharia 二次元立绘（XNB）" }).click();
  const bulkDlg = page.getByTestId("npc-look-bulk-dialog");
  await bulkDlg.getByTestId("npc-look-bulk-hd-linked").getByText(/和游戏内 F6 一致/).waitFor();
  await page.getByTestId("npc-look-bulk-confirm").click();
  await toast(/高清立绘已自动改成不用高清/);
  if ((await hdOf("Abigail")) !== "vanilla" || (await hdOf("Haley")) !== "vanilla") {
    throw new Error("全员整套换成无对应高清的普通立绘套时，Abigail 与 Haley 的高清应自动改成不用高清");
  }
  await mockCall("reset_npc_look_choices", { kind: "all" });
});

await flow("V1.5 高清立绘：全员不用高清 / 全员换成某套高清（确认框写明人数）", async () => {
  await openGallery();
  const sum = await lookSummary();
  await page.getByTestId("npc-look-bulk").click();
  await page.getByTestId("npc-look-bulk-hd").filter({ hasText: "不用高清" }).click();
  const dlg = page.getByTestId("npc-look-bulk-hd-dialog");
  await dlg.getByText(new RegExp(`有高清立绘可选的 ${sum.hd_switchable_count} 位角色`)).waitFor();
  await noHdFields(page.getByRole("dialog").last(), "全员高清确认框");
  await page.getByTestId("npc-look-bulk-hd-confirm").click();
  await toast(new RegExp(`已把 ${sum.hd_switchable_count} 位角色改成不用高清`));
  const after = await lookSummary();
  for (const it of after.items) if (it.hd_option_count > 0 && it.selected_hd_id !== "vanilla") throw new Error(`${it.npc_id} 没改成不用高清`);
  const folder = sum.hd_folders.find((f) => f.npc_count >= 2) ?? sum.hd_folders[0];
  await page.getByTestId("npc-look-bulk").click();
  await page.getByTestId("npc-look-bulk-hd").filter({ hasText: folder.name }).click();
  await page.getByTestId("npc-look-bulk-hd-confirm").click();
  await toast(new RegExp(`已把 ${folder.npc_count} 位角色的高清立绘换成「`));
  // 全部恢复默认：高清回到跟随 Portraiture
  await page.getByTestId("npc-look-reset-all").click();
  await page.getByRole("dialog", { name: "全部恢复默认？" }).getByText(/高清立绘回到「跟随 Portraiture」/).waitFor();
  await page.getByRole("dialog", { name: "全部恢复默认？" }).getByRole("button", { name: "全部恢复默认" }).click();
  await toast(/恢复默认/);
  if ((await lookSummary()).items.some((x) => x.selected_hd_id !== null)) throw new Error("全部恢复默认后高清应回到跟随 Portraiture");
});

await flow("V1.5 高清立绘：所在模组被停用 → 失效提示写「高清立绘」；状态条 1.0.0 → 1.1.0 说明新版支持高清", async () => {
  await openGallery();
  await mockCall("set_npc_look_choice", { npc_id: "Sophia", kind: "hd", option_id: "LemurKat.SophiaHD" });
  const key = (await mockCall("list_suites", { search: "10612" })).items.find((x) => x.nexus_mod_id === "10612").suite_key;
  await mockCall("toggle_mods", { target_type: "suite", targets: [key], enable: false, dry_run: false, cascade_dependents: false });
  const note = page.getByTestId("npc-look-cleaned");
  await note.getByText(/高清立绘/).first().waitFor();
  if ((await hdOf("Sophia")) !== null) throw new Error("失效后应回到跟随 Portraiture");
  await mockCall("toggle_mods", { target_type: "suite", targets: [key], enable: true, dry_run: false, cascade_dependents: false });
  await note.getByRole("button", { name: "知道了" }).click();
  await mockCall("mock_npc_look_state", { state: "update" });
  await nav("首页");
  await openGallery();
  await page.getByTestId("npc-look-status").getByText(/v1\.0\.0 → v1\.2\.1。新版支持按角色选高清立绘/).waitFor();
  await page.getByTestId("npc-look-mod-action").filter({ hasText: "更新" }).click();
  await toast(/换装模组更新好了/);
});

await flow("V1.5 暂存区 Portraiture 立绘包：写清装到哪 / 认出哪些角色 / 判断依据 → 当普通模组处理可改回 → 确认后装上并出现在高清立绘里", async () => {
  await nav("更新与安装");
  const card = page.getByTestId("portraiture-pack-card");
  await card.waitFor();
  await card.getByText("Portraiture 立绘包").first().waitFor();
  await card.getByText(/Mods\/.*Portraiture\/Portraits\//).first().waitFor();
  await card.getByText(/认出 4 位角色：阿比盖尔、海莉/).waitFor();
  await card.getByTestId("portraiture-pack-reasons").locator("summary").click();
  await card.getByText(/文件名是角色名/).waitFor();
  await noHdFields(card, "立绘包卡片");
  const stage = (await mockCall("list_staging")).items.find((x) => x.role === "portraiture_pack");
  if (stage.status !== "needs_review") throw new Error("没确认前必须是「需要确认」");
  // 当普通模组处理 → 变成新模组卡片；再改回立绘包
  await card.getByTestId("portraiture-pack-as-mod").click();
  await card.waitFor({ state: "detached" });
  await mockCall("update_staging_item", { stage_id: stage.stage_id, role: "portraiture_pack" });
  await nav("首页");
  await nav("更新与安装");
  await page.getByTestId("portraiture-pack-card").getByLabel("立绘文件夹名").fill("Seasonal HD");
  await page.getByTestId("portraiture-pack-confirm").click();
  await page.getByTestId("result-bar").waitFor({ timeout: 20000 });
  await page.getByTestId("portraiture-pack-card").waitFor({ state: "detached" });
  const after = (await mockCall("list_staging")).items.find((x) => x.stage_id === stage.stage_id);
  if (after.status !== "installed" || !after.portraiture_pack.confirmed || after.portraiture_pack.folders[0].target_folder !== "Seasonal HD") throw new Error("应先确认（带上改过的文件夹名）再装");
  const ab = await mockCall("get_npc_look_candidates", { npc_id: "Abigail" });
  if (!ab.hd.options.some((o) => o.id === "Seasonal HD")) throw new Error("装好后阿比盖尔的高清立绘里应出现这套");
});


// ── V1.6 S 节：管家自更新（独立页面，从全新 mock 状态开始） ──
{
  // 版本号都从 package.json 推出来：mock 的「当前版本」就是工程版本，演示远端版本是下一个小版本
  const V0 = JSON.parse(fs.readFileSync(path.join(root, "package.json"), "utf8")).version;
  const bumpMinor = (v, n) => {
    const [a, b] = v.split(".");
    return `${a}.${Number(b) + n}.0`;
  };
  const [V1, V2, V3] = [1, 2, 3].map((n) => bumpMinor(V0, n));
  const esc = (v) => v.replace(/\./g, "\\.");
  const uctx = await browser.newContext({ viewport: { width: 1000, height: 720 }, deviceScaleFactor: 1.25, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
  await uctx.addInitScript(() => localStorage.setItem("sdv.onboarded.v1", "x"));
  const up = await uctx.newPage();
  up.setDefaultTimeout(12000);
  up.on("pageerror", (e) => errors.push(e.message));
  const uCall = (cmd, payload) =>
    up.evaluate(
      async ([c, p]) => {
        const { mockInvoke } = await import("/src/lib/mock-backend.ts");
        return mockInvoke(c, p);
      },
      [cmd, payload ?? {}],
    );
  const UPD_FIELDS =
    /\b(should_prompt|has_update|is_skipped|skipped_version|auto_check_app_update|pending_restart\w*|restart_reason|exe_dir_writable|exe_path|downloaded_\w+|downloading|can_rollback|rollback_\w+|releases_page_url|current_version|last_checked_at|asset_\w+|published_at|from_cache|html_url|tag_name|force|APP_UPDATE_\w+|GAME_RUNNING|NETWORK_ERROR|JOB_RUNNING|null|undefined|NaN)\b/;
  const noUpdFields = async (scope, where) => {
    const text = await scope.innerText();
    const m = text.match(UPD_FIELDS);
    if (m) throw new Error(`${where} 出现了内部字段名「${m[0]}」`);
  };
  const uToast = (re) => up.getByRole("status").filter({ hasText: re }).first().waitFor({ timeout: 10000 });
  const uNav = async (label) => {
    await up.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
    await up.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
  };
  const card = up.getByTestId("app-update-card");
  const toCard = async () => {
    await uNav("设置");
    await card.waitFor();
    await card.scrollIntoViewIfNeeded();
  };
  const pill = up.getByTestId("app-update-pill");
  const dlg = up.getByTestId("app-update-dialog");
  const openDlg = async () => {
    await pill.click();
    await dlg.waitFor();
  };
  const closeDlg = async () => {
    if (await up.getByRole("dialog").count()) {
      await up.keyboard.press("Escape");
      await up.getByRole("dialog").waitFor({ state: "detached" });
    }
  };
  const version = async () => (await card.locator("p").first().innerText()).match(/v([\d.]+)/)?.[1];
  await up.goto(url, { timeout: FIRST_LOAD_MS });
  await up.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: FIRST_LOAD_MS });

  await flow("S 自更新：有新版只在底部状态条出胶囊，不弹窗；前端不自己发自动检查", async () => {
    await pill.waitFor();
    const t = await pill.innerText();
    if (!new RegExp(`有新版本 v${esc(V1)}`).test(t)) throw new Error(`胶囊文字不对：${t}`);
    await up.waitForTimeout(600);
    if (await up.getByRole("dialog").count()) throw new Error("有新版时不应主动弹窗");
    const { checks } = await uCall("mock_v16_app_update_calls");
    if (checks.length) throw new Error(`启动时前端不应调 check_app_update，实际调了 ${JSON.stringify(checks)}`);
    // 跳过后的版本不出胶囊（should_prompt=false）
    await uCall("skip_app_update_version", { version: V1 });
    await toCard();
    await card.getByText("你之前跳过了提醒").waitFor();
    if (await pill.count()) throw new Error("跳过的版本不应在状态条出胶囊");
    await uCall("skip_app_update_version", { version: null });
  });

  await flow("S 自更新：已是最新", async () => {
    await uCall("mock_v16_app_update", { remote_version: V0 });
    await toCard();
    await card.getByTestId("app-update-check").click();
    await uToast(new RegExp(`当前已是最新版本（v${esc(V0)}）`));
    await card.getByTestId("app-update-latest").waitFor();
    const last = await card.getByTestId("app-update-last-checked").innerText();
    if (!/上次检查：\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}（北京时间）/.test(last)) throw new Error(`上次检查时间不对：${last}`);
    if (await pill.count()) throw new Error("已是最新时状态条不应有胶囊");
    await noUpdFields(card, "设置页卡片（已是最新）");
    await uCall("mock_v16_app_update", { remote_version: V1 });
  });

  await flow("S 自更新：有新版 → 更新说明 → 下载（可取消）→ 替换并重启", async () => {
    await uCall("mock_v16_app_update", { download_step_ms: 700 });
    await card.getByTestId("app-update-check").click();
    await uToast(new RegExp(`发现新版本 v${esc(V1)}`));
    await card.getByTestId("app-update-found").waitFor();
    await openDlg();
    const head = await dlg.getByTestId("app-update-versions").innerText();
    if (!new RegExp(`v${esc(V0)}\\s*\\S?\\s*v${esc(V1)}`).test(head.replace(/\n/g, " "))) throw new Error(`版本箭头不对：${head}`);
    await dlg.getByText(/发布于 \d{4}-\d{2}-\d{2}/).waitFor();
    await dlg.getByText(/安装包约 3\d\.\d MB/).waitFor();
    const notes = await dlg.getByTestId("app-update-notes").innerText();
    if (/\*\*|###/.test(notes)) throw new Error("更新说明里不应露出 Markdown 标记");
    if (!/新增/.test(notes) || !/管家自更新/.test(notes)) throw new Error(`更新说明没显示出来：${notes.slice(0, 80)}`);
    for (const b of ["立即更新", "跳过这个版本", "以后再说"]) await up.getByRole("dialog").getByRole("button", { name: b }).waitFor();
    await noUpdFields(up.getByRole("dialog"), "更新说明弹窗");
    // 下载中可以取消：取消后回到「立即更新」，不报错
    await dlg.page().getByTestId("app-update-download").click();
    await dlg.getByTestId("app-update-progress").getByText(/正在下载新版 \d+%/).waitFor();
    if (!/正在下载新版/.test(await pill.innerText())) throw new Error("下载时状态条胶囊应显示进度");
    await dlg.getByTestId("app-update-cancel").click();
    await up.getByTestId("app-update-download").waitFor({ timeout: 10000 });
    if (await dlg.getByTestId("app-update-error").count()) throw new Error("取消下载不应显示红字错误");
    // 再下一次：完成后显示「替换并重启」
    await uCall("mock_v16_app_update", { download_step_ms: 60 });
    await up.getByTestId("app-update-download").click();
    await dlg.getByTestId("app-update-ready").waitFor();
    const apply = up.getByTestId("app-update-apply");
    if (!(await apply.isEnabled())) throw new Error("游戏没开时「替换并重启」应可点");
    await noUpdFields(up.getByRole("dialog"), "下载完成的弹窗");
    await apply.click();
    await uToast(/管家已重启/);
    await up.getByRole("dialog").waitFor({ state: "detached" });
    if ((await version()) !== V1) throw new Error(`重启后版本应是 ${V1}，实际 ${await version()}`);
    if (await pill.count()) throw new Error("更新完后状态条不应再有胶囊");
  });

  await flow("S 自更新：校验失败 → 大白话 + 重新下载 / 打开下载页", async () => {
    await uCall("mock_v16_app_update", { remote_version: V2, error_mode: "checksum_mismatch" });
    await card.getByTestId("app-update-check").click();
    await pill.waitFor();
    await openDlg();
    await up.getByTestId("app-update-download").click();
    const err = dlg.getByTestId("app-update-error");
    await err.waitFor();
    if ((await err.getAttribute("data-code")) !== "APP_UPDATE_CHECKSUM_MISMATCH") throw new Error("应是校验失败");
    await err.getByText("下载的安装包不完整或已损坏").waitFor();
    await err.getByText(/坏文件已经自动删掉了/).waitFor();
    await err.getByRole("button", { name: "打开下载页手动下载" }).waitFor();
    await noUpdFields(up.getByRole("dialog"), "校验失败提示");
    await uCall("mock_v16_app_update", { error_mode: "none" });
    await err.getByRole("button", { name: "重新下载" }).click();
    await dlg.getByTestId("app-update-ready").waitFor();
    if (await dlg.getByTestId("app-update-error").count()) throw new Error("重新下载成功后错误提示应消失");
  });

  await flow("S 自更新：游戏运行时替换和回退按钮禁用并说明原因", async () => {
    await uCall("mock_v16_app_update", { game_running: true });
    const apply = up.getByTestId("app-update-apply");
    await dlg.getByTestId("app-update-game-running").getByText(/先退出游戏再替换/).waitFor();
    await up.waitForFunction(() => document.querySelector("[data-testid=app-update-apply]")?.disabled === true);
    await closeDlg();
    const rb = card.getByTestId("app-rollback-btn");
    await card.getByTestId("app-rollback").getByText("请先退出星露谷再回退管家版本").waitFor();
    if (await rb.isEnabled()) throw new Error("游戏运行时「回到上一版」应禁用");
    await uCall("mock_v16_app_update", { game_running: false });
    await up.waitForFunction(() => document.querySelector("[data-testid=app-rollback-btn]")?.disabled === false);
    await openDlg();
    await up.waitForFunction(() => document.querySelector("[data-testid=app-update-apply]")?.disabled === false);
    if (!(await apply.isEnabled())) throw new Error("退出游戏后「替换并重启」应自动亮起");
    await closeDlg();
  });

  await flow("S 自更新：回到上一版确认框（大白话说明）→ 重启后生效", async () => {
    const rb = card.getByTestId("app-rollback-btn");
    if (!(await rb.innerText()).includes(`回到上一版（v${V0}）`)) throw new Error(`回退按钮应带上一版版本号：${await rb.innerText()}`);
    await rb.click();
    const box = up.getByTestId("app-rollback-confirm");
    await box.getByText("管家的整个数据库和设置都会回到升级前那一刻，Mods 文件夹和存档本身不受影响。").waitFor();
    await noUpdFields(up.getByRole("dialog"), "回到上一版确认框");
    await up.getByRole("dialog").getByRole("button", { name: "取消" }).click();
    await up.getByRole("dialog").waitFor({ state: "detached" });
    if ((await version()) !== V1) throw new Error("取消后不应回退");
    await rb.click();
    await up.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
    const pending = card.getByTestId("app-update-pending");
    await pending.getByText(`已换回上一版（v${V0}），重启管家后生效`).waitFor();
    if (!/重启管家后生效/.test(await pill.innerText())) throw new Error("待重启时状态条应提醒重启");
    await noUpdFields(card, "设置页卡片（待重启）");
    // 回退后只能立即重启：弹窗关不掉，按钮在弹窗里
    const must = up.getByRole("dialog", { name: "需要立即重启管家" });
    await must.waitFor();
    await must.getByTestId("app-update-restart").click();
    await uToast(/管家已重启/);
    await card.getByTestId("app-update-pending").waitFor({ state: "detached" });
    await card.getByText(`模组管家 v${V0}`).waitFor();
    if ((await version()) !== V0) throw new Error(`回退后版本应是 ${V0}，实际 ${await version()}`);
  });

  await flow("S 自更新：已替换未重启时显示「已替换，重启管家后生效」", async () => {
    // V2 的安装包上一步已经下好：直接替换，模拟替换完还没重启
    await uCall("apply_app_update");
    const pending = card.getByTestId("app-update-pending");
    await pending.getByText("已替换，重启管家后生效").waitFor();
    await pending.getByText(new RegExp(`重启后用的就是 v${esc(V2)}`)).waitFor();
    await pending.getByTestId("app-update-restart").click();
    await pending.waitFor({ state: "detached" });
    await card.getByText(`模组管家 v${V2}`).waitFor();
    if ((await version()) !== V2) throw new Error(`重启后版本应是 ${V2}，实际 ${await version()}`);
  });

  await flow("S 自更新：跳过这个版本", async () => {
    await uCall("mock_v16_app_update", { remote_version: V3 });
    await card.getByTestId("app-update-check").click();
    await pill.waitFor();
    await openDlg();
    await up.getByTestId("app-update-skip").click();
    await uToast(new RegExp(`已跳过 v${esc(V3)}`));
    await up.getByRole("dialog").waitFor({ state: "detached" });
    await pill.waitFor({ state: "detached" });
    // 设置页里仍然能看到并直接更新
    await card.getByTestId("app-update-found").getByText("你之前跳过了提醒").waitFor();
    await card.getByTestId("app-update-open").click();
    await dlg.waitFor();
    if (await up.getByTestId("app-update-skip").count()) throw new Error("已跳过的版本弹窗里不应再出现「跳过这个版本」");
    await up.getByTestId("app-update-download").waitFor();
    await closeDlg();
    await up.reload();
    await up.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
  });

  await flow("S 自更新：关掉启动时自动检查（手动检查照常）", async () => {
    await toCard();
    const sw = card.getByRole("switch", { name: "启动时自动检查管家更新" });
    if ((await sw.getAttribute("aria-checked")) !== "true") throw new Error("自动检查默认应开启");
    await sw.click();
    await uToast(/已关闭：启动时不再自动检查/);
    if ((await uCall("get_settings")).auto_check_app_update !== false) throw new Error("开关没保存到设置");
    await uNav("首页");
    await toCard();
    if ((await sw.getAttribute("aria-checked")) !== "false") throw new Error("回到设置页开关应保持关闭");
    await card.getByTestId("app-update-check").click();
    await uToast(new RegExp(`发现新版本 v${esc(V1)}`));
    const { checks } = await uCall("mock_v16_app_update_calls");
    if (!checks.length || checks.some((c) => !c.force)) throw new Error(`前端只应发手动检查（force=true）：${JSON.stringify(checks)}`);
    await noUpdFields(card, "设置页卡片");
    await sw.click();
    await uToast(/已打开：启动时自动检查管家更新/);
  });

  await flow("S 自更新：连不上 GitHub / 文件夹不可写的提示", async () => {
    await uCall("mock_v16_app_update", { error_mode: "network_error" });
    await card.getByTestId("app-update-check").click();
    const err = card.getByTestId("app-update-error");
    await err.getByText("连不上 GitHub").waitFor();
    await err.getByRole("button", { name: "重试" }).waitFor();
    await err.getByRole("button", { name: "打开下载页手动下载" }).waitFor();
    await uCall("mock_v16_app_update", { error_mode: "none", exe_dir_writable: false });
    await err.getByRole("button", { name: "重试" }).click();
    await err.waitFor({ state: "detached" });
    await card.getByTestId("app-update-readonly").getByText(/文件夹不能写入/).waitFor();
    await openDlg();
    if (await up.getByTestId("app-update-download").count()) throw new Error("文件夹不可写时不应给「立即更新」，应引导打开下载页");
    await up.getByRole("dialog").getByRole("button", { name: "打开下载页" }).first().waitFor();
    await noUpdFields(up.getByRole("dialog"), "不可写时的弹窗");
    await closeDlg();
  });

  await uctx.close();
}

// ── V1.6 R 节进存档保护 + Q 节启动体检（独立页面，从全新 mock 状态开始） ──
{
  const bctx = await browser.newContext({ viewport: { width: 1000, height: 720 }, deviceScaleFactor: 1.25, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
  await bctx.addInitScript(() => localStorage.setItem("sdv.onboarded.v1", "x"));
  const bp = await bctx.newPage();
  bp.setDefaultTimeout(12000);
  bp.on("pageerror", (e) => errors.push(e.message));
  const bCall = (cmd, payload) =>
    bp.evaluate(
      async ([c, p]) => {
        const { mockInvoke } = await import("/src/lib/mock-backend.ts");
        return mockInvoke(c, p);
      },
      [cmd, payload ?? {}],
    );
  // 新界面不应出现内部字段名：任何 snake_case 标识符、英文枚举值、null / undefined / NaN
  const RQ_FIELDS = /\b([a-z]+_[a-z0-9_]+|null|undefined|NaN|not_applied|outdated|unscanned|missing_mods|profile_mismatch|save_scan|manager_history|toggle_mods|completed|crashed|timeout)\b/;
  const noRqFields = async (scope, where) => {
    const text = await scope.innerText();
    const m = text.match(RQ_FIELDS);
    if (m) throw new Error(`${where} 出现了内部字段名「${m[0]}」`);
  };
  const bToast = (re) => bp.getByRole("status").filter({ hasText: re }).first().waitFor({ timeout: 10000 });
  const bNav = async (label) => {
    await bp.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
    await bp.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
  };
  const toSaves = async () => {
    await bNav("首页");
    await bNav("玩法方案");
    await bp.locator("main").getByRole("tab", { name: /^存档与备份/ }).click();
    await bp.getByTestId("save-guard-overview").waitFor();
  };
  const toBoot = async () => {
    await bNav("首页");
    await bNav("问题修复");
    await bp.locator("main").getByRole("tab", { name: /^启动体检/ }).click();
    await bp.getByTestId("boot-panel").waitFor();
  };
  await bp.goto(url, { timeout: FIRST_LOAD_MS });
  await bp.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: FIRST_LOAD_MS });

  await flow("R 存档页：一句话说明 + 每个存档的保护状态", async () => {
    await toSaves();
    const ov = bp.getByTestId("save-guard-overview");
    await ov.getByText("进存档时，如果它用到的模组没加载，游戏里会先提醒你别存档").waitFor();
    await ov.getByText(/返回标题画面（不存档）/).waitFor();
    const saves = (await bCall("list_saves")).length;
    const lines = bp.getByTestId("save-guard-line");
    await lines.first().waitFor();
    if ((await lines.count()) !== saves) throw new Error(`每个存档都应有一行保护状态：${await lines.count()} / ${saves}`);
    await lines.first().getByText(/这个存档用到 \d+ 个会往存档里加东西的模组/).waitFor();
    const st = await bCall("get_save_guard_status");
    const withMissing = st.saves.find((x) => x.missing_mod_count > 0);
    if (withMissing) {
      const line = bp.locator(`[data-testid=save-guard-line]`).filter({ has: bp.getByTestId("save-guard-missing") }).first();
      const t = await line.getByTestId("save-guard-missing").innerText();
      if (!new RegExp(`^缺 ${withMissing.missing_mod_count} 个：.+，进这个存档时会被拦下提醒$`).test(t.trim())) throw new Error(`缺模组的说法不对：${t}`);
    }
    if (st.saves.some((x) => x.profile_mismatch)) await bp.getByTestId("save-guard-mismatch").first().waitFor();
    await noRqFields(bp.locator("main"), "存档页");
  });

  await flow("R 存档详情：逐个模组说明 + 重新检查这个存档", async () => {
    await bp.getByTestId("save-guard-open").first().click();
    const d = bp.getByTestId("save-guard-detail");
    await d.locator("[data-used-mod]").first().waitFor();
    await d.getByText(/加了什么：/).first().waitFor();
    await d.getByText(/怎么认出来的：从存档里找到/).first().waitFor();
    await d.getByText(/^上次检查：/).waitFor();
    await noRqFields(bp.getByRole("dialog"), "存档详情");
    await bp.getByTestId("save-guard-rescan").click();
    await d.getByText(/^刚刚重新检查：/).waitFor();
    await bp.getByRole("dialog").getByRole("button", { name: "知道了" }).click();
    await bp.getByRole("dialog").waitFor({ state: "detached" });
  });

  await flow("R 还没检查的存档：显示还没检查，后台查完自动刷新", async () => {
    await bCall("mock_v16_save_guard", { unscanned: true, scan_ms: 2500 });
    await toSaves();
    await bp.getByTestId("save-guard-line").first().getByText(/还没检查，管家正在后台检查/).waitFor();
    await bp.getByTestId("save-guard-line").first().getByText(/这个存档用到 \d+ 个/).waitFor({ timeout: 10000 });
  });

  await flow("R 内置模组低于 1.2.0：明确提示 + 一键更新", async () => {
    await bCall("mock_v16_save_guard", { builtin_version: "1.1.0" });
    await toSaves();
    const b = bp.getByTestId("save-guard-builtin");
    await b.getByText("进存档保护需要内置模组 1.2.0").waitFor();
    await b.getByText(/现在装的是 v1\.1\.0/).waitFor();
    await b.getByRole("button", { name: "更新到 v1.2.1" }).click();
    await bToast(/换装模组更新好了/);
    await b.waitFor({ state: "detached" });
    // 没装的时候给安装入口
    await bCall("mock_v16_save_guard", { builtin_version: null });
    await toSaves();
    await bp.getByTestId("save-guard-builtin").getByRole("button", { name: "安装内置模组" }).waitFor();
    await noRqFields(bp.getByTestId("save-guard-overview"), "保护状态卡");
    await bp.getByTestId("save-guard-fix-builtin").click();
    await bToast(/换装模组装好了/);
    await bp.getByTestId("save-guard-builtin").waitFor({ state: "detached" });
  });

  await flow("R 闪退排查期间：说明进存档不弹提醒，按存档启动先停用", async () => {
    await bCall("mock_v16_save_guard", { bisect_active: true });
    await toSaves();
    await bp.getByTestId("save-guard-bisect").getByText(/排查期间进存档不弹提醒/).waitFor();
    if ((await bp.getByTestId("save-guard-overview").getAttribute("data-ready")) !== "false") throw new Error("排查期间不该显示已就绪");
    if (await bp.getByTestId("save-guard-ready").count()) throw new Error("排查期间不该显示「已开启」");
    const play = bp.getByTestId("save-play").first();
    if (await play.isEnabled()) throw new Error("排查期间「用这个存档的方案开始游戏」应禁用");
    await bCall("mock_v16_save_guard", { bisect_active: null });
    await toSaves();
    await bp.getByTestId("save-guard-ready").waitFor();
    if (!(await bp.getByTestId("save-play").first().isEnabled())) throw new Error("排查结束后按存档启动应恢复");
  });

  // 12 个原因码：只看后端的 guard_reason，每个都要有对应的大白话和处理入口
  const GUARD_RESET = { builtin_version: "1.2.1", builtin_enabled: true, bisect_active: null, not_ready: null, builtin_parent_disabled: false };
  const GUARD_JARGON = /DLL|SHA-256|manifest|suite_key|hint_zh|guard_reason/i;
  const GUARD_CASES = [
    ["ready", {}, "save-guard-ready", /^已开启/, null],
    ["not_installed", { builtin_version: null }, "save-guard-builtin", /还没装「模组管家·换装与存档保护」/, "安装内置模组"],
    ["disabled", { builtin_enabled: false }, "save-guard-builtin", /内置模组被停用了/, "启用内置模组"],
    ["version_too_low", { builtin_version: "1.1.0" }, "save-guard-builtin", /现在装的是 v1\.1\.0/, "更新到 v1.2.1"],
    ["bisect_paused", { bisect_active: true }, "save-guard-bisect", /排查期间进存档不弹提醒/, "去闪退排查"],
    ["dll_missing", { not_ready: "dll_missing" }, "save-guard-not-ready", /程序文件不见了/, "一键补回程序文件"],
    ["switch_off", { not_ready: "switch_off" }, "save-guard-not-ready", /保护开关被关掉了/, "去打开保护开关"],
    ["switch_unknown", { not_ready: "switch_unknown" }, "save-guard-not-ready", /读不出保护开关/, "去打开保护开关"],
    ["manifest_missing", { not_ready: "manifest_missing" }, "save-guard-not-ready", /保护清单还没生成/, "生成保护清单"],
    ["manifest_corrupt", { not_ready: "manifest_corrupt" }, "save-guard-not-ready", /保护清单坏了/, "重新生成清单"],
    ["manifest_unsupported", { not_ready: "manifest_unsupported" }, "save-guard-not-ready", /保护清单的格式对不上/, "重新生成清单"],
    ["manifest_bisect_stale", { not_ready: "manifest_bisect_stale" }, "save-guard-not-ready", /保护清单还停在排查状态/, "重新生成清单"],
  ];
  const guardCase = async (payload) => {
    // 先单独复位：mock 里 not_ready 设成 manifest_* 等值时不会把上一个 switch_* 场景改坏的开关恢复
    await bCall("mock_v16_save_guard", GUARD_RESET);
    await bCall("mock_v16_save_guard", payload);
    await toSaves();
    return bp.getByTestId("save-guard-overview");
  };

  await flow("R 保护 12 个原因码：各自的大白话和处理按钮，只有 ready 显示已开启", async () => {
    for (const [reason, payload, box, text, btn] of GUARD_CASES) {
      const ov = await guardCase(payload);
      const b = ov.getByTestId(box);
      await b.getByText(text).first().waitFor();
      const shown = await ov.getAttribute("data-reason");
      if (shown !== reason) throw new Error(`${reason}：后端原因码和界面对不上（界面 ${shown}）`);
      if ((await ov.getAttribute("data-ready")) !== String(reason === "ready")) throw new Error(`${reason}：data-ready 不对`);
      if (reason !== "ready" && (await ov.getByTestId("save-guard-ready").count())) throw new Error(`${reason}：没就绪不该显示「已开启」`);
      if (btn) await b.getByRole("button", { name: btn }).waitFor();
      const t = await ov.innerText();
      if (GUARD_JARGON.test(t)) throw new Error(`${reason}：保护卡出现了玩家看不懂的词「${t.match(GUARD_JARGON)[0]}」`);
      await noRqFields(ov, `保护状态卡（${reason}）`);
      if (reason !== "ready") {
        const missing = bp.getByTestId("save-guard-missing").first();
        if ((await missing.count()) && /会被拦下提醒/.test(await missing.innerText())) throw new Error(`${reason}：保护没生效时不能说会被拦下`);
      }
    }
    // 保护清单这 4 种点按钮重新生成后就好了
    for (const [reason, payload, , , btn] of GUARD_CASES.filter((c) => c[0].startsWith("manifest_"))) {
      const ov = await guardCase(payload);
      await ov.getByTestId("save-guard-not-ready").getByRole("button", { name: btn }).click();
      await bToast(/全部存档检查完了/);
      await ov.getByTestId("save-guard-ready").waitFor();
      if ((await ov.getAttribute("data-reason")) !== "ready") throw new Error(`${reason}：重新生成清单后应就绪`);
    }
    await bCall("mock_v16_save_guard", GUARD_RESET);
  });

  await flow("R 程序文件缺失：一键补回成功 → 提示已补回、重新读状态变就绪；连点只执行一次", async () => {
    const ov = await guardCase({ not_ready: "dll_missing" });
    const btn = ov.getByTestId("save-guard-repair");
    await btn.dblclick();
    await bToast(/^程序文件已补回/);
    await ov.getByTestId("save-guard-ready").waitFor();
    if ((await ov.getAttribute("data-reason")) !== "ready") throw new Error("补回后应就绪");
    await bp.waitForTimeout(600);
    if (await bp.getByRole("status").filter({ hasText: /内置模组已处理好|没补回来/ }).count()) throw new Error("连点时第二次点击不该再执行一次");
    // 停用 + 缺程序文件：先报停用，点「启用内置模组」会顺带补回
    const ov2 = await guardCase({ builtin_enabled: false, not_ready: "dll_missing" });
    await ov2.getByTestId("save-guard-fix-builtin").click();
    await bToast(/程序文件已补回，也重新启用了/);
    await ov2.getByTestId("save-guard-ready").waitFor();
    await bCall("mock_v16_save_guard", GUARD_RESET);
  });

  await flow("R 程序文件缺失：补回失败 → 原样显示后端的报错，按钮能再点", async () => {
    const ov = await guardCase({ builtin_version: "1.3.0", not_ready: "dll_missing" });
    const box = ov.getByTestId("save-guard-not-ready");
    if ((await box.getAttribute("data-reason")) !== "dll_missing") throw new Error("应为程序文件缺失");
    await box.getByTestId("save-guard-repair").click();
    const err = box.getByTestId("save-guard-repair-error");
    await err.getByText("内置模组版本比管家内嵌版本更新，请使用对应版本的管家修复。", { exact: false }).waitFor();
    await bToast(/程序文件没补回来/);
    if (!(await box.getByTestId("save-guard-repair").isEnabled())) throw new Error("失败后按钮应能再点");
    if (await ov.getByTestId("save-guard-ready").count()) throw new Error("失败后不该显示已开启");
    await bCall("mock_v16_save_guard", GUARD_RESET);
  });

  await flow("R 保护开关被关掉：去打开保护开关 → 内置模组设置页 → 打开并保存 → 关掉后变就绪", async () => {
    const ov = await guardCase({ not_ready: "switch_off" });
    const st = await bCall("get_save_guard_status");
    if (!st.builtin_suite_key) throw new Error("mock 应给出内置模组的键");
    await ov.getByTestId("save-guard-open-settings").click();
    const drawer = bp.getByRole("dialog", { name: "模组详情" });
    await drawer.getByRole("tab", { name: /模组配置/ }).waitFor();
    if ((await drawer.getByRole("tab", { name: /模组配置/ }).getAttribute("aria-selected")) !== "true") throw new Error("应直接打开「模组配置」页签");
    const sw = drawer.getByRole("switch", { name: /读档时检查缺失模组与方案绑定/ });
    await sw.waitFor();
    if ((await sw.getAttribute("aria-checked")) !== "false") throw new Error("开关此时应是关着的");
    await sw.click();
    await drawer.getByRole("button", { name: "保存配置" }).click();
    await bToast(/配置已保存/);
    await bp.keyboard.press("Escape");
    await drawer.waitFor({ state: "detached" });
    await ov.getByTestId("save-guard-ready").waitFor();
    await bCall("mock_v16_save_guard", GUARD_RESET);
  });

  await flow("R 保护开关被关掉但后端没给内置模组的键：不出跳转按钮，只给文字做法", async () => {
    // mock 装了内置模组时总会给键；这里在单独页面里改写 mock 源码里那一行，模拟后端匹配不到套件（builtin_suite_key = null）
    const nctx = await browser.newContext({ viewport: { width: 1000, height: 720 }, deviceScaleFactor: 1.25, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
    await nctx.addInitScript(() => {
      localStorage.setItem("sdv.onboarded.v1", "x");
      window.__sgNoSuiteKey = true;
    });
    const KEY_LINE = "builtin_suite_key: look.installed ? MOCK_BUILTIN_KEY : null";
    let rewrote = false;
    await nctx.route(/\/src\/lib\/mock-backend\.ts(\?.*)?$/, async (route) => {
      const res = await route.fetch();
      const body = await res.text();
      rewrote = body.includes(KEY_LINE);
      await route.fulfill({ response: res, body: body.replace(KEY_LINE, "builtin_suite_key: look.installed && !globalThis.__sgNoSuiteKey ? MOCK_BUILTIN_KEY : null") });
    });
    const np = await nctx.newPage();
    np.setDefaultTimeout(12000);
    np.on("pageerror", (e) => errors.push(e.message));
    try {
      await np.goto(url, { timeout: FIRST_LOAD_MS });
      await np.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: FIRST_LOAD_MS });
      if (!rewrote) throw new Error("没找到 mock 里 builtin_suite_key 那一行，测试需要跟着改");
      const call = (cmd, payload) =>
        np.evaluate(
          async ([c, p]) => {
            const { mockInvoke } = await import("/src/lib/mock-backend.ts");
            return mockInvoke(c, p);
          },
          [cmd, payload ?? {}],
        );
      for (const reason of ["switch_off", "switch_unknown"]) {
        await call("mock_v16_save_guard", { not_ready: reason });
        const st = await call("get_save_guard_status");
        if (st.guard_reason !== reason || st.builtin_suite_key !== null) throw new Error(`${reason}：模拟没生效 ${st.guard_reason} / ${st.builtin_suite_key}`);
        await np.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: /^首页/ }).first().click();
        await np.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: /^玩法方案/ }).first().click();
        await np.locator("main").getByRole("tab", { name: /^存档与备份/ }).click();
        const box = np.getByTestId("save-guard-not-ready");
        await box.getByText(/Generic Mod Config Menu/).waitFor();
        await box.getByText(/读档时检查缺失模组与方案绑定/).waitFor();
        if (await np.getByTestId("save-guard-open-settings").count()) throw new Error(`${reason}：没有键时不该出「去打开保护开关」`);
      }
    } finally {
      await nctx.close();
    }
  });

  await flow("Q 启动体检：最近一次 + 和上次比 + 8 个阶段 + 慢模组 + 历史", async () => {
    await toBoot();
    const latest = bp.getByTestId("boot-latest");
    if ((await latest.getByTestId("boot-latest-total").innerText()).trim() !== "78.8 秒") throw new Error("总耗时不对");
    await latest.getByTestId("boot-latest-delta").getByText("比上次快 39 秒").waitFor();
    await latest.getByTestId("boot-diff").waitFor();
    const stages = bp.getByTestId("boot-stages").locator("[data-stage]");
    await stages.nth(7).waitFor();
    if ((await stages.count()) !== 8) throw new Error(`应有 8 个阶段，实际 ${await stages.count()}`);
    const detail = await bCall("get_boot_run_detail", {});
    const st8 = detail.breakdown.stages.find((s) => s.order === 8);
    await bp.getByTestId("boot-stages").getByText(st8.explain_zh).waitFor();
    const slowHigh = detail.breakdown.slow_mods.filter((m) => m.confidence === "high" || m.confidence === "exact").length;
    const slowShown = await bp.getByTestId("boot-slow-mods").locator("li").count();
    if (slowShown !== slowHigh) throw new Error(`慢模组只列高置信条目：${slowShown} / ${slowHigh}`);
    const hist = bp.getByTestId("boot-history");
    await hist.getByText(/最快 [\d.]+ 秒/).waitFor();
    await hist.getByText(/一般 [\d.]+ 秒/).waitFor();
    await hist.locator("[data-run]").first().click();
    await bp.getByTestId("boot-run-detail").locator("[data-stage]").first().waitFor();
    await noRqFields(bp.getByRole("dialog"), "某次启动详情");
    await bp.getByRole("dialog").getByRole("button", { name: "知道了" }).click();
    await noRqFields(bp.getByTestId("boot-panel"), "启动体检页");
  });

  await flow("Q 建议：核显只给指引、音频冲突说明、重复界面包跳到单选组", async () => {
    const gpu = bp.locator("[data-advisory=integrated_gpu_detected]");
    await gpu.getByTestId("gpu-guide").getByText(/StardewModdingAPI\.exe/).waitFor();
    await gpu.getByText(/高性能/).first().waitFor();
    await gpu.getByText(/提速幅度没实测/).waitFor();
    if (await gpu.getByRole("button").count()) throw new Error("核显建议不能有改系统设置的按钮");
    await bp.locator("[data-advisory=speedy_audio_file_lock_race]").getByText("影响：会偶尔丢音效，不影响存档。").waitFor();
    await bp.getByTestId("ui-themes-open").click();
    await bp.locator("[data-group-id=ui_themes]").waitFor();
    if (!/ring-accent/.test((await bp.locator("[data-group-id=ui_themes]").getAttribute("class")) ?? "")) throw new Error("跳过去后应高亮界面美化单选组");
  });

  await flow("Q SinZ 缓存冲突：有停用按钮 → 确认框原样显示后果 → 停用后可撤销；没有建议操作时不给按钮", async () => {
    await toBoot();
    const card = bp.locator("[data-advisory=stardropium_sinz_cache_conflict]");
    const prev = await bCall("preview_boot_optimizations");
    const sa = prev.advisories.find((a) => a.advisory_id === "stardropium_sinz_cache_conflict").suggested_action;
    await card.getByTestId("sinz-disable").click();
    const box = bp.getByTestId("sinz-confirm");
    await box.getByText(sa.consequence_zh, { exact: true }).waitFor();
    await box.getByText(/能省：/).waitFor();
    await box.getByText("会修好：偶尔丢音效的问题").waitFor();
    await box.getByText(/切地图加速那部分没测过/).waitFor();
    await bp.getByRole("dialog").getByRole("button", { name: "停用 SinZ" }).click();
    await bToast(/已停用：SinZational Speedy Solutions/);
    await bp.getByRole("status").filter({ hasText: /后悔药/ }).first().waitFor();
    await card.waitFor();
    await card.getByTestId("sinz-disable").waitFor({ state: "detached" });
    const after = await bCall("preview_boot_optimizations");
    if (after.advisories.some((a) => a.suggested_action)) throw new Error("停用后不应再有建议操作");
    // 只开着 SinZ、Stardropium 关着：后端不给建议操作，前端也不给按钮
    await bCall("mock_v16_boot", { sinz_enabled: true, stardropium_enabled: false });
    await toBoot();
    await bp.locator("[data-advisory=stardropium_sinz_cache_conflict]").waitFor();
    if (await bp.getByTestId("sinz-disable").count()) throw new Error("没有建议操作时不应显示停用按钮");
    await bCall("mock_v16_boot", { stardropium_enabled: true });
  });

  await flow("Q 音乐边播边读：一键开启（先预览）→ 撤销 → 过期刷新 → 旧手工包提示", async () => {
    await toBoot();
    const m = bp.getByTestId("boot-music");
    await m.getByTestId("music-status").getByText("没开").waitFor();
    await m.getByTestId("music-counts").getByText(/命中 \d+ 个音乐包、\d+ 首背景音乐，共 [\d.]+ MB/).waitFor();
    await m.getByText(/不会动音效和环境音/).waitFor();
    await m.getByTestId("music-apply").click();
    await bp.getByTestId("music-confirm").getByText(/会处理 \d+ 个音乐包里的 \d+ 首背景音乐/).waitFor();
    await bp.getByRole("dialog").getByRole("button", { name: "开启" }).click();
    await bToast(/已开启音乐边播边读/);
    await m.getByTestId("music-status").getByText("已开启").waitFor();
    await m.getByTestId("music-revert").click();
    await bp.getByRole("dialog").getByText(/移进回收站/).waitFor();
    await bp.getByRole("dialog").getByRole("button", { name: "撤销" }).click();
    await bToast(/已撤销音乐边播边读/);
    await m.getByTestId("music-status").getByText("没开").waitFor();
    const note = "检测到旧版手工包「Streamed Vorbis Music Optimizer」，启用后由管家接管";
    await bCall("mock_v16_boot", { music_status: "outdated", notes_zh: [note] });
    await toBoot();
    await m.getByTestId("music-status").getByText(/需要刷新/).waitFor();
    await m.getByTestId("music-note").getByText(note, { exact: true }).waitFor();
    await m.getByTestId("music-refresh").click();
    await bp.getByRole("dialog").getByRole("button", { name: "刷新" }).click();
    await bToast(/已按现在的模组库刷新/);
    await m.getByTestId("music-status").getByText("已开启").waitFor();
    await noRqFields(m, "音乐边播边读卡片");
  });

  await flow("Q 游戏运行时：音乐开关和停用 SinZ 都禁用并说明原因", async () => {
    await bCall("mock_v16_boot", { sinz_enabled: true });
    await toBoot();
    await bCall("mock_v16_app_update", { game_running: true });
    const m = bp.getByTestId("boot-music");
    await m.getByTestId("music-game-running").getByText("游戏开着时不能改，先退出游戏").waitFor();
    if (await m.getByTestId("music-revert").isEnabled()) throw new Error("游戏运行时撤销应禁用");
    if (await bp.getByTestId("sinz-disable").isEnabled()) throw new Error("游戏运行时停用 SinZ 应禁用");
    await bCall("mock_v16_app_update", { game_running: false });
    await bp.waitForFunction(() => document.querySelector("[data-testid=music-revert]")?.disabled === false);
  });

  await flow("Q 首页加载卡片：阶段文案 + 已用秒数 → 到标题画面后显示这次用时和比上次", async () => {
    await bNav("首页");
    await bp.getByTestId("home-play").click();
    const state = bp.getByTestId("home-launch-state");
    await bp.waitForFunction(() => /正在扫描模组清单|正在初始化|框架启动钩子|内容补丁正在解析|正在切换中文界面/.test(document.querySelector("[data-testid=home-launch-state]")?.textContent ?? ""), null, { timeout: 15000 });
    await bp.getByTestId("home-launch-elapsed").getByText(/^已用 \d+ 秒$/).waitFor();
    if (/\.\.\.$/.test(await state.innerText())) throw new Error("阶段文案结尾应是省略号「…」");
    await bp.waitForFunction(() => document.querySelector("[data-testid=home-launch-state]")?.textContent === "游戏已到标题画面", null, { timeout: 15000 });
    await bp.getByTestId("home-launch-took").getByText("这次用时 78.8 秒，比上次快 39 秒").waitFor();
    await noRqFields(bp.locator("main section").first(), "首页加载卡片");
  });

  await bctx.close();
}

// ── V1.6 第四批：评审修复后的前端跟改（独立页面，从全新 mock 状态开始） ──
{
  const V0 = JSON.parse(fs.readFileSync(path.join(root, "package.json"), "utf8")).version;
  const nextMinor = (v, n) => {
    const [a, b] = v.split(".");
    return `${a}.${Number(b) + n}.0`;
  };
  const fctx = await browser.newContext({ viewport: { width: 1000, height: 720 }, deviceScaleFactor: 1.25, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
  await fctx.addInitScript(() => localStorage.setItem("sdv.onboarded.v1", "x"));
  const fp = await fctx.newPage();
  fp.setDefaultTimeout(12000);
  fp.on("pageerror", (e) => errors.push(e.message));
  const fCall = (cmd, payload) =>
    fp.evaluate(
      async ([c, p]) => {
        const { mockInvoke } = await import("/src/lib/mock-backend.ts");
        return mockInvoke(c, p);
      },
      [cmd, payload ?? {}],
    );
  const FIX_FIELDS = /\b([a-z]+_[a-z0-9_]+|APP_UPDATE_\w+|IO_ERROR|INVALID_INPUT|null|undefined|NaN)\b/;
  /** allow：界面上原样显示的真实路径（比如救援副本目录名本身带下划线），不算内部字段名 */
  const noFixFields = async (scope, where, allow = []) => {
    let text = await scope.innerText();
    for (const a of allow) text = text.split(a).join("");
    const m = text.match(FIX_FIELDS);
    if (m) throw new Error(`${where} 出现了内部字段名「${m[0]}」`);
  };
  const fToast = (re) => fp.getByRole("status").filter({ hasText: re }).first().waitFor({ timeout: 10000 });
  /** 等一条「新出现」的提示：前面流程留下的同名提示不算 */
  const fToastAfter = async (re, act) => {
    const loc = fp.getByRole("status").filter({ hasText: re });
    const before = await loc.count();
    await act();
    const t0 = Date.now();
    while ((await loc.count()) <= before) {
      if (Date.now() - t0 > 10000) throw new Error(`没出现新的提示：${re}`);
      await fp.waitForTimeout(100);
    }
  };
  const fNav = async (label) => {
    await fp.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
    await fp.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
  };
  const card = fp.getByTestId("app-update-card");
  const toCard = async () => {
    await fNav("首页");
    await fNav("设置");
    await card.waitFor();
    await card.scrollIntoViewIfNeeded();
  };
  const dlg = fp.getByTestId("app-update-dialog");
  const err = (scope) => scope.getByTestId("app-update-error");
  /** 准备一个下载好、待替换的新版本 */
  const readyNew = async (remote) => {
    await fCall("mock_v16_app_update", { remote_version: remote, error_mode: "none", download_step_ms: 20 });
    await card.getByTestId("app-update-check").click();
    await card.getByTestId("app-update-open").click();
    await dlg.waitFor();
    await fp.getByTestId("app-update-download").click();
    await dlg.getByTestId("app-update-ready").waitFor();
  };
  await fp.goto(url, { timeout: FIRST_LOAD_MS });
  await fp.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: FIRST_LOAD_MS });

  await flow("修复 S：杀毒软件临时占用 → 大白话 + 重试 / 打开下载页，不当成目录不可写", async () => {
    await toCard();
    await readyNew(nextMinor(V0, 1));
    await fCall("mock_v16_app_update", { error_mode: "file_locked" });
    await fp.getByTestId("app-update-apply").click();
    const e = err(dlg);
    await e.getByText("文件被杀毒软件或其他程序临时占用，请稍后重试").waitFor();
    if ((await e.getAttribute("data-code")) !== "APP_UPDATE_FILE_LOCKED") throw new Error("应是 FILE_LOCKED");
    await e.getByRole("button", { name: "重试" }).waitFor();
    await e.getByRole("button", { name: "打开下载页手动下载" }).waitFor();
    if (await e.getByText(/不能写入/).count()) throw new Error("杀软占用不能说成目录不可写");
    await noFixFields(fp.getByRole("dialog"), "杀软占用提示");
    await fCall("mock_v16_app_update", { error_mode: "none" });
    await fToastAfter(/管家已重启/, () => e.getByRole("button", { name: "重试" }).click());
  });

  await flow("修复 S：程序只换了一半 → 红框原样显示后端文案、只给手动改名指引、无救援副本或替换按钮", async () => {
    await toCard();
    await readyNew(nextMinor(V0, 2));
    await fCall("mock_v16_app_update", { error_mode: "swap_broken_steps" });
    await fp.getByTestId("app-update-apply").click();
    const e = err(dlg);
    await e.waitFor();
    if ((await e.getAttribute("data-code")) !== "APP_UPDATE_SWAP_BROKEN") throw new Error("应是 SWAP_BROKEN");
    await e.getByTestId("app-update-error-message").getByText(/请按顺序手动改名/).waitFor();
    const steps = e.getByTestId("app-update-rename-steps").locator("li");
    if ((await steps.count()) !== 2) throw new Error(`改名步骤应有 2 步，实际 ${await steps.count()}`);
    const s1 = (await steps.nth(0).innerText()).replace(/\s+/g, "");
    const s2 = (await steps.nth(1).innerText()).replace(/\s+/g, "");
    if (s1 !== "第1步：把「SDV-Mod-Manager.exe」改名为「SDV-Mod-Manager.exe.failed」") throw new Error(`第 1 步不对：${s1}`);
    if (s2 !== "第2步：把「SDV-Mod-Manager.exe.old」改名为「SDV-Mod-Manager.exe」") throw new Error(`第 2 步不对：${s2}`);
    const checkManualOnly = async () => {
      if (await e.getByTestId("app-update-guard-dir").count()) throw new Error("更新替换不应显示回退救援副本");
      if (await fp.getByTestId("app-update-apply").count() || await dlg.getByText(/替换并重启/).count()) throw new Error("程序只换了一半时不能再提示替换");
    };
    await checkManualOnly();
    await e.getByRole("button", { name: "打开所在文件夹" }).first().waitFor();
    await e.getByRole("button", { name: "打开下载页" }).waitFor();
    if (await e.getByRole("button", { name: "关闭提示" }).count()) throw new Error("严重错误不能随手关掉");
    if (/已自动恢复/.test(await e.innerText())) throw new Error("绝不能说已自动恢复");
    // 模拟手动修复后重新启动，再测旧后端只有 from_filename / to_filename 的情况
    await fp.reload({ timeout: FIRST_LOAD_MS });
    await toCard();
    await readyNew(nextMinor(V0, 2));
    await fCall("mock_v16_app_update", { error_mode: "swap_broken" });
    await fp.getByTestId("app-update-apply").click();
    await e.getByTestId("app-update-rename-steps").locator("li").first().waitFor();
    if ((await e.getByTestId("app-update-rename-steps").locator("li").count()) !== 1) throw new Error("旧格式应只有 1 步");
    await checkManualOnly();
    await fp.reload({ timeout: FIRST_LOAD_MS });
  });

  await flow("修复 S：重启失败 → 原样显示后端文案、当前管家还开着、可以重试（含没有 details 的锁超时）", async () => {
    await toCard();
    await readyNew(nextMinor(V0, 3));
    await fCall("mock_v16_app_update", { error_mode: "restart_failed" });
    await fp.getByTestId("app-update-apply").click();
    const e = err(dlg);
    await e.getByText("没能重新打开管家（可能被杀毒软件拦了），当前管家还开着").waitFor();
    await e.getByTestId("app-update-error-message").getByText("没能重新打开管家（目标程序可能被杀毒软件拦截或隔离），当前管家没有退出。").waitFor();
    await e.getByText(/管家程序在：E:\\Tools\\SDV-Mod-Manager\\SDV-Mod-Manager\.exe/).waitFor();
    for (const b of ["再试一次", "打开所在文件夹", "打开下载页手动下载"]) await e.getByRole("button", { name: b }).waitFor();
    // 重启按钮不能一直转圈
    if ((await dlg.getByTestId("app-update-restart").getAttribute("aria-busy")) === "true") throw new Error("失败后应停止转圈");
    await fCall("mock_v16_app_update", { error_mode: "restart_lock_timeout" });
    await e.getByRole("button", { name: "再试一次" }).click();
    await e.getByTestId("app-update-error-message").getByText(/5 秒内确认释放单实例锁/).waitFor();
    await e.getByText(/先关掉这个管家，再重新打开/).waitFor();
    await fCall("mock_v16_app_update", { error_mode: "none" });
    await fToastAfter(/管家已重启/, () => e.getByRole("button", { name: "再试一次" }).click());
  });

  await flow("修复 S：闪退排查中不能回到上一版（按钮禁用 + 原因；后端拒绝时给跳转按钮）", async () => {
    await toCard();
    const rb = card.getByTestId("app-rollback-btn");
    await rb.waitFor();
    await fCall("mock_v16_app_update", { bisect_active: true });
    await fNav("首页");
    await toCard();
    await card.getByTestId("app-rollback-bisect").getByText(/正在进行闪退排查/).waitFor();
    if (await rb.isEnabled()) throw new Error("排查中「回到上一版」应禁用");
    // 状态还没刷新、后端先拒绝：显示错误码说明 + 去问题修复页
    await fCall("mock_v16_app_update", { bisect_active: false, error_mode: "rollback_bisect" });
    await fNav("首页");
    await toCard();
    await rb.click();
    await fp.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
    const e = err(card);
    await e.getByText("正在进行闪退排查").waitFor();
    await e.getByText(/请先在「问题修复」页结束或取消排查，再回到上一版/).waitFor();
    await e.getByRole("button", { name: "去问题修复页" }).click();
    await fp.locator("main").getByRole("heading", { level: 1, name: "问题修复" }).waitFor();
    await fp.locator("main").getByRole("tab", { name: /^闪退排查/, selected: true }).waitFor();
    await fCall("mock_v16_app_update", { bisect_active: null, error_mode: "none" });
  });

  await flow("修复 S：回退失败留下救援副本 → 醒目显示路径、提醒不要删除、可打开所在文件夹", async () => {
    await toCard();
    await fCall("mock_v16_app_update", { error_mode: "rollback_rescue" });
    await card.getByTestId("app-rollback-btn").click();
    await fp.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
    const e = err(card);
    await e.getByText("回退没完成，管家留了一份救援副本").waitFor();
    await e.getByTestId("app-update-error-message").getByText(/回退前的数据库和设置已经另存了一份/).waitFor();
    const guard = e.getByTestId("app-update-guard-dir");
    await guard.getByText(/app_update_rollback_rescue-20261218-4d5e6f/).waitFor();
    await guard.getByText("请不要删除这个文件夹：").waitFor();
    await guard.getByRole("button", { name: "打开所在文件夹" }).click();
    await noFixFields(card, "救援副本提示", ["app_update_rollback_rescue-20261218-4d5e6f"]);
    await fCall("mock_v16_app_update", { error_mode: "none" });
  });

  await flow("修复 S：回退确认框照实写范围 → 回退成功后弹窗关不掉、只能立即重启；重启失败也不能绕过", async () => {
    await toCard();
    await card.getByTestId("app-rollback-btn").click();
    const box = fp.getByTestId("app-rollback-confirm");
    for (const t of ["管家的整个数据库和设置都会回到升级前那一刻，Mods 文件夹和存档本身不受影响。", /后悔药记录、玩法方案、回收站记录、存档备份记录、标签和笔记、汉化配对、多选一分组、API Key 和其他设置/]) await box.getByText(t).waitFor();
    await fp.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
    const d = fp.getByRole("dialog", { name: "需要立即重启管家" });
    await d.waitFor();
    if (await d.getByRole("button", { name: "稍后手动重启" }).count()) throw new Error("回退后不能有「稍后手动重启」");
    if (await d.getByRole("button", { name: "关闭", exact: true }).count()) throw new Error("回退后弹窗不能有关闭按钮");
    await fp.keyboard.press("Escape");
    await fp.waitForTimeout(300);
    if (!(await d.count())) throw new Error("Esc 不能关掉回退后的弹窗");
    await fp.mouse.click(5, 5);
    await fp.waitForTimeout(300);
    if (!(await d.count())) throw new Error("点背景不能关掉回退后的弹窗");
    const buttons = await d.getByRole("button").allInnerTexts();
    if (buttons.length !== 1 || buttons[0].trim() !== "立即重启管家") throw new Error(`回退后只应有「立即重启管家」：${JSON.stringify(buttons)}`);
    await fCall("mock_v16_app_update", { error_mode: "restart_failed" });
    await d.getByTestId("app-update-restart").click();
    await err(d).getByText(/当前管家还开着/).waitFor();
    if (await d.getByRole("button", { name: "稍后手动重启" }).count()) throw new Error("重启失败后也不能出现「稍后手动重启」");
    await fCall("mock_v16_app_update", { error_mode: "none" });
    await fToastAfter(/管家已重启/, () => err(d).getByRole("button", { name: "再试一次" }).click());
    await d.waitFor({ state: "detached" });
  });

  await flow("修复 S：更新说明只去掉真正的 HTML 标签，保留「<包名>」这类文字", async () => {
    await fCall("mock_v16_app_update", {
      remote_version: nextMinor(V0, 4),
      release_body: "### Fixed\n- 立绘包会装到 `Portraits\\<包名>\\` 里 <b>不再</b>装错<br/>位置",
    });
    await toCard();
    await card.getByTestId("app-update-check").click();
    await card.getByTestId("app-update-open").click();
    const notes = await dlg.getByTestId("app-update-notes").innerText();
    if (!notes.includes("Portraits\\<包名>\\")) throw new Error(`「<包名>」被删掉了：${notes}`);
    if (/<b>|<\/b>|<br/.test(notes)) throw new Error(`HTML 标签没去掉：${notes}`);
    if (!notes.includes("不再装错位置")) throw new Error(`标签里的文字应保留：${notes}`);
    await fp.keyboard.press("Escape");
  });

  await flow("修复 R：检查全部存档时后端说「先不写」（deferred）→ 温和提示游戏退出后自动检查", async () => {
    await fNav("玩法方案");
    await fp.locator("main").getByRole("tab", { name: /^存档与备份/ }).click();
    await fCall("mock_v16_save_guard", { force_deferred: true });
    await fp.getByTestId("save-guard-sync").click();
    await fToast(/游戏正在运行，先不检查/);
    await fp.getByRole("status").filter({ hasText: "游戏退出后会自动检查" }).first().waitFor();
    if (await fp.getByRole("status").filter({ hasText: /检查没成功|全部存档检查完了/ }).count()) throw new Error("deferred 不是失败，也不是检查完了");
    await fCall("mock_v16_save_guard", { force_deferred: false });
  });

  await flow("修复 R：内置模组在被停用的外层文件夹里 → 原样显示后端文案，处理好后重试（存档页和角色图鉴）", async () => {
    const BE = "内置模组的外层文件夹「[0]管家自带」被停用了，请先启用外层文件夹，或将内置模组移到 Mods 根目录。";
    await fCall("mock_v16_save_guard", { builtin_version: "1.1.0", builtin_parent_disabled: true });
    await fNav("首页");
    await fNav("玩法方案");
    await fp.locator("main").getByRole("tab", { name: /^存档与备份/ }).click();
    await fp.getByTestId("save-guard-fix-builtin").click();
    const note = fp.getByTestId("save-guard-overview").getByTestId("look-mod-blocked");
    await note.getByText(BE, { exact: true }).waitFor();
    await fp.getByRole("status").filter({ hasText: "内置模组没能启用" }).first().waitFor();
    if (await fp.getByRole("status").filter({ hasText: /填写的内容有误|出错了/ }).count()) throw new Error("不要套通用错误提示");
    await fCall("mock_v16_save_guard", { builtin_parent_disabled: false });
    await fToastAfter(/换装模组更新好了/, () => note.getByRole("button", { name: "处理好了，重试" }).click());
    await fp.getByTestId("save-guard-builtin").waitFor({ state: "detached" });
    // 角色图鉴顶部的状态条也一样
    await fCall("mock_v16_save_guard", { builtin_version: "1.1.0", builtin_parent_disabled: true });
    await fNav("角色图鉴");
    const bar = fp.getByTestId("npc-look-status");
    await bar.getByTestId("npc-look-mod-action").click();
    await bar.getByTestId("look-mod-blocked").getByText(BE, { exact: true }).waitFor();
    await fCall("mock_v16_save_guard", { builtin_parent_disabled: false });
    await fToastAfter(/换装模组更新好了/, () => bar.getByTestId("look-mod-retry").click());
    await bar.getByTestId("look-mod-blocked").waitFor({ state: "detached" });
  });

  await flow("修复 R：退出游戏后靠 save_guard_updated 刷新存档页（不假定退出事件到时清单已更新）", async () => {
    await fNav("首页");
    await fNav("玩法方案");
    await fp.locator("main").getByRole("tab", { name: /^存档与备份/ }).click();
    await fp.getByTestId("save-guard-overview").waitFor();
    await fCall("mock_v16_launch_state", { phase: "loading" });
    // 游戏开着时内置模组版本变了（后端此时不写清单）
    await fCall("mock_v16_save_guard", { builtin_version: "1.1.0" });
    await fCall("mock_v16_launch_state", { phase: "exited" });
    await fp.getByTestId("save-guard-builtin").waitFor({ timeout: 8000 });
    await fCall("mock_v16_save_guard", { builtin_version: "1.2.1" });
  });

  await flow("修复 Q：启动超时（600 秒）→ 首页、顶栏、状态条都停止计时并说明", async () => {
    await fNav("首页");
    await fCall("mock_v16_launch_state", { phase: "loading" });
    await fp.getByTestId("home-launch-elapsed").waitFor();
    await fCall("mock_v16_launch_state", { phase: "timeout" });
    await fp.waitForFunction(() => document.querySelector("[data-testid=home-launch-state]")?.textContent === "超过 10 分钟还没到标题画面");
    await fp.getByTestId("home-launch-timeout").getByText(/已停止计时/).waitFor();
    if (await fp.getByTestId("home-launch-elapsed").count()) throw new Error("超时后不应再显示已用秒数");
    await fp.getByTestId("status-game").getByText("游戏还没到标题画面（已停止计时）").waitFor();
    await fNav("我的模组");
    await fp.getByRole("button", { name: /加载超时/ }).first().waitFor();
    await noFixFields(fp.getByTestId("status-game"), "状态条");
    await fCall("mock_v16_launch_state", { phase: "exited" });
  });

  await flow("修复：同一会话里退出游戏后再从 Steam 启动，也按「游戏在跑」处理", async () => {
    await fNav("首页");
    await fp.getByTestId("home-play").waitFor();
    // 上一局已经退出（phase = exited），这次直接从 Steam 启动：只有后端进程状态变了
    await fCall("mock_v16_app_update", { game_running_silent: true });
    await fNav("我的模组");
    await fp.getByTitle("查询所有模组、汉化和 SMAPI 有没有新版本").click();
    await fp.getByTestId("status-game").getByText("游戏进行中（这时不能改模组）").waitFor({ timeout: 15000 });
    await fNav("问题修复");
    await fp.locator("main").getByRole("tab", { name: /^启动体检/ }).click();
    await fp.getByTestId("music-game-running").waitFor();
    await fNav("玩法方案");
    await fp.locator("main").getByRole("tab", { name: /^存档与备份/ }).click();
    if (await fp.getByTestId("save-guard-sync").isEnabled()) throw new Error("游戏在跑时「重新检查全部存档」应禁用");
    await fCall("mock_v16_launch_state", { phase: "exited" });
  });

  await fctx.close();
}

await flow("开始游戏", async () => {
  await nav("首页");
  await page.getByTestId("home-play").click();
  await toast(/游戏启动中/);
  // V1.6 Q：加载中显示后端给的阶段文案，到标题画面才显示「游戏已到标题画面」
  await page.waitForFunction(() => /正在|游戏已到标题画面/.test(document.querySelector("[data-testid=home-launch-state]")?.textContent ?? ""));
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
