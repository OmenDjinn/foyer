//! Extension protocol 1.2 on the console's side (Theme API 1.33): the [`WorkBridge`] the extension host calls for
//! `host.downloads.*`, `host.nexus.*` and `host.mods.update`. A call comes on the extension's RPC thread; the bridge hands
//! it to the UI thread (`post`) and waits for the answer with a cap, so a hung console answers "did not answer in time"
//! instead of hanging the extension. `host.nexus.*` goes on to the Nexus API worker, which answers on the call's own
//! channel; the console's key never leaves that worker and never reaches an extension or a log line.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::downloads as dl;
use lco_ext::host::{WorkBridge, WorkError};
use lco_ext::registry::SourceError;
use lco_media::nexus::{Client, FileRow, Game, ModRow, Query, best_match};
use lco_services::downloads::AddRequest;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// How long a call waits for the UI thread (its handlers are quick).
const WAIT: Duration = Duration::from_secs(10);
/// How long a `host.nexus.*` call waits for the API worker (one request to the site, or a few for the files).
const WAIT_NEXUS: Duration = Duration::from_secs(40);
const LATE: &str = "the console did not answer in time";

/// The console as the extension host sees it (`HostConfig::work`).
pub(super) struct Bridge;

/// Runs `f` on the UI thread and waits for what it returns. When the wait runs out, the extension is told "did not
/// answer in time" and `f` is NOT run when its turn comes (`gone`): a retry of the extension's does not add, cancel or
/// update twice.
fn on_live<T: Send + 'static>(
    wait: Duration,
    f: impl FnOnce(&Rc<Live>) -> Result<T, WorkError> + Send + 'static,
) -> Result<T, WorkError> {
    let (tx, rx) = mpsc::sync_channel(1);
    let gone = Arc::new(AtomicBool::new(false));
    let g = gone.clone();
    post(move |l| {
        if g.load(Ordering::SeqCst) {
            return;
        }
        let _ = tx.send(f(l));
    });
    rx.recv_timeout(wait).unwrap_or_else(|_| {
        gone.store(true, Ordering::SeqCst);
        Err(WorkError::Unavailable(LATE.into()))
    })
}

impl WorkBridge for Bridge {
    fn downloads_add(&self, ext_id: &str, req: &Value) -> Result<Value, WorkError> {
        let (ext, req) = (ext_id.to_string(), req.clone());
        on_live(WAIT, move |l| l.ext_downloads_add(&ext, &req))
    }
    fn downloads_list(&self, ext_id: &str) -> Result<Value, WorkError> {
        let ext = ext_id.to_string();
        on_live(WAIT, move |l| Ok(l.ext_downloads_list(&ext)))
    }
    fn downloads_cancel(&self, ext_id: &str, url: &str) -> Result<Value, WorkError> {
        let (ext, url) = (ext_id.to_string(), url.to_string());
        on_live(WAIT, move |l| {
            l.downloads_cancel_of(&ext, &url);
            Ok(json!({}))
        })
    }
    fn progress(&self, ext_id: &str, fraction: Option<f64>, text: &str, done: bool) {
        let (ext, text) = (ext_id.to_string(), text.to_string());
        post(move |l| l.modman_progress(&ext, fraction, &text, done));
    }
    fn nexus(&self, _ext_id: &str, what: &str, params: &Value) -> Result<Value, WorkError> {
        let (what, params) = (what.to_string(), params.clone());
        // the UI thread checks the call and hands it to the API worker, which answers on `tx` itself
        let (tx, rx) = mpsc::sync_channel(1);
        let back = tx.clone();
        let gone = Arc::new(AtomicBool::new(false));
        let g = gone.clone();
        post(move |l| {
            if g.load(Ordering::SeqCst) {
                return;
            }
            if let Err(e) = l.ext_nexus(&what, &params, &tx) {
                let _ = back.send(Err(e));
            }
        });
        match rx.recv_timeout(WAIT_NEXUS) {
            Ok(r) => r,
            Err(RecvTimeoutError::Timeout) => {
                gone.store(true, Ordering::SeqCst);
                Err(WorkError::Unavailable(LATE.into()))
            }
            Err(RecvTimeoutError::Disconnected) => Err(WorkError::Unavailable(
                "Nexus Mods is not available in this run".into(),
            )),
        }
    }
    fn mods_update(&self, ext_id: &str, params: &Value) -> Result<Value, WorkError> {
        let (ext, params) = (ext_id.to_string(), params.clone());
        on_live(WAIT, move |l| l.mods_updated(&ext, &params))
    }
}

/// The checked parameters of a `host.nexus.*` call, as the API worker takes them.
#[derive(Debug, Default, Clone)]
pub(super) struct NexusParams {
    /// the game's domain name on the site ("cyberpunk2077")
    pub domain: String,
    /// `mod` the mod's page number, `files` the global id of a mod, `link` a file's id, `game_of` a game's name
    pub id: String,
    /// `search` the words
    pub text: String,
    pub sort: Option<(&'static str, &'static str)>,
    /// `search` with the sort "trending": the site's own feed
    pub trending: bool,
    pub adult: bool,
    pub cursor: Option<String>,
}

fn invalid(what: &str) -> WorkError {
    WorkError::Invalid(what.to_string())
}

/// A string parameter, plain (no control, bidi, zero-width or other unshowable characters), at most `most`
/// characters; "" when absent.
fn plain(p: &Value, k: &str, most: usize) -> Result<String, WorkError> {
    match p.get(k) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.chars().count() > most {
                return Err(invalid(&format!("{k}: at most {most} characters")));
            }
            if lco_ext::host::plain_text(s, most) != s {
                return Err(invalid(&format!("{k}: plain text only")));
            }
            Ok(s.to_string())
        }
        Some(_) => Err(invalid(&format!("{k}: a string"))),
    }
}

/// A number the site uses as an id: digits, as text or as a number.
fn site_id(p: &Value, k: &str) -> Result<String, WorkError> {
    let s = match p.get(k) {
        Some(Value::Number(n)) if n.as_u64().is_some() => n.as_u64().unwrap().to_string(),
        Some(Value::String(s)) => s.trim().to_string(),
        _ => String::new(),
    };
    if s.is_empty() || s.len() > 12 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(&format!("{k}: the site's number")));
    }
    Ok(s)
}

/// A game's domain name on the site: lower-case letters, digits, "-" and "_".
fn domain(p: &Value) -> Result<String, WorkError> {
    let d = plain(p, "domain", 64)?;
    if d.is_empty()
        || !d
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(invalid(
            "domain: a game's domain name on the site (\"cyberpunk2077\")",
        ));
    }
    Ok(d)
}

/// A plain name for a folder or a file under the download folder: no path parts, not hidden.
fn plain_name(p: &Value, k: &str, most: usize) -> Result<String, WorkError> {
    let s = plain(p, k, most)?;
    if !s.is_empty()
        && (s.starts_with('.') || s.contains('/') || s.contains('\\') || s.contains('\0'))
    {
        return Err(invalid(&format!("{k}: one plain name, no path")));
    }
    Ok(s)
}

impl NexusParams {
    /// The call's parameters checked; the console's adult setting is a ceiling: an extension's `adult` can only
    /// narrow it (false), never widen it.
    pub(super) fn of(what: &str, p: &Value, adult: bool) -> Result<NexusParams, WorkError> {
        let mut out = NexusParams {
            adult: adult && p.get("adult").and_then(|a| a.as_bool()).unwrap_or(true),
            ..Default::default()
        };
        match what {
            "search" => {
                out.domain = domain(p)?;
                out.text = plain(p, "text", 200)?;
                let cursor = plain(p, "cursor", 512)?;
                out.cursor = (!cursor.is_empty()).then_some(cursor);
                match plain(p, "sort", 24)?.as_str() {
                    "" => {}
                    "trending" => out.trending = true,
                    "latest" => out.sort = Some(("new", "desc")),
                    "updated" => out.sort = Some(("updated", "desc")),
                    "endorsed" => out.sort = Some(("endorsements", "desc")),
                    "downloads" => out.sort = Some(("downloads", "desc")),
                    _ => {
                        return Err(invalid(
                            "sort: \"trending\" | \"latest\" | \"updated\" | \"endorsed\" | \"downloads\"",
                        ));
                    }
                }
            }
            "mod" => {
                out.domain = domain(p)?;
                out.id = site_id(p, "mod_id")?;
            }
            "files" => out.id = site_id(p, "id")?,
            "link" => {
                out.domain = domain(p)?;
                // `file_id` as the docs say; `id` too, since that is the name NexusFile gives the same number
                out.id = match site_id(p, "file_id") {
                    Ok(id) => id,
                    Err(e) => site_id(p, "id").map_err(|_| e)?,
                };
            }
            "game_of" => {
                out.text = plain(p, "name", 200)?;
                if out.text.is_empty() {
                    return Err(invalid("game_of: game_key or name"));
                }
            }
            _ => return Err(invalid("no such call")),
        }
        Ok(out)
    }
}

/// A mod as an extension sees it (protocol.md 8.6): `id` the site's global id, `mod_id` the page number.
fn mod_json(m: &ModRow) -> Value {
    json!({
        "id": m.id, "mod_id": m.game_id, "domain": m.domain, "name": m.name, "summary": m.summary,
        "version": m.version, "author": m.author, "category": m.category, "thumbnail": m.thumbnail,
        "adult": m.adult, "endorsements": m.endorsements, "downloads": m.downloads, "size_kb": m.size_kb,
        "created": m.created, "updated": m.updated,
    })
}

/// A file as an extension sees it: `id` is what `host.nexus.link` takes.
fn file_json(f: &FileRow) -> Value {
    json!({
        "id": f.game_id, "uid": f.id, "file_id": f.file_id, "file_name": f.file_name, "name": f.name,
        "version": f.version, "category": f.category, "uploaded": f.uploaded, "primary": f.primary,
        "manager_ok": f.manager_ok, "cleared": f.cleared, "scan": f.scan, "size": f.size,
        "downloads": f.downloads, "description": f.description,
    })
}

fn game_json(g: &Game) -> Value {
    json!({"domain": g.domain, "name": g.name, "id": g.id, "mods": g.mods})
}

/// The call on the API worker's thread (the client holds the key).
pub(super) fn nexus_call(
    client: &Client,
    what: &str,
    p: &NexusParams,
) -> Result<Value, SourceError> {
    Ok(match what {
        "search" if p.trending => {
            let mods = client.trending(&p.domain)?;
            json!({"mods": mods.iter().map(mod_json).collect::<Vec<_>>(), "next": Value::Null, "total": mods.len()})
        }
        "search" => {
            let page = client.search(&Query {
                domain: p.domain.clone(),
                text: p.text.clone(),
                sort: p.sort,
                adult: p.adult,
                cursor: p.cursor.clone(),
            })?;
            json!({"mods": page.mods.iter().map(mod_json).collect::<Vec<_>>(), "next": page.next, "total": page.total})
        }
        "mod" => {
            let m = client.mod_page(&p.domain, &p.id)?;
            json!({
                "mod": mod_json(&m.row), "description": m.description, "picture": m.picture, "tags": m.tags,
                "uploader": m.uploader, "views": m.views, "unique_downloads": m.unique_downloads, "status": m.status,
            })
        }
        "files" => {
            let l = client.files(&p.id)?;
            json!({"files": l.rows.iter().map(file_json).collect::<Vec<_>>(), "partial": l.partial})
        }
        "link" => {
            let l = client.download_links(&p.domain, &p.id).map_err(|e| match e {
                SourceError::Unauthorized(_) => SourceError::Other(
                    "Nexus Mods gives a link only to a Premium member; a free member takes the file from the site's own button (open the file's page in the console's browser)".into(),
                ),
                e => e,
            })?;
            json!({
                "links": l.links.iter().map(|(n, u)| json!({"name": n, "url": u})).collect::<Vec<_>>(),
                "expires": l.expires,
            })
        }
        "game_of" => {
            let games = client.find_games(&p.text)?;
            match best_match(&p.text, &games) {
                Some(i) => game_json(&games[i]),
                None => json!({}),
            }
        }
        _ => json!({}),
    })
}

/// A download as an extension sees it (`host.downloads.list`, `downloads.done`).
pub(super) fn record_json(r: &dl::Record) -> Value {
    json!({
        "url": r.url, "name": r.name, "detail": r.detail,
        "state": serde_json::to_value(r.state).unwrap_or(Value::Null),
        "path": r.path, "total": r.total, "done": r.done, "speed": r.speed, "error": r.error,
        "added_at": r.added_at, "finished_at": r.finished_at,
    })
}

impl Live {
    /// `host.downloads.add`: the file goes into the queue under the extension's name (the host checked the address
    /// against the extension's network list already). The Downloads page always says whose it is: the detail starts
    /// with the extension's name, whatever it sent. One toast per add names the extension too (the host lets an
    /// extension add a burst of 3, then one every 5 s).
    pub(super) fn ext_downloads_add(
        self: &Rc<Live>,
        ext: &str,
        req: &Value,
    ) -> Result<Value, WorkError> {
        let url = plain(req, "url", 2048)?;
        if !url.starts_with("https://") || url.len() < 12 || url.contains(' ') {
            return Err(invalid("url: an https address"));
        }
        let name = plain(req, "name", 200)?;
        let detail = plain(req, "detail", 200)?;
        let sub_dir = plain_name(req, "sub_dir", 64)?;
        let file_name = plain_name(req, "file_name", 200)?;
        if sub_dir == ".." || file_name == ".." {
            return Err(invalid("sub_dir, file_name: one plain name"));
        }
        let who = self.ext_name(ext);
        let detail: String = if detail.is_empty() {
            who.clone()
        } else {
            format!("{who}: {detail}").chars().take(200).collect()
        };
        let shown = if name.is_empty() {
            "a file"
        } else {
            name.as_str()
        }
        .to_string();
        let sent = self.downloads_add_for(AddRequest {
            url: url.clone(),
            name,
            detail,
            sub_dir,
            file_name,
            headers: vec![],
            art: String::new(),
            owner: ext.to_string(),
            ..Default::default()
        });
        if !sent {
            return Err(WorkError::Unavailable(
                "the console has no download engine (aria2c was not found)".into(),
            ));
        }
        self.toast(&format!("{who} is downloading {shown}"));
        Ok(json!({"url": url}))
    }

    /// `host.downloads.list`: the extension's own, as the queue keeps them (also from earlier runs).
    pub(super) fn ext_downloads_list(&self, ext: &str) -> Value {
        let list: Vec<Value> = self
            .downloads_records_of(ext)
            .iter()
            .map(record_json)
            .collect();
        json!({"downloads": list})
    }

    /// `host.nexus.<what>`: checked here, answered by the API worker on `reply` (or at once for a known game).
    pub(super) fn ext_nexus(
        self: &Rc<Live>,
        what: &str,
        params: &Value,
        reply: &mpsc::SyncSender<Result<Value, WorkError>>,
    ) -> Result<(), WorkError> {
        if what == "game_of" && params.get("game_key").is_some() {
            // a library game's key only: the mapping is not an oracle on keys the extension guesses
            let key = plain(params, "game_key", 256)?;
            if !self.rows.borrow().iter().any(|r| r.key == key) {
                return Err(invalid("game_key: no such game in the library"));
            }
            let v = match self.nexus_mapping(&key) {
                Some((domain, name)) => json!({"domain": domain, "name": name, "id": ""}),
                None => json!({}),
            };
            let _ = reply.send(Ok(v));
            return Ok(());
        }
        let p = NexusParams::of(what, params, self.nexus_adult())?;
        if self.trial {
            return Err(WorkError::Unavailable(
                "Nexus Mods is not available in this run".into(),
            ));
        }
        self.nexus_ext_call(what.to_string(), p, reply.clone())
    }

    /// An extension's name for the user (its id when the host does not know it).
    pub(super) fn ext_name(&self, ext: &str) -> String {
        self.ext_host()
            .and_then(|h| h.info(ext))
            .map(|i| i.name)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| ext.to_string())
    }

    /// Downloads of extensions ended: each owner hears `downloads.done` (off the UI thread: the host may start it).
    /// A mod file Foyer itself puts into a game is not told: it goes in line for its game.
    pub(super) fn ext_downloads_ended(self: &Rc<Live>, ended: Vec<dl::Record>) {
        let (mine, ended): (Vec<_>, Vec<_>) = ended.into_iter().partition(|r| self.modman_owns(r));
        if !mine.is_empty() {
            self.modman_due();
        }
        if ended.is_empty() {
            return;
        }
        let Some(host) = self.ext_host() else {
            return;
        };
        let spawned = std::thread::Builder::new()
            .name("ext-downloads".into())
            .spawn(move || {
                for r in ended {
                    host.emit_download_done(&r.owner, record_json(&r));
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("extensions: no worker for downloads.done: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nexus_parameters_are_checked() {
        let p = NexusParams::of(
            "search",
            &json!({"domain": "cyberpunk2077", "text": " cet ", "sort": "latest"}),
            false,
        )
        .unwrap();
        assert_eq!(
            (p.domain.as_str(), p.text.as_str(), p.sort),
            ("cyberpunk2077", "cet", Some(("new", "desc")))
        );
        assert!(!p.adult);
        assert!(
            NexusParams::of(
                "search",
                &json!({"domain": "cyberpunk2077", "sort": "trending"}),
                true
            )
            .unwrap()
            .trending
        );
        for bad in [
            json!({"domain": "Cyber Punk"}),
            json!({"domain": "cyberpunk2077", "sort": "best"}),
            json!({"domain": "cyberpunk2077", "text": "x\u{7}"}),
            json!({}),
        ] {
            assert!(NexusParams::of("search", &bad, false).is_err(), "{bad}");
        }
        assert_eq!(
            NexusParams::of("mod", &json!({"domain": "skyrim", "mod_id": 107}), false)
                .unwrap()
                .id,
            "107"
        );
        assert!(
            NexusParams::of(
                "mod",
                &json!({"domain": "skyrim", "mod_id": "107; drop"}),
                false
            )
            .is_err()
        );
        assert!(NexusParams::of("files", &json!({"id": "-1"}), false).is_err());
        assert!(
            NexusParams::of("link", &json!({"domain": "skyrim", "file_id": "99"}), false).is_ok()
        );
        assert!(NexusParams::of("game_of", &json!({}), false).is_err());
        assert!(NexusParams::of("steal", &json!({}), false).is_err());
    }

    #[test]
    fn a_download_request_takes_plain_names_only() {
        assert_eq!(
            plain_name(&json!({"sub_dir": "Cyberpunk 2077"}), "sub_dir", 64).unwrap(),
            "Cyberpunk 2077"
        );
        for bad in ["../x", ".hidden", "a/b", "a\\b"] {
            assert!(
                plain_name(&json!({"sub_dir": bad}), "sub_dir", 64).is_err(),
                "{bad}"
            );
        }
        assert!(plain(&json!({"name": "x".repeat(201)}), "name", 200).is_err());
    }

    #[test]
    fn the_json_of_a_mod_and_a_file_names_the_ids_the_calls_take() {
        let m = ModRow {
            id: "101".into(),
            game_id: "3229".into(),
            domain: "cyberpunk2077".into(),
            name: "CET".into(),
            ..Default::default()
        };
        let v = mod_json(&m);
        assert_eq!(
            (v["id"].as_str(), v["mod_id"].as_str()),
            (Some("101"), Some("3229"))
        );
        let f = FileRow {
            id: "55".into(),
            game_id: "7700".into(),
            file_id: "12".into(),
            ..Default::default()
        };
        let v = file_json(&f);
        assert_eq!(
            (v["id"].as_str(), v["uid"].as_str(), v["file_id"].as_str()),
            (Some("7700"), Some("55"), Some("12"))
        );
    }
}
