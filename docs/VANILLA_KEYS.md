# 原版数据表键清单（`vanilla_keys.json`）生成与更新指南

## 1. 背景与用途

在 V1.5 的 **F1 存档安全提醒**（`src-tauri/src/save_content.rs`）中，管家需要区分一个 Content Patcher 模组的 `EditData` 补丁是在**往存档数据表里新增条目**（停用后可能导致 Error Item、缺失地图或读档报错），还是**仅修改原版已有条目**（如美化贴图、数值平衡、汉化文本，停用后自动回退原版、不伤存档）。

《星露谷物语》1.6 原版包含大量纯英文字符串键（例如 `Data/Objects` 中的 `Carrot`、`MysticSyrup`、`Book_Artifact`，`Data/BigCraftables` 中的 `FishSmoker`、`Dehydrator`，`Data/Furniture` 中的 `AbigailPortrait`，`Data/Buildings` 中的 `Barn`，`Data/Locations` 中的 `Town`、`IslandSouth` 等），同时不少模组新增条目并未使用 `{{ModId}}` 前缀。因此不能靠“数字 = 原版、字符串 = 模组”猜测，而必须在编译期内置一份官方 `Content/Data/*.xnb` 的精确原版键清单。

- **清单路径**：`src-tauri/resources/vanilla_keys.json`（按表分行的 UTF-8 JSON，1.6.15 下共 **26 张表、2,562 个原版键**，约 **21.5 KiB**）。
- **内嵌方式**：在 `src-tauri/src/save_content.rs` 中通过 `include_str!("../resources/vanilla_keys.json")` 编译期打进便携单文件 `.exe`，运行时无需本机安装 `.NET` 或读取游戏 `.xnb`。

---

## 2. 覆盖的 26 张官方数据表

| 类别归属（`SaveContentEntry.category`） | 官方数据表（`Content/Data/*.xnb`） |
| :--- | :--- |
| `items`（物品） | `Data/Objects`、`Data/BigCraftables`、`Data/Weapons`、`Data/Tools`、`Data/Boots`、`Data/Hats`、`Data/Shirts`、`Data/Pants`、`Data/Furniture`、`Data/Trinkets`、`Data/Mannequins`、`Data/Fences`、`Data/FloorsAndPaths`、`Data/AdditionalWallpaperFlooring` |
| `crops`（作物或果树） | `Data/Crops`、`Data/FruitTrees`、`Data/WildTrees`、`Data/GiantCrops` |
| `buildings`（建筑） | `Data/Buildings` |
| `locations`（地点） | `Data/Locations` |
| `npcs`（角色，直接复用角色图鉴） | `Data/Characters` |
| `farms`（农场类型） | `Data/AdditionalFarms` |
| `other`（其他存档实体与辅助对照表） | `Data/FarmAnimals`、`Data/Pets`、`Data/Machines`、`Data/FishPondData` |

---

## 3. 游戏大版本更新后如何重新生成

当《星露谷物语》发布新版本（例如 `1.6.16` 或 `1.7`）并新增原版物品、作物、家具、地点或建筑时，只需在装有新版星露谷与 `.NET SDK`（6.0 / 8.0 / 9.0 均可）的 Windows 机器上，于仓库根目录执行：

```powershell
# 自动从 Steam 注册表与 libraryfolders.vdf 探测游戏目录并更新 src-tauri/resources/vanilla_keys.json
powershell -ExecutionPolicy Bypass -File scripts/export-vanilla-keys.ps1

# 若游戏位于自定义路径，可显式传入 -GamePath：
powershell -ExecutionPolicy Bypass -File scripts/export-vanilla-keys.ps1 -GamePath "D:\Steam\steamapps\common\Stardew Valley"
```

### 工作原理与验证步骤
1. **无头只读导出**：脚本在系统临时目录（`%TEMP%`）编译一个一次性无窗口控制台导出器，使用空 `IServiceProvider` 构造官方 `MonoGame.Framework.Content.ContentManager` **只读反序列化** `Content/Data/*.xnb`，对字典型资产提取 `IDictionary.Keys`、对列表型资产（如 `Data/AdditionalFarms`、`Data/AdditionalWallpaperFlooring`、`Data/FishPondData`）提取元素 `Id` 字段/属性，去重排序后按「每张表一行」覆写 `src-tauri/resources/vanilla_keys.json`，退出时自动删除临时目录，**绝不写入游戏目录、`Mods/` 或 `Saves/`**。
2. **审查与回归测试**：
   - 运行 `git diff src-tauri/resources/vanilla_keys.json` 逐表核对新版游戏增加的原版键；
   - 运行 `cargo test --manifest-path src-tauri/Cargo.toml` 验证编译与单测全绿后提交该文件即可。
