# 星露谷模组管家 · SDV Mod Manager

[![Version](https://img.shields.io/badge/version-1.6.1-2f6b4f)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4)](#下载与安装)
[![License: MIT](https://img.shields.io/badge/license-MIT-c98324)](LICENSE)

**给中文玩家用的《星露谷物语》模组管家：装模组、更新、配汉化、查报错，都在一个绿色免安装的小程序里完成。**

它直接管理你游戏目录里的 `Mods` 文件夹，不搬家、不改你的中文分类文件夹，几百个模组也能一眼看清哪些要更新、哪些缺前置、哪些会互相打架。

<p align="center">
  <img src="docs/screenshots/home/home.png" width="49%" alt="首页：能不能开玩、有几件事建议先处理">
  <img src="docs/screenshots/updates/one-click-update.png" width="49%" alt="更新与安装：一键下载并更新，结果条可撤销">
</p>
<p align="center">
  <img src="docs/screenshots/diagnostics/compat-and-prereqs.png" width="49%" alt="问题修复：SMAPI 兼容状态与缺前置一键装">
  <img src="docs/screenshots/npc-gallery/1000x720@1.5-1-图鉴网格.png" width="49%" alt="角色图鉴：每个 NPC 一张卡">
</p>

<sub>截图使用的是开发用的演示数据，模组名和数量都是虚构的。</sub>

---

## 目录

- [主要功能](#主要功能)
- [下载与安装](#下载与安装)
- [快速上手](#快速上手)
- [隐私与网络](#隐私与网络)
- [常见问题](#常见问题)
- [版本历史](#版本历史)
- [给工程师看的](#给工程师看的)：架构图、三个难点、测试数字
- [开发者](#开发者)
- [许可证](#许可证)
- [免责声明](#免责声明)
- [English summary](#english-summary)

---

## 主要功能

### 管好已经装的模组
- **启用 / 停用不搬家**：停用时只在模组文件夹名前加一个 `.`（这是 SMAPI 自己认的写法，例如 `.Clear Glasses`），启用时去掉。你按中文起的分类文件夹（如 `[1]前置`、`[2]美化`）原样保留。
- **停用前先提醒**：要停用的模组如果是别人的前置，会先列出会受影响的模组。
- **保护存档**：有些模组会往存档里加物品、地点、角色、农场类型等东西，停用后存档里用到它们的地方可能出问题。停用、卸载、切换方案、多选一换选之前，只要涉及这类模组，管家会先告诉你是哪几个、各加了什么，可以「先备份存档再停用」；「我的模组」里可以用「会往存档里加东西」筛出来，详情里也写着它加了什么。
- **随父模组停用**：嵌在别的模组文件夹里的子模组，父模组停用后它其实也不会被加载，管家会标成「随父模组停用」并算进停用数。
- **一目了然**：「我的模组」有列表和网格两种看法，带封面、中文简介、标签和笔记；可以按分类、启停、汉化状态、是否有更新、是否有问题筛选。按 Ctrl+K 可以随时搜模组、搜功能。
- **卸载进回收站**：卸载的模组先放进「后悔药」里的回收站，随时可以还原。
- **可视化改设置**：不进游戏也能改模组的 `config.json`，会尽量显示模组自带的中文设置名；改之前自动备份。

### 玩法方案
- 把一套模组组合存成「玩法方案」，比如「原版+美化」「全量扩展·主存档」，切换时只动有差别的模组。
- 「新建存档方案向导」帮你给新存档挑一套组合；方案可以和存档绑定。
- **从存档开始游戏**：在「存档与备份」里点存档卡上的「用这个存档的方案开始游戏」，或者在首页「开始游戏」旁边的下拉里选最近玩过的存档，管家会先换成这个存档绑定的方案、备份存档再启动。绑定了好几套方案时会让你选一套；用错了方案玩存档，首页会提醒你。

### 安装新模组
- **拖进来就能装**：把 `.zip` / `.7z` / `.rar` 拖到窗口上，自动拆掉多余的套娃文件夹、识别是本体还是汉化，再选放进哪个分类。
- **接管 N 网下载按钮**：在设置里打开后，在 N 网网页上点「Mod Manager Download」，压缩包会直接送进管家（`nxm://` 链接）。
- **发现新模组**：不用 API Key 也能在 N 网上搜模组，查看主文件和适配的中文汉化，本体和汉化可以一起下载。
- **Portraiture 立绘包**：没有模组清单、只有立绘图片的 Portraiture 高清立绘包也能认出来，写明装到哪、有哪些角色，你点确认后装进 Portraiture 的立绘文件夹。
- **合集汉化包确认卡**：装一个包含很多模组汉化的合集包时，先告诉你它是什么、会装到哪，按「建议更新 / 拿不准 / 已有更好的独立汉化 / 你没装」等分组让你勾选；也可以只把现有汉化标为已最新。

<p align="center">
  <img src="docs/screenshots/updates/collection-card.png" width="70%" alt="合集汉化包确认卡">
</p>

### 更新
- **一键「下载并更新」**：N 网会员（Premium）点一下，能确定的更新会下载并装好；拿不准的会停下来问你。装完顶部有结果条，可以查看详情或整批撤销。游戏开着时只下载不安装。
- **分级更新队列**：按「前置框架 → 大型扩展 → 普通模组 → 美化」排好顺序，本体和它的汉化成对显示。
- **暂缓**：暂时不想更新的模组可以暂缓（比如等汉化跟上），一键更新会跳过它们。
- **更新内容翻译**：从 N 网和 GitHub 拉取每个版本的更新说明，一键翻成中文。

### 汉化（本体 + 汉化双轨）
- **配对**：识别「本体模组」和「独立汉化包」的对应关系，本体更新后提醒汉化有没有跟上，两者可以一起更新。
- **合并而不是覆盖**：更新时默认「保留已有中文，只补新内容」。新版措辞不同的条目会列出来，你可以逐条或全部采用新版。
- **直改中文保护**：有些汉化是直接改在模组原文件里的。更新前会把新版和本地逐个文件比对，只有中文真的会被冲掉时才停下来让你确认，并说明是哪个文件。
- **汉化中心**：查看每个模组的汉化状态、编辑单条译文，也可以用你配置的翻译服务给缺翻译的词条补翻（会参考星露谷术语表）。
- **汉化总览**：汉化中心的「总览」把全部模组按中文情况分成 8 类（自带中文、本来就是中文、外部汉化已登记 / 没登记来源、独立汉化模组、直接改了中文、没有文字、有文字但没中文），每类都能展开看名单；没登记来源的可以一键自动识别，还缺中文的可以直接去补翻。
- **后悔药**：安装、更新、卸载、切换方案都会留下可撤销的记录（安装和更新前还会先备份旧文件），可以在「后悔药」里一步撤销；还能给汉化存「里程碑」快照。

### 兼容状态与问题修复
- **兼容状态**：检查更新时一并读取 [smapi.io](https://smapi.io/mods) 上 SMAPI 官方兼容列表，标出已损坏、已停更、有非官方修复版的模组，并用一句大白话说明。
- **缺前置一键装**：列出所有缺的前置（连前置的前置一起算），名字和下载地址来自 smapi.io。会员一键装上；免费账号按顺序打开 N 网文件页，点下载后自动接管。
- **日志医生**：读取上次游戏的 SMAPI 日志，把红字报错翻成「发生了什么 / 原因 / 怎么修」，并带「启用前置」「去更新」「停用其中一个」等按钮。也能检查重复安装、版本太旧等问题。
- **闪退识别**：从管家开始游戏后，游戏一关掉就自动判断是正常退出、你自己关掉的、闪退了还是没能启动；闪退时弹出提示，可以直接看日志医生或开始闪退排查。
- **闪退排查**：不知道是哪个模组弄崩的？「问题修复 → 闪退排查」每轮自动停掉一半模组，你启动游戏试一下、告诉管家还出不出问题，一轮轮缩小范围（450 个模组一般 10 轮左右）。前置和依赖它的模组总是一起开关；开始前自动备份存档，结束时一键恢复原样。
- **游戏更新后先检查**：Steam 自动更新了游戏、或者换了新版 SMAPI 之后，第一次从管家开始游戏前会先告诉你版本从几到几、哪些模组可能出问题，可以先备份全部存档再启动，或者先去检查更新。
- **分享日志**：要找人帮忙看报错时，一键把日志上传到 smapi.io 并拿到链接（上传前会问你，详见[隐私与网络](#隐私与网络)）。

<p align="center">
  <img src="docs/screenshots/diagnostics/log-doctor.png" width="70%" alt="日志医生：报错说人话，并给出修复按钮">
</p>

### 角色图鉴
- 每个 NPC 一张卡：原版角色和模组新增的角色都在，可以按来源、「被美化过」「有冲突」筛选，用中文名、英文名或拼音首字母搜索。
- 打开一个角色，能看到现在游戏里用的立绘（推测）和原版并排对比，以及所有改了它的立绘、外观、对话、日程、送礼喜好的模组；美化模组可以直接在这里启用或停用。
- 两个模组抢着替换同一张图时会标出冲突，并告诉你怎么选。
- **角色单独换美化**：装了好几套立绘 / 行走图美化时，可以给每个角色单独选用哪一套。默认立绘和行走图整套一起换，也可以分开选；还能一键「全员换成」某一套，或「全部恢复默认」。第一次用时在图鉴顶部点「安装内置模组」；游戏开着也能换，游戏里对着角色按 F6 也能切，两边的选择会同步、下次还记得。
- **高清立绘按角色选**：装了 Portraiture 高清立绘的角色，可以在「外观」里选「不用高清（显示普通立绘）」、某一套高清，或「跟随 Portraiture」；「全员换成…」也能整体换高清。需要把内置模组更新到 1.1.0（图鉴顶部会提示），游戏里对话时按 F6 也能切。
- 只在过场里出现的临时演员和幕后角色单独归在「剧情/幕后角色」分组里，默认不显示。

<p align="center">
  <img src="docs/screenshots/npc-gallery/npc-detail-yahei.png" width="70%" alt="角色详情：美化立绘并排对比，可以直接启停">
</p>

### 美化与互斥
- **互斥组**：农场地图、温室地图、UI 美化、人物立绘等同一时间只能用一个的模组，可以放进一个「互斥组」，在组里选一个就会自动停用其他（也可以全部停用回到原版）。管家能根据 Content Patcher 的改动自动建议分组。
- **美化预览**：直接预览模组里的 PNG 素材（立绘会自动裁出头像），还能把同一组里的几个美化模组并排比一比再决定用哪个。

### 启动加速与启动体检
- **启动体检**：「问题修复 → 启动体检」记下每次从管家开始游戏到真正出现标题画面用了多久，和上次比快了还是慢了、两次之间装删改了哪些模组；拆成 8 个阶段的耗时条，并列出能确定拖慢启动的模组。最多保留最近 50 次记录。
- **首页加载卡片说实话**：加载时显示现在在做哪一步、已经用了几秒；真正到了标题画面才显示「游戏已到标题画面」和「这次用时多少秒，比上次快 / 慢多少秒」。
- **音乐边播边读**：一键把大型音乐包里的长背景音乐改成边播边读，启动时不用先把整首歌解压进内存；不动音效和环境音，随时可以撤销。在一套约 450 个模组的库上测了 2 次，到标题画面从约 82 秒降到约 57 秒，内存少用约 500 MB；模组少的话省得也少。
- **体检建议**：发现 SinZational Speedy Solutions 和 Stardropium 的缓存冲突时，可以确认后一键停用 SinZ（「后悔药」里可撤销）；开了好几套界面美化时提醒你只留一套；游戏跑在核显上时告诉你怎么在 Windows 里设成高性能显卡（只给指引，不改系统设置）。

<p align="center">
  <img src="docs/screenshots/v16/boot-check.png" width="70%" alt="启动体检：最近一次启动用时、和上次比、8 个阶段耗时">
</p>

### 进存档保护
- 进存档时，如果这个存档用到的「会往存档里加东西」的模组没加载（停用了、删了、换错了方案），游戏里会先弹出提醒，可以选「返回标题画面（不存档）」，存档文件一点不动；选继续玩的话，睡觉前还会再提醒一次，选了继续玩并且存了档之后，这个存档就不会再为这几个模组提醒。
- 「玩法方案 → 存档与备份」里每个存档都写着用到几个这类模组、现在缺哪几个；点开能看到每个模组加了什么、开没开、缺了会怎样。
- 管家自带「模组管家·换装与存档保护」1.2.1，靠它在游戏里检查。存档页会显示保护是否生效。程序文件缺失时能一键补回，开关关着时能直接去设置里打开，清单损坏时可以重新生成。
- 闪退排查期间会暂停提醒和按存档方案启动，请从排查页开始游戏。

<p align="center">
  <img src="docs/screenshots/v16/save-guard.png" width="70%" alt="存档与备份：每个存档用到哪些会往存档里加东西的模组">
</p>

### 管家自更新
- 启动后自动检查有没有新版本（6 小时内最多一次，设置里可以关），有新版只在底部状态条提醒，不弹窗打断。
- 看过更新说明后点「立即更新」：下载完自动核对 SHA-256，「替换并重启」前自动备份当前程序和 `data\` 里的数据库、设置。
- 用着不顺手可以在「设置 → 关于管家与版本更新」里「回到上一版」（见[常见问题](#常见问题)）。

### 其他好用的小功能
- **快捷键雷达**：从各模组的 `config.json` 里找出快捷键，汇总成一张速查表，并标出已启用模组之间抢同一个键的冲突。
- **中文简介和翻译**：不用 API Key 就能批量拉取 N 网上的模组简介和封面，并翻成中文；搜索时可以用中文功能词找到英文模组。
- **存档备份**：可以设置每次从管家开始游戏前自动备份存档，也能手动备份、还原。
- **一键开始游戏**：从管家直接用 SMAPI 启动游戏，并显示加载进度。

---

## 下载与安装

1. 系统要求：**Windows 10 或 Windows 11（64 位）**。
2. 到 [GitHub Releases](https://github.com/Tisu769871669/sdv-mod-manager/releases) 下载最新版的 `SDV-Mod-Manager.exe`。
3. 给它单独建一个文件夹（例如 `D:\Tools\SDV-Mod-Manager\`），把 exe 放进去，双击运行即可，不需要安装。
   - 管家的所有数据（设置、数据库、备份、回收站、封面缓存等）都放在 **exe 旁边的 `data\` 文件夹**里。
   - 请不要放在 `C:\Program Files` 这类需要管理员权限才能写入的位置。
   - **升级**：1.6 起可以在管家里一键更新（「设置 → 关于管家与版本更新」，有新版时底部状态条也会提醒）。**从 1.5 或更早版本升到 1.6 这一次要手动下载**：用新版 exe 替换旧的即可，`data\` 文件夹保留不动。**换电脑**：把 exe 和 `data\` 一起拷过去。

**关于 WebView2**：管家的界面依赖微软的 WebView2 运行时（Edge 浏览器内核）。Windows 11 自带；Windows 10 一般已经随系统更新或 Edge 装好。单文件版本身不附带安装程序，如果双击后一直没有窗口弹出，请到微软官网安装 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)（选「常青版 Evergreen」）后再试。

**关于 .rar**：`.zip` 和 `.7z` 管家自己就能解压；`.rar` 需要电脑上装有 [7-Zip](https://www.7-zip.org/)，管家会自动找到它，也可以在设置里手动指定位置。

---

## 快速上手

1. **选游戏目录**：第一次打开时，管家会自动在常见的 Steam 位置找星露谷。找不到的话，手动选到游戏根目录（里面有 `Stardew Valley.exe` 的那个文件夹），`Mods` 和存档目录会一起识别出来。
2. **（可选）填 N 网 API Key**：在 N 网账号页面的 API Keys 里复制你的个人 Key，粘贴到引导页或「设置 → 账号与密钥」。不填也能用。
3. 点顶栏右侧的 **检查更新** 按钮（向下箭头图标），管家会扫一遍所有模组，告诉你哪些有新版、哪些有问题。

不同账号能做的事：

| | 不填 API Key | N 网免费账号 | N 网会员（Premium） |
| :-- | :--: | :--: | :--: |
| 管理、启停、拖拽安装本地压缩包 | ✓ | ✓ | ✓ |
| 检查更新、兼容状态、日志医生 | ✓ | ✓ | ✓ |
| 搜索 N 网、拉取简介和封面、找汉化 | ✓ | ✓ | ✓ |
| 在 N 网网页点下载，由管家接管安装 | — | ✓ | ✓ |
| 在管家里直接下载、一键下载并更新 | — | — | ✓ |

- 免费账号：N 网只允许会员通过 API 直接下载，所以免费账号需要在网页上点「Mod Manager Download」（先在设置里打开「在 N 网点「Mod Manager Download」时用本软件下载」），管家会接管并装进你选好的分类。缺前置、更新队列里的下载都会按这个方式引导你一个个打开。
- 会员账号：保存 Key 时管家会向 N 网确认账号类型，之后就能在管家里直接下载，用「下载并更新」一次装好。

---

## 隐私与网络

管家不收集任何统计数据。大部分联网都发生在你主动操作时（检查更新、搜索、下载、翻译、分享日志）；唯一的自动联网是检查管家自己的新版本：启动后会访问 `api.github.com/repos/Tisu769871669/sdv-mod-manager/releases/latest`，6 小时内最多一次，可以在「设置 → 关于管家与版本更新」里关掉；下载新版走 GitHub 的发布文件服务器。下面是代码里会访问的全部网站：

| 网站 | 什么时候 | 做什么 |
| :-- | :-- | :-- |
| **smapi.io**（`/api/v3.0/mods`） | 检查更新；打开「问题修复」页且有缺前置时 | 查模组最新版本、官方兼容状态、缺的前置是谁、去哪下载 |
| **smapi.io**（`/log`） | 只在你点「分享日志」并确认后 | 上传 SMAPI 日志，换回分享链接 |
| **N 网 API**（`api.nexusmods.com`） | 搜索、查文件、拉简介/封面/更新内容、找汉化、下载 | 公开查询不需要 Key；下载、校验账号、部分更新说明会带上你的 API Key |
| **N 网的图片和下载服务器** | 拉封面、下载压缩包 | 地址由 N 网 API 返回 |
| **GitHub**（`api.github.com`、`github.com` 及其下载服务器） | 检查和下载发布在 GitHub 上的模组、拉更新说明 | 可选填 GitHub Token 以提高查询次数上限 |
| **GitHub**（`api.github.com/repos/Tisu769871669/sdv-mod-manager/releases/latest` 和 GitHub 的发布文件服务器） | 启动后自动检查管家新版本（6 小时内最多一次，可在设置里关）；你点「检查管家更新」「立即更新」时 | 查管家有没有新版本、下载新版 `SDV-Mod-Manager.exe`；匿名访问，**不带**你填的 GitHub Token，也不带任何账号信息 |
| **MyMemory 翻译**（`api.mymemory.translated.net`） | 你点「翻译」且没有配置别的翻译服务时 | 免费机翻兜底，会发送要翻译的英文文本 |
| **你自己配置的 AI 翻译服务**（OpenAI 兼容接口，如 DeepSeek） | 你点「翻译」时 | 发送要翻译的文本；地址和 Key 由你填写 |
| **本机 Ollama**（默认 `http://127.0.0.1:11434`） | 你选用本机 AI 翻译时 | 只在你自己的电脑上 |

另外，打开 N 网页面、GitHub 发布页等链接时，是用你的系统浏览器打开的。

**API Key 和 Token 存在哪**
- N 网 API Key、GitHub Token、AI 翻译 Key 只保存在本机 exe 旁边的 `data\settings.json` 里，界面上不会显示明文，也不会上传到上面列表以外的地方：N 网 Key 只发给 N 网，GitHub Token 只发给 GitHub，AI 翻译 Key 只发给你填的那个地址。
- 这个文件是明文保存的，**不要把 `data\` 文件夹整个发给别人**。

**分享日志**
- 只有你点「分享日志」、勾选「我知道上传后，拿到链接的人都能看到这份日志」并点「确认上传」后才会上传，绝不自动上传。
- 日志会上传到 SMAPI 官方的 smapi.io，生成的是**公开链接**：拿到链接的人都能看到日志全文。按 smapi.io 的说明，日志会保存约 30 天（访问时可能续期，最长约 60 天）。
- 「上传前隐藏电脑用户名」**默认打开**，会把路径里的 `C:\Users\你的名字` 之类替换成 `<用户名>`。自己起的文件夹名（例如 `D:\小明的文档`）不会自动隐藏。

**除了 `data\`，管家还会碰哪些地方**
- 你的游戏 `Mods` 文件夹（这是它的本职工作），以及你要求备份或还原时的存档文件夹。
- 打开「接管 N 网下载按钮」时，会在当前用户的注册表里登记 `nxm://` 协议（`HKCU\Software\Classes\nxm`），关闭时删除。
- WebView2 运行时会在 `%LOCALAPPDATA%\fun.tisu8.sdv-mod-manager\` 下保存界面缓存（例如深浅色等小偏好）。

---

## 常见问题

**打开 exe 时 Windows 弹出「Windows 已保护你的电脑」，或者杀毒软件报毒？**
管家的 exe 没有做代码签名，所以 Windows SmartScreen 可能会拦一下：点「更多信息」，再点「仍要运行」即可。如果杀毒软件报毒，可以先核对文件是否完整、未被篡改：在 PowerShell 里运行 `Get-FileHash .\SDV-Mod-Manager.exe -Algorithm SHA256`，把结果和 [Release 页](https://github.com/Tisu769871669/sdv-mod-manager/releases) 上给出的 SHA256 对照，一致的话就是我们发布的原文件，可以在杀毒软件里把它加入信任。

**一键更新后还显示有模组要更新？**
先点一次「检查更新」刷新。剩下的通常是需要你自己处理的几类：标着「需要你确认」的（比如会覆盖直改的中文）、「需手动选文件」的汉化（点「去 N 网文件页」手动下载）、只有「非官方修复版」的模组（需要去修复版页面下载）、以及你暂缓了的模组。如果某个汉化其实已经是最新，可以在合集确认卡里选「保留现有汉化，只标为已最新」。

**更新被拦下，提示「会覆盖现有汉化」？**
说明这个模组的中文是直接写在原文件里的，新版会把这些中文冲掉，提示里会写出是哪些文件。你可以先不更新、等汉化作者跟进；或者勾选「我知道会丢掉现在的中文，仍然要装」。装之前都会自动备份，后悔了可以在「后悔药」里撤销。

**游戏开着的时候能更新吗？**
游戏或 SMAPI 运行时，管家不会改动 `Mods` 文件夹，也不会还原存档。一键更新会只下载不安装，退出游戏后在结果条上点一下就能装上。

**免费账号在 N 网点下载没反应？**
在「设置 → 安装与启动」里打开「在 N 网点「Mod Manager Download」时用本软件下载」。这个功能还需要你在设置里填好 N 网 API Key。

**装坏了 / 删错了怎么办？**
打开「后悔药」：安装、更新、卸载、切换方案都有记录，可以一步撤销；卸载的模组在回收站里可以还原。

**日志医生里什么都没有？**
它读的是 SMAPI 写的日志（`%AppData%\StardewValley\ErrorLogs\SMAPI-latest.txt`）。先用 SMAPI 启动一次游戏再来看。

**内置模组「模组管家·换装与存档保护」是什么？装在哪里？**
它是管家自带的一个小 SMAPI 模组（1.6 以前叫「模组管家·NPC 外观选择」），给角色换美化要靠它在游戏里换贴图，进存档保护也靠它在读档时检查。在「角色图鉴」顶部点「安装内置模组」后，它会装在 `Mods\SdvModManager.NpcLook` 文件夹里，随管家一起更新（有新版时图鉴顶部会出现「更新」按钮），不用去 N 网下载。

**给角色换美化会不会改我的存档？**
不会。它只在游戏里换立绘和行走图的贴图，不碰存档，也不会启用或停用别的模组。你选了哪一套记在它自己文件夹里的 `choices.json`，删掉或停用这个模组，游戏就回到原来的样子。

**怎么停用或卸载这个内置模组？**
在「角色图鉴」顶部的状态条上点「停用」，选好的外观会保留，以后点「启用」就能接着用；想彻底撤掉，就在「后悔药」里撤销当初那次安装。

**游戏里切换外观的快捷键（F6）怎么改？**
装了 Generic Mod Config Menu（GMCM）的话，在游戏的模组设置里找「模组管家·换装与存档保护」改；没装的话，改 `Mods\SdvModManager.NpcLook\config.json` 里的 `ToggleKey`。同一个地方的「立绘与行走图整套切换」（`LinkPortraitAndSprite`）关掉后，F6 会分开切立绘和行走图。

**不同存档用不同模组，开存档时会自动切吗？**
从管家开始游戏时会：在「玩法方案 → 存档与备份」里点存档卡上的「用这个存档的方案开始游戏」，或者用首页「开始游戏」旁边的最近存档下拉，管家会先换成这个存档绑定的方案再启动。直接在游戏标题画面里换存档时，管家不会自动切；这时如果用错了方案，游戏退出后首页会提醒你，可以切回存档绑定的方案，或者改成绑定你这次用的方案。

**汉化中心里那么多模组，都要登记汉化来源吗？**
不用。只有装了外部汉化（另外下载、覆盖进模组里的中文）的模组才需要登记，就是「汉化中心 → 总览」里的第 3、4 类；登记后模组更新时管家能提醒你把汉化一起装上。第 4 类是还没登记的，可以点「自动识别汉化来源」一键找。其他几类（作者自带中文、本来就是中文、没有文字等）都不用管。

**更新后想回到上一版？**
在「设置 → 关于管家与版本更新」里点「回到上一版」。管家会把程序换回升级前那一版，同时把整个管家数据库和设置都还原到升级前那一刻：升级之后新增或改动的后悔药记录、玩法方案、回收站记录、存档备份记录、标签和笔记、汉化配对、多选一分组、API Key 和其他设置，都会回到升级前的样子。`Mods` 文件夹和游戏存档本身不受影响。游戏开着时、闪退排查进行中都不能回退；回退完成后需要立即重启管家。只有通过管家自更新升级上来的才能回退；手动替换 exe 升级的，可以去 [Release 页](https://github.com/Tisu769871669/sdv-mod-manager/releases) 下载旧版替换。

**闪退排查会不会弄坏存档？**
开始排查前，管家会自动给每个存档备份一份。排查时每轮只需要进游戏看一眼、不要存档也不要睡觉过夜；如果存档在排查期间被改过，向导会提醒你，并可以一键恢复到排查前的备份。

---

## 版本历史

每个版本的完整改动见 [CHANGELOG.md](CHANGELOG.md)。

- **1.6.1**（2026-12-20）：存档页显示保护没生效的原因，能补回程序文件、打开保护开关或重建清单。加强备份校验和操作中断后的恢复。1.6.0 用户可在管家里一键更新。
- **1.6.0**（2026-12-18）：启动体检（8 个阶段耗时、和上次比、慢模组）与「音乐边播边读」加速；进存档保护，缺模组时游戏里先提醒、可以不存档返回标题；管家自更新，可回到上一版；整套换高清立绘和游戏里按 F6 规则统一。
- **1.5.0**（2026-12-17）：存档安全——停用会往存档里加东西的模组前、游戏或 SMAPI 更新后启动前先提醒，可以先备份存档；从存档启动，按存档绑定的方案切换模组；汉化中心新增「总览」；高清立绘（Portraiture）可以按角色选，还能认出纯图片的立绘包。
- **1.4.0**（2026-12-16）：给每个角色单独选美化，装一个内置模组，游戏里按 F6 也能切；闪退识别和闪退排查，每轮停一半模组，逐轮缩小范围。
- **1.3.1**（2026-12-16）：「会覆盖汉化」改为只在中文真的会丢时才拦，误拦大幅减少；角色图鉴新增「剧情/幕后角色」分组，并修复真 NPC 被误分进去的问题。
- **1.3.0**（与 1.3.1 一起上线，没有单独发布）：新增 SMAPI 兼容状态、缺前置一键装、日志医生规则库和分享日志；一键「下载并更新」、合集汉化确认卡、措辞差异对比；新增角色图鉴；多项写盘与数据安全修复。
- **1.2.x**（2026-12-15）：界面全面重做（新首页、命令面板、深浅色、内置思源黑体）；后端 28 项安全与可靠性修复；窄窗口和高缩放下的显示问题修复。
- **1.2.0**（2026-12-14）：批量拉取并翻译模组中文简介；更新队列里显示每个版本的更新内容并可一键翻译。
- **1.1.0**（2026-12-14）：美化素材预览与画风并排对比、模组简介页、快捷键雷达；本地 + N 网双模式搜索，本体和汉化一起下载。
- **1.0.x**（2026-12-14）：首个版本：模组管理、依赖检查与日志医生、玩法方案与存档备份、本体 + 汉化双轨更新与回滚；互斥组按 Content Patcher 改动精准识别。

---

## 给工程师看的

启停模组、换方案、还原存档，都要成批挪玩家的文件夹。难的不是界面，是**挪到一半出了事，不能丢东西**。想看细节，从 [docs/架构.md](docs/架构.md) 开始，10 分钟。

<p align="center">
  <img src="docs/架构图.svg" width="85%" alt="架构图：界面调用 Rust 后端，后端分目录日志、启动前核对、自更新三块，游戏里的 C# 模组只读一个 JSON 文件">
</p>

**三个最难的地方**

1. **搬到一半进程被杀，重开后文件夹和数据库对得上。** 启停、卸载、切方案、还原存档时，每次改名前先往 SQLite 记一条“准备把谁改成谁”；业务记录和“已提交”标记在同一个事务里。重开时没有“已提交”就倒着挪回去，有就不动。分不清谁对时不猜：两份都留，给出路径，拦住启动。[`move_journal.rs`](https://github.com/Tisu769871669/sdv-mod-manager/blob/c2c74bf/src-tauri/src/move_journal.rs#L299)
2. **启动前要知道模组有没有被别人动过。** 只看旧缓存要 2 ms，但外部新增的全漏掉；现在每次核对 JSON 和 DLL，23 ms。核对完才更新 `save-guard.json`，交给游戏进程里的 C# 模组在读档时比对。[`scanner.rs`](https://github.com/Tisu769871669/sdv-mod-manager/blob/c2c74bf/src-tauri/src/scanner.rs#L489)
3. **自更新要能整套退回去。** 程序、数据库、设置必须是同一代。审查时发现一个坑：备份损坏成空文件也能通过 SQLite 的 `integrity_check`，1.6.0 回退时会照用；1.6.1 已修。[`app_update.rs`](https://github.com/Tisu769871669/sdv-mod-manager/blob/c2c74bf/src-tauri/src/app_update.rs#L2085)

| 数字 | 在哪跑的 | 来源 |
| :-- | :-- | :-- |
| Rust 测试 342 通过，0 失败，19 跳过 | GitHub Actions，`windows-latest`，1.6.1 | [CI 记录](https://github.com/Tisu769871669/sdv-mod-manager/actions/runs/50615794292) |
| 强杀进程 26 次，重开后目录和数据库都对得上 | 25 次在 CI；真实跨盘的 1 次只在本机 | [`move_journal_tests.rs`](https://github.com/Tisu769871669/sdv-mod-manager/blob/c2c74bf/src-tauri/src/move_journal_tests.rs#L104) |
| C# 模组测试 63 通过 | 只在本机，CI 没有游戏本体会跳过 | [审查记录](docs/V160_BACKEND_AUDIT.md#首轮验收与边界) |
| 446 个模组启动前核对：没变化 23 ms，有新增 225 ms | 本机，调试版，合成的小模组，中位数 | [审查记录](docs/V160_BACKEND_AUDIT.md#446-个模组的启动前同步开销) |

**还没做到**：没试过真的断电。装模组走的是另一套更早的日志，没做过强杀测试。自更新正好在替换程序的一瞬间被杀，要手动把 `SDV-Mod-Manager.exe.old` 改回原名。更新包只核对 SHA-256，没有独立签名。

**怎么做出来的**：我定方向、定验收标准，代码由多个 AI 协作写成。1.6.0 之后做了三轮后端审查，修了的和没修的都记在 [审查记录](docs/V160_BACKEND_AUDIT.md) 里。

---

## 开发者

### 技术栈
- **后端**：Rust + [Tauri v2](https://tauri.app/)。`jwalk` + `rayon` 并发扫描、容错 JSONC 解析、SQLite（WAL）、`tokio` + `reqwest` 网络请求。
- **前端**：React 19 + TypeScript + Tailwind CSS v4，Vite 构建。
- **测试**：Rust 单元测试；Playwright（`playwright-core`）跑端到端流程、功能清单冒烟和多分辨率布局回归。

### 目录结构
```text
.
├── src/                    # 前端（React + TS）
│   ├── next/               # 外壳、首页、我的模组、命令面板、新手引导
│   ├── pages/              # 其余页面（更新与安装、问题修复、角色图鉴、汉化中心……）
│   ├── components/         # 抽屉、弹窗、更新流组件
│   └── lib/                # IPC 类型、Tauri 桥接、浏览器预览用的 mock 后端
├── src-tauri/              # 后端（Rust + Tauri v2）
│   └── src/                # 扫描、安装、更新流、汉化、兼容、前置、日志医生、NPC 图鉴等模块
├── tests/
│   ├── e2e/                # Playwright 脚本（flows / smoke / layout）
│   └── fixtures/           # 脱敏的模组样本、录制的 smapi.io / N 网响应、SMAPI 日志样本
├── smapi-mod/              # 管家自带的 SMAPI 模组「换装与存档保护」（C#，编译好的 dll 打包在 src-tauri/resources/npc-look/）
├── scripts/build-portable.ps1  # Windows 单文件打包脚本
└── docs/                   # 架构说明、IPC 契约、截图
```

- 架构导览（先看这篇）：[docs/架构.md](docs/架构.md)
- 架构设计：[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- 前后端 IPC 契约（131 个命令）：[docs/IPC_CONTRACT.md](docs/IPC_CONTRACT.md)

### 构建与测试
```bash
npm ci
npm run dev            # 浏览器里预览界面（自动使用 mock 后端和演示数据）
npm run tauri dev      # 以桌面应用运行（需要 Rust 工具链和 WebView2）
npm run build          # 类型检查 + 打包前端

cd src-tauri
cargo test             # Rust 单元测试
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

```powershell
# Windows 单文件便携版，产物为 dist-portable\SDV-Mod-Manager.exe（重复打包会保留 dist-portable\data\）
.\scripts\build-portable.ps1
```

端到端测试（需要本机有 Chromium，可用 `CHROME_PATH` 指定路径）：
```bash
npm run e2e            # 关键流程
npm run e2e:smoke      # 功能清单冒烟
npm run e2e:layout     # 多分辨率 / 缩放 / 字体的布局回归
```

- 开发模式下数据目录是仓库根目录的 `data/`，可以用环境变量 `SDV_MM_DATA_DIR` 改到别处。
- 有几个默认跳过（`#[ignore]`）的实机只读测试，需要设置 `SDV_REAL_DATA_DIR`（管家的 `data` 目录）和/或 `SDV_REAL_GAME_DIR`（游戏根目录）后用 `cargo test -- --ignored` 显式运行；没设置时会直接跳过。

欢迎提 Issue 和 PR。报告问题时请使用 [Bug 模板](.github/ISSUE_TEMPLATE/bug_report.md)，附上管家版本、操作步骤和 SMAPI 日志（或分享日志链接）。

---

## 许可证

本项目以 [MIT 许可证](LICENSE) 开源。

---

## 免责声明

本项目是玩家自制的非官方工具，与 ConcernedApe、Nexus Mods、SMAPI 均无关联，也未获得它们的认可或赞助。Stardew Valley 是 ConcernedApe 的商标。各模组的版权归其作者所有，请遵守各模组页面上的使用说明。

---

## English summary

**SDV Mod Manager** is a portable, single-file Windows (10/11) mod manager for *Stardew Valley*, built with Rust + Tauri v2 and designed mainly for Chinese-speaking players (the UI is in Simplified Chinese).

- Enables/disables mods with SMAPI's native `.` folder prefix, so your own category folders stay untouched; profiles, save backups, one-click SMAPI launch.
- Installs from drag-and-drop archives or `nxm://` links; Nexus Premium users get one-click "download and update" with undo.
- Tracks base mods and their separate Chinese translations as pairs, merges translation files instead of overwriting them, and warns before an update would wipe out Chinese text that was edited directly into a mod's files.
- Shows SMAPI compatibility status from smapi.io, installs missing prerequisites, explains SMAPI log errors in plain language, and can share logs via smapi.io (only after explicit confirmation, with usernames hidden by default).
- NPC gallery: one card per NPC with every mod that changes it, side-by-side portrait comparison and conflict hints.
- Boot check: per-launch time to the title screen split into 8 stages, compared with the previous launch; optional streamed background music to cut load time and memory.
- Save guard: when a save needs content mods that are not loaded, the bundled SMAPI mod warns in game and lets you return to title without saving.
- Self-update: checks GitHub for new releases (at most once every 6 hours, can be turned off), verifies SHA-256, replaces itself, and can roll back to the previous version.
- All app data lives in a `data/` folder next to the exe. Network access is limited to smapi.io, Nexus Mods, GitHub and the translation service you choose; the only automatic request is the self-update check against GitHub Releases; no telemetry.

Downloads: [GitHub Releases](https://github.com/Tisu769871669/sdv-mod-manager/releases). License: [MIT](LICENSE). Not affiliated with ConcernedApe, Nexus Mods or SMAPI.
