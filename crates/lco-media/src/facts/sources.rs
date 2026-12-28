//! The pages that know a game, each as a source of the same service the extensions use.
//! SPDX-License-Identifier: GPL-3.0-only
use super::net::{Net, enc};
use super::text::{line, plain, short_name};
use super::trailer;
use lco_ext::cache::{Cache, Lookup};
use lco_ext::merge::FieldValue;
use lco_ext::registry::{GameRef, MetaAnswer, MetaRequest, MetadataSource, SourceError};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

pub const WEEK: i64 = 604_800;
pub const DAY: i64 = 86_400;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Steam,
    Proton,
    AntiCheat,
    Igdb,
    Xbox,
    Wikidata,
    Lutris,
    Name,
}

struct Source {
    page: Page,
    net: Arc<Net>,
    cache: Arc<Cache>,
    /// the user's own keys of IGDB
    keys: Option<PathBuf>,
    token: Mutex<Option<Token>>,
    /// the user lets the Xbox store be asked
    xbox: Arc<AtomicBool>,
}

/// What IGDB gave for the user's keys: the keys, the token, and until when it counts.
struct Token {
    keys: (String, String),
    text: String,
    until: i64,
}

/// All of them, the most trusted first. `keys` is the file with the user's keys of IGDB; `xbox`: the Xbox store is one.
pub fn all(
    net: &Arc<Net>,
    cache: &Arc<Cache>,
    keys: &Path,
    xbox: &Arc<AtomicBool>,
) -> Vec<Arc<dyn MetadataSource>> {
    [
        Page::Steam,
        Page::Proton,
        Page::AntiCheat,
        Page::Igdb,
        Page::Wikidata,
        Page::Lutris,
        Page::Name,
        Page::Xbox,
    ]
    .into_iter()
    .map(|page| {
        Arc::new(Source {
            page,
            net: net.clone(),
            cache: cache.clone(),
            keys: (page == Page::Igdb).then(|| keys.to_path_buf()),
            token: Mutex::default(),
            xbox: xbox.clone(),
        }) as Arc<dyn MetadataSource>
    })
    .collect()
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
pub fn unhurried(s: &Arc<dyn MetadataSource>) -> Arc<dyn MetadataSource> {
    if matches!(s.id(), "wikidata" | "storename" | "xbox") {
        Arc::new(Saved(s.clone()))
    } else {
        s.clone()
    }
}

pub use crate::data::now;

/// Games that run on this computer, not on a console of old.
pub fn on_pc(runner: &str) -> bool {
    matches!(runner, "wine" | "linux" | "steam" | "flatpak")
}

/// Steam's number of a game: shortcuts made by the user have a large one of their own, which no page knows.
pub fn appid(t: &str) -> Option<String> {
    t.parse::<u32>()
        .ok()
        .filter(|n| *n > 0 && *n < 0x8000_0000)
        .map(|n| n.to_string())
}

pub fn date(unix: i64) -> String {
    let (y, m, d) = lco_base::civil_from_days(unix.div_euclid(DAY));
    format!("{y:04}-{m:02}-{d:02}")
}

fn put(a: &mut MetaAnswer, id: &str, value: Value) {
    a.fields.insert(
        id.into(),
        FieldValue {
            value,
            ..Default::default()
        },
    );
}

fn own(a: &mut MetaAnswer, id: &str, kind: &str, value: Value, second: Option<String>) {
    a.fields.insert(
        id.into(),
        FieldValue {
            value,
            kind: Some(kind.into()),
            secondary: second.filter(|s| !s.is_empty()),
            ..Default::default()
        },
    );
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(|t| line(t, 1900)).filter(|t| !t.is_empty())
}

fn names(v: &Value, key: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in v.as_array().into_iter().flatten() {
        let Some(n) = (if key.is_empty() {
            x.as_str()
        } else {
            x[key].as_str()
        }) else {
            continue;
        };
        let n = line(n, 120);
        if !n.is_empty() && !out.contains(&n) && out.len() < 12 {
            out.push(n);
        }
    }
    out
}

fn list(a: &mut MetaAnswer, id: &str, v: Vec<String>) {
    if !v.is_empty() {
        put(a, id, json!(v));
    }
}

fn picture(a: &mut MetaAnswer, role: &str, url: String) {
    if Net::knows(&url) {
        a.media
            .entry(role.into())
            .or_default()
            .push(json!({ "url": url }));
    }
}

/// A page a trailer is made from.
fn film(a: &mut MetaAnswer, url: String) {
    a.media
        .entry("trailer".into())
        .or_default()
        .push(json!({ "url": url }));
}

/// The file of a picture or a video as the page names it: no way up, nothing but a path.
fn path_ok(p: &str) -> bool {
    let p = p.split('?').next().unwrap_or("");
    !p.is_empty()
        && !p.contains("..")
        && !p.contains("//")
        && !p.starts_with('/')
        && p.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c))
}

impl Source {
    fn steam(&self, id: &str) -> Result<MetaAnswer, SourceError> {
        let ask = json!({
            "ids": [{"appid": id.parse::<u32>().unwrap_or(0)}],
            "context": {"language": "english", "country_code": "US"},
            "data_request": {
                "include_release": true, "include_platforms": true, "include_reviews": true,
                "include_basic_info": true, "include_trailers": true, "include_screenshots": true
            }
        });
        let v = self.net.json(&format!(
            "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
            enc(&ask.to_string())
        ))?;
        let mut a = MetaAnswer::default();
        let item = &v["response"]["store_items"][0];
        if item["success"].as_i64() == Some(1) {
            steam_item(&mut a, item);
        }
        // more of it: a page with a tighter gate, so it may fail without taking the rest with it
        let more = self.net.json(&format!(
            "https://store.steampowered.com/api/appdetails?appids={id}&l=english&cc=us"
        ));
        match more {
            Ok(v) => {
                if v[id]["success"].as_bool() == Some(true) {
                    steam_details(&mut a, &v[id]["data"]);
                }
            }
            Err(e) if a.fields.is_empty() => return Err(e),
            Err(_) => a.ttl_s = Some(3600),
        }
        if a.fields.is_empty() {
            return Err(SourceError::NotFound);
        }
        Ok(a)
    }

    fn proton(&self, id: &str) -> Result<MetaAnswer, SourceError> {
        let v = self.net.json(&format!(
            "https://www.protondb.com/api/v1/reports/summaries/{id}.json"
        ))?;
        let tier = v["tier"].as_str().unwrap_or("").to_lowercase();
        if !matches!(
            tier.as_str(),
            "platinum" | "gold" | "silver" | "bronze" | "borked"
        ) {
            return Err(SourceError::NotFound);
        }
        let mut a = MetaAnswer::default();
        let n = v["total"].as_u64().unwrap_or(0);
        a.fields.insert(
            "protondb_tier".into(),
            FieldValue {
                value: json!(tier),
                secondary: (n > 0).then(|| format!("{} reports", grouped(n))),
                url: Some(format!("https://www.protondb.com/app/{id}")),
                ..Default::default()
            },
        );
        Ok(a)
    }

    /// What is known of the anti-cheats: one list for all games, kept for a week with only what is read of it.
    fn anti_cheats(&self) -> Result<Value, SourceError> {
        let t = now();
        let key = ("nxe.anticheat", 1, "list", "", "");
        let (found, _) = self.cache.get_aged(key.0, key.1, key.2, key.3, key.4, t);
        let old = match found {
            Lookup::Fresh(v) => return Ok(v),
            Lookup::Stale(v) => Some(v),
            _ => None,
        };
        let got = self.net.json(
            "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/master/games.json",
        );
        match got {
            Ok(v) => {
                let mut m = Map::new();
                for g in v.as_array().into_iter().flatten() {
                    let (Some(id), Some(s)) =
                        (g["storeIds"]["steam"].as_str(), g["status"].as_str())
                    else {
                        continue;
                    };
                    m.insert(
                        id.to_string(),
                        json!([line(s, 40), names(&g["anticheats"], "").join(", ")]),
                    );
                }
                if m.is_empty() {
                    return Err(SourceError::Other("an empty list".into()));
                }
                let v = Value::Object(m);
                self.cache
                    .put_ok(key.0, key.1, key.2, key.3, key.4, &v, WEEK, t);
                Ok(v)
            }
            Err(e) => old.ok_or(e),
        }
    }
    fn anti_cheat(&self, id: &str) -> Result<MetaAnswer, SourceError> {
        let l = self.anti_cheats()?;
        let g = &l[id];
        let s = g[0].as_str().ok_or(SourceError::NotFound)?;
        let mut a = MetaAnswer::default();
        own(
            &mut a,
            "x.anticheat.status",
            "chip",
            json!(s),
            g[1].as_str().map(str::to_string),
        );
        Ok(a)
    }

    fn lutris(&self, slug: &str) -> Result<MetaAnswer, SourceError> {
        let v = self
            .net
            .json(&format!("https://lutris.net/api/games/{}", enc(slug)))?;
        let mut a = MetaAnswer::default();
        if let Some(y) = v["year"].as_i64().filter(|y| (1950..2100).contains(y)) {
            put(&mut a, "release_date", json!(y.to_string()));
        }
        if let Some(t) = text(&v["description"]) {
            put(&mut a, "short_description", json!(t));
        }
        list(&mut a, "genre", names(&v["genres"], "name"));
        let id = match &v["steamid"] {
            Value::Number(n) => appid(&n.to_string()),
            Value::String(s) => appid(s),
            _ => None,
        };
        if let Some(i) = id {
            a.ids.insert("steam_appid".into(), i);
        }
        Ok(a)
    }

    fn wikidata(&self, slug: &str, id: Option<&str>) -> Result<MetaAnswer, SourceError> {
        let (prop, v) = match id {
            Some(i) => ("P1733", i),
            None => ("P7597", slug),
        };
        if v.is_empty()
            || !v
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            return Err(SourceError::NotFound);
        }
        let q = format!(
            "SELECT ?steam ?devLabel ?pubLabel ?seriesLabel ?date WHERE {{ VALUES ?v {{ \"{v}\" }} ?item wdt:{prop} ?v . \
             OPTIONAL{{?item wdt:P1733 ?steam}} OPTIONAL{{?item wdt:P178 ?dev}} OPTIONAL{{?item wdt:P123 ?pub}} \
             OPTIONAL{{?item wdt:P179 ?series}} OPTIONAL{{?item wdt:P577 ?date}} \
             SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en\". }} }} LIMIT 60"
        );
        let v = self.net.json(&format!(
            "https://query.wikidata.org/sparql?format=json&query={}",
            enc(&q)
        ))?;
        let rows = v["results"]["bindings"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if rows.is_empty() {
            return Err(SourceError::NotFound);
        }
        let all = |key: &str| {
            let mut out: Vec<String> = vec![];
            for r in &rows {
                let Some(t) = r[key]["value"].as_str() else {
                    continue;
                };
                let t = line(t, 120);
                // an item without an English name is called by its number
                let number = t
                    .strip_prefix('Q')
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
                if !t.is_empty() && !number && !out.contains(&t) && out.len() < 6 {
                    out.push(t);
                }
            }
            out
        };
        let mut a = MetaAnswer::default();
        list(&mut a, "developer", all("devLabel"));
        list(&mut a, "publisher", all("pubLabel"));
        if let Some(s) = all("seriesLabel").first() {
            put(&mut a, "franchise", json!(s));
        }
        let first = rows
            .iter()
            .filter_map(|r| r["date"]["value"].as_str()?.get(..10).map(str::to_string))
            .filter(|d| d.len() == 10 && d.starts_with(|c: char| c.is_ascii_digit()))
            .min();
        if let Some(d) = first {
            put(
                &mut a,
                "release_date",
                json!(d.strip_suffix("-01-01").unwrap_or(&d)),
            );
        }
        if let Some(i) = rows
            .iter()
            .find_map(|r| appid(r["steam"]["value"].as_str()?))
        {
            a.ids.insert("steam_appid".into(), i);
        }
        Ok(a)
    }

    fn name(&self, name: &str) -> Result<MetaAnswer, SourceError> {
        let v = self.net.json(&format!(
            "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=us",
            enc(name)
        ))?;
        let want = plain(name);
        let id = v["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| plain(i["name"].as_str().unwrap_or("")) == want)
            .find_map(|i| appid(&i["id"].to_string()))
            .ok_or(SourceError::NotFound)?;
        let mut a = MetaAnswer::default();
        a.ids.insert("steam_appid".into(), id);
        Ok(a)
    }

    /// The trailers the Xbox store has of a game that is called just so. Its catalog needs no key.
    fn xbox(&self, name: &str) -> Result<MetaAnswer, SourceError> {
        const AT: &str = "https://displaycatalog.mp.microsoft.com/v7.0";
        const FOR: &str = "market=US&languages=en-US";
        let v = self.net.json(&format!(
            "{AT}/productFamilies/autosuggest?{FOR}&productFamilyNames=Games&query={}",
            enc(name)
        ))?;
        let want = plain(name);
        let ids: Vec<&str> = v["Results"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| r["Products"].as_array().into_iter().flatten())
            .filter(|p| plain(p["Title"].as_str().unwrap_or("")) == want)
            .filter_map(|p| p["ProductId"].as_str())
            .filter(|i| i.len() == 12 && i.bytes().all(|c| c.is_ascii_alphanumeric()))
            .take(3)
            .collect();
        if ids.is_empty() {
            return Err(SourceError::NotFound);
        }
        let v = self
            .net
            .json(&format!("{AT}/products?bigIds={}&{FOR}", ids.join(",")))?;
        let mut films: Vec<(bool, String)> = v["Products"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|p| {
                let l = p["LocalizedProperties"][0]["CMSVideos"].as_array();
                l.into_iter().flatten()
            })
            .filter_map(|f| {
                let called = f["Caption"].as_str().unwrap_or("").to_lowercase();
                let u = trailer::xbox_stream(f["HLS"].as_str()?)?;
                Some((!called.contains("trailer"), u))
            })
            .collect();
        // what is called a trailer before how to play it
        films.sort_by_key(|f| f.0);
        let mut a = MetaAnswer::default();
        for (_, u) in films.into_iter().take(4) {
            film(&mut a, u);
        }
        if a.media.is_empty() {
            return Err(SourceError::NotFound);
        }
        Ok(a)
    }

    fn secrets(&self) -> Option<(String, String)> {
        secrets(self.keys.as_ref()?)
    }
    /// What IGDB knows of a name. A search understands names, so the exact one is picked here.
    fn igdb(&self, name: &str, year: Option<i32>) -> Result<MetaAnswer, SourceError> {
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
        drop(token);
        let ask = |what: &str, body: &str| {
            let r = self.net.post(
                &format!("https://api.igdb.com/v4/{what}"),
                &[
                    ("Client-ID", id.as_str()),
                    ("Authorization", &format!("Bearer {t}")),
                    ("Accept", "application/json"),
                ],
                body,
            );
            if let Err(SourceError::Unauthorized(_)) = &r {
                *self.token.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            r
        };
        let search = |name: &str| -> Result<Vec<Value>, SourceError> {
            let said: String = name
                .chars()
                .filter(|c| !matches!(c, '"' | '\\' | ';' | '™' | '®' | '©') && !c.is_control())
                .map(|c| if matches!(c, '–' | '—') { '-' } else { c })
                .collect();
            let of = |more: &str, n: u32| {
                format!(
                    "search \"{said}\"; fields name,summary,first_release_date,genres.name,franchises.name,collections.name,\
                     involved_companies.company.name,involved_companies.developer,involved_companies.publisher,\
                     screenshots.image_id{more}; limit {n};"
                )
            };
            let v = match ask("games", &of(IGDB_MORE, 20)) {
                // a field it no longer has
                Err(SourceError::Unavailable(e)) if e.starts_with("answer 400") => {
                    ask("games", &of("", 20))
                }
                r => r,
            }?;
            Ok(v.as_array().cloned().unwrap_or_default())
        };
        let short = short_name(name);
        let wide = plain(&short) != plain(name) && !plain(&short).is_empty();
        let mut v = search(name)?;
        let mut hits = igdb_hits(&v, name, true);
        let mut exact = !hits.is_empty();
        if !exact && wide {
            hits = igdb_hits(&v, &short, false);
            if hits.is_empty() {
                let l = search(&short)?;
                v.extend(l);
                hits = igdb_hits(&v, name, true);
                exact = !hits.is_empty();
                if !exact {
                    hits = igdb_hits(&v, &short, false);
                }
            }
        }
        // the one of the year, then one that is more than a name
        hits.sort_by_key(|g| {
            let y = g["first_release_date"].as_i64().map(date);
            let of_year = year
                .zip(y)
                .is_some_and(|(a, b)| b.starts_with(&a.to_string()));
            (!of_year, g["screenshots"][0].is_null())
        });
        let g = *hits.first().ok_or(SourceError::NotFound)?;
        let mut a = MetaAnswer::default();
        if let Some(t) = text(&g["summary"]) {
            put(&mut a, "short_description", json!(t));
        }
        if let Some(d) = g["first_release_date"].as_i64() {
            put(&mut a, "release_date", json!(date(d)));
        }
        list(&mut a, "genre", names(&g["genres"], "name"));
        for (f, is) in [("developer", "developer"), ("publisher", "publisher")] {
            let l: Vec<Value> = g["involved_companies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| c[is].as_bool() == Some(true))
                .map(|c| c["company"].clone())
                .collect();
            list(&mut a, f, names(&Value::Array(l), "name"));
        }
        let series = names(&g["franchises"], "name")
            .into_iter()
            .chain(names(&g["collections"], "name"))
            .next();
        if let Some(s) = series {
            put(&mut a, "franchise", json!(s));
        }
        list(&mut a, "game_modes", names(&g["game_modes"], "name"));
        let rated = [
            ("aggregated_rating", "Critics", 1),
            ("rating", "Players", 5),
        ];
        for (k, who, least) in rated {
            let n = g[format!("{k}_count").as_str()].as_u64().unwrap_or(0);
            if let Some(r) = g[k].as_f64().filter(|r| *r > 0.0 && n >= least) {
                let of = if n == 1 { "review" } else { "reviews" };
                own(
                    &mut a,
                    "x.igdb.rating",
                    "rating",
                    json!(r.clamp(0.0, 100.0)),
                    Some(format!("{who}, {} {of}", grouped(n))),
                );
                break;
            }
        }
        // pictures of the game itself, then those drawn for it
        let shots = g["screenshots"].as_array().into_iter().flatten().take(12);
        let drawn = g["artworks"].as_array().into_iter().flatten().take(6);
        for s in shots.chain(drawn).take(16) {
            let i = s["image_id"].as_str().unwrap_or("");
            if path_ok(i) && !i.contains('/') {
                picture(
                    &mut a,
                    "screenshot",
                    format!("https://images.igdb.com/igdb/image/upload/t_1080p/{i}.jpg"),
                );
            }
        }
        let mut tubes: Vec<&Value> = g["videos"].as_array().into_iter().flatten().collect();
        tubes.sort_by_key(|v| {
            let n = v["name"].as_str().unwrap_or("").to_lowercase();
            !n.contains("trailer")
        });
        let tubes = tubes
            .into_iter()
            .filter_map(|v| trailer::tube_page(v["video_id"].as_str()?));
        for u in tubes.take(4) {
            film(&mut a, u);
        }
        // Steam's number, when there is no doubt that it is the same game
        if exact && hits.len() == 1 {
            let mut l: Vec<String> = g["external_games"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["external_game_source"].as_i64() == Some(1))
                .filter_map(|e| appid(e["uid"].as_str()?))
                .collect();
            l.sort();
            l.dedup();
            if let [one] = l.as_slice() {
                a.ids.insert("steam_appid".into(), one.clone());
            }
        }
        // how long it takes; without it the rest still stands
        if let Some(n) = g["id"].as_i64()
            && let Ok(t) = ask(
                "game_time_to_beats",
                &format!("fields hastily,normally,completely; where game_id = {n}; limit 1;"),
            )
        {
            for (f, k) in [
                ("hltb_main", "hastily"),
                ("hltb_plus", "normally"),
                ("hltb_complete", "completely"),
            ] {
                if let Some(s) = t[0][k].as_i64().filter(|s| *s > 0) {
                    put(&mut a, f, json!(s));
                }
            }
        }
        Ok(a)
    }
}

/// What newer answers of IGDB have beside the rest.
const IGDB_MORE: &str = ",alternative_names.name,artworks.image_id,game_modes.name,external_games.uid,\
    external_games.external_game_source,videos.video_id,videos.name,aggregated_rating,aggregated_rating_count,rating,rating_count";

/// Those that are called so; a second name counts when none has it as its first.
fn igdb_hits<'a>(v: &'a [Value], name: &str, others: bool) -> Vec<&'a Value> {
    let want = plain(name);
    let is = |n: &Value| n["name"].as_str().is_some_and(|n| plain(n) == want);
    let l: Vec<&Value> = v.iter().filter(|g| is(g)).collect();
    if !l.is_empty() || !others {
        return l;
    }
    let also = |g: &&Value| {
        g["alternative_names"]
            .as_array()
            .is_some_and(|l| l.iter().any(is))
    };
    v.iter().filter(also).collect()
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

pub fn grouped(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn compat(n: &Value) -> Option<&'static str> {
    match n.as_i64()? {
        3 => Some("Verified"),
        2 => Some("Playable"),
        1 => Some("Unsupported"),
        _ => None,
    }
}

fn steam_item(a: &mut MetaAnswer, i: &Value) {
    let b = &i["basic_info"];
    if let Some(t) = text(&b["short_description"]) {
        put(a, "short_description", json!(t));
    }
    list(a, "developer", names(&b["developers"], "name"));
    list(a, "publisher", names(&b["publishers"], "name"));
    if let Some(f) = names(&b["franchises"], "name").first() {
        put(a, "franchise", json!(f));
    }
    let r = &i["release"];
    // the first one is 0 when it is the same day
    let d = ["original_release_date", "steam_release_date"]
        .iter()
        .find_map(|k| r[*k].as_i64().filter(|d| *d > 0));
    if let Some(d) = d {
        put(a, "release_date", json!(date(d)));
    }
    let s = &i["reviews"]["summary_filtered"];
    if let (Some(n), Some(p)) = (
        s["review_count"].as_u64().filter(|n| *n > 0),
        s["percent_positive"].as_f64(),
    ) {
        let label = line(s["review_score_label"].as_str().unwrap_or(""), 60);
        own(
            a,
            "x.steam.review",
            "rating",
            json!(p.clamp(0.0, 100.0)),
            Some(format!("{label}, {} reviews", grouped(n))),
        );
    }
    let p = &i["platforms"];
    if let Some(t) = compat(&p["steam_deck_compat_category"]) {
        own(a, "x.steam.deck", "chip", json!(t), None);
    }
    let shots = i["screenshots"]["all_ages_screenshots"].as_array();
    for s in shots.into_iter().flatten().take(16) {
        let f = s["filename"].as_str().unwrap_or("");
        if let Some((stem, ext)) = f.split('?').next().unwrap_or("").rsplit_once('.')
            && path_ok(f)
        {
            picture(
                a,
                "screenshot",
                format!(
                    "https://shared.akamai.steamstatic.com/store_item_assets/{stem}.1920x1080.{ext}"
                ),
            );
        }
    }
    let trailers = i["trailers"]["highlights"].as_array();
    for t in trailers.into_iter().flatten().take(3) {
        let files = t["microtrailer"].as_array();
        // the web's own form first: it is the smaller one
        let f = files
            .into_iter()
            .flatten()
            .filter_map(|m| m["filename"].as_str());
        let mut f: Vec<&str> = f.filter(|f| path_ok(f)).collect();
        f.sort_by_key(|f| !f.split('?').next().unwrap_or("").ends_with(".webm"));
        // the whole trailer as a stream of sizes up to 1080p, before the small piece of it
        let stream = t["adaptive_trailers"].as_array().into_iter().flatten();
        let stream = stream
            .filter(|s| s["encoding"].as_str() == Some("hls_h264"))
            .filter_map(|s| s["cdn_path"].as_str())
            .find(|p| path_ok(p) && p.split('?').next().unwrap_or("").ends_with(".m3u8"));
        if let Some(p) = stream {
            picture(
                a,
                "trailer",
                format!("https://video.akamai.steamstatic.com/store_trailers/{p}"),
            );
        }
        if let Some(f) = f.first() {
            picture(
                a,
                "trailer",
                format!("https://video.akamai.steamstatic.com/store_trailers/{f}"),
            );
        }
    }
}

fn steam_details(a: &mut MetaAnswer, d: &Value) {
    if !a.fields.contains_key("short_description")
        && let Some(t) = text(&d["short_description"])
    {
        put(a, "short_description", json!(t));
    }
    for (f, k) in [("developer", "developers"), ("publisher", "publishers")] {
        if !a.fields.contains_key(f) {
            list(a, f, names(&d[k], ""));
        }
    }
    list(a, "genre", names(&d["genres"], "description"));
    let modes: Vec<String> = names(&d["categories"], "description")
        .into_iter()
        .filter(|n| {
            matches!(
                n.as_str(),
                "Single-player" | "Multi-player" | "Co-op" | "PvP" | "MMO" | "Shared/Split Screen"
            )
        })
        .collect();
    list(a, "game_modes", modes);
    if let Some(c) = d["controller_support"].as_str()
        && matches!(c, "full" | "partial")
    {
        put(a, "controller_support", json!(c));
    }
    if let Some(n) = d["metacritic"]["score"].as_f64().filter(|n| *n > 0.0) {
        own(a, "x.steam.metacritic", "rating", json!(n.min(100.0)), None);
    }
    if let Some(n) = d["achievements"]["total"].as_u64().filter(|n| *n > 0) {
        own(a, "x.steam.achievements", "number", json!(n), None);
    }
    if !a.media.contains_key("screenshot") {
        for s in d["screenshots"].as_array().into_iter().flatten().take(16) {
            picture(
                a,
                "screenshot",
                s["path_full"].as_str().unwrap_or("").to_string(),
            );
        }
    }
}

impl MetadataSource for Source {
    fn id(&self) -> &str {
        match self.page {
            Page::Steam => "steam",
            Page::Proton => "protondb",
            Page::AntiCheat => "anticheat",
            Page::Igdb => "igdb",
            Page::Xbox => "xbox",
            Page::Wikidata => "wikidata",
            Page::Lutris => "lutris",
            Page::Name => "storename",
        }
    }
    fn priority(&self) -> i64 {
        match self.page {
            Page::Steam => 80,
            Page::Proton | Page::AntiCheat => 70,
            Page::Igdb => 60,
            Page::Wikidata => 50,
            Page::Lutris => 40,
            Page::Name => 30,
            // behind all who may know Steam's number: Steam has trailers of its own
            Page::Xbox => 20,
        }
    }
    fn ttl_s(&self) -> i64 {
        match self.page {
            Page::Steam => DAY,
            Page::Proton => 2 * DAY,
            _ => WEEK,
        }
    }
    fn fields(&self) -> Vec<String> {
        let l: &[&str] = match self.page {
            Page::Steam => &[
                "short_description",
                "developer",
                "publisher",
                "franchise",
                "release_date",
                "genre",
                "game_modes",
                "controller_support",
                "x.steam.review",
                "x.steam.deck",
                "x.steam.metacritic",
                "x.steam.achievements",
            ],
            Page::Proton => &["protondb_tier"],
            Page::AntiCheat => &["x.anticheat.status"],
            Page::Igdb => &[
                "short_description",
                "developer",
                "publisher",
                "franchise",
                "release_date",
                "genre",
                "hltb_main",
                "hltb_plus",
                "hltb_complete",
                "game_modes",
                "x.igdb.rating",
                // never there: answers of before there were trailers are asked for anew
                "x.igdb.trailer",
            ],
            Page::Wikidata => &[
                "developer",
                "publisher",
                "franchise",
                "release_date",
                "x.wikidata.trailer",
            ],
            Page::Lutris => &["short_description", "genre", "release_date"],
            Page::Name | Page::Xbox => &[],
        };
        l.iter().map(|s| s.to_string()).collect()
    }
    fn provides_ids(&self) -> Vec<String> {
        match self.page {
            Page::Igdb | Page::Wikidata | Page::Lutris | Page::Name => {
                vec!["steam_appid".into()]
            }
            _ => vec![],
        }
    }
    fn match_ids(&self) -> Vec<String> {
        match self.page {
            Page::Steam | Page::Proton | Page::AntiCheat | Page::Wikidata => {
                vec!["steam_appid".into()]
            }
            _ => vec![],
        }
    }
    fn media_roles(&self) -> Vec<String> {
        match self.page {
            Page::Steam => vec!["screenshot".into(), "trailer".into()],
            Page::Igdb => vec!["screenshot".into(), "trailer".into()],
            Page::Xbox => vec!["trailer".into()],
            _ => vec![],
        }
    }
    fn wants(&self, game: &GameRef, known: &BTreeMap<String, String>) -> bool {
        let id = known.contains_key("steam_appid");
        match self.page {
            Page::Steam => id,
            Page::Proton | Page::AntiCheat => id && on_pc(&game.runner),
            Page::Igdb => !plain(&game.name).is_empty(),
            Page::Wikidata | Page::Lutris => !game.slug.is_empty(),
            Page::Name => !id && on_pc(&game.runner) && !plain(&game.name).is_empty(),
            // Steam has trailers of its own
            Page::Xbox => {
                self.xbox.load(SeqCst)
                    && !id
                    && on_pc(&game.runner)
                    && !plain(&game.name).is_empty()
            }
        }
    }
    fn available(&self) -> bool {
        self.page != Page::Igdb || self.secrets().is_some()
    }
    fn fetch(&self, r: &MetaRequest, _: Option<&AtomicBool>) -> Result<MetaAnswer, SourceError> {
        let id = r.known.get("steam_appid").and_then(|i| appid(i));
        let need = || id.clone().ok_or(SourceError::NotFound);
        match self.page {
            Page::Steam => self.steam(&need()?),
            Page::Proton => self.proton(&need()?),
            Page::AntiCheat => self.anti_cheat(&need()?),
            Page::Igdb => self.igdb(&r.game.name, r.game.year),
            Page::Xbox => self.xbox(&r.game.name),
            Page::Wikidata => self.wikidata(&r.game.slug, id.as_deref()),
            Page::Lutris => self.lutris(&r.game.slug),
            Page::Name => self.name(&r.game.name),
        }
    }
}

#[cfg(test)]
mod date_tests {
    use super::date;

    #[test]
    fn known_days() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(date(4_107_542_400), "2100-03-01");
        assert_eq!(date(-86_400), "1969-12-31");
        assert_eq!(date(-2_203_891_200), "1900-03-01");
    }
}
