//! V1.3.1：直改中文按“会不会真的丢中文”拦截；NPC 图鉴的剧情/幕后角色分组。
use super::*;

fn put(dir: &Path, entries: &[(&str, &str)]) -> Result {
    for (rel, body) in entries {
        file(dir.join(rel), body)?;
    }
    Ok(())
}
fn pkg(t: &tempfile::TempDir, entries: &[(&str, &str)]) -> AppResult<PathBuf> {
    let name = id();
    put(&t.path().join(&name), entries)?;
    let zip = t.path().join(format!("{name}.zip"));
    staging::zip_tree(&t.path().join(&name), &zip)?;
    Ok(zip)
}
fn plain_apply(e: &mut Engine, i: &StagingItem) -> AppResult<InstallJobReport> {
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![i.stage_id.clone()],
        ..Default::default()
    })
}
/// 装一个旧版组件并确认扫描阶段把它列为直改候选（`direct_cn_risk`）。
fn old_mod(e: &mut Engine, rel: &str, entries: &[(&str, &str)]) -> AppResult<ModSuite> {
    put(&e.mods().join(rel), entries)?;
    e.invalidate_library();
    let uid = scanner::manifest(&e.mods().join(rel).join("manifest.json"))?.unique_id;
    let s = e
        .lib()?
        .suites
        .iter()
        .find(|s| s.components.iter().any(|c| c.unique_id == uid))
        .cloned()
        .ok_or_else(|| AppError::not_found(&uid))?;
    assert!(s.direct_cn_risk, "{uid} 扫描阶段应是直改候选");
    Ok(s)
}
/// 不拦：暂存不带 direct_cn_warning，自动安装路径（allow=false）能装上。
fn assert_auto_installs(e: &mut Engine, item: &StagingItem) -> Result {
    assert!(!item.direct_cn_warning, "{} 不该拦", item.filename);
    assert!(update_flow::auto_install_block_reason(item).is_none());
    e.precheck_item(item, false)?;
    let strategy = e.cfg.public.default_i18n_strategy.clone();
    let out = e.install_auto_items(vec![item.stage_id.clone()], &strategy)?;
    assert!(
        out.failures.is_empty(),
        "{:?}",
        out.failures.first().map(|f| &f.1.message)
    );
    assert_eq!(out.installed_count, 1);
    Ok(())
}
/// 拦：暂存带 direct_cn_warning，自动安装留待确认，不勾“允许覆盖”时安装报 DIRECT_CN_GUARD。
fn assert_blocked(e: &mut Engine, item: &StagingItem, lost: &str) -> Result {
    assert!(item.direct_cn_warning, "{} 应拦", item.filename);
    let (code, _) = update_flow::auto_install_block_reason(item).expect("应留待确认");
    assert_eq!(code, "direct_cn_warning");
    let err = plain_apply(e, item).expect_err("不允许覆盖时应拒绝");
    assert_eq!(err.error, "DIRECT_CN_GUARD");
    assert!(err.message.contains(lost), "{}", err.message);
    Ok(())
}

const CN_CONTENT: &str = r#"{"Format":"2.0.0","Changes":[{"Action":"EditData","Target":"Strings/StringsFromCSFiles","Entries":{"x":"你好，鹈鹕镇"}}]}"#;
const EN_CONTENT: &str = r#"{"Format":"2.0.0","Changes":[{"Action":"EditData","Target":"Strings/StringsFromCSFiles","Entries":{"x":"Hello, Pelican Town"}}]}"#;

/// 国人原创（拼音作者、英文名，新旧 content.json 都是中文）→ 不拦，自动装
#[test]
fn v131_native_author_with_pinyin_name_is_not_blocked() -> Result {
    let (t, mut e) = sandbox()?;
    let m = |v: &str| {
        json!({"Name":"Lnh Cozy Farm","Author":"Lnh","UniqueID":"Lnh.CozyFarm","Version":v,
        "UpdateKeys":["Nexus:900001"],"ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
        .to_string()
    };
    old_mod(
        &mut e,
        "分类/LnhFarm",
        &[("manifest.json", &m("1.0")), ("content.json", CN_CONTENT)],
    )?;
    let zip = pkg(
        &t,
        &[
            ("LnhFarm/manifest.json", &m("1.1")),
            ("LnhFarm/content.json", CN_CONTENT),
        ],
    )?;
    let item = e.stage(&zip, None, Some("nexus:900001".into()))?;
    assert_auto_installs(&mut e, &item)?;
    assert_eq!(e.suite("nexus:900001")?.installed_version, "1.1");
    Ok(())
}

/// 只有 manifest 里有中文、新包 manifest 也是中文 → 不拦
#[test]
fn v131_manifest_only_chinese_kept_by_new_manifest() -> Result {
    let (t, mut e) = sandbox()?;
    let m = |v: &str| {
        json!({"Name":"Cat Valley UI","Author":"Mio","UniqueID":"Mio.CatValleyUI","Version":v,
        "Description":"猫猫谷界面美化","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
        .to_string()
    };
    old_mod(
        &mut e,
        "分类/CatValleyUI",
        &[("manifest.json", &m("1.0")), ("content.json", EN_CONTENT)],
    )?;
    let zip = pkg(
        &t,
        &[
            ("CatValleyUI/manifest.json", &m("1.2")),
            ("CatValleyUI/content.json", EN_CONTENT),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:Mio.CatValleyUI".into()))?;
    assert_auto_installs(&mut e, &item)?;
    Ok(())
}

/// BetterCrafting 型：中文只在 savedata/ 里（玩家自建分类），新包没有这个文件 → 运行数据白名单保留，不拦
#[test]
fn v131_runtime_savedata_chinese_is_kept_not_blocked() -> Result {
    let (t, mut e) = sandbox()?;
    let m = |v: &str| {
        json!({"Name":"Better Crafting","Author":"KhloeLeclair","UniqueID":"leclair.bettercrafting",
        "Version":v,"EntryDll":"BetterCrafting.dll"})
        .to_string()
    };
    let categories = r#"{"Categories":[{"Id":"x","Name":"我的料理"}]}"#;
    old_mod(
        &mut e,
        "分类/BetterCrafting",
        &[
            ("manifest.json", &m("2.0")),
            ("BetterCrafting.dll", "dll"),
            ("savedata/categories.json", categories),
        ],
    )?;
    let zip = pkg(
        &t,
        &[
            ("BetterCrafting/manifest.json", &m("2.1")),
            ("BetterCrafting/BetterCrafting.dll", "dll2"),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:leclair.bettercrafting".into()))?;
    assert_auto_installs(&mut e, &item)?;
    assert_eq!(
        fs::read_to_string(
            e.mods()
                .join("分类/BetterCrafting/savedata/categories.json")
        )?,
        categories
    );
    Ok(())
}

/// Lavril 型：content.json 直写中文，新包 content.json 是英文 → 拦；勾选允许覆盖后才装
#[test]
fn v131_content_json_direct_edit_still_blocked() -> Result {
    let (t, mut e) = sandbox()?;
    let m = |v: &str| {
        json!({"Name":"Lavril","Author":"Kailey","UniqueID":"Kailey.Lavril","Version":v,
        "ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
        .to_string()
    };
    old_mod(
        &mut e,
        "分类/Lavril",
        &[("manifest.json", &m("1.0")), ("content.json", CN_CONTENT)],
    )?;
    let zip = pkg(
        &t,
        &[
            ("Lavril/manifest.json", &m("1.1")),
            ("Lavril/content.json", EN_CONTENT),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:Kailey.Lavril".into()))?;
    assert_blocked(&mut e, &item, "content.json")?;
    assert_eq!(
        fs::read_to_string(e.mods().join("分类/Lavril/content.json"))?,
        CN_CONTENT
    );
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![item.stage_id],
        allow_direct_cn_overwrite: true,
        ..Default::default()
    })?;
    assert_eq!(e.suite("uid:Kailey.Lavril")?.installed_version, "1.1");
    Ok(())
}

/// ARV 型：Data/*.json 里有中文（Data 目录也在运行数据白名单里），但新包有同名英文文件 → 会被覆盖，拦
#[test]
fn v131_data_dir_chinese_overwritten_by_same_path_is_blocked() -> Result {
    let (t, mut e) = sandbox()?;
    let m = |v: &str| {
        json!({"Name":"ARV","Author":"Himetarts","UniqueID":"Himetarts.ARV.CP","Version":v,
        "ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
        .to_string()
    };
    old_mod(
        &mut e,
        "分类/ARV",
        &[
            ("manifest.json", &m("1.0")),
            ("content.json", r#"{"Format":"2.0.0","Changes":[]}"#),
            ("Data/Events.json", r#"{"e1":"你今天来得真早"}"#),
            ("Data/Shops.json", r#"{"s":"Shop"}"#),
        ],
    )?;
    let zip = pkg(
        &t,
        &[
            ("ARV/manifest.json", &m("1.1")),
            ("ARV/content.json", r#"{"Format":"2.0.0","Changes":[]}"#),
            ("ARV/Data/Events.json", r#"{"e1":"You're early today"}"#),
            ("ARV/Data/Shops.json", r#"{"s":"Shop"}"#),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:Himetarts.ARV.CP".into()))?;
    assert_blocked(&mut e, &item, "Data/Events.json")?;
    Ok(())
}

/// 新包删掉了带中文的普通文件（不在运行数据白名单里）也算丢
#[test]
fn v131_chinese_file_removed_by_new_package_is_blocked() -> Result {
    let (t, mut e) = sandbox()?;
    let m = |v: &str| {
        json!({"Name":"Kick","Author":"dreamy","UniqueID":"dreamy.kickitspot","Version":v,
        "ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
        .to_string()
    };
    old_mod(
        &mut e,
        "分类/Kick",
        &[
            ("manifest.json", &m("1.0")),
            ("content.json", EN_CONTENT),
            ("assets/dialogue.json", r#"{"Intro":"欢迎光临"}"#),
        ],
    )?;
    let zip = pkg(
        &t,
        &[
            ("Kick/manifest.json", &m("1.1")),
            ("Kick/content.json", EN_CONTENT),
        ],
    )?;
    let item = e.stage(&zip, None, Some("uid:dreamy.kickitspot".into()))?;
    assert_blocked(&mut e, &item, "assets/dialogue.json")?;
    Ok(())
}

fn lbxlw(e: &mut Engine, t: &tempfile::TempDir) -> AppResult<StagingItem> {
    let m = |v: &str| {
        json!({"Name":"LBXLW Furniture","Author":"Dev","UniqueID":"Dev.LBXLW","Version":v,
        "ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
        .to_string()
    };
    old_mod(
        e,
        "分类/LBXLW",
        &[
            ("manifest.json", &m("1.0")),
            ("content.json", r#"{"Format":"2.0.0","Changes":[]}"#),
            ("i18n/default.json", r#"{"k1":"酿酒桶","k2":"木桶"}"#),
        ],
    )?;
    let zip = pkg(
        t,
        &[
            ("LBXLW/manifest.json", &m("1.1")),
            ("LBXLW/content.json", r#"{"Format":"2.0.0","Changes":[]}"#),
            (
                "LBXLW/i18n/default.json",
                r#"{"k1":"Keg","k2":"Cask","k3":"New"}"#,
            ),
        ],
    )?;
    e.stage(&zip, None, Some("uid:Dev.LBXLW".into()))
}

/// LBXLW 型：旧 default.json 是中文、新包是英文 → 自动安装路径同样走 B1 合并（`installer::preserve`），
/// 中文进 zh.json，不丢中文，所以放行自动安装
#[test]
fn v131_chinese_default_json_auto_installs_with_merge() -> Result {
    let (t, mut e) = sandbox()?;
    assert_eq!(e.cfg.public.default_i18n_strategy, "merge_missing");
    let item = lbxlw(&mut e, &t)?;
    assert_auto_installs(&mut e, &item)?;
    let i18n = e.mods().join("分类/LBXLW/i18n");
    assert_eq!(
        jsonc::read(i18n.join("default.json"))?,
        json!({"k1":"Keg","k2":"Cask","k3":"New"})
    );
    assert_eq!(
        jsonc::read(i18n.join("zh.json"))?,
        json!({"k1":"酿酒桶","k2":"木桶"})
    );
    Ok(())
}

/// LBXLW 型但默认策略是 keep_new：安装时不会合并旧中文，会丢 → 照旧拦
#[test]
fn v131_chinese_default_json_blocked_under_keep_new() -> Result {
    let (t, mut e) = sandbox()?;
    e.cfg.public.default_i18n_strategy = "keep_new".into();
    let item = lbxlw(&mut e, &t)?;
    assert_blocked(&mut e, &item, "i18n/default.json")?;
    Ok(())
}

/// 覆盖式汉化包（只有词典）不受新判定影响：目标是直改套件时照旧带警告
#[test]
fn v131_overlay_translation_path_unchanged() -> Result {
    let (t, mut e) = sandbox()?;
    let m = json!({"Name":"Lavril","Author":"Kailey","UniqueID":"Kailey.Lavril","Version":"1.0",
        "ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
    .to_string();
    old_mod(
        &mut e,
        "分类/Lavril",
        &[("manifest.json", &m), ("content.json", CN_CONTENT)],
    )?;
    let zip = pkg(&t, &[("Lavril/i18n/zh.json", r#"{"k":"中文"}"#)])?;
    let item = e.stage(&zip, None, Some("uid:Kailey.Lavril".into()))?;
    assert_eq!(item.role, "overlay_translation");
    assert!(item.direct_cn_warning);
    Ok(())
}

// ── NPC 图鉴：剧情 / 幕后角色分组 ──

fn cp_pack(e: &Engine, rel: &str, uid: &str, changes: Value) -> Result {
    let dir = e.mods().join(rel);
    file(
        dir.join("manifest.json"),
        json!({"Name":uid,"Author":"T","UniqueID":uid,"Version":"1.0.0",
        "ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher"}})
        .to_string(),
    )?;
    file(
        dir.join("content.json"),
        json!({"Format":"2.0.0","Changes":changes}).to_string(),
    )
}

/// 规则 A（只有贴图的剧情角色）与规则 B（不可社交、无礼物喜好、占位名 / 社交页隐藏的幕后角色）
/// 分进默认不显示的分组；真角色、Peaches（不可社交但有正常显示名）不受影响
#[test]
fn v131_story_and_backstage_npcs_are_grouped_not_dropped() -> Result {
    let (_t, mut e) = sandbox()?;
    let load = |target: &str, from: &str| json!({"Action":"Load","Target":target,"FromFile":from});
    // 规则 A：skellady.SBVCP 的商店头像（FromFile 带 {{TargetWithoutPath}}）
    cp_pack(
        &e,
        "NPC/SBVCP",
        "skellady.SBVCP",
        json!([load(
            "Portraits/DNDCafe",
            "Assets/Images/ShopIcons/{{TargetWithoutPath}}.png"
        )]),
    )?;
    // 规则 A：事件立绘、临时演员、假 NPC，只 Load 了 Portraits + Characters
    let actors = [
        ("Miihau_LeahEE_ArtTeacher", "EventArt"),
        ("Bill", "Assets/Event_Actors"),
        ("Janice", "Assets/Event_Actors"),
        ("Mr.Donaghue", "FakeNPCs"),
        ("Ms.Donaghue", "FakeNPCs"),
        ("AlanaAvis", "EventArt"),
        ("BarbaraAshworth", "EventArt"),
        ("TerenceAshworth", "EventArt"),
        ("Ebb", "FakeNPCs"),
        ("Skrell", "FakeNPCs"),
    ];
    let changes: Vec<Value> = actors
        .iter()
        .map(|(n, dir)| {
            load(
                &format!("Portraits/{n}, Characters/{n}"),
                &format!("assets/{dir}/{n}.png"),
            )
        })
        .collect();
    cp_pack(&e, "NPC/Story", "Test.StoryPack", json!(changes))?;
    // 规则 B：Rafseazz.RSVCP 的遗迹之灵 / 树屋女孩；同包还有真角色、Peaches 型和 VeiledOne（不可社交、社交页隐藏，但显示名正常）
    cp_pack(
        &e,
        "NPC/RSVCP",
        "Rafseazz.RSVCP",
        json!([
            {"Action":"EditData","Target":"Data/Characters","Entries":{
                "RelicSpirit":{"DisplayName":"???","CanSocialize":"FALSE","HomeRegion":"Other",
                    "Home":[{"Id":"Default","Location":"Custom_HiddenWarp","Tile":{"X":1,"Y":1}}]},
                "TreehouseGirl":{"DisplayName":"???","CanSocialize":"FALSE","HomeRegion":"Other"},
                "VeiledOne":{"DisplayName":"Veiled One","CanSocialize":false,"SocialTab":"HiddenAlways"},
                "Peaches":{"DisplayName":"桃子精灵","HomeRegion":"Other","CanSocialize":false},
                "Kiarra":{"DisplayName":"Kiarra","BirthSeason":"Spring","CanSocialize":true}
            }},
            load("Characters/schedules/RelicSpirit", "assets/s.json"),
            load("Characters/schedules/TreehouseGirl", "assets/s.json"),
            load("Portraits/RelicSpirit, Characters/RelicSpirit, Portraits/TreehouseGirl, Characters/TreehouseGirl", "assets/p.png"),
            load("Portraits/Kiarra", "assets/p.png"),
        ]),
    )?;
    // 真角色：只 Load 立绘，但有对话（不是剧情演员）
    cp_pack(
        &e,
        "NPC/Real",
        "Test.RealNpc",
        json!([
            load("Portraits/Sunny, Characters/Sunny", "assets/p.png"),
            load("Characters/Dialogue/Sunny", "assets/d.json"),
        ]),
    )?;
    // 美化模组改了剧情角色 Ebb 的立绘
    cp_pack(
        &e,
        "美化/EbbHD",
        "Test.EbbHD",
        json!([{"Action":"EditImage","Target":"Portraits/Ebb","FromFile":"assets/ebb.png"}]),
    )?;
    e.invalidate_library();
    let res = e.list_npcs()?;
    let card = |id: &str| {
        res.items
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("{id} 应仍在列表里（只分组不删除）"))
    };
    let mut story: Vec<&str> = vec!["DNDCafe"];
    story.extend(actors.iter().map(|(n, _)| *n));
    for id in &story {
        assert_eq!(
            card(id).backstage_kind.as_deref(),
            Some("story_actor"),
            "{id}"
        );
    }
    for id in ["RelicSpirit", "TreehouseGirl"] {
        assert_eq!(
            card(id).backstage_kind.as_deref(),
            Some("hidden_npc"),
            "{id}"
        );
    }
    // VeiledOne：不可社交 + SocialTab HiddenAlways，但显示名正常 → 普通卡（Round 3：SocialTab 不再参与判定）
    for id in ["Peaches", "Kiarra", "Sunny", "VeiledOne"] {
        assert_eq!(card(id).backstage_kind, None, "{id} 是普通卡片");
    }
    assert_eq!(card("Peaches").display_name, "桃子精灵");
    assert!(!card("Peaches").can_receive_gifts);
    // 计数：总人数、模组新增不含剧情 / 幕后角色
    assert_eq!(res.backstage_count, 13);
    assert_eq!(res.custom_active_count, 4);
    assert_eq!(res.total_active_npcs, res.vanilla_count + 4);
    // 排在普通卡片之后
    let first_backstage = res
        .items
        .iter()
        .position(|c| c.backstage_kind.is_some())
        .unwrap();
    assert!(res.items[first_backstage..]
        .iter()
        .all(|c| c.backstage_kind.is_some()));
    // 被美化过的剧情角色，详情页照常能打开
    let ebb = e.get_npc_detail(NpcDetailRequest {
        npc_id: "Ebb".into(),
    })?;
    assert_eq!(ebb.npc.backstage_kind.as_deref(), Some("story_actor"));
    let portrait = ebb
        .groups
        .iter()
        .find(|g| g.kind == "portrait")
        .expect("Ebb 立绘分组");
    assert!(portrait
        .items
        .iter()
        .any(|i| i.display_name == "Test.EbbHD"));
    let relic = e.get_npc_detail(NpcDetailRequest {
        npc_id: "RelicSpirit".into(),
    })?;
    assert!(relic.groups.iter().any(|g| g.kind == "schedule"));
    Ok(())
}

#[test]
fn v131_placeholder_display_name_rule() {
    for raw in ["???", "", "  ", "...", "？？？", "—"] {
        assert!(npc::is_placeholder_display_name(raw), "{raw:?}");
    }
    for raw in ["Peaches", "桃子精灵", "X", "Mr. ?"] {
        assert!(!npc::is_placeholder_display_name(raw), "{raw:?}");
    }
}

/// Round 3 回归：1.6 里不可送礼的模组 NPC 普遍写 `CanSocialize:false` + `SocialTab:"HiddenAlways"`
/// （真实 SVE `asNPCs.json` 里的 Peaches、Camilla 等）。它们有正常显示名，是真角色，必须是普通卡
#[test]
fn v131_sve_hidden_always_npcs_stay_regular_cards() -> Result {
    let (_t, mut e) = sandbox()?;
    let load = |target: &str, from: &str| json!({"Action":"Load","Target":target,"FromFile":from});
    cp_pack(
        &e,
        "大型拓展/SVE",
        "FlashShifter.StardewValleyExpandedCP",
        json!([
            {"Action":"EditData","Target":"Data/Characters","Entries":{
                "Peaches":{"DisplayName":"{{i18n:Peaches.DisplayName}}","Gender":"Female","Age":"Child",
                    "HomeRegion":"Other","CanSocialize":false,"SocialTab":"HiddenAlways",
                    "Home":[{"Id":"Default","Location":"Custom_AdventurerSummit","Tile":{"X":20,"Y":12}}]},
                "Camilla":{"DisplayName":"Camilla","CanSocialize":"FALSE","SocialTab":"HiddenAlways",
                    "Home":[{"Id":"Default","Location":"Custom_AuroraVineyard","Tile":{"X":5,"Y":9}}]}
            }},
            load("Portraits/Peaches, Characters/Peaches", "assets/Peaches.png"),
            load("Characters/Dialogue/Peaches", "assets/PeachesDialogue.json"),
            load("Characters/schedules/Peaches", "assets/PeachesSchedule.json"),
            load("Portraits/Camilla, Characters/Camilla", "assets/Camilla.png"),
        ]),
    )?;
    file(
        e.mods().join("大型拓展/SVE/i18n/default.json"),
        r#"{"Peaches.DisplayName":"Peaches"}"#,
    )?;
    e.invalidate_library();
    let res = e.list_npcs()?;
    for id in ["Peaches", "Camilla"] {
        let c = res
            .items
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("{id}"));
        assert_eq!(c.backstage_kind, None, "{id} 应是普通卡");
        assert!(!c.can_receive_gifts, "{id}");
    }
    let peaches = res.items.iter().find(|c| c.id == "Peaches").unwrap();
    assert_eq!(peaches.name_en, "Peaches");
    assert!(peaches.counts.dialogue >= 1 && peaches.counts.schedule >= 1);
    assert_eq!(res.backstage_count, 0);
    assert_eq!(res.custom_active_count, 2);
    Ok(())
}
