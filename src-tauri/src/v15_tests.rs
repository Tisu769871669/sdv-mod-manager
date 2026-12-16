use super::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[test]
fn v15_contract_placeholders_and_serde_defaults() -> Result {
    let (_t, mut e) = sandbox()?;

    // 1. 验证三个第一阶段契约占位命令均已注册并明确返回 NOT_IMPLEMENTED
    let err1 = e
        .launch_for_save(LaunchForSaveRequest {
            save_folder: "太阳_413137557".into(),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(err1.error, "NOT_IMPLEMENTED");

    let err2 = e
        .resolve_save_profile_mismatch(ResolveSaveProfileMismatchRequest {
            action: "dismiss".into(),
        })
        .unwrap_err();
    assert_eq!(err2.error, "NOT_IMPLEMENTED");

    let loc_ov = e.get_localization_overview()?;
    assert_eq!(loc_ov.groups.len(), 8);
    assert_eq!(loc_ov.total_suites, 0);

    // 2. 验证旧版 V1.4 JSON（不含任何 V1.5 新增字段）反序列化完全向后兼容，默认值安全生效
    let legacy_comp: ModComponent = serde_json::from_value(json!({
        "unique_id": "test.mod",
        "name": "Test Mod",
        "author": "Author",
        "installed_version": "1.0.0",
        "minimum_api_version": "4.0.0",
        "rel_path": "[1]功能性/TestMod",
        "folder_name": "TestMod",
        "category": "[1]功能性",
        "enabled": true,
        "disk_bytes": 1024,
        "raw_update_keys": [],
        "normalized_update_keys": [],
        "is_subordinate": false,
        "has_config": false,
        "has_i18n_default": false,
        "has_i18n_zh": false,
        "zh_files": [],
        "zh_newer_than_manifest": false,
        "cjk_in_content_or_manifest": false,
        "dependencies": []
    }))?;
    assert!(legacy_comp.minimum_game_version.is_none());
    assert!(!legacy_comp.parent_disabled);
    assert!(legacy_comp.disabled_parent_name.is_none());

    let legacy_launch_req: LaunchGameRequest = serde_json::from_value(json!({
        "backup_bound_save": true,
        "save_folder_override": null,
        "extra_args": null
    }))?;
    assert!(!legacy_launch_req.acknowledge_version_change);
    assert!(!legacy_launch_req.backup_all_saves);

    let legacy_uninstall_req: UninstallRequest = serde_json::from_value(json!({
        "suite_keys": ["nexus:1915"],
        "include_orphan_translations": false
    }))?;
    assert!(!legacy_uninstall_req.dry_run);

    // 3. 验证新增 V1.5 结构体的序列化与反序列化字段对齐
    let entry = SaveContentEntry {
        category: "items".into(),
        label_zh: "物品".into(),
        count: 23,
        summary_zh: "新增 23 种物品".into(),
        examples: vec!["星露甜点".into()],
    };
    let roundtrip: SaveContentEntry = serde_json::from_str(&serde_json::to_string(&entry)?)?;
    assert_eq!(roundtrip, entry);

    assert!(read_pe_version(Path::new("nonexistent_file.dll")).is_none());
    let bad_dll = _t.path().join("bad.dll");
    fs::write(&bad_dll, b"NOT_A_PE_BINARY")?;
    assert!(read_pe_version(&bad_dll).is_none());

    Ok(())
}

/// 纯 Rust 从 PE（.dll / .exe）的 RT_VERSION (VS_VERSIONINFO) 资源读取版本号：
/// 返回 (规范化短版本, FileVersion 四段版本, ProductVersion 原始字符串)
fn read_pe_version(path: &Path) -> Option<(String, String, Option<String>)> {
    let bytes = fs::read(long_path(path)).ok()?;
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return None;
    }
    let pe_off = u32::from_le_bytes(bytes.get(0x3C..0x40)?.try_into().ok()?) as usize;
    if bytes.get(pe_off..pe_off + 4)? != b"PE\0\0" {
        return None;
    }
    let coff = pe_off + 4;
    let num_sections = u16::from_le_bytes(bytes.get(coff + 2..coff + 4)?.try_into().ok()?) as usize;
    let opt_size = u16::from_le_bytes(bytes.get(coff + 16..coff + 18)?.try_into().ok()?) as usize;
    let opt = coff + 20;
    let magic = u16::from_le_bytes(bytes.get(opt..opt + 2)?.try_into().ok()?);
    let dd_off = match magic {
        0x10B => opt + 96,
        0x20B => opt + 112,
        _ => return None,
    };
    // DataDirectory[2] 为资源表（Resource Table）
    let rsrc_rva = u32::from_le_bytes(bytes.get(dd_off + 16..dd_off + 20)?.try_into().ok()?);
    let rsrc_size = u32::from_le_bytes(bytes.get(dd_off + 20..dd_off + 24)?.try_into().ok()?);
    if rsrc_rva == 0 || rsrc_size == 0 {
        return None;
    }
    let sec_table = opt + opt_size;
    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let s = sec_table + i * 40;
        let vsize = u32::from_le_bytes(bytes.get(s + 8..s + 12)?.try_into().ok()?);
        let va = u32::from_le_bytes(bytes.get(s + 12..s + 16)?.try_into().ok()?);
        let raw_size = u32::from_le_bytes(bytes.get(s + 16..s + 20)?.try_into().ok()?);
        let raw_ptr = u32::from_le_bytes(bytes.get(s + 20..s + 24)?.try_into().ok()?);
        sections.push((va, vsize.max(raw_size), raw_ptr));
    }
    let rva_to_off = |rva: u32| -> Option<usize> {
        for &(va, span, ptr) in &sections {
            if rva >= va && rva < va.saturating_add(span) {
                return Some((ptr + (rva - va)) as usize);
            }
        }
        None
    };
    let rsrc_base = rva_to_off(rsrc_rva)?;
    let read_dir_entries = |dir_off: usize| -> Option<Vec<(u32, u32)>> {
        let named =
            u16::from_le_bytes(bytes.get(dir_off + 12..dir_off + 14)?.try_into().ok()?) as usize;
        let ids =
            u16::from_le_bytes(bytes.get(dir_off + 14..dir_off + 16)?.try_into().ok()?) as usize;
        let total = named.checked_add(ids)?;
        if total > 256 {
            return None;
        }
        let mut out = Vec::with_capacity(total);
        for i in 0..total {
            let e = dir_off + 16 + i * 8;
            let name_or_id = u32::from_le_bytes(bytes.get(e..e + 4)?.try_into().ok()?);
            let target = u32::from_le_bytes(bytes.get(e + 4..e + 8)?.try_into().ok()?);
            out.push((name_or_id, target));
        }
        Some(out)
    };
    // 遍历三层资源目录定位 Type = 16 (RT_VERSION)
    let (_, l1_target) = read_dir_entries(rsrc_base)?
        .into_iter()
        .find(|&(id, t)| id == 16 && (t & 0x8000_0000) != 0)?;
    let l2_off = rsrc_base + (l1_target & 0x7FFF_FFFF) as usize;
    let (_, l2_target) = read_dir_entries(l2_off)?
        .into_iter()
        .find(|&(_, t)| (t & 0x8000_0000) != 0)?;
    let l3_off = rsrc_base + (l2_target & 0x7FFF_FFFF) as usize;
    let (_, data_entry_rel) = read_dir_entries(l3_off)?
        .into_iter()
        .find(|&(_, t)| (t & 0x8000_0000) == 0)?;
    let de_off = rsrc_base + data_entry_rel as usize;
    let data_rva = u32::from_le_bytes(bytes.get(de_off..de_off + 4)?.try_into().ok()?);
    let data_len = u32::from_le_bytes(bytes.get(de_off + 4..de_off + 8)?.try_into().ok()?) as usize;
    let ver_off = rva_to_off(data_rva)?;
    let ver = bytes.get(ver_off..ver_off.checked_add(data_len)?)?;

    // 1. 查找 VS_FIXEDFILEINFO 签名 0xFEEF04BD
    let sig = 0xFEEF_04BDu32.to_le_bytes();
    let fixed_pos = ver.windows(4).position(|w| w == sig)?;
    let ms = u32::from_le_bytes(ver.get(fixed_pos + 8..fixed_pos + 12)?.try_into().ok()?);
    let ls = u32::from_le_bytes(ver.get(fixed_pos + 12..fixed_pos + 16)?.try_into().ok()?);
    let (maj, min, bld, rev) = (ms >> 16, ms & 0xFFFF, ls >> 16, ls & 0xFFFF);
    let file_ver = format!("{maj}.{min}.{bld}.{rev}");

    // 2. 在 UTF-16LE StringFileInfo 中读取 ProductVersion（保留 beta 标签，裁掉 +commit）
    let u16s: Vec<u16> = ver
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let key: Vec<u16> = "ProductVersion\0".encode_utf16().collect();
    let mut prod_ver = None;
    if let Some(kp) = u16s.windows(key.len()).position(|w| w == key.as_slice()) {
        let mut p = kp + key.len();
        while p < u16s.len() && u16s[p] == 0 {
            p += 1;
        }
        let end = u16s[p..]
            .iter()
            .position(|&c| c == 0)
            .map(|e| p + e)
            .unwrap_or(u16s.len());
        let s = String::from_utf16_lossy(&u16s[p..end]).trim().to_owned();
        if !s.is_empty() {
            prod_ver = Some(s);
        }
    }

    let normalized = prod_ver
        .as_deref()
        .and_then(|pv| {
            let clean = pv.split('+').next()?.split(',').next()?.trim();
            re!(r"^\d+\.\d+(?:\.\d+)?(?:-[\w.]+)?$")
                .is_match(clean)
                .then(|| clean.to_owned())
        })
        .unwrap_or_else(|| format!("{maj}.{min}.{bld}"));

    Some((normalized, file_ver, prod_ver))
}

/// 递归收集 CP 组件（content.json + 静态 Include）的全部 JSON 文档
fn load_cp_docs(comp_dir: &Path) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let Ok(root_path) = checked(comp_dir, "content.json") else {
        return out;
    };
    let Ok(root_doc) = jsonc::read(&root_path) else {
        return out;
    };
    let mut queue = std::collections::VecDeque::new();
    let mut visited = HashSet::new();
    visited.insert("content.json".to_owned());
    queue.push_back(("content.json".to_owned(), root_doc));

    while let Some((rel_file, doc)) = queue.pop_front() {
        if let Some(changes) = scanner::field(&doc, "Changes").as_array() {
            for ch in changes {
                let Some(act) = scanner::field(ch, "Action").as_str() else {
                    continue;
                };
                if act.trim().eq_ignore_ascii_case("include") {
                    if let Some(from) = scanner::field(ch, "FromFile").as_str() {
                        let masked = re!(r"\{\{[^}]*\}\}").replace_all(from, "{{}}");
                        for raw in masked.split(',').map(str::trim) {
                            if raw.contains("{{")
                                || raw.contains("}}")
                                || !raw.to_ascii_lowercase().ends_with(".json")
                            {
                                continue;
                            }
                            let norm = raw.replace('\\', "/");
                            let norm = norm.trim_start_matches("./");
                            let key = norm.to_ascii_lowercase();
                            if visited.len() < 512 && visited.insert(key) {
                                if let Ok(p) = checked(comp_dir, norm) {
                                    if p.symlink_metadata().is_ok_and(|m| {
                                        !link(&m) && m.is_file() && m.len() <= (8 << 20)
                                    }) {
                                        if let Ok(sub_doc) = jsonc::read(&p) {
                                            queue.push_back((norm.to_owned(), sub_doc));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        out.push((rel_file, doc));
    }
    out
}

/// 检查字符串是否含面向玩家的未翻译英文文本（排除 {{i18n:...}}、[LocalizedText ...]、资源路径与内部 ID）
fn has_player_english_str(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || summaries::chinese(t) {
        return false;
    }
    let stripped = re!(r"\{\{[^{}]*\}\}|\[LocalizedText\s+[^\]]+\]").replace_all(t, " ");
    let stripped = stripped.trim();
    if stripped.is_empty() || summaries::chinese(stripped) {
        return false;
    }
    if !stripped.contains(' ')
        && (stripped.contains('/') || stripped.contains('\\') || stripped.contains('_'))
    {
        return false;
    }
    re!(r"[A-Za-z]{3}").is_match(stripped)
}

fn value_has_player_english(v: &Value) -> bool {
    match v {
        Value::String(s) => has_player_english_str(s),
        Value::Array(xs) => xs.iter().any(value_has_player_english),
        Value::Object(m) => m.values().any(value_has_player_english),
        _ => false,
    }
}

fn scan_named_text_fields(v: &Value) -> Option<&'static str> {
    match v {
        Value::Object(m) => {
            for (k, val) in m {
                if (k.eq_ignore_ascii_case("DisplayName")
                    || k.eq_ignore_ascii_case("Description")
                    || k.eq_ignore_ascii_case("HudMessage"))
                    && value_has_player_english(val)
                {
                    return Some("DisplayName/Description");
                }
                if let Some(hit) = scan_named_text_fields(val) {
                    return Some(hit);
                }
            }
            None
        }
        Value::Array(xs) => xs.iter().find_map(scan_named_text_fields),
        _ => None,
    }
}

/// 在单个 CP Change 节点里检测是否存在面向玩家的英文文本
fn detect_cp_player_text(change: &Value) -> Option<String> {
    let act = scanner::field(change, "Action")
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !matches!(act.as_str(), "editdata" | "load") {
        return None;
    }
    let targets = scanner::field(change, "Target")
        .as_str()
        .unwrap_or_default();
    for raw_t in targets.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let t = raw_t.replace('\\', "/");
        let tl = t.to_ascii_lowercase();
        let is_text_table = tl.starts_with("characters/dialogue/")
            || tl.starts_with("strings/")
            || matches!(
                tl.as_str(),
                "data/extradialogue"
                    | "data/engagementdialogue"
                    | "data/mail"
                    | "data/quests"
                    | "data/secretnotes"
                    | "data/tv/cookingchannel"
                    | "data/tv/tipchannel"
            );
        if act == "editdata" {
            let entries = scanner::field(change, "Entries");
            let fields = scanner::field(change, "Fields");
            let text_ops = scanner::field(change, "TextOperations");
            if is_text_table
                && (value_has_player_english(entries)
                    || value_has_player_english(fields)
                    || value_has_player_english(text_ops))
            {
                return Some(format!("EditData:{t}"));
            }
            if tl.starts_with("data/events/") {
                if let Some(obj) = entries.as_object() {
                    for val in obj.values() {
                        if let Some(script) = val.as_str() {
                            for seg in script.split('/') {
                                let st = seg.trim();
                                if st.starts_with("speak ") || st.starts_with("message ") {
                                    if let Some((_, quote)) = st.split_once('"') {
                                        let msg =
                                            quote.rsplit_once('"').map(|x| x.0).unwrap_or(quote);
                                        if has_player_english_str(msg) {
                                            return Some(format!("EventScript:{t}"));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(f) =
                scan_named_text_fields(entries).or_else(|| scan_named_text_fields(fields))
            {
                return Some(format!("EditData:{t}({f})"));
            }
            if matches!(
                tl.as_str(),
                "data/objectinformation" | "data/bigcraftablesinformation"
            ) {
                if let Some(obj) = entries.as_object() {
                    for val in obj.values() {
                        if let Some(s) = val.as_str() {
                            let segs: Vec<&str> = s.split('/').collect();
                            if segs.get(4).is_some_and(|d| has_player_english_str(d))
                                || segs.get(5).is_some_and(|d| has_player_english_str(d))
                            {
                                return Some(format!("LegacySlash:{t}"));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[test]
#[ignore = "V1.5 真实库只读干跑（需 SDV_REAL_DATA_DIR，可选 SDV_REAL_GAME_DIR），校验前后快照哈希零变化"]
fn real_v15_dryrun_read_only() -> Result {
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

    // 复制正式版 manager.db 与 manager.db-wal 字节到临时目录读取，绝不读取 settings.json，绝不触碰原目录 -shm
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

    let suites = e.lib()?.suites.clone();
    let npc_res = e.list_npcs()?;
    let pairings_all = e.list_pairings()?;

    // 加载从游戏 Content/Data/*.xnb 导出的原版键清单（若环境变量或临时目录存在则精确对比，否则回落空表）
    let vk_path = std::env::var_os("SDV_VANILLA_KEYS_JSON")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("vanilla_keys_1_6_15.json"));
    let vanilla_keys: HashMap<String, HashSet<String>> = if vk_path.is_file() {
        let raw_vk: HashMap<String, Vec<String>> = serde_json::from_slice(&fs::read(&vk_path)?)?;
        raw_vk
            .into_iter()
            .map(|(k, v)| {
                (
                    k.to_ascii_lowercase(),
                    v.into_iter().map(|x| x.to_ascii_lowercase()).collect(),
                )
            })
            .collect()
    } else {
        HashMap::new()
    };

    // 复用角色图鉴（非幕后模组新增角色）
    let mut npcs_by_suite: HashMap<String, Vec<String>> = HashMap::new();
    for card in &npc_res.items {
        if card.source == "mod" && card.backstage_kind.is_none() {
            if let Some(sk) = &card.source_suite_key {
                npcs_by_suite
                    .entry(sk.clone())
                    .or_default()
                    .push(card.display_name.clone());
            }
        }
    }

    let mut uid_to_suite: HashMap<String, String> = HashMap::new();
    for s in &suites {
        for c in &s.components {
            uid_to_suite.insert(c.unique_id.to_ascii_lowercase(), s.suite_key.clone());
        }
    }

    // 校准后的 F1 统计（排除 TargetField 非空子字段补丁、排除跨模组兼容补丁、NPC 严格复用角色图鉴）
    let core_item_tables: HashSet<&str> = [
        "data/objects",
        "data/bigcraftables",
        "data/weapons",
        "data/tools",
        "data/boots",
        "data/hats",
        "data/shirts",
        "data/pants",
        "data/furniture",
    ]
    .into_iter()
    .collect();
    let ext_item_tables: HashSet<&str> = [
        "data/trinkets",
        "data/mannequins",
        "data/fences",
        "data/floorsandpaths",
        "data/additionalwallpaperflooring",
    ]
    .into_iter()
    .collect();
    let core_crop_tables: HashSet<&str> = ["data/crops", "data/fruittrees"].into_iter().collect();

    let mut calibrated_f1 = Vec::new();
    let mut draft_only_diff = Vec::new();

    for s in &suites {
        let is_smapi_or_builtin = s.is_builtin
            || s.components
                .iter()
                .all(|c| c.is_builtin || c.unique_id.to_ascii_lowercase().starts_with("smapi."));
        if is_smapi_or_builtin || s.localization_mode == "standalone_translation_mod" {
            continue;
        }
        let suite_uids_lower: Vec<String> = s
            .components
            .iter()
            .map(|c| c.unique_id.to_ascii_lowercase())
            .collect();

        let mut core_items = BTreeSet::new();
        let mut ext_items = BTreeSet::new();
        let mut core_crops = BTreeSet::new();
        let mut ext_crops = BTreeSet::new();
        let mut buildings = BTreeSet::new();
        let mut core_locs = BTreeSet::new();
        let mut pif_rooms = BTreeSet::new();
        let mut farms = BTreeSet::new();
        let mut animals_other = BTreeSet::new();
        let mut ja_item_count = 0usize;
        let mut ja_crop_count = 0usize;
        let mut dga_or_ie_pack = false;

        for c in &s.components {
            let comp_dir = checked(&mods_dir, &c.rel_path)?;
            let comp_uid_lower = c.unique_id.to_ascii_lowercase();
            let is_ja = c.dependencies.iter().any(|d| {
                d.is_content_pack_for && d.unique_id.eq_ignore_ascii_case("spacechase0.JsonAssets")
            });
            if is_ja {
                for sub in [
                    "Objects",
                    "BigCraftables",
                    "Hats",
                    "Weapons",
                    "Shirts",
                    "Pants",
                    "Boots",
                    "Fences",
                ] {
                    if let Ok(p) = checked(&comp_dir, sub) {
                        if let Ok(rd) = fs::read_dir(p) {
                            ja_item_count += rd.flatten().filter(|e| e.path().is_dir()).count();
                        }
                    }
                }
                for sub in ["Crops", "FruitTrees"] {
                    if let Ok(p) = checked(&comp_dir, sub) {
                        if let Ok(rd) = fs::read_dir(p) {
                            ja_crop_count += rd.flatten().filter(|e| e.path().is_dir()).count();
                        }
                    }
                }
            }
            if c.dependencies.iter().any(|d| {
                d.is_content_pack_for
                    && (d
                        .unique_id
                        .eq_ignore_ascii_case("spacechase0.DynamicGameAssets")
                        || d.unique_id
                            .eq_ignore_ascii_case("mistyspring.ItemExtensions"))
            }) {
                dga_or_ie_pack = true;
            }

            let is_cp = c.dependencies.iter().any(|d| {
                d.is_content_pack_for
                    && d.unique_id
                        .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
            });
            if !is_cp {
                continue;
            }
            for (_rf, doc) in load_cp_docs(&comp_dir) {
                if let Some(cls) = scanner::field(&doc, "CustomLocations").as_array() {
                    for cl in cls {
                        if let Some(nm) = scanner::field(cl, "Name").as_str() {
                            let expanded = re!(r"(?i)\{\{ModId\}\}")
                                .replace_all(nm.trim(), c.unique_id.as_str())
                                .into_owned();
                            if !expanded.is_empty() {
                                core_locs.insert(expanded.to_ascii_lowercase());
                            }
                        }
                    }
                }
                let Some(changes) = scanner::field(&doc, "Changes").as_array() else {
                    continue;
                };
                for ch in changes {
                    if !scanner::field(ch, "Action")
                        .as_str()
                        .is_some_and(|a| a.trim().eq_ignore_ascii_case("editdata"))
                    {
                        continue;
                    }
                    // 关键排除：TargetField 非空表示修改已有条目的内部子字段/外观/钓鱼规则，绝非新增顶层实体！
                    if scanner::field(ch, "TargetField")
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
                    {
                        continue;
                    }
                    let Some(entries) = scanner::field(ch, "Entries").as_object() else {
                        continue;
                    };
                    let targets = scanner::field(ch, "Target").as_str().unwrap_or_default();
                    for raw_t in targets.split(',').map(str::trim).filter(|x| !x.is_empty()) {
                        let tl = raw_t.replace('\\', "/").to_ascii_lowercase();
                        if tl == "dlx.pif/farms" {
                            for (rk, rv) in entries {
                                if !rv.is_null() {
                                    let exp = re!(r"(?i)\{\{ModId\}\}")
                                        .replace_all(rk.trim(), c.unique_id.as_str())
                                        .to_ascii_lowercase();
                                    pif_rooms.insert(exp);
                                }
                            }
                            continue;
                        }
                        if tl == "furyx639.custombush/data" {
                            for (rk, rv) in entries {
                                if !rv.is_null() {
                                    ext_crops.insert(rk.trim().to_ascii_lowercase());
                                }
                            }
                            continue;
                        }
                        if tl == "mods/mistyspring.itemextensions/data" {
                            for (rk, rv) in entries {
                                if !rv.is_null() {
                                    ext_items.insert(rk.trim().to_ascii_lowercase());
                                }
                            }
                            continue;
                        }
                        if tl == "data/characters" {
                            // 新增 NPC 严格复用角色图鉴结果，不在 EditData 里重复判
                            continue;
                        }
                        let Some(vset) = vanilla_keys.get(&tl) else {
                            continue;
                        };
                        for (raw_k, val) in entries {
                            if val.is_null() {
                                continue;
                            }
                            let exp_k = re!(r"(?i)\{\{ModId\}\}")
                                .replace_all(raw_k.trim(), c.unique_id.as_str())
                                .into_owned();
                            let kl = exp_k.to_ascii_lowercase();
                            if vset.contains(&kl) {
                                continue;
                            }
                            let has_own_uid = raw_k.to_ascii_lowercase().contains("{{modid}}")
                                || kl.starts_with(&comp_uid_lower)
                                || suite_uids_lower.iter().any(|u| kl.starts_with(u));
                            let belongs_to_other = !has_own_uid
                                && uid_to_suite.iter().any(|(other_uid, other_sk)| {
                                    other_sk != &s.suite_key
                                        && other_uid.len() >= 6
                                        && (kl.starts_with(&format!("{other_uid}_"))
                                            || kl.starts_with(&format!("{other_uid}."))
                                            || kl.starts_with(&format!("{other_uid}/")))
                                });
                            if belongs_to_other {
                                continue;
                            }
                            if core_item_tables.contains(tl.as_str()) {
                                core_items.insert(kl);
                            } else if ext_item_tables.contains(tl.as_str()) {
                                ext_items.insert(kl);
                            } else if core_crop_tables.contains(tl.as_str()) {
                                core_crops.insert(kl);
                            } else if tl == "data/wildtrees" || tl == "data/giantcrops" {
                                ext_crops.insert(kl);
                            } else if tl == "data/buildings" {
                                buildings.insert(kl);
                            } else if tl == "data/locations" {
                                core_locs.insert(kl);
                            } else if tl == "data/additionalfarms" {
                                farms.insert(kl);
                            } else if tl == "data/farmanimals" || tl == "data/pets" {
                                animals_other.insert(kl);
                            }
                        }
                    }
                }
            }
        }

        let npcs = npcs_by_suite.get(&s.suite_key).cloned().unwrap_or_default();
        let draft_hit = ja_item_count > 0
            || ja_crop_count > 0
            || dga_or_ie_pack
            || !core_items.is_empty()
            || !core_crops.is_empty()
            || !buildings.is_empty()
            || !core_locs.is_empty()
            || !farms.is_empty()
            || !npcs.is_empty();

        let total_items = ja_item_count + core_items.len() + ext_items.len();
        let total_crops = ja_crop_count + core_crops.len() + ext_crops.len();
        let total_locs = core_locs.len() + pif_rooms.len();

        let mut entries = Vec::new();
        if !npcs.is_empty() {
            let preview: Vec<String> = npcs.iter().take(3).cloned().collect();
            let summary_zh = if npcs.len() <= 3 {
                format!("新增角色：{}", preview.join("、"))
            } else {
                format!("新增角色：{} 等 {} 人", preview.join("、"), npcs.len())
            };
            entries.push(SaveContentEntry {
                category: "npcs".into(),
                label_zh: "角色".into(),
                count: npcs.len() as u64,
                summary_zh,
                examples: npcs.iter().take(5).cloned().collect(),
            });
        }
        if total_items > 0 || dga_or_ie_pack {
            entries.push(SaveContentEntry {
                category: "items".into(),
                label_zh: "物品".into(),
                count: total_items as u64,
                summary_zh: if total_items > 0 {
                    format!("新增 {total_items} 种物品")
                } else {
                    "新增自定义物品包".into()
                },
                examples: Vec::new(),
            });
        }
        if total_locs > 0 {
            let summary_zh = if core_locs.is_empty() && !pif_rooms.is_empty() {
                format!("新增室内房间 {} 处", pif_rooms.len())
            } else {
                format!("新增地点 {total_locs} 处")
            };
            entries.push(SaveContentEntry {
                category: "locations".into(),
                label_zh: "地点".into(),
                count: total_locs as u64,
                summary_zh,
                examples: Vec::new(),
            });
        }
        if !buildings.is_empty() {
            entries.push(SaveContentEntry {
                category: "buildings".into(),
                label_zh: "建筑".into(),
                count: buildings.len() as u64,
                summary_zh: format!("新增 {} 种建筑", buildings.len()),
                examples: Vec::new(),
            });
        }
        if total_crops > 0 {
            entries.push(SaveContentEntry {
                category: "crops".into(),
                label_zh: "作物或果树".into(),
                count: total_crops as u64,
                summary_zh: format!("新增 {total_crops} 种作物或树木"),
                examples: Vec::new(),
            });
        }
        if !farms.is_empty() {
            entries.push(SaveContentEntry {
                category: "farms".into(),
                label_zh: "农场类型".into(),
                count: farms.len() as u64,
                summary_zh: format!("新增 {} 种农场类型", farms.len()),
                examples: Vec::new(),
            });
        }
        if !animals_other.is_empty() {
            entries.push(SaveContentEntry {
                category: "other".into(),
                label_zh: "其他".into(),
                count: animals_other.len() as u64,
                summary_zh: format!("新增 {} 种农场动物或宠物", animals_other.len()),
                examples: Vec::new(),
            });
        }

        if !entries.is_empty() {
            if !draft_hit {
                draft_only_diff.push(json!({
                    "suite_key": s.suite_key,
                    "name": s.display_name,
                    "category": s.category,
                    "entries": entries,
                }));
            }
            calibrated_f1.push(json!({
                "suite_key": s.suite_key,
                "name": s.display_name,
                "category": s.category,
                "enabled_state": s.enabled_state,
                "in_draft_14_tables": draft_hit,
                "entries": entries,
            }));
        }
    }

    // F4 校准对比：如果把已登记外部覆盖配对且含 zh.json 的套件归回 3_overlay_paired，并识别 Nexus 国人原创模组
    let mut f4_calibrated: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &suites {
        let is_smapi_or_builtin = s.is_builtin
            || s.components
                .iter()
                .all(|c| c.is_builtin || c.unique_id.to_ascii_lowercase().starts_with("smapi."));
        if is_smapi_or_builtin {
            continue;
        }
        let has_overlay_pairing = s
            .translation_pairings
            .iter()
            .any(|p| p.translation_kind != "standalone_mod");
        let any_zh = s.components.iter().any(|c| c.has_i18n_zh);
        let cjk_title_no_pairing = !has_overlay_pairing
            && s.translation_pairings.is_empty()
            && summaries::chinese(&s.display_name)
            && s.localization_mode != "standalone_translation_mod";
        let cal_kind = if s.localization_mode == "standalone_translation_mod" {
            "5_standalone_translation_mod"
        } else if has_overlay_pairing && any_zh && s.localization_mode != "direct_content_cn" {
            "3_overlay_paired"
        } else if cjk_title_no_pairing {
            "2_native_cn"
        } else if s.localization_mode == "direct_content_cn" {
            "6_direct_content_cn"
        } else if s.localization_mode == "overlay_translation" {
            if !s.translation_pairings.is_empty() {
                "3_overlay_paired"
            } else {
                "4_overlay_unpaired"
            }
        } else if s.localization_mode == "builtin_i18n" {
            "1_builtin_i18n"
        } else if s.localization_mode == "native_cn" {
            "2_native_cn"
        } else {
            // 7 vs 8
            let mut has_text = false;
            for c in &s.components {
                let comp_dir = checked(&mods_dir, &c.rel_path)?;
                if c.has_i18n_default {
                    if let Ok(Value::Object(m)) = jsonc::read(comp_dir.join("i18n/default.json")) {
                        if m.values()
                            .any(|v| v.as_str().is_some_and(|st| !st.trim().is_empty()))
                        {
                            has_text = true;
                            break;
                        }
                    }
                }
                let is_cp = c.dependencies.iter().any(|d| {
                    d.is_content_pack_for
                        && d.unique_id
                            .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
                });
                if is_cp {
                    for (_rf, doc) in load_cp_docs(&comp_dir) {
                        if scanner::field(&doc, "Changes")
                            .as_array()
                            .is_some_and(|chs| {
                                chs.iter().any(|ch| detect_cp_player_text(ch).is_some())
                            })
                        {
                            has_text = true;
                            break;
                        }
                    }
                }
                if has_text {
                    break;
                }
            }
            if has_text {
                "8_untranslated_with_text"
            } else {
                "7_no_text"
            }
        };
        *f4_calibrated.entry(cal_kind).or_default() += 1;
    }

    let clean_out = json!({
        "total_suites": suites.len(),
        "total_pairings": pairings_all.len(),
        "f1_calibrated_count": calibrated_f1.len(),
        "f1_draft_14_count": calibrated_f1.iter().filter(|x| x["in_draft_14_tables"] == true).count(),
        "f1_newly_caught_by_calibration": draft_only_diff,
        "f1_calibrated_list": calibrated_f1,
        "f4_calibrated_counts": f4_calibrated,
    });
    let clean_path = std::env::var_os("SDV_DRYRUN_OUT_JSON")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("v15_dryrun_clean.json"));
    fs::write(&clean_path, serde_json::to_vec_pretty(&clean_out)?)?;
    println!(
        "CLEAN F1: calibrated={}, draft14={}, newly_caught={}",
        calibrated_f1.len(),
        calibrated_f1
            .iter()
            .filter(|x| x["in_draft_14_tables"] == true)
            .count(),
        draft_only_diff.len()
    );
    println!("CLEAN F4 calibrated: {f4_calibrated:#?}");
    println!("Saved clean summary to: {}", txt(&clean_path));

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
