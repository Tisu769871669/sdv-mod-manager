// 前端关键流程端到端验收（浏览器 + 开发环境 IPC mock）
// 用法：npm run e2e    （可选环境变量 CHROME_PATH 指定 Chromium 可执行文件；SHOTS_DIR 保存每步截图）
// 自动启动 vite 开发服务器（mock 仅在开发环境存在），依次跑：首次引导 → 检查更新并更新一个模组 → 搜索并连同汉化安装一个模组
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

await flow("检查更新 → 更新一个模组", async () => {
  await page.getByRole("button", { name: /检查更新/ }).first().click();
  await toast(/个模组有新版本|都是最新/);
  await nav("更新与安装");
  // 只读页面里的队列标题（检查更新的 Toast 也写着「N 个模组有新版本」，但不含非官方修复版）
  const before = Number((await page.locator("main").getByText(/个模组有新版本$/).first().innerText()).match(/\d+/)[0]);
  await page.getByTestId("update-all").click();
  await toast(/GitHub|会员|N 网/);
  await page.getByRole("tab", { name: /待安装/ }).click();
  const boxes = page.locator("main input[type=checkbox]:not([disabled])");
  await boxes.first().waitFor();
  const count = await boxes.count();
  for (let i = 1; i < count; i++) if (await boxes.nth(i).isChecked()) await boxes.nth(i).uncheck();
  await page.getByRole("button", { name: "安装选中的" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "开始安装" }).click();
  await page.getByRole("dialog", { name: "安装完成" }).waitFor({ timeout: 15000 });
  await page.getByRole("dialog", { name: "安装完成" }).getByRole("button", { name: "完成" }).click();
  await page.getByRole("tab", { name: /有新版本/ }).click();
  await page.waitForTimeout(600);
  const after = Number((await page.locator("main").getByText(/个模组有新版本$/).first().innerText()).match(/\d+/)[0]);
  if (!(after < before)) throw new Error(`可更新数没有减少：${before} → ${after}`);
  results.at(-1) && (results.lastDetail = `可更新 ${before} → ${after}`);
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

console.log("\n性能数据：", JSON.stringify(perf, null, 2));
if (errors.length) console.log("页面错误：", errors);
const failed = results.filter((r) => !r.ok);
console.log(`\n共 ${results.length} 个流程，通过 ${results.length - failed.length}，失败 ${failed.length}`);
fs.writeFileSync(path.join(root, "tests/e2e/last-run.json"), JSON.stringify({ at: new Date().toISOString(), results, perf, errors }, null, 2));
await browser.close();
await server.close();
process.exit(failed.length || errors.length ? 1 : 0);
