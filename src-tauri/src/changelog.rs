use super::*;
use nexus_client::{file_rows, int};

pub(super) fn clean(text: &str) -> Vec<String> {
    let text = re!(
        r"(?i)<(?:br\s*/?|/?(?:li|ul|ol|p|div|h[1-6])(?:\s[^>]*)?)>|\[(?:\*|/?list(?:=[^\]]*)?)\]"
    )
    .replace_all(text, "\n");
    let text=re!(r"(?i)\[/?(?:b|i|u|s|url|size|color|font|center|quote|spoiler|img)(?:=[^\]]*)?\]|</?[a-zA-Z][^>]*>").replace_all(&text,"");
    let text = re!(r"!?\[([^\]]*)\]\([^)]+\)").replace_all(&text, "$1");
    let text = text
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace('`', "");
    text.lines().filter_map(|line|{
        let line=re!(r"^\s*(?:(?:[-*+•·#>]+|\d+[.)])\s+)+").replace(line,"");
        let line=line.trim().trim_matches('*').trim();
        if !line.chars().any(char::is_alphanumeric) ||
            re!(r"(?i)^(?:https?://\S+|installation guide|install guide|main file|download(?: here)?|see (?:the )?(?:changelog|description|mod page)|n/?a|none|no (?:description|changelog)(?: provided)?|changelog|what.s changed|更新日志|安装指南|详见说明)[.。:：]?$").is_match(line)
            || re!(r"^\d{4}[年/-]\d{1,2}[月/-]\d{1,2}日?(?:\s*\d{1,2}:\d{2}(?::\d{2})?)?$").is_match(line) {
            None
        }else{Some(line.to_owned())}
    }).collect()
}

fn file_bullets(f: &Value) -> Vec<String> {
    let changes = &f["changelogText"];
    let bullets: Vec<_> = changes
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(std::slice::from_ref(changes))
        .iter()
        .filter_map(Value::as_str)
        .flat_map(clean)
        .collect();
    if bullets.is_empty() {
        clean(f["description"].as_str().unwrap_or_default())
    } else {
        bullets
    }
}

pub(super) fn relevant(f: &Value) -> bool {
    matches!(f["category"].as_str(), Some("MAIN" | "UPDATE"))
}
pub(super) fn latest_note(rows: &[Value]) -> Option<String> {
    let f = rows
        .iter()
        .filter(|f| relevant(f))
        .max_by_key(|f| int(&f["fileId"]))?;
    let bullets = file_bullets(f);
    (!bullets.is_empty()).then(|| bullets.join("\n"))
}
fn newer(v: &str, installed: &str) -> bool {
    let valid = |s: &str| re!(r"^\s*[vV]?\d+(?:\.\d+){0,3}(?:[a-zA-Z\s+-][\w.+ -]*)?$").is_match(s);
    valid(v) && valid(installed) && deps::newer(v, installed)
}
fn entry(version: &str, date: &Value, bullets: Vec<String>) -> Option<ChangelogVersionBlock> {
    if bullets.is_empty() {
        return None;
    }
    let uploaded_at = date
        .as_str()
        .map(String::from)
        .or_else(|| chrono::DateTime::from_timestamp(date.as_i64()?, 0).map(|t| t.to_rfc3339()));
    Some(ChangelogVersionBlock {
        version: version.into(),
        uploaded_at,
        raw_text: bullets.join("\n"),
        bullets,
    })
}
pub(super) fn nexus_entries(rows: &[Value], installed: &str) -> Vec<ChangelogVersionBlock> {
    let mut files: Vec<_> = rows.iter().filter(|f| relevant(f)).collect();
    files.sort_by_key(|f| std::cmp::Reverse(int(&f["fileId"])));
    let has_new = files
        .iter()
        .any(|f| newer(f["version"].as_str().unwrap_or_default(), installed));
    let mut versions = HashSet::new();
    files
        .into_iter()
        .filter_map(|f| {
            let v = f["version"].as_str().unwrap_or_default().trim();
            let eligible = if has_new {
                newer(v, installed)
            } else {
                f["category"] == "MAIN"
            };
            if !eligible || versions.contains(v) {
                return None;
            }
            let block = entry(v, &f["date"], file_bullets(f))?;
            versions.insert(v);
            Some(block)
        })
        .take(if has_new { 5 } else { 2 })
        .collect()
}
fn select(
    mut rows: Vec<ChangelogVersionBlock>,
    installed: &str,
    fallback: usize,
) -> Vec<ChangelogVersionBlock> {
    if rows.iter().any(|r| newer(&r.version, installed)) {
        rows.retain(|r| newer(&r.version, installed));
    } else {
        rows.truncate(fallback)
    }
    rows
}
pub(super) fn github_entries(v: &Value, installed: &str) -> Vec<ChangelogVersionBlock> {
    let rows = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| {
            entry(
                r["tag_name"].as_str()?.trim_start_matches(['v', 'V']),
                &r["published_at"],
                clean(r["body"].as_str()?),
            )
        })
        .collect();
    select(rows, installed, 1)
}
pub(super) fn rest_entries(v: &Value, installed: &str) -> Vec<ChangelogVersionBlock> {
    let mut rows: Vec<_> = v
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(version, lines)| {
            entry(
                version,
                &Value::Null,
                lines
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_str)
                    .flat_map(clean)
                    .collect(),
            )
        })
        .collect();
    rows.sort_by(|a, b| {
        deps::newer(&b.version, &a.version).cmp(&deps::newer(&a.version, &b.version))
    });
    select(rows, installed, 3)
}

impl Engine {
    pub(super) fn cached_changelog(
        &self,
        s: &ModSuite,
    ) -> AppResult<Option<SuiteChangelogResponse>> {
        Ok(self
            .db
            .get::<SuiteChangelogResponse>("suite_changelogs", &s.suite_key)?
            .filter(|x| x.latest_version == s.latest_version))
    }
    fn store_changelog(
        &self,
        s: &ModSuite,
        source: &str,
        entries: Vec<ChangelogVersionBlock>,
    ) -> AppResult<SuiteChangelogResponse> {
        let summary_zh = self
            .cached_changelog(s)?
            .filter(|x| x.entries == entries)
            .and_then(|x| x.summary_zh);
        let response = SuiteChangelogResponse {
            suite_key: s.suite_key.clone(),
            display_name: s.display_name.clone(),
            installed_version: s.installed_version.clone(),
            latest_version: s.latest_version.clone(),
            source: (!entries.is_empty()).then(|| source.into()),
            entries,
            summary_zh,
            fetched_at: Some(now()),
        };
        self.db.put("suite_changelogs", &s.suite_key, &response)?;
        Ok(response)
    }
    pub(super) fn cache_scan_changelogs(
        &self,
        suites: &[ModSuite],
        meta: &HashMap<String, Value>,
    ) -> AppResult<()> {
        self.db.transaction(|| {
            for s in suites {
                if let Some(files) = s
                    .nexus_mod_id
                    .as_ref()
                    .and_then(|n| meta.get(n))
                    .and_then(|m| m["files"].as_array())
                {
                    let entries = nexus_entries(files, &s.installed_version);
                    if !entries.is_empty() {
                        self.store_changelog(s, "nexus_graphql", entries)?;
                    }
                }
            }
            Ok(())
        })
    }
    pub fn fetch_suite_changelog(
        &mut self,
        p: FetchChangelogRequest,
    ) -> AppResult<SuiteChangelogResponse> {
        let s = self.suite(&p.suite_key)?;
        if !p.force_refresh {
            if let Some(hit) = self.cached_changelog(&s)?.filter(|x| !x.entries.is_empty()) {
                return Ok(hit);
            }
        }
        let mut error = None;
        let installed = &s.installed_version;
        if let Some(n) = &s.nexus_mod_id {
            match self.network(nexus_client::graphql(
                &self.http,
                nexus_client::files_query(n)?,
            )) {
                Ok(data) => {
                    if let Some(rows) = file_rows(&data["modFiles"]) {
                        let entries = nexus_entries(rows, installed);
                        if !entries.is_empty() {
                            return self.store_changelog(&s, "nexus_graphql", entries);
                        }
                    }
                }
                Err(e) => error = Some(e),
            }
        }
        if let Some(repo) = &s.github_repo {
            match self.network(github_client::releases(
                &self.http,
                &self.cfg.github_token,
                repo,
                "?per_page=5",
            )) {
                Ok(data) => {
                    let entries = github_entries(&data, installed);
                    if !entries.is_empty() {
                        return self.store_changelog(&s, "github_release", entries);
                    }
                }
                Err(e) => error = Some(e),
            }
        }
        if let Some(n) = s
            .nexus_mod_id
            .as_deref()
            .filter(|_| !self.cfg.nexus_api_key.trim().is_empty())
        {
            let path = format!(
                "games/stardewvalley/mods/{}/changelogs",
                nexus_client::numeric(n)?
            );
            let data = self.network(nexus_client::rest(
                &self.http,
                &self.cfg.nexus_api_key,
                &path,
                &[],
            ))?;
            let entries = rest_entries(&data, installed);
            if !entries.is_empty() {
                return self.store_changelog(&s, "nexus_rest", entries);
            }
        }
        if let Some(e) = error {
            return Err(e);
        }
        self.store_changelog(&s, "", vec![])
    }
    pub fn translate_suite_changelog(
        &mut self,
        p: TranslateChangelogRequest,
    ) -> AppResult<SuiteChangelogResponse> {
        let response = self.fetch_suite_changelog(FetchChangelogRequest {
            suite_key: p.suite_key,
            force_refresh: false,
        })?;
        if response.entries.is_empty() || (!p.force && response.summary_zh.is_some()) {
            return Ok(response);
        }
        let engine = self.resolve_engine(&p.engine)?;
        let text: String = response
            .entries
            .iter()
            .flat_map(|e| e.bullets.iter())
            .flat_map(|s| "- ".chars().chain(s.chars()).chain(['\n']))
            .take(2500)
            .collect();
        let translated = if engine == "mymemory" {
            self.memory_translate(&text)?
        } else {
            let query = format!("{}\n{text}", response.display_name);
            let system = sdv_glossary::system_prompt_changelog(
                &response.display_name,
                &self.matched_terms(&query, &[])?,
            );
            self.network(i18n_engine::send_chat(
                &self.http,
                &self.cfg,
                &engine,
                Some(&system),
                &text,
                "",
            ))?
        };
        let bullets = clean(&translated);
        if bullets.is_empty() {
            return Err(nexus_client::network("未返回有效的更新日志译文"));
        }
        let mut current: SuiteChangelogResponse =
            self.db.need("suite_changelogs", &response.suite_key)?;
        if current.entries != response.entries {
            return Ok(current);
        }
        current.summary_zh = Some(format!("- {}", bullets.join("\n- ")));
        self.db
            .put("suite_changelogs", &current.suite_key, &current)?;
        Ok(current)
    }
}
