use super::*;
use crate::npc::encode_rgba_png;
use crate::tests::sandbox;
use serde_json::json;
use std::time::Instant;

const BUILTIN_MOD_DLL: &str = "SdvModManager.NpcLook.dll";

#[test]
fn builtin_dll_verifier_rejects_wrong_payload() -> AppResult<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join(BUILTIN_MOD_DLL);
    fs::write(&path, b"broken")?;
    assert!(verify_builtin_dll(&path)
        .unwrap_err()
        .message
        .contains("SHA-256"));
    fs::write(&path, BUNDLED_DLL)?;
    verify_builtin_dll(&path)
}

fn write_test_file(p: impl AsRef<Path>, data: impl AsRef<[u8]>) -> AppResult<()> {
    let p = p.as_ref();
    fs::create_dir_all(p.parent().ok_or_else(invalid)?)?;
    fs::write(p, data)?;
    Ok(())
}

fn sample_png(w: u32, h: u32, tint: u8) -> AppResult<Vec<u8>> {
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for i in 0..((w as usize) * (h as usize)) {
        rgba.push(tint);
        rgba.push(((i % 251) as u8).wrapping_add(tint));
        rgba.push(200);
        rgba.push(255);
    }
    encode_rgba_png(w, h, &rgba)
}

fn push_7bit(buf: &mut Vec<u8>, mut v: usize) {
    while v >= 0x80 {
        buf.push(((v as u8) & 0x7F) | 0x80);
        v >>= 7;
    }
    buf.push(v as u8);
}

/// 构造用于单测的合法 XNB v5 Texture2D 文件（支持未压缩 0x01 与 LZ4 0x41）
fn sample_xnb_texture2d(w: u32, h: u32, tint: u8, use_lz4: bool) -> Vec<u8> {
    let mut payload = Vec::new();
    push_7bit(&mut payload, 1);
    let reader = b"Microsoft.Xna.Framework.Content.Texture2DReader";
    push_7bit(&mut payload, reader.len());
    payload.extend_from_slice(reader);
    payload.extend_from_slice(&0u32.to_le_bytes());
    push_7bit(&mut payload, 0);
    push_7bit(&mut payload, 1);
    payload.extend_from_slice(&0u32.to_le_bytes()); // SurfaceFormat.Color
    payload.extend_from_slice(&w.to_le_bytes());
    payload.extend_from_slice(&h.to_le_bytes());
    payload.extend_from_slice(&1u32.to_le_bytes());
    let pixels = vec![tint; (w as usize) * (h as usize) * 4];
    payload.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    payload.extend_from_slice(&pixels);

    let mut out = Vec::new();
    out.extend_from_slice(b"XNBw\x05");
    if use_lz4 {
        out.push(0x41);
        let mut lz4 = Vec::new();
        let len = payload.len();
        if len < 15 {
            lz4.push((len as u8) << 4);
        } else {
            lz4.push(0xF0);
            let mut rem = len - 15;
            while rem >= 255 {
                lz4.push(255);
                rem -= 255;
            }
            lz4.push(rem as u8);
        }
        lz4.extend_from_slice(&payload);
        let total_size = (14 + lz4.len()) as u32;
        out.extend_from_slice(&total_size.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&lz4);
    } else {
        out.push(0x01);
        let total_size = (10 + payload.len()) as u32;
        out.extend_from_slice(&total_size.to_le_bytes());
        out.extend_from_slice(&payload);
    }
    out
}

/// 便捷构建辅助：从测试沙盒引擎生成 looks 报告并输出 XNB 缓存到指定临时目录
fn build_for_test(e: &mut Engine, cache_dir: &Path) -> AppResult<BuildLooksReport> {
    let lib = e.lib()?.clone();
    let (npc_cache, _) = e.ensure_npc_cache()?;
    Ok(build_looks_report(
        Path::new(&e.cfg.public.game_dir),
        e.mods(),
        &lib.suites,
        &npc_cache,
        Some(cache_dir),
    ))
}

/// 校验每个 Option 末尾必须是不带任何条件的兜底变体，且贴图路径/资产符合数据契约
fn assert_option_invariants(opt: &LookOption) {
    assert!(!opt.variants.is_empty(), "Option `{}` 不应为空变体", opt.id);
    let last = opt.variants.last().expect("兜底变体");
    assert!(
        last.season.is_none()
            && last.indoors
            && last.outdoors
            && !last.is_island_attire
            && last.condition.is_none(),
        "Option `{}` 末尾必须是无条件兜底变体，实际为: {:?}",
        opt.id,
        last
    );
    for v in &opt.variants {
        match &v.texture {
            LookTexture::File(file) => {
                assert!(
                    file.to_ascii_lowercase().ends_with(".png"),
                    "texture.file 只能是 png: {file}"
                );
                assert!(Path::new(file).is_absolute(), "texture.file 必须是绝对路径");
            }
            LookTexture::Asset(asset) => {
                assert!(!asset.is_empty(), "texture.asset 不应为空");
            }
        }
    }
}

#[test]
fn sha256_and_xnb_cache_incremental() -> AppResult<()> {
    // 校验标准 SHA-256 向量（"abc"）
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let tmp = tempfile::tempdir()?;
    let xnb_path = tmp.path().join("Abigail.xnb");
    let cache_dir = tmp.path().join("cache");
    write_test_file(&xnb_path, sample_xnb_texture2d(128, 192, 99, true))?;

    let cache1 = XnbCache::new(Some(&cache_dir));
    let (first, w1, h1) = cache1.resolve(&xnb_path).expect("首次解码缓存 PNG");
    assert_eq!((w1, h1), (128, 192));
    assert!(first.exists());
    assert!(first.to_string_lossy().ends_with(".png"));
    let mtime1 = fs::metadata(&first)?.modified()?;

    // 重新构造新的缓存器对同一内容 XNB 调用应命中磁盘增量缓存且不重写文件
    let cache2 = XnbCache::new(Some(&cache_dir));
    let (second, w2, h2) = cache2.resolve(&xnb_path).expect("二次命中缓存 PNG");
    assert_eq!(first, second);
    assert_eq!((w2, h2), (128, 192));
    let mtime2 = fs::metadata(&second)?.modified()?;
    assert_eq!(mtime1, mtime2);

    // 验证 PNG 内容尺寸合法
    assert_eq!(png_dimensions(&first), (128, 192));
    Ok(())
}

#[test]
fn fixture_abigail_ohodavi_fisharia_extensionless_xnb_and_config_filter() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;
    // 原版 Abigail 与 Sandy XNB 立绘
    write_test_file(
        tmp.path().join("Content/Portraits/Abigail.xnb"),
        sample_xnb_texture2d(128, 192, 40, false),
    )?;
    write_test_file(
        tmp.path().join("Content/Portraits/Abigail_Winter.xnb"),
        sample_xnb_texture2d(128, 192, 42, true),
    )?;
    write_test_file(
        tmp.path().join("Content/Portraits/Abigail_Beach.xnb"),
        sample_xnb_texture2d(128, 192, 44, true),
    )?;
    write_test_file(
        tmp.path().join("Content/Portraits/Sandy.xnb"),
        sample_xnb_texture2d(128, 128, 46, false),
    )?;

    // 1. OhoDavi PNG（带 config.json：Abigail_Style=Normal, Sandy=disabled）
    let oho = e.mods().join("[1]美化包/[CP] Portrait Anime Mods OhoDavi");
    write_test_file(
        oho.join("manifest.json"),
        json!({
            "Name": "OhoDavi 二次元立绘",
            "UniqueID": "OhoDavi.AnimePortraits",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:1839"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        oho.join("config.json"),
        json!({
            "Abigail": "enabled",
            "Abigail_Style": "Normal",
            "Sandy": "disabled"
        })
        .to_string(),
    )?;
    write_test_file(
        oho.join("assets/Abigail_Normal.png"),
        sample_png(128, 192, 60)?,
    )?;
    write_test_file(
        oho.join("assets/Abigail_Glasses.png"),
        sample_png(128, 192, 61)?,
    )?;
    write_test_file(
        oho.join("assets/Abigail_Winter.png"),
        sample_png(128, 192, 62)?,
    )?;
    write_test_file(
        oho.join("assets/Abigail_Beach.png"),
        sample_png(128, 192, 63)?,
    )?;
    write_test_file(oho.join("assets/Sandy.png"), sample_png(128, 128, 64)?)?;
    write_test_file(
        oho.join("content.json"),
        json!({
            "Format": "2.0.0",
            "ConfigSchema": {
                "Abigail": { "AllowValues": "enabled, disabled", "Default": "enabled" },
                "Abigail_Style": { "AllowValues": "Normal, Glasses", "Default": "Normal" },
                "Sandy": { "AllowValues": "enabled, disabled", "Default": "enabled" }
            },
            "Changes": [
                {
                    "Action": "Load",
                    "Target": "Portraits/Abigail",
                    "FromFile": "assets/Abigail_{{Abigail_Style}}.png",
                    "When": { "Abigail": "enabled" }
                },
                {
                    "Action": "Load",
                    "Target": "Portraits/Abigail_Winter",
                    "FromFile": "assets/Abigail_Winter.png",
                    "When": { "Abigail": "enabled" }
                },
                {
                    "Action": "Load",
                    "Target": "Portraits/Abigail_Beach",
                    "FromFile": "assets/Abigail_Beach.png",
                    "When": { "Abigail": "enabled" }
                },
                {
                    "Action": "Load",
                    "Target": "Portraits/Sandy",
                    "FromFile": "assets/Sandy.png",
                    "When": { "Sandy": "enabled" }
                }
            ]
        })
        .to_string(),
    )?;

    // 2. Manch's Fisharia（FromFile 省略 .xnb 后缀）
    let fish = e.mods().join("[1]美化包/Manch's Fisharia anime portraits");
    write_test_file(
        fish.join("manifest.json"),
        json!({
            "Name": "Fisharia 二次元立绘",
            "UniqueID": "Manch.FishariaPortraits",
            "Version": "1.2.0",
            "UpdateKeys": ["Nexus:21356"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        fish.join("assets/Abigail.xnb"),
        sample_xnb_texture2d(128, 192, 80, false),
    )?;
    write_test_file(
        fish.join("assets/Abigail_Winter.xnb"),
        sample_xnb_texture2d(128, 192, 82, true),
    )?;
    write_test_file(
        fish.join("assets/Abigail_Beach.xnb"),
        sample_xnb_texture2d(128, 192, 84, true),
    )?;
    write_test_file(
        fish.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "Load",
                    "Target": "Portraits/Abigail",
                    "FromFile": "assets/Abigail"
                },
                {
                    "Action": "Load",
                    "Target": "Portraits/Abigail_Winter",
                    "FromFile": "assets/Abigail_Winter"
                },
                {
                    "Action": "Load",
                    "Target": "Portraits/Abigail_Beach",
                    "FromFile": "assets/Abigail_Beach"
                }
            ]
        })
        .to_string(),
    )?;

    let cache_dir = tmp.path().join("out_cache");
    let report = build_for_test(&mut e, &cache_dir)?;

    // 验证 Abigail：应含 vanilla + OhoDavi + Fisharia 三个立绘候选
    let ab = report
        .looks
        .npcs
        .get("Abigail")
        .expect("Abigail 应出现在 looks.json");
    assert_eq!(ab.display_name, "阿比盖尔");
    assert!(!ab.portraiture_managed);
    assert_eq!(ab.portrait.options.len(), 3);
    assert!(ab.portrait.options.iter().any(|o| o.id == "vanilla"));
    let oho_opt = ab
        .portrait
        .options
        .iter()
        .find(|o| o.id == "nexus:1839")
        .expect("OhoDavi 候选");
    assert!(!oho_opt.partial);
    assert_option_invariants(oho_opt);
    // Abigail_Style=Normal 应解析为 Normal 而非 Glasses，且包含冬装和海滩装
    assert!(oho_opt
        .variants
        .iter()
        .any(|v| v.season.as_deref() == Some("Winter")));
    assert!(oho_opt.variants.iter().any(|v| v.is_island_attire));
    let oho_fallback = oho_opt.variants.last().unwrap();
    match &oho_fallback.texture {
        LookTexture::File(file) => {
            assert!(file.ends_with("Abigail_Normal.png"), "实际路径: {file}");
        }
        other => panic!("期望 File 变体，实际 {other:?}"),
    }

    // 验证 Fisharia 省略后缀 .xnb 被转成 cache/*.png
    let fish_opt = ab
        .portrait
        .options
        .iter()
        .find(|o| o.id == "nexus:21356")
        .expect("Fisharia 候选");
    assert!(!fish_opt.partial);
    assert_option_invariants(fish_opt);
    assert!(fish_opt
        .variants
        .iter()
        .any(|v| v.season.as_deref() == Some("Winter")));
    assert!(fish_opt.variants.iter().any(|v| v.is_island_attire));
    for v in &fish_opt.variants {
        match &v.texture {
            LookTexture::File(file) => {
                assert!(
                    Path::new(file).starts_with(&cache_dir) && file.ends_with(".png"),
                    "Fisharia XNB 应输出到 cache/*.png，实际: {file}"
                );
                assert!(Path::new(file).exists());
            }
            other => panic!("期望 cache File，实际 {other:?}"),
        }
    }

    assert!(
        ab.portrait
            .options
            .iter()
            .any(|o| o.id == ab.portrait.default_option_id),
        "defaultOptionId 必须在候选列表内"
    );

    // 验证 Sandy：OhoDavi 已在 config.json 设为 disabled，应被过滤（只剩 vanilla，不足 2 套不进入可切换列表）
    assert!(
        !report.looks.npcs.contains_key("Sandy"),
        "Sandy=disabled 过滤后仅剩原版，不应成为可切换角色"
    );

    // 校验 looks.json 序列化字段严格符合数据契约 v1（camelCase + { "file": ... }）
    let serialized: Value = serde_json::to_value(&report.looks)?;
    assert_eq!(serialized["version"], 1);
    assert!(serialized["generatedAt"].is_string());
    let ab_json = &serialized["npcs"]["Abigail"];
    assert_eq!(ab_json["displayName"], "阿比盖尔");
    assert_eq!(ab_json["portraitureManaged"], false);
    assert!(ab_json["portrait"]["defaultOptionId"].is_string());
    assert!(ab_json["portrait"]["options"][0]["variants"][0]["isIslandAttire"].is_boolean());
    assert!(ab_json["portrait"]["options"][0]["variants"][0]["texture"]["file"].is_string());
    Ok(())
}

#[test]
fn fixture_jas_three_packs_and_seasonal_only_fallback() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;
    write_test_file(
        tmp.path().join("Content/Portraits/Jas.xnb"),
        sample_xnb_texture2d(128, 128, 20, false),
    )?;
    write_test_file(
        tmp.path().join("Content/Characters/Jas.xnb"),
        sample_xnb_texture2d(64, 128, 22, false),
    )?;

    // 包 1：OhoDavi（a+c1）
    let m1 = e.mods().join("[1]美化包/PackA_OhoDavi");
    write_test_file(
        m1.join("manifest.json"),
        json!({
            "Name": "OhoDavi",
            "UniqueID": "Test.OhoDaviJas",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:1839"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(m1.join("assets/Jas.png"), sample_png(128, 128, 30)?)?;
    write_test_file(m1.join("assets/Jas_Winter.png"), sample_png(128, 128, 31)?)?;
    write_test_file(
        m1.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Jas", "FromFile": "assets/Jas.png" },
                { "Action": "Load", "Target": "Portraits/Jas_Winter", "FromFile": "assets/Jas_Winter.png" }
            ]
        })
        .to_string(),
    )?;

    // 包 2：Fisharia（a+c1，季节 Token 展开）
    let m2 = e.mods().join("[1]美化包/PackB_Fisharia");
    write_test_file(
        m2.join("manifest.json"),
        json!({
            "Name": "Fisharia",
            "UniqueID": "Test.FishariaJas",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:21356"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(m2.join("assets/Jas_Spring.png"), sample_png(128, 128, 40)?)?;
    write_test_file(m2.join("assets/Jas_Summer.png"), sample_png(128, 128, 41)?)?;
    write_test_file(m2.join("assets/Jas_Fall.png"), sample_png(128, 128, 42)?)?;
    write_test_file(m2.join("assets/Jas_Winter.png"), sample_png(128, 128, 43)?)?;
    write_test_file(
        m2.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditImage",
                    "Target": "Portraits/Jas",
                    "FromFile": "assets/Jas_{{Season}}.png"
                }
            ]
        })
        .to_string(),
    )?;

    // 包 3：RizumJasRedraw（立绘有常服+冬装，行走图仅有 Characters/Jas_Winter）
    let m3 = e.mods().join("[1]美化包/[CP]RizumJasRedraw");
    write_test_file(
        m3.join("manifest.json"),
        json!({
            "Name": "RizumJasRedraw",
            "UniqueID": "Test.RizumJas",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:32001"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(m3.join("assets/Jas.png"), sample_png(128, 128, 50)?)?;
    write_test_file(m3.join("assets/Jas_Winter.png"), sample_png(128, 128, 51)?)?;
    write_test_file(
        m3.join("assets/Jas_Sprite_Winter.png"),
        sample_png(64, 128, 52)?,
    )?;
    write_test_file(
        m3.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Jas", "FromFile": "assets/Jas.png" },
                { "Action": "Load", "Target": "Portraits/Jas_Winter", "FromFile": "assets/Jas_Winter.png" },
                { "Action": "Load", "Target": "Characters/Jas_Winter", "FromFile": "assets/Jas_Sprite_Winter.png" }
            ]
        })
        .to_string(),
    )?;

    let cache_dir = tmp.path().join("cache");
    let report = build_for_test(&mut e, &cache_dir)?;

    let jas = report
        .looks
        .npcs
        .get("Jas")
        .expect("Jas 应出现在 looks.json");
    // 立绘应包含 vanilla + 3 套美化 = 4 套
    assert_eq!(jas.portrait.options.len(), 4);
    for opt in &jas.portrait.options {
        assert_option_invariants(opt);
    }
    let fish = jas
        .portrait
        .options
        .iter()
        .find(|o| o.id == "nexus:21356")
        .expect("Fisharia 四季展开");
    assert!(fish.variants.len() >= 4);

    // 行走图应包含 vanilla + RizumJasRedraw = 2 套，且 Rizum 仅冬季图需标 partial 并使用本套贴图兜底
    assert_eq!(jas.sprite.options.len(), 2);
    let rizum_sp = jas
        .sprite
        .options
        .iter()
        .find(|o| o.id == "nexus:32001")
        .expect("Rizum 行走图");
    assert!(rizum_sp.partial, "仅含冬季行走图应标 partial");
    assert!(!rizum_sp.notes.is_empty());
    assert_option_invariants(rizum_sp);
    // 兜底必须使用 Rizum 自己的贴图，绝不借用原版或其他包
    match &rizum_sp.variants.last().unwrap().texture {
        LookTexture::File(file) => assert!(file.contains("RizumJasRedraw")),
        other => panic!("应使用本套贴图文件兜底，实际: {other:?}"),
    }
    Ok(())
}

#[test]
fn fixture_alissa_rsv_base_and_seasonal_outfits_d_class() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;

    // 1. RSV 本体（新增 NPC Alissa，并 Load Portraits/Alissa 与 Portraits/Alissa_winter）
    let rsv = e.mods().join("[1]里村/[CP] Ridgeside Village");
    write_test_file(
        rsv.join("manifest.json"),
        json!({
            "Name": "Ridgeside Village",
            "UniqueID": "Rafseazz.RSVCP",
            "Version": "2.5.0",
            "UpdateKeys": ["Nexus:7286"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(rsv.join("assets/Alissa.png"), sample_png(128, 192, 10)?)?;
    write_test_file(
        rsv.join("assets/Alissa_winter.png"),
        sample_png(128, 192, 11)?,
    )?;
    write_test_file(rsv.join("assets/Alissa_sp.png"), sample_png(64, 128, 12)?)?;
    write_test_file(
        rsv.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "Entries": {
                        "Alissa": {
                            "DisplayName": "艾丽莎",
                            "CanSocialize": true,
                            "Appearance": [
                                {
                                    "Id": "RSV.Alissa.Winter",
                                    "Season": "Winter",
                                    "Portrait": "Portraits/Alissa_winter",
                                    "Sprite": "Characters/Alissa"
                                },
                                {
                                    "Id": "RSV.Alissa.Default",
                                    "Portrait": "Portraits/Alissa",
                                    "Sprite": "Characters/Alissa"
                                }
                            ]
                        }
                    }
                },
                { "Action": "Load", "Target": "Portraits/Alissa", "FromFile": "assets/Alissa.png" },
                { "Action": "Load", "Target": "Portraits/Alissa_winter", "FromFile": "assets/Alissa_winter.png" },
                { "Action": "Load", "Target": "Characters/Alissa", "FromFile": "assets/Alissa_sp.png" }
            ]
        })
        .to_string(),
    )?;

    // 2. RSV Seasonal Outfits（d 类 Appearance：独占 Alissa_spring → {asset}；竞争 Alissa_winter → {file}；含 {{IsOddYear}} 节日装 → partial）
    let seasonal = e.mods().join("[1]里村/[CP] RSV Seasonal Outfits");
    write_test_file(
        seasonal.join("manifest.json"),
        json!({
            "Name": "RSV 季节服装",
            "UniqueID": "Poltergeister.RSVSeasonal",
            "Version": "2.0.0",
            "UpdateKeys": ["Nexus:14424"],
            "Dependencies": [{ "UniqueID": "Rafseazz.RSVCP", "IsRequired": true }],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        seasonal.join("config.json"),
        json!({ "Alissa": "enabled" }).to_string(),
    )?;
    write_test_file(
        seasonal.join("assets/Alissa_spring.png"),
        sample_png(128, 192, 70)?,
    )?;
    write_test_file(
        seasonal.join("assets/Alissa_winter.png"),
        sample_png(128, 192, 71)?,
    )?;
    write_test_file(
        seasonal.join("assets/Alissa_sp_spring.png"),
        sample_png(64, 128, 72)?,
    )?;
    write_test_file(
        seasonal.join("content.json"),
        json!({
            "Format": "2.0.0",
            "ConfigSchema": {
                "Alissa": { "AllowValues": "enabled, disabled", "Default": "enabled" }
            },
            "DynamicTokens": [
                {
                    "Name": "SeasonalAlissaToken",
                    "Value": "true",
                    "When": { "Alissa": "enabled" }
                }
            ],
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Alissa_spring", "FromFile": "assets/Alissa_spring.png" },
                { "Action": "Load", "Target": "Portraits/Alissa_winter", "FromFile": "assets/Alissa_winter.png" },
                { "Action": "Load", "Target": "Characters/Alissa_spring", "FromFile": "assets/Alissa_sp_spring.png" },
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "TargetField": ["Alissa", "Appearance"],
                    "Entries": {
                        "Alissa.Spring": {
                            "Id": "Alissa.Spring",
                            "Condition": "{{Alissa|contains=enabled}}, SEASON spring, {{SeasonalAlissaToken}}",
                            "Precedence": -100,
                            "Portrait": "Portraits/Alissa_spring",
                            "Sprite": "Characters/Alissa_spring"
                        },
                        "Alissa.Winter": {
                            "Id": "Alissa.Winter",
                            "Condition": "{{Alissa|contains=enabled}}, SEASON winter",
                            "Precedence": -100,
                            "Portrait": "Portraits/Alissa_winter",
                            "Sprite": "Characters/Alissa_spring"
                        },
                        "Alissa.SpiritsEve1": {
                            "Id": "Alissa.SpiritsEve1",
                            "Condition": "IS_EVENT festival_fall27, {{IsOddYear}}",
                            "Precedence": -200,
                            "Portrait": "Portraits/Alissa_spring",
                            "Sprite": "Characters/Alissa_spring"
                        }
                    }
                }
            ]
        })
        .to_string(),
    )?;

    let cache_dir = tmp.path().join("cache");
    let report = build_for_test(&mut e, &cache_dir)?;

    let alissa = report
        .looks
        .npcs
        .get("Alissa")
        .expect("Alissa 应出现在 looks.json");
    assert_eq!(alissa.display_name, "艾丽莎");
    // 模组新增 NPC 不应出现 vanilla，应包含 RSV 本体 + RSV Seasonal Outfits 2 套
    assert!(!alissa.portrait.options.iter().any(|o| o.id == "vanilla"));
    assert_eq!(alissa.portrait.options.len(), 2);
    assert_eq!(alissa.sprite.options.len(), 2);

    let seasonal_p = alissa
        .portrait
        .options
        .iter()
        .find(|o| o.id == "nexus:14424")
        .expect("RSV Seasonal 立绘");
    assert_option_invariants(seasonal_p);
    // 含 {{IsOddYear}} 节日装丢弃后应标 partial 并含中文 notes
    assert!(seasonal_p.partial);
    assert!(
        seasonal_p.notes.iter().any(|n| n.contains("节日")),
        "notes 应提示节日装回退: {:?}",
        seasonal_p.notes
    );
    // 独占资产 Portraits/Alissa_spring 应输出 { asset }
    let spring_v = seasonal_p
        .variants
        .iter()
        .find(|v| v.season.as_deref() == Some("Spring"))
        .expect("春装变体");
    assert_eq!(
        spring_v.texture,
        LookTexture::Asset("Portraits/Alissa_spring".into())
    );
    // 静态 token {{Alissa|contains=enabled}} 和 {{SeasonalAlissaToken}} 应已被清洗
    assert!(spring_v.condition.is_none());

    // 竞争资产 Portraits/Alissa_winter（RSV 本体和 Seasonal 都提供）应输出 { file }
    let winter_v = seasonal_p
        .variants
        .iter()
        .find(|v| v.season.as_deref() == Some("Winter"))
        .expect("冬装变体");
    match &winter_v.texture {
        LookTexture::File(file) => {
            assert!(file.contains("RSV Seasonal Outfits") && file.ends_with("Alissa_winter.png"));
        }
        other => panic!("竞争资产应输出 File，实际: {other:?}"),
    }
    // 校验 LookTexture::Asset 的 JSON 序列化形态为 { "asset": "..." }
    let spring_json = serde_json::to_value(spring_v)?;
    assert_eq!(spring_json["texture"]["asset"], "Portraits/Alissa_spring");
    Ok(())
}

#[test]
fn fixture_wizard_five_mods_overlay_and_cmct_contention() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;
    write_test_file(
        tmp.path().join("Content/Portraits/Wizard.xnb"),
        sample_xnb_texture2d(128, 128, 10, false),
    )?;
    write_test_file(
        tmp.path().join("Content/Characters/Wizard.xnb"),
        sample_xnb_texture2d(64, 128, 12, false),
    )?;

    // 1. SVE
    let sve = e.mods().join("[1]SVE/[CP] SVE");
    write_test_file(
        sve.join("manifest.json"),
        json!({
            "Name": "Stardew Valley Expanded",
            "UniqueID": "FlashShifter.StardewValleyExpandedCP",
            "Version": "1.15.0",
            "UpdateKeys": ["Nexus:3753"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(sve.join("assets/Wizard.png"), sample_png(128, 128, 20)?)?;
    write_test_file(sve.join("assets/Wizard_sp.png"), sample_png(64, 128, 21)?)?;
    write_test_file(
        sve.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "EditImage", "Target": "Portraits/Wizard", "FromFile": "assets/Wizard.png" },
                { "Action": "EditImage", "Target": "Characters/Wizard", "FromFile": "assets/Wizard_sp.png" }
            ]
        })
        .to_string(),
    )?;

    // 2. OhoDavi
    let oho = e.mods().join("[1]美化包/OhoDavi");
    write_test_file(
        oho.join("manifest.json"),
        json!({
            "Name": "OhoDavi",
            "UniqueID": "OhoDavi.Portraits",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:1839"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(oho.join("assets/Wizard.png"), sample_png(128, 128, 30)?)?;
    write_test_file(
        oho.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Wizard", "FromFile": "assets/Wizard.png" }
            ]
        })
        .to_string(),
    )?;

    // 3. Fisharia
    let fish = e.mods().join("[1]美化包/Fisharia");
    write_test_file(
        fish.join("manifest.json"),
        json!({
            "Name": "Fisharia",
            "UniqueID": "Manch.Fisharia",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:21356"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        fish.join("assets/Wizard.xnb"),
        sample_xnb_texture2d(128, 128, 40, true),
    )?;
    write_test_file(
        fish.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Wizard", "FromFile": "assets/Wizard" }
            ]
        })
        .to_string(),
    )?;

    // 4. SCC SVE（通过 Appearance 引用 Portraits/Magnus_Spring，含 config.json）
    let scc = e.mods().join("[1]美化包/[CP] Seasonal Cute Characters SVE");
    write_test_file(
        scc.join("manifest.json"),
        json!({
            "Name": "Seasonal Cute Characters SVE",
            "UniqueID": "Poltergeister.SeasonalCuteSpritesSVE",
            "Version": "3.0.0",
            "UpdateKeys": ["Nexus:5969"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        scc.join("config.json"),
        json!({ "SlightlyCuterMagnus": "true" }).to_string(),
    )?;
    write_test_file(
        scc.join("assets/Magnus_Spring.png"),
        sample_png(128, 128, 50)?,
    )?;
    write_test_file(scc.join("assets/Magnus_Sp.png"), sample_png(64, 128, 51)?)?;
    write_test_file(
        scc.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Magnus_Spring", "FromFile": "assets/Magnus_Spring.png" },
                { "Action": "Load", "Target": "Characters/Magnus_Spring", "FromFile": "assets/Magnus_Sp.png" },
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "TargetField": ["Wizard", "Appearance"],
                    "Entries": {
                        "SCC.Wizard.Spring": {
                            "Id": "SCC.Wizard.Spring",
                            "Season": "Spring",
                            "Portrait": "Portraits/Magnus_Spring",
                            "Sprite": "Characters/Magnus_Spring"
                        }
                    }
                }
            ]
        })
        .to_string(),
    )?;

    // 5. Romanceable Rasmodia（共享 Characters/Wizard 上有 Overlay 鼻梁叠加 → 丢弃标 partial；
    //    独占 Characters/Rasmodia_Winter 上有 Overlay → 保留为 {asset}；
    //    同时通过 CMCT 读取 SCC 的 config 对 Portraits/Magnus_Spring 做 EditImage 制造竞争）
    let ras = e.mods().join("[1]SVE/[CP] Romanceable Rasmodia");
    write_test_file(
        ras.join("manifest.json"),
        json!({
            "Name": "Romanceable Rasmodia",
            "UniqueID": "Himetarts.Rasmodia",
            "Version": "2.0.0",
            "UpdateKeys": ["Nexus:7000"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(ras.join("assets/Rasmodia_p.png"), sample_png(128, 128, 60)?)?;
    write_test_file(ras.join("assets/Rasmodia_sp.png"), sample_png(64, 128, 61)?)?;
    write_test_file(
        ras.join("assets/Rasmodia_winter_sp.png"),
        sample_png(64, 128, 62)?,
    )?;
    write_test_file(ras.join("assets/NoseOverlay.png"), sample_png(64, 128, 63)?)?;
    write_test_file(
        ras.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "EditImage", "Target": "Portraits/Wizard", "FromFile": "assets/Rasmodia_p.png" },
                { "Action": "EditImage", "Target": "Characters/Wizard", "FromFile": "assets/Rasmodia_sp.png" },
                {
                    "Action": "EditImage",
                    "Target": "Characters/Wizard",
                    "FromFile": "assets/NoseOverlay.png",
                    "PatchMode": "Overlay"
                },
                { "Action": "Load", "Target": "Characters/Rasmodia_Winter", "FromFile": "assets/Rasmodia_winter_sp.png" },
                {
                    "Action": "EditImage",
                    "Target": "Characters/Rasmodia_Winter",
                    "FromFile": "assets/NoseOverlay.png",
                    "PatchMode": "Overlay"
                },
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "TargetField": ["Wizard", "Appearance"],
                    "Entries": {
                        "Rasmodia.Winter": {
                            "Id": "Rasmodia.Winter",
                            "Season": "Winter",
                            "Portrait": "Portraits/Wizard",
                            "Sprite": "Characters/Rasmodia_Winter"
                        }
                    }
                },
                {
                    "Action": "EditImage",
                    "Target": "Portraits/Magnus_Spring",
                    "FromFile": "assets/Rasmodia_p.png",
                    "When": {
                        "Spiderbuttons.CMCT/Config: Poltergeister.SeasonalCuteSpritesSVE, SlightlyCuterMagnus": "true"
                    }
                }
            ]
        })
        .to_string(),
    )?;

    let cache_dir = tmp.path().join("cache");
    let report = build_for_test(&mut e, &cache_dir)?;

    let wiz = report
        .looks
        .npcs
        .get("Wizard")
        .expect("Wizard 应出现在 looks.json");
    // 立绘应包含 vanilla + 5 个模组 = 6 套
    assert_eq!(wiz.portrait.options.len(), 6);
    for o in &wiz.portrait.options {
        assert_option_invariants(o);
    }

    // 验证 SCC SVE 的 Portraits/Magnus_Spring 因被 Rasmodia CMCT 编辑而竞争，必须输出 { file }；
    // 而 Characters/Magnus_Spring 仅由 SCC SVE 提供，应输出 { asset }
    let scc_p = wiz
        .portrait
        .options
        .iter()
        .find(|o| o.id == "nexus:5969")
        .expect("SCC SVE 立绘");
    let scc_p_spring = scc_p
        .variants
        .iter()
        .find(|v| v.season.as_deref() == Some("Spring"))
        .expect("SCC 春装立绘");
    assert!(
        matches!(scc_p_spring.texture, LookTexture::File(_)),
        "Magnus_Spring 立绘已被 Rasmodia CMCT 竞争，应输出 File，实际: {:?}",
        scc_p_spring.texture
    );
    let scc_sp = wiz
        .sprite
        .options
        .iter()
        .find(|o| o.id == "nexus:5969")
        .expect("SCC SVE 行走图");
    let scc_sp_spring = scc_sp
        .variants
        .iter()
        .find(|v| v.season.as_deref() == Some("Spring"))
        .expect("SCC 春装行走图");
    assert_eq!(
        scc_sp_spring.texture,
        LookTexture::Asset("Characters/Magnus_Spring".into())
    );

    // 验证 Rasmodia 行走图：共享 Characters/Wizard 的叠加应被丢弃并标 partial；
    // 独占 Characters/Rasmodia_Winter 应保留为 { asset }
    let ras_sp = wiz
        .sprite
        .options
        .iter()
        .find(|o| o.id == "nexus:7000")
        .expect("Rasmodia 行走图");
    assert!(ras_sp.partial, "共享资源叠加被丢弃后应标 partial");
    assert!(
        ras_sp.notes.iter().any(|n| n.contains("叠加")),
        "notes 应包含局部叠加说明: {:?}",
        ras_sp.notes
    );
    let ras_winter = ras_sp
        .variants
        .iter()
        .find(|v| v.season.as_deref() == Some("Winter"))
        .expect("Rasmodia 冬装");
    assert_eq!(
        ras_winter.texture,
        LookTexture::Asset("Characters/Rasmodia_Winter".into())
    );
    Ok(())
}

#[test]
fn fixture_sophia_overlay_only_portraiture_and_hd_excluded() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;

    // 1. SVE 定义 Sophia 本体
    let sve = e.mods().join("[1]SVE/[CP] SVE");
    write_test_file(
        sve.join("manifest.json"),
        json!({
            "Name": "SVE",
            "UniqueID": "FlashShifter.StardewValleyExpandedCP",
            "Version": "1.15.0",
            "UpdateKeys": ["Nexus:3753"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(sve.join("assets/Sophia.png"), sample_png(128, 192, 10)?)?;
    write_test_file(sve.join("assets/Sophia_sp.png"), sample_png(64, 128, 11)?)?;
    write_test_file(
        sve.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "Entries": { "Sophia": { "DisplayName": "索菲亚", "CanSocialize": true } }
                },
                { "Action": "Load", "Target": "Portraits/Sophia", "FromFile": "assets/Sophia.png" },
                { "Action": "Load", "Target": "Characters/Sophia", "FromFile": "assets/Sophia_sp.png" }
            ]
        })
        .to_string(),
    )?;

    // 2. SCC SVE 标准尺寸立绘 + 行走图
    let scc = e.mods().join("[1]美化包/SCC_SVE");
    write_test_file(
        scc.join("manifest.json"),
        json!({
            "Name": "SCC SVE",
            "UniqueID": "Poltergeister.SCCSVE",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:5969"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(scc.join("assets/Sophia.png"), sample_png(128, 192, 20)?)?;
    write_test_file(scc.join("assets/Sophia_sp.png"), sample_png(64, 128, 21)?)?;
    write_test_file(
        scc.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Sophia", "FromFile": "assets/Sophia.png" },
                { "Action": "Load", "Target": "Characters/Sophia", "FromFile": "assets/Sophia_sp.png" }
            ]
        })
        .to_string(),
    )?;

    // 3. b 类纯局部叠加包（New Hairstyles for Sophia）→ 不应列为独立候选
    let hair = e.mods().join("[1]SVE/[CP] New Hairstyles for Sophia");
    write_test_file(
        hair.join("manifest.json"),
        json!({
            "Name": "New Hairstyles for Sophia",
            "UniqueID": "Test.SophiaHairOverlay",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:18001"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(hair.join("assets/Hair.png"), sample_png(128, 192, 30)?)?;
    write_test_file(
        hair.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditImage",
                    "Target": "Portraits/Sophia",
                    "FromFile": "assets/Hair.png",
                    "PatchMode": "Overlay"
                }
            ]
        })
        .to_string(),
    )?;

    // 4. f 类高清大图（512×1024，width > 128 且依赖 HDPortraits）→ 不应列为候选
    let hd = e.mods().join("[1]美化包/Sophia_HD_Portraits");
    write_test_file(
        hd.join("manifest.json"),
        json!({
            "Name": "Sophia HD Portraits",
            "UniqueID": "Test.SophiaHD",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:18002"],
            "Dependencies": [{ "UniqueID": "tlitookilakin.HDPortraits", "IsRequired": true }],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(hd.join("assets/Sophia_hd.png"), sample_png(512, 1024, 40)?)?;
    write_test_file(
        hd.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Sophia", "FromFile": "assets/Sophia_hd.png" }
            ]
        })
        .to_string(),
    )?;

    // 5. e 类 Portraiture（Mods/Portraiture/Portraits/Anime/Sophia.png）→ portraitureManaged = true
    let port = e.mods().join("Portraiture");
    write_test_file(
        port.join("manifest.json"),
        json!({
            "Name": "Portraiture",
            "UniqueID": "Platonymous.Portraiture",
            "Version": "1.12.0",
            "EntryDll": "Portraiture.dll"
        })
        .to_string(),
    )?;
    write_test_file(
        port.join("Portraits/Anime/Sophia.png"),
        sample_png(512, 1024, 50)?,
    )?;

    let cache_dir = tmp.path().join("cache");
    let report = build_for_test(&mut e, &cache_dir)?;

    let sophia = report
        .looks
        .npcs
        .get("Sophia")
        .expect("Sophia 应出现在 looks.json");
    assert!(
        sophia.portraiture_managed,
        "Portraiture 接管的 Sophia 应设 portraitureManaged=true"
    );
    // 只有 SVE + SCC SVE 2 个立绘候选，纯叠加包和 HD 大图包都不得入选
    let p_ids: Vec<&str> = sophia
        .portrait
        .options
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(p_ids.len(), 2, "候选应只有 SVE 与 SCC SVE，实际: {p_ids:?}");
    assert!(
        !p_ids.contains(&"nexus:18001"),
        "纯 Overlay 包不应成为独立候选"
    );
    assert!(
        !p_ids.contains(&"nexus:18002"),
        "HD 高清大图不应成为独立候选"
    );
    Ok(())
}

#[test]
fn atomic_write_skip_unchanged_choices_cleanup_and_ipc_both_sets() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;
    write_test_file(
        tmp.path().join("Content/Portraits/Abigail.xnb"),
        sample_xnb_texture2d(128, 192, 10, false),
    )?;
    write_test_file(
        tmp.path().join("Content/Characters/Abigail.xnb"),
        sample_xnb_texture2d(64, 128, 11, false),
    )?;

    // 仅含立绘的美化包 OhoDavi
    let oho = e.mods().join("OhoDavi");
    write_test_file(
        oho.join("manifest.json"),
        json!({
            "Name": "OhoDavi",
            "UniqueID": "Test.OhoDavi",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:1839"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(oho.join("assets/Abigail.png"), sample_png(128, 192, 20)?)?;
    write_test_file(
        oho.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail.png" }
            ]
        })
        .to_string(),
    )?;

    // 立绘+行走图双覆盖美化包 Fisharia
    let fish = e.mods().join("Fisharia");
    write_test_file(
        fish.join("manifest.json"),
        json!({
            "Name": "Fisharia",
            "UniqueID": "Test.Fisharia",
            "Version": "1.0.0",
            "UpdateKeys": ["Nexus:21356"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(fish.join("assets/Abigail_p.png"), sample_png(128, 192, 30)?)?;
    write_test_file(fish.join("assets/Abigail_sp.png"), sample_png(64, 128, 31)?)?;
    write_test_file(
        fish.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail_p.png" },
                { "Action": "Load", "Target": "Characters/Abigail", "FromFile": "assets/Abigail_sp.png" }
            ]
        })
        .to_string(),
    )?;

    // 安装内置模组（自动生成 looks.json）
    let inst = e.install_npc_look_mod()?;
    assert!(inst.status.installed && inst.status.enabled);
    let mod_rel = inst.status.rel_path.as_ref().expect("rel_path");
    let mod_dir = e.mods().join(mod_rel);
    let looks_path = mod_dir.join("looks.json");
    let choices_path = mod_dir.join("choices.json");
    assert!(looks_path.exists());
    let first_gen_at = inst.status.looks_generated_at.clone().expect("generatedAt");

    // 1. 验证原子写：内容未变时 write_looks_if_changed 返回 false 且保留原 generatedAt
    let mut same_looks: LooksFile = serde_json::from_slice(&fs::read(&looks_path)?)?;
    same_looks.generated_at = "2099-01-01T00:00:00Z".into();
    let wrote = write_looks_if_changed(&looks_path, &same_looks)?;
    assert!(!wrote, "npcs 内容未变化时不应重写 looks.json");
    let reloaded: LooksFile = serde_json::from_slice(&fs::read(&looks_path)?)?;
    assert_eq!(reloaded.generated_at, first_gen_at);

    // 2. 验证汇总接口与 sets 并集字段（OhoDavi 仅立绘、Fisharia 双覆盖）
    let summary = e.get_npc_look_summary()?;
    assert_eq!(summary.switchable_npc_count, 1);
    assert_eq!(summary.portrait_switchable_count, 1);
    assert_eq!(summary.sprite_switchable_count, 1);
    let ab_sum = summary
        .items
        .iter()
        .find(|n| n.npc_id == "Abigail")
        .expect("Abigail 汇总");
    let oho_set = ab_sum
        .sets
        .iter()
        .find(|s| s.id == "nexus:1839")
        .expect("OhoDavi set");
    assert!(oho_set.has_portrait && !oho_set.has_sprite);
    let fish_set = ab_sum
        .sets
        .iter()
        .find(|s| s.id == "nexus:21356")
        .expect("Fisharia set");
    assert!(fish_set.has_portrait && fish_set.has_sprite);

    // 3. 验证候选接口返回缩略图、sets 及当前选择
    let cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Abigail".into(),
    })?;
    assert_eq!(cand.portrait.options.len(), 3);
    assert_eq!(cand.sprite.options.len(), 2);
    assert!(cand.portrait.options.iter().all(|o| o.preview.is_some()));

    // 4. 验证 kind="both"：先切到 Fisharia（双覆盖），再切到 OhoDavi（仅立绘，行走图回退默认 null）
    let r_both_fish = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:21356".into()),
    })?;
    assert!(r_both_fish.applied_portrait && r_both_fish.applied_sprite);
    assert_eq!(
        r_both_fish.selected_portrait_id.as_deref(),
        Some("nexus:21356")
    );
    assert_eq!(
        r_both_fish.selected_sprite_id.as_deref(),
        Some("nexus:21356")
    );

    let r_both_oho = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:1839".into()),
    })?;
    assert!(r_both_oho.applied_portrait && !r_both_oho.applied_sprite);
    assert_eq!(
        r_both_oho.selected_portrait_id.as_deref(),
        Some("nexus:1839")
    );
    assert!(
        r_both_oho.selected_sprite_id.is_none(),
        "OhoDavi 无行走图，应回退默认 null"
    );

    // 5. 验证停用 OhoDavi 后自动重生成 looks.json 并清理失效选择，同时在返回结果中通知前端
    let toggle_res = e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec!["nexus:1839".into()],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    let cleaned = toggle_res.npc_look_cleaned_choices;
    assert_eq!(cleaned.len(), 1);
    assert_eq!(cleaned[0].npc_id, "Abigail");
    assert_eq!(cleaned[0].kind, "portrait");
    assert_eq!(cleaned[0].removed_option_id, "nexus:1839");

    // 验证 choices.json 已被清理
    let cf: ChoicesFile = serde_json::from_slice(&fs::read(&choices_path)?)?;
    assert!(cf.npcs.is_empty());

    // 6. 验证损坏 choices.json 不崩溃（保留上一次成功读取的内容）
    e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "portrait".into(),
        option_id: Some("vanilla".into()),
    })?;
    fs::write(&choices_path, b"{ broken json !!!")?;
    let sum_after_corrupt = e.get_npc_look_summary()?;
    assert_eq!(
        sum_after_corrupt.items[0].selected_portrait_id.as_deref(),
        Some("vanilla"),
        "choices.json 损坏时应保留上一次成功读到的内容而不崩"
    );

    // 7. 恢复合法文件后验证批量重置
    e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("vanilla".into()),
    })?;
    let reset = e.reset_npc_look_choices(ResetNpcLookChoicesRequest {
        npc_ids: None,
        kind: None,
    })?;
    assert_eq!(reset.reset_count, 1);
    assert_eq!(reset.reset_npc_ids, vec!["Abigail".to_string()]);
    Ok(())
}

/// 两个原版角色（Abigail、Haley）+ 两个美化包：OhoDavi 两人都只有立绘，Fisharia 只有 Abigail 的立绘和行走图
fn two_npc_two_pack_fixture(e: &Engine, game: &Path) -> AppResult<()> {
    for (npc, tint) in [("Abigail", 10u8), ("Haley", 40u8)] {
        write_test_file(
            game.join(format!("Content/Portraits/{npc}.xnb")),
            sample_xnb_texture2d(128, 192, tint, false),
        )?;
        write_test_file(
            game.join(format!("Content/Characters/{npc}.xnb")),
            sample_xnb_texture2d(64, 128, tint + 1, false),
        )?;
    }
    let oho = e.mods().join("OhoDavi");
    write_test_file(
        oho.join("manifest.json"),
        json!({
            "Name": "OhoDavi", "UniqueID": "Test.OhoDavi", "Version": "1.0.0",
            "UpdateKeys": ["Nexus:1839"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(oho.join("assets/Abigail.png"), sample_png(128, 192, 20)?)?;
    write_test_file(oho.join("assets/Haley.png"), sample_png(128, 192, 21)?)?;
    write_test_file(
        oho.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail.png" },
                { "Action": "Load", "Target": "Portraits/Haley", "FromFile": "assets/Haley.png" }
            ]
        })
        .to_string(),
    )?;
    let fish = e.mods().join("Fisharia");
    write_test_file(
        fish.join("manifest.json"),
        json!({
            "Name": "Fisharia", "UniqueID": "Test.Fisharia", "Version": "1.0.0",
            "UpdateKeys": ["Nexus:21356"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(fish.join("assets/Abigail_p.png"), sample_png(128, 192, 30)?)?;
    write_test_file(fish.join("assets/Abigail_sp.png"), sample_png(64, 128, 31)?)?;
    write_test_file(
        fish.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "Load", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail_p.png" },
                { "Action": "Load", "Target": "Characters/Abigail", "FromFile": "assets/Abigail_sp.png" }
            ]
        })
        .to_string(),
    )?;
    Ok(())
}

fn read_choices(e: &mut Engine) -> AppResult<ChoicesFile> {
    let rel = e.get_npc_look_status()?.rel_path.expect("内置模组已安装");
    Ok(serde_json::from_slice(&fs::read(
        e.mods().join(rel).join("choices.json"),
    )?)?)
}

fn choice(c: &ChoicesFile, npc: &str) -> (Option<String>, Option<String>) {
    c.npcs
        .get(npc)
        .map(|x| (x.portrait.clone(), x.sprite.clone()))
        .unwrap_or((None, None))
}

#[test]
fn apply_set_to_all_only_touches_npcs_with_that_set() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;
    two_npc_two_pack_fixture(&e, tmp.path())?;
    let req = |set: &str, kind: Option<&str>| ApplyNpcLookSetToAllRequest {
        set_id: set.into(),
        kind: kind.map(Into::into),
    };

    // 内置模组没装时不能写
    assert!(e
        .apply_npc_look_set_to_all(req("nexus:1839", None))
        .is_err());
    e.install_npc_look_mod()?;
    let total = e.get_npc_look_summary()?.items.len() as u64;
    assert_eq!(total, 2, "Abigail、Haley 都能换装");

    // 整套换成 Fisharia：只有 Abigail 有这一套，Haley 保持不变
    let r = e.apply_npc_look_set_to_all(req("nexus:21356", None))?;
    assert_eq!(r.kind, "both");
    assert_eq!(r.set_name, "Fisharia");
    assert_eq!(
        (r.applied_count, r.changed_count, r.skipped_count),
        (1, 1, 1)
    );
    assert_eq!(r.applied_npc_ids, vec!["Abigail".to_string()]);
    let c = read_choices(&mut e)?;
    assert_eq!(
        choice(&c, "Abigail"),
        (Some("nexus:21356".into()), Some("nexus:21356".into()))
    );
    assert_eq!(choice(&c, "Haley"), (None, None));

    // 整套换成 OhoDavi：两人都有（只有立绘），Abigail 的行走图回到默认，和单个角色的整套切换一致
    let r = e.apply_npc_look_set_to_all(req("nexus:1839", Some("both")))?;
    assert_eq!(
        (r.applied_count, r.changed_count, r.skipped_count),
        (2, 2, 0)
    );
    let c = read_choices(&mut e)?;
    assert_eq!(choice(&c, "Abigail"), (Some("nexus:1839".into()), None));
    assert_eq!(choice(&c, "Haley"), (Some("nexus:1839".into()), None));

    // 只换行走图：只看、只改行走图；Abigail 的立绘选择不动，Haley 没有 Fisharia 行走图，跳过
    let r = e.apply_npc_look_set_to_all(req("nexus:21356", Some("sprite")))?;
    assert_eq!(
        (r.applied_count, r.changed_count, r.skipped_count),
        (1, 1, 1)
    );
    let c = read_choices(&mut e)?;
    assert_eq!(
        choice(&c, "Abigail"),
        (Some("nexus:1839".into()), Some("nexus:21356".into()))
    );
    assert_eq!(choice(&c, "Haley"), (Some("nexus:1839".into()), None));

    // 再点一次同样的：都已经是它了，不重写 choices.json
    let rel = e.get_npc_look_status()?.rel_path.expect("rel");
    let path = e.mods().join(rel).join("choices.json");
    let before = fs::read(&path)?;
    let r = e.apply_npc_look_set_to_all(req("nexus:21356", Some("sprite")))?;
    assert_eq!((r.applied_count, r.changed_count), (1, 0));
    assert_eq!(fs::read(&path)?, before);
    assert!(!path.with_extension("json.tmp").exists());

    // 原版：两人都有立绘和行走图
    let r = e.apply_npc_look_set_to_all(req("vanilla", Some("portrait")))?;
    assert_eq!((r.applied_count, r.skipped_count), (2, 0));
    let c = read_choices(&mut e)?;
    assert_eq!(
        choice(&c, "Abigail"),
        (Some("vanilla".into()), Some("nexus:21356".into()))
    );

    // 没有任何角色有的套、乱写的 kind
    let err = e
        .apply_npc_look_set_to_all(req("nexus:999999", None))
        .unwrap_err();
    assert_eq!(err.error, "NOT_FOUND");
    assert!(e
        .apply_npc_look_set_to_all(req("vanilla", Some("hat")))
        .is_err());

    // 「全部恢复默认」用现成的 reset_npc_look_choices
    let reset = e.reset_npc_look_choices(ResetNpcLookChoicesRequest {
        npc_ids: None,
        kind: None,
    })?;
    assert_eq!(reset.reset_count, 2);
    assert!(read_choices(&mut e)?.npcs.is_empty());
    Ok(())
}

#[test]
fn bisect_leaves_builtin_mod_alone_and_keeps_look_choices() -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;
    two_npc_two_pack_fixture(&e, tmp.path())?;
    e.install_npc_look_mod()?;
    let builtin_rel = e.get_npc_look_status()?.rel_path.expect("rel");
    e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:21356".into()),
    })?;
    e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Haley".into(),
        kind: "portrait".into(),
        option_id: Some("nexus:1839".into()),
    })?;
    let want = read_choices(&mut e)?;
    let builtin_enabled = |e: &mut Engine| -> AppResult<bool> {
        Ok(e.lib()?
            .suites
            .iter()
            .flat_map(|s| &s.components)
            .find(|c| c.is_builtin)
            .expect("内置模组在库里")
            .enabled)
    };

    // 内置模组不算进候选
    let pre = e.bisect_preview(BisectPreviewRequest::default())?;
    assert_eq!(pre.all_count, 2, "只有 OhoDavi、Fisharia 两个候选");
    assert!(pre
        .builtin_names
        .iter()
        .any(|n| n.contains("换装与存档保护")));

    let mut st = e.bisect_start(BisectStartRequest {
        symptom: "launch_crash".into(),
        scope: "all".into(),
        recent_days: None,
    })?;
    assert_eq!(st.candidate_count, 2);
    assert!(st
        .testing
        .iter()
        .chain(&st.paused)
        .all(|u| u.display_name != "模组管家·换装与存档保护"));
    // 两轮里两个美化包各被停一次；内置模组一直开着，选择一直不被清理（扫描一次也一样）
    for answer in ["good", "good"] {
        assert_eq!(st.paused.len(), 1);
        assert!(builtin_enabled(&mut e)?);
        e.scan_mods(ScanRequest::default())?;
        assert_eq!(read_choices(&mut e)?, want, "排查期间不应清理外观选择");
        st = e.bisect_answer(BisectAnswerRequest {
            answer: answer.into(),
        })?;
    }
    assert_eq!(st.status, "conflict");

    // 排查中玩家手动停用内置模组：收尾恢复原样时不会去动它
    e.disable_npc_look_mod()?;
    let done = e.bisect_finish(BisectFinishRequest {
        mode: "restore".into(),
    })?;
    assert!(done
        .skipped_paths
        .iter()
        .all(|p| !p.contains("sdvmodmanager.npclook")));
    assert!(!builtin_enabled(&mut e)?, "收尾不应改动内置模组的启用状态");
    assert!(e.mods().join(format!(".{builtin_rel}")).is_dir());
    e.install_npc_look_mod()?;
    assert_eq!(
        read_choices(&mut e)?,
        want,
        "恢复原样后选择还在，内置模组在排查期间也没被删改"
    );
    Ok(())
}

#[test]
fn builtin_mod_install_update_preserve_user_files_disable_rollback_and_scanner_exclusion(
) -> AppResult<()> {
    let (tmp, mut e) = sandbox()?;
    write_test_file(
        tmp.path().join("Content/Portraits/Abigail.xnb"),
        sample_xnb_texture2d(128, 192, 10, false),
    )?;

    // 1. 首次安装并通过后悔药撤销
    let inst = e.install_npc_look_mod()?;
    assert!(inst.status.installed && inst.status.enabled);
    assert_eq!(inst.action, "installed");
    let mod_dir = e.mods().join(BUILTIN_MOD_DIR_NAME);
    assert!(mod_dir.join("manifest.json").exists());
    assert!(mod_dir.join(BUILTIN_MOD_DLL).exists());

    // 验证扫描器将内置组件标为 is_builtin=true，不进更新队列、不进汉化流程、不进互斥组建议
    let lib = e.lib()?.clone();
    let bi_suite = lib
        .suites
        .iter()
        .find(|s| s.is_builtin)
        .expect("内置模组应标为 is_builtin");
    assert!(bi_suite.components.iter().all(|c| c.is_builtin));
    let uq = e.get_update_queue()?;
    assert!(!uq.items.iter().any(|u| u.suite_key == bi_suite.suite_key));
    let diff = e.get_i18n_diff(SuiteKeyPayload {
        suite_key: bi_suite.suite_key.clone(),
    })?;
    assert!(diff.components.is_empty());
    let ex_cand = e.suggest_exclusive_candidates(SuggestExclusiveRequest {
        preset_kind: "portrait".into(),
    })?;
    assert!(!ex_cand.iter().any(|c| c.suite_key == bi_suite.suite_key));

    // 后悔药回滚安装 → 内置模组目录应被移除
    e.rollback_job(JobIdPayload {
        job_id: inst.job_id.clone().expect("安装应生成 job_id"),
    })?;
    assert!(!mod_dir.exists(), "回滚安装后应删除内置模组目录");

    // 2. 模拟旧版本已安装且带有用户文件 config.json、choices.json、cache/，测试更新保留用户数据
    write_test_file(
        mod_dir.join("manifest.json"),
        json!({
            "Name": "模组管家·NPC 外观选择",
            "Author": "SDV Mod Manager",
            "Version": "0.0.1",
            "UniqueID": "SdvModManager.NpcLook",
            "EntryDll": "SdvModManager.NpcLook.dll",
            "MinimumApiVersion": "4.0.0"
        })
        .to_string(),
    )?;
    write_test_file(mod_dir.join(BUILTIN_MOD_DLL), b"OLD_DLL_BYTES")?;
    let user_cfg = r#"{"Hotkey":"F7","LinkPortraitAndSprite":false}"#;
    let user_choices = r#"{"version":1,"npcs":{}}"#;
    write_test_file(mod_dir.join("config.json"), user_cfg)?;
    write_test_file(mod_dir.join("choices.json"), user_choices)?;
    write_test_file(mod_dir.join("cache/keep_me.png"), sample_png(16, 16, 88)?)?;
    e.invalidate_library();

    let st_old = e.get_npc_look_status()?;
    assert!(st_old.installed && st_old.update_available);
    assert_eq!(st_old.installed_version.as_deref(), Some("0.0.1"));

    let upd = e.install_npc_look_mod()?;
    assert_eq!(upd.action, "updated");
    assert!(!upd.status.update_available);
    assert_eq!(fs::read_to_string(mod_dir.join("config.json"))?, user_cfg);
    assert!(mod_dir.join("choices.json").exists());
    assert!(mod_dir.join("cache/keep_me.png").exists());
    assert_eq!(fs::read(mod_dir.join(BUILTIN_MOD_DLL))?, BUNDLED_DLL);

    // 3. 停用内置模组并验证后悔药可恢复启用
    let dis = e.disable_npc_look_mod()?;
    assert_eq!(dis.action, "disabled");
    assert!(dis.status.installed && !dis.status.enabled);
    assert!(e.mods().join(format!(".{BUILTIN_MOD_DIR_NAME}")).exists());

    e.rollback_job(JobIdPayload {
        job_id: dis.job_id.clone().expect("停用应生成 job_id"),
    })?;
    let st_restored = e.get_npc_look_status()?;
    assert!(st_restored.installed && st_restored.enabled);
    Ok(())
}

/// 真实模组库只读干跑测试：
/// - 绝不读取 settings.json，通过 `config::detect()` 定位游戏目录；
/// - 绝不向真实 Mods 写入任何文件，looks.json 与 cache 全部写入临时目录；
/// - 统计覆盖到的 NPC 数、partial 原因分布，并抽查 8 位重点角色。
#[test]
#[ignore]
fn real_mods_npc_look_dry_run_read_only() -> AppResult<()> {
    let detected = config::detect();
    let game_str = std::env::var("SDV_GAME_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .or(detected.game_dir)
        .expect("未自动探测到 Stardew Valley 游戏目录，可通过 SDV_GAME_DIR 指定");
    let game_dir = PathBuf::from(&game_str);
    let mods_dir = game_dir.join("Mods");
    assert!(
        game_dir.is_dir() && mods_dir.is_dir(),
        "未找到真实星露谷目录: {}",
        game_dir.display()
    );

    // 校验真实 Mods 顶层目录修改时间前后完全一致（绝不写入真实 Mods）
    let top_stamp = |dir: &Path| -> AppResult<Vec<(String, u64)>> {
        let mut v = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let m = entry.path().symlink_metadata()?;
            let t = m
                .modified()
                .ok()
                .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            v.push((txt(entry.file_name()), t));
        }
        v.sort();
        Ok(v)
    };
    let before = top_stamp(&mods_dir)?;

    let (work_tmp, mut e) = sandbox()?;
    assert!(!e.root.starts_with(&mods_dir) && !e.root.starts_with(&game_dir));
    e.cfg.public.game_dir = txt(&game_dir);
    e.cfg.public.mods_dir = txt(&mods_dir);

    let t_lib = Instant::now();
    let lib = e.lib()?.clone();
    let lib_ms = t_lib.elapsed().as_millis();

    let t_npc = Instant::now();
    let (npc_cache, _) = e.ensure_npc_cache()?;
    let npc_ms = t_npc.elapsed().as_millis();

    let out_tmp = tempfile::tempdir()?;
    let cache_dir = out_tmp.path().join("cache");
    let looks_path = out_tmp.path().join("looks.json");

    let t_build = Instant::now();
    let report = build_looks_report(
        &game_dir,
        &mods_dir,
        &lib.suites,
        &npc_cache,
        Some(&cache_dir),
    );
    let build_ms = t_build.elapsed().as_millis();

    let wrote = write_looks_if_changed(&looks_path, &report.looks)?;
    assert!(wrote);
    let looks_size = fs::metadata(&looks_path)?.len();
    let cached_pngs = if cache_dir.is_dir() {
        fs::read_dir(&cache_dir)?.count()
    } else {
        0
    };

    // 全量断言每个 Option 末尾均有无条件兜底变体
    let mut portrait_switchable = 0usize;
    let mut sprite_switchable = 0usize;
    let mut portrait_option_entries = 0usize;
    let mut sprite_option_entries = 0usize;
    let mut portraiture_npcs = Vec::new();
    let mut partial_option_count = 0usize;
    let mut total_option_count = 0usize;

    for (npc_id, entry) in &report.looks.npcs {
        if entry.portraiture_managed {
            portraiture_npcs.push(npc_id.clone());
        }
        if entry.portrait.options.len() >= 2 {
            portrait_switchable += 1;
            portrait_option_entries += entry.portrait.options.len();
        }
        if entry.sprite.options.len() >= 2 {
            sprite_switchable += 1;
            sprite_option_entries += entry.sprite.options.len();
        }
        for o in entry.portrait.options.iter().chain(&entry.sprite.options) {
            total_option_count += 1;
            if o.partial {
                partial_option_count += 1;
            }
            assert_option_invariants(o);
        }
    }

    println!("=== REAL MODS NPC LOOK DRY-RUN ===");
    println!(
        "game_dir={} suites={} lib_scan_ms={} npc_cache_ms={} build_looks_ms={} looks_json_bytes={} cached_pngs={}",
        game_dir.display(),
        lib.suites.len(),
        lib_ms,
        npc_ms,
        build_ms,
        looks_size,
        cached_pngs
    );
    println!(
        "total_switchable_npcs={} portrait_switchable={} (entries={}) sprite_switchable={} (entries={})",
        report.looks.npcs.len(),
        portrait_switchable,
        portrait_option_entries,
        sprite_switchable,
        sprite_option_entries
    );
    println!(
        "total_options={} partial_options={} portraiture_managed({}): {:?}",
        total_option_count,
        partial_option_count,
        portraiture_npcs.len(),
        portraiture_npcs
    );
    println!("\n=== PARTIAL REASON DISTRIBUTION ===");
    for (reason, cnt) in &report.partial_reason_counts {
        println!("  - {reason}: {cnt}");
    }

    // 抽查 8 位核心 NPC
    println!("\n=== SPOT CHECK (8 NPCS) ===");
    for npc_id in [
        "Abigail", "Haley", "Wizard", "Sophia", "Aideen", "Alissa", "Camilla", "Jas",
    ] {
        println!("\n--- {npc_id} ---");
        match report.looks.npcs.get(npc_id) {
            None => println!("  [未进入可切换列表（<2 套候选）]"),
            Some(entry) => {
                let sets = build_npc_sets(entry);
                println!(
                    "  displayName={} portraitureManaged={} sets={} hd_options={}",
                    entry.display_name,
                    entry.portraiture_managed,
                    sets.len(),
                    entry.hd.options.len()
                );
                for ho in &entry.hd.options {
                    println!(
                        "    [hd] id={} folder={} kind={} req_pplus={} variants={} tile={:?}",
                        ho.id,
                        ho.folder,
                        ho.source_kind,
                        ho.requires_portraiture_plus,
                        ho.variants.len(),
                        ho.thumbnail.as_ref().map(|t| t.tile_size)
                    );
                }
                println!(
                    "  [portrait] default={} options={}",
                    entry.portrait.default_option_id,
                    entry.portrait.options.len()
                );
                for o in &entry.portrait.options {
                    let asset_cnt = o
                        .variants
                        .iter()
                        .filter(|v| matches!(v.texture, LookTexture::Asset(_)))
                        .count();
                    let file_cnt = o.variants.len() - asset_cnt;
                    let labels: Vec<&str> = o.variants.iter().map(|v| v.label.as_str()).collect();
                    println!(
                        "    * {} ({}) variants={} [file={}, asset={}] partial={} notes={:?} labels={:?}",
                        o.id, o.name, o.variants.len(), file_cnt, asset_cnt, o.partial, o.notes, labels
                    );
                }
                println!(
                    "  [sprite] default={} options={}",
                    entry.sprite.default_option_id,
                    entry.sprite.options.len()
                );
                for o in &entry.sprite.options {
                    let asset_cnt = o
                        .variants
                        .iter()
                        .filter(|v| matches!(v.texture, LookTexture::Asset(_)))
                        .count();
                    let file_cnt = o.variants.len() - asset_cnt;
                    let labels: Vec<&str> = o.variants.iter().map(|v| v.label.as_str()).collect();
                    println!(
                        "    * {} ({}) variants={} [file={}, asset={}] partial={} notes={:?} labels={:?}",
                        o.id, o.name, o.variants.len(), file_cnt, asset_cnt, o.partial, o.notes, labels
                    );
                }
            }
        }
    }

    // 对比 npc.rs 图鉴里的 >=2 套角色，打印差集便于核查覆盖差距原因
    let gallery = e.list_npcs()?;
    let mut missing_p = Vec::new();
    let mut missing_s = Vec::new();
    for card in &gallery.items {
        if card.source == "mod" && !card.source_enabled {
            continue;
        }
        let detail = e.get_npc_detail(NpcDetailRequest {
            npc_id: card.id.clone(),
        })?;
        let p_mods = detail
            .groups
            .iter()
            .find(|g| g.kind == "portrait")
            .map(|g| g.items.iter().filter(|i| i.enabled).count())
            .unwrap_or(0);
        let s_mods = detail
            .groups
            .iter()
            .find(|g| g.kind == "appearance")
            .map(|g| g.items.iter().filter(|i| i.enabled).count())
            .unwrap_or(0);
        let base_bonus = if card.source == "vanilla" { 1 } else { 0 };
        let look_p = report
            .looks
            .npcs
            .get(&card.id)
            .map(|n| n.portrait.options.len())
            .unwrap_or(0);
        let look_s = report
            .looks
            .npcs
            .get(&card.id)
            .map(|n| n.sprite.options.len())
            .unwrap_or(0);
        if p_mods + base_bonus >= 2 && look_p < 2 {
            missing_p.push(format!("{}({}->{})", card.id, p_mods + base_bonus, look_p));
        }
        if s_mods + base_bonus >= 2 && look_s < 2 {
            missing_s.push(format!("{}({}->{})", card.id, s_mods + base_bonus, look_s));
        }
    }
    println!("\n=== DIFF VS NPC GALLERY ===");
    println!(
        "portrait_gallery>=2_but_looks<2 ({}): {:?}",
        missing_p.len(),
        missing_p
    );
    println!(
        "sprite_gallery>=2_but_looks<2 ({}): {:?}",
        missing_s.len(),
        missing_s
    );

    assert_eq!(
        top_stamp(&mods_dir)?,
        before,
        "真实 Mods 目录不得有任何改动"
    );
    drop(work_tmp);
    Ok(())
}

/// V1.5 P 节契约校验：V1.4 旧版无 `hd` 字段的 `choices.json` 兼容读取、`hd` 选择保留与重置隔离、
/// 以及暂存区 `portraiture_pack` 未确认拦截与确认状态流转。
#[test]
fn v15_hd_contract_compat_and_staging_confirm() -> AppResult<()> {
    // 1. V1.4 老 choices.json（不含 hd 字段）反序列化兼容
    let legacy_json = r#"{
      "version": 1,
      "npcs": {
        "Abigail": { "portrait": "nexus:21356", "sprite": null }
      }
    }"#;
    let parsed: ChoicesFile = serde_json::from_str(legacy_json)?;
    let ab = parsed.npcs.get("Abigail").expect("Abigail");
    assert_eq!(ab.portrait.as_deref(), Some("nexus:21356"));
    assert_eq!(ab.sprite, None);
    assert_eq!(ab.hd, None);
    assert!(!ab.is_all_default());

    // 2. 带有 hd 选择时，clean_choices_file 在角色仍受 Portraiture 接管时保留 hd，角色无高清后自动清理
    let tmp = tempfile::TempDir::new()?;
    let choices_path = tmp.path().join("choices.json");
    let mut cf = ChoicesFile {
        version: 1,
        npcs: BTreeMap::new(),
    };
    cf.npcs.insert(
        "Sophia".into(),
        ChoiceNpcEntry {
            portrait: None,
            sprite: None,
            hd: Some("Sophia".into()),
        },
    );
    fs::write(&choices_path, serde_json::to_vec_pretty(&cf)?)?;

    let mut looks = LooksFile {
        version: 1,
        generated_at: "2026-12-16T00:00:00Z".into(),
        npcs: BTreeMap::new(),
    };
    looks.npcs.insert(
        "Sophia".into(),
        LooksNpcEntry {
            display_name: "索菲亚".into(),
            portraiture_managed: false,
            portrait: LooksSlot::default(),
            sprite: LooksSlot::default(),
            hd: HdLooksSlot::default(),
        },
    );
    let cleaned = clean_choices_file(&choices_path, &looks)?;
    assert_eq!(cleaned.len(), 1);
    assert_eq!(cleaned[0].kind, "hd");
    assert_eq!(cleaned[0].removed_option_id, "Sophia");
    let after: ChoicesFile = serde_json::from_slice(&fs::read(&choices_path)?)?;
    assert!(after.npcs.is_empty());

    // 3. 暂存区 portraiture_pack 未确认时保持 needs_review，确认后转为 ready，且拒绝保留文件夹名 Vanilla
    let (_work_tmp, mut e) = sandbox()?;
    let stage_id = "stage_hd_pack_1";
    let stage_files = e.root.join("staging").join(stage_id).join("files");
    fs::create_dir_all(&stage_files)?;
    let item = StagingItem {
        stage_id: stage_id.into(),
        filename: "Sophia_HD_Portraits.zip".into(),
        role: "portraiture_pack".into(),
        status: "needs_review".into(),
        portraiture_pack: Some(StagingPortraiturePack {
            confidence_score: 90,
            reasons: vec!["匹配角色文件名".into()],
            warnings: Vec::new(),
            portraiture_installed: true,
            portraiture_enabled: true,
            portraiture_rel_path: "Portraiture".into(),
            confirmed: false,
            allow_without_portraiture: false,
            folders: vec![PortraitureSubFolderPlan {
                sub_id: "default".into(),
                source_subdir: String::new(),
                target_folder: "Sophia_HD".into(),
                selected: true,
                already_exists: false,
                valid_image_count: 4,
                matched_npcs: vec!["Sophia".into()],
                sample_tile_size: Some(256),
                planned_renames: Vec::new(),
                ignored_file_count: 0,
            }],
        }),
        ..Default::default()
    };
    e.db.put("staging_items", stage_id, &item)?;

    // 尝试改名为保留名 Vanilla 应报 INVALID_INPUT
    let mut bad_names = HashMap::new();
    bad_names.insert("default".to_owned(), "Vanilla".to_owned());
    let bad_err = e
        .update_staging_item(UpdateStagingRequest {
            stage_id: stage_id.into(),
            portraiture_folder_names: Some(bad_names),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(bad_err.error, "INVALID_INPUT");

    // 合法改名并确认后变为 ready
    let mut ok_names = HashMap::new();
    ok_names.insert("default".to_owned(), "SophiaCustom".to_owned());
    let confirmed_item = e.update_staging_item(UpdateStagingRequest {
        stage_id: stage_id.into(),
        confirm_portraiture_pack: Some(true),
        portraiture_folder_names: Some(ok_names),
        ..Default::default()
    })?;
    assert_eq!(confirmed_item.status, "ready");
    assert_eq!(
        confirmed_item.target_dirs,
        vec!["Portraiture/Portraits/SophiaCustom".to_owned()]
    );
    Ok(())
}

/// V1.5 高清扫描全链路测试：直放文件夹（含 PortraiturePlus 大写季节与多段后缀、XNB 缓存解码）、
/// 原版 Portraiture 内容包与畸形内容包告警拦截、PortraiturePlus 子目录内容包、HDP 聚合与侧载，以及错误文件警告。
#[test]
fn v15_hd_scan_direct_folders_content_packs_pplus_hdp_and_warnings() -> AppResult<()> {
    let (_tmp, mut e) = sandbox()?;

    // 1. 安装 Portraiture（开启 HPDOption + SideLoadHDPWhenNotInstalled）与 PortraiturePlus
    let port_dir = e.mods().join("Portraiture");
    write_test_file(
        port_dir.join("manifest.json"),
        json!({
            "Name": "Portraiture",
            "Author": "Platonymous",
            "Version": "1.12.1-alpha.20240304",
            "UniqueID": "Platonymous.Portraiture",
            "EntryDll": "Portraiture.dll"
        })
        .to_string(),
    )?;
    write_test_file(port_dir.join("Portraiture.dll"), b"FAKE_DLL")?;
    write_test_file(
        port_dir.join("config.json"),
        json!({
            "active": "SophiaPack",
            "HPDOption": true,
            "SideLoadHDPWhenNotInstalled": true,
            "SideLoadHDPWhenInstalled": false,
            "presets": { "Presets": [] }
        })
        .to_string(),
    )?;

    let pplus_dir = e.mods().join("PortraiturePlus");
    write_test_file(
        pplus_dir.join("manifest.json"),
        json!({
            "Name": "PortraiturePlus",
            "Author": "Arborsm",
            "Version": "1.1.3",
            "UniqueID": "Arborsm.PortraiturePlus",
            "EntryDll": "PortraiturePlus.dll"
        })
        .to_string(),
    )?;
    write_test_file(pplus_dir.join("PortraiturePlus.dll"), b"FAKE_DLL")?;

    // 2. 注册自定义拓展 NPC Sophia（同时只有 1 套默认外观，验证仅靠高清立绘也可进入可换装角色）
    let sve_dir = e.mods().join("SVE_Core");
    write_test_file(
        sve_dir.join("manifest.json"),
        json!({
            "Name": "Stardew Valley Expanded",
            "Author": "FlashShifter",
            "Version": "1.15.0",
            "UniqueID": "FlashShifter.StardewValleyExpandedCP",
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        sve_dir.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "Entries": {
                        "Sophia": { "DisplayName": "索菲亚" }
                    }
                },
                {
                    "Action": "Load",
                    "Target": "Portraits/Sophia",
                    "FromFile": "assets/Sophia.png"
                }
            ]
        })
        .to_string(),
    )?;
    write_test_file(sve_dir.join("assets/Sophia.png"), sample_png(128, 320, 40)?)?;

    // 3. 直放文件夹 SophiaPack：
    //    - Sophia 仅含大写季节与多段后缀（模拟主人真实库无无后缀 Sophia.png 的情况）
    //    - Abigail 含 .xnb 高清图 + 同名大小写冲突（Abigail_winter.png vs Abigail_Winter.png）
    //    - Haley 含小写角色名错误文件（haley.png）
    //    - Sebastian 含大写扩展名错误文件（Sebastian.PNG）
    write_test_file(
        port_dir.join("Portraits/SophiaPack/Sophia_Spring.png"),
        sample_png(512, 2560, 100)?,
    )?;
    write_test_file(
        port_dir.join("Portraits/SophiaPack/Sophia_Winter_Indoor_Makeup.png"),
        sample_png(512, 2560, 110)?,
    )?;
    write_test_file(
        port_dir.join("Portraits/SophiaPack/Abigail.xnb"),
        sample_xnb_texture2d(512, 512, 80, false),
    )?;
    write_test_file(
        port_dir.join("Portraits/SophiaPack/Abigail_winter.png"),
        sample_png(512, 512, 85)?,
    )?;
    write_test_file(
        port_dir.join("Portraits/SophiaPack/Abigail_Winter.xnb"),
        sample_xnb_texture2d(512, 512, 90, false),
    )?;
    write_test_file(
        port_dir.join("Portraits/SophiaPack/haley.png"),
        sample_png(512, 512, 60)?,
    )?;
    write_test_file(
        port_dir.join("Portraits/SophiaPack/Sebastian.PNG"),
        sample_png(512, 512, 70)?,
    )?;

    // 4. 正常原版 Portraiture 内容包 vs 含子目录炸弹的畸形原版 Portraiture 内容包
    let good_pack = e.mods().join("GoodPortPack");
    write_test_file(
        good_pack.join("manifest.json"),
        json!({
            "Name": "Good Anime Portraits",
            "Author": "ArtistA",
            "Version": "1.0.0",
            "UniqueID": "ArtistA.GoodPortPack",
            "ContentPackFor": { "UniqueID": "Platonymous.Portraiture" }
        })
        .to_string(),
    )?;
    write_test_file(good_pack.join("Abigail.png"), sample_png(512, 1024, 120)?)?;

    let bad_pack = e.mods().join("BadSubdirPortPack");
    write_test_file(
        bad_pack.join("manifest.json"),
        json!({
            "Name": "Broken Subdir Pack",
            "Author": "ArtistB",
            "Version": "1.0.0",
            "UniqueID": "ArtistB.BadSubdirPortPack",
            "ContentPackFor": { "UniqueID": "Platonymous.Portraiture" }
        })
        .to_string(),
    )?;
    write_test_file(
        bad_pack.join("assets/Abigail.png"),
        sample_png(512, 512, 130)?,
    )?;

    // 5. PortraiturePlus 内容包（允许递归子目录 + 大写季节）
    let plus_pack = e.mods().join("PlusSeasonalPack");
    write_test_file(
        plus_pack.join("manifest.json"),
        json!({
            "Name": "Plus Seasonal HD",
            "Author": "ArtistC",
            "Version": "1.0.0",
            "UniqueID": "ArtistC.PlusSeasonalPack",
            "ContentPackFor": { "UniqueID": "Arborsm.PortraiturePlus" }
        })
        .to_string(),
    )?;
    write_test_file(
        plus_pack.join("sub/Sophia_Fall.png"),
        sample_png(512, 1024, 140)?,
    )?;

    // 6. HDP 格式 CP 包（编辑 Mods/HDPortraits/Abigail）
    let hdp_pack = e.mods().join("HdpAbigailPack");
    write_test_file(
        hdp_pack.join("manifest.json"),
        json!({
            "Name": "Abigail HDP Pack",
            "Author": "ArtistD",
            "Version": "1.0.0",
            "UniqueID": "ArtistD.HdpAbigail",
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" },
            "Dependencies": [
                { "UniqueID": "tlitookilakin.HDPortraits", "IsRequired": false }
            ]
        })
        .to_string(),
    )?;
    write_test_file(
        hdp_pack.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                {
                    "Action": "Load",
                    "Target": "Mods/HDPortraits/Abigail",
                    "FromFile": "assets/meta.json"
                },
                {
                    "Action": "Load",
                    "Target": "Portraits/Abigail",
                    "FromFile": "assets/Abigail.png"
                },
                {
                    "Action": "Load",
                    "Target": "Mods/HDPortraits/Lewis",
                    "FromFile": "assets/lewis_meta.json"
                },
                {
                    "Action": "Load",
                    "Target": "Mods/ArtistD.HdpAbigail/LewisSheet",
                    "FromFile": "assets/mayor_hd_sheet.png"
                }
            ]
        })
        .to_string(),
    )?;
    write_test_file(
        hdp_pack.join("assets/Abigail.png"),
        sample_png(512, 512, 150)?,
    )?;
    write_test_file(
        hdp_pack.join("assets/lewis_meta.json"),
        json!({ "Size": 256, "Portrait": "Mods/ArtistD.HdpAbigail/LewisSheet" }).to_string(),
    )?;
    write_test_file(
        hdp_pack.join("assets/mayor_hd_sheet.png"),
        sample_png(512, 512, 160)?,
    )?;

    // 安装内置模组并触发扫描生成 looks.json
    let install_res = e.install_npc_look_mod()?;
    assert_eq!(
        install_res.status.installed_version.as_deref(),
        Some("1.2.1")
    );

    let summary = e.get_npc_look_summary()?;
    assert!(summary.portraiture_installed);
    assert!(summary.portraiture_enabled);
    assert!(summary.portraiture_plus_enabled);
    assert_eq!(
        summary.portraiture_active_folder.as_deref(),
        Some("SophiaPack")
    );
    assert!(summary.hd_switchable_count >= 2);

    // 验证 Sophia：即使普通立绘只有 1 套，因拥有 2 个高清来源也正常进入可换装列表
    let sophia_cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Sophia".into(),
    })?;
    assert!(sophia_cand.portraiture_managed);
    let sophia_hd_ids: Vec<&str> = sophia_cand
        .hd
        .options
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(
        sophia_hd_ids,
        vec!["vanilla", "SophiaPack", "ArtistC.PlusSeasonalPack"]
    );
    let sp_opt = &sophia_cand.hd.options[1];
    assert!(sp_opt.requires_portraiture_plus);
    assert_eq!(sp_opt.tile_size, Some(256));
    assert!(sp_opt.variant_labels.iter().any(|l| l == "春"));
    assert!(sp_opt
        .variant_labels
        .iter()
        .any(|l| l.contains("冬") && l.contains("室内") && l.contains("妆容")));

    // 验证 Abigail：包含 vanilla、SophiaPack（XNB 解码缓存）、GoodPortPack、HDP 聚合槽、HdpAbigail 侧载槽；
    // 畸形包 BadSubdirPortPack 不混入 options，且同名大小写冲突与子目录炸弹均进入 warnings！
    let abi_cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Abigail".into(),
    })?;
    let abi_hd_ids: Vec<&str> = abi_cand.hd.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        abi_hd_ids,
        vec![
            "vanilla",
            "SophiaPack",
            "ArtistA.GoodPortPack",
            "HDP",
            "ArtistD.HdpAbigail"
        ]
    );
    assert!(!abi_hd_ids.contains(&"ArtistB.BadSubdirPortPack"));
    assert!(abi_cand
        .hd
        .warnings
        .iter()
        .any(|w| w.reason.contains("大小写重名")));
    assert!(abi_cand
        .hd
        .warnings
        .iter()
        .any(|w| w.reason.contains("子目录贴图")));

    // 验证 Lewis：文件名 mayor_hd_sheet.png 不是 Portraiture 侧载贴图键，仅通过 Mods/HDPortraits/Lewis 生效，
    // 因此只生成 "HDP" 聚合槽并从 lewis_meta.json 解析缩略图，不混入选了无反应的 "ArtistD.HdpAbigail" 侧载槽！
    let lewis_cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Lewis".into(),
    })?;
    let lewis_hd_ids: Vec<&str> = lewis_cand
        .hd
        .options
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(lewis_hd_ids, vec!["vanilla", "HDP"]);
    assert_eq!(lewis_cand.hd.options[1].tile_size, Some(256));

    // 验证 XNB 缩略图可以通过 read_preview_images 正常解码返回 PNG Data URL
    let abi_sp_prev = abi_cand.hd.options[1].preview.as_ref().expect("preview");
    let prev_map = e.read_preview_images(ReadPreviewImagesRequest {
        suite_key: abi_sp_prev.suite_key.clone().expect("suite_key"),
        asset_ids: vec![abi_sp_prev.asset_id.clone().expect("asset_id")],
    })?;
    assert!(prev_map
        .values()
        .next()
        .is_some_and(|u| u.starts_with("data:image/png;base64,")));

    // 验证只有错误文件（haley.png 小写角色名、Sebastian.PNG 大写扩展名）的角色也能通过 get_npc_look_candidates 查出警告原因
    let haley_cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Haley".into(),
    })?;
    assert!(haley_cand.hd.options.is_empty());
    assert!(haley_cand
        .hd
        .warnings
        .iter()
        .any(|w| w.rel_path.ends_with("haley.png")));

    let seb_cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Sebastian".into(),
    })?;
    assert!(seb_cand
        .hd
        .warnings
        .iter()
        .any(|w| w.rel_path.ends_with("Sebastian.PNG") && w.reason.contains("大写")));

    Ok(())
}

/// V1.5 离线镜像 Portraiture/config.json、保护玩家按 O 键手设 preset、可撤销事务回滚与失效自动清理测试。
#[test]
fn v15_hd_offline_config_mirror_atomic_user_preset_preserved_and_rollback() -> AppResult<()> {
    let (_tmp, mut e) = sandbox()?;

    let port_dir = e.mods().join("Portraiture");
    write_test_file(
        port_dir.join("manifest.json"),
        json!({
            "Name": "Portraiture",
            "Author": "Platonymous",
            "Version": "1.12.1",
            "UniqueID": "Platonymous.Portraiture",
            "EntryDll": "Portraiture.dll"
        })
        .to_string(),
    )?;
    write_test_file(port_dir.join("Portraiture.dll"), b"FAKE_DLL")?;
    // 预置玩家在游戏内按 O 键手设的 Olivia -> PackA
    write_test_file(
        port_dir.join("config.json"),
        json!({
            "changeKey": "P",
            "fixPortraitKey": "O",
            "active": "PackA",
            "presets": {
                "Presets": [
                    { "Character": "Olivia", "Portraits": "PackA" }
                ]
            }
        })
        .to_string(),
    )?;
    write_test_file(
        port_dir.join("Portraits/PackA/Abigail.png"),
        sample_png(512, 512, 50)?,
    )?;
    write_test_file(
        port_dir.join("Portraits/PackB/Abigail.png"),
        sample_png(512, 512, 90)?,
    )?;

    // 给 Abigail 再装两套普通 CP 立绘以验证 hd_occluding_portrait 提示
    for (name, uid, tint) in [
        ("NormalPack1", "Author.Normal1", 20u8),
        ("NormalPack2", "Author.Normal2", 30u8),
    ] {
        let d = e.mods().join(name);
        write_test_file(
            d.join("manifest.json"),
            json!({
                "Name": name,
                "Author": "Author",
                "Version": "1.0.0",
                "UniqueID": uid,
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
            })
            .to_string(),
        )?;
        write_test_file(
            d.join("content.json"),
            json!({
                "Format": "2.0.0",
                "Changes": [{
                    "Action": "Load",
                    "Target": "Portraits/Abigail",
                    "FromFile": "Abigail.png"
                }]
            })
            .to_string(),
        )?;
        write_test_file(d.join("Abigail.png"), sample_png(128, 320, tint)?)?;
    }

    e.install_npc_look_mod()?;
    let jobs_before = e.list_jobs()?.len();

    // 在三个文件均写入后模拟事务记录失败，旧配置和原本不存在的文件都应恢复。
    let builtin = e.mods().join(npc_look::BUILTIN_MOD_DIR_NAME);
    let files = [
        port_dir.join("config.json"),
        builtin.join("choices.json"),
        builtin.join(portraiture_hd::MANAGED_HD_PRESETS_FILE),
    ];
    let before = files.each_ref().map(|p| fs::read(p).ok());
    e.db.0.execute_batch("CREATE TRIGGER fail_mirror BEFORE INSERT ON jobs BEGIN SELECT RAISE(ABORT, '模拟失败'); END;")?;
    let failed = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "hd".into(),
        option_id: Some("PackB".into()),
    });
    assert_eq!(failed.unwrap_err().error, "DB_ERROR");
    assert_eq!(files.each_ref().map(|p| fs::read(p).ok()), before);
    assert_eq!(e.db.all::<JobRecord>("jobs")?.len(), jobs_before);
    assert!(e
        .list_jobs()?
        .iter()
        .any(|j| j.summary.contains("portraiture_config.json") && !j.can_rollback));
    e.db.0.execute_batch("DROP TRIGGER fail_mirror")?;
    write_test_file(&files[0], r#"{"presets":["player"]}"#)?;
    assert!(e
        .set_npc_look_choice(SetNpcLookChoiceRequest {
            npc_id: "Abigail".into(),
            kind: "hd".into(),
            option_id: Some("PackB".into()),
        })
        .is_err());
    assert_eq!(jsonc::read(&files[0])?["presets"], json!(["player"]));
    write_test_file(&files[0], before[0].as_ref().unwrap())?;

    // 1. 切换 Abigail 的高清立绘为 PackB：离线镜像到 Portraiture/config.json 并记录可撤销事务
    let res1 = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "hd".into(),
        option_id: Some("PackB".into()),
    })?;
    assert_eq!(res1.selected_hd_id.as_deref(), Some("PackB"));
    assert!(res1.applied_hd);

    let read_presets = |port_dir: &Path| -> AppResult<BTreeMap<String, String>> {
        let v: Value = serde_json::from_slice(&fs::read(port_dir.join("config.json"))?)?;
        let mut map = BTreeMap::new();
        for item in v["presets"]["Presets"].as_array().expect("Presets array") {
            map.insert(
                item["Character"].as_str().unwrap().to_owned(),
                item["Portraits"].as_str().unwrap().to_owned(),
            );
        }
        Ok(map)
    };

    let p1 = read_presets(&port_dir)?;
    assert_eq!(p1.get("Olivia").map(String::as_str), Some("PackA"));
    assert_eq!(p1.get("Abigail").map(String::as_str), Some("PackB"));

    let jobs_after_1 = e.db.all::<JobRecord>("jobs")?;
    assert_eq!(jobs_after_1.len(), jobs_before + 1);
    assert_eq!(
        e.list_jobs()?
            .iter()
            .filter(|j| j.job_id.starts_with("unindexed-"))
            .count(),
        1
    );

    // 2. 此时修改 Abigail 的普通立绘：因为当前处于高清立绘 PackB 优先状态，hd_occluding_portrait 必须为 true
    let cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Abigail".into(),
    })?;
    let normal_opt_id = cand.portrait.options[0].id.clone();
    let res_norm = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "portrait".into(),
        option_id: Some(normal_opt_id),
    })?;
    assert!(res_norm.hd_occluding_portrait);

    // 3. 将 Abigail 设为 "vanilla"（不用高清）：镜像写入 "Vanilla"，生成新可撤销事务
    let res2 = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "hd".into(),
        option_id: Some("vanilla".into()),
    })?;
    assert_eq!(res2.selected_hd_id.as_deref(), Some("vanilla"));
    assert_eq!(
        read_presets(&port_dir)?.get("Abigail").map(String::as_str),
        Some("Vanilla")
    );

    // 4. 用后悔药撤销刚做的第 3 步：Portraiture/config.json 与 choices.json 必须同步回滚回 PackB！
    let latest_job = e
        .list_jobs()?
        .into_iter()
        .max_by(|a, b| a.created_at.cmp(&b.created_at))
        .expect("latest job")
        .job_id;
    e.rollback_job(JobIdPayload { job_id: latest_job })?;
    assert_eq!(
        read_presets(&port_dir)?.get("Abigail").map(String::as_str),
        Some("PackB")
    );
    let cand_after_rb = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Abigail".into(),
    })?;
    assert_eq!(
        cand_after_rb.hd.selected_option_id.as_deref(),
        Some("PackB")
    );

    // 5. 默认重置 kind = "both" 只重置普通立绘和行走图，原样保留高清选择 PackB
    e.reset_npc_look_choices(ResetNpcLookChoicesRequest {
        npc_ids: None,
        kind: Some("both".into()),
    })?;
    assert_eq!(
        read_presets(&port_dir)?.get("Abigail").map(String::as_str),
        Some("PackB")
    );

    // 6. 重置 kind = "hd"：清理管家托管的 Abigail，但玩家按 O 键设的 Olivia -> PackA 必须完好无损！
    e.reset_npc_look_choices(ResetNpcLookChoicesRequest {
        npc_ids: None,
        kind: Some("hd".into()),
    })?;
    let p_after_reset = read_presets(&port_dir)?;
    assert!(!p_after_reset.contains_key("Abigail"));
    assert_eq!(
        p_after_reset.get("Olivia").map(String::as_str),
        Some("PackA")
    );

    // 7. 批量应用全员高清立绘 apply_npc_look_set_to_all(kind="hd")，随后停用 Portraiture 本体触发自动失效清理
    let batch_res = e.apply_npc_look_set_to_all(ApplyNpcLookSetToAllRequest {
        set_id: "PackA".into(),
        kind: Some("hd".into()),
    })?;
    assert_eq!(batch_res.applied_count, 1);
    assert_eq!(
        read_presets(&port_dir)?.get("Abigail").map(String::as_str),
        Some("PackA")
    );

    let port_suite_key = e
        .lib()?
        .suites
        .iter()
        .find(|s| {
            s.components
                .iter()
                .any(|c| c.unique_id.eq_ignore_ascii_case("Platonymous.Portraiture"))
        })
        .expect("Portraiture suite")
        .suite_key
        .clone();
    let toggle_res = e.toggle_mods(ToggleModsRequest {
        target_type: "suite".into(),
        targets: vec![port_suite_key],
        enable: false,
        cascade_dependents: false,
        dry_run: false,
    })?;
    assert!(toggle_res
        .npc_look_cleaned_choices
        .iter()
        .any(|c| c.npc_id == "Abigail" && c.kind == "hd"));

    Ok(())
}

/// V1.5 暂存区无 manifest 散图立绘包打分识别、文件名大小写规范化与去重、并列子包安装回滚及防误判测试。
#[test]
fn v15_staging_portraiture_pack_scoring_normalization_dedup_install_and_rollback() -> AppResult<()>
{
    // 0. 顺带校验升级 Portraiture 本体时 runtime_data_file 白名单已覆盖 Portraits/*.xnb
    assert!(installer::runtime_data_file("Portraits/Anime/Abigail.png"));
    assert!(installer::runtime_data_file("Portraits/Anime/Abigail.xnb"));

    let (work_tmp, mut e) = sandbox()?;
    let port_dir = e.mods().join("Portraiture");
    write_test_file(
        port_dir.join("manifest.json"),
        json!({
            "Name": "Portraiture",
            "Author": "Platonymous",
            "Version": "1.12.1",
            "UniqueID": "Platonymous.Portraiture",
            "EntryDll": "Portraiture.dll"
        })
        .to_string(),
    )?;
    write_test_file(port_dir.join("Portraiture.dll"), b"FAKE_DLL")?;
    e.install_npc_look_mod()?;
    e.scan_mods(ScanRequest::default())?;

    // 辅助函数：生成测试 zip 压缩包
    let make_zip = |zip_path: &Path, entries: &[(&str, Vec<u8>)]| -> AppResult<()> {
        let f = fs::File::create(zip_path)?;
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        for (rel, data) in entries {
            zw.start_file(*rel, opts)
                .map_err(|e| AppError::new("ARCHIVE_ERROR", e.to_string()))?;
            std::io::Write::write_all(&mut zw, data)?;
        }
        zw.finish()
            .map_err(|e| AppError::new("ARCHIVE_ERROR", e.to_string()))?;
        Ok(())
    };

    // 1. 构造含大写扩展名、小写角色名、大写单段季节及同名大小写冲突的真实形态 Portraiture 散图包
    let zip1 = work_tmp
        .path()
        .join("Anime_Villagers_Portraiture-99999-1-2-0.zip");
    make_zip(
        &zip1,
        &[
            ("abigail.PNG", sample_png(512, 1024, 30)?),
            ("Abigail_Winter.png", sample_png(512, 1024, 35)?),
            ("Abigail-winter.png", sample_png(512, 1024, 36)?), // 与上一张归一化后同名冲突，必须自动去重
            ("Haley_Spring.png", sample_png(512, 1024, 40)?),
            ("preview.png", sample_png(800, 600, 10)?),
            (
                "readme.txt",
                b"Requires Platonymous Portraiture mod.".to_vec(),
            ),
        ],
    )?;

    let staged1 = e.stage_archive_paths(StagePathsRequest {
        paths: vec![txt(&zip1)],
        default_category: None,
    })?;
    assert_eq!(staged1.len(), 1);
    let item1 = &staged1[0];
    assert_eq!(item1.role, "portraiture_pack");
    // 未确认前固定为 needs_review，严禁静默直装
    assert_eq!(item1.status, "needs_review");
    let pp1 = item1.portraiture_pack.as_ref().expect("portraiture_pack");
    assert!(pp1.confidence_score >= 60);
    assert_eq!(pp1.folders.len(), 1);
    assert_eq!(pp1.folders[0].target_folder, "Anime_Villagers_Portraiture");
    assert_eq!(pp1.folders[0].valid_image_count, 3); // abigail.PNG + 去重后1张winter + Haley_Spring
    assert!(pp1.warnings.iter().any(|w| w.contains("同名不同大小写")));
    assert!(pp1.folders[0]
        .planned_renames
        .iter()
        .any(|r| r.from_rel_path == "abigail.PNG" && r.to_filename == "Abigail.png"));
    assert!(pp1.folders[0]
        .planned_renames
        .iter()
        .any(|r| r.from_rel_path == "Haley_Spring.png" && r.to_filename == "Haley_spring.png"));

    // 未确认直接调 apply_staging 必须报错拦截
    assert!(e
        .apply_staging(ApplyStagingRequest {
            stage_ids: vec![item1.stage_id.clone()],
            i18n_strategy: "merge_missing".into(),
            allow_direct_cn_overwrite: false,
            dry_run: false,
        })
        .is_err());

    // 玩家在暂存区确认安装后变为 ready，apply_staging 原子安装并规范化文件名
    let ready1 = e.update_staging_item(UpdateStagingRequest {
        stage_id: item1.stage_id.clone(),
        confirm_portraiture_pack: Some(true),
        ..Default::default()
    })?;
    assert_eq!(ready1.status, "ready");

    let report1 = e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![item1.stage_id.clone()],
        i18n_strategy: "merge_missing".into(),
        allow_direct_cn_overwrite: false,
        dry_run: false,
    })?;
    assert_eq!(report1.installed_count, 1);

    let installed_folder = port_dir.join("Portraits/Anime_Villagers_Portraiture");
    assert!(installed_folder.is_dir());
    let mut installed_files: Vec<String> = fs::read_dir(&installed_folder)?
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .collect();
    installed_files.sort();
    assert_eq!(
        installed_files,
        vec![
            "Abigail.png".to_owned(),
            "Abigail_winter.png".to_owned(),
            "Haley_spring.png".to_owned()
        ]
    );

    // 安装后 looks.json 已自动重建，Abigail 的 hd 候选中立即可见新文件夹
    let abi_cand = e.get_npc_look_candidates(NpcDetailRequest {
        npc_id: "Abigail".into(),
    })?;
    assert!(abi_cand
        .hd
        .options
        .iter()
        .any(|o| o.id == "Anime_Villagers_Portraiture"));

    // 一键撤销安装（rollback_job）：新装文件夹被完整撤除
    e.rollback_job(JobIdPayload {
        job_id: report1.job_id,
    })?;
    assert!(!installed_folder.exists());

    // 2. 并列多子包（Option A / Option B）：仅勾选安装 Option B
    let zip2 = work_tmp.path().join("DualStyle_Portraits.zip");
    make_zip(
        &zip2,
        &[
            ("OptionA/Abigail.png", sample_png(512, 512, 50)?),
            ("OptionB/Abigail.png", sample_png(512, 512, 60)?),
        ],
    )?;
    let staged2 = &e.stage_archive_paths(StagePathsRequest {
        paths: vec![txt(&zip2)],
        default_category: None,
    })?[0];
    assert_eq!(staged2.role, "portraiture_pack");
    let pp2 = staged2.portraiture_pack.as_ref().expect("pp2");
    assert_eq!(pp2.folders.len(), 2);
    let sub_a = pp2.folders[0].sub_id.clone();
    let mut sel_map = HashMap::new();
    sel_map.insert(sub_a, false); // 取消勾选 OptionA

    e.update_staging_item(UpdateStagingRequest {
        stage_id: staged2.stage_id.clone(),
        portraiture_folder_selections: Some(sel_map),
        confirm_portraiture_pack: Some(true),
        ..Default::default()
    })?;
    e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![staged2.stage_id.clone()],
        i18n_strategy: "merge_missing".into(),
        allow_direct_cn_overwrite: false,
        dry_run: false,
    })?;
    assert!(!port_dir.join("Portraits/OptionA").exists());
    assert!(port_dir.join("Portraits/OptionB/Abigail.png").is_file());

    // 3. 防误判校验：含 Characters/ 目录的老式 Content 覆盖包或 64x128 行走图包不得被误判为 portraiture_pack
    let zip_bad = work_tmp.path().join("OldContent_Characters_Replace.zip");
    make_zip(
        &zip_bad,
        &[
            ("Characters/Abigail.png", sample_png(128, 256, 70)?),
            ("Portraits/Abigail.png", sample_png(128, 320, 75)?),
        ],
    )?;
    let staged_bad = &e.stage_archive_paths(StagePathsRequest {
        paths: vec![txt(&zip_bad)],
        default_category: None,
    })?[0];
    assert_eq!(staged_bad.role, "unknown");
    assert!(staged_bad.portraiture_pack.is_none());

    Ok(())
}

/// 仅供第二阶段隔离沙盒实机联调显式调用（`--ignored`）：
/// 使用真实 Rust 管家后端对 3 个无 manifest 散图立绘包执行暂存识别、改名确认、规范化安装，并写出实机证据 JSON。
#[test]
#[ignore]
fn phaseb_sandbox_stage_and_install_driver() -> AppResult<()> {
    let Ok(sandbox_mods) = std::env::var("SDV_PHASEB_SANDBOX_MODS") else {
        return Ok(());
    };
    let Ok(sandbox_game) = std::env::var("SDV_PHASEB_GAME_COPY") else {
        return Ok(());
    };
    let Ok(out_report) = std::env::var("SDV_PHASEB_STAGE_REPORT") else {
        return Ok(());
    };

    let mods_path = PathBuf::from(&sandbox_mods);
    let game_path = PathBuf::from(&sandbox_game);
    assert!(
        !sandbox_mods.to_ascii_lowercase().contains("steamapps"),
        "严禁指向真实 Steam Mods 目录"
    );

    let (work_tmp, mut e) = sandbox()?;
    e.cfg.public.game_dir = txt(&game_path);
    e.cfg.public.mods_dir = txt(&mods_path);
    e.scan_mods(ScanRequest::default())?;

    let make_zip = |zip_path: &Path, entries: &[(&str, Vec<u8>)]| -> AppResult<()> {
        let f = fs::File::create(zip_path)?;
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        for (rel, data) in entries {
            zw.start_file(*rel, opts)
                .map_err(|e| AppError::new("ARCHIVE_ERROR", e.to_string()))?;
            std::io::Write::write_all(&mut zw, data)?;
        }
        zw.finish()
            .map_err(|e| AppError::new("ARCHIVE_ERROR", e.to_string()))?;
        Ok(())
    };

    // 构造 3 个典型的无 manifest 散图立绘压缩包：
    // 包 1：含大写扩展名 .PNG、小写角色名、大写单段季节（安装为 StagedNormalizedPack 供真游戏冬季实机读取）
    let zip1 = work_tmp
        .path()
        .join("CoralMint_HD_Portraiture-12345-1-0.zip");
    make_zip(
        &zip1,
        &[
            // 珊瑚橙 (250, 110, 60, 255)
            ("abigail_Winter.PNG", {
                let mut rgba = Vec::with_capacity(512 * 512 * 4);
                for _ in 0..(512 * 512) {
                    rgba.extend_from_slice(&[250, 110, 60, 255]);
                }
                encode_rgba_png(512, 512, &rgba)?
            }),
            // 薄荷绿 (60, 230, 160, 255)
            ("haley.PNG", {
                let mut rgba = Vec::with_capacity(512 * 512 * 4);
                for _ in 0..(512 * 512) {
                    rgba.extend_from_slice(&[60, 230, 160, 255]);
                }
                encode_rgba_png(512, 512, &rgba)?
            }),
            ("preview_cover.png", sample_png(600, 400, 15)?),
            (
                "README.txt",
                b"Drop into Portraiture/Portraits/ folder.".to_vec(),
            ),
        ],
    )?;

    // 包 2：含并列多风格子目录 OptionA / OptionB 的散图包
    let zip2 = work_tmp.path().join("TwoStyles_Villagers_v2.1.zip");
    make_zip(
        &zip2,
        &[
            ("AnimeStyle/Abigail.png", sample_png(512, 1024, 100)?),
            ("AnimeStyle/Sebastian.png", sample_png(512, 1024, 105)?),
            ("PainterlyStyle/Abigail.png", sample_png(512, 1024, 110)?),
            ("PainterlyStyle/Sebastian.png", sample_png(512, 1024, 115)?),
        ],
    )?;

    // 包 3：含同名不同分隔符/大小写冲突文件的散图包
    let zip3 = work_tmp.path().join("CaseConflict_Portraiture_Pack.zip");
    make_zip(
        &zip3,
        &[
            ("Abigail_Spring.png", sample_png(256, 512, 120)?),
            ("Abigail-spring.png", sample_png(256, 512, 125)?),
            ("Penny.png", sample_png(256, 512, 130)?),
        ],
    )?;

    let staged = e.stage_archive_paths(StagePathsRequest {
        paths: vec![txt(&zip1), txt(&zip2), txt(&zip3)],
        default_category: None,
    })?;
    assert_eq!(staged.len(), 3);
    for it in &staged {
        assert_eq!(it.role, "portraiture_pack");
        assert_eq!(it.status, "needs_review");
    }

    // 把包 1 改名为 StagedNormalizedPack 并确认安装到沙盒 ModsSandbox
    let mut rename_map = HashMap::new();
    rename_map.insert("default".to_owned(), "StagedNormalizedPack".to_owned());
    let confirmed1 = e.update_staging_item(UpdateStagingRequest {
        stage_id: staged[0].stage_id.clone(),
        portraiture_folder_names: Some(rename_map),
        confirm_portraiture_pack: Some(true),
        ..Default::default()
    })?;
    assert_eq!(confirmed1.status, "ready");

    let install_rep = e.apply_staging(ApplyStagingRequest {
        stage_ids: vec![confirmed1.stage_id.clone()],
        i18n_strategy: "merge_missing".into(),
        allow_direct_cn_overwrite: false,
        dry_run: false,
    })?;

    let summary_json = json!({
        "stagedPacks": staged,
        "confirmedPack1": confirmed1,
        "installReport": install_rep,
        "installedFilesOnDisk": fs::read_dir(mods_path.join("Portraiture/Portraits/StagedNormalizedPack"))?
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .collect::<Vec<_>>(),
    });
    fs::create_dir_all(Path::new(&out_report).parent().unwrap())?;
    fs::write(&out_report, serde_json::to_vec_pretty(&summary_json)?)?;
    Ok(())
}

/// V1.6 小尾巴：与 C# `PortraitureHdTests.LookCycleHelper_CycleLinkedSet_V16SharedParityMatrix`
/// 使用完全同一组例子，逐条验证整套换（`kind == "both"`）在「有/无普通立绘 × 同套件 0/1/多高清 × 当前高清态（跟随/指定高清/不用高清）」以及默认与无高清角色下的结果完全一致。
#[test]
fn v16_linked_set_hd_parity_with_look_cycle_helper() {
    let mk_opt = |id: &str, name: &str| LookOption {
        id: id.into(),
        name: name.into(),
        partial: false,
        notes: Vec::new(),
        variants: Vec::new(),
    };
    let mk_hd = |id: &str, suite_key: Option<&str>, kind: &str| HdLookOption {
        id: id.into(),
        folder: if kind == "vanilla" {
            "Vanilla".into()
        } else {
            id.into()
        },
        name: id.into(),
        source_kind: kind.into(),
        source_unique_id: (kind == "content_pack").then(|| id.into()),
        suite_key: suite_key.map(str::to_owned),
        rel_path: None,
        requires_portraiture_plus: false,
        notes: Vec::new(),
        variants: Vec::new(),
        thumbnail: None,
    };

    // 与 C# V16 共享对照测试完全一致的 Abigail 条目（9 个候选套覆盖全部组合）
    let abigail = LooksNpcEntry {
        display_name: "阿比盖尔".into(),
        portraiture_managed: true,
        portrait: LooksSlot {
            default_option_id: "suite:one_hd_both".into(),
            options: vec![
                mk_opt("suite:one_hd_both", "双全含唯一高清"),
                mk_opt("suite:one_hd_portrait_only", "仅立绘含唯一高清"),
                mk_opt("suite:zero_hd_both", "双全无高清"),
                mk_opt("suite:zero_hd_portrait_only", "仅立绘无高清"),
                mk_opt("suite:multi_hd_both", "双全多高清"),
                mk_opt("suite:multi_hd_portrait_only", "仅立绘多高清"),
            ],
        },
        sprite: LooksSlot {
            default_option_id: "suite:one_hd_both".into(),
            options: vec![
                mk_opt("suite:one_hd_both", "双全含唯一高清"),
                mk_opt("suite:zero_hd_both", "双全无高清"),
                mk_opt("suite:multi_hd_both", "双全多高清"),
                mk_opt("suite:one_hd_sprite_only", "仅行走图含唯一高清"),
                mk_opt("suite:zero_hd_sprite_only", "仅行走图无高清"),
                mk_opt("suite:multi_hd_sprite_only", "仅行走图多高清"),
            ],
        },
        hd: HdLooksSlot {
            options: vec![
                mk_hd("vanilla", None, "vanilla"),
                mk_hd("OneHdPack", Some("suite:one_hd_both"), "content_pack"),
                mk_hd(
                    "OneHdPortraitPack",
                    Some("suite:one_hd_portrait_only"),
                    "content_pack",
                ),
                mk_hd(
                    "OneHdSpritePack",
                    Some("suite:one_hd_sprite_only"),
                    "content_pack",
                ),
                mk_hd("MultiHdA", Some("suite:multi_hd_both"), "content_pack"),
                mk_hd("MultiHdB", Some("suite:multi_hd_both"), "content_pack"),
                mk_hd(
                    "MultiHdP1",
                    Some("suite:multi_hd_portrait_only"),
                    "content_pack",
                ),
                mk_hd(
                    "MultiHdP2",
                    Some("suite:multi_hd_portrait_only"),
                    "content_pack",
                ),
                mk_hd(
                    "MultiHdS1",
                    Some("suite:multi_hd_sprite_only"),
                    "content_pack",
                ),
                mk_hd(
                    "MultiHdS2",
                    Some("suite:multi_hd_sprite_only"),
                    "content_pack",
                ),
                mk_hd("ExtraHd", None, "direct_folder"),
            ],
            warnings: Vec::new(),
        },
    };

    // 预期表：(target_set, expected_portrait, expected_sprite, expected_hd, auto_disable_when_not_vanilla)
    type ParityCase<'a> = (
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        bool,
    );
    let cases: &[ParityCase<'_>] = &[
        (None, None, None, None, false),
        (
            Some("suite:one_hd_both"),
            Some("suite:one_hd_both"),
            Some("suite:one_hd_both"),
            Some("OneHdPack"),
            false,
        ),
        (
            Some("suite:one_hd_portrait_only"),
            Some("suite:one_hd_portrait_only"),
            None,
            Some("OneHdPortraitPack"),
            false,
        ),
        (
            Some("suite:zero_hd_both"),
            Some("suite:zero_hd_both"),
            Some("suite:zero_hd_both"),
            Some("vanilla"),
            true,
        ),
        (
            Some("suite:zero_hd_portrait_only"),
            Some("suite:zero_hd_portrait_only"),
            None,
            Some("vanilla"),
            true,
        ),
        (
            Some("suite:multi_hd_both"),
            Some("suite:multi_hd_both"),
            Some("suite:multi_hd_both"),
            Some("vanilla"),
            true,
        ),
        (
            Some("suite:multi_hd_portrait_only"),
            Some("suite:multi_hd_portrait_only"),
            None,
            Some("vanilla"),
            true,
        ),
        (
            Some("suite:one_hd_sprite_only"),
            None,
            Some("suite:one_hd_sprite_only"),
            Some("OneHdSpritePack"),
            false,
        ),
        (
            Some("suite:zero_hd_sprite_only"),
            None,
            Some("suite:zero_hd_sprite_only"),
            None,
            false,
        ),
        (
            Some("suite:multi_hd_sprite_only"),
            None,
            Some("suite:multi_hd_sprite_only"),
            None,
            false,
        ),
    ];

    for initial_hd in [None, Some("ExtraHd"), Some("vanilla")] {
        for &(target, exp_p, exp_s, exp_hd, expect_auto_disable) in cases {
            let has_p =
                target.is_some_and(|id| abigail.portrait.options.iter().any(|o| o.id == id));
            let has_s = target.is_some_and(|id| abigail.sprite.options.iter().any(|o| o.id == id));
            let got_p = target.filter(|_| has_p);
            let got_s = target.filter(|_| has_s);
            let decision = compute_linked_set_hd(&abigail, target, has_p, initial_hd);

            assert_eq!(
                (got_p, got_s, decision.next_hd.as_deref()),
                (exp_p, exp_s, exp_hd),
                "target={target:?}, initial_hd={initial_hd:?} 结果应与 C# LookCycleHelper 完全一致"
            );
            assert_eq!(decision.previous_hd_id.as_deref(), initial_hd);
            let expected_flag = expect_auto_disable && initial_hd != Some("vanilla");
            assert_eq!(
                decision.hd_auto_disabled, expected_flag,
                "target={target:?}, initial_hd={initial_hd:?} hd_auto_disabled 不匹配"
            );
        }
    }

    // 无高清立绘的角色（hd.options 为空）：无论初始 hd 是什么，整套换保持原样不动
    let linus_no_hd = LooksNpcEntry {
        display_name: "莱纳斯".into(),
        portraiture_managed: false,
        portrait: LooksSlot {
            default_option_id: "suite:both".into(),
            options: vec![
                mk_opt("suite:both", "双全"),
                mk_opt("suite:p_only", "仅立绘"),
            ],
        },
        sprite: LooksSlot {
            default_option_id: "suite:both".into(),
            options: vec![
                mk_opt("suite:both", "双全"),
                mk_opt("suite:s_only", "仅行走图"),
            ],
        },
        hd: HdLooksSlot::default(),
    };
    for initial_hd in [None, Some("ExtraHd"), Some("vanilla")] {
        for (target, has_p) in [
            (None, false),
            (Some("suite:both"), true),
            (Some("suite:p_only"), true),
            (Some("suite:s_only"), false),
        ] {
            let d = compute_linked_set_hd(&linus_no_hd, target, has_p, initial_hd);
            assert_eq!(d.next_hd.as_deref(), initial_hd);
            assert!(!d.applied_hd);
            assert!(!d.hd_auto_disabled);
        }
    }
}

/// V1.6 小尾巴端到端测试：单角色整套换、改回高清、分开选不受影响、全员换成与离线镜像到 `Portraiture/config.json`。
#[test]
fn v16_linked_set_hd_end_to_end_single_bulk_and_offline_mirror() -> AppResult<()> {
    let (_tmp, mut e) = sandbox()?;

    // 1. 安装 Portraiture 本体（含直放高清文件夹 ExtraHd，以及玩家按 O 键手设的 Olivia -> ExtraHd）
    let port_dir = e.mods().join("Portraiture");
    write_test_file(
        port_dir.join("manifest.json"),
        json!({
            "Name": "Portraiture",
            "Author": "Platonymous",
            "Version": "1.12.1",
            "UniqueID": "Platonymous.Portraiture",
            "EntryDll": "Portraiture.dll"
        })
        .to_string(),
    )?;
    write_test_file(port_dir.join("Portraiture.dll"), b"FAKE_DLL")?;
    write_test_file(
        port_dir.join("config.json"),
        json!({
            "active": "ExtraHd",
            "presets": {
                "Presets": [
                    { "Character": "Olivia", "Portraits": "ExtraHd" }
                ]
            }
        })
        .to_string(),
    )?;
    for npc in ["Abigail", "Haley"] {
        write_test_file(
            port_dir.join(format!("Portraits/ExtraHd/{npc}.png")),
            sample_png(256, 384, 20)?,
        )?;
    }

    // 2. 套件 1（nexus:1001）：Abigail 有普通立绘+行走图+1个同套高清；Haley 有普通立绘+行走图但无同套高清；Linus 无任何高清但有这套普通立绘+行走图
    let s1_cp = e.mods().join("SuiteOne/CP");
    write_test_file(
        s1_cp.join("manifest.json"),
        json!({
            "Name": "Suite One CP",
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": "Test.SuiteOne.CP",
            "UpdateKeys": ["Nexus:1001"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        s1_cp.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "EditImage", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail_P.png" },
                { "Action": "EditImage", "Target": "Characters/Abigail", "FromFile": "assets/Abigail_S.png" },
                { "Action": "EditImage", "Target": "Portraits/Haley", "FromFile": "assets/Haley_P.png" },
                { "Action": "EditImage", "Target": "Characters/Haley", "FromFile": "assets/Haley_S.png" },
                { "Action": "EditImage", "Target": "Portraits/Linus", "FromFile": "assets/Linus_P.png" },
                { "Action": "EditImage", "Target": "Characters/Linus", "FromFile": "assets/Linus_S.png" }
            ]
        })
        .to_string(),
    )?;
    for f in [
        "Abigail_P.png",
        "Abigail_S.png",
        "Haley_P.png",
        "Haley_S.png",
        "Linus_P.png",
        "Linus_S.png",
    ] {
        let (w, h) = if f.ends_with("_P.png") {
            (128, 192)
        } else {
            (64, 128)
        };
        write_test_file(s1_cp.join("assets").join(f), sample_png(w, h, 40)?)?;
    }
    let s1_hd = e.mods().join("SuiteOne/HD");
    write_test_file(
        s1_hd.join("manifest.json"),
        json!({
            "Name": "Suite One HD",
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": "Test.SuiteOne.HD",
            "UpdateKeys": ["Nexus:1001"],
            "ContentPackFor": { "UniqueID": "Platonymous.Portraiture" }
        })
        .to_string(),
    )?;
    write_test_file(s1_hd.join("Abigail.png"), sample_png(256, 384, 50)?)?;

    // 3. 套件 2（nexus:2002）：Abigail / Haley / Linus 普通立绘（无行走图），同套件 0 个高清
    let s2_cp = e.mods().join("SuiteTwo");
    write_test_file(
        s2_cp.join("manifest.json"),
        json!({
            "Name": "Suite Two Portrait Only",
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": "Test.SuiteTwo.CP",
            "UpdateKeys": ["Nexus:2002"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        s2_cp.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "EditImage", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail_P.png" },
                { "Action": "EditImage", "Target": "Portraits/Haley", "FromFile": "assets/Haley_P.png" },
                { "Action": "EditImage", "Target": "Portraits/Linus", "FromFile": "assets/Linus_P.png" }
            ]
        })
        .to_string(),
    )?;
    for f in ["Abigail_P.png", "Haley_P.png", "Linus_P.png"] {
        write_test_file(s2_cp.join("assets").join(f), sample_png(128, 192, 70)?)?;
    }

    // 4. 套件 3（nexus:3003）：Abigail 普通立绘+行走图，但同套件带 2 个高清内容包（不唯一 -> 整套换自动改 vanilla）
    let s3_cp = e.mods().join("SuiteThree/CP");
    write_test_file(
        s3_cp.join("manifest.json"),
        json!({
            "Name": "Suite Three Multi HD",
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": "Test.SuiteThree.CP",
            "UpdateKeys": ["Nexus:3003"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        s3_cp.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "EditImage", "Target": "Portraits/Abigail", "FromFile": "assets/Abigail_P.png" },
                { "Action": "EditImage", "Target": "Characters/Abigail", "FromFile": "assets/Abigail_S.png" }
            ]
        })
        .to_string(),
    )?;
    write_test_file(
        s3_cp.join("assets/Abigail_P.png"),
        sample_png(128, 192, 90)?,
    )?;
    write_test_file(s3_cp.join("assets/Abigail_S.png"), sample_png(64, 128, 90)?)?;
    for suffix in ["HDA", "HDB"] {
        let hd_dir = e.mods().join(format!("SuiteThree/{suffix}"));
        write_test_file(
            hd_dir.join("manifest.json"),
            json!({
                "Name": format!("Suite Three {suffix}"),
                "Author": "Tester",
                "Version": "1.0.0",
                "UniqueID": format!("Test.SuiteThree.{suffix}"),
                "UpdateKeys": ["Nexus:3003"],
                "ContentPackFor": { "UniqueID": "Platonymous.Portraiture" }
            })
            .to_string(),
        )?;
        write_test_file(hd_dir.join("Abigail.png"), sample_png(256, 384, 95)?)?;
    }

    // 5. 套件 4（nexus:4004）：Abigail 仅行走图、无同套高清；Haley 仅行走图、有 1 个同套高清
    let s4_cp = e.mods().join("SuiteFour/CP");
    write_test_file(
        s4_cp.join("manifest.json"),
        json!({
            "Name": "Suite Four Sprite Only",
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": "Test.SuiteFour.CP",
            "UpdateKeys": ["Nexus:4004"],
            "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
        })
        .to_string(),
    )?;
    write_test_file(
        s4_cp.join("content.json"),
        json!({
            "Format": "2.0.0",
            "Changes": [
                { "Action": "EditImage", "Target": "Characters/Abigail", "FromFile": "assets/Abigail_S.png" },
                { "Action": "EditImage", "Target": "Characters/Haley", "FromFile": "assets/Haley_S.png" }
            ]
        })
        .to_string(),
    )?;
    write_test_file(
        s4_cp.join("assets/Abigail_S.png"),
        sample_png(64, 128, 110)?,
    )?;
    write_test_file(s4_cp.join("assets/Haley_S.png"), sample_png(64, 128, 115)?)?;
    let s4_hd = e.mods().join("SuiteFour/HD");
    write_test_file(
        s4_hd.join("manifest.json"),
        json!({
            "Name": "Suite Four Haley HD",
            "Author": "Tester",
            "Version": "1.0.0",
            "UniqueID": "Test.SuiteFour.HD",
            "UpdateKeys": ["Nexus:4004"],
            "ContentPackFor": { "UniqueID": "Platonymous.Portraiture" }
        })
        .to_string(),
    )?;
    write_test_file(s4_hd.join("Haley.png"), sample_png(256, 384, 120)?)?;

    e.install_npc_look_mod()?;

    let read_presets = |port_dir: &Path| -> AppResult<BTreeMap<String, String>> {
        let v = jsonc::read(port_dir.join("config.json"))?;
        let mut map = BTreeMap::new();
        if let Some(arr) = v["presets"]["Presets"].as_array() {
            for item in arr {
                if let (Some(c), Some(p)) = (item["Character"].as_str(), item["Portraits"].as_str())
                {
                    map.insert(c.to_owned(), p.to_owned());
                }
            }
        }
        Ok(map)
    };

    // A. 当前跟随 Portraiture（hd=None），整套换到 0 高清普通立绘套 nexus:2002 -> 自动改 vanilla 且 hd_auto_disabled=true, previous_hd_id=None
    let r_follow_to_zero = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:2002".into()),
    })?;
    assert_eq!(
        r_follow_to_zero.selected_portrait_id.as_deref(),
        Some("nexus:2002")
    );
    assert_eq!(r_follow_to_zero.selected_sprite_id, None);
    assert_eq!(r_follow_to_zero.selected_hd_id.as_deref(), Some("vanilla"));
    assert!(r_follow_to_zero.applied_hd);
    assert!(r_follow_to_zero.hd_auto_disabled);
    assert_eq!(r_follow_to_zero.previous_hd_id, None);
    assert!(!r_follow_to_zero.hd_occluding_portrait);
    assert_eq!(
        read_presets(&port_dir)?.get("Abigail").map(String::as_str),
        Some("Vanilla")
    );
    assert_eq!(
        read_presets(&port_dir)?.get("Olivia").map(String::as_str),
        Some("ExtraHd")
    );

    // B. 此时已经是 vanilla，再整套换到多高清套 nexus:3003 -> 仍为 vanilla，但 hd_auto_disabled 应为 false（本来就不用高清）
    let r_vanilla_to_multi = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:3003".into()),
    })?;
    assert_eq!(
        r_vanilla_to_multi.selected_hd_id.as_deref(),
        Some("vanilla")
    );
    assert!(!r_vanilla_to_multi.hd_auto_disabled);
    assert_eq!(
        r_vanilla_to_multi.previous_hd_id.as_deref(),
        Some("vanilla")
    );

    // C. 整套换到同套件唯一高清 nexus:1001 -> 自动联动到 Test.SuiteOne.HD
    let r_unique = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:1001".into()),
    })?;
    assert_eq!(r_unique.selected_portrait_id.as_deref(), Some("nexus:1001"));
    assert_eq!(r_unique.selected_sprite_id.as_deref(), Some("nexus:1001"));
    assert_eq!(r_unique.selected_hd_id.as_deref(), Some("Test.SuiteOne.HD"));
    assert!(r_unique.applied_hd);
    assert!(!r_unique.hd_auto_disabled);
    assert!(!r_unique.hd_occluding_portrait);
    assert_eq!(
        read_presets(&port_dir)?.get("Abigail").map(String::as_str),
        Some("Test.SuiteOne.HD")
    );

    // D. 当前是某套高清（Test.SuiteOne.HD），整套换到多高清套 nexus:3003 -> 自动改 vanilla，previous_hd_id=Some("Test.SuiteOne.HD")
    let r_hd_to_multi = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:3003".into()),
    })?;
    assert_eq!(r_hd_to_multi.selected_hd_id.as_deref(), Some("vanilla"));
    assert!(r_hd_to_multi.hd_auto_disabled);
    assert_eq!(
        r_hd_to_multi.previous_hd_id.as_deref(),
        Some("Test.SuiteOne.HD")
    );
    assert!(!r_hd_to_multi.hd_occluding_portrait);

    // 模拟前端点「改回高清」：按 previous_hd_id 精准改回 Test.SuiteOne.HD
    let r_revert = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "hd".into(),
        option_id: r_hd_to_multi.previous_hd_id.clone(),
    })?;
    assert_eq!(r_revert.selected_hd_id.as_deref(), Some("Test.SuiteOne.HD"));

    // E. 分开选模式（kind = "portrait"）不受影响：高清保持 Test.SuiteOne.HD，hd_occluding_portrait=true，hd_auto_disabled=false
    let r_split = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "portrait".into(),
        option_id: Some("nexus:2002".into()),
    })?;
    assert_eq!(r_split.selected_portrait_id.as_deref(), Some("nexus:2002"));
    assert_eq!(r_split.selected_hd_id.as_deref(), Some("Test.SuiteOne.HD"));
    assert!(!r_split.applied_hd);
    assert!(!r_split.hd_auto_disabled);
    assert!(r_split.hd_occluding_portrait);

    // F. 整套换到仅行走图、无同套高清（Abigail -> nexus:4004）-> 立绘与高清均回归 None（跟随 Portraiture）并清理离线托管
    let r_sprite_only = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Abigail".into(),
        kind: "both".into(),
        option_id: Some("nexus:4004".into()),
    })?;
    assert_eq!(r_sprite_only.selected_portrait_id, None);
    assert_eq!(
        r_sprite_only.selected_sprite_id.as_deref(),
        Some("nexus:4004")
    );
    assert_eq!(r_sprite_only.selected_hd_id, None);
    assert!(r_sprite_only.applied_hd);
    assert!(!r_sprite_only.hd_auto_disabled);
    assert!(!read_presets(&port_dir)?.contains_key("Abigail"));

    // G. 仅行走图但同套件有唯一高清（Haley -> nexus:4004）-> 行走图 nexus:4004，高清联动 Test.SuiteFour.HD
    let r_haley_s4 = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Haley".into(),
        kind: "both".into(),
        option_id: Some("nexus:4004".into()),
    })?;
    assert_eq!(r_haley_s4.selected_portrait_id, None);
    assert_eq!(r_haley_s4.selected_sprite_id.as_deref(), Some("nexus:4004"));
    assert_eq!(
        r_haley_s4.selected_hd_id.as_deref(),
        Some("Test.SuiteFour.HD")
    );
    assert!(r_haley_s4.applied_hd);
    assert!(!r_haley_s4.hd_auto_disabled);

    // H. 整套换回「默认」（Haley -> None）-> 立绘、行走图、高清全部回归 None 并清理离线托管
    let r_haley_def = e.set_npc_look_choice(SetNpcLookChoiceRequest {
        npc_id: "Haley".into(),
        kind: "both".into(),
        option_id: None,
    })?;
    assert_eq!(r_haley_def.selected_portrait_id, None);
    assert_eq!(r_haley_def.selected_sprite_id, None);
    assert_eq!(r_haley_def.selected_hd_id, None);
    assert!(r_haley_def.applied_hd);
    assert!(!read_presets(&port_dir)?.contains_key("Haley"));

    // I. 全员换成 nexus:1001（kind = "both"）：
    //    - Abigail：同套唯一高清 -> Test.SuiteOne.HD（不算 auto_disabled）
    //    - Haley：有普通立绘、0 个同套高清、原本 hd=None -> 自动改 vanilla（auto_disabled +1）
    //    - Linus：无任何高清候选 -> hd 保持 None（不算 auto_disabled）
    let bulk1 = e.apply_npc_look_set_to_all(ApplyNpcLookSetToAllRequest {
        set_id: "nexus:1001".into(),
        kind: Some("both".into()),
    })?;
    assert_eq!(bulk1.applied_count, 3);
    assert_eq!(bulk1.hd_auto_disabled_count, 1);
    let c1 = read_choices(&mut e)?;
    assert_eq!(c1.npcs["Abigail"].hd.as_deref(), Some("Test.SuiteOne.HD"));
    assert_eq!(c1.npcs["Haley"].hd.as_deref(), Some("vanilla"));
    assert_eq!(c1.npcs["Linus"].hd, None);
    let p_bulk1 = read_presets(&port_dir)?;
    assert_eq!(
        p_bulk1.get("Abigail").map(String::as_str),
        Some("Test.SuiteOne.HD")
    );
    assert_eq!(p_bulk1.get("Haley").map(String::as_str), Some("Vanilla"));
    assert_eq!(p_bulk1.get("Olivia").map(String::as_str), Some("ExtraHd"));

    // J. 全员换成 nexus:2002（仅立绘，0 同套高清）：
    //    - Abigail：原本 Test.SuiteOne.HD -> 自动改 vanilla（auto_disabled +1）
    //    - Haley：原本已经是 vanilla -> 仍为 vanilla（不重复计入 auto_disabled）
    //    - Linus：无高清候选 -> hd 保持 None
    let bulk2 = e.apply_npc_look_set_to_all(ApplyNpcLookSetToAllRequest {
        set_id: "nexus:2002".into(),
        kind: Some("both".into()),
    })?;
    assert_eq!(bulk2.applied_count, 3);
    assert_eq!(bulk2.hd_auto_disabled_count, 1);
    let c2 = read_choices(&mut e)?;
    assert_eq!(c2.npcs["Abigail"].hd.as_deref(), Some("vanilla"));
    assert_eq!(c2.npcs["Haley"].hd.as_deref(), Some("vanilla"));
    assert_eq!(c2.npcs["Linus"].hd, None);
    let p_bulk2 = read_presets(&port_dir)?;
    assert_eq!(p_bulk2.get("Abigail").map(String::as_str), Some("Vanilla"));
    assert_eq!(p_bulk2.get("Haley").map(String::as_str), Some("Vanilla"));

    // K. 全员换成 nexus:4004（仅行走图：Abigail 0 同套高清 -> hd 回归 None；Haley 1 同套高清 -> Test.SuiteFour.HD；Linus 无此套跳过）
    let bulk3 = e.apply_npc_look_set_to_all(ApplyNpcLookSetToAllRequest {
        set_id: "nexus:4004".into(),
        kind: Some("both".into()),
    })?;
    assert_eq!(bulk3.applied_count, 2);
    assert_eq!(bulk3.skipped_count, 1);
    assert_eq!(bulk3.hd_auto_disabled_count, 0);
    let c3 = read_choices(&mut e)?;
    assert_eq!(c3.npcs["Abigail"].portrait, None);
    assert_eq!(c3.npcs["Abigail"].sprite.as_deref(), Some("nexus:4004"));
    assert_eq!(c3.npcs["Abigail"].hd, None);
    assert_eq!(c3.npcs["Haley"].portrait, None);
    assert_eq!(c3.npcs["Haley"].sprite.as_deref(), Some("nexus:4004"));
    assert_eq!(c3.npcs["Haley"].hd.as_deref(), Some("Test.SuiteFour.HD"));
    let p_bulk3 = read_presets(&port_dir)?;
    assert!(!p_bulk3.contains_key("Abigail"));
    assert_eq!(
        p_bulk3.get("Haley").map(String::as_str),
        Some("Test.SuiteFour.HD")
    );
    assert_eq!(p_bulk3.get("Olivia").map(String::as_str), Some("ExtraHd"));

    Ok(())
}
