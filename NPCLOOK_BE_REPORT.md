# NPC 外观选择 · 管家后端（Rust）交付报告

- **分支**：`Tisu769871669/sdv-npclook-be`（基于 `main@3dfe864`）
- **职责范围**：管家 Rust 后端（`looks.json` / `choices.json` 生成与维护、内置 SMAPI 模组事务安装/更新/停用、扫描器内置标记与自动同步、7 个 IPC 命令）、IPC 契约文档、TS 类型、桥接封装与前端 Mock（未触碰 `smapi-mod/` 与前端页面 UI）。
- **契约补充落实**：已落实协调器补充要求——`set_npc_look_choice` 支持 `kind: "both"` 整套一起切（目标套在某类型缺失时该类型回退默认 `null`），`get_npc_look_summary` 与 `get_npc_look_candidates` 均返回按套合并后的 `sets: [{ id, name, has_portrait, has_sprite }]`，并保证每个 `Option` 内所有季节/室内外/海岛/节日变体归为一组、兜底变体仅使用本套贴图。

---

## 一、实现说明

### 1. 核心 `looks.json` 生成器与 XNB 增量缓存（`src-tauri/src/npc_look.rs`）
- **数据契约 v1 序列化模型（`camelCase`）**：`src-tauri/src/npc_look.rs:35-108`
  - `LooksFile` / `LooksNpcEntry` / `LooksSlot` / `LookOption` / `LookTexture`（`{ "file": "..." }` 或 `{ "asset": "..." }`）/ `LookVariant` / `ChoicesFile` / `ChoiceNpcEntry` 严格按数据契约 v1 字段命名与结构序列化。
- **纯 Rust SHA-256 与 XNB→PNG 增量缓存**：`src-tauri/src/npc_look.rs:141-285`
  - 复用 `npc::decode_xnb_to_png_bytes`（`src-tauri/src/npc.rs:760`），同时修复了 `npc.rs:553-568` 中 `decompress_lz4_block` 在 `header_only` 模式下读 64KB 前缀时大字面量块误报越界的问题；
  - 对 `.xnb` 文件按内容 SHA-256 前 24 位命名写入 `Mods/SdvModManager.NpcLook/cache/<hash>.png`，原子落盘、命中复用不重写；
  - 原版 NPC 额外通过 `build_vanilla_option`（`src-tauri/src/npc_look.rs:3014-3120`）从 `Content/Portraits` 与 `Content/Characters` 解码原版及原版冬装/海滩装 `.xnb` 进入 `cache/`，以 `id: "vanilla"` 作为候选。
- **增强型 CP Token、跨模组配置与分支展开**：`src-tauri/src/npc_look.rs:290-948`
  - 读取已启用组件 `config.json` 并按 `ConfigSchema.Default` 补齐默认值（`load_component_config_map`，`src-tauri/src/npc_look.rs:318-341`），过滤掉 `Sandy=disabled`、`SlightlyCuterCamilla=false` 等关闭项；
  - 支持 `HasMod`、`HasFile`（包括 `Include` 层的 `HasFile:{{FromFile}}` 当场求值，避免未展开 Token 泄漏到子文件 `src-tauri/src/npc_look.rs:2194-2214`）、`Spiderbuttons.CMCT/Config` 跨模组配置读取、静态 `Query:` 布尔求值，以及带 `When` 分支的 `DynamicTokens` 展开。
- **`When` 条件翻译、d 类 `Appearance` 清洗与局部叠加处理**：
  - `When` 条件翻译：`translate_when_chain` / `translate_single_when_entry`（`src-tauri/src/npc_look.rs:1328-1826`）将 `Season` 映射为 `season`，`_Beach`/姜岛地点映射为 `isIslandAttire`，`IsIndoors`/`IsOutdoors` 映射为 `indoors`/`outdoors`，将 `Weather`、`LocationName`、`LocationContext`、`DayOfWeek`、`Day`、`Year`、`Time`、`Hearts`、`Relationship`、`Spouse`、`HasSeenEvent`（含 `anyPlayer`/`hostPlayer`/`currentPlayer` 范围）、`HasFlag`、`HasDialogueAnswer`、已知 `DayEvent` 映射为 GSQ `condition`；无法映射的变体丢弃并标 `partial: true` 写入中文 `notes`；
  - d 类 1.6 `Data/Characters[npc].Appearance` 提取与清洗：`collect_look_appearances` / `ingest_appearance_obj` / `clean_appearance_gsq`（`src-tauri/src/npc_look.rs:2448-2645`、`1866-2045`），自动清洗 `Condition` 内静态 CP token 与 `ANY` 分支并提取节日标签；
  - 资产独占性与局部叠加判定：`build_looks_report`（`src-tauri/src/npc_look.rs:3159-3940`）先统计各目标资产的提供者集合（含 CMCT 跨模组 `EditImage`）：独占资产输出 `{ "asset": "..." }`（自动保留该包自身局部叠加与条件），存在多模组竞争时解析本地贴图输出 `{ "file": "..." }`，共享资源上的局部叠加（`ToArea` 或 `PatchMode: Overlay`）丢弃并标 `partial`；纯叠加专用包不独立入选候选；
  - Portraiture 接管检测（`collect_portraiture_managed_targets`，`src-tauri/src/npc_look.rs:2647-2699`）设置 `portraitureManaged: true`；依赖高清框架或立绘宽度 `> 128px` 的大图排除出候选；
  - `defaultOptionId` 复用加载顺序与优先级推断（`pick_default_option_id`，`src-tauri/src/npc_look.rs:3967-3987`）；所有变体按从具体到一般排序，并通过 `pick_own_fallback_variant`（`src-tauri/src/npc_look.rs:3989-4016`）保证每个 Option 末尾必为**本套自身**的无条件兜底变体。

### 2. 内置模组事务安装/更新/停用与扫描器隔离
- **内嵌资源**：通过 `include_bytes!` 嵌入 `src-tauri/resources/npc-look/manifest.json` 与 `SdvModManager.NpcLook.dll`（`src-tauri/src/npc_look.rs:24-25`）。
- **事务与后悔药**：`install_npc_look_mod`（`src-tauri/src/npc_look.rs:4505-4584`）与 `disable_npc_look_mod`（`src-tauri/src/npc_look.rs:4586-4627`）均走现有 `ops` 事务机制记录 `Undo` 与作业历史，可通过 `rollback_job` 撤销；更新时仅替换 `manifest.json` 与 `SdvModManager.NpcLook.dll`，完整保留 `config.json`、`choices.json` 与 `cache/`。
- **扫描器与全链路内置隔离**：
  - `scanner::is_builtin_uid`（`src-tauri/src/scanner.rs:93-95`）在扫描时为 `SdvModManager.NpcLook` 标记 `is_builtin = true`，指纹版本升至 `v6|`；
  - 不查更新（`src-tauri/src/scanner.rs:182,406-425`、`src-tauri/src/catalog.rs:99,428`）；
  - 不进汉化/配对/摘要流程（`src-tauri/src/i18n_engine.rs:338`、`src-tauri/src/nexus_client.rs:681,726`、`src-tauri/src/summaries.rs:123`）；
  - 不进互斥组建议（`src-tauri/src/options.rs:92`）；
  - 不进 NPC 图鉴补丁扫描且不触发图鉴缓存指纹失效（`src-tauri/src/npc.rs:3845,4277`）。

### 3. 自动重生成、原子写与 `choices.json` 清理
- **原子写与无变化跳过**：`write_looks_if_changed`（`src-tauri/src/npc_look.rs:4102-4119`）比对既有 `looks.json` 的 `version` 与 `npcs`（忽略 `generatedAt`），内容未变直接跳过写盘，变更时调用 `visual::atomic` 原子替换；
- **失效选项清理**：`clean_choices_file`（`src-tauri/src/npc_look.rs:4121-4212`）清理已不存在的选项回退为默认，通过返回值 `npc_look_cleaned_choices` 与 `npc_looks_updated` 事件通知前端；读盘损坏时保留内存中上一次成功读取的 `last_good_looks` / `last_good_choices` 不崩溃；
- **自动触发钩子**：已接入 `scanner.rs:688`（扫描完成）、`ops.rs:239,376,510`（启停/卸载/回收站恢复/回滚）、`installer.rs:1084`（安装/更新）、`profiles.rs:150`（切换方案）、`options.rs:506`（互斥组切换）、`visual.rs:351,365`（保存/恢复 `config.json`）。

### 4. IPC 命令、调度策略、文档与前端类型/Mock
- **7 个新增 IPC 命令**（总命令数 95 → 102）：`src-tauri/src/lib.rs:378-384,523-529`、`src-tauri/src/npc_look.rs:4462-5006`、`src-tauri/src/models.rs:2170-2333`
  - `get_npc_look_status`、`install_npc_look_mod`、`disable_npc_look_mod`、`get_npc_look_summary`、`get_npc_look_candidates`、`set_npc_look_choice`（支持 `kind: "portrait" | "sprite" | "both"`）、`reset_npc_look_choices`；
- **调度分类**：`src-tauri/src/scheduler.rs:68-70,91-92,231-232`，其中 `set_npc_look_choice` 与 `reset_npc_look_choices` 属于本地轻量写操作，**不拦截游戏运行中写入**，与内置模组 2 秒轮询配合实现游戏内热同步；
- **文档、类型、桥接与 Mock 同步**：
  - `docs/IPC_CONTRACT.md`（新增 Q 节 7 个命令、`npc_looks_updated` 事件、`is_builtin` 与 `npc_look_cleaned_choices` 说明）；
  - `src/lib/ipc-types.ts`、`src/lib/tauri-bridge.ts`、`src/lib/labels.ts`（补齐 `EVENT_LABEL.npc_looks_updated`）；
  - `src/lib/mock-npcs.ts` 与 `src/lib/mock-backend.ts`（覆盖 `Abigail`、`Jas`、`Alissa`、`Wizard`、`Sophia` 五位角色，含 `partial`、`notes`、`portraiture_managed`、`sets` 与 `kind: "both"` 完整交互态）。

---

## 二、测试结果

### 1. 新增单元测试（`src-tauri/src/npc_look_tests.rs`）
共新增 **8 个确定性单元测试** + **1 个 `#[ignore]` 真实库只读干跑测试**：
1. `sha256_and_xnb_cache_incremental`：SHA-256 标准向量 + LZ4 XNB 解码落盘与增量缓存命中复用；
2. `fixture_abigail_ohodavi_fisharia_extensionless_xnb_and_config_filter`：Abigail（OhoDavi PNG 冬装/海滩装 + `Abigail_Style=Normal` 过滤 `Glasses` + Fisharia 省略 `.xnb` 后缀转 `cache/*.png` + 原版 XNB）、Sandy `disabled` 配置过滤、`camelCase` 契约校验；
3. `fixture_jas_three_packs_and_seasonal_only_fallback`：Jas 三套 a+c1 候选 + RizumJasRedraw 仅冬季行走图回退本套贴图并标 `partial`；
4. `fixture_alissa_rsv_base_and_seasonal_outfits_d_class`：Alissa（RSV 本体 + RSV Seasonal Outfits d 类 `Appearance`：独占 `{asset}`、竞争 `{file}`、静态 token 清洗、`{{IsOddYear}}` 节日装丢弃标 `partial` 与中文 notes）；
5. `fixture_wizard_five_mods_overlay_and_cmct_contention`：Wizard（原版 + 5 模组：共享 `Characters/Wizard` 叠加丢弃标 `partial`、独占 `Characters/Rasmodia_Winter` 保留 `{asset}`、`CMCT` 跨模组冲突使 `Magnus_Spring` 退化为 `{file}`）；
6. `fixture_sophia_overlay_only_portraiture_and_hd_excluded`：Sophia（b 类纯叠加包不列为独立候选、e 类 Portraiture 标 `portraitureManaged: true`、f 类 HD 512px 大图排除出候选）；
7. `atomic_write_skip_unchanged_choices_cleanup_and_ipc_both_sets`：原子写内容未变跳过重写、`sets` 并集、`kind: "both"` 切换、停用模组触发自动重生成与失效选择清理通知、损坏 `choices.json` 容错、批量重置；
8. `builtin_mod_install_update_preserve_user_files_disable_rollback_and_scanner_exclusion`：内置模组安装/后悔药回滚、旧版本更新保留 `config.json`/`choices.json`/`cache/`、停用与回滚、扫描器 `is_builtin` 排除更新队列/汉化/互斥组建议。

### 2. 全量质量门禁实测
| 检查项 | 命令 | 结果 |
| --- | --- | --- |
| 代码格式 | `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | 通过（0 差异） |
| 静态检查 | `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | 通过（0 警告） |
| Rust 全量单测 | `cargo test --manifest-path src-tauri/Cargo.toml` | **201 passed, 0 failed, 13 ignored**（含 `tests::contract_registration` 102 命令一致性校验与 `scheduler` 全覆盖校验） |
| TS 类型检查 | 严格模式 `tsc --noEmit --strict --noUnusedLocals --noUnusedParameters` 校验 `ipc-types.ts` / `mock-npcs.ts` / `mock-backend.ts` 及修改文件 | 通过（0 错误） |

---

## 三、真实库只读干跑统计与抽查结果

- **运行方式**：`cargo test --manifest-path src-tauri/Cargo.toml --lib npc_look::unit_tests::real_mods_npc_look_dry_run_read_only -- --ignored --nocapture`
- **安全边界**：未读取 `settings.json`（通过 `config::detect()` 探测 `d:/steam\steamapps/common/Stardew Valley`）；`looks.json`（1,372,270 字节）与 `cache/`（290 张 PNG）全部输出到 `tempfile::tempdir()`，测试前后断言真实 `Mods/` 顶层目录时间戳完全不变。
- **耗时（Debug 模式）**：模组库扫描 `1534 ms`，NPC 缓存 `1003 ms`，构建 `looks.json` + 首次解码 290 张 XNB `9967 ms`。

### 1. 实际覆盖率 vs 预估对比
| 指标 | 背景预估（哈基米统计） | 实际干跑结果 | 对比说明 |
| --- | --- | --- | --- |
| 至少一种可切换 NPC 总数 | — | **164 位** | — |
| 立绘可切换 NPC（≥2 套） | 约 **149 / 161** | **152 位**（364 个候选条目） | 高于预估 +3 位；与图鉴 `>=2` 相比的 10 位差集均为预期过滤（见下方核查） |
| 行走图可切换 NPC（≥2 套） | 约 **94 / 108** | **107 位**（218 个候选条目） | 高于预估 +13 位；覆盖了绝大多数 d 类 1.6 `Appearance` 与原版/扩展套 |
| Portraiture 接管标记 | 6 位（含单立绘 NPC） | **5 位**进入 `looks.json`：`Aideen`, `AminaSBV`, `Camilla`, `Juliet`, `Sophia` | 第 6 位 `LaniSBV` 在排除 Portraiture 本身后仅剩 1 套立绘、无行走图替换，故不进入可切换清单 |
| Option 总数 / 含 `partial` 数 | — | **650** 个 Option，其中 **121** 个为 `partial`（18.6%） | 全部 650 个 Option 均通过「末尾必为本套无条件兜底变体」不变量断言 |

### 2. `partial` 原因分布（命中 Option 次数，单 Option 可命中多项）
| 原因分类 | 命中次数 | 说明 |
| --- | ---: | --- |
| 节日装暂不支持（已回退常服） | 112 | 主要来自 RSV Seasonal Outfits 等使用 `{{IsOddYear}}` 奇偶年或动态节日条件的变体 |
| 含未展开动态 Token | 28 | 依赖运行时随机/模组专用动态 Token（如 `{{Random:...}}`、特殊日程 Token） |
| 仅含特定季节/特殊服装（已回退本套贴图） | 11 | 如 `Jas Redraw` 行走图仅含冬装，已回退本套贴图作为常服兜底 |
| 共享资源局部叠加暂不支持 | 3 | 如 `Romanceable Rasmodia`、`East Scarp: Barber Shop` 在共享基础贴图上的局部叠加层 |
| 动态条件暂不支持（`IreneTraveling`） | 2 | RSV 自定义运行时条件 Token |
| 动态条件暂不支持（`DayOfWeek`） | 1 | 非常规格式星期条件 |
| 动态条件暂不支持（`PlayerGender`） | 1 | 玩家性别条件 |

### 3. 八位重点角色抽查结果
| NPC | `portraitureManaged` | 立绘候选（默认项标 `*`） | 行走图候选（默认项标 `*`） | 与预期核对 |
| --- | :---: | --- | --- | --- |
| **Abigail**（阿比盖尔） | `false` | 3 套：`*OhoDavi`(3变体)、`Fisharia`(3变体, XNB→cache)、`vanilla`(3变体)，均含海滩/冬装/默认，`partial=false` | 2 套：`*Peach yogurt's Sprites`(3变体)、`vanilla`(3变体)，`partial=false` | 完全一致 |
| **Haley**（海莉） | `false` | 3 套：`*OhoDavi`(3变体)、`Fisharia`(3变体, XNB→cache)、`vanilla`(3变体)，`partial=false` | 2 套：`*Peach yogurt's Sprites`(3变体)、`vanilla`(3变体)，`partial=false` | 完全一致 |
| **Wizard**（法师） | `false` | 6 套：`*Romanceable Rasmodia`(7变体, 6 file+1 asset)、`Fisharia`、`OhoDavi`、`SCC SVE`(6变体, 全 file 因 CMCT 竞争)、`SVE`、`vanilla` | 4 套：`*Romanceable Rasmodia`(7变体, 5 file+2 asset, `partial=true` 共享叠加已忽略)、`SCC SVE`(7变体, 全 file)、`SVE`、`vanilla` | 完全一致（含局部叠加与 CMCT 跨模组竞争识别） |
| **Sophia**（索菲娅） | `true` | 2 套：`*SCC SVE`(14变体, 1 file+13 asset, 含万灵节/花舞节/周末妆容/冬装室内外/海滩, `partial=false`)、`SVE`(4变体) | 2 套：`*SCC SVE`(15变体, 3 file+12 asset, `partial=false`)、`SVE`(3变体) | 完全一致（纯局部叠加包 `New Hairstyles for Sophia` 与 HD 512px 大图均已正确排除） |
| **Aideen**（艾登） | `true` | 3 套：`*SCC ES`(8变体, 8 asset, `partial=false`)、`East Scarp: Barber Shop`(1变体)、`Seasonal Aideen Portraits`(5变体) | 3 套：`*SCC ES`(8变体, 8 asset, `partial=false`)、`Aideen Seasonal Walk`(5变体)、`East Scarp: Barber Shop`(1变体, `partial=true` 共享叠加已忽略) | 完全一致 |
| **Alissa**（艾莉莎） | `false` | 2 套：`*RSV Seasonal Outfits`(10变体, 1 file 竞争冬装 + 9 asset 独占四季/雨天/节日, `partial=true` 奇偶年节日回退)、`RSV 本体`(2变体) | 2 套：`*RSV Seasonal Outfits`(10变体, 1 file + 9 asset, `partial=true`)、`RSV 本体`(2变体) | 完全一致（准确区分独占 `{asset}` 与竞争 `{file}`） |
| **Camilla**（卡米拉） | `true` | 1 套（不足 2 套不可切）：`*SVE`(1变体)；`SCC SVE` 因 `config.json` 中 `SlightlyCuterCamilla=false` 被过滤，HD 大图与 Portraiture 已排除 | 2 套：`*Camilla's Sprite Replacement`(1变体)、`SVE`(1变体) | 完全一致（验证了配置关闭项与 HD/Portraiture 过滤） |
| **Jas**（贾斯） | `false` | 4 套：`*Jas Redraw`(2变体)、`Fisharia`(2变体)、`OhoDavi`(2变体)、`vanilla`(2变体)，均含冬装/默认，`partial=false` | 2 套：`*Jas Redraw`(2变体, `partial=true` 仅冬装回退本套贴图)、`vanilla`(2变体) | 完全一致 |

> 附：图鉴中 `>=2` 而在 `looks.json` 中 `<2` 的差集核查（立绘 10 位、行走图 17 位）：主要包括 `Camilla`（配置关闭 + HD/Portraiture）、`LaniSBV`（仅 Portraiture）、`Torts`（仅随机帽与奇偶年万灵节）、`Clint`/`Dwarf`/`Governor`（原图鉴统计混入了 `Clint_magician`/`DwarfPrisonDoor`/`GovernorK` 等事件临时演员或道具），均属合理过滤。

---

## 四、已知限制

1. **节日与特殊动态条件**：含 `{{IsOddYear}}`、`{{Random:...}}`、模组自定义运行时 Token（如 `IreneTraveling`）等无法静态映射到星露谷 1.6 GSQ 的变体在 v1 中会丢弃并标 `partial: true`，回退使用该套自身的常服。
2. **共享资源上的局部叠加（b 类）**：仅当目标贴图资产由单个模组独占提供时才会输出 `{ "asset": "..." }` 保留局部叠加；多个美化包共同覆盖同一资产时，局部叠加层会被忽略并标 `partial`；纯叠加专用补丁包不单独列为外观候选。
3. **Portraiture 与高清立绘（e/f 类）**：Portraiture 接管的角色在 `looks.json` 标记 `portraitureManaged: true` 供游戏内与界面提示，不接管 Portraiture 自身文件夹切换；宽度 `> 128px` 或依赖 `HDPortraits` 的高清立绘不在 v1 候选内。
4. **冷启动首次 XNB 解码耗时**：首次生成 `looks.json` 需将真实库中 290 张 `.xnb` 解码为 `cache/*.png`（Debug 模式约 9.9 秒）；后续运行因内容哈希增量缓存命中与 `write_looks_if_changed` 跳过无变化写入，耗时将大幅降低。

---

## 五、占位文件说明（合流替换清单）

本分支已将内置 SMAPI 模组资源通过 `include_bytes!` 嵌入 `src-tauri/src/npc_look.rs:24-25`，当前目录 `src-tauri/resources/npc-look/` 下放置的为占位文件：

- `src-tauri/resources/npc-look/manifest.json`：已按契约填写 `UniqueID: "SdvModManager.NpcLook"`、`Name: "模组管家·NPC 外观选择"`、`Version: "0.1.0"`、`EntryDll: "SdvModManager.NpcLook.dll"`、`MinimumApiVersion: "4.0.0"`；
- `src-tauri/resources/npc-look/SdvModManager.NpcLook.dll`：文本占位内容（非可执行 .NET 程序集）。

**合流时操作**：将 C# worker 分支编译产出的正式 `SdvModManager.NpcLook.dll` 与 `manifest.json` 直接覆盖至 `src-tauri/resources/npc-look/` 后重新 `cargo build` 即可生效，无需修改 Rust 代码；若升级了 `manifest.json` 的 `Version`，现有用户的 `get_npc_look_status().update_available` 会自动变为 `true` 并支持保留 `config.json`/`choices.json`/`cache/` 的事务性更新。
