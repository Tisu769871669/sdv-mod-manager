//! V1.6 R 第二阶段单元测试：覆盖全库索引命中、流式 XML/SpaceCore 扫描、SQLite 增量缓存、
//! 6 类同步时机、`bisectActive`、内置模组 1.1.0→1.2.1 升级识别与保留 `save-guard.json`、方案 A 卸载后中文名保留。

use super::*;

#[test]
fn guard_suite_key_refreshes_when_builtin_appears_after_initial_scan() -> Result {
    let (_tmp, mut e) = sandbox()?;
    assert!(!e.get_save_guard_status()?.builtin_installed);
    let dir = e.mods().join(npc_look::BUILTIN_MOD_DIR_NAME);
    write_f(
        dir.join("manifest.json"),
        include_bytes!("../resources/npc-look/manifest.json"),
    )?;
    let status = e.get_save_guard_status()?;
    let key = status.builtin_suite_key.unwrap();
    assert_eq!(e.suite(&key)?.primary_unique_id, npc_look::BUILTIN_MOD_UID);
    Ok(())
}

#[test]
fn guard_reason_wire_codes_and_dll_repair_preserve_player_files() -> Result {
    let (_tmp, mut e) = sandbox()?;
    let status = |e: &mut Engine, expected: &str| -> AppResult<Value> {
        let wire = json!(e.get_save_guard_status()?);
        assert_eq!(wire["guard_reason"], expected);
        assert_eq!(wire["guard_ready"], expected == "ready");
        assert!(!wire["hint_zh"].as_str().unwrap().is_empty());
        Ok(wire)
    };
    assert!(status(&mut e, "not_installed")?["builtin_suite_key"].is_null());
    e.install_npc_look_mod()?;
    let dir = e.mods().join(npc_look::BUILTIN_MOD_DIR_NAME);
    let dll = dir.join("SdvModManager.NpcLook.dll");
    let cfg = dir.join("config.json");
    let doc = dir.join(save_guard::SAVE_GUARD_FILE_NAME);
    let ready = status(&mut e, "ready")?;
    let key = ready["builtin_suite_key"].as_str().unwrap().to_owned();
    assert_eq!(
        e.get_mod_configs(SuiteKeyPayload {
            suite_key: key.clone()
        })?
        .configs[0]
            .unique_id,
        npc_look::BUILTIN_MOD_UID
    );
    fs::remove_file(&doc)?;
    status(&mut e, "manifest_missing")?;
    write_f(&doc, "{")?;
    status(&mut e, "manifest_corrupt")?;
    write_f(
        &doc,
        r#"{"version":99,"generatedAt":"x","bisectActive":false,"saves":{}}"#,
    )?;
    status(&mut e, "manifest_unsupported")?;
    write_f(
        &doc,
        r#"{"version":1,"generatedAt":"x","bisectActive":true,"saves":{}}"#,
    )?;
    status(&mut e, "manifest_bisect_stale")?;
    write_f(&cfg, "{")?;
    status(&mut e, "switch_unknown")?;
    let player_cfg = r#"{ "EnableSaveGuard": false, "Custom": "保留", "ToggleKey": "F10" }"#;
    let choices = r#"{"version":1,"npcs":{"NotInCurrentLibrary":{"portrait":"player"}}}"#;
    write_f(&cfg, player_cfg)?;
    write_f(dir.join("choices.json"), choices)?;
    write_f(dir.join("player.txt"), "mine")?;
    status(&mut e, "switch_off")?;
    fs::remove_file(&dll)?;
    status(&mut e, "dll_missing")?;
    e.db.put("bisect", "current", &json!({}))?;
    status(&mut e, "bisect_paused")?;
    e.db.del("bisect", "current")?;
    e.game_running = || true;
    assert_eq!(e.install_npc_look_mod().unwrap_err().error, "GAME_RUNNING");
    assert!(!dll.exists());
    e.game_running = || false;
    let result = e.install_npc_look_mod()?;
    assert_eq!(result.action, "repaired");
    assert!(result.job_id.is_none() && result.cleaned_choices.is_empty());
    assert_eq!(
        app_update::sha256_file(&dll)?,
        "5fd5ba423bc35055b55766eb3f12ec5d2a5a57a2a52b11e3ed8f3b65e4c65094"
    );
    assert_eq!(status(&mut e, "switch_off")?["builtin_suite_key"], key);
    assert_eq!(fs::read(&cfg)?, player_cfg.as_bytes());
    assert_eq!(fs::read(dir.join("choices.json"))?, choices.as_bytes());
    assert_eq!(fs::read(dir.join("player.txt"))?, b"mine");
    write_f(&cfg, "{}")?;
    status(&mut e, "ready")?;
    e.disable_npc_look_mod()?;
    let disabled = status(&mut e, "disabled")?;
    assert_eq!(disabled["builtin_suite_key"], key);
    let disabled_dir = e
        .mods()
        .join(disabled["builtin_rel_path"].as_str().unwrap());
    write_f(disabled_dir.join("SdvModManager.NpcLook.dll"), b"")?;
    assert_eq!(e.install_npc_look_mod()?.action, "repaired_and_enabled");
    status(&mut e, "ready")?;
    assert_eq!(e.install_npc_look_mod()?.action, "already_ready");
    Ok(())
}

#[test]
fn guard_suite_key_uses_selected_nested_component_and_dll_repair_refuses_conflicts() -> Result {
    let (_tmp, mut e) = sandbox()?;
    let dir = e.mods().join("分类/套件/内置");
    let parent = e.mods().join("分类/套件/A");
    write_f(
        parent.join("manifest.json"),
        json!({"Name":"A","UniqueID":"A","Author":"Tester","EntryDll":"A.dll","Version":"1.2.1"})
            .to_string(),
    )?;
    let manifest = dir.join("manifest.json");
    let mut data = json!({"Name":"Z","UniqueID":npc_look::BUILTIN_MOD_UID,"Author":"Tester","EntryDll":"SdvModManager.NpcLook.dll","Version":"1.2.1"});
    write_f(&manifest, data.to_string())?;
    let st = e.get_save_guard_status()?;
    assert_eq!(st.builtin_suite_key.as_deref(), Some("uid:A"));
    assert_eq!(st.guard_reason, SaveGuardReason::DllMissing);
    let dll = dir.join("SdvModManager.NpcLook.dll");
    fs::create_dir(&dll)?;
    assert!(e.install_npc_look_mod().is_err());
    assert!(dll.is_dir());
    fs::remove_dir(&dll)?;
    assert_eq!(e.install_npc_look_mod()?.action, "repaired");
    assert!(dll.is_file());
    fs::remove_file(&dll)?;
    data["Version"] = json!("9.0.0");
    write_f(&manifest, data.to_string())?;
    assert!(e.install_npc_look_mod().is_err());
    assert!(!dll.exists());
    Ok(())
}

#[test]
fn audit_launch_refreshes_external_changes_and_retries_failed_writes() -> Result {
    let (tmp, mut e) = sandbox()?;
    let saves = tmp.path().join("Saves");
    let mods = e.mods().to_owned();
    for name in ["One_1", "Two_2"] {
        write_save_fixture(&saves, name, "农场", "甲", "<SaveGame><locations><GameLocation><name>Custom_Demo</name></GameLocation></locations></SaveGame>", None)?;
    }
    e.install_npc_look_mod()?;
    e.sync_save_guard_before_launch(None)?;
    write_cp_mod(
        &mods,
        "Extra",
        "Extra",
        "Probe.External",
        None,
        json!([]),
        json!({"CustomLocations":[{"Name":"Custom_Demo"}],"Changes":[]}),
    )?;
    let result = e.sync_save_guard_before_launch(Some("One_1"))?;
    assert_eq!(result.rescanned_saves, 2);
    let guard = read_save_guard_json(&e);
    for name in ["One_1", "Two_2"] {
        assert!(guard["saves"][name]["usedMods"]
            .to_string()
            .contains("Probe.External"));
    }
    let content = mods.join("Extra/content.json");
    let stamp = content.metadata()?.modified()?;
    let before = fs::read_to_string(&content)?;
    write_f(&content, before.replace("Custom_Demo", "Custom_Test"))?;
    fs::File::options()
        .write(true)
        .open(&content)?
        .set_modified(stamp)?;
    assert_eq!(e.sync_save_guard_before_launch(None)?.rescanned_saves, 2);
    fs::rename(mods.join("Extra"), mods.join(".Extra"))?;
    e.sync_save_guard_before_launch(Some("One_1"))?;
    assert!(!e.component("Probe.External")?.enabled);
    fs::remove_dir_all(mods.join(".Extra"))?;
    e.sync_save_guard_before_launch(None)?;
    assert!(e.component("Probe.External").is_err());
    let path = mods
        .join(npc_look::BUILTIN_MOD_DIR_NAME)
        .join(save_guard::SAVE_GUARD_FILE_NAME);
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    assert!(e.sync_save_guard_after_mutation().is_err());
    assert!(e.save_guard_dirty.load(std::sync::atomic::Ordering::SeqCst));
    file(tmp.path().join("StardewModdingAPI.exe"), b"invalid")?;
    assert!(e
        .launch_game(Default::default())
        .unwrap_err()
        .message
        .contains("保护清单"));
    fs::remove_dir(&path)?;
    assert!(e.get_save_guard_status()?.guard_ready);
    assert!(!e.save_guard_dirty.load(std::sync::atomic::Ordering::SeqCst));
    write_f(saves.join("One_1/SaveGameInfo"), [0xff, 0xfe, 0xff])?;
    assert!(e
        .sync_save_guard_before_launch(Some("One_1"))
        .unwrap_err()
        .message
        .contains("One_1"));
    Ok(())
}

fn write_f(path: impl AsRef<Path>, content: impl AsRef<[u8]>) -> Result {
    let p = long_path(path.as_ref());
    fs::create_dir_all(p.parent().ok_or_else(invalid)?)?;
    fs::write(&p, content)?;
    Ok(())
}

fn write_cp_mod(
    mods_root: &Path,
    rel_dir: &str,
    name: &str,
    uid: &str,
    nexus_id: Option<&str>,
    extra_deps: Value,
    content_json: Value,
) -> Result {
    let dir = mods_root.join(rel_dir);
    let mut manifest = json!({
        "Name": name,
        "Author": "Tester",
        "Version": "1.0.0",
        "UniqueID": uid,
        "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" },
    });
    if let Some(nid) = nexus_id {
        manifest["UpdateKeys"] = json!([format!("Nexus:{nid}")]);
    }
    if extra_deps.is_array() && !extra_deps.as_array().unwrap().is_empty() {
        manifest["Dependencies"] = extra_deps;
    }
    write_f(dir.join("manifest.json"), manifest.to_string())?;
    write_f(dir.join("content.json"), content_json.to_string())?;
    Ok(())
}

fn write_code_mod(
    mods_root: &Path,
    rel_dir: &str,
    name: &str,
    uid: &str,
    nexus_id: Option<&str>,
) -> Result {
    let dir = mods_root.join(rel_dir);
    let mut manifest = json!({
        "Name": name,
        "Author": "Tester",
        "Version": "1.0.0",
        "UniqueID": uid,
        "EntryDll": format!("{uid}.dll"),
    });
    if let Some(nid) = nexus_id {
        manifest["UpdateKeys"] = json!([format!("Nexus:{nid}")]);
    }
    write_f(dir.join("manifest.json"), manifest.to_string())?;
    write_f(dir.join(format!("{uid}.dll")), b"MZ")?;
    Ok(())
}

fn write_save_fixture(
    saves_root: &Path,
    folder: &str,
    farm_name: &str,
    farmer_name: &str,
    main_xml: &str,
    spacecore_json: Option<&str>,
) -> Result {
    let dir = saves_root.join(folder);
    write_f(
        dir.join("SaveGameInfo"),
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><Farmer><name>{farmer_name}</name><farmName>{farm_name}</farmName><daysPlayed>28</daysPlayed><gameVersion>1.6.15</gameVersion></Farmer>"#
        ),
    )?;
    write_f(dir.join(folder), main_xml)?;
    if let Some(sc) = spacecore_json {
        write_f(dir.join("spacecore-serialization.json"), sc)?;
    }
    Ok(())
}

fn read_save_guard_json(e: &Engine) -> Value {
    let path = e
        .mods()
        .join(npc_look::BUILTIN_MOD_DIR_NAME)
        .join(save_guard::SAVE_GUARD_FILE_NAME);
    let raw = fs::read_to_string(path).expect("save-guard.json 应已生成");
    serde_json::from_str(&raw).expect("save-guard.json 应为合法 JSON")
}

/// 场景 1：全面验证反查索引命中（无前缀 CP 地点/角色/物品/建筑/农场/PIF 双键、纯 C# 实体、
/// `<modData>` 仅认 `adds_to_save` 不误报 Automate/ChestsAnywhere、SpaceCore 附属 JSON、
/// 以及多组件 `partial` 套件按实际命中子组件 + 同套件必需依赖生成 `required_unique_ids`）。
#[test]
fn save_guard_index_hits_rules_1_to_6_and_zero_false_positives() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    // 规则 1：无 ModId 前缀的 CP 套件（Always Raining in the Valley 风格）
    write_cp_mod(
        &mods,
        "[1]剧情/[CP] ARV",
        "Always Raining in the Valley",
        "HimeTarts.ARV.CP",
        Some("9999"),
        json!([]),
        json!({
            "CustomLocations": [{ "Name": "Custom_ARVHouse" }],
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "Entries": { "Sterling": { "DisplayName": "斯特林" } }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/Objects",
                    "Entries": { "ARV_SpecialTea": { "DisplayName": "特调茶" } }
                }
            ]
        }),
    )?;

    // 规则 2：纯 C# 新增实体模组（无 content.json，不在静态 CP 列表中）
    write_code_mod(
        &mods,
        "[1]功能/Fish Pond Aquaponics",
        "Fish Pond Aquaponics",
        "selph.Aquaponics",
        Some("32527"),
    )?;
    write_code_mod(
        &mods,
        "[1]功能/Happy Home Designer",
        "Happy Home Designer",
        "tlitookilakin.HappyHomeDesigner",
        Some("19675"),
    )?;
    write_code_mod(
        &mods,
        "[1]剧情/Friendable Mr.Qi",
        "Friendable Mr.Qi",
        "AngelOfStars.Mrqifriendable",
        Some("31511"),
    )?;

    // 规则 3：modData 高危纯 C# 模组（WearMoreRings）vs 辅助模组（Automate / ChestsAnywhere）
    write_code_mod(
        &mods,
        "[1]功能/Wear More Rings",
        "Wear More Rings",
        "bcmpinc.WearMoreRings",
        Some("2885"),
    )?;
    write_code_mod(
        &mods,
        "[1]功能/Automate",
        "Automate",
        "Pathoschild.Automate",
        Some("1063"),
    )?;
    write_code_mod(
        &mods,
        "[1]功能/ChestsAnywhere",
        "ChestsAnywhere",
        "Pathoschild.ChestsAnywhere",
        Some("518"),
    )?;

    // 规则 4：SpaceCore 剥离的自定义地点模组
    write_code_mod(
        &mods,
        "[1]剧情/PolyamorySweetLove",
        "PolyamorySweetLove",
        "ApryllForever.PolyamorySweetLove",
        Some("20599"),
    )?;

    // 规则 5：PIF 框架 + PIF 个人室内房间包（同时覆盖门物品与真实 DLX.PIF_MINE_<RoomKey>_<FarmerId>_<DoorId> 地点名）
    write_code_mod(
        &mods,
        "[1]建筑/PIF",
        "PIF - Personal Rooms",
        "DLX.PIF",
        Some("20537"),
    )?;
    write_cp_mod(
        &mods,
        "[1]建筑/[PIF] Aether Room",
        "Aether Room Pack",
        "Author.AetherRoom",
        Some("40001"),
        json!([]),
        json!({
            "Changes": [{
                "Action": "EditData",
                "Target": "DLX.PIF/Farms",
                "Entries": {
                    "Aether": { "DisplayName": "以太房间" },
                    "Sharogg.Balcony": { "DisplayName": "阳台房间" }
                }
            }]
        }),
    )?;

    // 规则 6：多组件 partial 套件（同一 Nexus ID：主 CP + 必需 C# 核心 + 停用的可选子包）
    write_code_mod(
        &mods,
        "[1]SVE/SVECode",
        "Stardew Valley Expanded",
        "FlashShifter.SVECode",
        Some("3753"),
    )?;
    write_cp_mod(
        &mods,
        "[1]SVE/[CP] SVE",
        "Stardew Valley Expanded",
        "FlashShifter.StardewValleyExpandedCP",
        Some("3753"),
        json!([{ "UniqueID": "FlashShifter.SVECode", "IsRequired": true }]),
        json!({
            "CustomLocations": [{ "Name": "Custom_BlueMoonVineyard" }],
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/Buildings",
                "Entries": { "SVE_PremiumBarn": { "DisplayName": "高级畜棚" } }
            }]
        }),
    )?;
    // 同套件下故意停用的可选农场子包（存档未用到）
    write_cp_mod(
        &mods,
        "[1]SVE/.[CP] Optional Farm",
        "Stardew Valley Expanded",
        "FlashShifter.SVEOptionalFarm",
        Some("3753"),
        json!([]),
        json!({
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AdditionalFarms",
                "Entries": { "FlashShifter.OptionalFarm": { "ID": "FlashShifter.OptionalFarm" } }
            }]
        }),
    )?;

    // 已完全停用但存档实际仍在引用的模组（Juliet 风格）
    write_cp_mod(
        &mods,
        "[1]剧情/.[CP] Juliet",
        "Juliet and Jessie",
        "LemurKat.JulietHouse.NPC",
        Some("6398"),
        json!([]),
        json!({
            "CustomLocations": [{ "Name": "Custom_LK_LodgingHouse" }],
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/Characters",
                "Entries": { "Jessie": { "DisplayName": "杰西" } }
            }]
        }),
    )?;

    // 构造主存档 XML 与 spacecore-serialization.json
    let main_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<SaveGame xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <whichFarm>1</whichFarm>
  <player>
    <name>阿星</name>
    <friendshipData>
      <item><key><string>Sterling</string></key><value><Friendship/></value></item>
      <item><key><string>Jessie</string></key><value><Friendship/></value></item>
      <item><key><string>AngelOfStars.Mrqifriendable_Qi</string></key><value><Friendship/></value></item>
    </friendshipData>
    <modData>
      <item><key><string>bcmpinc.WearMoreRings/slot3</string></key><value><string>517</string></value></item>
      <item><key><string>Pathoschild.Automate/enabled</string></key><value><string>true</string></value></item>
      <item><key><string>Pathoschild.ChestsAnywhere/Name</string></key><value><string>矿石箱</string></value></item>
    </modData>
    <items>
      <Item><itemId>(O)ARV_SpecialTea</itemId></Item>
      <Item><QualifiedItemId>(F)tlitookilakin.HappyHomeDesigner_Catalogue</QualifiedItemId></Item>
      <Item><itemId>DLX.PIF_Door_Aether</itemId></Item>
      <Item><itemId>388</itemId></Item>
    </items>
  </player>
  <locations>
    <GameLocation><name>Custom_ARVHouse</name></GameLocation>
    <GameLocation><name>Custom_BlueMoonVineyard</name></GameLocation>
    <GameLocation><name>Custom_LK_LodgingHouse</name></GameLocation>
    <GameLocation><name>DLX.PIF_MINE_Sharogg.Balcony_-9035375095575551625_Aether</name></GameLocation>
    <GameLocation>
      <name>Farm</name>
      <buildings>
        <Building><buildingType>selph.Aquaponics_AquaponicsFishPond</buildingType></Building>
        <Building><buildingType>SVE_PremiumBarn</buildingType></Building>
      </buildings>
    </GameLocation>
  </locations>
</SaveGame>"#;

    let spacecore = json!({
        "Locations/Custom_LantanaTemple": "<GameLocation xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"Mods_ApryllForever_PolyamorySweetLove_LantanaTemple\"><name>Custom_LantanaTemple</name></GameLocation>"
    })
    .to_string();

    write_save_fixture(
        &saves,
        "测试农场_123456",
        "测试农场",
        "阿星",
        main_xml,
        Some(&spacecore),
    )?;

    let detail = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "测试农场_123456".into(),
        force_rescan: false,
    })?;
    assert!(!detail.from_cache);

    let keys: HashSet<&str> = detail
        .used_mods
        .iter()
        .map(|m| m.suite_key.as_str())
        .collect();

    // 应精准命中全部 10 个模组（含 PIF 框架与 PIF 房间包）
    for expected in [
        "nexus:9999",  // ARV 无前缀 CP
        "nexus:32527", // Fish Pond Aquaponics 纯 C# 建筑
        "nexus:19675", // Happy Home Designer 纯 C# 物品
        "nexus:31511", // Friendable Mr.Qi 纯 C# 角色好感
        "nexus:2885",  // Wear More Rings modData
        "nexus:20599", // PolyamorySweetLove SpaceCore xsi:type
        "nexus:20537", // PIF 框架
        "nexus:40001", // PIF 房间包（门物品 + DLX.PIF_MINE_<RoomKey>_<FarmerId>_<DoorId>）
        "nexus:3753",  // SVE 多组件 partial 套件
        "nexus:6398",  // Juliet 已停用但存档在用
    ] {
        assert!(
            keys.contains(expected),
            "应命中 {expected}，实际命中：{keys:?}"
        );
    }

    // 绝不误报 Automate 与 ChestsAnywhere
    assert!(!keys.contains("nexus:1063"), "Automate 不应被 modData 误报");
    assert!(
        !keys.contains("nexus:518"),
        "ChestsAnywhere 不应被 modData 误报"
    );

    // 规则 6 校验：SVE 是 partial 套件（可选农场已停用），但实际命中的 CP 与其必需依赖 SVECode 均启用，
    // 因此 required_unique_ids 不应包含可选子包，且 currently_enabled 必须为 true（零误报）
    let sve = detail
        .used_mods
        .iter()
        .find(|m| m.suite_key == "nexus:3753")
        .expect("应找到 SVE");
    assert!(
        sve.currently_enabled,
        "partial 套件未用子包停用不应误报缺失"
    );
    assert!(sve
        .required_unique_ids
        .contains(&"FlashShifter.StardewValleyExpandedCP".to_owned()));
    assert!(sve
        .required_unique_ids
        .contains(&"FlashShifter.SVECode".to_owned()));
    assert!(!sve
        .required_unique_ids
        .contains(&"FlashShifter.SVEOptionalFarm".to_owned()));

    // 已停用但存档实际在用的 Juliet 必须报为缺失
    let juliet = detail
        .used_mods
        .iter()
        .find(|m| m.suite_key == "nexus:6398")
        .expect("应找到 Juliet");
    assert!(!juliet.currently_enabled);
    assert_eq!(detail.missing_mod_count, 1);
    assert_eq!(detail.uninstalled_mod_count, 0);

    // 路径越界与不存在存档错误码校验
    assert_eq!(
        e.inspect_save_mods(InspectSaveModsRequest {
            save_folder: "../evil".into(),
            force_rescan: false,
        })
        .expect_err("越界路径必须拦截")
        .error,
        "PATH_TRAVERSAL"
    );
    assert_eq!(
        e.inspect_save_mods(InspectSaveModsRequest {
            save_folder: "不存在_999".into(),
            force_rescan: false,
        })
        .expect_err("不存在存档应报 NOT_FOUND")
        .error,
        "NOT_FOUND"
    );
    Ok(())
}

/// 2. 增量缓存命中、停用模组不失效缓存、修改主文件或 SpaceCore 后精准重扫、`force_rescan` 强制重扫。
#[test]
fn save_guard_incremental_cache_and_change_invalidation() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    write_cp_mod(
        &mods,
        "[1]扩展/[CP] DemoPack",
        "Demo Pack",
        "Tester.DemoPack",
        Some("8001"),
        json!([]),
        json!({
            "CustomLocations": [{ "Name": "Custom_DemoCave" }],
            "Changes": []
        }),
    )?;
    write_save_fixture(
        &saves,
        "缓存档_1001",
        "缓存农场",
        "农夫甲",
        r#"<SaveGame><locations><GameLocation><name>Custom_DemoCave</name></GameLocation></locations></SaveGame>"#,
        None,
    )?;

    e.install_npc_look_mod()?;

    // 首次显式同步：刚安装内置模组时已完成首扫，再调一次应 100% 命中缓存且内容未变不重写磁盘
    let s1 = e.sync_save_guard(SyncSaveGuardRequest {
        force_rescan: false,
    })?;
    assert!(s1.synced);
    assert_eq!(s1.total_saves, 1);
    assert_eq!(s1.rescanned_saves, 0);
    assert_eq!(s1.cached_saves, 1);
    assert!(!s1.wrote_file, "业务内容未变时不重复写盘");

    // 停用模组（仅改变目录 `.` 前缀）：save_content 指纹不变，缓存 100% 命中，但 live 状态变为缺失
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:8001".into()],
        enable: false,
        dry_run: false,
        cascade_dependents: false,
    })?;
    let detail = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "缓存档_1001".into(),
        force_rescan: false,
    })?;
    assert!(detail.from_cache, "切换启停状态不应使 SQLite 扫描缓存失效");
    assert_eq!(detail.missing_mod_count, 1);

    // 强制重扫
    let forced = e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
    assert_eq!(forced.rescanned_saves, 1);
    assert_eq!(forced.cached_saves, 0);

    // 修改主存档文件体积（模拟外部从 Steam 玩过变新） -> 增量重扫触发
    write_f(
        saves.join("缓存档_1001/缓存档_1001"),
        r#"<SaveGame><locations><GameLocation><name>Custom_DemoCave</name></GameLocation><GameLocation><name>Farm</name></GameLocation></locations></SaveGame>"#,
    )?;
    let after_edit = e.sync_save_guard(SyncSaveGuardRequest {
        force_rescan: false,
    })?;
    assert_eq!(after_edit.rescanned_saves, 1);
    assert_eq!(after_edit.cached_saves, 0);

    // 修改同目录 spacecore-serialization.json -> 增量重扫触发
    write_f(
        saves.join("缓存档_1001/spacecore-serialization.json"),
        r#"{"k":"<GameLocation><name>Custom_DemoCave</name></GameLocation>"}"#,
    )?;
    let after_sc = e.sync_save_guard(SyncSaveGuardRequest {
        force_rescan: false,
    })?;
    assert_eq!(after_sc.rescanned_saves, 1);
    Ok(())
}

/// 3. 覆盖 6 类同步时机（方案增删改绑/切方案/互斥组/启停/卸载回滚/二分排查 bisectActive）以及 `save-guard.json` 自动更新。
#[test]
fn save_guard_sync_hooks_and_bisect_active_toggle() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    write_cp_mod(
        &mods,
        "[1]扩展/[CP] ModA",
        "Mod A",
        "Tester.ModA",
        Some("9001"),
        json!([]),
        json!({ "CustomLocations": [{ "Name": "Custom_LocA" }], "Changes": [] }),
    )?;
    write_cp_mod(
        &mods,
        "[1]扩展/[CP] ModB",
        "Mod B",
        "Tester.ModB",
        Some("9002"),
        json!([]),
        json!({ "CustomLocations": [{ "Name": "Custom_LocB" }], "Changes": [] }),
    )?;
    write_save_fixture(
        &saves,
        "联调档_2001",
        "联调农场",
        "小星",
        r#"<SaveGame><locations><GameLocation><name>Custom_LocA</name></GameLocation></locations></SaveGame>"#,
        None,
    )?;

    // 时机 6：安装内置模组即自动生成 save-guard.json
    e.install_npc_look_mod()?;
    let doc0 = read_save_guard_json(&e);
    assert_eq!(doc0["version"], 1);
    assert_eq!(doc0["bisectActive"], false);
    assert!(doc0["saves"]["联调档_2001"].is_object());

    // 时机 3：创建绑定方案、更新绑定、删除方案
    let p_a = e.create_profile(CreateProfileRequest {
        name: "方案A".into(),
        description: String::new(),
        color: None,
        bound_save_folder: Some("联调档_2001".into()),
        clone_from_profile_id: None,
    })?;
    let p_b = e.create_profile(CreateProfileRequest {
        name: "方案B".into(),
        description: String::new(),
        color: None,
        bound_save_folder: None,
        clone_from_profile_id: None,
    })?;
    let doc1 = read_save_guard_json(&e);
    assert_eq!(
        doc1["saves"]["联调档_2001"]["boundProfileIds"],
        json!([p_a.id])
    );

    // 时机 1：切换方案 -> activeProfileId / activeProfileName 立即同步
    e.switch_profile(SwitchProfileRequest {
        profile_id: p_b.id.clone(),
        dry_run: false,
    })?;
    let doc2 = read_save_guard_json(&e);
    assert_eq!(doc2["activeProfileId"], p_b.id);
    assert_eq!(doc2["activeProfileName"], "方案B");

    // 校验 get_save_guard_status 此时应报告 profile_mismatch
    let st_mismatch = e.get_save_guard_status()?;
    assert!(st_mismatch.guard_ready);
    assert_eq!(st_mismatch.saves.len(), 1);
    assert_eq!(st_mismatch.saves[0].status_kind, "profile_mismatch");

    // 时机 3b：更新方案改绑后自动同步
    e.update_profile(UpdateProfileRequest {
        profile_id: p_b.id.clone(),
        name: Some("方案B改".into()),
        description: None,
        color: None,
        bound_save_folder: Some("联调档_2001".into()),
        recapture_current_state: false,
    })?;
    let doc3 = read_save_guard_json(&e);
    assert_eq!(doc3["activeProfileName"], "方案B改");
    let bound_ids = doc3["saves"]["联调档_2001"]["boundProfileIds"]
        .as_array()
        .unwrap();
    assert!(bound_ids.iter().any(|v| v.as_str() == Some(&p_b.id)));

    // 时机 2：闪退二分排查开始 -> bisectActive 置 true；排查结束 -> bisectActive 恢复 false
    e.bisect_start(BisectStartRequest {
        symptom: "launch_crash".into(),
        scope: "all".into(),
        recent_days: None,
    })?;
    let doc_bisect_on = read_save_guard_json(&e);
    assert_eq!(doc_bisect_on["bisectActive"], true);
    let paused = e.get_save_guard_status()?;
    assert!(paused.bisect_active && !paused.guard_ready);

    e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    let doc_bisect_off = read_save_guard_json(&e);
    assert_eq!(doc_bisect_off["bisectActive"], false);
    assert!(!e.get_save_guard_status()?.bisect_active);

    // 时机 3c：删除方案后同步移除绑定
    e.delete_profile(ProfileIdPayload {
        profile_id: p_a.id.clone(),
    })?;
    let doc_del = read_save_guard_json(&e);
    assert_eq!(
        doc_del["saves"]["联调档_2001"]["boundProfileIds"],
        json!([p_b.id])
    );
    Ok(())
}

/// 4. 内置模组 1.1.0 → 1.2.1 更新识别，以及更新时完整保留 `save-guard.json` / `config.json` / `choices.json`。
#[test]
fn save_guard_builtin_upgrade_and_readiness_checks() -> Result {
    let (tmp, mut e) = sandbox()?;
    let saves = tmp.path().join("Saves");
    write_save_fixture(
        &saves,
        "升级档_3001",
        "升级农场",
        "老玩家",
        r#"<SaveGame><locations/></SaveGame>"#,
        None,
    )?;

    // 模拟已安装旧版 1.1.0 内置模组及用户已有配置与 save-guard.json
    let mod_dir = e.mods().join(npc_look::BUILTIN_MOD_DIR_NAME);
    write_f(
        mod_dir.join("manifest.json"),
        json!({
            "Name": "模组管家·NPC 外观选择",
            "Author": "SdvModManager",
            "Version": "1.1.0",
            "UniqueID": "SdvModManager.NpcLook",
            "EntryDll": "SdvModManager.NpcLook.dll",
            "MinimumApiVersion": "4.0.0"
        })
        .to_string(),
    )?;
    write_f(mod_dir.join("SdvModManager.NpcLook.dll"), b"OLD_1_1_0_DLL")?;
    let custom_cfg = r#"{"Hotkey":"F8","EnableSaveGuard":true}"#;
    let custom_choices = r#"{"version":1,"npcs":{"Abigail":{"portrait":"p1"}}}"#;
    let sentinel_guard =
        r#"{"version":1,"generatedAt":"2026-01-01T00:00:00Z","bisectActive":false,"saves":{}}"#;
    write_f(mod_dir.join("config.json"), custom_cfg)?;
    write_f(mod_dir.join("choices.json"), custom_choices)?;
    write_f(
        mod_dir.join(save_guard::SAVE_GUARD_FILE_NAME),
        sentinel_guard,
    )?;

    // 检查 1.1.0 状态：应识别有 1.2.1 更新且当前版本尚不支持进存档保护
    let before = e.get_save_guard_status()?;
    assert!(before.builtin_installed);
    assert!(before.builtin_enabled);
    assert_eq!(before.builtin_version.as_deref(), Some("1.1.0"));
    assert_eq!(before.bundled_version, "1.2.1");
    assert!(before.update_available, "应识别 1.1.0 → 1.2.1 有更新");
    assert!(!before.builtin_supports_save_guard);
    assert!(!before.guard_ready);
    assert_eq!(json!(before.guard_reason), "version_too_low");
    assert!(before.hint_zh.contains("1.2.1"));

    // 停用状态下仅验证 install_or_update_builtin_files 更新保留 save-guard.json：
    let upd = e.install_npc_look_mod()?;
    assert_eq!(upd.action, "updated");
    assert_eq!(upd.status.installed_version.as_deref(), Some("1.2.1"));
    assert_eq!(fs::read_to_string(mod_dir.join("config.json"))?, custom_cfg);
    assert!(mod_dir.join(save_guard::SAVE_GUARD_FILE_NAME).is_file());

    let after = e.get_save_guard_status()?;
    assert!(after.builtin_supports_save_guard);
    assert!(!after.update_available);
    assert!(after.guard_ready);
    assert!(after.expectation_file_exists);
    write_f(mod_dir.join("config.json"), r#"{"enableSaveGuard":false}"#)?;
    let disabled = e.get_save_guard_status()?;
    assert!(disabled.builtin_supports_save_guard && !disabled.guard_ready);
    assert!(disabled.hint_zh.contains("EnableSaveGuard"));
    write_f(mod_dir.join("config.json"), "{}")?;
    for bad in [
        "{",
        r#"{"version":99,"generatedAt":"x","bisectActive":false,"saves":{}}"#,
        r#"{"version":1,"generatedAt":"x","bisectActive":true,"saves":{}}"#,
    ] {
        write_f(mod_dir.join(save_guard::SAVE_GUARD_FILE_NAME), bad)?;
        let status = e.get_save_guard_status()?;
        assert!(status.expectation_file_exists && !status.guard_ready);
    }
    write_f(
        e.mods().join("External/manifest.json"),
        r#"{"UniqueID":"T.External","Version":"1"}"#,
    )?;
    e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
    assert!(e.component("T.External").is_ok());
    assert!(e.get_save_guard_status()?.guard_ready);
    fs::remove_file(mod_dir.join("SdvModManager.NpcLook.dll"))?;
    assert!(!e.get_save_guard_status()?.guard_ready);
    Ok(())
}

/// 场景 5：方案 A 补充，游戏退出记录加载的纯 C# 兜底模组（BiggerContainers）与已识别 CP 模组快照，
/// 彻底卸载两款模组后，进档保护依然能报出它们的中文名与“加了什么”（且二分排查期退出不记录）。
#[test]
fn save_guard_plan_a_exit_history_preserves_uninstalled_mod_names() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    // 1) 无前缀 CP 模组（存档里只有 Custom_StoryHouse / NPC Hero）
    write_cp_mod(
        &mods,
        "[1]剧情/[CP] StoryMod",
        "风起星露谷剧情扩展",
        "Author.StoryModCP",
        Some("7777"),
        json!([]),
        json!({
            "CustomLocations": [{ "Name": "Custom_StoryHouse" }],
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/Characters",
                "Entries": { "HeroNpc": { "DisplayName": "海洛" } }
            }]
        }),
    )?;
    // 2) 纯 C# 静态兜底模组（BiggerContainers，存档里无显式特征键）
    write_code_mod(
        &mods,
        "[1]功能/BiggerContainers",
        "大容量箱子扩展",
        "SummerFleur.BiggerContainers",
        Some("8888"),
    )?;

    write_save_fixture(
        &saves,
        "卸载测试_4001",
        "回声农场",
        "测试者",
        r#"<SaveGame><locations><GameLocation><name>Custom_StoryHouse</name></GameLocation></locations><player><friendshipData><item><key><string>HeroNpc</string></key><value/></item></friendshipData></player></SaveGame>"#,
        None,
    )?;

    e.install_npc_look_mod()?;
    // 首次扫描将 StoryMod 快照与样例键写入历史表
    let before_detail = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "卸载测试_4001".into(),
        force_rescan: true,
    })?;
    assert!(before_detail
        .used_mods
        .iter()
        .any(|m| m.suite_key == "nexus:7777"));

    // 模拟游戏启动前捕获上下文 + 游戏退出日志读到 Context: loaded save '卸载测试_4001'
    let ctx = e.capture_launch_save_guard_context();
    assert!(
        ctx.enabled_csharp_fallbacks
            .iter()
            .any(|m| m.suite_key == "nexus:8888"),
        "启动前应捕获已启用的纯 C# 兜底模组"
    );

    let log_file = e.logs.join("SMAPI-latest.txt");
    write_f(
        &log_file,
        "[10:00:01 INFO  SMAPI] Mods loaded and ready!\n[10:01:12 TRACE SMAPI] Context: loaded save '卸载测试_4001', starting spring 1 Y1\n[10:05:00 TRACE SMAPI] Disposing...\n",
    )?;
    let launched = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
    // 先采集启动快照，再模拟过夜保存，确保 C# 历史确实来自本次保存。
    let info = saves.join("卸载测试_4001/SaveGameInfo");
    fs::File::options()
        .write(true)
        .open(&info)?
        .set_modified(launched)?;
    let before = crash::snapshot_save_info_mtimes(&saves);
    write_f(
        &info,
        fs::read_to_string(&info)?.replace("<daysPlayed>28", "<daysPlayed>29"),
    )?;
    let _verdict = crash::record_exit_with_saves_and_context(
        &e.root,
        &e.logs,
        Some(&saves),
        Some(&before),
        Some(0),
        launched,
        30,
        Some(&ctx),
    );

    // 彻底卸载两款模组
    e.uninstall_suites(UninstallRequest {
        suite_keys: vec!["nexus:7777".into(), "nexus:8888".into()],
        include_orphan_translations: false,
        dry_run: false,
    })?;

    // 强制重扫该存档：即使两款模组已不在 Mods/ 中，依然必须准确报出中文名、类别与后果
    let after_detail = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "卸载测试_4001".into(),
        force_rescan: true,
    })?;
    assert_eq!(after_detail.uninstalled_mod_count, 2);
    assert_eq!(after_detail.missing_mod_count, 2);

    let story = after_detail
        .used_mods
        .iter()
        .find(|m| m.suite_key == "nexus:7777")
        .expect("卸载后仍应认出无前缀 CP 模组");
    assert!(!story.installed);
    assert!(!story.currently_enabled);
    assert_eq!(story.display_name, "风起星露谷剧情扩展");
    assert!(!story.save_content.is_empty());

    let bigger = after_detail
        .used_mods
        .iter()
        .find(|m| m.suite_key == "nexus:8888")
        .expect("卸载后仍应通过方案 A 历史认出纯 C# 兜底模组");
    assert!(!bigger.installed);
    assert!(!bigger.currently_enabled);
    assert_eq!(bigger.display_name, "大容量箱子扩展");
    assert_eq!(bigger.source, "manager_history");

    // save-guard.json 中也必须包含这两款已卸载模组（带中文名与后果）
    let doc = read_save_guard_json(&e);
    let used = doc["saves"]["卸载测试_4001"]["usedMods"]
        .as_array()
        .expect("usedMods 数组");
    assert!(used.iter().any(|u| {
        u["displayName"]
            .as_str()
            .is_some_and(|n| n.contains("风起星露谷剧情扩展"))
    }));
    assert!(used.iter().any(|u| {
        u["displayName"]
            .as_str()
            .is_some_and(|n| n.contains("大容量箱子扩展"))
    }));
    Ok(())
}

/// 场景 6：老独立模组（已停用）与合并新版大扩展包（已启用）声明相同角色/地点键时，
/// 优先归属已启用套件，不误报已停用旧包缺失。
#[test]
fn save_guard_shared_key_prefers_enabled_provider_over_disabled_legacy() -> Result {
    let (tmp, mut e) = sandbox()?;
    let mods = e.mods().to_owned();
    let saves = tmp.path().join("Saves");

    // 已停用的老独立包（nexus:6398，排序在前面）
    write_cp_mod(
        &mods,
        "[1]东斯卡普/.[CP] Juliet Old",
        "Juliet Old Standalone",
        "LemurKat.JulietOld",
        Some("6398"),
        json!([]),
        json!({
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/Characters",
                "Entries": {
                    "Juliet": { "DisplayName": "朱丽叶" },
                    "Jessie": { "DisplayName": "杰西" }
                }
            }]
        }),
    )?;
    // 已启用的合并新版包（East Scarp Remastered）
    write_cp_mod(
        &mods,
        "[1]东斯卡普/[CP] East Scarp Remastered",
        "East Scarp Remastered",
        "LemurKat.EastScarpNPCs",
        Some("99001"),
        json!([]),
        json!({
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/Characters",
                "Entries": {
                    "Juliet": { "DisplayName": "朱丽叶" },
                    "Jessie": { "DisplayName": "杰西" }
                }
            }]
        }),
    )?;

    write_save_fixture(
        &saves,
        "合并迁移档_5001",
        "迁移农场",
        "玩家",
        r#"<SaveGame><player><friendshipData><item><key><string>Juliet</string></key><value/></item><item><key><string>Jessie</string></key><value/></item></friendshipData></player></SaveGame>"#,
        None,
    )?;

    let detail = e.inspect_save_mods(InspectSaveModsRequest {
        save_folder: "合并迁移档_5001".into(),
        force_rescan: true,
    })?;
    assert_eq!(
        detail.missing_mod_count, 0,
        "已由新版启用包接管，不应误报旧包缺失"
    );
    assert!(detail
        .used_mods
        .iter()
        .any(|m| m.suite_key == "nexus:99001" && m.currently_enabled));
    assert!(!detail.used_mods.iter().any(|m| m.suite_key == "nexus:6398"));
    Ok(())
}

/// 真存档副本只读验证（需显式传 `SDV_REAL_GAME_DIR` 与 `SDV_REAL_SAVES_COPY_DIR` 手动 `--ignored` 运行，绝不触碰真目录）。
#[test]
#[ignore = "需手动传 SDV_REAL_GAME_DIR 与 SDV_REAL_SAVES_COPY_DIR 运行真存档只读副本验证"]
fn real_saves_accuracy_and_timing_readonly() -> Result {
    let Some(game_dir) = real_env_dir("SDV_REAL_GAME_DIR") else {
        return Ok(());
    };
    let Some(saves_copy_dir) = real_env_dir("SDV_REAL_SAVES_COPY_DIR") else {
        return Ok(());
    };
    let mods_dir = game_dir.join("Mods");
    let tmp = tempfile::tempdir()?;
    let mut cfg = config::Config::new(DetectedPaths {
        game_dir: Some(txt(&game_dir)),
        mods_dir: Some(txt(&mods_dir)),
        saves_dir: Some(txt(&saves_copy_dir)),
        ..Default::default()
    });
    cfg.public.downloads_dir = txt(tmp.path().join("Downloads"));
    let mut e = Engine::open(tmp.path().join("data"), cfg, tmp.path().join("logs"))?;
    e.game_running = || false;

    let t_lib = Instant::now();
    let suite_count = e.lib()?.suites.len();
    let adds_count = e.lib()?.suites.iter().filter(|s| s.adds_to_save).count();
    eprintln!(
        "[REAL] 库加载耗时: {} ms | 总套件: {} | adds_to_save 套件: {}",
        t_lib.elapsed().as_millis(),
        suite_count,
        adds_count
    );

    for save_folder in [
        "太阳_413137557",
        "猫咪_415343088",
        "V16AudioSandbox_457155609",
    ] {
        if !saves_copy_dir.join(save_folder).is_dir() {
            continue;
        }
        let cold = e.inspect_save_mods(InspectSaveModsRequest {
            save_folder: save_folder.into(),
            force_rescan: true,
        })?;
        let warm = e.inspect_save_mods(InspectSaveModsRequest {
            save_folder: save_folder.into(),
            force_rescan: false,
        })?;
        assert!(!cold.from_cache);
        assert!(warm.from_cache);
        assert_eq!(cold.used_mods.len(), warm.used_mods.len());

        let adds_hits = cold
            .used_mods
            .iter()
            .filter(|m| {
                e.lib()
                    .ok()
                    .and_then(|l| l.suites.iter().find(|s| s.suite_key == m.suite_key))
                    .is_some_and(|s| s.adds_to_save)
            })
            .count();
        let extra_hits = cold.used_mods.len() - adds_hits;
        eprintln!(
            "[REAL] {} ({} bytes): 合计={} (adds_to_save={}, 纯C#/动态额外={}), 缺模组={}, 首扫={}ms, 缓存命中={}ms",
            save_folder,
            cold.save_size_bytes,
            cold.used_mods.len(),
            adds_hits,
            extra_hits,
            cold.missing_mod_count,
            cold.scan_duration_ms,
            warm.scan_duration_ms
        );
        for m in &cold.used_mods {
            eprintln!(
                "  - [{}] {} (enabled={}, req={:?}) | {}",
                m.suite_key,
                m.display_name,
                m.currently_enabled,
                m.required_unique_ids,
                m.save_evidence_zh.as_deref().unwrap_or("-")
            );
        }
    }
    let sync_warm = e.sync_save_guard(SyncSaveGuardRequest {
        force_rescan: false,
    })?;
    eprintln!(
        "[REAL] sync_save_guard 全命中缓存耗时: {} ms (total={}, rescanned={}, cached={})",
        sync_warm.scan_duration_ms,
        sync_warm.total_saves,
        sync_warm.rescanned_saves,
        sync_warm.cached_saves
    );
    let sync_cold = e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
    eprintln!(
        "[REAL] sync_save_guard 并发全量重扫(索引复用)耗时: {} ms (total={}, rescanned={})",
        sync_cold.scan_duration_ms, sync_cold.total_saves, sync_cold.rescanned_saves
    );
    Ok(())
}

/// 隔离沙盒实机验证驱动（需显式传 `SDV_SG_SANDBOX_ROOT`、`SDV_SG_SANDBOX_STEP`、`SDV_REAL_GAME_DIR`）：
/// 用真实 Rust `Engine` 在隔离沙盒 `Mods/` 中安装 1.2.1、扫描已有测试档 `V16AudioSandbox_457155609`、
/// 切换方案/停用模组/启动二分排查，生成供 SMAPI 实机加载的真实 `save-guard.json`。
#[test]
#[ignore = "仅用于隔离沙盒实机验证驱动，绝不改动真实 Mods 与真存档"]
fn phaseb_sandbox_prepare_driver() -> Result {
    let Some(sandbox_root) = real_env_dir("SDV_SG_SANDBOX_ROOT") else {
        return Ok(());
    };
    let Some(game_dir) = real_env_dir("SDV_REAL_GAME_DIR") else {
        return Ok(());
    };
    let step = std::env::var("SDV_SG_SANDBOX_STEP").unwrap_or_default();
    let saves_dir = std::env::var_os("SDV_SG_SAVES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::data_dir()
                .unwrap_or_default()
                .join("StardewValley/Saves")
        });
    let sandbox_mods = sandbox_root.join("Mods");
    let data_dir = sandbox_root.join("manager_data");
    let logs_dir = sandbox_root.join("logs");
    fs::create_dir_all(&data_dir)?;
    fs::create_dir_all(&logs_dir)?;

    let mut cfg = config::Config::new(DetectedPaths {
        game_dir: Some(txt(&game_dir)),
        mods_dir: Some(txt(&sandbox_mods)),
        saves_dir: Some(txt(&saves_dir)),
        ..Default::default()
    });
    cfg.public.downloads_dir = txt(sandbox_root.join("Downloads"));
    let mut e = Engine::open(data_dir, cfg, logs_dir)?;
    e.game_running = || false;

    const TEST_SAVE: &str = "V16AudioSandbox_457155609";

    match step.as_str() {
        "mismatch" => {
            // 安装内嵌 1.2.1 内置模组并扫描生成真实 save-guard.json
            let inst = e.install_npc_look_mod()?;
            eprintln!(
                "[SANDBOX] install_npc_look_mod: {} ({:?})",
                inst.action, inst.status.installed_version
            );
            let sync = e.sync_save_guard(SyncSaveGuardRequest { force_rescan: true })?;
            eprintln!(
                "[SANDBOX] sync_save_guard: synced={}, total={}, rescanned={}, ms={}",
                sync.synced, sync.total_saves, sync.rescanned_saves, sync.scan_duration_ms
            );
            // 创建两个方案：SVE专属方案（绑定测试档）与轻量美化方案（未绑定，并设为激活）
            let p_bound = e.create_profile(CreateProfileRequest {
                name: "SVE专属方案".into(),
                description: "绑定沙盒测试存档".into(),
                color: None,
                bound_save_folder: Some(TEST_SAVE.into()),
                clone_from_profile_id: None,
            })?;
            let p_other = e.create_profile(CreateProfileRequest {
                name: "轻量美化方案".into(),
                description: "用于触发方案不一致较轻提醒".into(),
                color: None,
                bound_save_folder: None,
                clone_from_profile_id: None,
            })?;
            e.switch_profile(SwitchProfileRequest {
                profile_id: p_other.id.clone(),
                dry_run: false,
            })?;
            eprintln!(
                "[SANDBOX] step=mismatch ready: bound={} active={}",
                p_bound.name, p_other.name
            );
        }
        "missing_mod" => {
            // 切回绑定方案，同时停用该存档实际用到的 Stardew Valley Expanded
            let profiles = e.list_profiles()?;
            if let Some(p_bound) = profiles.iter().find(|p| p.name == "SVE专属方案") {
                e.switch_profile(SwitchProfileRequest {
                    profile_id: p_bound.id.clone(),
                    dry_run: false,
                })?;
            }
            let detail = e.inspect_save_mods(InspectSaveModsRequest {
                save_folder: TEST_SAVE.into(),
                force_rescan: false,
            })?;
            let sve = detail
                .used_mods
                .iter()
                .find(|m| m.display_name.contains("Stardew Valley Expanded"))
                .expect("测试存档中应识别出 Stardew Valley Expanded")
                .suite_key
                .clone();
            e.toggle_mods(ToggleModsRequest {
                target_type: "suite".into(),
                targets: vec![sve.clone()],
                enable: false,
                dry_run: false,
                cascade_dependents: false,
            })?;
            let st = e.get_save_guard_status()?;
            let sv = st
                .saves
                .iter()
                .find(|s| s.save_folder == TEST_SAVE)
                .expect("应找到测试存档摘要");
            eprintln!(
                "[SANDBOX] step=missing_mod ready: disabled={} status={} missing={:?}",
                sve, sv.status_kind, sv.missing_mod_names
            );
        }
        "bisect" => {
            // 保持方案不一致（切到轻量美化方案）并恢复 SVE 启用以便 bisect_start 有足够候选，
            // 启动二分排查后 bisectActive=true，且排查本身会停用一半模组并叠加方案不一致，但游戏内绝不能弹窗！
            let profiles = e.list_profiles()?;
            if let Some(p_other) = profiles.iter().find(|p| p.name == "轻量美化方案") {
                e.switch_profile(SwitchProfileRequest {
                    profile_id: p_other.id.clone(),
                    dry_run: false,
                })?;
            }
            let st = e.bisect_start(BisectStartRequest {
                symptom: "save_crash".into(),
                scope: "all".into(),
                recent_days: None,
            })?;
            let sg = e.get_save_guard_status()?;
            assert!(sg.bisect_active, "二分排查期间 bisect_active 必须为 true");
            eprintln!(
                "[SANDBOX] step=bisect ready: round={} paused={} bisect_active={}",
                st.round_number,
                st.paused.len(),
                sg.bisect_active
            );
        }
        other => panic!("未知 SDV_SG_SANDBOX_STEP: {other}"),
    }

    let sg_path = sandbox_mods
        .join(npc_look::BUILTIN_MOD_DIR_NAME)
        .join(save_guard::SAVE_GUARD_FILE_NAME);
    let raw = fs::read_to_string(&sg_path)?;
    let doc: Value = serde_json::from_str(&raw)?;
    eprintln!(
        "[SANDBOX] save-guard.json: bisectActive={}, activeProfileName={:?}, testSaveUsedMods={}",
        doc["bisectActive"],
        doc["activeProfileName"],
        doc["saves"][TEST_SAVE]["usedMods"]
            .as_array()
            .map_or(0, Vec::len)
    );
    Ok(())
}
