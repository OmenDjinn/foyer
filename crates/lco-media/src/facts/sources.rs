//! The pages that know a game, each as a source of the same service the extensions use. Which they are and what they say is the business
//! of the part `details` (`lco_details`); here is who asks for it: the network, the cache, and the user's keys, which go to
//! IGDB alone. SPDX-License-Identifier: GPL-3.0-only
use super::net::Net;
use super::text::plain;
use lco_details::{Ask, Host, No, Set, pages};
use lco_ext::cache::{Cache, Lookup};
use lco_ext::merge::FieldValue;
use lco_ext::registry::{GameRef, MetaAnswer, MetaRequest, MetadataSource, SourceError};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

pub use lco_details::pages::{DAY, WEEK, appid, date, grouped};

/// The only place the user's keys of IGDB are sent to, beside the one that gives a token for them.
const IGDB: &str = "https://api.igdb.com/";

/// What IGDB gave for the user's keys: the keys, the token, and until when it counts.
struct Token {
    keys: (String, String),
    text: String,
    until: i64,
}

/// Who asks the pages for the part `details`.
pub struct Asker {
    pub net: Arc<Net>,
    cache: Option<Arc<Cache>>,
    /// the file with the user's own keys of IGDB
    keys: Option<PathBuf>,
    token: Mutex<Option<Token>>,
}

/// It asks for one question.
struct Once<'a> {
    a: &'a Asker,
    stop: &'a dyn Fn() -> bool,
    tell: &'a dyn Fn(Value),
}

fn no(e: SourceError) -> No {
    match e {
        SourceError::NotFound => No::NotFound,
        SourceError::Unauthorized(t) => No::Unauthorized(t),
        SourceError::RateLimited(s) => No::RateLimited(s),
        SourceError::Unavailable(t) => No::Unavailable(t),
        SourceError::Denied(t) => No::Denied(t),
        SourceError::Crashed(t) | SourceError::Other(t) => No::Other(t),
        SourceError::Cancelled => No::Stopped,
    }
}
fn error(n: No) -> SourceError {
    match n {
        No::NotFound => SourceError::NotFound,
        No::Unauthorized(t) => SourceError::Unauthorized(t),
        No::RateLimited(s) => SourceError::RateLimited(s),
        No::Unavailable(t) => SourceError::Unavailable(t),
        No::Denied(t) => SourceError::Denied(t),
        No::Other(t) => SourceError::Other(t),
        No::Stopped => SourceError::Cancelled,
    }
}

impl Host for Once<'_> {
    fn send(&self, ask: &Ask) -> Result<String, No> {
        let mut headers: Vec<(&str, &str)> = ask
            .headers
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let ours = match ask.key.as_str() {
            "" => None,
            "igdb" if ask.url.starts_with(IGDB) => Some(self.a.token().map_err(no)?),
            k => return Err(No::Denied(format!("the key {k} does not belong there"))),
        };
        if let Some((id, token)) = &ours {
            headers.extend([
                ("Client-ID", id.as_str()),
                ("Authorization", token.as_str()),
            ]);
        }
        let body = ask.body.as_deref();
        let r = self
            .a
            .net
            .page(&ask.url, &headers, body, ask.patient, ask.large, self.stop);
        if ours.is_some() && matches!(r, Err(SourceError::Unauthorized(_))) {
            *self.a.token.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        r.map_err(no)
    }
    fn kept(&self, name: &str) -> Option<(Value, bool)> {
        let c = self.a.cache.as_ref()?;
        match c.get(&format!("nxe.{name}"), 1, "list", "", "", now()) {
            Lookup::Fresh(v) => Some((v, true)),
            Lookup::Stale(v) => Some((v, false)),
            _ => None,
        }
    }
    fn keep(&self, name: &str, v: &Value, ttl_s: i64) {
        if let Some(c) = &self.a.cache {
            c.put_ok(&format!("nxe.{name}"), 1, "list", "", "", v, ttl_s, now());
        }
    }
    fn tell(&self, v: Value) {
        (self.tell)(v);
    }
    fn stopped(&self) -> bool {
        (self.stop)()
    }
}

impl Asker {
    pub fn new(net: Arc<Net>, cache: Option<Arc<Cache>>, keys: Option<PathBuf>) -> Asker {
        Asker {
            net,
            cache,
            keys,
            token: Mutex::default(),
        }
    }
    /// One question (`lco_details::answer` lists them).
    pub fn ask<T: DeserializeOwned>(&self, what: &str, with: &Value) -> Result<T, SourceError> {
        self.ask_while(what, with, &|| false, &|_| {})
    }
    /// The same, until `stop` says so; `tell` gets what is known before the rest.
    pub fn ask_while<T: DeserializeOwned>(
        &self,
        what: &str,
        with: &Value,
        stop: &dyn Fn() -> bool,
        tell: &dyn Fn(Value),
    ) -> Result<T, SourceError> {
        lco_details::ask(
            &Once {
                a: self,
                stop,
                tell,
            },
            what,
            with,
        )
        .map_err(error)
    }
    fn secrets(&self) -> Option<(String, String)> {
        secrets(self.keys.as_ref()?)
    }
    /// The user's id at IGDB, and what is said with every question there.
    fn token(&self) -> Result<(String, String), SourceError> {
        let (id, secret) = self
            .secrets()
            .ok_or_else(|| SourceError::Unauthorized("no keys".into()))?;
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        let t = match token.as_ref() {
            Some(t) if t.until > now() && t.keys.0 == id && t.keys.1 == secret => t.text.clone(),
            _ => {
                let (text, left) = new_token(&self.net, &id, &secret)?;
                *token = Some(Token {
                    keys: (id.clone(), secret),
                    text: text.clone(),
                    until: now() + left - 60,
                });
                text
            }
        };
        Ok((id, format!("Bearer {t}")))
    }
}

struct Source {
    at: lco_details::Source,
    asker: Arc<Asker>,
    /// the user lets the Xbox store be asked
    xbox: Arc<AtomicBool>,
}

/// All of this version, the most trusted first. `xbox`: the Xbox store is one.
pub fn all(set: &Set, asker: &Arc<Asker>, xbox: &Arc<AtomicBool>) -> Vec<Arc<dyn MetadataSource>> {
    let of = |s: &lco_details::Source| {
        Arc::new(Source {
            at: s.clone(),
            asker: asker.clone(),
            xbox: xbox.clone(),
        }) as Arc<dyn MetadataSource>
    };
    set.sources.iter().map(of).collect()
}

/// A source that is not asked; what it said before still counts.
struct Saved(Arc<dyn MetadataSource>);

impl MetadataSource for Saved {
    fn id(&self) -> &str {
        self.0.id()
    }
    fn priority(&self) -> i64 {
        self.0.priority()
    }
    fn fields(&self) -> Vec<String> {
        self.0.fields()
    }
    fn provides_ids(&self) -> Vec<String> {
        self.0.provides_ids()
    }
    fn match_ids(&self) -> Vec<String> {
        self.0.match_ids()
    }
    fn media_roles(&self) -> Vec<String> {
        self.0.media_roles()
    }
    fn wants(&self, game: &GameRef, known: &BTreeMap<String, String>) -> bool {
        self.0.wants(game, known)
    }
    fn available(&self) -> bool {
        false
    }
    fn fetch(&self, _: &MetaRequest, _: Option<&AtomicBool>) -> Result<MetaAnswer, SourceError> {
        Err(SourceError::NotFound)
    }
}

/// The same source, or only what it said before when it may take long. A name is looked for after Wikidata, which knows
/// better, and the Xbox store is asked once nobody knew Steam's number.
pub fn unhurried(set: &Set, s: &Arc<dyn MetadataSource>) -> Arc<dyn MetadataSource> {
    match set.sources.iter().any(|x| x.slow && x.id == s.id()) {
        true => Arc::new(Saved(s.clone())),
        false => s.clone(),
    }
}

pub use crate::data::now;

/// Games that run on this computer, not on a console of old.
pub fn on_pc(runner: &str) -> bool {
    matches!(runner, "wine" | "linux" | "steam" | "flatpak")
}

/// What stands in the file of the keys.
pub fn key_table(keys: &Path) -> toml::Table {
    let t = std::fs::read_to_string(keys).unwrap_or_default();
    t.parse().unwrap_or_default()
}

/// Writes one of the keys, or removes it. Nobody else may read the file.
pub fn keep_key(keys: &Path, k: &str, v: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut t = key_table(keys);
    if v.is_empty() {
        t.remove(k);
    } else {
        t.insert(k.into(), v.into());
    }
    if let Some(d) = keys.parent() {
        std::fs::create_dir_all(d)?;
    }
    let new = keys.with_extension("toml.new");
    let _ = std::fs::remove_file(&new);
    let mut o = std::fs::OpenOptions::new();
    let mut f = o.write(true).create_new(true).mode(0o600).open(&new)?;
    f.write_all(t.to_string().as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&new, keys)
}

/// The user's keys of IGDB, from their file.
pub fn secrets(keys: &Path) -> Option<(String, String)> {
    let t: toml::Table = std::fs::read_to_string(keys).ok()?.parse().ok()?;
    let of = |k: &str| {
        let v = t.get(k)?.as_str()?.trim().to_string();
        (!v.is_empty() && v.bytes().all(|c| c.is_ascii_alphanumeric())).then_some(v)
    };
    Some((of("client_id")?, of("client_secret")?))
}

/// A token for the keys, and for how many seconds. `Unauthorized` when they are not right.
pub fn new_token(net: &Net, id: &str, secret: &str) -> Result<(String, i64), SourceError> {
    let v = net
        .post(
            "https://id.twitch.tv/oauth2/token",
            &[("Content-Type", "application/x-www-form-urlencoded")],
            &format!("client_id={id}&client_secret={secret}&grant_type=client_credentials"),
        )
        // it says "bad request" of an id it does not know
        .map_err(|e| match e {
            SourceError::Unavailable(e) if e.starts_with("answer 400") => {
                SourceError::Unauthorized(e)
            }
            e => e,
        })?;
    let t = v["access_token"]
        .as_str()
        .filter(|t| !t.is_empty() && t.bytes().all(|c| c.is_ascii_alphanumeric()))
        .ok_or_else(|| SourceError::Unauthorized("no token".into()))?;
    Ok((t.to_string(), v["expires_in"].as_i64().unwrap_or(3600)))
}

impl Source {
    fn needs(&self, what: &str) -> bool {
        self.at.needs.iter().any(|n| n == what)
    }
}

impl MetadataSource for Source {
    fn id(&self) -> &str {
        &self.at.id
    }
    fn priority(&self) -> i64 {
        self.at.priority
    }
    fn ttl_s(&self) -> i64 {
        self.at.ttl_s
    }
    fn fields(&self) -> Vec<String> {
        self.at.fields.clone()
    }
    fn provides_ids(&self) -> Vec<String> {
        self.at.ids.clone()
    }
    fn match_ids(&self) -> Vec<String> {
        self.at.by.clone()
    }
    fn media_roles(&self) -> Vec<String> {
        self.at.media.clone()
    }
    fn wants(&self, game: &GameRef, known: &BTreeMap<String, String>) -> bool {
        let steam = known.contains_key("steam_appid");
        self.at.needs.iter().all(|n| match n.as_str() {
            "steam" => steam,
            "no-steam" => !steam,
            "pc" => on_pc(&game.runner),
            "name" => !plain(&game.name).is_empty(),
            "slug" => !game.slug.is_empty(),
            "allowed:xbox" => self.xbox.load(SeqCst),
            // (the user's keys say whether it is there at all)
            n => n == "key:igdb",
        })
    }
    fn available(&self) -> bool {
        !self.needs("key:igdb") || self.asker.secrets().is_some()
    }
    fn fetch(&self, r: &MetaRequest, _: Option<&AtomicBool>) -> Result<MetaAnswer, SourceError> {
        let g = pages::Game {
            name: r.game.name.clone(),
            slug: r.game.slug.clone(),
            year: r.game.year,
            steam: r.known.get("steam_appid").cloned(),
        };
        let a: pages::Answer = self.asker.ask(&self.at.id, &json!(g))?;
        let field = |(id, f): (String, pages::Field)| {
            let f = FieldValue {
                value: f.value,
                kind: f.kind,
                secondary: f.secondary,
                url: f.url,
                ..FieldValue::default()
            };
            (id, f)
        };
        // (a picture that nobody may fetch is none)
        let asked = |v: &Value| v["url"].as_str().is_some_and(super::trailer::asked);
        let media = a.media.into_iter().map(|(role, mut l)| {
            l.retain(asked);
            (role, l)
        });
        Ok(MetaAnswer {
            fields: a.fields.into_iter().map(field).collect(),
            media: media.filter(|(_, l)| !l.is_empty()).collect(),
            ids: a.ids,
            ttl_s: a.ttl_s,
            ..MetaAnswer::default()
        })
    }
}
