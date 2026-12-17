# V1.6 · V1.5 小尾巴实现报告（`sdv-v16-tail`）

- **分支**：`Tisu769871669/sdv-v16-tail`
- **基线**：`origin/main` @ `eeecdf5d36b5b1d12acf8355fed6b6760598630f`（v1.5.0）
- **范围**：
  1. 管家里「整套换」（单角色 `set_npc_look_choice` + 批量 `apply_npc_look_set_to_all`，`kind = "both"`）的高清立绘联动规则与游戏内 F6（`smapi-mod/NpcLook/Core/LookCycleHelper.cs`）完全统一；同步更新前端文案/交互、Mock、IPC 契约 P.3 及 Rust / C# 同用例对照测试。
  2. 删除 V1.5 合流前残留的测试专用钩子（`test_save_risk_suites` 与 `inject_test_save_risks_for_switch`），改用临时目录中真实的 Content Patcher 物品新增模组走 `save_content.rs` 完整识别流程。

---

## 一、整套换时高清立绘联动规则逐条对照表

以游戏内 C# 实现 `smapi-mod/NpcLook/Core/LookCycleHelper.cs:147-225`（无高清分支）与 `smapi-mod/NpcLook/Core/LookCycleHelper.cs:370-499`（有高清分支 `CycleLinkedSetWithHd`）为准，Rust 侧抽出了纯函数 `compute_linked_set_hd`（`src-tauri/src/npc_look.rs:4452-4505`），由单角色 `set_npc_look_choice`（`src-tauri/src/npc_look.rs:5238`）与全员 `apply_npc_look_set_to_all`（`src-tauri/src/npc_look.rs:5525`）共同调用；前端开发 Mock 侧抽出了 1:1 对应的 `mockComputeLinkedSetHd`（`src/lib/mock-npcs.ts:1565`）。

> 说明：「有可用高清」指该 NPC 的 `hd.options` 除去固定项 `"vanilla"` 后至少存在 1 个可用高清文件夹（与 C# `FilterAvailableHdFolders` 一致）。「同套件高清数」指这些可用高清文件夹中 `suite_key == Some(target_set_id)` 的数量。

### 1.1 整套换（`kind = "both"`）逐条对照

| 编号 | 角色有可用高清？ | 目标套（`option_id` / `set_id`） | 该套含普通立绘？ | 该套含行走图？ | 同套件高清数 | 切换前 `hd`（`previous_hd_id`） | C# `LookCycleHelper` 结果 `(portrait, sprite, hd)` | Rust / Mock 结果 `(portrait, sprite, hd)` | `applied_hd` | `hd_auto_disabled` | `hd_occluding_portrait` | 离线镜像到 `Portraiture/config.json` |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 否 | `null`（默认） | — | — | — | 任意 `H` | `(null, null, H)`（原样保留） | `(null, null, H)` | `false` | `false` | `false` | 不触发 |
| 2 | 否 | `S` | `has_p` | `has_s` | 0 | 任意 `H` | `(has_p?S:null, has_s?S:null, H)` | `(has_p?S:null, has_s?S:null, H)` | `false` | `false` | `false` | 不触发 |
| 3 | 是 | `null`（默认） | — | — | — | `null`（跟随 Portraiture） | `(null, null, null)` | `(null, null, null)` | `false` | `false` | `false` | 无变更 |
| 4 | 是 | `null`（默认） | — | — | — | `"vanilla"` 或 `X` | `(null, null, null)` | `(null, null, null)` | `true` | `false` | `false` | 清理管家托管 preset（保留玩家按 O 键手设项） |
| 5 | 是 | `S` | 是 | 是 | 1（`H1`） | `null` / `"vanilla"` / `X` | `(S, S, H1)` | `(S, S, H1)` | `true` | `false` | `false` | 写入 `H1` |
| 6 | 是 | `S` | 是 | 否 | 1（`H1`） | `null` / `"vanilla"` / `X` | `(S, null, H1)` | `(S, null, H1)` | `true` | `false` | `false` | 写入 `H1` |
| 7 | 是 | `S` | 否 | 是 | 1（`H1`） | `null` / `"vanilla"` / `X` | `(null, S, H1)` | `(null, S, H1)` | `true` | `false` | `false` | 写入 `H1` |
| 8 | 是 | `S` | 是 | 是 / 否 | 0 | `null`（跟随 Portraiture） | `(S, has_s?S:null, "vanilla")` | `(S, has_s?S:null, "vanilla")` | `true` | **`true`**（`previous_hd_id = null`） | `false` | 写入 `"Vanilla"` |
| 9 | 是 | `S` | 是 | 是 / 否 | 0 | `X`（某套高清） | `(S, has_s?S:null, "vanilla")` | `(S, has_s?S:null, "vanilla")` | `true` | **`true`**（`previous_hd_id = X`） | `false` | 写入 `"Vanilla"` |
| 10 | 是 | `S` | 是 | 是 / 否 | 0 | `"vanilla"`（本就不用高清） | `(S, has_s?S:null, "vanilla")` | `(S, has_s?S:null, "vanilla")` | `true` | `false`（本来就是不用高清，不重复弹提示） | `false` | 保持 `"Vanilla"` |
| 11 | 是 | `S` | 是 | 是 / 否 | ≥ 2（多套） | `null` / `X` | `(S, has_s?S:null, "vanilla")` | `(S, has_s?S:null, "vanilla")` | `true` | **`true`**（带 `previous_hd_id`） | `false` | 写入 `"Vanilla"` |
| 12 | 是 | `S` | 是 | 是 / 否 | ≥ 2（多套） | `"vanilla"` | `(S, has_s?S:null, "vanilla")` | `(S, has_s?S:null, "vanilla")` | `true` | `false` | `false` | 保持 `"Vanilla"` |
| 13 | 是 | `S` | 否 | 是 | 0 或 ≥ 2 | `null` | `(null, S, null)` | `(null, S, null)` | `false` | `false` | `false` | 无变更 |
| 14 | 是 | `S` | 否 | 是 | 0 或 ≥ 2 | `"vanilla"` 或 `X` | `(null, S, null)` | `(null, S, null)` | `true` | `false` | `false` | 清理管家托管 preset（立绘与高清均跟随默认） |

### 1.2 非整套模式对照（保持 V1.5 原有行为不变）

| 模式 / 命令 | 行为说明 |
|---|---|
| `set_npc_look_choice(kind = "portrait")`（分开选·立绘） | 不修改 `hd`（`applied_hd = false`、`hd_auto_disabled = false`）；若角色 `portraiture_managed == true` 且当前 `hd != "vanilla"` 且选了非默认普通立绘，仍返回 `hd_occluding_portrait = true`，前端照旧弹「对话里还是会显示高清立绘 / 要改成不用高清吗？」追问。 |
| `set_npc_look_choice(kind = "sprite")` / `kind = "hd"` | 仅改对应槽位，行为与 V1.5 一致。 |
| `apply_npc_look_set_to_all(kind = "portrait" \| "sprite" \| "hd")` | 仅看并仅改对应槽位，行为与 V1.5 一致；`kind = "both"` 时与上表完全一致，并返回 `hd_auto_disabled_count`。 |
| `reset_npc_look_choices(kind = "both" \| "portrait" \| "sprite" \| "hd" \| "all")` | 保持 V1.4/V1.5 契约兼容不变（`both` 仍保留 `hd`，前端「全部恢复默认」继续传 `kind = "all"`）。 |

### 1.3 IPC 字段与前端交互说明

- **IPC 契约（仅更新 `docs/IPC_CONTRACT.md:694-716` P.3，未新开节，全部 `#[serde(default)]` 向后兼容）**：
  - `SetNpcLookChoiceResult` 新增 `hd_auto_disabled: boolean` 与 `previous_hd_id: string | null`；`hd_occluding_portrait` 仅在分开选模式改普通立绘且未联动高清时为 `true`（整套换配到同套件唯一高清时不再误置 `true`）。
  - `ApplyNpcLookSetToAllResult` 新增 `hd_auto_disabled_count: number`。
- **前端（`src/components/NpcLook.tsx`）**：
  - `HdRow` 整套模式联动说明（`src/components/NpcLook.tsx:707-711`）和 `BulkConfirm` 全员换装确认框说明（`src/components/NpcLook.tsx:417-423`）改为新规则并标明与游戏内 F6 一致。
  - `LookBody.pick`（`src/components/NpcLook.tsx:508-547`）：当 `r.hd_auto_disabled` 为 `true` 时，弹出「高清已改成不用高清」提示（写明原本是哪套高清或「跟随 Portraiture」），附「改回高清」按钮，点击后调用 `set_npc_look_choice({ kind: "hd", option_id: r.previous_hd_id ?? null })` 精准还原；分开选模式仍走原有 `hd_occluding_portrait` 追问分支。
  - `BulkConfirm.apply`（`src/components/NpcLook.tsx:363-367`）：当 `r.hd_auto_disabled_count > 0` 时，在成功提示中附带「其中 N 位的高清立绘已自动改成不用高清，可在角色详情里改回」。

---

## 二、清理测试专用钩子（`test_save_risk_suites`）

已彻底移除 V1.5 B2 合流前临时硬塞的存档风险测试钩子，全仓零残留：

- 删除 `Engine.test_save_risk_suites` 字段定义与初始化：`src-tauri/src/lib.rs:243`、`src-tauri/src/lib.rs:298`；
- 删除并发会话构建中的字段透传：`src-tauri/src/scheduler.rs:142`；
- 删除 `launch_for_save` 中的 `#[cfg(test)]` 注入调用与 `inject_test_save_risks_for_switch` 辅助方法：`src-tauri/src/profiles.rs:776` 及原 `935-976` 行；
- 改造 `src-tauri/src/v15_launch_tests.rs:542-764` 的 `f3_launch_for_save_covers_unbound_multiple_risk_and_version_confirm`：
  - 在测试沙盒临时 `Mods/` 下写入真实的 Content Patcher 内容包 `ContentMod`（含合法 `manifest.json` 声明 `ContentPackFor: Pathoschild.ContentPatcher` 与 `content.json` 向 `Data/Objects` 新增 5 种带中文 `DisplayName` 的自定义物品）；
  - 保留 `CosmeticMod` 作为无存档风险对照模组，先断言 `e.suite("uid:ContentMod")?.adds_to_save == true`（5 种物品）、`e.suite("uid:CosmeticMod")?.adds_to_save == false`；
  - 随后 `launch_for_save` 通过 `switch_profile(dry_run: true)` 走生产 `save_content::risks_for_disabling` 真实链路触发 `needs_save_risk_confirm`，并断言返回的 `save_content_risks[0]` 的 `suite_key`、`reason_kind`、`category`、`count`、`summary_zh` 及 `active_bound_save_*` 全部正确。

---

## 三、修改文件清单

| 文件 | 改动摘要 |
|---|---|
| `src-tauri/src/models.rs:2814-2822`, `2858-2861` | `SetNpcLookChoiceResult` 新增 `hd_auto_disabled`、`previous_hd_id`；`ApplyNpcLookSetToAllResult` 新增 `hd_auto_disabled_count`。 |
| `src-tauri/src/npc_look.rs:4416-4505`, `5238-5596` | 新增 `normalize_hd_option_id`、`LinkedSetHdDecision`、`compute_linked_set_hd`；`set_npc_look_choice` 与 `apply_npc_look_set_to_all` 的 `kind = "both"` 全部对齐 C# `LookCycleHelper` 并维护离线镜像与新返回字段。 |
| `src-tauri/src/lib.rs:243`, `298` | 删除 `#[cfg(test)] test_save_risk_suites` 字段定义与初始化。 |
| `src-tauri/src/scheduler.rs:142` | 删除会话复制时的 `test_save_risk_suites` 透传。 |
| `src-tauri/src/profiles.rs:776` | 删除 `launch_for_save` 中的测试风险注入块及 `inject_test_save_risks_for_switch` 方法。 |
| `src-tauri/src/v15_launch_tests.rs:542-692` | `ContentMod` 改为临时目录真实 CP `Data/Objects` 物品新增模组，走真实 `save_content.rs` 识别链路。 |
| `src-tauri/src/npc_look_tests.rs:2984-3590` | 新增 `v16_linked_set_hd_parity_with_look_cycle_helper`（与 C# 共享同一组 9 套 + 默认 + 无高清角色测试矩阵）及 `v16_linked_set_hd_end_to_end_single_bulk_and_offline_mirror`（覆盖单角色、改回高清、分开选照旧、全员换成与离线 `Portraiture/config.json` 镜像）。 |
| `smapi-mod/NpcLook.Tests/PortraitureHdTests.cs:295-434` | 新增 `LookCycleHelper_CycleLinkedSet_V16SharedParityMatrix`，使用与 Rust 完全同一组 9 套 + 默认 + 无高清角色用例验证 C# 侧结果 1:1 一致。 |
| `src/lib/ipc-types.ts:2393-2428` | 同步 `SetNpcLookChoiceResult`（`hd_auto_disabled`、`previous_hd_id`）与 `ApplyNpcLookSetToAllResult`（`hd_auto_disabled_count`）强类型定义。 |
| `src/lib/mock-npcs.ts:1560-1695` | 新增 `mockNormalizeHdId`、`mockComputeLinkedSetHd`，并更新 `mockApplyLookSetToAll` 与 Rust 逻辑 1:1 对齐。 |
| `src/lib/mock-backend.ts:218-226`, `4058-4186` | `set_npc_look_choice` 与 `apply_npc_look_set_to_all` mock 实现与 Rust 后端完全对齐。 |
| `src/components/NpcLook.tsx:363-367`, `417-423`, `508-547`, `707-711` | 更新整套模式与全员换装的高清联动说明；整套换自动改不用高清时改为弹带「改回高清」按钮的提示；分开选模式保持原追问不变。 |
| `docs/IPC_CONTRACT.md:694-716` | 仅更新 P.3 中 `set_npc_look_choice` 与 `apply_npc_look_set_to_all` 规格说明。 |
| `tests/e2e/flows.mjs:822`, `860-916` | 扩展内部字段泄漏正则 `HD_FIELDS`；升级 V1.6 高清联动 e2e 流程，覆盖整套换全部场景（同套唯一高清、某套高清/跟随 Portraiture 自动改不用高清并一键改回、仅行走图、默认）、分开选追问照旧、全员换成联动。 |

---

## 四、门禁与测试结果

所有规定门禁均在最终代码状态下实跑通过，零失败、零警告：

| 门禁命令 | 结果 | 详情 |
|---|---|---|
| `cargo fmt --check`（`src-tauri`） | **通过** | 0 diff |
| `cargo clippy --all-targets -- -D warnings`（`src-tauri`） | **通过** | 0 warning / 0 error |
| `cargo test`（`src-tauri`） | **通过** | **263 passed, 0 failed**, 17 ignored（含新增 2 个 V1.6 高清联动单测与改造后的 `f3_launch_for_save_covers_unbound_multiple_risk_and_version_confirm`） |
| `dotnet test`（`smapi-mod`） | **通过** | **25 passed, 0 failed**, 0 skipped（含新增与 Rust 同用例的 `LookCycleHelper_CycleLinkedSet_V16SharedParityMatrix`） |
| `npm run typecheck` | **通过** | `tsc --noEmit` 零错误 |
| `npm run build` | **通过** | `tsc --noEmit && vite build` 成功产出 `dist/` |
| `npm run e2e` | **通过** | **44/44 流程通过，0 失败**（使用本机 Chrome `CHROME_PATH` 执行） |
| `npm run e2e:smoke` | **通过** | **47/47 检查点通过，0 失败**（使用本机 Chrome `CHROME_PATH` 执行） |

---

## 五、边界核对与后续待定说明

1. **真实库与安全边界**：本任务两项改造均为确定性规则统一与单元测试去钩子，不引入新的启发式规则；全程仅操作当前独立工作区与单元测试临时目录，未改动任何真实 `Mods`、`Saves` 或正式版 `data\` 目录，未读取 `settings.json`。
2. **关于 C# 生产代码与内置模组版本号**：本次按要求以 C# `LookCycleHelper.cs` 现有逻辑为单一事实源，仅补充了 `smapi-mod/NpcLook.Tests` 共享对照测试，未改动 `smapi-mod/NpcLook/` 生产代码，因此内置模组版本号保持 `1.1.0` 无需重新打包 DLL。
3. **关于 `CHANGELOG.md`**：本次未回改已发布的 `[1.5.0]` 历史日志条目；V1.6 合流发版整理 `CHANGELOG.md` 时，可在 `[1.6.0]` 中记录「管家里整套换与游戏内 F6 的高清立绘联动规则统一」，并对应移除原 V1.5 已知限制第 3 条。
4. **可确认的小细节（已按 C# 现有语义严格对齐）**：
   - 整套换切到「默认」（`option_id: null`）或「仅行走图且同套无唯一高清」的套时，严格按 `LookCycleHelper.CycleLinkedSetWithHd`（第 386、446 行）将有高清候选的角色的 `hd` 一并重置为 `null`（跟随 Portraiture）；如果后续合流时你希望「仅行走图」保留原有高清而非跟随默认，需同步调整 C# `LookCycleHelper.cs:451` 与 Rust `compute_linked_set_hd`。
