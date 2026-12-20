// 窄窗口 / 高缩放布局回归（浏览器 + 开发环境 IPC mock + 极端数据 fixture src/lib/mock-stress.ts）
// 用法：npm run e2e:layout
//   可选环境变量：
//     CHROME_PATH     指定 Chromium 可执行文件
//     SHOTS_DIR       有问题的场景截图（问题元素描红框）保存到这里；SHOTS_ALL=1 时每个场景都截
//     LAYOUT_QUICK=1  只跑 1000×720 @1.5 + 思源黑体一组（本地快速回归）
//     LAYOUT_ONLY     只跑名字包含该子串的场景，例如 LAYOUT_ONLY=汉化
//     LAYOUT_MATCH    只跑配置名匹配该正则的组，例如 LAYOUT_MATCH='^1280x720@1\.25'（配置名形如 1000x720@1.5-noto）
//     LAYOUT_JOBS     并行的浏览器上下文数（默认自适应：Windows 取 2，其他系统取 CPU 核数、最多 4）
//     E2E_FIRST_LOAD_MS  首次打开页面的超时（默认 60000；冷启动 Vite 要现编译，比平时的 8s 操作超时长得多）
// 矩阵：CSS 宽 1000 / 1100 / 1280 × 高 720 / 800 × deviceScaleFactor 1.25 / 1.5 × 中文字体 思源黑体 / 微软雅黑（系统字体）。
// 每组都把所有页面、页签、抽屉、弹窗、Popover、Toast、顶栏、收起侧栏的悬停提示过一遍，用 layout-audit.mjs 检查：
//   文字包围盒相交、truncate 是否真的省略、文字溢出单元格 / 被硬切、短标签被挤成两行、意外横向滚动条、提示框被裁切。
// 有任何问题退出码为 1；结果写到 tests/e2e/last-layout.json。
import { createServer } from "vite";
import { chromium } from "playwright-core";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { auditLayout } from "./layout-audit.mjs";

// fileURLToPath：Windows 上 URL.pathname 是 /C:/...，直接拼会变成 C:\C:\... 导致 ENOENT
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const shots = process.env.SHOTS_DIR;
if (shots) fs.mkdirSync(shots, { recursive: true });
const only = process.env.LAYOUT_ONLY;
const quick = !!process.env.LAYOUT_QUICK;
const cores = typeof os.availableParallelism === "function" ? os.availableParallelism() : os.cpus().length;
const autoJobs = process.platform === "win32" ? Math.min(2, cores) : Math.min(4, cores);
const jobs = Math.max(1, Number(process.env.LAYOUT_JOBS) || autoJobs);
const FIRST_LOAD_MS = Number(process.env.E2E_FIRST_LOAD_MS || 60000);

const WIDTHS = [1000, 1100, 1280];
const HEIGHTS = [720, 800];
const SCALES = [1.25, 1.5];
const FONTS = ["bundled", "system"];
const configs = [];
for (const width of WIDTHS) for (const height of HEIGHTS) for (const dsf of SCALES) for (const font of FONTS) configs.push({ width, height, dsf, font });
const tag = (c) => `${c.width}x${c.height}@${c.dsf}-${c.font === "bundled" ? "noto" : "yahei"}`;
const match = process.env.LAYOUT_MATCH ? new RegExp(process.env.LAYOUT_MATCH) : null;
const matrix = quick ? configs.filter((c) => c.width === 1000 && c.height === 720 && c.dsf === 1.5 && c.font === "bundled") : match ? configs.filter((c) => match.test(tag(c))) : configs;

// ── 场景 ──
// 每个场景从「首页、无弹层」开始，结束时由 reset() 关掉所有弹层。
const navBtn = (page, label) => page.getByRole("navigation", { name: "主导航" }).getByRole("button", { name: new RegExp(`^${label}`) }).first();
const nav = async (page, label) => {
  await navBtn(page, label).click();
  await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor();
};
const tab = (page, name, scope = page.locator("main")) => scope.getByRole("tab", { name: new RegExp(`^${name}`) }).first().click();
const dialog = (page) => page.getByRole("dialog").last();
const settle = (page, ms = 350) => page.waitForTimeout(ms);
const STRESS_MOD = "[CP]SuperLongModNameWithoutAnySpaces";
const mockCall = (page, cmd, payload) =>
  page.evaluate(
    async ([c, p]) => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      return mockInvoke(c, p);
    },
    [cmd, payload ?? {}],
  );

const scenes = [
  ["首页", async (p) => nav(p, "首页")],
  ["顶栏·方案下拉", async (p) => {
    await nav(p, "我的模组");
    await p.getByTitle("当前玩法方案：点击切换").click();
    await p.getByRole("menu", { name: "玩法方案" }).waitFor();
  }],
  ["顶栏·开始游戏选项", async (p) => {
    await nav(p, "我的模组");
    await p.getByRole("button", { name: "开始游戏的选项" }).click();
    await p.getByText("开玩前自动备份存档").first().waitFor();
  }],
  ["顶栏·Toast", async (p) => {
    await nav(p, "我的模组");
    await p.getByTitle("查询所有模组、汉化和 SMAPI 有没有新版本").click();
    await p.getByRole("status").filter({ hasText: /新版本|最新/ }).first().waitFor();
  }],
  ["命令面板", async (p) => {
    await p.keyboard.press("Control+k");
    await p.getByRole("combobox", { name: "搜索模组或功能" }).fill("HXW");
    await settle(p, 300);
  }],
  ["侧栏·收起·悬停提示", async (p) => {
    if (await p.getByRole("button", { name: "收起导航" }).count()) await p.getByRole("button", { name: "收起导航" }).click();
    await settle(p, 400);
    await navBtn(p, "汉化中心").hover();
    await p.getByRole("tooltip").filter({ hasText: "汉化中心" }).first().waitFor({ state: "visible" });
    await settle(p, 250);
  }, async (p) => {
    // 恢复：宽窗口默认展开
    await p.mouse.move(600, 400);
    if ((await p.evaluate(() => innerWidth)) >= 1100 && (await p.getByRole("button", { name: "展开导航" }).count())) await p.getByRole("button", { name: "展开导航" }).click();
  }, { noScroll: true }],
  ["侧栏·收起·键盘焦点提示", async (p) => {
    if (await p.getByRole("button", { name: "收起导航" }).count()) await p.getByRole("button", { name: "收起导航" }).click();
    await settle(p, 400);
    await navBtn(p, "首页").focus();
    await p.keyboard.press("Tab");
    await p.keyboard.press("Tab");
    await p.getByRole("tooltip").filter({ hasText: "角色图鉴" }).first().waitFor({ state: "visible" });
  }, async (p) => {
    if ((await p.evaluate(() => innerWidth)) >= 1100 && (await p.getByRole("button", { name: "展开导航" }).count())) await p.getByRole("button", { name: "展开导航" }).click();
  }, { noScroll: true }],
  ["我的模组·列表", async (p) => {
    await nav(p, "我的模组");
    await p.locator("main [data-row-index]").first().waitFor();
  }],
  ["我的模组·搜极端名", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("CP");
    await p.locator("main [data-row-index]").first().waitFor();
  }],
  ["我的模组·封面视图", async (p) => {
    await nav(p, "我的模组");
    await p.locator("main").getByRole("radio", { name: "封面视图" }).click();
    await p.getByLabel(/搜索我的模组/).fill("H&W");
    await p.locator("main [data-row-index]").first().waitFor();
  }, async (p) => {
    await p.getByLabel(/搜索我的模组/).fill("");
    await p.locator("main").getByRole("radio", { name: "列表视图" }).click();
  }],
  ["我的模组·分类筛选", async (p) => {
    await nav(p, "我的模组");
    await p.locator("main").getByRole("button", { name: /超长分类/ }).click();
    await p.locator("main [data-row-index]").first().waitFor();
  }, async (p) => {
    await p.locator("main").getByRole("button", { name: /^全部分类/ }).click();
  }],
  ["我的模组·整理工具菜单", async (p) => {
    await nav(p, "我的模组");
    await p.locator("main").getByRole("button", { name: /整理工具/ }).click();
    await p.getByRole("menuitem").first().waitFor();
  }],
  ["我的模组·批量栏", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("CP");
    await p.locator("main").getByText(/清除筛选（[\d,]+ 个结果）/).waitFor();
    const rows = p.locator("main [data-row-index]");
    await rows.nth(1).waitFor();
    // 行勾选框平时是透明的，只在悬停 / 键盘聚焦 / 已有选中时显示。按用户真实路径操作，不用 force 绕过可见性。
    const boxShown = (row) =>
      row.locator("input[type=checkbox]").evaluate((el) => ({
        opacity: getComputedStyle(el.parentElement).opacity,
        focused: document.activeElement === el,
        focusVisible: el.matches(":focus-visible"),
        outline: getComputedStyle(el).outlineStyle,
      }));
    // ① 键盘：从第 2 行的「查看详情」按钮 Shift+Tab 回到它的勾选框，必须看得见（不透明 + focus-visible 描边）
    const kbFocus = async (row) => {
      await row.locator("[data-row-focus]").focus();
      await p.keyboard.press("Shift+Tab");
      return boxShown(row);
    };
    const kb = await kbFocus(rows.nth(1));
    if (!kb.focused || kb.opacity !== "1" || !kb.focusVisible || kb.outline === "none") throw new Error(`键盘 Tab 到行勾选框时看不见：${JSON.stringify(kb)}`);
    // ② 鼠标：悬停第 1 行，勾选框淡入后再勾
    await p.mouse.move(2, 2);
    await rows.nth(0).hover();
    const hv = await boxShown(rows.nth(0));
    if (hv.opacity !== "1") throw new Error(`悬停行后勾选框仍不可见：${JSON.stringify(hv)}`);
    await rows.nth(0).locator("input[type=checkbox]").check();
    // ③ 键盘：再 Tab 回第 2 行的勾选框，空格勾上
    await kbFocus(rows.nth(1));
    await p.keyboard.press("Space");
    if (!(await rows.nth(1).locator("input[type=checkbox]").isChecked())) throw new Error("空格没有勾上第 2 行");
    await p.getByRole("toolbar", { name: "批量操作" }).waitFor();
  }, async (p) => {
    const bar = p.getByRole("toolbar", { name: "批量操作" });
    if (await bar.count()) await bar.getByRole("button", { name: "取消选择" }).click();
  }],
  ...["简介", "素材预览", "模组配置", "组件", "前置", "汉化", "日志"].map((t) => [
    `详情抽屉·${t}`,
    async (p) => {
      await nav(p, "我的模组");
      await p.getByLabel(/搜索我的模组/).fill("SuperLong");
      await p.locator("main").getByRole("button", { name: new RegExp(`^${STRESS_MOD.replace(/[[\]]/g, "\\$&")}`) }).first().click();
      const d = p.getByRole("dialog", { name: "模组详情" });
      await d.waitFor();
      await d.getByRole("tab", { name: new RegExp(`^${t}`) }).click();
      await settle(p, 500);
    },
  ]),
  ["详情抽屉·汉化名模组", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("Fisher Butcher");
    await p.locator("main").getByRole("button", { name: /^\[CP\] HXW Farmers Market/ }).first().click();
    const d = p.getByRole("dialog", { name: "模组详情" });
    await d.getByRole("tab", { name: /^汉化/ }).click();
    await settle(p, 400);
  }],
  ["角色图鉴·网格", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByTestId("npc-gallery").locator("[data-row-index]").first().waitFor();
  }],
  ["角色图鉴·被美化过+来源筛选", async (p) => {
    await nav(p, "角色图鉴");
    await p.locator("main").getByRole("tab", { name: /^被美化过/ }).click();
    await p.locator("main").getByRole("group", { name: "按来源模组筛选" }).getByRole("button").nth(2).click();
    await p.getByTestId("npc-gallery").locator("[data-row-index]").first().waitFor();
  }, async (p) => {
    await p.locator("main").getByRole("button", { name: /^清除筛选/ }).click();
  }],
  ["角色图鉴·极端名字+显示已停用", async (p) => {
    await nav(p, "角色图鉴");
    await p.locator("main").getByRole("switch", { name: "显示已停用模组" }).click();
    await p.getByLabel("搜索角色").fill("a");
    await p.getByTestId("npc-gallery").locator("[data-row-index]").first().waitFor();
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
    await p.locator("main").getByRole("switch", { name: "显示已停用模组" }).click();
  }],
  ["角色图鉴·剧情/幕后角色", async (p) => {
    await nav(p, "角色图鉴");
    await p.locator("main").getByRole("switch", { name: "显示剧情/幕后角色" }).click();
    await p.getByLabel("搜索角色").fill("RelicSpirit");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    await p.getByRole("dialog", { name: "角色详情" }).getByText("幕后角色", { exact: true }).waitFor();
    await settle(p, 400);
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
    await p.locator("main").getByRole("switch", { name: "显示剧情/幕后角色" }).click();
  }],
  ["角色图鉴·原版角色详情", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("Abigail");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    const d = p.getByRole("dialog", { name: "角色详情" });
    await d.getByTestId("npc-conflict").first().waitFor();
    // 技术详情也展开审一遍（里面是资源路径这类长串）
    await d.locator("details").evaluateAll((els) => els.forEach((e) => (e.open = true)));
    await settle(p, 400);
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  ["角色图鉴·模组新增角色详情（超长名）", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("SuperLong");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    await p.getByRole("dialog", { name: "角色详情" }).getByText("原版游戏里没有这个角色").waitFor();
    await settle(p, 400);
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  ["角色图鉴·超长中文名详情", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("超长中文");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    await p.getByRole("dialog", { name: "角色详情" }).getByTestId("npc-group-portrait").waitFor();
    await settle(p, 400);
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  ["角色图鉴·立绘灯箱", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("Haley");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    const d = p.getByRole("dialog", { name: "角色详情" });
    await d.getByRole("button", { name: "看全部表情" }).first().click();
    await p.getByTestId("lightbox-stage").waitFor();
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  ...[
    ["missing", "没安装"],
    ["disabled", "已停用"],
    ["update", "有新版"],
  ].map(([state, label]) => [`角色图鉴·换装状态条·${label}`, async (p) => {
    await mockCall(p, "mock_npc_look_state", { state });
    await nav(p, "首页");
    await nav(p, "角色图鉴");
    await p.locator(`[data-testid=npc-look-status][data-state=${state}]`).waitFor();
  }, async (p) => {
    await mockCall(p, "mock_npc_look_state", { state: "ready" });
  }]),
  ["角色图鉴·能换装筛选+角标", async (p) => {
    await nav(p, "首页");
    await nav(p, "角色图鉴");
    await p.locator("[data-testid=npc-look-status][data-state=ready]").waitFor();
    await p.locator("main").getByRole("tab", { name: /^能换装/ }).click();
    await p.getByTestId("npc-look-badge").first().waitFor();
  }, async (p) => {
    await p.locator("main").getByRole("button", { name: /^清除筛选/ }).click();
  }],
  ["角色图鉴·详情外观·整套", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("Abigail");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    const d = p.getByRole("dialog", { name: "角色详情" });
    await d.getByTestId("npc-look-sets").waitFor();
    await d.getByTestId("npc-look-section").scrollIntoViewIfNeeded();
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  ["角色图鉴·详情外观·分开选", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("Sophia");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    const d = p.getByRole("dialog", { name: "角色详情" });
    await d.getByTestId("npc-look-section").getByRole("tab", { name: "分开选" }).click();
    await d.getByTestId("npc-look-split").waitFor();
    await d.getByTestId("npc-look-section").scrollIntoViewIfNeeded();
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  // ── V1.5 P 节：Portraiture 高清立绘 ──
  ["V1.5·角色详情·高清立绘（分开选 + 读不了的文件）", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("Sophia");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    const d = p.getByRole("dialog", { name: "角色详情" });
    await d.getByTestId("npc-look-section").getByRole("tab", { name: "分开选" }).click();
    await d.getByTestId("npc-look-row-hd").waitFor();
    await d.getByTestId("npc-look-hd-warnings").locator("summary").click();
    await d.getByTestId("npc-look-row-hd").scrollIntoViewIfNeeded();
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  ["V1.5·角色详情·高清立绘（整套 + PortraiturePlus 提醒）", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByLabel("搜索角色").fill("Haley");
    await p.getByTestId("npc-gallery").locator("[data-row-focus]").first().click();
    const d = p.getByRole("dialog", { name: "角色详情" });
    await d.getByTestId("npc-look-section").getByRole("tab", { name: "整套换" }).click();
    await d.getByTestId("npc-look-row-hd").waitFor();
    await d.getByTestId("npc-look-row-hd").scrollIntoViewIfNeeded();
  }, async (p) => {
    await p.getByLabel("搜索角色").fill("");
  }],
  ["V1.5·角色图鉴·全员换成·高清立绘", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByTestId("npc-look-bulk").click();
    await p.getByTestId("npc-look-bulk-hd").first().scrollIntoViewIfNeeded();
  }],
  ["V1.5·角色图鉴·全员高清确认框", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByTestId("npc-look-bulk").click();
    await p.getByTestId("npc-look-bulk-hd").last().click();
    await p.getByTestId("npc-look-bulk-hd-dialog").waitFor();
  }],
  ["V1.5·更新与安装·Portraiture 立绘包", async (p) => {
    await nav(p, "更新与安装");
    const card = p.getByTestId("portraiture-pack-card");
    await card.waitFor();
    await card.getByTestId("portraiture-pack-reasons").locator("summary").click();
    for (const d of await card.locator("details").all()) if (!(await d.getAttribute("open"))) await d.locator("summary").click();
    await card.scrollIntoViewIfNeeded();
  }],
  ["角色图鉴·全员换成·选套", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByTestId("npc-look-bulk").click();
    await p.getByTestId("npc-look-bulk-list").waitFor();
  }],
  ["角色图鉴·全员换成·确认框", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByTestId("npc-look-bulk").click();
    await p.getByTestId("npc-look-bulk-list").getByRole("menuitem").filter({ hasText: "Seasonal Cute" }).first().click();
    await dialog(p).getByTestId("npc-look-bulk-counts").waitFor();
  }],
  ["角色图鉴·全部恢复默认确认框", async (p) => {
    await nav(p, "角色图鉴");
    await p.getByTestId("npc-look-reset-all").click();
    await p.getByRole("dialog", { name: "全部恢复默认？" }).waitFor();
  }],
  ["角色图鉴·失效选择提示", async (p) => {
    await nav(p, "角色图鉴");
    await mockCall(p, "set_npc_look_choice", { npc_id: "Wizard", kind: "both", option_id: "nexus:3753" });
    await mockCall(p, "set_npc_look_choice", { npc_id: "Alissa", kind: "both", option_id: "nexus:7286" });
    const keys = await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      const out = [];
      for (const id of ["7286", "3753"]) {
        const r = await mockInvoke("list_suites", { search: id });
        const hit = r.items.find((s) => s.nexus_mod_id === id);
        if (hit) out.push(hit.suite_key);
      }
      return out;
    });
    if (keys.length < 2) throw new Error("mock 里没找到里村 / SVE");
    await mockCall(p, "toggle_mods", { target_type: "suite", targets: keys, enable: false, dry_run: false, cascade_dependents: false });
    await p.getByTestId("npc-look-cleaned").waitFor();
    p.__lookKeys = keys;
  }, async (p) => {
    await mockCall(p, "toggle_mods", { target_type: "suite", targets: p.__lookKeys ?? [], enable: true, dry_run: false, cascade_dependents: false }).catch(() => undefined);
    if (await p.getByTestId("npc-look-cleaned").count()) await p.getByTestId("npc-look-cleaned").getByRole("button", { name: "知道了" }).click();
  }],
  ["发现新模组·N网结果", async (p) => {
    await nav(p, "发现新模组");
    await p.getByLabel("N 网在线检索").fill("Farm");
    await p.getByLabel("N 网在线检索").press("Enter");
    await p.getByRole("button", { name: /选文件 · 连汉化一起装/ }).first().waitFor();
  }],
  ["发现新模组·安装弹窗", async (p) => {
    await nav(p, "发现新模组");
    await p.getByLabel("N 网在线检索").fill("HXW");
    await p.getByLabel("N 网在线检索").press("Enter");
    await p.getByRole("button", { name: /选文件 · 连汉化一起装/ }).first().click();
    await dialog(p).getByRole("radiogroup", { name: "中文汉化" }).waitFor();
  }],
  ["发现新模组·已装里找", async (p) => {
    await nav(p, "发现新模组");
    await tab(p, "在已装的模组里找");
    await p.getByLabel("在已装的模组里搜").fill("CP");
    await settle(p, 400);
  }],
  ["更新与安装·合并视图", async (p) => {
    await nav(p, "更新与安装");
    await p.getByTestId("update-all").waitFor();
    await p.getByTestId("review-section").waitFor();
  }],
  ["更新与安装·仅下载菜单", async (p) => {
    await nav(p, "更新与安装");
    await p.waitForFunction(() => !document.querySelector("[data-testid=update-more]")?.disabled);
    await p.getByTestId("update-more").click();
    await p.getByRole("menuitem", { name: /仅下载到待安装/ }).waitFor();
  }, null, { noScroll: true }],
  ["更新与安装·高级选项", async (p) => {
    await nav(p, "更新与安装");
    await p.locator("main").getByText("高级选项").click();
    await p.locator("main").getByRole("button", { name: /先模拟一遍/ }).waitFor();
  }, async (p) => {
    if (await p.locator("main details[open]").filter({ hasText: "高级选项" }).count()) await p.locator("main").getByText("高级选项").click();
  }, { noScroll: true }],
  ["更新与安装·合集包确认卡", async (p) => {
    await nav(p, "更新与安装");
    const card = p.getByTestId("collection-card");
    for (const g of ["fresh", "better", "same", "absent"]) if (await card.getByTestId(`collection-group-${g}`).count()) await card.getByTestId(`collection-group-${g}`).locator("summary").click();
    await card.scrollIntoViewIfNeeded();
  }],
  ["更新与安装·一键更新结果条", async (p) => {
    await nav(p, "更新与安装");
    await p.waitForFunction(() => !document.querySelector("[data-testid=update-all]")?.disabled);
    await p.getByTestId("update-all").click();
    await p.getByTestId("result-bar").waitFor({ timeout: 90000 });
  }],
  ["更新与安装·措辞差异对比", async (p) => {
    // 会员账号：汉化会被直接装上，才会出现「新版措辞不同」
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      await mockInvoke("update_settings", { nexus_api_key: "premium-demo-key" });
    });
    await nav(p, "设置");
    await nav(p, "更新与安装");
    await p.waitForFunction(() => !document.querySelector("[data-testid=update-all]")?.disabled);
    await p.getByTestId("update-all").click();
    await p.getByTestId("wording-diff-note").waitFor({ timeout: 120000 });
    await p.getByTestId("wording-diff-note").getByRole("button", { name: "对比一下" }).click();
    await dialog(p).getByTestId("wording-diffs").waitFor();
  }, async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      await mockInvoke("update_settings", { nexus_api_key: "" });
    });
  }],
  ["问题修复·体检", async (p) => {
    await nav(p, "问题修复");
    await p.getByTestId("issue-list").locator("li").first().waitFor();
  }],
  ["问题修复·关系图", async (p) => {
    await nav(p, "问题修复");
    await p.locator("main").getByRole("button", { name: "看关系" }).first().click();
    await p.getByText("依赖关系图").first().waitFor();
  }],
  ["问题修复·上次报错", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "上次游戏的报错");
    await p.getByText("看哪一次的游戏记录").first().waitFor();
  }],
  ["问题修复·没加载的模组", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "上次游戏的报错");
    await tab(p, "没加载的模组");
    await settle(p);
  }],
  // ── V1.3：官方兼容状态 / 缺前置一键装 / 日志医生 ──
  ["我的模组·已损坏筛选", async (p) => {
    await nav(p, "我的模组");
    await p.getByTestId("filter-compat-problem").click();
    await p.locator("main [data-row-index]").first().waitFor();
  }, async (p) => {
    if (await p.getByTestId("filter-compat-problem").count()) {
      if ((await p.getByTestId("filter-compat-problem").getAttribute("aria-pressed")) === "true") await p.getByTestId("filter-compat-problem").click();
    }
  }],
  ["详情抽屉·非官方修复版说明", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("Better Junimos");
    await p.locator("main").getByRole("button", { name: /^Better Junimos/ }).first().click();
    await p.getByRole("dialog", { name: "模组详情" }).getByTestId("compat-panel").waitFor();
  }, async (p) => {
    await p.getByLabel(/搜索我的模组/).fill("");
  }],
  ["问题修复·兼容与缺前置面板", async (p) => {
    await nav(p, "问题修复");
    await p.getByTestId("prereq-list").locator("li").first().waitFor();
    await p.getByTestId("compat-summary").waitFor();
  }],
  ["问题修复·缺前置确认弹窗", async (p) => {
    await nav(p, "问题修复");
    await p.getByTestId("prereq-install-all").click();
    await dialog(p).getByTestId("prereq-install-list").waitFor();
  }],
  ["问题修复·免费账号按顺序打开", async (p) => {
    await nav(p, "问题修复");
    await p.getByTestId("prereq-install-all").click();
    await dialog(p).getByTestId("prereq-install-confirm").click();
    await dialog(p).getByTestId("prereq-install-result").waitFor();
  }],
  ["问题修复·日志诊断", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "上次游戏的报错");
    const issues = p.getByTestId("log-issues");
    await issues.getByTestId("log-issue").first().waitFor();
    if (await issues.getByRole("button", { name: /^展开全部/ }).count()) await issues.getByRole("button", { name: /^展开全部/ }).click();
  }],
  ["问题修复·分享日志确认", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "上次游戏的报错");
    await p.getByTestId("share-log").click();
    await dialog(p).getByText(/电脑用户名/).first().waitFor();
  }],
  ["问题修复·分享链接", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "上次游戏的报错");
    await p.getByTestId("share-log").click();
    await dialog(p).getByText("我知道上传后").click();
    await dialog(p).getByTestId("share-log-confirm").click();
    await p.getByTestId("share-log-url").waitFor();
  }],
  ["更新与安装·非官方修复版", async (p) => {
    await nav(p, "更新与安装");
    const row = p.locator("[data-queue-key]").filter({ hasText: "非官方修复版" }).first();
    await row.scrollIntoViewIfNeeded();
    await settle(p);
  }, null, { noScroll: true }],
  ["玩法方案·模组组合", async (p) => {
    await nav(p, "玩法方案");
    await p.locator("main").getByRole("button", { name: "复制一份" }).first().waitFor();
  }],
  ["玩法方案·编辑弹窗", async (p) => {
    await nav(p, "玩法方案");
    await p.locator("main").getByRole("button", { name: "编辑 / 绑定存档" }).first().click();
    await dialog(p).getByText("绑定存档").first().waitFor();
  }],
  ["玩法方案·多选一", async (p) => {
    await nav(p, "玩法方案");
    await tab(p, "多选一");
    await p.locator("main").getByRole("button", { name: "画风并排对比" }).first().waitFor();
  }],
  ["玩法方案·画风对比弹窗", async (p) => {
    await nav(p, "玩法方案");
    await tab(p, "多选一");
    await p.locator("main").getByRole("button", { name: "画风并排对比" }).first().click();
    await dialog(p).getByText(/选用/).first().waitFor();
  }],
  ["玩法方案·存档与备份", async (p) => {
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.locator("main").getByRole("button", { name: /备份历史/ }).first().click();
    await p.locator("main").getByRole("button", { name: "还原此备份" }).first().waitFor();
  }],
  ["玩法方案·新存档向导", async (p) => {
    await nav(p, "玩法方案");
    await p.locator("main").getByRole("button", { name: "新建存档方案向导" }).click();
    await dialog(p).getByRole("textbox").first().waitFor();
  }],
  ["汉化中心·汉化来源", async (p) => {
    await nav(p, "汉化中心");
    await tab(p, "汉化来源");
    await p.locator("main table tbody tr").first().waitFor();
  }],
  ["汉化中心·自动识别弹窗", async (p) => {
    await nav(p, "汉化中心");
    await tab(p, "汉化来源");
    await p.locator("main").getByRole("button", { name: /自动识别汉化来源/ }).click();
    await dialog(p).getByText(/一键绑定/).first().waitFor();
  }],
  ["汉化中心·手动添加弹窗", async (p) => {
    await nav(p, "汉化中心");
    await tab(p, "汉化来源");
    await p.locator("main").getByRole("button", { name: "手动添加" }).click();
    await dialog(p).getByText(/汉化页面链接/).first().waitFor();
  }],
  ["汉化中心·补翻", async (p) => {
    await nav(p, "汉化中心");
    await tab(p, "补翻缺的中文");
    await settle(p, 600);
  }],
  ["后悔药·做过的操作", async (p) => {
    await nav(p, "后悔药");
    await p.locator("main").getByRole("button", { name: "撤销此操作" }).first().waitFor();
  }],
  ["后悔药·里程碑", async (p) => {
    await nav(p, "后悔药");
    await tab(p, "里程碑存档");
    await settle(p);
  }],
  ["后悔药·回收站", async (p) => {
    await nav(p, "后悔药");
    await tab(p, "回收站");
    await p.locator("main").getByRole("button", { name: "原样还原" }).first().waitFor();
  }],
  // ── V1.4：一键更新结果条保留 / 闪退提示 / 闪退二分排查 ──
  ["更新与安装·结果条离开后仍在", async (p) => {
    await nav(p, "更新与安装");
    if (!(await p.getByTestId("result-bar").count())) {
      await p.waitForFunction(() => !document.querySelector("[data-testid=update-all]")?.disabled);
      await p.getByTestId("update-all").click();
      await p.getByTestId("result-bar").waitFor({ timeout: 90000 });
    }
    await nav(p, "首页");
    await nav(p, "更新与安装");
    await p.getByTestId("result-bar").waitFor();
  }],
  ["闪退提示弹窗", async (p) => {
    await nav(p, "我的模组");
    await p.evaluate(() => localStorage.setItem("sdv.mock.crash", "1"));
    await p.getByTitle(/^开始游戏/).click();
    await p.getByTestId("crash-dialog").waitFor({ timeout: 30000 });
  }],
  ["问题修复·闪退排查·开始前", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "闪退排查");
    await p.getByTestId("bisect-setup").waitFor();
    await p.getByTestId("bisect-estimate").waitFor();
  }],
  ["问题修复·闪退排查·每轮", async (p) => {
    await p.evaluate(() => localStorage.setItem("sdv.mock.savesChanged", "1"));
    await nav(p, "问题修复");
    await tab(p, "闪退排查");
    await p.getByTestId("bisect-start").click();
    await p.getByTestId("bisect-round").waitFor();
    await p.getByTestId("bisect-launch").click();
    await p.getByTestId("bisect-exit").waitFor({ timeout: 30000 });
    await p.getByTestId("bisect-saves-changed").waitFor();
  }, async (p) => {
    await p.evaluate(async () => {
      localStorage.removeItem("sdv.mock.savesChanged");
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      if (await mockInvoke("bisect_status")) await mockInvoke("bisect_finish", { mode: "restore" });
    });
  }],
  ["问题修复·闪退排查·结果页", async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      await mockInvoke("bisect_start", { symptom: "save_crash", scope: "all" });
      await mockInvoke("mock_bisect_autoplay", {});
    });
    await nav(p, "首页");
    await nav(p, "问题修复");
    await tab(p, "闪退排查");
    await p.getByTestId("bisect-result").waitFor();
    await p.getByTestId("bisect-suspect").waitFor();
  }, async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      if (await mockInvoke("bisect_status")) await mockInvoke("bisect_finish", { mode: "restore" });
    });
  }],
  ["问题修复·闪退排查·两半都正常", async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      await mockInvoke("bisect_start", { symptom: "other", scope: "all" });
      await mockInvoke("bisect_answer", { answer: "good" });
      await mockInvoke("bisect_answer", { answer: "good" });
    });
    await nav(p, "首页");
    await nav(p, "问题修复");
    await tab(p, "闪退排查");
    await p.getByTestId("bisect-result").waitFor();
  }, async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      if (await mockInvoke("bisect_status")) await mockInvoke("bisect_finish", { mode: "restore" });
    });
  }],
  ["问题修复·闪退排查·结束", async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      await mockInvoke("bisect_start", { symptom: "launch_crash", scope: "all" });
      await mockInvoke("mock_bisect_autoplay", {});
    });
    await nav(p, "首页");
    await nav(p, "问题修复");
    await tab(p, "闪退排查");
    await p.getByTestId("bisect-finish-keep").click();
    await p.getByTestId("bisect-finished").waitFor();
  }],
  ["问题修复·缺前置装好后可整批撤销", async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      await mockInvoke("update_settings", { nexus_api_key: "premium-demo-key" });
    });
    await nav(p, "设置");
    await nav(p, "问题修复");
    await tab(p, "模组体检");
    await p.getByTestId("prereq-install-all").click();
    await dialog(p).getByTestId("prereq-install-confirm").click();
    await dialog(p).getByTestId("prereq-undo-row").waitFor({ timeout: 30000 });
  }, async (p) => {
    await p.evaluate(async () => {
      const { mockInvoke } = await import("/src/lib/mock-backend.ts");
      await mockInvoke("update_settings", { nexus_api_key: "" });
    });
  }],
  // ── V1.5：存档安全提醒 / 版本变化拦截 / 从存档启动 / 汉化总览 / 嵌套停用 ──
  ["V1.5·首页·最近存档下拉", async (p) => {
    await nav(p, "首页");
    await p.getByTestId("home-play-saves").click();
    await p.getByRole("menu", { name: "最近的存档" }).getByRole("menuitem").first().waitFor();
  }, null, { noScroll: true }],
  ["V1.5·首页·存档和方案不一致提醒", async (p) => {
    await mockCall(p, "mock_v15_scenario", { mismatch: true });
    await nav(p, "首页");
    await p.getByTitle("查询所有模组、汉化和 SMAPI 有没有新版本").click();
    await p.getByTestId("mismatch-banner").waitFor();
    await p.getByRole("status").filter({ hasText: /新版本|最新/ }).first().waitFor();
    await p.locator("[role=status] button[aria-label=关闭]").first().click();
  }, async (p) => {
    await mockCall(p, "mock_v15_scenario", { mismatch: false });
  }],
  ["V1.5·确认框·停用会往存档里加东西", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("SuperLong");
    await p.locator("main").getByRole("switch", { name: /^停用 \[CP\]SuperLong/ }).first().click();
    await p.getByTestId("save-risk-dialog").waitFor();
  }],
  ["V1.5·确认框·卸载（没绑定存档时选一个）", async (p) => {
    await mockCall(p, "update_profile", { profile_id: "profile_full", bound_save_folder: "" });
    await nav(p, "我的模组");
    // 检查更新会刷新方案列表（当前方案的绑定变成「没绑定」）
    await p.getByTitle("查询所有模组、汉化和 SMAPI 有没有新版本").click();
    await p.getByRole("status").filter({ hasText: /新版本|最新/ }).first().waitFor();
    await p.locator("[role=status] button[aria-label=关闭]").first().click();
    await p.getByLabel(/搜索我的模组/).fill("SuperLong");
    await p.locator("main").getByRole("button", { name: new RegExp(`^${STRESS_MOD.replace(/[[\]]/g, "\\$&")}`) }).first().click();
    await p.getByRole("dialog", { name: "模组详情" }).getByRole("button", { name: "卸载" }).click();
    await p.getByTestId("save-risk-dialog").waitFor();
    await p.getByLabel("要备份的存档").waitFor();
  }, async (p) => {
    await mockCall(p, "update_profile", { profile_id: "profile_full", bound_save_folder: "Sunflower_352718935" });
  }],
  ["V1.5·确认框·切换方案（对话框提示）", async (p) => {
    await nav(p, "我的模组");
    await p.getByTitle("当前玩法方案：点击切换").click();
    await p.getByRole("menuitem", { name: /原版\+功能/ }).click();
    await p.getByTestId("switch-save-risk").waitFor();
  }],
  ["V1.5·确认框·切换方案风险", async (p) => {
    await nav(p, "我的模组");
    await p.getByTitle("当前玩法方案：点击切换").click();
    await p.getByRole("menuitem", { name: /原版\+功能/ }).click();
    await p.getByTestId("switch-save-risk").waitFor();
    await dialog(p).getByRole("button", { name: /应用切换/ }).click();
    await p.getByTestId("save-risk-dialog").waitFor();
  }],
  ["V1.5·确认框·多选一换选", async (p) => {
    await nav(p, "玩法方案");
    await tab(p, "多选一");
    await p.locator("main").getByRole("radio", { name: /Immersive Farm 2/ }).first().click();
    await p.getByTestId("save-risk-dialog").waitFor();
  }],
  ["V1.5·版本变化检查框", async (p) => {
    await mockCall(p, "mock_v15_scenario", { version_change: "game_only" });
    await nav(p, "我的模组");
    await p.getByTitle(/^开始游戏/).click();
    await p.getByTestId("version-change-dialog").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v15_scenario", { version_change: null });
  }],
  ["V1.5·版本变化检查框·读不出版本号", async (p) => {
    await mockCall(p, "mock_v15_scenario", { version_change: "unknown" });
    await nav(p, "我的模组");
    await p.getByTitle(/^开始游戏/).click();
    await p.getByTestId("version-change-dialog").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v15_scenario", { version_change: null });
  }],
  ["V1.5·从存档启动·多方案选择框", async (p) => {
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.locator("main article").first().getByTestId("save-play").click();
    await p.getByTestId("choose-profile-dialog").waitFor();
  }],
  ["V1.5·从存档启动·切换方案风险", async (p) => {
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.locator("main article").filter({ hasText: "溪谷农场" }).getByTestId("save-play").click();
    await p.getByTestId("save-risk-dialog").waitFor();
  }],
  ["V1.5·我的模组·会往存档里加东西筛选", async (p) => {
    await nav(p, "我的模组");
    await p.getByTestId("filter-adds-to-save").click();
    await p.locator("main [data-row-index]").first().waitFor();
  }, async (p) => {
    if ((await p.getByTestId("filter-adds-to-save").getAttribute("aria-pressed")) === "true") await p.getByTestId("filter-adds-to-save").click();
  }],
  ["V1.5·我的模组·随父模组停用", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("AHM Extra");
    await p.locator("main").getByText("随父模组停用").first().waitFor();
  }],
  ["V1.5·详情抽屉·随父模组停用", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("AHM Extra");
    await p.locator("main").getByRole("button", { name: /^AHM Extra Treats，/ }).click();
    await p.getByTestId("drawer-parent-disabled").waitFor();
    await p.getByRole("dialog", { name: "模组详情" }).getByRole("tab", { name: /^组件/ }).click();
    await settle(p, 300);
  }],
  ["V1.5·详情抽屉·会往存档里加东西", async (p) => {
    await nav(p, "我的模组");
    await p.getByLabel(/搜索我的模组/).fill("SuperLong");
    await p.locator("main").getByRole("button", { name: new RegExp(`^${STRESS_MOD.replace(/[[\]]/g, "\\$&")}`) }).first().click();
    await p.getByTestId("drawer-save-content").waitFor();
  }],
  ["V1.5·汉化中心·总览", async (p) => {
    await nav(p, "汉化中心");
    await p.getByTestId("l10n-overview").waitFor();
  }],
  ["V1.5·汉化中心·总览展开第 4、8 类", async (p) => {
    await nav(p, "汉化中心");
    await p.getByTestId("l10n-overview").waitFor();
    await p.locator("[data-l10n-group=overlay_unpaired] button[aria-expanded]").click();
    await p.locator("[data-l10n-group=untranslated_with_text] button[aria-expanded]").click();
    await p.getByTestId("l10n-no-i18n-note").waitFor();
  }],
  ["设置", async (p) => {
    await nav(p, "设置");
    await p.getByText("账号与密钥").first().waitFor();
  }],
  ["设置·滚到底", async (p) => {
    await nav(p, "设置");
    await p.getByText("模组简介").first().scrollIntoViewIfNeeded();
    await settle(p);
  }],
  // ── V1.6 S 节：管家自更新（每个场景结束都把自更新 mock 复位） ──
  ["S·更新说明弹窗", async (p) => {
    await nav(p, "首页");
    await p.getByTestId("app-update-pill").click();
    await p.getByTestId("app-update-notes").waitFor();
  }],
  ["S·下载进度", async (p) => {
    await mockCall(p, "mock_v16_app_update", { download_step_ms: 2500 });
    await nav(p, "首页");
    await p.getByTestId("app-update-pill").click();
    await p.getByTestId("app-update-download").click();
    await p.getByTestId("app-update-progress").getByText(/正在下载新版 [1-9]/).waitFor();
  }, async (p) => {
    await mockCall(p, "cancel_app_update_download");
    await p.waitForFunction(() => !document.querySelector("[data-testid=app-update-pill]")?.textContent?.includes("正在下载"), null, { timeout: 8000 });
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }],
  ["S·校验失败", async (p) => {
    await mockCall(p, "mock_v16_app_update", { error_mode: "checksum_mismatch", download_step_ms: 20 });
    await nav(p, "首页");
    await p.getByTestId("app-update-pill").click();
    await p.getByTestId("app-update-download").click();
    await p.getByTestId("app-update-error").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }],
  ["S·下载完成·游戏运行中", async (p) => {
    await mockCall(p, "mock_v16_app_update", { download_step_ms: 20 });
    await nav(p, "首页");
    await p.getByTestId("app-update-pill").click();
    await p.getByTestId("app-update-download").click();
    await p.getByTestId("app-update-ready").waitFor();
    await mockCall(p, "mock_v16_app_update", { game_running: true });
    await p.getByTestId("app-update-game-running").first().waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { game_running: false, reset: true });
  }],
  ["S·设置卡片·发现新版·不可写·连不上", async (p) => {
    await mockCall(p, "mock_v16_app_update", { exe_dir_writable: false, error_mode: "network_error" });
    await nav(p, "设置");
    const card = p.getByTestId("app-update-card");
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId("app-update-check").click();
    await card.getByTestId("app-update-error").waitFor();
    await card.getByTestId("app-update-readonly").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }],
  ["S·设置卡片·待重启·回退·游戏运行中", async (p) => {
    await mockCall(p, "mock_v16_app_update", { download_step_ms: 20 });
    await mockCall(p, "download_app_update", {});
    await mockCall(p, "apply_app_update");
    await mockCall(p, "mock_v16_app_update", { game_running: true });
    await nav(p, "设置");
    const card = p.getByTestId("app-update-card");
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId("app-update-pending").waitFor();
    await card.getByTestId("app-rollback").getByTestId("app-update-game-running").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { game_running: false, reset: true });
  }],
  ["S·设置卡片·已是最新·回到上一版确认框", async (p) => {
    await mockCall(p, "mock_v16_app_update", { download_step_ms: 20 });
    await mockCall(p, "download_app_update", {});
    await mockCall(p, "apply_app_update");
    await mockCall(p, "restart_app");
    await nav(p, "设置");
    const card = p.getByTestId("app-update-card");
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId("app-update-check").click();
    await card.getByTestId("app-update-latest").waitFor();
    await card.getByTestId("app-rollback-btn").click();
    await p.getByTestId("app-rollback-confirm").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }],
  // ── V1.6 S 节第四批：评审修复后的新错误码、回退后只能立即重启、排查中不能回退 ──
  ...["file_locked", "swap_broken_steps"].map((mode) => [`S·替换失败·${mode === "file_locked" ? "文件被杀软临时占用" : "程序只换了一半·手动改名"}`, async (p) => {
    await mockCall(p, "mock_v16_app_update", { download_step_ms: 20 });
    await mockCall(p, "download_app_update", {});
    await mockCall(p, "mock_v16_app_update", { error_mode: mode });
    await nav(p, "首页");
    await p.getByTestId("app-update-pill").click();
    await p.getByTestId("app-update-apply").click();
    await p.getByTestId("app-update-dialog").getByTestId("app-update-error").waitFor();
  }, async (p) => {
    if (mode === "swap_broken_steps") {
      // 严重错误会保留到重启，单独重置 mock 后端无法清除前端手动修复提示。
      await p.reload({ timeout: FIRST_LOAD_MS });
      await p.addStyleTag({ content: NO_MOTION });
      await p.getByTestId("app-update-pill").waitFor();
      return;
    }
    await p.keyboard.press("Escape");
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }]),
  ["S·重启失败·当前管家还开着", async (p) => {
    await mockCall(p, "mock_v16_app_update", { download_step_ms: 20 });
    await mockCall(p, "download_app_update", {});
    await nav(p, "首页");
    await p.getByTestId("app-update-pill").click();
    // 「替换并重启」：替换成功、重启那一步失败
    await mockCall(p, "mock_v16_app_update", { error_mode: "restart_failed" });
    await p.getByTestId("app-update-apply").click();
    await p.getByTestId("app-update-dialog").getByTestId("app-update-error").waitFor();
  }, async (p) => {
    await p.keyboard.press("Escape");
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }],
  ["S·设置卡片·排查中不能回退", async (p) => {
    await mockCall(p, "mock_v16_app_update", { can_rollback: true, rollback_version: "1.5.0", bisect_active: true });
    await nav(p, "首页");
    await nav(p, "设置");
    const card = p.getByTestId("app-update-card");
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId("app-rollback-bisect").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { reset: true, bisect_active: null });
  }],
  // 界面状态还没刷新、后端先拒绝（mock 的 rollback_bisect 只让回退失败，不改 status）
  ["S·设置卡片·回退被拒·正在闪退排查", async (p) => {
    await mockCall(p, "mock_v16_app_update", { can_rollback: true, rollback_version: "1.5.0", error_mode: "rollback_bisect" });
    await nav(p, "首页");
    await nav(p, "设置");
    const card = p.getByTestId("app-update-card");
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId("app-rollback-btn").click();
    await p.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
    await card.getByTestId("app-update-error").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { reset: true, bisect_active: null });
  }],
  ["S·设置卡片·回退失败·救援副本", async (p) => {
    await mockCall(p, "mock_v16_app_update", { can_rollback: true, rollback_version: "1.5.0", error_mode: "rollback_rescue" });
    await nav(p, "首页");
    await nav(p, "设置");
    const card = p.getByTestId("app-update-card");
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId("app-rollback-btn").click();
    await p.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
    await card.getByTestId("app-update-guard-dir").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }],
  ["S·回退成功·只能立即重启", async (p) => {
    await mockCall(p, "mock_v16_app_update", { can_rollback: true, rollback_version: "1.5.0" });
    await nav(p, "首页");
    await nav(p, "设置");
    const card = p.getByTestId("app-update-card");
    await card.scrollIntoViewIfNeeded();
    await card.getByTestId("app-rollback-btn").click();
    await p.getByRole("dialog").getByRole("button", { name: "回到上一版" }).click();
    await p.getByRole("dialog", { name: "需要立即重启管家" }).waitFor();
  }, async (p) => {
    const d = p.getByRole("dialog", { name: "需要立即重启管家" });
    await d.getByTestId("app-update-restart").click();
    await d.waitFor({ state: "detached" });
    await mockCall(p, "mock_v16_app_update", { reset: true });
  }],
  // ── V1.6 R 节：进存档保护 ──
  ["R·存档与保护", async (p) => {
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-line").first().waitFor();
  }],
  ["R·存档与保护·内置模组低版本·排查中·还没检查", async (p) => {
    await mockCall(p, "mock_v16_save_guard", { builtin_version: "1.1.0", bisect_active: true, unscanned: true, scan_ms: 120000 });
    await nav(p, "首页");
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-builtin").waitFor();
    await p.getByTestId("save-guard-bisect").waitFor();
    await p.locator("[data-testid=save-guard-line][data-status=unscanned]").first().waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_save_guard", { builtin_version: "1.2.1", bisect_active: null, unscanned: false, scan_ms: 1500, not_ready: null });
  }],
  ["R·存档与保护·没就绪·清单损坏", async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: "manifest_broken" });
    await nav(p, "首页");
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-not-ready").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: null });
  }],
  ["R·存档与保护·没就绪·开关关闭", async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: "switch_off" });
    await nav(p, "首页");
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-not-ready").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: null });
  }],
  ["R·存档与保护·没就绪·程序文件缺失", async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: "dll_missing" });
    await nav(p, "首页");
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-not-ready").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: null });
  }],
  ["R·存档与保护·程序文件补回失败", async (p) => {
    await mockCall(p, "mock_v16_save_guard", { builtin_version: "1.3.0", not_ready: "dll_missing" });
    await nav(p, "首页");
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-repair").click();
    await p.getByTestId("save-guard-repair-error").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_save_guard", { builtin_version: "1.2.1", not_ready: null });
  }],
  ["R·存档与保护·去打开保护开关·设置页", async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: "switch_off" });
    await nav(p, "首页");
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-open-settings").click();
    await p.getByRole("dialog", { name: "模组详情" }).getByRole("switch", { name: /读档时检查缺失模组与方案绑定/ }).waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_save_guard", { not_ready: null });
  }],
  ["R·存档详情", async (p) => {
    await nav(p, "首页");
    await nav(p, "玩法方案");
    await tab(p, "存档与备份");
    await p.getByTestId("save-guard-open").first().click();
    await p.getByTestId("save-guard-detail").locator("[data-used-mod]").first().waitFor();
  }],
  // ── V1.6 Q 节：启动体检 ──
  ["Q·启动体检", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "启动体检");
    await p.getByTestId("boot-stages").waitFor();
    await p.getByTestId("boot-music").waitFor();
  }],
  ["Q·启动体检·停用 SinZ 确认框", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "启动体检");
    await p.getByTestId("sinz-disable").click();
    await p.getByTestId("sinz-confirm").waitFor();
  }],
  ["Q·启动体检·音乐需刷新·旧手工包·游戏运行中", async (p) => {
    await mockCall(p, "mock_v16_boot", { music_status: "outdated", notes_zh: ["检测到旧版手工包「Streamed Vorbis Music Optimizer」，启用后由管家接管"] });
    await mockCall(p, "mock_v16_launch_state", { phase: "loading" });
    await nav(p, "首页");
    await nav(p, "问题修复");
    await tab(p, "启动体检");
    await p.getByTestId("music-note").waitFor();
    await p.getByTestId("music-game-running").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_launch_state", { phase: "exited" });
    await mockCall(p, "mock_v16_boot", { music_status: "not_applied", notes_zh: [] });
  }],
  ["Q·启动体检·某次启动详情", async (p) => {
    await nav(p, "问题修复");
    await tab(p, "启动体检");
    await p.getByTestId("boot-history").locator("[data-run]").first().click();
    await p.getByTestId("boot-run-detail").locator("[data-stage]").first().waitFor();
  }],
  ["Q·首页加载卡片·加载中", async (p) => {
    await mockCall(p, "mock_v16_launch_state", { phase: "loading" });
    await nav(p, "首页");
    await p.getByTestId("home-launch-elapsed").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_launch_state", { phase: "exited" });
  }],
  ["Q·首页加载卡片·到标题画面", async (p) => {
    await mockCall(p, "mock_v16_launch_state", { phase: "ready" });
    await nav(p, "首页");
    await p.getByTestId("home-launch-took").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_launch_state", { phase: "exited" });
  }],
  ["Q·首页加载卡片·超过 10 分钟停止计时", async (p) => {
    await mockCall(p, "mock_v16_launch_state", { phase: "loading" });
    await mockCall(p, "mock_v16_launch_state", { phase: "timeout" });
    await nav(p, "首页");
    await p.getByTestId("home-launch-timeout").waitFor();
    await p.getByTestId("status-game").waitFor();
  }, async (p) => {
    await mockCall(p, "mock_v16_launch_state", { phase: "exited" });
  }],
  ["按键速查弹窗", async (p) => {
    await p.keyboard.press("Control+k");
    await p.getByRole("combobox", { name: "搜索模组或功能" }).fill("按键");
    await settle(p, 200);
    await p.keyboard.press("Enter");
    await dialog(p).getByText("总快捷键数").first().waitFor();
  }],
].filter(([name]) => !only || name.includes(only));

// ── 运行 ──
const server = await createServer({ root, logLevel: "error", server: { port: 0, host: "127.0.0.1", strictPort: false } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined });

const NO_MOTION = `*,*::before,*::after{animation-duration:0s!important;animation-delay:0s!important;transition-duration:0s!important;transition-delay:0s!important;caret-color:transparent!important}`;

// 当前最上层（弹窗 / 抽屉，没有就是 main）里最大的纵向滚动区域：一屏一屏往下滚，每屏都审计一次
const SCROLLER = `(() => {
  const layers = [...document.querySelectorAll("[role=dialog]")];
  const root = layers.length ? layers[layers.length - 1] : document.querySelector("main");
  if (!root) return null;
  let best = null;
  for (const el of [root, ...root.querySelectorAll("*")]) {
    const s = getComputedStyle(el);
    if (!/auto|scroll/.test(s.overflowY) || el.clientHeight < 80 || el.scrollHeight <= el.clientHeight + 24) continue;
    if (!best || el.clientHeight * el.clientWidth > best.clientHeight * best.clientWidth) best = el;
  }
  return best;
})()`;
async function scrollTo(page, y) {
  await page.evaluate(`(() => { const el = ${SCROLLER}; if (el) el.scrollTop = ${y}; })()`);
  await page.waitForTimeout(120);
}
async function auditScrolled(page, noScroll = false) {
  const seen = new Map();
  const warns = new Map();
  let texts = 0;
  let at = null;
  // 提示框等「一滚动就收起」的场景只审计当前屏
  const max = noScroll ? null : await page.evaluate(`(() => { const el = ${SCROLLER}; return el ? { h: el.scrollHeight, c: el.clientHeight } : null; })()`);
  const steps = max ? Math.min(6, Math.ceil((max.h - max.c) / (max.c * 0.8))) : 0;
  for (let i = 0; i <= steps; i++) {
    const y = max ? Math.min(max.h - max.c, Math.round(i * max.c * 0.8)) : 0;
    if (i > 0) await scrollTo(page, y);
    const r = await page.evaluate(auditLayout);
    await page.evaluate(() => document.querySelectorAll("[data-li]").forEach((el) => el.removeAttribute("data-li")));
    texts += r.counts.texts;
    for (const x of r.issues) {
      const k = `${x.kind}|${x.where}`;
      if (!seen.has(k)) {
        seen.set(k, x);
        if (at == null) at = y;
      }
    }
    for (const x of r.warns) warns.set(`${x.kind}|${x.where}`, x);
  }
  if (steps) await scrollTo(page, 0);
  return { issues: [...seen.values()], warns: [...warns.values()], texts, at };
}

async function reset(page) {
  for (let i = 0; i < 4; i++) {
    const open = await page.evaluate(() => !!document.querySelector("[role=dialog], [role=menu], [role=listbox], [data-popover]"));
    if (!open) break;
    await page.keyboard.press("Escape");
    await page.waitForTimeout(80);
  }
  await page.mouse.move(2, 2);
}

async function runConfig(cfg) {
  const ctx = await browser.newContext({
    viewport: { width: cfg.width, height: cfg.height },
    deviceScaleFactor: cfg.dsf,
    locale: "zh-CN",
    timezoneId: "Asia/Shanghai",
  });
  await ctx.addInitScript((font) => {
    localStorage.setItem("sdv.onboarded.v1", "x");
    localStorage.setItem("sdv.mock.stress", "1");
    localStorage.setItem("sdv.appearance.v1", JSON.stringify({ mode: "light", season: "spring", cjkFont: font }));
  }, cfg.font);
  const page = await ctx.newPage();
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(url, { timeout: FIRST_LOAD_MS });
  await page.addStyleTag({ content: NO_MOTION });
  await page.locator("main").getByRole("heading", { level: 1 }).first().waitFor({ timeout: FIRST_LOAD_MS });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(600);
  const out = [];
  for (const [name, setup, teardown, opt = {}] of scenes) {
    const rec = { scene: name, issues: [], warns: [] };
    try {
      await setup(page);
      await page.evaluate(() => document.fonts.ready);
      await settle(page, 250);
      const r = await auditScrolled(page, opt.noScroll);
      rec.issues = r.issues;
      rec.warns = r.warns;
      rec.texts = r.texts;
      if (shots && (rec.issues.length || process.env.SHOTS_ALL)) {
        if (r.at) await scrollTo(page, r.at);
        await page.evaluate(auditLayout);
        await page.evaluate(() => {
          const box = document.createElement("div");
          box.id = "__layout_marks";
          box.style.cssText = "position:fixed;inset:0;pointer-events:none;z-index:2147483647";
          document.body.appendChild(box);
          for (const el of document.querySelectorAll("[data-li]")) {
            const r = el.getBoundingClientRect();
            const m = document.createElement("div");
            m.style.cssText = `position:fixed;left:${r.left - 1}px;top:${r.top - 1}px;width:${r.width + 2}px;height:${r.height + 2}px;outline:2px solid #ff2d55;border-radius:3px`;
            box.appendChild(m);
          }
        });
        const file = path.join(shots, `${tag(cfg)}-${name.replace(/[^\p{L}\p{N}-]+/gu, "_")}.png`);
        await page.screenshot({ path: file });
        await page.evaluate(() => {
          document.getElementById("__layout_marks")?.remove();
          for (const el of document.querySelectorAll("[data-li]")) el.removeAttribute("data-li");
        });
        if (r.at) await scrollTo(page, 0);
        rec.shot = path.relative(root, file);
      }
    } catch (e) {
      rec.issues.push({ kind: "scene-error", where: name, extra: String(e?.message ?? e).split("\n")[0] });
      if (shots) await page.screenshot({ path: path.join(shots, `${tag(cfg)}-ERROR-${name.replace(/[^\p{L}\p{N}-]+/gu, "_")}.png`) }).catch(() => {});
    }
    try {
      await reset(page);
      if (teardown) await teardown(page);
      await reset(page);
    } catch {
      await page.goto(url, { timeout: FIRST_LOAD_MS });
      await page.addStyleTag({ content: NO_MOTION });
      await page.waitForTimeout(800);
    }
    out.push(rec);
  }
  await ctx.close();
  return { cfg: tag(cfg), scenes: out, errors };
}

const t0 = Date.now();
// 预热：先用一个页面把 Vite 冷编译（依赖预构建 + 各模块首次转换）跑完，再并行开多组上下文，
// 否则几组同时首次 goto 会一起排队等编译，在 Windows 上很容易超时。
{
  const warm = await browser.newPage();
  await warm.goto(url, { timeout: FIRST_LOAD_MS });
  await warm.locator("main").first().waitFor({ timeout: FIRST_LOAD_MS });
  await warm.close();
}
console.log(`并发 ${jobs} 组（${process.env.LAYOUT_JOBS ? "LAYOUT_JOBS 指定" : `自适应：${process.platform}，${cores} 核`}）`);
const results = [];
const queue = [...matrix];
await Promise.all(
  Array.from({ length: Math.min(jobs, queue.length) }, async () => {
    while (queue.length) {
      const cfg = queue.shift();
      const r = await runConfig(cfg);
      const n = r.scenes.reduce((k, s) => k + s.issues.length, 0);
      console.log(`${n ? "✘" : "✔"} ${r.cfg}：${scenes.length} 个场景，${n} 处问题${r.errors.length ? `，页面错误 ${r.errors.length}` : ""}`);
      results.push(r);
    }
  }),
);

// 汇总：同一场景 + 类别 + 位置的问题合并，列出出现的配置
const agg = new Map();
const warnAgg = new Map();
for (const r of results)
  for (const s of r.scenes) {
    for (const i of s.issues) {
      const k = `${s.scene}｜${i.kind}｜${i.where}`;
      const v = agg.get(k) || { scene: s.scene, kind: i.kind, where: i.where, extra: i.extra, configs: [] };
      v.configs.push(r.cfg);
      agg.set(k, v);
    }
    for (const i of s.warns) {
      const k = `${s.scene}｜${i.kind}｜${i.where}`;
      const v = warnAgg.get(k) || { scene: s.scene, kind: i.kind, where: i.where, configs: [] };
      v.configs.push(r.cfg);
      warnAgg.set(k, v);
    }
  }
const issues = [...agg.values()];
const warns = [...warnAgg.values()];
const pageErrors = results.flatMap((r) => r.errors.map((e) => `${r.cfg}: ${e}`));
if (issues.length) {
  console.log("\n问题：");
  for (const i of issues) console.log(`  ✘ [${i.kind}] ${i.scene} · ${i.where}${i.extra ? ` · ${i.extra}` : ""}\n      ${i.configs.length}/${matrix.length} 组：${i.configs.slice(0, 4).join(", ")}${i.configs.length > 4 ? " …" : ""}`);
}
if (warns.length) {
  console.log(`\n提示（不算失败）${warns.length} 条：`);
  for (const i of warns.slice(0, 30)) console.log(`  · [${i.kind}] ${i.scene} · ${i.where}（${i.configs.length}/${matrix.length} 组）`);
}
if (pageErrors.length) console.log("\n页面错误：", pageErrors.slice(0, 10));
const total = results.reduce((k, r) => k + r.scenes.length, 0);
console.log(`\n共 ${matrix.length} 组配置 × ${scenes.length} 个场景 = ${total} 次检查，问题 ${issues.length} 类（${results.reduce((k, r) => k + r.scenes.reduce((m, s) => m + s.issues.length, 0), 0)} 处），提示 ${warns.length} 条，用时 ${Math.round((Date.now() - t0) / 1000)}s`);
fs.writeFileSync(path.join(root, "tests/e2e/last-layout.json"), JSON.stringify({ at: new Date().toISOString(), matrix: matrix.map(tag), scenes: scenes.map(([n]) => n), issues, warns, pageErrors, results }, null, 2));
await browser.close();
await server.close();
process.exit(issues.length || pageErrors.length ? 1 : 0);
