use super::*;
use futures_util::{stream, StreamExt};

// 批量更新与缩略图同步共用元数据客户端。按 Nexus ID 单独缓存，
// 避免 SMAPI 刷新按 UniqueID 保存的版本记录时覆盖简介。
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    cache: PathBuf,
}
impl std::ops::Deref for Client {
    type Target = reqwest::Client;
    fn deref(&self) -> &Self::Target {
        &self.http
    }
}
impl Client {
    pub fn new(http: reqwest::Client, root: &Path) -> Self {
        Self {
            http,
            cache: root.join("manager.db"),
        }
    }
    pub(super) fn cache_metadata(&self, rows: &HashMap<String, Value>) -> AppResult<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let db = db::Db(rusqlite::Connection::open_with_flags(
            &self.cache,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?);
        db.transaction(|| {
            for (n, row) in rows {
                let key = format!("nexus:{n}");
                let mut info = db
                    .get::<Value>("remote", &key)?
                    .unwrap_or_else(|| json!({}));
                merge_metadata(&mut info, row);
                db.put("remote", &key, &info)?;
            }
            Ok(())
        })
    }
}

pub(super) fn merge_metadata(info: &mut Value, row: &Value) {
    for field in [
        "modId",
        "name",
        "summary",
        "version",
        "updatedAt",
        "endorsements",
        "thumbnailUrl",
        "pictureUrl",
    ] {
        let v = &row[field];
        if !v.is_null() && !v.as_str().is_some_and(|s| s.trim().is_empty()) {
            info[field] = v.clone();
        }
    }
    if let Some(files) = row["files"].as_array() {
        info["changelog_note"] = json!(changelog::latest_note(files));
    }
    if row["translation_file"].is_object() {
        info["translation_file"] = row["translation_file"].clone();
    }
}
pub(super) fn files_query(n: &str) -> AppResult<String> {
    numeric(n)?;
    Ok(format!(
        r#"modFiles(gameId:"1303",modId:"{n}"){{fileId name version category date changelogText description}}"#
    ))
}
pub(super) fn file_rows(v: &Value) -> Option<&Vec<Value>> {
    v.as_array().or_else(|| v["nodes"].as_array())
}
pub async fn summary(http: &reqwest::Client, n: &str) -> AppResult<Value> {
    // 指南与本地 IPC 共用串行调度器，离线时应尽快返回本地内容。
    let query = by_id(n, "modId summary pictureUrl thumbnailUrl")?;
    let data = tokio::time::timeout(std::time::Duration::from_secs(8), graphql(http, query))
        .await
        .map_err(|_| network("Nexus 简介读取超时"))??;
    let node = &data["mods"]["nodes"][0];
    if !node.is_object() {
        return Err(network("Nexus 未返回该模组"));
    }
    Ok(node.clone())
}
pub fn chinese(s: &str) -> bool {
    re!(r"(?i)chinese|汉化|中文|简中|繁中|\b(?:zh|cn|chs|cht)\b").is_match(s)
}
pub fn page(n: &str) -> String {
    format!("https://www.nexusmods.com/stardewvalley/mods/{n}")
}
pub fn direct(n: &str, f: i64) -> String {
    format!("{}?tab=files&file_id={f}&nmm=1", page(n))
}
pub fn numeric(n: &str) -> AppResult<&str> {
    if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
        Ok(n)
    } else {
        Err(invalid())
    }
}
pub fn network(msg: &str) -> AppError {
    AppError::new("NETWORK_ERROR", msg)
}
pub(super) async fn rest(
    http: &reqwest::Client,
    key: &str,
    path: &str,
    query: &[(String, String)],
) -> AppResult<Value> {
    if key.is_empty() {
        return Err(AppError::new(
            "NEXUS_KEY_REQUIRED",
            "请先配置 Nexus API Key",
        ));
    }
    let r = http
        .get(format!("https://api.nexusmods.com/v1/{path}.json"))
        .header("apikey", key)
        .query(query)
        .send_checked()
        .await?;
    if matches!(r.status().as_u16(), 401 | 403) {
        return Err(AppError::new(
            "NEXUS_DENIED",
            "请检查 Nexus 授权或重新获取链接",
        ));
    }
    Ok(r.error_for_status()?.json().await?)
}
pub async fn validate(http: &reqwest::Client, key: &str) -> AppResult<String> {
    let v = rest(http, key, "users/validate", &[]).await?;
    Ok(if v["is_premium"] == true {
        "premium"
    } else {
        "free"
    }
    .into())
}
pub async fn link(
    http: &reqwest::Client,
    key: &str,
    n: &str,
    f: i64,
    q: &[(String, String)],
) -> AppResult<String> {
    let x = rest(
        http,
        key,
        &format!(
            "games/stardewvalley/mods/{}/files/{f}/download_link",
            numeric(n)?
        ),
        q,
    )
    .await?;
    x[0]["URI"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| network("缺少下载链接"))
}
pub(super) async fn graphql(http: &reqwest::Client, q: String) -> AppResult<Value> {
    let mut v: Value = http
        .post("https://api.nexusmods.com/v2/graphql")
        .json(&json!({"query":format!("query {{ {q} }}")}))
        .send_checked()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if !v["data"].is_object() {
        return Err(network("Nexus GraphQL 未返回数据"));
    }
    Ok(v["data"].take())
}
pub(super) fn by_id(n: &str, fields: &str) -> AppResult<String> {
    numeric(n)?;
    Ok(format!(
        r#"mods(filter:{{gameId:[{{value:"1303",op:EQUALS}}],modId:[{{value:"{n}",op:EQUALS}}]}}){{totalCount nodes{{{fields}}}}}"#
    ))
}
pub(super) fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok())
}
pub fn thumb(v: &Value) -> Option<String> {
    v["thumbnailUrl"]
        .as_str()
        .or_else(|| v["pictureUrl"].as_str())
        .filter(|s| s.starts_with("https://"))
        .map(String::from)
}
impl Engine {
    pub(super) fn fetch_metadata(
        &self,
        ids: Vec<String>,
        files: bool,
    ) -> AppResult<HashMap<String, Value>> {
        let (rows, errors) = self.network(metadata_partial(&self.http, ids, files))?;
        self.http.cache_metadata(&rows)?;
        if let Some(error) = errors.into_iter().next() {
            return Err(error);
        }
        Ok(rows)
    }
}
#[cfg(test)]
pub async fn metadata(
    http: &Client,
    ids: Vec<String>,
    files: bool,
) -> AppResult<HashMap<String, Value>> {
    let (rows, errors) = metadata_partial(http, ids, files).await?;
    http.cache_metadata(&rows)?;
    if let Some(error) = errors.into_iter().next() {
        return Err(error);
    }
    Ok(rows)
}
pub(super) async fn metadata_partial(
    http: &Client,
    mut ids: Vec<String>,
    files: bool,
) -> AppResult<(HashMap<String, Value>, Vec<AppError>)> {
    ids.sort();
    ids.dedup();
    let chunks = stream::iter(
        ids.chunks(20)
            .map(|batch| metadata_chunk(http, batch, files)),
    )
    .buffer_unordered(4)
    .collect::<Vec<_>>()
    .await;
    let mut rows = HashMap::new();
    let mut errors = vec![];
    for chunk in chunks {
        match chunk {
            Ok(data) => rows.extend(data),
            Err(e) => errors.push(e),
        }
    }
    Ok((rows, errors))
}
pub(super) fn newest_file<'a>(rows: &'a [Value], installed: Option<&str>) -> Option<&'a Value> {
    rows.iter()
        .filter(|x| {
            changelog::relevant(x)
                && int(&x["fileId"]).is_some()
                && x["version"].as_str().is_some_and(|v| {
                    v.trim()
                        .trim_start_matches(['v', 'V'])
                        .starts_with(|c: char| c.is_ascii_digit())
                        && installed.is_none_or(|old| deps::newer(v, old))
                })
        })
        .max_by(|a, b| {
            let (x, y) = (
                a["version"].as_str().unwrap_or_default(),
                b["version"].as_str().unwrap_or_default(),
            );
            deps::newer(x, y)
                .cmp(&deps::newer(y, x))
                .then_with(|| int(&a["fileId"]).cmp(&int(&b["fileId"])))
        })
}
/// 汉化配对文件挑选：先按 MAIN/UPDATE 数字版本查找，找不到则回落到最新的未删除文件
pub(super) fn newest_translation_file(rows: &[Value]) -> Option<&Value> {
    if let Some(hit) = newest_file(rows, None) {
        return Some(hit);
    }
    rows.iter()
        .filter(|x| {
            int(&x["fileId"]).is_some_and(|id| id > 0)
                && !matches!(
                    x["category"].as_str(),
                    Some("REMOVED" | "DELETED" | "HIDDEN")
                )
        })
        .max_by(|a, b| {
            let rank = |v: &Value| match v["category"].as_str().unwrap_or_default() {
                "MAIN" => 4,
                "UPDATE" => 3,
                "OPTIONAL" => 2,
                "MISCELLANEOUS" => 1,
                _ => 0,
            };
            rank(a)
                .cmp(&rank(b))
                .then_with(|| int(&a["date"]).cmp(&int(&b["date"])))
                .then_with(|| int(&a["fileId"]).cmp(&int(&b["fileId"])))
        })
}
async fn metadata_chunk(
    http: &reqwest::Client,
    batch: &[String],
    files: bool,
) -> AppResult<HashMap<String, Value>> {
    let mut q = String::new();
    for n in batch {
        const FIELDS: &str =
            "modId name version updatedAt endorsements thumbnailUrl pictureUrl summary";
        q.push_str(&format!(" m{n}: {}", by_id(n, FIELDS)?));
        if files {
            q.push_str(&format!(" f{n}: {}", files_query(n)?))
        }
    }
    let v = graphql(http, q).await?;
    let mut out = HashMap::new();
    for n in batch {
        let mut m = v[format!("m{n}")]["nodes"][0].clone();
        if m.is_null() {
            continue;
        }
        let f = &v[format!("f{n}")];
        if let Some(rows) = file_rows(f) {
            // 不保留历史归档、可选包等无关文件的长篇日志。
            let active: Vec<_> = rows
                .iter()
                .filter(|f| changelog::relevant(f))
                .cloned()
                .collect();
            if let Some(file) = newest_file(&active, None) {
                m["file"] = file.clone();
            }
            if let Some(tr_file) = newest_translation_file(rows) {
                m["translation_file"] = tr_file.clone();
            }
            m["files"] = Value::Array(active);
        }
        out.insert(n.clone(), m);
    }
    Ok(out)
}
pub fn fill(t: &mut TranslationPairing, v: &Value) {
    // 优先使用 MAIN/UPDATE 主文件；缺失时回落到 newest_translation_file 挑出的最新未删除文件
    let file = if v["file"].is_object() {
        &v["file"]
    } else if v["translation_file"].is_object() {
        &v["translation_file"]
    } else {
        &Value::Null
    };
    t.latest_version = file["version"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| v["version"].as_str())
        .map(String::from);
    t.latest_file_id = int(&file["fileId"]);
    t.latest_file_name = file["name"].as_str().map(String::from);
    t.endorsements = int(&v["endorsements"]).unwrap_or_default();
    t.updated_at = v["updatedAt"].as_str().map(String::from);
}
/// 绑定 Nexus 汉化配对时，若未显式确认且从未通过安装写入过 `installed_file_id`，
/// 不应把 Nexus 模组页版本误当作本地已装版本（应留空交由 `infer_version` 按文件版本统一口径）。
pub(super) fn sanitize_pairing_installed_version(
    t: &mut TranslationPairing,
    v: &Value,
    confirm_installed_version: bool,
) {
    if confirm_installed_version || t.installed_file_id.is_some() {
        return;
    }
    let page_ver = v["version"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let (Some(installed), Some(page)) = (t.installed_version.as_deref(), page_ver) {
        if installed.trim().eq_ignore_ascii_case(page) {
            t.installed_version = None;
        }
    }
}
const PAIRING_FIELDS: &str = "modId name version updatedAt endorsements author summary status";

fn without_tags(title: &str) -> &str {
    re!(r"^(?:[\[(][A-Za-z0-9#+\- ]{1,8}[\])]\s*)+")
        .find(title)
        .map(|m| title[m.end()..].trim())
        .filter(|name| !name.is_empty())
        .unwrap_or(title.trim())
}

fn search_name(title: &str) -> &str {
    let name = without_tags(title);
    let short = name.split_once(" - ").map_or(name, |(base, _)| base);
    let clean = re!(r"(?:\s*(?:\([^()]*\)|（[^（）]*）))+$")
        .find(short)
        .map_or(short, |m| &short[..m.start()])
        .trim();
    if clean.chars().count() >= 5 {
        clean
    } else {
        name
    }
}

fn obsolete(title: &str) -> bool {
    re!(r"(?i)(?:^|[^a-z0-9])(?:deleted|outdated|obsolete|discontinued|deprecated)(?:[^a-z0-9]|$)|已删除|已废弃|停更")
        .is_match(title)
}

fn published(row: &Value) -> bool {
    row["status"]
        .as_str()
        .is_none_or(|s| s.trim().is_empty() || s.trim().eq_ignore_ascii_case("published"))
}

fn discovery_query(s: &ModSuite) -> AppResult<String> {
    let name = search_name(&s.display_name);
    let mut q = String::new();
    for (i, w) in ["Chinese", "汉化", "中文", "CN"].iter().enumerate() {
        q.push_str(&format!(r#" s{i}: mods(filter:{{gameDomainName:[{{value:"stardewvalley",op:EQUALS}}],name:[{{value:{},op:WILDCARD}},{{value:"{w}",op:WILDCARD}}]}},sort:[{{endorsements:{{direction:DESC}}}}],count:8){{nodes{{{PAIRING_FIELDS}}}}}"#,json!(name)))
    }
    if let Some(n) = &s.nexus_mod_id {
        q.push_str(" reverse: ");
        q.push_str(&by_id(
            n,
            "name modRequirements{modsRequiringThisMod(count:100){nodes{modId modName notes}}}",
        )?)
    }
    Ok(q)
}

fn pairing(row: &Value) -> Option<PairingCandidate> {
    let n = int(&row["modId"])?.to_string();
    let title = row["name"].as_str()?;
    if obsolete(title) || !published(row) {
        return None;
    }
    let field = |k: &str| {
        row[k]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
    };
    Some(PairingCandidate {
        source_type: "nexus".into(),
        url: page(&n),
        source_id: n,
        translation_kind: "nexus_overlay".into(),
        name: title.into(),
        version: field("version"),
        author: field("author").unwrap_or_default(),
        summary: field("summary").unwrap_or_default(),
        endorsements: int(&row["endorsements"]).unwrap_or_default(),
        updated_at: field("updatedAt"),
        ..Default::default()
    })
}

fn normalized_title(title: &str) -> String {
    let title = title.to_ascii_lowercase();
    let words = re!(r"[^a-z0-9]+").replace_all(&title, " ");
    let words = re!(r"\b(?:chinese|translation|cn|zh|v?\d+)\b").replace_all(&words, " ");
    format!(
        " {} ",
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

fn different_edition(base: &str, title: &str) -> bool {
    let base = normalized_title(base);
    let title = normalized_title(title);
    [
        " mobile phone ",
        " sweet edition ",
        " nsfw ",
        " addon ",
        " add on ",
        " patch ",
        " portrait ",
        " portraits ",
        " sprite ",
        " sprites ",
        " east scarp ",
        " ridgeside ",
        " sve ",
        " stardew valley expanded ",
        " sunberry ",
        " compendium ",
        " recolor ",
        " furniture ",
        " dialogue ",
        " for ",
    ]
    .iter()
    .any(|term| title.contains(term) && !base.contains(term))
}

fn updated(c: &PairingCandidate) -> Option<chrono::DateTime<chrono::Utc>> {
    c.updated_at.as_deref()?.parse().ok()
}

fn major_minor(version: &str) -> Option<(u64, u64)> {
    let mut parts = version.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

// 每轮固定同一时钟和最新候选，便于复现新鲜度边界，孤立的老包不扣分。
struct Ranking {
    now: chrono::DateTime<chrono::Utc>,
    newest: Option<chrono::DateTime<chrono::Utc>>,
}

impl Ranking {
    fn score_candidate(&self, suite: &ModSuite, c: &mut PairingCandidate, is_reverse: bool) {
        let mut reasons = vec![if is_reverse {
            "反向依赖"
        } else {
            "名称搜索"
        }];
        let mut score = if is_reverse { 0.77 } else { 0.745 };
        let installed = suite
            .installed_version
            .trim()
            .trim_start_matches(['v', 'V']);
        let version = c
            .version
            .as_deref()
            .unwrap_or_default()
            .trim()
            .trim_start_matches(['v', 'V']);
        if !installed.is_empty() && installed == version {
            score += 0.10;
            reasons.push("版本一致");
        } else if major_minor(installed).is_some_and(|v| Some(v) == major_minor(version)) {
            score += 0.045;
            reasons.push("主次版本一致");
        }
        if let Some(date) = updated(c) {
            score += match (self.now - date).num_days() {
                ..=180 => {
                    reasons.push("近期更新");
                    0.045
                }
                181..=365 => 0.025,
                366..=730 => 0.01,
                913.. if self.newest.is_some_and(|latest| date < latest) => -0.04,
                _ => 0.0,
            };
        }
        score += (c.endorsements.max(0) as f64).ln_1p().min(10.0) * 0.002;
        let text = format!("{} {}", c.name, c.summary);
        let machine = re!(r"(?i)machine|机翻|ai\s*翻|gemini\s*(?:翻译|机翻)|gpt|deepl|未校对")
            .is_match(&text);
        if machine {
            // 为机翻和异版分别保留低分段，避免历史赞数或版本号盖过适用性。
            score = 0.70 + (score - 0.70) * 0.10;
            reasons.push("机翻或未校对");
        } else {
            if re!(r"人工|精校|校对|润色").is_match(&text) {
                score += 0.035;
                reasons.push("人工校译");
            } else if re!(r"完整|完全汉化|全汉化").is_match(&text) {
                score += 0.012;
                reasons.push("完整汉化");
            }
            if re!(r"(?i)授权|\bauthorized\b").is_match(&text) {
                score += 0.02;
                reasons.push("授权");
            }
        }
        if different_edition(&suite.display_name, &c.name) {
            score = (score - 0.30).clamp(0.50, 0.69);
            reasons.truncate(1);
            reasons.push("疑似子扩展或异版");
        }
        c.confidence = score.clamp(0.50, 0.99);
        c.match_reason = reasons.join(" · ");
    }
}

fn candidate_order(a: &PairingCandidate, b: &PairingCandidate) -> std::cmp::Ordering {
    b.confidence
        .total_cmp(&a.confidence)
        .then_with(|| updated(b).cmp(&updated(a)))
        .then_with(|| b.endorsements.cmp(&a.endorsements))
}

pub(super) async fn discover(
    http: &reqwest::Client,
    s: &ModSuite,
) -> AppResult<Vec<PairingCandidate>> {
    discover_with(s, async |q| graphql(http, q).await).await
}

async fn discover_with(
    s: &ModSuite,
    query: impl AsyncFn(String) -> AppResult<Value>,
) -> AppResult<Vec<PairingCandidate>> {
    let data = query(discovery_query(s)?).await?;
    let mut found = BTreeMap::new();
    for key in ["s0", "s1", "s2", "s3"] {
        for row in data[key]["nodes"].as_array().into_iter().flatten() {
            let Some(n) = int(&row["modId"]).map(|id| id.to_string()) else {
                continue;
            };
            if s.nexus_mod_id.as_ref() != Some(&n) && row["name"].as_str().is_some_and(chinese) {
                found.insert(n, row);
            }
        }
    }

    let base = &data["reverse"]["nodes"][0];
    let rows = &base["modRequirements"]["modsRequiringThisMod"]["nodes"];
    let mut reverse = HashSet::new();
    let mut pending = vec![];
    for row in rows.as_array().into_iter().flatten() {
        let Some(n) = int(&row["modId"]).map(|id| id.to_string()) else {
            continue;
        };
        let title = row["modName"].as_str().unwrap_or_default();
        let notes = row["notes"].as_str().unwrap_or_default();
        if obsolete(title) {
            found.remove(&n);
            continue;
        }
        if s.nexus_mod_id.as_ref() == Some(&n)
            || !(found.contains_key(&n) || chinese(title) || chinese(notes))
            || !reverse.insert(n.clone())
        {
            continue;
        }
        if found.get(&n).is_some_and(|row| {
            ["version", "updatedAt"]
                .iter()
                .all(|k| row[k].as_str().is_some_and(|v| !v.trim().is_empty()))
                && int(&row["endorsements"]).is_some()
        }) {
            continue;
        }
        found.remove(&n);
        if pending.len() < 25 {
            pending.push(n);
        }
    }

    // 反向依赖仅给出名称，详情不存在或已下架时不回退到旧名称。
    let details;
    if !pending.is_empty() {
        let mut q = String::new();
        for n in &pending {
            q.push_str(&format!(" m{n}: {}", by_id(n, PAIRING_FIELDS)?));
        }
        details = query(q).await?;
        for n in pending {
            let row = &details[format!("m{n}")]["nodes"][0];
            if int(&row["modId"]).is_some_and(|id| id.to_string() == n) {
                found.insert(n, row);
            }
        }
    }
    let mut candidates = found.into_values().filter_map(pairing).collect::<Vec<_>>();
    let ranking = Ranking {
        now: chrono::Utc::now(),
        newest: candidates.iter().filter_map(updated).max(),
    };
    // 本地简称可能省略官方副标题，只有同一 Nexus ID 且主标题一致时才补回。
    let mut suite = std::borrow::Cow::Borrowed(s);
    if let Some(full) = base["name"].as_str() {
        if search_name(full).eq_ignore_ascii_case(without_tags(&s.display_name))
            && full != s.display_name
        {
            suite.to_mut().display_name = full.into();
        }
    }
    for c in &mut candidates {
        ranking.score_candidate(&suite, c, reverse.contains(&c.source_id));
    }
    candidates.sort_by(candidate_order);
    Ok(candidates)
}

fn batch_targets(suites: &[ModSuite], p: &BatchDiscoverRequest) -> Vec<(String, String)> {
    let mut targets: Vec<_> = suites
        .iter()
        .filter(|s| {
            if s.is_builtin {
                return false;
            }
            if p.suite_keys
                .as_ref()
                .is_some_and(|keys| !keys.contains(&s.suite_key))
            {
                return false;
            }
            if !p.only_unpaired_overlay {
                return true;
            }
            s.translation_pairings.is_empty()
                && s.localization_mode != "standalone_translation_mod"
                && (s.localization_mode == "overlay_translation"
                    || matches!(s.localization_mode.as_str(), "untranslated" | "none")
                        && (s.nexus_mod_id.is_some()
                            || s.components.iter().any(|c| c.has_i18n_default))
                    || s.missing_zh_keys > 0
                    || s.changed_en_keys > 0)
        })
        .collect();
    targets.sort_by_key(|s| {
        (
            std::cmp::Reverse(s.missing_zh_keys + s.changed_en_keys),
            match s.localization_mode.as_str() {
                "overlay_translation" => 0,
                "untranslated" | "none" => 1,
                _ => 2,
            },
            &s.display_name,
        )
    });
    targets
        .into_iter()
        .take(p.limit as usize)
        .map(|s| (s.suite_key.clone(), s.display_name.clone()))
        .collect()
}
impl Engine {
    pub fn list_pairings(&self) -> AppResult<Vec<TranslationPairing>> {
        self.db.all("translation_pairings")
    }
    pub fn discover_pairings(&mut self, p: SuiteKeyPayload) -> AppResult<DiscoverPairingsResponse> {
        let s = self.suite(&p.suite_key)?;
        if s.is_builtin {
            return Ok(DiscoverPairingsResponse {
                suite_key: p.suite_key,
                candidates: vec![],
            });
        }
        let mut candidates = vec![];
        for t in &self.lib()?.suites {
            if t.localization_mode == "standalone_translation_mod"
                && t.components.iter().flat_map(|c| &c.dependencies).any(|d| {
                    !d.is_content_pack_for
                        && s.components
                            .iter()
                            .any(|c| c.unique_id.eq_ignore_ascii_case(&d.unique_id))
                })
            {
                candidates.push(PairingCandidate {
                    source_type: if t.nexus_mod_id.is_some() {
                        "nexus"
                    } else {
                        "custom"
                    }
                    .into(),
                    source_id: t
                        .nexus_mod_id
                        .clone()
                        .unwrap_or_else(|| t.primary_unique_id.clone()),
                    translation_kind: "standalone_mod".into(),
                    name: t.display_name.clone(),
                    author: t.author.clone(),
                    version: Some(t.installed_version.clone()),
                    url: t.base_url.clone().unwrap_or_default(),
                    match_reason: "本地依赖".into(),
                    confidence: 1.0,
                    ..Default::default()
                })
            }
        }
        match self.network(discover(&self.http, &s)) {
            Ok(v) => candidates.extend(v),
            Err(e) if candidates.is_empty() => return Err(e),
            _ => {}
        }
        candidates.sort_by(candidate_order);
        Ok(DiscoverPairingsResponse {
            suite_key: p.suite_key,
            candidates,
        })
    }
    pub fn discover_pairings_batch(
        &mut self,
        p: BatchDiscoverRequest,
    ) -> AppResult<BatchDiscoverResponse> {
        self.discover_batch_with(p, Self::discover_pairings)
    }
    pub(super) fn discover_batch_with(
        &mut self,
        p: BatchDiscoverRequest,
        mut discover: impl FnMut(&mut Self, SuiteKeyPayload) -> AppResult<DiscoverPairingsResponse>,
    ) -> AppResult<BatchDiscoverResponse> {
        let targets = batch_targets(&self.lib()?.suites, &p);
        let n = targets.len();
        let mut r = BatchDiscoverResponse {
            job_id: id(),
            ..Default::default()
        };
        for (suite_key, display_name) in targets {
            let (cs, error) = match discover(
                self,
                SuiteKeyPayload {
                    suite_key: suite_key.clone(),
                },
            ) {
                Ok(resp) => (resp.candidates, None),
                Err(e) => (
                    vec![],
                    Some(json!({"suite_key":suite_key,"error":e.error,"message":e.message})),
                ),
            };
            r.processed += 1;
            r.discovered += !cs.is_empty() as u64;
            self.emit(
                "discover_progress",
                &r.job_id,
                r.processed as _,
                n,
                &display_name,
                error,
            );
            r.items.push(BatchDiscoverItem {
                suite_key,
                display_name,
                candidates_count: cs.len() as _,
                top_candidate: cs.into_iter().next(),
            })
        }
        Ok(r)
    }
    pub(super) fn upsert(
        &self,
        mut t: TranslationPairing,
    ) -> AppResult<(TranslationPairing, bool)> {
        if t.source_type == "nexus" {
            numeric(&t.source_id)?;
        }
        let ps = self.list_pairings()?;
        let existing = ps.iter().find(|x| {
            x.suite_key == t.suite_key
                && x.source_type == t.source_type
                && x.source_id == t.source_id
        });
        t.id = existing
            .map(|p| p.id)
            .unwrap_or_else(|| ps.iter().map(|p| p.id).max().unwrap_or(0) + 1);
        self.db.put("translation_pairings", &t.id.to_string(), &t)?;
        Ok((t, existing.is_some()))
    }
    pub fn save_pairing(&mut self, p: SavePairingRequest) -> AppResult<TranslationPairing> {
        self.suite(&p.suite_key)?;
        let existing = self.list_pairings()?.into_iter().find(|x| {
            x.suite_key == p.suite_key
                && x.source_type == p.source_type
                && x.source_id == p.source_id
        });
        let mut t = TranslationPairing {
            suite_key: p.suite_key,
            translation_kind: p.translation_kind,
            source_type: p.source_type,
            source_id: p.source_id,
            translation_unique_id: p.translation_unique_id,
            translation_name: p.translation_name,
            translation_url: p.translation_url,
            installed_version: p.installed_version,
            installed_file_id: p
                .installed_file_id
                .or_else(|| existing.as_ref().and_then(|x| x.installed_file_id)),
            notes: p.notes.unwrap_or_default(),
            verified_by_user: true,
            ..Default::default()
        };
        if t.source_type == "nexus" {
            let m = self.fetch_metadata(vec![t.source_id.clone()], true)?;
            if let Some(v) = m.get(&t.source_id) {
                fill(&mut t, v);
                sanitize_pairing_installed_version(&mut t, v, p.confirm_installed_version);
            }
        }
        if t.source_type == "github" {
            let r = self.network(github_client::release(
                &self.http,
                &self.cfg.github_token,
                &t.source_id,
            ))?;
            t.latest_version = Some(r.0);
            t.latest_file_name = r.1.and_then(|x| x.rsplit('/').next().map(String::from))
        }
        let suite = self.suite(&t.suite_key)?;
        catalog::infer_version(&mut t, &suite);
        self.invalidate_library();
        Ok(self.upsert(t)?.0)
    }
    pub fn delete_pairing(&mut self, p: PairingIdPayload) -> AppResult<SimpleOk> {
        self.invalidate_library();
        self.db
            .del("translation_pairings", &p.pairing_id.to_string())
    }
    pub fn export_pairings(&self) -> AppResult<String> {
        Ok(serde_json::to_string_pretty(&self.list_pairings()?)?)
    }
    pub fn import_pairings(
        &mut self,
        p: ImportPairingsRequest,
    ) -> AppResult<ImportPairingsResponse> {
        let mut ps: Vec<TranslationPairing> = serde_json::from_str(&p.json_content)?;
        for t in &mut ps {
            if let Ok(s) = self.suite(&t.suite_key) {
                catalog::infer_version(t, &s);
            }
        }
        self.invalidate_library();
        self.db.transaction(|| {
            let mut r = ImportPairingsResponse::default();
            for t in ps {
                if self.upsert(t)?.1 {
                    r.updated += 1
                } else {
                    r.imported += 1
                }
            }
            Ok(r)
        })
    }
}

#[cfg(test)]
mod pairing_tests {
    use super::*;

    fn suite(name: &str, mode: &str) -> ModSuite {
        ModSuite {
            suite_key: name.into(),
            display_name: name.into(),
            localization_mode: mode.into(),
            installed_version: "v1.50.0".into(),
            ..Default::default()
        }
    }

    #[test]
    fn batch_prioritizes_gaps_before_limiting_unpaired_suites() {
        let mut haley = suite("Haley Ever After", "builtin_i18n");
        haley.missing_zh_keys = 1383;
        let mut changed = suite("Changed", "builtin_zh");
        changed.changed_en_keys = 3;
        let mut caroline = suite("Caroline", "untranslated");
        caroline.nexus_mod_id = Some("16220".into());
        let mut legacy = suite("B", "none");
        legacy.nexus_mod_id = Some("123".into());
        let mut local = suite("A", "untranslated");
        local.components.push(ModComponent {
            has_i18n_default: true,
            ..Default::default()
        });
        let mut paired = suite("Paired", "overlay_translation");
        paired.translation_pairings.push(Default::default());
        let mut standalone = suite("Standalone", "standalone_translation_mod");
        standalone.missing_zh_keys = 2000;
        let all = [
            caroline,
            paired,
            standalone,
            local,
            legacy,
            suite("Z", "overlay_translation"),
            suite("No data", "untranslated"),
            suite("Complete", "builtin_i18n"),
            changed,
            haley,
        ];
        let mut p = BatchDiscoverRequest {
            only_unpaired_overlay: true,
            limit: 20,
            ..Default::default()
        };
        let keys = |p: &BatchDiscoverRequest| {
            batch_targets(&all, p)
                .into_iter()
                .map(|x| x.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(&p),
            ["Haley Ever After", "Changed", "Z", "A", "B", "Caroline"]
        );
        p.limit = 1;
        assert_eq!(keys(&p), ["Haley Ever After"]);
        p.suite_keys = Some(vec!["Caroline".into()]);
        assert_eq!(keys(&p), ["Caroline"]);
    }

    #[test]
    fn discovery_cleans_suffixes_and_checks_publication() -> AppResult<()> {
        assert_eq!(search_name("Example (1.6)（新版）"), "Example");
        assert_eq!(
            search_name("Haley Ever After - Marriage Dialogue Expansion"),
            "Haley Ever After"
        );
        assert_eq!(search_name("SVE (1.6)"), "SVE (1.6)");
        assert!(!obsolete("Undeleted 中文"));
        let mut s = suite("[CP] Childhood Sweetheart Caroline (Overhaul)", "none");
        s.nexus_mod_id = Some("16220".into());
        let calls = std::cell::Cell::new(0);
        let candidates = block(discover_with(&s, async |q: String| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                assert!(q.contains(r#"value:"Childhood Sweetheart Caroline""#));
                assert!(!q.contains("Overhaul"));
                return Ok(json!({
                    "s0":{"nodes":[
                        {"modId":1,"name":"A Chinese - DELETED"},
                        {"modId":2,"name":"B 中文","version":"1.0","updatedAt":"2026-01-01T00:00:00Z","endorsements":0},
                        {"modId":3,"name":"C 汉化","version":"1.0"},
                        {"modId":4,"name":"D Chinese","status":"hidden"}
                    ]},
                    "reverse":{"nodes":[{"modRequirements":{"modsRequiringThisMod":{"nodes":[
                        {"modId":"2","modName":"B 中文"},
                        {"modId":"3","modName":"C 汉化"},
                        {"modId":"5","modName":"E Chinese"},
                        {"modId":"6","modName":"F Chinese"},
                        {"modId":"7","modName":"G Chinese - Deleted"},
                        {"modId":"8","modName":"H","notes":"中文翻译"},
                        {"modId":"8","modName":"H","notes":"中文翻译"}
                    ]}}}]}
                }));
            }
            assert_eq!(q.matches("mods(filter:").count(), 4);
            assert!(
                q.contains("m3:") && q.contains("m5:") && q.contains("m6:") && q.contains("m8:")
            );
            assert!(q.contains(PAIRING_FIELDS));
            Ok(json!({
                "m3":{"nodes":[{"modId":3,"name":"C 汉化","status":"published","version":"1.50.0",
                    "updatedAt":"2026-12-01T00:00:00Z","endorsements":42,"author":"Ada","summary":"授权精校"}]},
                "m5":{"nodes":[]},
                "m6":{"nodes":[{"modId":6,"name":"F Chinese","status":"unpublished"}]},
                "m8":{"nodes":[{"modId":8,"name":"H","version":"1.2","status":""}]}
            }))
        }))?;
        assert_eq!(calls.get(), 2);
        assert_eq!(candidates.len(), 3);
        assert!(candidates
            .iter()
            .all(|c| c.match_reason.contains("反向依赖")));
        let c = &candidates[0];
        assert_eq!(c.source_id, "3");
        assert_eq!(c.version.as_deref(), Some("1.50.0"));
        assert_eq!(c.updated_at.as_deref(), Some("2026-12-01T00:00:00Z"));
        assert_eq!(c.endorsements, 42);
        assert_eq!(c.author, "Ada");
        assert_eq!(c.summary, "授权精校");
        Ok(())
    }

    #[test]
    fn reverse_lookup_is_one_bounded_batch() -> AppResult<()> {
        let mut s = suite("Example", "none");
        s.nexus_mod_id = Some("100".into());
        let calls = std::cell::Cell::new(0);
        let candidates = block(discover_with(&s, async |q: String| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                let rows = (1..=30)
                    .map(|i| json!({"modId":i, "modName":"Chinese"}))
                    .collect::<Vec<_>>();
                return Ok(
                    json!({"reverse":{"nodes":[{"modRequirements":{"modsRequiringThisMod":{"nodes":rows}}}]}}),
                );
            }
            assert_eq!(q.matches("mods(filter:").count(), 25);
            Ok(json!({}))
        }))?;
        assert_eq!(calls.get(), 2);
        assert!(candidates.is_empty());
        Ok(())
    }

    fn ranking() -> Ranking {
        Ranking {
            now: "2026-12-15T00:00:00Z".parse().unwrap(),
            newest: Some("2026-12-01T00:00:00Z".parse().unwrap()),
        }
    }

    #[test]
    fn freshness_bands_and_ties_use_update_time_then_endorsements() {
        let s = suite("Example", "none");
        let rank = ranking();
        let at_age = |days| {
            let mut c = PairingCandidate {
                updated_at: Some((rank.now - chrono::Duration::days(days)).to_rfc3339()),
                ..Default::default()
            };
            rank.score_candidate(&s, &mut c, false);
            c
        };
        for (end, next) in [(180, 181), (365, 366), (730, 731), (912, 913)] {
            assert!(at_age(end).confidence > at_age(next).confidence);
        }
        let mut only_old = at_age(1500);
        Ranking {
            newest: updated(&only_old),
            ..rank
        }
        .score_candidate(&s, &mut only_old, false);
        assert_eq!(only_old.confidence, at_age(912).confidence);

        let recent = at_age(20);
        let mut popular = at_age(21);
        popular.endorsements = 200;
        assert!(candidate_order(&recent, &popular).is_lt());
        popular.updated_at.clone_from(&recent.updated_at);
        assert!(candidate_order(&popular, &recent).is_lt());
    }

    #[test]
    fn expansions_never_outrank_base_translations() {
        for (base, extra) in [
            ("Ridgeside Village", "for Mobile Phone"),
            ("Seasonal Cute Characters", "East Scarp"),
            ("Haley Ever After", "Sweet Edition"),
            ("Childhood Sweetheart Caroline", "NSFW Add-on"),
            ("Example", "for SVE"),
            ("Example", "Portraits"),
        ] {
            let s = suite(base, "none");
            let mut child = PairingCandidate {
                name: format!("{base} {extra}-Chinese translation"),
                endorsements: 100_000,
                version: Some("V1.50.0".into()),
                updated_at: Some("2026-12-01T00:00:00Z".into()),
                summary: "授权人工精校".into(),
                ..Default::default()
            };
            let mut main = PairingCandidate {
                name: format!("{base} 中文"),
                ..Default::default()
            };
            ranking().score_candidate(&s, &mut child, true);
            ranking().score_candidate(&s, &mut main, false);
            assert!(child.confidence < 0.70 && main.confidence >= 0.70, "{base}");
            assert!(candidate_order(&main, &child).is_lt());
            assert!(!different_edition(&format!("{base} {extra}"), &child.name));
        }
    }

    #[test]
    fn gemini_direct_translations_rank_below_human_edits() {
        let s = suite("Haley Ever After", "builtin_i18n");
        let mut human = PairingCandidate {
            name: "Haley Ever After Chinese".into(),
            summary: "人工精校".into(),
            ..Default::default()
        };
        ranking().score_candidate(&s, &mut human, false);
        for summary in ["全部文本使用gemini翻译", "使用 Gemini 翻译", "GEMINI 机翻"] {
            let mut machine = PairingCandidate {
                name: human.name.clone(),
                version: Some("1.50.0".into()),
                updated_at: Some("2026-12-01T00:00:00Z".into()),
                endorsements: 20_000,
                summary: summary.into(),
                ..Default::default()
            };
            ranking().score_candidate(&s, &mut machine, true);
            assert!(machine.match_reason.contains("机翻"), "{summary}");
            assert!(candidate_order(&human, &machine).is_lt(), "{summary}");
        }
    }

    #[test]
    fn current_precise_human_translation_beats_popular_old_and_machine_versions() {
        let s = suite("Haley Ever After", "none");
        let mut candidates = [
            ("1.21.0", "2024-01-01", 50_000, "旧版"),
            ("1.50.0", "2026-12-01", 20_000, "AI翻译 未校对"),
            ("V1.50.0", "2026-11-01", 15, "授权人工精校"),
            ("1.50.1", "2026-11-01", 15, "授权人工精校"),
        ]
        .map(|(v, date, endorsements, summary)| {
            let mut c = PairingCandidate {
                name: "Haley Ever After Chinese".into(),
                version: Some(v.into()),
                updated_at: Some(format!("{date}T00:00:00Z")),
                endorsements,
                summary: summary.into(),
                ..Default::default()
            };
            ranking().score_candidate(&s, &mut c, true);
            c
        });
        candidates.sort_by(candidate_order);
        assert_eq!(candidates[0].version.as_deref(), Some("V1.50.0"));
        assert_eq!(candidates[1].version.as_deref(), Some("1.50.1"));
        assert!(candidates[0].match_reason.contains("人工校译"));
        assert!(candidates[3].match_reason.contains("机翻"));
    }
}
