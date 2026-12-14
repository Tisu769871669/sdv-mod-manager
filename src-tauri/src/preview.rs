use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rayon::prelude::*;
use std::{cmp::Reverse, io::Read};

const MIB: u64 = 1024 * 1024;
const NPCS: &[&str] = &[
    "Abigail",
    "Haley",
    "Sebastian",
    "Leah",
    "Shane",
    "Penny",
    "Alex",
    "Sam",
    "Elliott",
    "Emily",
    "Harvey",
    "Maru",
    "Caroline",
    "Robin",
    "Wizard",
    "Sandy",
    "Jas",
    "Clint",
    "Demetrius",
    "Dwarf",
    "Evelyn",
    "George",
    "Gus",
    "Jodi",
    "Kent",
    "Krobus",
    "Leo",
    "Lewis",
    "Linus",
    "Marnie",
    "Pam",
    "Pierre",
    "Vincent",
    "Willy",
    "Marlon",
    "Gil",
    "Gunther",
    "Morris",
    "Bouncer",
    "Henchman",
    "Birdie",
    "ProfessorSnail",
    "Fizz",
    "Governor",
    "Qi",
];

fn npc(label: &str) -> Option<&'static str> {
    let stem = label.split(['_', '-', ' ', '.']).next()?;
    NPCS.iter().copied().find(|n| n.eq_ignore_ascii_case(stem))
}

fn pack(s: &ModSuite, framework: &str) -> bool {
    s.components.iter().flat_map(|c| &c.dependencies).any(|d| {
        d.is_content_pack_for
            && d.unique_id
                .rsplit('.')
                .next()
                .is_some_and(|id| id.eq_ignore_ascii_case(framework))
    })
}

fn files(dir: &Path, depth: usize) -> impl Iterator<Item = PathBuf> + '_ {
    walkdir::WalkDir::new(dir)
        .follow_links(false)
        .follow_root_links(false)
        .max_depth(depth)
        .into_iter()
        .filter_entry(|e| {
            !e.file_type().is_symlink()
                && e.path().symlink_metadata().is_ok_and(|m| !link(&m))
                && (e.depth() == 0
                    || !e.file_type().is_dir()
                    || !e.path().join("manifest.json").exists())
        })
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
}

fn dimensions(p: &Path) -> (u32, u32) {
    let mut h = [0; 24];
    if fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut h))
        .is_err()
        || !h.starts_with(b"\x89PNG\r\n\x1a\n")
        || &h[12..16] != b"IHDR"
    {
        return (0, 0);
    }
    (
        u32::from_be_bytes([h[16], h[17], h[18], h[19]]),
        u32::from_be_bytes([h[20], h[21], h[22], h[23]]),
    )
}

fn mime(p: &Path) -> Option<&'static str> {
    match staging::ext(p).as_str() {
        "png" => Some("png"),
        "jpg" | "jpeg" => Some("jpeg"),
        "webp" => Some("webp"),
        _ => None,
    }
}
fn data_url(path: &Path, limit: u64) -> AppResult<String> {
    let kind = mime(path).ok_or_else(invalid)?;
    let m = path.symlink_metadata()?;
    if link(&m) || !m.is_file() || m.len() > limit {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit
        || !match kind {
            "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "jpeg" => bytes.starts_with(&[255, 216, 255]),
            _ => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        }
    {
        return Err(invalid());
    }
    Ok(format!(
        "data:image/{kind};base64,{}",
        STANDARD.encode(bytes)
    ))
}

fn asset_path(root: &Path, s: &ModSuite, id: &str) -> AppResult<PathBuf> {
    let dir = s
        .components
        .iter()
        .filter(|c| {
            id.strip_prefix(&c.rel_path)
                .is_some_and(|t| t.starts_with('/'))
        })
        .max_by_key(|c| c.rel_path.len())
        .ok_or_else(unsafe_path)?;
    let p = checked(root, id)?;
    let base = root.join(&dir.rel_path);
    if mime(&p).is_none()
        || p.ancestors()
            .skip(1)
            .take_while(|a| *a != base)
            .any(|a| a.join("manifest.json").exists())
    {
        return Err(unsafe_path());
    }
    Ok(p)
}

fn asset(root: &Path, dir: &Path, p: PathBuf, sprite: bool) -> Option<PreviewAssetItem> {
    let png = mime(&p)? == "png";
    let label = p.file_stem()?.to_str()?.to_owned();
    let asset_id = txt(p.strip_prefix(root).ok()?).replace('\\', "/");
    let rel_path = txt(p.strip_prefix(dir).ok()?).replace('\\', "/");
    let (width, height) = if png { dimensions(&p) } else { (0, 0) };
    let grid = width >= 128 && height >= 128 && width % 64 == 0 && height % 64 == 0;
    let hint = re!(r"(?i)portrait|立绘|肖像").is_match(&asset_id);
    let is_portrait_sheet = png
        && width > 0
        && height > 0
        && (hint
            || (width >= 128 && u64::from(width) * 3 == u64::from(height) * 2)
            || (grid && height >= width && npc(&label).is_some()));
    let group = if is_portrait_sheet {
        npc(&label)
            .unwrap_or_else(|| label.split('_').next().unwrap_or(&label))
            .to_owned()
    } else {
        let parent = p.parent()?;
        if parent == dir {
            "assets".to_owned()
        } else {
            txt(parent.file_name()?)
        }
    };
    Some(PreviewAssetItem {
        asset_id,
        rel_path,
        label,
        group,
        width,
        height,
        is_portrait_sheet,
        is_pixel_art: width > 0
            && ((width <= 512 && height <= 512)
                || sprite
                || re!(r"(?i)\bUI\b|sprite|cursors|billboard").is_match(&txt(&p))),
        size_bytes: p.symlink_metadata().ok()?.len(),
    })
}

fn kind(s: &ModSuite, items: &[PreviewAssetItem]) -> &'static str {
    let hint = |r: &regex::Regex| {
        r.is_match(&s.display_name) || items.iter().any(|i| r.is_match(&i.rel_path))
    };
    if pack(s, "FashionSense") {
        "fashion_sense"
    } else if pack(s, "AlternativeTextures") {
        "building_at"
    } else if hint(re!("(?i)portrait|立绘|肖像"))
        || (!items.is_empty()
            && items.iter().filter(|i| i.is_portrait_sheet).count() * 2 >= items.len())
    {
        "portrait"
    } else if hint(re!(r"(?i)\bUI\b|cursors|billboard|loosesprites|菜单|界面")) {
        "ui_sprite"
    } else if hint(re!(r"(?i)buildings?|建筑")) {
        "building_at"
    } else if hint(re!(r"(?i)maps?|farm|地图|农场")) {
        "map_cover"
    } else {
        "mixed"
    }
}

fn natural(path: &str) -> String {
    re!(r"[0-9]+")
        .replace_all(&path.to_ascii_lowercase(), |c: &regex::Captures| {
            format!("{:0>20}", &c[0])
        })
        .into_owned()
}

impl Engine {
    pub(super) fn cached_nexus(&self, s: &ModSuite) -> AppResult<Value> {
        if let Some(n) = &s.nexus_mod_id {
            if let Some(v) = self.db.get("remote", &format!("nexus:{n}"))? {
                return Ok(v);
            }
        }
        Ok(self
            .db
            .get("remote", &s.primary_unique_id)?
            .unwrap_or(Value::Null))
    }

    fn preview(&self, s: &ModSuite, limit: u64) -> AppResult<SuitePreviewResponse> {
        let mut items = Vec::new();
        let sprite = pack(s, "FashionSense") || pack(s, "AlternativeTextures");
        for c in &s.components {
            let Ok(dir) = checked(self.mods(), &c.rel_path) else {
                continue;
            };
            items.extend(
                files(&dir, usize::MAX).filter_map(|p| asset(self.mods(), &dir, p, sprite)),
            );
        }
        items.sort_by_cached_key(|i| natural(&i.asset_id));
        let preview_kind = kind(s, &items).into();
        let total_png_count = items
            .iter()
            .filter(|i| mime(Path::new(&i.asset_id)) == Some("png"))
            .count() as u64;
        let mut counts = BTreeMap::new();
        for i in &items {
            *counts.entry(i.group.clone()).or_insert(0) += 1;
        }
        let groups = counts
            .into_iter()
            .map(|(name, count)| PreviewAssetGroup { name, count })
            .collect();
        let meta = self.cached_nexus(s)?;
        let cover_url = [
            meta["pictureUrl"].as_str(),
            meta["thumbnailUrl"].as_str(),
            s.thumbnail_url.as_deref(),
        ]
        .into_iter()
        .flatten()
        .find(|v| v.starts_with("https://"))
        .map(String::from);
        let local_cover_data_url = self
            .avatar_path(s)
            .ok()
            .flatten()
            .and_then(|(p, _)| data_url(&p, 2 * MIB).ok())
            .or_else(|| {
                items
                    .iter()
                    .filter(|i| {
                        re!("(?i)^(cover|preview|avatar|thumbnail|icon)$").is_match(&i.label)
                    })
                    .find_map(|i| {
                        data_url(&asset_path(self.mods(), s, &i.asset_id).ok()?, 2 * MIB).ok()
                    })
            });
        items.truncate(limit as usize);
        Ok(SuitePreviewResponse {
            suite_key: s.suite_key.clone(),
            display_name: s.display_name.clone(),
            preview_kind,
            cover_url,
            local_cover_data_url,
            total_png_count,
            groups,
            items,
        })
    }

    pub fn list_suite_preview_assets(
        &mut self,
        p: PreviewAssetsRequest,
    ) -> AppResult<SuitePreviewResponse> {
        let s = self.suite(&p.suite_key)?;
        self.preview(&s, p.max_items.unwrap_or(120))
    }

    pub fn read_preview_images(
        &mut self,
        p: ReadPreviewImagesRequest,
    ) -> AppResult<HashMap<String, String>> {
        if p.asset_ids.len() > 32 {
            return Err(AppError::invalid("一次最多读取 32 张图片"));
        }
        let s = self.suite(&p.suite_key)?;
        p.asset_ids
            .into_iter()
            .map(|id| {
                let path = asset_path(self.mods(), &s, &id)?;
                Ok((id, data_url(&path, 6 * MIB)?))
            })
            .collect()
    }

    pub fn get_exclusive_comparison(
        &mut self,
        p: ExclusiveGroupIdPayload,
    ) -> AppResult<ExclusiveComparisonResponse> {
        let group: ExclusiveGroup = self.db.need("exclusive_groups", &p.group_id)?;
        let mut previews = Vec::new();
        for key in group.member_suite_keys {
            // 已卸载的组成员可能仍在数据库中。
            if let Some(s) = self
                .lib()?
                .suites
                .iter()
                .find(|s| s.suite_key == key)
                .cloned()
            {
                let assets = self.preview(&s, u64::MAX)?;
                previews.push((s, assets));
            }
        }
        let shared_subjects: Vec<String> = NPCS
            .iter()
            .copied()
            .filter(|&name| {
                previews
                    .iter()
                    .filter(|(_, a)| a.items.iter().any(|i| portrait(i, name)))
                    .take(2)
                    .count()
                    == 2
            })
            .take(8)
            .map(String::from)
            .collect();
        let matrix = !shared_subjects.is_empty();
        let mut members = vec![];
        for (s, mut a) in previews {
            let tile = |i: &PreviewAssetItem, subject: &str, limit| {
                let path = asset_path(self.mods(), &s, &i.asset_id).ok()?;
                Some(CompareSampleTile {
                    subject: subject.to_owned(),
                    asset_id: i.asset_id.clone(),
                    data_url: data_url(&path, limit).ok()?,
                    width: i.width,
                    height: i.height,
                    is_portrait_sheet: i.is_portrait_sheet,
                    is_pixel_art: i.is_pixel_art,
                })
            };
            let samples = if matrix {
                shared_subjects
                    .iter()
                    .filter_map(|name| {
                        let best =
                            a.items
                                .iter()
                                .filter(|i| portrait(i, name))
                                .min_by_key(|i| {
                                    (
                                        !i.label.eq_ignore_ascii_case(name),
                                        re!("(?i)winter|beach").is_match(&i.rel_path),
                                        i.rel_path.len(),
                                    )
                                })?;
                        tile(best, name, 6 * MIB)
                    })
                    .collect()
            } else {
                a.items.retain(|i| {
                    i.size_bytes <= 2 * MIB && mime(Path::new(&i.asset_id)) == Some("png")
                });
                a.items.sort_by_key(|i| {
                    (
                        re!("(?i)^(icon|avatar|thumbnail)$").is_match(&i.label),
                        !re!("(?i)^(texture(_[0-9]+)?|cursors|billboard)$").is_match(&i.label),
                        Reverse(u64::from(i.width) * u64::from(i.height)),
                        Reverse(i.size_bytes),
                    )
                });
                a.items
                    .iter()
                    .filter_map(|i| tile(i, &i.label, 2 * MIB))
                    .take(4)
                    .collect()
            };
            members.push(ExclusiveCompareMember {
                suite_key: s.suite_key,
                display_name: s.display_name,
                category: s.category,
                enabled: s.enabled_count > 0,
                cover_url: a.cover_url,
                local_cover_data_url: a.local_cover_data_url,
                total_png_count: a.total_png_count,
                samples,
            });
        }
        Ok(ExclusiveComparisonResponse {
            group_id: group.id,
            group_name: group.name,
            compare_mode: if matrix {
                "portrait_matrix"
            } else {
                "cover_cards"
            }
            .into(),
            shared_subjects,
            members,
        })
    }
}

fn portrait(i: &PreviewAssetItem, name: &str) -> bool {
    i.is_portrait_sheet && i.width > 0 && i.size_bytes <= 6 * MIB && npc(&i.label) == Some(name)
}

// 一个配置字段只显示一次。逗号分隔的备选按键分别参与冲突计算。
fn button(raw: &str) -> Option<String> {
    const BUTTONS: &str = "
        Tab Space Enter Escape OemTilde OemOpenBrackets OemCloseBrackets OemComma OemPeriod
        OemQuestion OemSemicolon OemQuotes OemPipe OemMinus OemPlus OemBackslash
        LeftShift RightShift LeftControl RightControl LeftAlt RightAlt
        MouseLeft MouseRight MouseMiddle MouseX1 MouseX2
        PageUp PageDown Home End Insert Delete Back Up Down Left Right
        ControllerA ControllerB ControllerX ControllerY LeftTrigger RightTrigger
        LeftShoulder RightShoulder DPadUp DPadDown DPadLeft DPadRight
        ControllerStart ControllerBack LeftStick RightStick
        LeftThumbstickUp LeftThumbstickDown LeftThumbstickLeft LeftThumbstickRight
        RightThumbstickUp RightThumbstickDown RightThumbstickLeft RightThumbstickRight
        CapsLock Scroll Pause PrintScreen NumLock Add Subtract Multiply Divide Decimal Separator";
    let token = raw.trim();
    if re!("(?i)^(?:[a-z]|d[0-9]|f(?:[1-9]|1[0-9]|2[0-4]))$").is_match(token) {
        return Some(token.to_ascii_uppercase());
    }
    if re!("(?i)^numpad[0-9]$").is_match(token) {
        return Some(format!("NumPad{}", &token[6..]));
    }
    BUTTONS
        .split_whitespace()
        .find(|k| k.eq_ignore_ascii_case(token))
        .map(String::from)
}

fn normalize(raw: &str) -> Option<String> {
    if raw.eq_ignore_ascii_case("none") {
        return Some("None".into());
    }
    let mut combos = vec![];
    for combo in raw.split(',') {
        let mut keys = combo.split('+').map(button).collect::<Option<Vec<_>>>()?;
        keys.sort_by_key(|k| match k.as_str() {
            "LeftControl" | "RightControl" => 0,
            "LeftShift" | "RightShift" => 1,
            "LeftAlt" | "RightAlt" => 2,
            _ => 3,
        });
        combos.push(keys.join("+"));
    }
    combos.sort();
    combos.dedup();
    Some(combos.join(", "))
}

fn key_label(dict: &[Value], path: &str, key: &str) -> Option<String> {
    for d in dict {
        for k in [path, key] {
            for prefix in ["config.", "gmcm.", ""] {
                for suffix in ["name", "title", "label"] {
                    if let Some(v) = scanner::field(d, &format!("{prefix}{k}.{suffix}"))
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        return Some(v.into());
                    }
                }
            }
        }
    }
    Some(
        match key.to_ascii_lowercase().as_str() {
            "openmenukey" | "togglemenu" => "打开菜单",
            "togglekey" => "开关功能",
            "reloadkey" => "重载配置",
            "freezetimekey" => "冻结时间",
            "lookupkey" => "查询信息",
            "zoominkey" | "zoomoutkey" => "画面缩放",
            _ => return None,
        }
        .into(),
    )
}

fn bindings(v: &Value, path: &str, controls: bool, out: &mut Vec<(String, String, String)>) {
    match v {
        Value::Object(obj) => {
            for (k, v) in obj {
                let full = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                if let Some(raw) = v.as_str() {
                    let name = k.to_ascii_lowercase().replace(['_', '-', ' '], "");
                    if re!("monkey|turkey|donkey|apikey|updatekey|keycolor|keyvalue|hotkeybar")
                        .is_match(&name)
                        || !(controls
                            || re!("key|button|controls|shortcut|^togglemenu$").is_match(&name))
                    {
                        continue;
                    }
                    let raw = raw.trim();
                    if let Some(norm) = normalize(raw) {
                        out.push((full, raw.to_owned(), norm));
                    }
                } else {
                    bindings(
                        v,
                        &full,
                        controls || re!("(?i)^(controls|keys|keybinds|hotkeys)$").is_match(k),
                        out,
                    );
                }
            }
        }
        Value::Array(rows) => {
            for (i, v) in rows.iter().enumerate() {
                bindings(v, &format!("{path}.{i}"), controls, out);
            }
        }
        _ => {}
    }
}

fn extract(root: &Path, s: &ModSuite, c: &ModComponent) -> AppResult<Vec<GlobalHotkeyEntry>> {
    let dir = checked(root, &c.rel_path)?;
    let config = jsonc::read(checked(&dir, "config.json")?)?;
    let mut fields = vec![];
    bindings(&config, "", false, &mut fields);
    if fields.is_empty() {
        return Ok(vec![]);
    }
    let dict: Vec<_> = ["i18n/zh.json", "i18n/default.json"]
        .into_iter()
        .filter_map(|p| jsonc::read(checked(&dir, p).ok()?).ok())
        .collect();
    Ok(fields
        .into_iter()
        .map(|(config_key, binding, normalized_binding)| {
            let key = config_key.rsplit('.').next().unwrap_or_default();
            GlobalHotkeyEntry {
                suite_key: s.suite_key.clone(),
                display_name: s.display_name.clone(),
                category: s.category.clone(),
                enabled: c.enabled,
                unique_id: c.unique_id.clone(),
                component_name: c.name.clone(),
                label_zh: key_label(&dict, &config_key, key),
                config_key,
                binding,
                normalized_binding,
                has_conflict: false,
            }
        })
        .collect())
}

impl Engine {
    pub fn list_all_hotkeys(&mut self) -> AppResult<GlobalHotkeysResponse> {
        let root = self.mods().to_owned();
        let components: Vec<_> = self
            .lib()?
            .suites
            .iter()
            .flat_map(|s| {
                s.components
                    .iter()
                    .filter(|c| c.has_config)
                    .map(move |c| (s, c))
            })
            .collect();
        let mut items: Vec<_> = components
            .par_iter()
            .flat_map_iter(|(s, c)| extract(&root, s, c).unwrap_or_default())
            .collect();
        let mut groups = BTreeMap::<String, Vec<usize>>::new();
        for (idx, i) in items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.enabled && i.normalized_binding != "None")
        {
            for combo in i.normalized_binding.split(", ") {
                groups.entry(combo.to_owned()).or_default().push(idx);
            }
        }
        let mut conflicts = vec![];
        for (combo, indices) in groups {
            if !indices
                .iter()
                .any(|&idx| items[idx].suite_key != items[indices[0]].suite_key)
            {
                continue;
            }
            let entries = indices
                .into_iter()
                .map(|idx| {
                    items[idx].has_conflict = true;
                    items[idx].clone()
                })
                .collect();
            conflicts.push(HotkeyConflictGroup {
                display_binding: combo.replace('+', " + "),
                normalized_binding: combo,
                entries,
            });
        }
        conflicts.sort_by_key(|g| Reverse(g.entries.len()));
        items.sort_by(|a, b| {
            (!a.has_conflict, !a.enabled, &a.display_name).cmp(&(
                !b.has_conflict,
                !b.enabled,
                &b.display_name,
            ))
        });
        Ok(GlobalHotkeysResponse {
            total_hotkeys: items.len() as u64,
            enabled_hotkeys: items.iter().filter(|i| i.enabled).count() as u64,
            conflict_count: conflicts.len() as u64,
            items,
            conflicts,
        })
    }

    fn guide_keys(&mut self, s: &ModSuite) -> AppResult<Vec<ModHotkeyItem>> {
        let all = self.list_all_hotkeys()?.items;
        let mut others = HashMap::<&str, Vec<&str>>::new();
        for i in all
            .iter()
            .filter(|i| i.enabled && i.suite_key != s.suite_key && i.normalized_binding != "None")
        {
            for combo in i.normalized_binding.split(", ") {
                others.entry(combo).or_default().push(&i.display_name);
            }
        }
        Ok(all
            .iter()
            .filter(|i| i.suite_key == s.suite_key)
            .map(|i| {
                let mut conflict_with: Vec<_> = i
                    .normalized_binding
                    .split(", ")
                    .filter_map(|k| others.get(k))
                    .flatten()
                    .map(|v| v.to_string())
                    .collect();
                conflict_with.sort();
                conflict_with.dedup();
                ModHotkeyItem {
                    unique_id: i.unique_id.clone(),
                    component_name: i.component_name.clone(),
                    config_key: i.config_key.clone(),
                    binding: i.binding.clone(),
                    normalized_binding: i.normalized_binding.clone(),
                    label_zh: i.label_zh.clone(),
                    is_unbound: i.normalized_binding == "None",
                    conflict_with,
                }
            })
            .collect())
    }

    pub fn save_suite_note(&mut self, p: SaveSuiteNoteRequest) -> AppResult<SimpleOk> {
        self.suite(&p.suite_key)?;
        if p.note.is_empty() {
            self.db
                .0
                .execute("DELETE FROM suite_notes WHERE id=?", [p.suite_key])?;
        } else {
            self.db.put("suite_notes", &p.suite_key, &p.note)?;
        }
        ok()
    }

    pub(super) fn manifest_description(&self, s: &ModSuite) -> AppResult<String> {
        let primary = s
            .components
            .iter()
            .find(|c| c.unique_id == s.primary_unique_id)
            .ok_or_else(invalid)?;
        let manifest = jsonc::read(checked(
            self.mods(),
            &format!("{}/manifest.json", primary.rel_path),
        )?)?;
        Ok(clean(
            scanner::field(&manifest, "Description")
                .as_str()
                .unwrap_or_default(),
        ))
    }
    pub fn get_suite_guide(&mut self, p: SuiteGuideRequest) -> AppResult<SuiteGuideResponse> {
        let s = self.suite(&p.suite_key)?;
        let manifest_description = self.manifest_description(&s)?;
        let mut meta = self.cached_nexus(&s)?;
        if p.fetch_remote_summary && meta["summary"].as_str().is_none_or(|v| v.trim().is_empty()) {
            if let Some(n) = &s.nexus_mod_id {
                // 联网失败时仍展示本地指南。
                if let Ok(node) = self.network(nexus_client::summary(&self.http, n)) {
                    nexus_client::merge_metadata(&mut meta, &node);
                    self.db.put("remote", &format!("nexus:{n}"), &meta)?;
                }
            }
        }
        let nexus_summary = meta["summary"]
            .as_str()
            .map(clean)
            .filter(|v| !v.is_empty());
        let (readme_filename, readme_excerpt) = s
            .components
            .iter()
            .filter_map(|c| checked(self.mods(), &c.rel_path).ok())
            .find_map(|dir| readme(&dir))
            .unzip();
        let user_note = self
            .db
            .get("suite_notes", &p.suite_key)?
            .unwrap_or_default();
        let hotkeys = self.guide_keys(&s)?;
        let beginner_tips = tips(&s, hotkeys.len());
        let summary_zh_source = self
            .saved_summary(&s.suite_key)?
            .map(|x| x.source)
            .or_else(|| s.summary_zh.as_ref().map(|_| "manifest_cn".into()));
        Ok(SuiteGuideResponse {
            summary_zh: s.summary_zh,
            summary_zh_source,
            suite_key: s.suite_key,
            display_name: s.display_name,
            author: s.author,
            installed_version: s.installed_version,
            manifest_description,
            nexus_summary,
            readme_filename,
            readme_excerpt,
            user_note,
            beginner_tips,
            hotkeys,
        })
    }
}

fn clean(text: &str) -> String {
    text.trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>()
        .trim()
        .to_owned()
}

fn readme(dir: &Path) -> Option<(String, String)> {
    let names = [
        "readme.md",
        "readme.txt",
        "说明.txt",
        "使用说明.txt",
        "必看.txt",
    ];
    let (_, _, p) = files(dir, 2)
        .filter_map(|p| {
            let rank = names
                .iter()
                .position(|n| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n)))?;
            Some((p.components().count(), rank, p))
        })
        .min()?;
    let mut bytes = vec![];
    fs::File::open(&p)
        .ok()?
        .take(16384)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(s) => clean(s),
        Err(e) if e.error_len().is_none() => clean(&String::from_utf8_lossy(&bytes)),
        Err(_) => clean(&encoding_rs::GBK.decode(&bytes).0),
    };
    Some((txt(p.file_name()?), text.chars().take(4000).collect()))
}

fn tips(s: &ModSuite, n: usize) -> Vec<String> {
    let mut tips = vec![];
    if pack(s, "AlternativeTextures") {
        tips.push(
            "AT 贴图包：在木匠罗宾处购买「油漆桶」，对准建筑或家具右键切换外观，多套可共存".into(),
        );
    } else if pack(s, "FashionSense") {
        tips.push(
            "Fashion Sense 穿搭包：在皮埃尔杂货店购买「手镜 (Hand Mirror)」，随时换发型或服装"
                .into(),
        );
    } else if pack(s, "Portraiture")
        || s.primary_unique_id
            .eq_ignore_ascii_case("Platonymous.Portraiture")
    {
        tips.push(
            "Portraiture 高清立绘框架：与 NPC 对话时默认按 P 键循环切换不同画风文件夹".into(),
        );
    } else if pack(s, "FarmTypeManager") {
        tips.push(
            "FTM 生成包：依赖 Farm Type Manager，可在地图上自动生成觅食物、矿石或怪物".into(),
        );
    } else if pack(s, "ContentPatcher") {
        tips.push(
            if n == 0 {
                "Content Patcher 内容/美化包：启用后自动生效，无需手按快捷键"
            } else {
                "Content Patcher 内容/美化包：请同时启用 Content Patcher"
            }
            .into(),
        );
    }
    if n > 0 {
        tips.push(format!(
            "已自动识别到 {n} 个快捷键（详见上方键盘帽），可在「模组配置」页直接修改按键"
        ));
    }
    if s.components.iter().any(|c| c.has_config) {
        tips.push("支持在「模组配置」页直接修改 config.json，无需进游戏打开 GMCM".into());
    }
    if s.direct_cn_risk {
        tips.push("检测到直改汉化风险，更新本体前建议先为 content.json 等文件保留快照".into());
    }
    if tips.is_empty() {
        tips.push("启用前请检查依赖是否齐全，修改模组后重新启动游戏。".into());
    }
    tips
}
