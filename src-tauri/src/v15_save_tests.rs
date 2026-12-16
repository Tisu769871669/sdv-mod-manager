//! V1.5 后端第二阶段（B1）：F1 存档安全 A 与 F4 汉化总览的夹具单元测试及真实库生产接口只读校验。

use super::*;
use std::time::{Duration, SystemTime};

fn write_cp_mod(
    e: &Engine,
    rel_dir: &str,
    uid: &str,
    name: &str,
    update_keys: Value,
    content_json: Value,
) -> Result {
    let dir = e.mods().join(rel_dir);
    file(
        dir.join("manifest.json"),
        json!({
            "Name": name,
            "Author": "TestAuthor",
            "Version": "1.0.0",
            "UniqueID": uid,
            "UpdateKeys": update_keys,
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    file(dir.join("content.json"), content_json.to_string())
}

#[test]
fn f1_cp_vanilla_vs_custom_keys_target_field_and_examples() -> Result {
    let (_t, mut e) = sandbox()?;

    // 0. 前置框架 Content Patcher
    file(
        e.mods().join("[1]前置/ContentPatcher/manifest.json"),
        json!({
            "Name": "Content Patcher",
            "Author": "Pathoschild",
            "Version": "2.4.0",
            "UniqueID": "Pathoschild.ContentPatcher",
            "EntryDll": "ContentPatcher.dll",
            "UpdateKeys": ["Nexus:1915"]
        })
        .to_string(),
    )?;

    // 1. 只修改 1.6 原版非数字字符串键（Carrot / FishSmoker / AbigailPortrait / Barn）的美化与平衡模组 -> 不算新增存档内容
    write_cp_mod(
        &e,
        "[1]美化包/Vanilla16Tweaks",
        "test.vanilla16tweaks",
        "Vanilla 1.6 Tweaks",
        json!(["Nexus:90001"]),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Objects",
                    "Entries": {
                        "Carrot": { "Price": 80 },
                        "Book_Artifact": { "Price": 500 }
                    }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/BigCraftables",
                    "Entries": {
                        "FishSmoker": { "Price": 2000 }
                    }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/Furniture",
                    "Entries": {
                        "AbigailPortrait": "AbigailPortrait/painting/1 1/1 1/1/250/-1/[LocalizedText Strings\\Furniture:AbigailPortrait]/0/LooseSprites\\Cursors_1_6"
                    }
                }
            ]
        }),
    )?;

    // 2. 带非空 TargetField 的建筑皮肤/角色季节换装模组 -> 仅修改已有实体的内部子字段，不算新增存档内容
    write_cp_mod(
        &e,
        "[1]美化包/SeasonalSkinPack",
        "test.seasonalskins",
        "Seasonal Skin Pack",
        json!(["Nexus:90002"]),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Buildings",
                    "TargetField": ["Barn", "Skins"],
                    "Entries": {
                        "test.seasonalskins_CuteBarn": { "Id": "test.seasonalskins_CuteBarn" }
                    }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "TargetField": ["Abigail", "Appearance"],
                    "Entries": {
                        "test.seasonalskins_Spring": { "Id": "test.seasonalskins_Spring" }
                    }
                }
            ]
        }),
    )?;

    // 3. 真正新增物品、巨型作物、建筑、PIF 室内房间、农场类型与农场动物的内容扩展（含静态 Include 与 i18n 中文显示名）
    write_cp_mod(
        &e,
        "[1]大型拓展/SweetExpansion",
        "test.sweetexpansion",
        "Sweet Expansion",
        json!(["Nexus:90003"]),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Objects",
                    "Entries": {
                        "{{ModId}}_StrawberryCake": {
                            "Name": "{{ModId}}_StrawberryCake",
                            "DisplayName": "{{i18n:cake.name}}"
                        },
                        "{{ModId}}_MatchaLatte": {
                            "Name": "{{ModId}}_MatchaLatte",
                            "DisplayName": "抹茶拿铁"
                        }
                    }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/GiantCrops",
                    "Entries": {
                        "{{ModId}}_GiantBerry": { "FromItemId": "(O)400" }
                    }
                },
                {
                    "Action": "Include",
                    "FromFile": "assets/rooms_and_buildings.json"
                }
            ]
        }),
    )?;
    file(
        e.mods().join("[1]大型拓展/SweetExpansion/i18n/zh.json"),
        json!({
            "cake.name": "草莓奶油蛋糕",
            "room.name": "秘密甜品温室"
        })
        .to_string(),
    )?;
    file(
        e.mods()
            .join("[1]大型拓展/SweetExpansion/i18n/default.json"),
        json!({
            "cake.name": "Strawberry Cream Cake",
            "room.name": "Secret Dessert Greenhouse"
        })
        .to_string(),
    )?;
    file(
        e.mods()
            .join("[1]大型拓展/SweetExpansion/assets/rooms_and_buildings.json"),
        json!({
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "DLX.PIF/Farms",
                    "Entries": {
                        "{{ModId}}_DessertRoom": {
                            "Id": "{{ModId}}_DessertRoom",
                            "DisplayName": "{{i18n:room.name}}"
                        }
                    }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/Buildings",
                    "Entries": {
                        "{{ModId}}_Bakery": {
                            "Name": "{{ModId}}_Bakery",
                            "DisplayName": "甜品烘焙坊"
                        }
                    }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/AdditionalFarms",
                    "Entries": {
                        "{{ModId}}_SweetFarm": {
                            "Id": "{{ModId}}_SweetFarm",
                            "DisplayName": "蜜糖农场"
                        }
                    }
                },
                {
                    "Action": "EditData",
                    "Target": "Data/FarmAnimals",
                    "Entries": {
                        "{{ModId}}_PinkCow": {
                            "DisplayName": "草莓奶牛"
                        }
                    }
                }
            ]
        })
        .to_string(),
    )?;

    // 4. 跨模组联动美化补丁（仅修改 test.sweetexpansion 已有的键，且无自有新键）-> 不算新增存档内容
    write_cp_mod(
        &e,
        "[1]美化包/SweetExpansionRetexture",
        "otherauthor.sweetretex",
        "Sweet Expansion Retexture",
        json!(["Nexus:90004"]),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Buildings",
                    "Entries": {
                        "test.sweetexpansion_Bakery": { "Texture": "Buildings/RetexBakery" }
                    }
                }
            ]
        }),
    )?;

    // 5. 独立的汉化模组（即便对自定义键写 DisplayName 汉化，也不应算作新增存档内容）
    let tr_dir = e.mods().join("[1]汉化/[CP] Sweet Expansion 汉化");
    file(
        tr_dir.join("manifest.json"),
        json!({
            "Name": "Sweet Expansion 汉化",
            "Author": "Translator",
            "Version": "1.0.0",
            "UniqueID": "translator.sweetexpansion.zh",
            "Dependencies": [{ "UniqueID": "test.sweetexpansion", "IsRequired": true }],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    file(
        tr_dir.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Objects",
                    "Entries": {
                        "translator.sweetexpansion.zh_Dummy": { "DisplayName": "测试汉化" }
                    }
                }
            ]
        })
        .to_string(),
    )?;

    let all = e.list_suites(Default::default())?;
    let by_key: HashMap<_, _> = all
        .items
        .iter()
        .map(|s| (s.suite_key.as_str(), s))
        .collect();

    assert!(!by_key["nexus:90001"].adds_to_save);
    assert!(by_key["nexus:90001"].save_content.is_empty());
    assert!(!by_key["nexus:90002"].adds_to_save);
    assert!(!by_key["nexus:90004"].adds_to_save);
    assert!(!by_key["uid:translator.sweetexpansion.zh"].adds_to_save);

    let sweet = by_key["nexus:90003"];
    assert!(sweet.adds_to_save);
    let cats: HashMap<&str, &SaveContentEntry> = sweet
        .save_content
        .iter()
        .map(|x| (x.category.as_str(), x))
        .collect();

    assert_eq!(cats["items"].count, 2);
    assert_eq!(cats["items"].summary_zh, "新增 2 种物品");
    assert!(cats["items"].examples.contains(&"草莓奶油蛋糕".to_owned()));
    assert!(cats["items"].examples.contains(&"抹茶拿铁".to_owned()));

    // 6480's Giant Crops 同类 Data/GiantCrops 归到 crops（作物或果树）
    assert_eq!(cats["crops"].count, 1);
    assert_eq!(cats["crops"].label_zh, "作物或果树");

    // 仅含 DLX.PIF/Farms 时大白话提示「新增室内房间 1 处」并解析中文房间名
    assert_eq!(cats["locations"].count, 1);
    assert_eq!(cats["locations"].summary_zh, "新增室内房间 1 处");
    assert_eq!(cats["locations"].examples, vec!["秘密甜品温室"]);

    assert_eq!(cats["buildings"].count, 1);
    assert_eq!(cats["buildings"].examples, vec!["甜品烘焙坊"]);
    assert_eq!(cats["farms"].count, 1);
    assert_eq!(cats["farms"].examples, vec!["蜜糖农场"]);
    assert_eq!(cats["other"].count, 1);
    assert_eq!(cats["other"].examples, vec!["草莓奶牛"]);

    // 验证 SuiteQuery.adds_to_save_only 过滤
    let only_save = e.list_suites(SuiteQuery {
        adds_to_save_only: Some(true),
        ..Default::default()
    })?;
    assert_eq!(only_save.total, 1);
    assert_eq!(only_save.items[0].suite_key, "nexus:90003");

    Ok(())
}

#[test]
fn f1_ja_npc_and_csharp_static_fallbacks() -> Result {
    let (_t, mut e) = sandbox()?;

    // 1. Json Assets 内容包（带 NameLocalization.zh）
    let ja_dir = e.mods().join("[1]食物/[JA] Berry Pack");
    file(
        ja_dir.join("manifest.json"),
        json!({
            "Name": "[JA] Berry Pack",
            "Author": "Baker",
            "Version": "1.0.0",
            "UniqueID": "baker.berrypack.ja",
            "UpdateKeys": ["Nexus:91001"],
            "ContentPackFor": { "UniqueID": "spacechase0.JsonAssets" }
        })
        .to_string(),
    )?;
    file(
        ja_dir.join("Objects/BlueberryTart/object.json"),
        json!({
            "Name": "Blueberry Tart",
            "NameLocalization": { "zh": "蓝莓蛋挞" }
        })
        .to_string(),
    )?;
    file(
        ja_dir.join("Crops/GoldenBerry/crop.json"),
        json!({
            "Name": "Golden Berry",
            "NameLocalization": { "zh": "黄金浆果" }
        })
        .to_string(),
    )?;

    // 2. 模组新增角色（复用角色图鉴 list_npcs，不重复手写第二套 NPC 规则）
    let npc_dir = e.mods().join("[1]NPC/[CP] Alissa");
    file(
        npc_dir.join("manifest.json"),
        json!({
            "Name": "Alissa Custom NPC",
            "Author": "NpcMaker",
            "Version": "1.0.0",
            "UniqueID": "npcmaker.alissa",
            "UpdateKeys": ["Nexus:91002"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    file(
        npc_dir.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "Entries": {
                        "Alissa": {
                            "DisplayName": "艾莉莎",
                            "CanSocialize": true,
                            "Home": [{ "Id": "Default", "Location": "Town", "Tile": { "X": 20, "Y": 20 } }]
                        }
                    }
                },
                {
                    "Action": "Load",
                    "Target": "Characters/Dialogue/Alissa",
                    "FromFile": "assets/dialogue.json"
                }
            ]
        })
        .to_string(),
    )?;
    file(
        npc_dir.join("assets/dialogue.json"),
        json!({ "Mon": "你好呀！" }).to_string(),
    )?;

    // 3. 全部拍板采纳的纯 C# 模组静态兜底项（各自带具体的大白话后果）
    let csharp_cases = [
        (
            "Pathoschild.TractorMod",
            "Tractor Mod",
            "1401",
            "拖拉机车库",
        ),
        ("maxmakesmods.deepwoodsmod", "Deep Woods", "2571", "深林"),
        ("d5a1lamdtd.MarketTown", "Market Town", "19309", "集市摊位"),
        (
            "SummerFleur.BiggerContainers",
            "Bigger Containers",
            "35905",
            "扩容箱子",
        ),
        (
            "furyx639.UnlimitedStorage",
            "Unlimited Storage",
            "30323",
            "多出来的页面和格子",
        ),
        (
            "furyx639.ExpandedStorage",
            "Expanded Storage",
            "7431",
            "扩容箱子",
        ),
        ("bcmpinc.WearMoreRings", "Wear More Rings", "3214", "戒指栏"),
    ];
    for (uid, name, nid, _) in csharp_cases {
        file(
            e.mods().join(format!("[1]功能性/{name}/manifest.json")),
            json!({
                "Name": name,
                "Author": "CSharpAuthor",
                "Version": "1.0.0",
                "UniqueID": uid,
                "EntryDll": "Mod.dll",
                "UpdateKeys": [format!("Nexus:{nid}")]
            })
            .to_string(),
        )?;
    }

    let list = e.list_suites(Default::default())?;
    let by_key: HashMap<_, _> = list
        .items
        .iter()
        .map(|s| (s.suite_key.as_str(), s))
        .collect();

    let ja = by_key["nexus:91001"];
    assert!(ja.adds_to_save);
    assert!(ja
        .save_content
        .iter()
        .any(|x| x.category == "items" && x.count == 1 && x.examples == vec!["蓝莓蛋挞"]));
    assert!(ja
        .save_content
        .iter()
        .any(|x| x.category == "crops" && x.count == 1 && x.examples == vec!["黄金浆果"]));

    let npc_suite = by_key["nexus:91002"];
    assert!(npc_suite.adds_to_save);
    assert!(npc_suite
        .save_content
        .iter()
        .any(|x| x.category == "npcs" && x.summary_zh == "新增角色：艾莉莎"));

    for (_, _, nid, expected_kw) in csharp_cases {
        let sk = format!("nexus:{nid}");
        let s = by_key[sk.as_str()];
        assert!(s.adds_to_save, "{sk} 应命中纯 C# 静态兜底表");
        assert_eq!(s.save_content.len(), 1);
        assert!(
            s.save_content[0].summary_zh.contains(expected_kw),
            "{sk} 后果文案不够具体: {}",
            s.save_content[0].summary_zh
        );
    }

    Ok(())
}

#[test]
fn f1_risk_previews_across_toggle_uninstall_profile_and_exclusive_group() -> Result {
    let (t, mut e) = sandbox()?;

    // 准备一个真实形态的存档目录，供激活方案绑定
    file(
        t.path().join("Saves/太阳_413137557/SaveGameInfo"),
        "<Farmer><name>阿太阳</name><farmName>太阳</farmName><daysPlayed>56</daysPlayed></Farmer>",
    )?;

    // 前置框架 PIF + 依赖它的 PIF 房间包（测 cascade 风险）+ 农场地图 A/B（测互斥组风险）+ 纯美化包（测零风险）
    file(
        e.mods().join("[1]PIF/PersonalIndoorFarm/manifest.json"),
        json!({
            "Name": "PIF - Personal Rooms",
            "Author": "DLX",
            "Version": "1.0.0",
            "UniqueID": "DLX.PIF",
            "EntryDll": "PIF.dll",
            "UpdateKeys": ["Nexus:20537"]
        })
        .to_string(),
    )?;
    file(
        e.mods().join("[1]前置/ContentPatcher/manifest.json"),
        json!({
            "Name": "Content Patcher",
            "Author": "Pathoschild",
            "Version": "2.4.0",
            "UniqueID": "Pathoschild.ContentPatcher",
            "EntryDll": "ContentPatcher.dll",
            "UpdateKeys": ["Nexus:1915"]
        })
        .to_string(),
    )?;

    // PIF 房间包（依赖 DLX.PIF）
    file(
        e.mods().join("[1]PIF/SecretGreenhouse/manifest.json"),
        json!({
            "Name": "SecretGreenhouse",
            "Author": "RoomAuthor",
            "Version": "1.0.0",
            "UniqueID": "room.secretgreenhouse",
            "UpdateKeys": ["Nexus:20540"],
            "Dependencies": [{ "UniqueID": "DLX.PIF", "IsRequired": true }],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    file(
        e.mods().join("[1]PIF/SecretGreenhouse/content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "DLX.PIF/Farms",
                "Entries": { "room.secretgreenhouse_Main": { "DisplayName": "秘密温室" } }
            }]
        })
        .to_string(),
    )?;

    // 两个农场地图（农场 A 当前启用，农场 B 当前停用）
    write_cp_mod(
        &e,
        "[1]农场地图/FarmMapA",
        "farm.map.a",
        "Farm Map A",
        json!(["Nexus:92001"]),
        json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AdditionalFarms",
                "Entries": { "farm.map.a_Slot": { "Id": "farm.map.a_Slot", "DisplayName": "星溪农场" } }
            }]
        }),
    )?;
    write_cp_mod(
        &e,
        "[1]农场地图/.FarmMapB",
        "farm.map.b",
        "Farm Map B",
        json!(["Nexus:92002"]),
        json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Data/AdditionalFarms",
                "Entries": { "farm.map.b_Slot": { "Id": "farm.map.b_Slot", "DisplayName": "月影农场" } }
            }]
        }),
    )?;

    // 纯贴图美化包
    write_cp_mod(
        &e,
        "[1]美化包/PureCosmetic",
        "pure.cosmetic",
        "Pure Cosmetic",
        json!(["Nexus:92003"]),
        json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "Load",
                "Target": "Portraits/Abigail",
                "FromFile": "assets/Abigail.png"
            }]
        }),
    )?;

    // 创建绑定「太阳_413137557」的当前方案 A 并激活
    let prof_a = e.create_profile(CreateProfileRequest {
        name: "全扩展方案".into(),
        bound_save_folder: Some("太阳_413137557".into()),
        ..Default::default()
    })?;
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_a.id.clone(),
        dry_run: false,
    })?;

    // 1. 停用纯美化包 -> save_content_risks 为空
    let cosmetic_impact = e.preview_disable_impact(DisableImpactRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:92003".into()],
    })?;
    assert!(cosmetic_impact.save_content_risks.is_empty());
    assert_eq!(
        cosmetic_impact.active_bound_save_folder.as_deref(),
        Some("太阳_413137557")
    );
    assert_eq!(
        cosmetic_impact.active_bound_save_farm_name.as_deref(),
        Some("太阳")
    );

    // 2. 停用前置 DLX.PIF -> 连带捕获下游 SecretGreenhouse（cascade）
    let pif_impact = e.preview_disable_impact(DisableImpactRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:20537".into()],
    })?;
    assert_eq!(pif_impact.save_content_risks.len(), 1);
    assert_eq!(pif_impact.save_content_risks[0].suite_key, "nexus:20540");
    assert_eq!(pif_impact.save_content_risks[0].reason_kind, "cascade");
    assert_eq!(
        pif_impact.save_content_risks[0].via_suite_name.as_deref(),
        Some("PIF - Personal Rooms")
    );

    // 3. toggle_mods(dry_run: true) 返回 direct 风险且不落盘改名
    let tog_dry = e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:20540".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: true,
    })?;
    assert!(tog_dry.job_id.is_none());
    assert_eq!(tog_dry.save_content_risks.len(), 1);
    assert_eq!(tog_dry.save_content_risks[0].reason_kind, "direct");
    assert!(e.mods().join("[1]PIF/SecretGreenhouse").is_dir());

    // 4. 方案切换 dry_run：先捕获一个停用了 SecretGreenhouse 的轻量方案 B，再切回方案 A 后做 dry_run 预览
    e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:20540".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    let prof_b = e.create_profile(CreateProfileRequest {
        name: "轻量方案".into(),
        ..Default::default()
    })?;
    e.switch_profile(SwitchProfileRequest {
        profile_id: prof_a.id.clone(),
        dry_run: false,
    })?;

    let sw_dry = e.switch_profile(SwitchProfileRequest {
        profile_id: prof_b.id.clone(),
        dry_run: true,
    })?;
    assert!(sw_dry.job_id.is_none());
    assert_eq!(sw_dry.disabled_count, 1);
    assert_eq!(sw_dry.save_content_risks.len(), 1);
    assert_eq!(sw_dry.save_content_risks[0].suite_key, "nexus:20540");
    assert_eq!(
        sw_dry.active_bound_save_folder.as_deref(),
        Some("太阳_413137557")
    );
    assert_eq!(sw_dry.active_bound_save_farm_name.as_deref(), Some("太阳"));

    // 5. 互斥组切换 dry_run：从启用的 FarmMapA 切到停用的 FarmMapB，应提示 FarmMapA 的存档风险
    e.save_exclusive_group(SaveExclusiveGroupRequest {
        id: Some("farm_maps".into()),
        name: "农场地图".into(),
        member_suite_keys: vec!["nexus:92001".into(), "nexus:92002".into()],
        allow_none: true,
        ..Default::default()
    })?;
    let ex_dry = e.select_exclusive_option(SelectExclusiveOptionRequest {
        group_id: "farm_maps".into(),
        selected_suite_key: Some("nexus:92002".into()),
        dry_run: true,
    })?;
    assert_eq!(ex_dry.save_content_risks.len(), 1);
    assert_eq!(ex_dry.save_content_risks[0].suite_key, "nexus:92001");

    // 6. 卸载预览 dry_run：不写回收站、不记事务，仅返回风险与孤儿汉化
    let jobs_before = e.list_jobs()?.len();
    let un_dry = e.uninstall_suites(UninstallRequest {
        suite_keys: vec!["nexus:20540".into()],
        include_orphan_translations: false,
        dry_run: true,
    })?;
    assert!(un_dry.dry_run);
    assert_eq!(un_dry.save_content_risks.len(), 1);
    assert_eq!(un_dry.save_content_risks[0].suite_key, "nexus:20540");
    assert!(e.list_trash()?.is_empty());
    assert_eq!(e.list_jobs()?.len(), jobs_before);
    assert!(e.mods().join("[1]PIF/SecretGreenhouse").is_dir());

    Ok(())
}

#[test]
fn f4_localization_overview_eight_groups_and_pairing_accounting() -> Result {
    let (_t, mut e) = sandbox()?;

    // 排除项：SMAPI 自带组件 + 管家内置组件
    file(
        e.mods().join("ConsoleCommands/manifest.json"),
        json!({
            "Name": "Console Commands",
            "Author": "SMAPI",
            "Version": "4.5.2",
            "UniqueID": "SMAPI.ConsoleCommands",
            "EntryDll": "ConsoleCommands.dll"
        })
        .to_string(),
    )?;
    file(
        e.mods().join("SdvModManager.NpcLook/manifest.json"),
        json!({
            "Name": "模组管家·NPC 外观选择",
            "Author": "SDV Mod Manager",
            "Version": "0.1.0",
            "UniqueID": "SdvModManager.NpcLook",
            "EntryDll": "SdvModManager.NpcLook.dll"
        })
        .to_string(),
    )?;

    // 第 1 类：作者自带中文（builtin_i18n，无外部配对）
    let m1 = e.mods().join("[1]功能性/BuiltinZhMod");
    file(
        m1.join("manifest.json"),
        json!({
            "Name": "Builtin Zh Mod",
            "Author": "ForeignAuthor",
            "Version": "1.0.0",
            "UniqueID": "test.builtin.zh",
            "UpdateKeys": ["Nexus:93001"]
        })
        .to_string(),
    )?;
    file(
        m1.join("i18n/default.json"),
        json!({"hello": "Hello"}).to_string(),
    )?;
    file(
        m1.join("i18n/zh.json"),
        json!({"hello": "你好"}).to_string(),
    )?;

    // 第 2 类：发在 N 网、填拼音作者名的国人原创中文模组（无外部配对）
    let m2 = e.mods().join("[1]美化包/CatValleyUI");
    file(
        m2.join("manifest.json"),
        json!({
            "Name": "猫露谷界面美化 Cat UI",
            "Author": "qiyitu",
            "Version": "1.0.0",
            "UniqueID": "qiyitu.catui",
            "UpdateKeys": ["Nexus:93002"]
        })
        .to_string(),
    )?;
    file(
        m2.join("i18n/zh.json"),
        json!({"title": "猫露谷"}).to_string(),
    )?;

    // 第 3 类：管家同秒安装本体+外部覆盖汉化（zh.json 未晚于 manifest 1 小时，但有已登记覆盖配对）
    let m3 = e.mods().join("[1]功能性/PairedSameSecondMod");
    file(
        m3.join("manifest.json"),
        json!({
            "Name": "Paired Same Second Mod",
            "Author": "Author3",
            "Version": "1.2.0",
            "UniqueID": "test.paired.samesecond",
            "UpdateKeys": ["Nexus:93003"]
        })
        .to_string(),
    )?;
    file(
        m3.join("i18n/default.json"),
        json!({"k": "Value"}).to_string(),
    )?;
    file(m3.join("i18n/zh.json"), json!({"k": "译文"}).to_string())?;
    e.save_pairing(SavePairingRequest {
        suite_key: "nexus:93003".into(),
        translation_kind: "i18n_overlay".into(),
        source_type: "nexus".into(),
        source_id: "99999".into(),
        translation_name: "Paired Same Second 汉化".into(),
        translation_url: "https://www.nexusmods.com/stardewvalley/mods/99999".into(),
        ..Default::default()
    })?;

    // 第 4 类：外部覆盖汉化但未登记来源（zh.json 比 manifest.json 晚 2 小时）
    let m4 = e.mods().join("[1]功能性/UnpairedOverlayMod");
    let m4_manifest = m4.join("manifest.json");
    file(
        &m4_manifest,
        json!({
            "Name": "Unpaired Overlay Mod",
            "Author": "Author4",
            "Version": "1.0.0",
            "UniqueID": "test.unpaired.overlay",
            "UpdateKeys": ["Nexus:93004"]
        })
        .to_string(),
    )?;
    let two_hours_ago = SystemTime::now() - Duration::from_secs(7200);
    fs::File::options()
        .write(true)
        .open(&m4_manifest)?
        .set_modified(two_hours_ago)?;
    file(
        m4.join("i18n/zh.json"),
        json!({"k": "后盖上的中文"}).to_string(),
    )?;

    // 第 5 类：独立的汉化模组
    let m5 = e.mods().join("[1]汉化/[CP] Some Mod Translation");
    file(
        m5.join("manifest.json"),
        json!({
            "Name": "Some Mod 汉化",
            "Author": "Translator",
            "Version": "1.0.0",
            "UniqueID": "test.standalone.tr",
            "Dependencies": [{ "UniqueID": "test.builtin.zh" }]
        })
        .to_string(),
    )?;

    // 第 6 类：直接改了中文（content.json 里直写中文且无 zh.json；注意英文模组名不含 CN 字样以免触发独立汉化规则）
    write_cp_mod(
        &e,
        "[1]拓展/DirectStoryMod",
        "test.direct.story",
        "Direct Story Mod",
        json!(["Nexus:93006"]),
        json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "Strings/UI",
                "Entries": { "Greeting": "直接写进内容文件的中文问候" }
            }]
        }),
    )?;

    // 第 7 类：没有文字的纯框架/纯贴图模组
    file(
        e.mods().join("[1]前置/PureFramework/manifest.json"),
        json!({
            "Name": "Pure Framework",
            "Author": "Dev",
            "Version": "1.0.0",
            "UniqueID": "test.pure.framework",
            "EntryDll": "Framework.dll",
            "UpdateKeys": ["Nexus:93007"]
        })
        .to_string(),
    )?;

    // 第 8 类 A：带 i18n/default.json 的未汉化模组 -> has_i18n_default == true
    let m8a = e.mods().join("[1]功能性/UntranslatedDictMod");
    file(
        m8a.join("manifest.json"),
        json!({
            "Name": "Untranslated Dict Mod",
            "Author": "Author8A",
            "Version": "1.0.0",
            "UniqueID": "test.untranslated.dict",
            "UpdateKeys": ["Nexus:93008"]
        })
        .to_string(),
    )?;
    file(
        m8a.join("i18n/default.json"),
        json!({ "cfg.title": "Enable Fast Harvest", "cfg.desc": "Harvest crops faster" })
            .to_string(),
    )?;

    // 第 8 类 B：无 i18n/default.json，但在 CP content.json 里直写英文 DisplayName -> has_i18n_default == false
    write_cp_mod(
        &e,
        "[1]PIF/UntranslatedCpRoom",
        "test.untranslated.cproom",
        "Untranslated CP Room",
        json!(["Nexus:93009"]),
        json!({
            "Format": "2.0.0",
            "Changes": [{
                "Action": "EditData",
                "Target": "DLX.PIF/Farms",
                "Entries": {
                    "test.untranslated.cproom_Cellar": {
                        "DisplayName": "Cozy Stone Cellar"
                    }
                }
            }]
        }),
    )?;

    let ov = e.get_localization_overview()?;
    assert_eq!(ov.excluded_builtin_count, 2);
    assert_eq!(ov.total_suites, 9);
    assert_eq!(ov.total_pairings, 1);
    assert_eq!(ov.groups.len(), 8);

    let counts: Vec<u64> = ov.groups.iter().map(|g| g.count).collect();
    assert_eq!(counts, vec![1, 1, 1, 1, 1, 1, 1, 2]);
    assert_eq!(counts.iter().sum::<u64>(), ov.total_suites);

    let g3 = &ov.groups[2];
    assert_eq!(g3.kind, "overlay_paired");
    assert_eq!(g3.items[0].suite_key, "nexus:93003");
    assert_eq!(g3.items[0].pairing_count, 1);

    let g8 = &ov.groups[7];
    assert_eq!(g8.kind, "untranslated_with_text");
    let item_dict = g8
        .items
        .iter()
        .find(|x| x.suite_key == "nexus:93008")
        .unwrap();
    assert!(item_dict.has_i18n_default);
    assert_eq!(item_dict.missing_zh_keys, 2);

    let item_cp = g8
        .items
        .iter()
        .find(|x| x.suite_key == "nexus:93009")
        .unwrap();
    assert!(!item_cp.has_i18n_default);

    Ok(())
}

#[test]
#[ignore = "V1.5 第二阶段真实库只读回归（需 SDV_REAL_DATA_DIR，可选 SDV_REAL_GAME_DIR），验证 F1+F4 生产实现与零写入"]
fn real_v15_f1_f4_production_read_only() -> Result {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let Some(data_dir) = real_env_dir("SDV_REAL_DATA_DIR") else {
        return Ok(());
    };
    let game = real_env_dir("SDV_REAL_GAME_DIR")
        .or_else(|| config::detect().game_dir.map(PathBuf::from))
        .ok_or_else(|| AppError::not_found("未找到游戏根目录"))?;
    let mods_dir = game.join("Mods");
    let saves_dir = dirs::data_dir()
        .ok_or_else(invalid)?
        .join("StardewValley/Saves");
    let roots = [mods_dir.as_path(), saves_dir.as_path(), data_dir.as_path()];
    let snapshot = || -> AppResult<Vec<_>> {
        roots
            .iter()
            .map(|root| {
                let entries = mods_snapshot(root)?;
                let mut hash = DefaultHasher::new();
                entries.hash(&mut hash);
                Ok((entries, hash.finish()))
            })
            .collect()
    };

    let (_tmp, mut e) = sandbox()?;
    for root in roots {
        assert!(root.is_dir() && !e.root.starts_with(root));
    }
    let before = snapshot()?;

    // 复制正式版 manager.db 与 manager.db-wal 到临时目录只读导入，绝不读取 settings.json，绝不触碰真实目录
    let ro_db_dir = _tmp.path().join("ro_real_db");
    fs::create_dir_all(&ro_db_dir)?;
    for fname in ["manager.db", "manager.db-wal"] {
        let src = data_dir.join(fname);
        if src.is_file() {
            fs::copy(&src, ro_db_dir.join(fname))?;
        }
    }
    {
        let src_conn = rusqlite::Connection::open(ro_db_dir.join("manager.db"))?;
        e.db.transaction(|| {
            for table in [
                "remote",
                "translation_pairings",
                "deferred_suites",
                "suite_tags",
                "profiles",
                "profile_states",
            ] {
                let mut stmt = src_conn.prepare(&format!("SELECT id, body FROM {table}"))?;
                let rows =
                    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                for row in rows {
                    let (k, body) = row?;
                    e.db.0.execute(
                        &format!("INSERT OR REPLACE INTO {table}(id, body) VALUES (?1, ?2)"),
                        [&k, &body],
                    )?;
                }
            }
            Ok(())
        })?;
    }

    e.cfg.public.game_dir = txt(&game);
    e.cfg.public.mods_dir = txt(&mods_dir);
    e.cfg.public.saves_dir = txt(&saves_dir);
    e.logs = config::logs();

    let t0 = Instant::now();
    let f1_suites = e.list_suites(SuiteQuery {
        adds_to_save_only: Some(true),
        ..Default::default()
    })?;
    let f1_cold_ms = t0.elapsed().as_millis();

    let t1 = Instant::now();
    let f4 = e.get_localization_overview()?;
    let f4_ms = t1.elapsed().as_millis();

    let f4_counts: Vec<u64> = f4.groups.iter().map(|g| g.count).collect();
    let f4_pairings_by_group: Vec<(u32, String, u64)> = f4
        .groups
        .iter()
        .map(|g| {
            (
                g.order,
                g.kind.clone(),
                g.items.iter().map(|i| i.pairing_count).sum::<u64>(),
            )
        })
        .collect();
    let pairing_sum: u64 = f4_pairings_by_group.iter().map(|x| x.2).sum();
    let with_examples = f1_suites
        .items
        .iter()
        .filter(|s| s.save_content.iter().any(|c| !c.examples.is_empty()))
        .count();
    let g8_with_default = f4.groups[7]
        .items
        .iter()
        .filter(|i| i.has_i18n_default)
        .count();

    println!(
        "=== PRODUCTION V1.5 F1+F4 REAL DRYRUN ===\nF1 adds_to_save total={} (with_examples={with_examples}, cold_ms={f1_cold_ms}ms)",
        f1_suites.total
    );
    for s in f1_suites.items.iter().filter(|s| {
        matches!(
            s.suite_key.as_str(),
            "nexus:1401"
                | "nexus:2571"
                | "nexus:19309"
                | "nexus:35905"
                | "nexus:30323"
                | "nexus:7431"
                | "nexus:3214"
                | "nexus:5221"
                | "nexus:8265"
                | "nexus:35690"
                | "nexus:17674"
                | "nexus:20540"
                | "nexus:7286"
        )
    }) {
        println!(
            "  F1 sample: {} ({}) -> {:?}",
            s.suite_key, s.display_name, s.save_content
        );
    }

    println!(
        "F4 total_suites={} excluded_builtin={} total_pairings={} pairing_sum={pairing_sum} (ms={f4_ms}ms)",
        f4.total_suites, f4.excluded_builtin_count, f4.total_pairings
    );
    println!("F4 group counts (1..=8): {f4_counts:?}");
    println!("F4 pairings by group: {f4_pairings_by_group:?}");
    println!(
        "F4 group 8 has_i18n_default=true: {g8_with_default}/{}",
        f4.groups[7].count
    );

    let ov = e.get_overview()?;
    println!(
        "F5 overview counts: enabled={} disabled={} partial={} total={}",
        ov.counts.enabled_suites,
        ov.counts.disabled_suites,
        ov.counts.partial_suites,
        ov.counts.total_suites
    );

    // 验证与拍板口径完全一致：F1 119（CP/JA/NPC） + 7（纯 C# 静态兜底） = 126；F4 8 类；F5 计数 358/32/2
    assert_eq!(f1_suites.total, 126);
    assert_eq!(f4.total_suites, 389);
    assert_eq!(f4.excluded_builtin_count, 3);
    assert_eq!(f4.total_pairings, 113);
    assert_eq!(pairing_sum, 113);
    assert_eq!(f4_counts, vec![105, 4, 101, 11, 4, 14, 126, 24]);
    // 24 个第 8 类套件中：17 个含非空 i18n/default.json，7 个仅在 CP content.json 中直写英文文本
    assert_eq!(g8_with_default, 17);
    assert_eq!(
        (
            ov.counts.enabled_suites,
            ov.counts.disabled_suites,
            ov.counts.partial_suites
        ),
        (358, 32, 2)
    );

    let after = snapshot()?;
    for ((name, (paths, hash)), (post, post_hash)) in
        ["Mods", "Saves", "data"].into_iter().zip(before).zip(after)
    {
        assert!(
            paths == post && hash == post_hash,
            "{name} 文件快照发生变化！"
        );
    }
    Ok(())
}
