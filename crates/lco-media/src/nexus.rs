//! Nexus Mods (nexusmods.com), as the console asks it. SPDX-License-Identifier: GPL-3.0-only
//!
//! Three of the site's interfaces: v3 for mods, files and download links; v1 for whose key it is; v2 (GraphQL) for the
//! list of games. The site's rules live here: every request names the application (`Application-Name`,
//! `Application-Version`); the key goes in the `apikey` header and nowhere else (never into an address, a log line or an
//! error); nothing is scraped from pages. A [`Wire`] carries the requests: the live one is the console's [`Net`]
//! (allowlist, token bucket, https only); the canned one answers from files, for tests and for the picture net's hidden
//! runs, which have no network. The words a page shows are made in `lco_core::nexus`; the pages live in the NXE host.

use crate::facts::net::Net;
use crate::facts::text::short_name;
use lco_core::nexus::{ids_of_url, plain_name};
use lco_ext::registry::SourceError;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The API's server.
pub const SERVER: &str = "https://api.nexusmods.com";
const APP_NAME: &str = "Foyer";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Mods a page of a list asks for (the API allows 100).
pub const PAGE: usize = 40;
/// Files of a mod whose versions are fetched (one request each, against the key's allowance): the newest ones; the rest
/// are left out.
const FILES_MOST: usize = 12;
/// The games a name lookup asks for.
const GAMES_MOST: usize = 8;

/// One HTTP exchange with the site, answered as JSON.
pub trait Wire: Send + Sync {
    /// The method, the whole address, the headers beyond the standard ones, the body of a POST (None = GET).
    fn call(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> Result<Value, SourceError>;
}

/// The live wire: the console's [`Net`] (its allowlist names the API and the picture hosts).
pub struct LiveWire(pub Net);

impl Wire for LiveWire {
    fn call(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> Result<Value, SourceError> {
        match (method, body) {
            ("POST", Some(b)) => {
                // JSON unless the caller names the body's kind (the v1 endorse call is a form)
                let mut h: Vec<(&str, &str)> = vec![("Accept", "application/json")];
                if !headers
                    .iter()
                    .any(|(k, _)| k.eq_ignore_ascii_case("Content-Type"))
                {
                    h.push(("Content-Type", "application/json"));
                }
                h.extend_from_slice(headers);
                self.0.post(url, &h, b)
            }
            _ => self.0.json_with(url, headers),
        }
    }
}

/// The canned wire: one file per request under a folder, named by [`canned_name`]. A request with no file is "not
/// found"; a file `{"canned": "unauthorized" | "rate-limited" | "<status>"}` is that trouble.
pub struct CannedWire {
    dir: PathBuf,
}

impl CannedWire {
    pub fn new(dir: &Path) -> CannedWire {
        CannedWire {
            dir: dir.to_path_buf(),
        }
    }
}

impl Wire for CannedWire {
    fn call(
        &self,
        method: &str,
        url: &str,
        _headers: &[(&str, &str)],
        _body: Option<&str>,
    ) -> Result<Value, SourceError> {
        let p = self.dir.join(canned_name(method, url));
        let text = std::fs::read_to_string(&p).map_err(|_| SourceError::NotFound)?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|e| SourceError::Other(format!("canned answer {}: {e}", p.display())))?;
        match v.get("canned").and_then(Value::as_str) {
            Some("unauthorized") => Err(SourceError::Unauthorized("answer 401".into())),
            Some("rate-limited") => Err(SourceError::RateLimited(Some(60))),
            Some(other) if !other.is_empty() => {
                Err(SourceError::Unavailable(format!("answer {other}")))
            }
            _ => Ok(v),
        }
    }
}

/// The file name of a canned answer: the method and the address's path, letters and digits kept, the rest a dash
/// ("GET https://api.nexusmods.com/v1/users/validate.json" -> "get-v1-users-validate-json.json").
pub fn canned_name(method: &str, url: &str) -> String {
    let path = url
        .split("://")
        .nth(1)
        .and_then(|r| r.split_once('/'))
        .map_or("", |x| x.1);
    let path = path.split('?').next().unwrap_or("");
    let mut n = String::new();
    for c in path.chars() {
        if c.is_ascii_alphanumeric() {
            n.push(c.to_ascii_lowercase());
        } else if !n.ends_with('-') {
            n.push('-');
        }
    }
    format!(
        "{}-{}.json",
        method.to_ascii_lowercase(),
        n.trim_matches('-')
    )
}

/// A game Nexus Mods has pages for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    /// Nexus' number for it ("3333")
    pub id: String,
    pub name: String,
    /// the name in addresses ("cyberpunk2077")
    pub domain: String,
    /// how many mods it has
    pub mods: u64,
}

/// Whose key it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub name: String,
    pub premium: bool,
    pub supporter: bool,
}

/// One mod as a list has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModRow {
    /// the global id ("14315125997675"); "" when a list did not say (trending)
    pub id: String,
    /// the number on the game's pages ("107")
    pub game_id: String,
    pub domain: String,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub author: String,
    pub category: String,
    /// the thumbnail's address; "" for none
    pub thumbnail: String,
    pub adult: bool,
    pub endorsements: u64,
    pub downloads: u64,
    pub size_kb: u64,
    /// ISO times as the API writes them; "" when not known
    pub created: String,
    pub updated: String,
}

/// One page of a list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub mods: Vec<ModRow>,
    /// the cursor of the next page; None at the end
    pub next: Option<String>,
    /// the count of the whole list, when the API says
    pub total: Option<u64>,
}

/// A mod's own page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModPage {
    pub row: ModRow,
    /// the description in the site's markup
    pub description: String,
    /// the big picture's address; "" for none
    pub picture: String,
    pub tags: Vec<String>,
    pub uploader: String,
    pub views: u64,
    pub unique_downloads: u64,
    /// "published" | "hidden" | ...
    pub status: String,
    /// the main file version: (id, game-scoped id), when the mod has one
    pub main_file: Option<(String, String)>,
}

impl ModPage {
    /// What the page does not say but the list row did (summary, dates, size): taken from the row.
    pub fn fill_from(&mut self, row: &ModRow) {
        if self.row.summary.is_empty() {
            self.row.summary = row.summary.clone();
        }
        if self.row.created.is_empty() {
            self.row.created = row.created.clone();
        }
        if self.row.updated.is_empty() {
            self.row.updated = row.updated.clone();
        }
        if self.row.size_kb == 0 {
            self.row.size_kb = row.size_kb;
        }
        if self.row.thumbnail.is_empty() {
            self.row.thumbnail = row.thumbnail.clone();
        }
        if self.row.id.is_empty() {
            self.row.id = row.id.clone();
        }
    }
}

/// One version of one file of a mod: what a download is of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileRow {
    /// the version's global id
    pub id: String,
    /// the version's number on the game (the site's `file_id`): what a download link is asked for
    pub game_id: String,
    /// the file it is a version of
    pub file_id: String,
    pub file_name: String,
    /// the version's name as uploaded (usually the archive's name)
    pub name: String,
    pub version: String,
    /// "main" | "update" | "optional" | "old_version" | "miscellaneous"
    pub category: String,
    pub uploaded: String,
    pub primary: bool,
    /// the uploader allows mod managers to download it
    pub manager_ok: bool,
    /// the security scan allows the download (only a quarantined file is refused)
    pub cleared: bool,
    /// the scan's state as the site says it: "cleared" | "pending" | "unverified" | "quarantined" | ""
    pub scan: String,
    pub size: u64,
    pub downloads: u64,
    pub description: String,
}

/// The files of a mod, as far as they were fetched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileList {
    pub rows: Vec<FileRow>,
    /// the site asked to wait before every file's versions were fetched: the list is cut short
    pub partial: bool,
}

/// Where a file version can be downloaded from, for a while.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Links {
    /// (the server's name, the address)
    pub links: Vec<(String, String)>,
    pub expires: String,
}

/// What a search asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub domain: String,
    /// words; "" for every mod
    pub text: String,
    /// (field, direction) as the API names them; None for the API's own order
    pub sort: Option<(&'static str, &'static str)>,
    /// adult mods included
    pub adult: bool,
    /// the next page's cursor
    pub cursor: Option<String>,
}

/// The body of a search request.
pub fn search_body(q: &Query) -> Value {
    let mut b = json!({
        "filters": {
            "games": [q.domain],
            "adult": if q.adult { "include" } else { "exclude" },
        },
        "pagination": { "type": "cursor", "page_size": PAGE },
    });
    let t = q.text.trim();
    if !t.is_empty() {
        b["query"] = Value::String(t.to_string());
    }
    if let Some((f, d)) = q.sort {
        b["sort"] = json!({ "field": f, "direction": d });
    }
    if let Some(c) = &q.cursor {
        b["pagination"]["cursor"] = Value::String(c.clone());
    }
    b
}

/// The console's side of the API: a wire and, when the member entered one, their key.
pub struct Client {
    wire: Arc<dyn Wire>,
    key: Option<String>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Client {{ key: {} }}",
            if self.key.is_some() { "set" } else { "none" }
        )
    }
}

impl Client {
    pub fn new(wire: Arc<dyn Wire>) -> Client {
        Client { wire, key: None }
    }
    /// The key, trimmed; None or "" means none.
    pub fn set_key(&mut self, key: Option<&str>) {
        self.key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    }
    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }
    fn headers(&self) -> Vec<(&str, &str)> {
        let mut h = vec![
            ("Application-Name", APP_NAME),
            ("Application-Version", APP_VERSION),
        ];
        if let Some(k) = &self.key {
            h.push(("apikey", k.as_str()));
        }
        h
    }
    fn get(&self, url: &str) -> Result<Value, SourceError> {
        self.wire.call("GET", url, &self.headers(), None)
    }
    fn post(&self, url: &str, body: &Value) -> Result<Value, SourceError> {
        self.wire
            .call("POST", url, &self.headers(), Some(&body.to_string()))
    }
    /// A POST with a form body (the v1 calls take their values that way).
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Value, SourceError> {
        let body: Vec<String> = form
            .iter()
            .map(|(k, v)| format!("{k}={}", crate::facts::net::enc(v)))
            .collect();
        let mut h = self.headers();
        h.push(("Content-Type", "application/x-www-form-urlencoded"));
        self.wire.call("POST", url, &h, Some(&body.join("&")))
    }

    /// Whose key it is (the v1 call: the only one that says). Without a key: Unauthorized.
    pub fn account(&self) -> Result<Account, SourceError> {
        if !self.has_key() {
            return Err(SourceError::Unauthorized("no key".into()));
        }
        let v = self.get(&format!("{SERVER}/v1/users/validate.json"))?;
        Ok(Account {
            name: text(&v["name"]),
            premium: v["is_premium"].as_bool().unwrap_or(false),
            supporter: v["is_supporter"].as_bool().unwrap_or(false),
        })
    }

    /// The games whose name has `name` in it, the most downloaded first.
    pub fn games_named(&self, name: &str) -> Result<Vec<Game>, SourceError> {
        let q = format!(
            "{{ games(count: {GAMES_MOST}, filter: {{name: {{value: {}, op: WILDCARD}}}}, \
             sort: {{downloads: {{direction: DESC}}}}) {{ nodes {{ id name domainName modCount }} totalCount }} }}",
            Value::String(name.to_string())
        );
        let v = self.post(&format!("{SERVER}/v2/graphql"), &json!({ "query": q }))?;
        if let Some(e) = v["errors"].as_array().and_then(|a| a.first()) {
            return Err(SourceError::Other(format!(
                "Nexus Mods: {}",
                text(&e["message"])
            )));
        }
        let nodes = v["data"]["games"]["nodes"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(nodes
            .iter()
            .map(|n| Game {
                id: text(&n["id"]),
                name: text(&n["name"]),
                domain: text(&n["domainName"]),
                mods: num(&n["modCount"]),
            })
            .filter(|g| domain_ok(&g.domain))
            .collect())
    }

    /// The games for a game's name as the console has it: the edition words dropped, then the last word dropped again
    /// and again while nothing is found (at most four asks).
    pub fn find_games(&self, name: &str) -> Result<Vec<Game>, SourceError> {
        let short = short_name(name);
        let mut words: Vec<&str> = short.split_whitespace().collect();
        if words.is_empty() {
            words = name.split_whitespace().collect();
        }
        let mut asks = 0;
        while !words.is_empty() && asks < 4 {
            let found = self.games_named(&words.join(" "))?;
            asks += 1;
            if !found.is_empty() {
                return Ok(found);
            }
            // a lone short word ("3", "of") finds everything and nothing
            words.pop();
            if words.len() == 1 && words[0].chars().count() < 4 {
                break;
            }
        }
        Ok(vec![])
    }

    /// The site's trending mods of a game (ids only as far as the list gives them: the page number, from the address).
    /// The site's feed "excludes adult and unpublished mods" (its API description), so no adult filter is needed here.
    pub fn trending(&self, domain: &str) -> Result<Vec<ModRow>, SourceError> {
        if !domain_ok(domain) {
            return Err(SourceError::NotFound);
        }
        let v = self.get(&format!("{SERVER}/v3/games/{domain}/trending-mods"))?;
        let mods = v["data"]["mods"].as_array().cloned().unwrap_or_default();
        Ok(mods
            .iter()
            .filter_map(|m| {
                let (d, game_id) = ids_of_url(&text(&m["mod_page_url"]))?;
                if !id_ok(&game_id) || !(d.is_empty() || domain_ok(&d)) {
                    return None;
                }
                Some(ModRow {
                    id: text(&m["id"]),
                    game_id,
                    domain: if d.is_empty() { domain.to_string() } else { d },
                    name: text(&m["name"]),
                    summary: text(&m["summary"]),
                    author: name_of(&m["author"]),
                    thumbnail: text(&m["picture_url"]),
                    ..Default::default()
                })
            })
            .collect())
    }

    /// One page of a search (or of a game's whole list when `text` is empty).
    pub fn search(&self, q: &Query) -> Result<Page, SourceError> {
        let v = self.post(&format!("{SERVER}/v3/mods/search"), &search_body(q))?;
        let mods = v["data"]["mods"].as_array().cloned().unwrap_or_default();
        let next = text(&v["meta"]["next_cursor"]);
        Ok(Page {
            mods: mods.iter().filter_map(|m| mod_row(m, &q.domain)).collect(),
            next: (!next.is_empty()).then_some(next),
            total: v["meta"]["total_count"].as_u64(),
        })
    }

    /// A mod's page by its number on the game.
    pub fn mod_page(&self, domain: &str, game_id: &str) -> Result<ModPage, SourceError> {
        if !domain_ok(domain) || !id_ok(game_id) {
            return Err(SourceError::NotFound);
        }
        let v = self.get(&format!("{SERVER}/v3/games/{domain}/mods/{game_id}"))?;
        let d = &v["data"];
        let pic = &d["primary_image"];
        let main = d["main_file_version"].as_object().map(|m| {
            (
                text(m.get("id").unwrap_or(&Value::Null)),
                text(m.get("game_scoped_id").unwrap_or(&Value::Null)),
            )
        });
        let id = text(&d["id"]);
        Ok(ModPage {
            row: ModRow {
                id: if id_ok(&id) { id } else { String::new() },
                game_id: game_id.to_string(),
                domain: domain.to_string(),
                name: text(&d["name"]),
                summary: text(&d["summary"]),
                version: text(&d["version"]),
                author: name_of(&d["author"]),
                category: name_of(&d["category"]),
                thumbnail: text(&pic["thumbnail_url"]),
                adult: d["adult_content"].as_bool().unwrap_or(false),
                endorsements: num(&d["stats"]["endorsements"]),
                downloads: num(&d["stats"]["downloads"]),
                size_kb: num(&d["file_size_kilobytes"]),
                created: text(&d["created_at"]),
                updated: text(&d["updated_at"]),
            },
            description: text(&d["description"]),
            picture: {
                let big = text(&pic["large_thumbnail_url"]);
                if big.is_empty() {
                    text(&pic["url"])
                } else {
                    big
                }
            },
            tags: d["tags"]
                .as_array()
                .map(|a| a.iter().map(name_of).filter(|t| !t.is_empty()).collect())
                .unwrap_or_default(),
            uploader: name_of(&d["uploader"]),
            views: num(&d["stats"]["views"]),
            unique_downloads: num(&d["stats"]["unique_downloads"]),
            status: text(&d["status"]),
            main_file: main.filter(|(id, g)| id_ok(id) && id_ok(g)),
        })
    }

    /// The downloadable versions of a mod's files (needs a key): the active files' versions, removed and archived ones
    /// left out, in the order the Files page shows them (main, updates, optional, miscellaneous, old versions; newest
    /// first within a kind). Each file costs one request, so only the newest [`FILES_MOST`] files are asked for, and
    /// when the site asks to wait part way the list stops there (`partial`).
    pub fn files(&self, mod_id: &str) -> Result<FileList, SourceError> {
        if !id_ok(mod_id) {
            return Err(SourceError::NotFound);
        }
        let v = self.get(&format!("{SERVER}/v3/mods/{mod_id}/files"))?;
        let mut files: Vec<Value> = v["data"]["mod_files"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f["is_active"].as_bool().unwrap_or(true) && id_ok(&text(&f["id"])))
            .collect();
        // the newest files first: a mod with many files keeps its current ones in the list
        files.sort_by(|a, b| {
            text(&b["last_file_uploaded_at"]).cmp(&text(&a["last_file_uploaded_at"]))
        });
        let mut out = vec![];
        let mut partial = false;
        for f in files.iter().take(FILES_MOST) {
            let file_id = text(&f["id"]);
            let file_name = text(&f["name"]);
            let vs = match self.get(&format!("{SERVER}/v3/mod-files/{file_id}/versions")) {
                Ok(v) => v,
                Err(SourceError::RateLimited(_)) if !out.is_empty() => {
                    partial = true;
                    break;
                }
                Err(e) => return Err(e),
            };
            for ver in vs["data"]["versions"].as_array().into_iter().flatten() {
                let category = text(&ver["category"]);
                if matches!(category.as_str(), "removed" | "archived" | "unknown" | "") {
                    continue;
                }
                let (id, game_id) = (text(&ver["id"]), text(&ver["game_scoped_id"]));
                if !id_ok(&game_id) {
                    continue;
                }
                let scan = text(&ver["security_scan_status"]);
                out.push(FileRow {
                    id,
                    game_id,
                    file_id: file_id.clone(),
                    file_name: file_name.clone(),
                    name: text(&ver["name"]),
                    version: text(&ver["version"]),
                    category,
                    uploaded: text(&ver["uploaded_at"]),
                    primary: ver["is_primary"].as_bool().unwrap_or(false),
                    manager_ok: ver["supports_mod_managers"].as_bool().unwrap_or(true),
                    cleared: scan != "quarantined",
                    scan,
                    size: num(&ver["size_in_bytes"]),
                    downloads: num(&ver["stats"]["downloads"]),
                    description: text(&ver["description"]),
                });
            }
        }
        out.sort_by(|a, b| {
            let ka = lco_core::nexus::category_words(&a.category).1;
            let kb = lco_core::nexus::category_words(&b.category).1;
            ka.cmp(&kb).then_with(|| b.uploaded.cmp(&a.uploaded))
        });
        Ok(FileList { rows: out, partial })
    }

    /// Where a file version can be downloaded from (needs a key; a Premium member's key for a plain file version).
    pub fn download_links(
        &self,
        domain: &str,
        version_game_id: &str,
    ) -> Result<Links, SourceError> {
        self.download_links_with(domain, version_game_id, None)
    }

    /// [`Self::download_links`], with the site's download key and its expiry from an `nxm://` link for a member who
    /// is not Premium (`free`: the key, the expiry as the link wrote it). The site's refusals get their own words.
    pub fn download_links_with(
        &self,
        domain: &str,
        version_game_id: &str,
        free: Option<(&str, &str)>,
    ) -> Result<Links, SourceError> {
        if !domain_ok(domain) || !id_ok(version_game_id) {
            return Err(SourceError::NotFound);
        }
        let mut url =
            format!("{SERVER}/v3/games/{domain}/mod-file-versions/{version_game_id}/download-link");
        if let Some((key, expires)) = free {
            if expires.is_empty() || !expires.bytes().all(|b| b.is_ascii_digit()) {
                return Err(SourceError::Other(
                    "The site's download link is not complete: press its button again.".into(),
                ));
            }
            url.push_str(&format!(
                "?key={}&expires={expires}",
                crate::facts::net::enc(key)
            ));
        }
        let v = self.get(&url).map_err(|e| match (&e, free.is_some()) {
            (SourceError::Unavailable(w), true) if w.starts_with("answer 410") => SourceError::Other(
                "The site's download link has expired: press its button again.".into(),
            ),
            (SourceError::Unavailable(w), true) if w.starts_with("answer 400") => SourceError::Other(
                "The site's download key did not match this file or this account: press its button again.".into(),
            ),
            (SourceError::Unauthorized(_), true) => SourceError::Other(
                "Nexus Mods refused the download: the API key in Settings must be of the account the site's button was pressed from.".into(),
            ),
            _ => e,
        });
        // a free member's request carries the site's key in its address: no error text may repeat it
        let v = match (v, free.is_some()) {
            (Err(e), true) => Err(without_key(e)),
            (r, _) => r,
        }?;
        // only the site's own servers: a link elsewhere is not followed
        let links = v["data"]["links"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|l| (text(&l["name"]), text(&l["url"])))
                    .filter(|(_, u)| nexus_host(u))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Links {
            links,
            expires: text(&v["data"]["expires_at"]),
        })
    }
}

impl Client {
    /// The site's endorsement state of a mod for this key's user (v1, the only API that has it): "Endorsed" |
    /// "Abstained" | "Undecided"; "" when the answer does not say.
    pub fn endorsement(&self, domain: &str, mod_game_id: &str) -> Result<String, SourceError> {
        if !domain_ok(domain) || !id_ok(mod_game_id) {
            return Err(SourceError::NotFound);
        }
        let v = self.get(&format!(
            "{SERVER}/v1/games/{domain}/mods/{mod_game_id}.json"
        ))?;
        Ok(text(&v["endorsement"]["endorse_status"]))
    }

    /// Endorse a mod (v1): the site allows it 15 minutes after a download by this user, never for the user's own mod.
    /// A refusal comes back as `Other` with the console's words for it.
    pub fn endorse(
        &self,
        domain: &str,
        mod_game_id: &str,
        version: &str,
    ) -> Result<(), SourceError> {
        if !domain_ok(domain) || !id_ok(mod_game_id) {
            return Err(SourceError::NotFound);
        }
        let url = format!("{SERVER}/v1/games/{domain}/mods/{mod_game_id}/endorse.json");
        match self.post_form(&url, &[("version", version)]) {
            Ok(_) => Ok(()),
            Err(e) => Err(endorse_trouble(e)),
        }
    }
}

/// The site's reasons for refusing an endorsement, in the console's words.
/// The words of an endorse answer that says the mod was endorsed already (the host reads them).
pub const ALREADY_ENDORSED: &str = "The mod is endorsed already.";

/// An error's words with every `key=...` taken out (the site's download key, or an API key, never shows).
fn without_key(e: SourceError) -> SourceError {
    fn scrub(w: &str) -> String {
        let mut out = String::new();
        let mut rest = w;
        while let Some(i) = rest.find("key=") {
            out.push_str(&rest[..i + 4]);
            out.push('\u{2026}');
            let after = &rest[i + 4..];
            let end = after
                .find(|c: char| matches!(c, '&' | ' ' | ')' | '"' | '\''))
                .unwrap_or(after.len());
            rest = &after[end..];
        }
        out.push_str(rest);
        out
    }
    match e {
        SourceError::Unavailable(w) => SourceError::Unavailable(scrub(&w)),
        SourceError::Unauthorized(w) => SourceError::Unauthorized(scrub(&w)),
        SourceError::Denied(w) => SourceError::Denied(scrub(&w)),
        SourceError::Other(w) => SourceError::Other(scrub(&w)),
        e => e,
    }
}

fn endorse_trouble(e: SourceError) -> SourceError {
    let said = match &e {
        SourceError::Unauthorized(w) | SourceError::Unavailable(w) => w.as_str(),
        _ => "",
    };
    let words = if said.contains("NOT_DOWNLOADED_MOD") {
        "Nexus Mods lets you endorse a mod once you have downloaded it."
    } else if said.contains("TOO_SOON_AFTER_DOWNLOAD") {
        "Nexus Mods asks for 15 minutes after the download before a mod can be endorsed."
    } else if said.contains("IS_OWN_MOD") {
        "Your own mod cannot be endorsed."
    } else if said.contains("ALREADY_ENDORSED") {
        ALREADY_ENDORSED
    } else {
        return e;
    };
    SourceError::Other(words.into())
}

/// A mod of a search answer; None for one whose numbers are not numbers (nothing of it goes into an address).
fn mod_row(m: &Value, domain: &str) -> Option<ModRow> {
    let d = text(&m["game"]["domain_name"]);
    let game_id = text(&m["game_scoped_id"]);
    if !id_ok(&game_id) || !(d.is_empty() || domain_ok(&d)) {
        return None;
    }
    let id = text(&m["id"]);
    Some(ModRow {
        id: if id_ok(&id) { id } else { String::new() },
        game_id,
        domain: if d.is_empty() { domain.to_string() } else { d },
        name: text(&m["name"]),
        summary: text(&m["summary"]),
        version: text(&m["version"]),
        author: name_of(&m["author"]),
        category: name_of(&m["category"]),
        thumbnail: text(&m["thumbnail_url"]),
        adult: m["adult"].as_bool().unwrap_or(false),
        endorsements: num(&m["endorsements"]),
        downloads: num(&m["downloads"]),
        size_kb: num(&m["file_size_kilobytes"]),
        created: text(&m["created_at"]),
        updated: text(&m["updated_at"]),
    })
}

/// A number of the site's: digits only (it goes into an address with the key).
pub fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_digit())
}

/// A game's domain name as the site writes it: lower-case letters, digits, "-" and "_" (it goes into an address).
pub fn domain_ok(domain: &str) -> bool {
    !domain.is_empty()
        && domain.len() <= 64
        && domain
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// An https address on one of the site's own hosts (the download servers are under nexusmods.com).
pub fn nexus_host(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    host == "nexusmods.com" || host.ends_with(".nexusmods.com")
}

/// The game among `games` that `wanted` (a game's name as the console has it) means: the same plain name, else the one
/// whose plain name begins the other's, else the only candidate; None when it is the user's call.
pub fn best_match(wanted: &str, games: &[Game]) -> Option<usize> {
    let w = plain_name(wanted);
    let ws = plain_name(&short_name(wanted));
    if let Some(i) = games
        .iter()
        .position(|g| plain_name(&g.name) == w || plain_name(&g.name) == ws)
    {
        return Some(i);
    }
    let close: Vec<usize> = games
        .iter()
        .enumerate()
        .filter(|(_, g)| {
            let p = plain_name(&g.name);
            !p.is_empty()
                && (w.starts_with(&p)
                    || p.starts_with(&w)
                    || ws.starts_with(&p)
                    || p.starts_with(&ws))
        })
        .map(|(i, _)| i)
        .collect();
    match close.as_slice() {
        [one] => Some(*one),
        // the most downloaded of the close ones is first (the API's order) when it is the clear winner
        [first, rest @ ..]
            if games[*first].mods
                >= 10
                    * rest
                        .iter()
                        .map(|i| games[*i].mods)
                        .max()
                        .unwrap_or(0)
                        .max(1) =>
        {
            Some(*first)
        }
        [] if games.len() == 1 => Some(0),
        _ => None,
    }
}

/// A string, or a number written out; "" for anything else.
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// A count: a number, or a number written as a string ("2052230534"); 0 for anything else.
fn num(v: &Value) -> u64 {
    match v {
        Value::Number(n) => n
            .as_u64()
            .or_else(|| n.as_f64().map(|f| f.max(0.0) as u64))
            .unwrap_or(0),
        Value::String(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

/// A name given as a string or as `{"name": ...}`.
fn name_of(v: &Value) -> String {
    match v {
        Value::Object(o) => text(o.get("name").unwrap_or(&Value::Null)),
        other => text(other),
    }
}

#[cfg(test)]
#[path = "nexus/tests.rs"]
mod tests;
