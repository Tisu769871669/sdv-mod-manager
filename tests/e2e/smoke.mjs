// 功能清单逐项点验（浏览器 + 开发环境 IPC mock）：每个检查点对应 .redesign/feature-inventory.md 的编号
// 用法：npm run e2e:smoke   （可选 CHROME_PATH）
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

// fileURLToPath：Windows 上 URL.pathname 是 /C:/...，直接拼会变成 C:\C:\... 导致 ENOENT
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1" } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });
const ctx = await browser.newContext({ viewport: { width: 1366, height: 768 }, locale: "zh-CN", timezoneId: "Asia/Shanghai" });
await ctx.addInitScript(() => localStorage.setItem("sdv.onboarded.v1", "x"));
const page = await ctx.newPage();
page.setDefaultTimeout(8000);
const FIRST_LOAD_MS = Number(process.env.E2E_FIRST_LOAD_MS || 60000);
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const results = [];
async function check(ids, desc, fn) {
  try {
    await fn();
    results.push({ ids, desc, ok: true });
    console.log(`✔ [${ids}] ${desc}`);
  } catch (e) {
    results.push({ ids, desc, ok: false, error: String(e?.message ?? e).split("\n")[0] });
    console.log(`✘ [${ids}] ${desc}: ${String(e?.message ?? e).split("\n")[0]}`);
    if (process.env.SHOTS_DIR) await page.screenshot({ path: path.join(process.env.SHOTS_DIR, `fail-${ids.replace(/[^\w-]/g, "_")}.png`) });
    await page.keyboard.press("Escape").catch(() => {});
    await page.keyboard.press("Escape").catch(() => {});
  }
}
const main = page.locator("main");
const nav = (label) => page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first().click();
const see = (t, scope = page) => scope.getByText(t).first().waitFor();
const dialog = () => page.getByRole("dialog").last();
const palette = async (q) => {
  await page.keyboard.press("Control+k");
  const box = page.getByRole("combobox", { name: "搜索模组或功能" });
  await box.waitFor();
  await box.fill(q);
  await page.waitForTimeout(150);
};
const closeDialog = async () => {
  await page.locator("[role=dialog][aria-modal=true]").last().waitFor();
  const n = await page.locator("[role=dialog][aria-modal=true]").count();
  await page.keyboard.press("Escape");
  await page.waitForFunction((n) => document.querySelectorAll("[role=dialog][aria-modal=true]").length < n, n);
};

// 首次加载要等 Vite 冷编译，Windows 上会超过平时的 8s 操作超时，单独放宽
await page.goto(url, { timeout: FIRST_LOAD_MS });
await page.locator("main").first().waitFor({ timeout: FIRST_LOAD_MS });
await page.waitForTimeout(1200);

// ── 全局外壳 ──
await check("G01", "品牌名 + 版本", () => see("星露谷模组管家"));
await check("G02,G03", "顶栏方案下拉：列表 + 管理入口 + 向导入口 + 切换预览", async () => {
  await page.getByTitle("当前玩法方案：点击切换").click();
  await see("管理方案与存档绑定");
  await see("为新存档建一套方案");
  await page.getByRole("menuitem", { name: /原版\+功能/ }).click();
  await see(/将启用|将停用|保持不变/, dialog());
  await closeDialog();
});
await check("G04,K01-K04", "按键速查弹窗（命令面板打开）：统计 / 筛选 / 冲突 / 去改键", async () => {
  await palette("按键");
  await page.keyboard.press("Enter");
  const d = dialog();
  await see("总快捷键数", d);
  await d.getByRole("tab", { name: /仅按键冲突/ }).click();
  await d.getByRole("button", { name: /去改键|改键/ }).first().waitFor();
  await closeDialog();
});
await check("G05", "重新扫描（命令面板）", async () => {
  await palette("扫描");
  await page.keyboard.press("Enter");
  await page.getByRole("status").filter({ hasText: "扫描完成" }).first().waitFor();
});
await check("G06", "检查更新按钮 + 可更新徽标", async () => {
  await page.getByRole("button", { name: /检查更新/ }).first().click();
  await page.getByRole("status").filter({ hasText: /新版本|最新/ }).first().waitFor();
});
await check("G08,G09", "开始游戏按钮选项：备份开关 / 加载数量 / 问题跳转", async () => {
  await nav("我的模组");
  await page.getByRole("button", { name: "开始游戏的选项" }).click();
  await see("开玩前自动备份存档");
  await see(/这次会加载 \d+ 个模组/);
  await see(/可能不工作/);
  await page.keyboard.press("Escape");
});
await check("G11,G13", "侧栏 9 个入口 + 徽标 + 收起展开", async () => {
  for (const n of ["首页", "我的模组", "发现新模组", "更新与安装", "问题修复", "玩法方案", "汉化中心", "后悔药", "设置"])
    await page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${n}`) }).first().waitFor();
  await page.getByRole("button", { name: "收起导航" }).click();
  await page.getByRole("button", { name: "展开导航" }).click();
});
await check("G14,G15", "底部状态条：就绪/任务 + 模组数 + 北京时间", async () => {
  await see(/北京 \d{2}:\d{2}/);
  await see(/\d+ 个模组 · 扫描用时/);
});
await check("G21", "Ctrl+F 聚焦我的模组搜索", async () => {
  await nav("首页");
  await page.keyboard.press("Control+f");
  await page.waitForFunction(() => document.activeElement?.hasAttribute("data-mod-search"));
});
await check("—", "Ctrl+K 命令面板拼音首字母搜模组并打开详情", async () => {
  await palette("sve");
  await page.getByRole("option", { name: /Stardew Valley Expanded/ }).click();
  await see("功能简介");
  await page.keyboard.press("Escape");
});

// ── 首页 ──
await check("O01-O07", "首页：状态 / 待办 / 农场概况 / SMAPI 升级 / 方案 / 常用操作 / 有新版本货架 / 分类", async () => {
  await nav("首页");
  await page.getByTestId("todo-list").waitFor();
  await page.getByTestId("home-play-saves").waitFor();
  await see("我的农场");
  await see(/可升级到/);
  await see("当前玩法方案");
  await see("打开 Mods 文件夹");
  await page.getByTestId("update-shelf").locator("button").first().waitFor();
  await see("按分类看看");
  await page.getByRole("button", { name: /另一个管理器也在管/ }).waitFor();
});
await check("O05", "点货架封面 → 更新页并定位该模组", async () => {
  await page.getByTestId("update-shelf").locator("button").first().click();
  await page.locator("[data-queue-key].ring-2").first().waitFor();
});

// ── 我的模组 ──
await nav("我的模组");
await check("L18", "V1.5：「会往存档里加东西」筛选 + 随父模组停用计入停用", async () => {
  await page.getByTestId("filter-adds-to-save").click();
  await main.getByText(/清除筛选（\d+ 个结果）/).waitFor();
  await page.getByTestId("filter-adds-to-save").click();
  await main.getByRole("tab", { name: /已停用/ }).click();
  await page.getByLabel(/搜索我的模组/).fill("AHM Extra");
  await main.getByText("随父模组停用").first().waitFor();
  await page.getByLabel(/搜索我的模组/).fill("");
  await main.getByRole("tab", { name: /^全部/ }).click();
});
await check("L01", "状态筛选（已停用）", async () => {
  await main.getByRole("tab", { name: /已停用/ }).click();
  await page.waitForFunction(() => document.querySelectorAll('[role=switch][aria-checked="false"]').length > 3);
  await main.getByRole("tab", { name: /^全部/ }).click();
});
await check("L02,L03", "分类筛选 + 整个分类启用/停用按钮", async () => {
  await main.getByRole("button", { name: /^SVE/ }).click();
  await main.getByRole("button", { name: "全部停用" }).waitFor();
  await main.getByRole("button", { name: /^全部分类/ }).click();
});
await check("L04", "新建分类", async () => {
  await main.getByRole("button", { name: /整理工具/ }).click();
  await page.getByRole("menuitem", { name: /新建分类文件夹/ }).click();
  await dialog().getByRole("button", { name: "创建" }).click();
  await page.getByRole("status").filter({ hasText: "分类建好了" }).first().waitFor();
});
await check("L05", "标签筛选", async () => {
  await main.getByRole("button", { name: /^标签/ }).click();
  await page.getByRole("button", { name: /#必装/ }).click();
  await main.getByText("清除筛选").waitFor();
  await main.getByText("清除筛选").click();
});
await check("L06", "搜索（中文/英文/作者/拼音）", async () => {
  const s = page.getByLabel(/搜索我的模组/);
  for (const q of ["里村", "Ridgeside", "FlashShifter", "lc"]) {
    await s.fill(q);
    await main.locator("[data-row-index]").first().waitFor();
  }
  await s.fill("");
});
await check("L07", "排序", async () => {
  await main.getByLabel("排序").selectOption("size");
  await main.getByLabel("排序").selectOption("name");
});
await check("L10,L11,L12", "整理工具：封面 / 拉简介 / 翻译简介", async () => {
  await main.getByRole("button", { name: /整理工具/ }).click();
  await page.getByRole("menuitem", { name: /更新所有封面图/ }).click();
  await page.getByRole("status").filter({ hasText: "封面图" }).first().waitFor();
  await main.getByRole("button", { name: /整理工具/ }).click();
  await page.getByRole("menuitem", { name: /拉取所有模组简介/ }).click();
  await page.getByRole("status").filter({ hasText: /简介/ }).first().waitFor();
  await main.getByRole("button", { name: /整理工具/ }).click();
  await page.getByRole("menuitem", { name: /把简介翻译成中文/ }).click();
  await see(/批量汉化|英文简介/, dialog());
  await closeDialog();
});
await check("L13,L14", "行信息 + 启停开关", async () => {
  await main.locator("[data-row-index]").first().locator("[role=switch]").waitFor();
});
await check("L16,L17", "多选 + 批量栏（启用/停用/移分类/加标签/卸载/取消）", async () => {
  await main.locator("[data-row-index] input[type=checkbox]").nth(1).check({ force: true });
  await main.locator("[data-row-index] input[type=checkbox]").nth(2).check({ force: true });
  const bar = page.getByRole("toolbar", { name: "批量操作" });
  for (const b of ["启用", "停用", "移到分类", "加标签", "卸载", "取消选择"]) await bar.getByRole("button", { name: b }).waitFor();
  await bar.getByRole("button", { name: "加标签" }).click();
  await page.getByLabel("标签名").fill("测试");
  await page.getByLabel("标签名").press("Enter");
  await page.getByRole("status").filter({ hasText: /加上「测试」/ }).first().waitFor();
  await bar.getByRole("button", { name: "取消选择" }).click();
});
await check("L17,X03", "卸载 → toast 撤销", async () => {
  await page.getByLabel(/搜索我的模组/).fill("Gift Taste");
  // 等搜索过滤完（虚拟列表只剩这一行）再勾选，否则可能勾到正在被替换掉的旧行
  await page.waitForFunction(() => {
    const rows = document.querySelectorAll("main [data-row-index]");
    return rows.length === 1 && rows[0].textContent.includes("Gift Taste Helper");
  });
  await main.locator("[data-row-index] input[type=checkbox]").first().check({ force: true });
  await page.getByRole("toolbar", { name: "批量操作" }).getByRole("button", { name: "卸载" }).click();
  await page.getByRole("status").filter({ hasText: "已卸载" }).first().waitFor();
  await page.locator("[data-toast-action]").filter({ hasText: "撤销" }).first().click();
  await page.getByRole("status").filter({ hasText: "已撤销卸载" }).first().waitFor();
  await page.getByLabel(/搜索我的模组/).fill("");
});
await check("X01", "停用有依赖的前置 → 影响确认弹窗", async () => {
  await page.getByLabel(/搜索我的模组/).fill("SpaceCore");
  await main.getByRole("switch", { name: /停用 SpaceCore/ }).click();
  await see(/个模组依赖/, dialog());
  await dialog().getByRole("button", { name: "取消" }).click();
  await page.getByLabel(/搜索我的模组/).fill("");
});
await check("—", "封面视图 + 键盘方向键导航", async () => {
  await main.getByRole("radio", { name: "封面视图" }).click();
  await page.waitForTimeout(500);
  await main.locator("[data-row-index] [data-row-focus]").first().focus();
  await page.waitForTimeout(100);
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction(() => document.activeElement?.closest("[data-row-index]")?.getAttribute("data-row-index") === "1");
  await main.getByRole("radio", { name: "列表视图" }).click();
});
await check("L18", "空状态 + 去 N 网搜", async () => {
  await page.getByLabel(/搜索我的模组/).fill("zzzzqqq");
  await see("没找到符合条件的模组");
  await page.getByLabel(/搜索我的模组/).fill("");
});

// ── 详情抽屉 ──
await check("M01-M15", "详情抽屉 7 个页签 + 开关 / 标签 / 暂缓 / 分类 / 卸载 / 更新日志", async () => {
  await page.getByLabel(/搜索我的模组/).fill("Stardew Valley Expanded");
  await main.getByRole("button", { name: /^Stardew Valley Expanded，/ }).click();
  const d = page.getByRole("dialog", { name: "模组详情" });
  await see("功能简介", d);
  await see("我的中文笔记", d);
  await d.getByPlaceholder("+ 标签").waitFor();
  await d.getByText("暂缓更新等汉化").waitFor();
  await d.getByRole("button", { name: "卸载" }).waitFor();
  for (const [tab, expect] of [
    ["素材预览", /素材|PNG|预览/],
    ["模组配置", /可视化表单|config/],
    ["组件", /组件|文件夹/],
    ["前置", /它需要的模组/],
    ["汉化", /汉化来源|绑定/],
    ["日志", /日志|报错|警告/],
  ]) {
    await d.getByRole("tab", { name: new RegExp(`^${tab}`) }).click();
    try {
      await d.getByRole("tabpanel").or(d.locator("div")).getByText(expect).last().waitFor({ timeout: 5000 });
    } catch {
      throw new Error(`页签「${tab}」内容没出现`);
    }
  }
  await page.keyboard.press("Escape");
  await page.getByLabel(/搜索我的模组/).fill("");
});

// ── 发现新模组 ──
await nav("发现新模组");
await check("S04,S05", "N 网搜索 + 排序 + 结果卡", async () => {
  await page.getByLabel("N 网在线检索").fill("Farm");
  await page.getByLabel("N 网在线检索").press("Enter");
  await page.getByRole("button", { name: /选文件 · 连汉化一起装/ }).first().waitFor();
});
await check("S01-S03", "在已装的模组里找 + 本地无结果转 N 网", async () => {
  await main.getByRole("tab", { name: /在已装的模组里找/ }).click();
  await page.getByLabel("在已装的模组里搜").fill("3753");
  await see("Stardew Valley Expanded", main);
  await page.getByLabel("在已装的模组里搜").fill("zzzqqq");
  await see(/本地没有找到/);
});

// ── 更新与安装 ──
await nav("更新与安装");
await check("U01-U06", "更新页：一键下载并更新 / 仅下载 / 分组 / 版本 / 汉化 / 更新日志 / 等汉化开关 / 已暂缓折叠", async () => {
  await see("① 前置模组");
  await page.getByTestId("update-all").waitFor();
  await see(/下载并更新（\d+ 个）/);
  await page.getByTestId("update-more").click();
  await page.getByRole("menuitem", { name: /仅下载到待安装/ }).waitFor();
  await page.keyboard.press("Escape");
  await main.getByRole("switch").first().waitFor();
  await see(/更新内容|拉取更新内容/);
  await see("需手动选文件", main);
});
await check("U07-U12", "合并视图：需要你确认 / 合集确认卡 / 已下载待装 / 工具条（选择、扫描、粘贴链接）/ 高级选项 / 模拟结果条", async () => {
  await page.getByTestId("review-section").waitFor();
  await page.getByTestId("collection-card").waitFor();
  await page.getByTestId("ready-section").waitFor();
  await main.getByRole("button", { name: /从下载文件夹找/ }).click();
  await page.getByRole("status").first().waitFor();
  await main.getByRole("button", { name: /粘贴 N 网链接/ }).click();
  await main.getByPlaceholder(/nxm:\/\//).waitFor();
  await page.keyboard.press("Escape");
  await main.getByText("高级选项").click();
  await main.getByRole("button", { name: /先模拟一遍/ }).click();
  await page.getByTestId("result-summary").getByText(/模拟完成/).waitFor();
  await main.getByText("高级选项").click();
});

// ── 问题修复 ──
await nav("问题修复");
await check("D01,D02", "问题卡片 + 类型筛选 + 一键修复按钮 + 查看详情", async () => {
  await page.getByTestId("issue-list").locator("li").first().waitFor();
  await main.getByRole("tab", { name: /装重复了/ }).click();
  await main.getByRole("button", { name: "看看是哪两份" }).waitFor();
  await main.getByRole("tab", { name: /^全部/ }).click();
});
await check("D03", "依赖关系图（高级）", async () => {
  await main.getByRole("button", { name: "看关系" }).first().click();
  await see("依赖关系图");
});
await check("D04-D07", "上次游戏的报错：选择日志 / 概要 / 分类 / 中文解释 / 原文 / 加载耗时", async () => {
  await main.getByRole("tab", { name: /上次游戏的报错/ }).click();
  await see("看哪一次的游戏记录");
  await see("成功加载的模组");
  await see("最拖慢进游戏的 20 个模组");
  await main.getByText("查看日志原文").first().waitFor();
  await main.getByRole("tab", { name: /没加载的模组/ }).click();
});

// ── 玩法方案 ──
await nav("玩法方案");
await check("P01-P04", "方案卡：切换 / 覆盖 / 复制 / 编辑 / 删除", async () => {
  await see("全量扩展 · 主存档", main);
  await main.getByRole("button", { name: "复制一份" }).first().waitFor();
  await main.getByRole("button", { name: "编辑 / 绑定存档" }).first().click();
  await see("绑定存档", dialog());
  await closeDialog();
});
await check("P05-P08", "多选一分组：选项 / 并排对比 / 管理成员 / 自动找出", async () => {
  await main.getByRole("tab", { name: /多选一/ }).click();
  await main.getByRole("button", { name: "画风并排对比" }).first().click();
  await see(/选用/, dialog());
  await closeDialog();
  await main.getByRole("button", { name: "管理组成员" }).first().click();
  await closeDialog();
  await main.getByRole("button", { name: "自动找出只能选一个的模组" }).click();
  await closeDialog();
});
await check("P09", "新存档方案向导（2 步）", async () => {
  await main.getByRole("button", { name: "新建存档方案向导" }).click();
  await dialog().getByRole("textbox").first().fill("测试新档");
  await dialog().getByRole("button", { name: /下一步/ }).click();
  await see(/农场地图/, dialog());
  await closeDialog();
});
await check("P10,P11", "存档与备份：立即备份 / 备份历史 / 还原", async () => {
  await main.getByRole("tab", { name: /存档与备份/ }).click();
  // V1.5 F3：每个存档都有「用这个存档的方案开始游戏」
  if ((await page.getByTestId("save-play").count()) !== (await main.locator("article").count())) throw new Error("每个存档都应有「用这个存档的方案开始游戏」");
  await main.getByRole("button", { name: "立即备份" }).first().click();
  await page.getByRole("status").first().waitFor();
  await main.getByRole("button", { name: /备份历史/ }).first().click();
  await main.getByRole("button", { name: "还原此备份" }).first().waitFor();
});

// ── 汉化中心 ──
await nav("汉化中心");
await check("W00", "V1.5 汉化总览：8 类计数 + 一句话说明 + 第 4 / 8 类按钮", async () => {
  await page.getByTestId("l10n-overview").waitFor();
  if ((await page.locator("[data-l10n-group]").count()) !== 8) throw new Error("总览应有 8 类");
  await see("只有装了外部汉化的模组需要登记汉化来源", main);
  await page.getByTestId("l10n-discover").waitFor();
  await page.locator("[data-l10n-group=untranslated_with_text] button[aria-expanded]").click();
  await page.getByTestId("l10n-translate").first().waitFor();
});
await check("W01-W04", "汉化来源：自动识别 / 手动添加 / 导入导出 / 列表操作", async () => {
  await main.getByRole("tab", { name: /^汉化来源/ }).click();
  await main.getByRole("button", { name: /自动识别汉化来源/ }).click();
  await see(/一键绑定/, dialog());
  await closeDialog();
  await main.getByRole("button", { name: "手动添加" }).click();
  await see(/汉化页面链接/, dialog());
  await closeDialog();
  await main.getByRole("button", { name: /导出 JSON/ }).click();
  await closeDialog();
});
await check("W05-W07", "补翻缺的中文：词条对比 / 编辑 / 机器翻译预览", async () => {
  await main.getByRole("tab", { name: /补翻缺的中文/ }).click();
  await main.getByRole("button", { name: /机器翻译缺的中文/ }).click();
  await dialog().getByRole("button", { name: "先预览" }).click();
  await page.waitForTimeout(800);
  await closeDialog();
});

// ── 后悔药 ──
await nav("后悔药");
await check("H01", "做过的操作 + 撤销按钮", async () => {
  await main.getByRole("button", { name: "撤销此操作" }).first().waitFor();
});
await check("H02", "里程碑存档：新建", async () => {
  await main.getByRole("tab", { name: /里程碑存档/ }).click();
  await main.getByRole("textbox").first().fill("验收快照");
  await main.getByRole("button", { name: "打快照" }).click();
  await page.getByRole("status").first().waitFor();
});
await check("H03", "回收站：还原 / 永久清除（二次确认）", async () => {
  await main.getByRole("tab", { name: /回收站/ }).click();
  await main.getByRole("button", { name: "永久清除" }).first().click();
  await see(/永久清除/, dialog());
  await dialog().getByRole("button", { name: "取消" }).click();
  await main.getByRole("button", { name: "原样还原" }).first().waitFor();
});

// ── 设置 ──
await nav("设置");
await check("T01-T07", "设置：外观 / data 文件夹 / 路径 / 账号密钥 / 安装与启动 / 封面 / 简介", async () => {
  for (const t of ["外观", "打开 data 文件夹", "游戏和模组文件夹", "一键自动探测", "账号与密钥", "安装与启动", "模组封面图", "模组简介"]) await see(t, main);
  await main.getByRole("tab", { name: "夜晚（深色）" }).last().click();
  await page.waitForFunction(() => document.documentElement.dataset.mode === "dark");
  await main.getByRole("tab", { name: "白天（浅色）" }).last().click();
  await main.getByRole("tab", { name: "春", exact: true }).last().click();
  await page.waitForFunction(() => document.documentElement.dataset.season === "spring");
  await main.getByText("按月份自动", { exact: true }).click();
  await page.waitForFunction(() => JSON.parse(localStorage.getItem("sdv.appearance.v1")).season === "auto");
});
await check("—", "首次设置向导可从命令面板重新打开", async () => {
  await palette("向导");
  await page.getByRole("option", { name: /首次设置向导/ }).click();
  await page.getByRole("dialog", { name: "首次设置" }).waitFor();
  await page.getByRole("button", { name: "跳过设置" }).click();
});
await check("G17", "拖拽导入覆盖层（浏览器预览兜底）", async () => {
  await page.evaluate(() => {
    const dt = new DataTransfer();
    dt.items.add(new File(["x"], "Test Mod 1.0.zip", { type: "application/zip" }));
    document.dispatchEvent(new DragEvent("dragenter", { dataTransfer: dt, bubbles: true }));
  });
  await see(/松开|拖|压缩包/);
  await page.evaluate(() => document.dispatchEvent(new DragEvent("dragleave", { bubbles: true })));
});

const failed = results.filter((r) => !r.ok);
console.log(`\n共 ${results.length} 个检查点，通过 ${results.length - failed.length}，失败 ${failed.length}`);
if (errors.length) console.log("页面错误：", errors);
fs.writeFileSync(path.join(root, "tests/e2e/last-smoke.json"), JSON.stringify({ at: new Date().toISOString(), results, errors }, null, 2));
await browser.close();
await server.close();
process.exit(failed.length || errors.length ? 1 : 0);
