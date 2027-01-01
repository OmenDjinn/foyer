//! The pages that know a game: what each is asked, and how its answer is read. SPDX-License-Identifier: GPL-3.0-only
use crate::films::{tube_page, xbox_stream};
use crate::text::{line, plain, short_name};
use crate::{Ask, Host, No, enc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const WEEK: i64 = 604_800;
pub const DAY: i64 = 86_400;
/// what the list of the anti-cheats is kept as
const ANTI_CHEATS: &str = "anticheat";

/// The game as a page is asked for it: never where it lies.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Game {
    pub name: String,
    /// Lutris' name for it
    pub slug: String,
    pub year: Option<i32>,
    /// Steam's number, when it is known
    pub steam: Option<String>,
}

/// What a page says of one thing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub value: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// What a page says of a game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub fields: BTreeMap<String, Field>,
    /// its pictures and trailers, by what they are
    pub media: BTreeMap<String, Vec<Value>>,
    /// its numbers elsewhere
    pub ids: BTreeMap<String, String>,
    /// for how long it is believed, when that is not as usual
    pub ttl_s: Option<i64>,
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

fn put(a: &mut Answer, id: &str, value: Value) {
    a.fields.insert(
        id.into(),
        Field {
            value,
            ..Default::default()
        },
    );
}

fn own(a: &mut Answer, id: &str, kind: &str, value: Value, second: Option<String>) {
    a.fields.insert(
        id.into(),
        Field {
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

fn list(a: &mut Answer, id: &str, v: Vec<String>) {
    if !v.is_empty() {
        put(a, id, json!(v));
    }
}

fn picture(a: &mut Answer, role: &str, url: String) {
    if url.starts_with("https://") {
        a.media
            .entry(role.into())
            .or_default()
            .push(json!({ "url": url }));
    }
}

/// A page a trailer is made from.
fn film(a: &mut Answer, url: String) {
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

struct Pages<'a>(&'a dyn Host);

/// What the page `id` says of a game.
pub fn page(host: &dyn Host, id: &str, g: &Game) -> Result<Answer, No> {
    let p = Pages(host);
    let steam = g.steam.as_deref().and_then(appid);
    let need = || steam.clone().ok_or(No::NotFound);
    match id {
        "steam" => p.steam(&need()?),
        "protondb" => p.proton(&need()?),
        "anticheat" => p.anti_cheat(&need()?),
        "igdb" => p.igdb(&g.name, g.year),
        "xbox" => p.xbox(&g.name),
        "wikidata" => p.wikidata(&g.slug, steam.as_deref()),
        "lutris" => p.lutris(&g.slug),
        "storename" => p.name(&g.name),
        _ => Err(No::Other(format!("no page is called {id}"))),
    }
}

impl Pages<'_> {
    fn json(&self, url: &str) -> Result<Value, No> {
        crate::json(self.0, url)
    }
    /// IGDB, with the user's keys: whoever asks for us puts them there.
    fn post(&self, url: &str, body: &str) -> Result<Value, No> {
        let ask = Ask {
            body: Some(body.into()),
            key: "igdb".into(),
            ..Ask::json(url)
        };
        crate::parse(&self.0.send(&ask)?)
    }

    fn steam(&self, id: &str) -> Result<Answer, No> {
        let ask = json!({
            "ids": [{"appid": id.parse::<u32>().unwrap_or(0)}],
            "context": {"language": "english", "country_code": "US"},
            "data_request": {
                "include_release": true, "include_platforms": true, "include_reviews": true,
                "include_basic_info": true, "include_trailers": true, "include_screenshots": true
            }
        });
        let v = self.json(&format!(
            "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
            enc(&ask.to_string())
        ))?;
        let mut a = Answer::default();
        let item = &v["response"]["store_items"][0];
        if item["success"].as_i64() == Some(1) {
            steam_item(&mut a, item);
        }
        // more of it: a page with a tighter gate, so it may fail without taking the rest with it
        let more = self.json(&format!(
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
            return Err(No::NotFound);
        }
        Ok(a)
    }

    fn proton(&self, id: &str) -> Result<Answer, No> {
        let v = self.json(&format!(
            "https://www.protondb.com/api/v1/reports/summaries/{id}.json"
        ))?;
        let tier = v["tier"].as_str().unwrap_or("").to_lowercase();
        if !matches!(
            tier.as_str(),
            "platinum" | "gold" | "silver" | "bronze" | "borked"
        ) {
            return Err(No::NotFound);
        }
        let mut a = Answer::default();
        let n = v["total"].as_u64().unwrap_or(0);
        a.fields.insert(
            "protondb_tier".into(),
            Field {
                value: json!(tier),
                secondary: (n > 0).then(|| format!("{} reports", grouped(n))),
                url: Some(format!("https://www.protondb.com/app/{id}")),
                ..Default::default()
            },
        );
        Ok(a)
    }

    /// What is known of the anti-cheats: one list for all games, kept for a week with only what is read of it.
    fn anti_cheats(&self) -> Result<Value, No> {
        let old = match self.0.kept(ANTI_CHEATS) {
            Some((v, true)) => return Ok(v),
            Some((v, false)) => Some(v),
            None => None,
        };
        let got = self.json(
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
                    return Err(No::Other("an empty list".into()));
                }
                let v = Value::Object(m);
                self.0.keep(ANTI_CHEATS, &v, WEEK);
                Ok(v)
            }
            Err(e) => old.ok_or(e),
        }
    }
    fn anti_cheat(&self, id: &str) -> Result<Answer, No> {
        let l = self.anti_cheats()?;
        let g = &l[id];
        let s = g[0].as_str().ok_or(No::NotFound)?;
        let mut a = Answer::default();
        own(
            &mut a,
            "x.anticheat.status",
            "chip",
            json!(s),
            g[1].as_str().map(str::to_string),
        );
        Ok(a)
    }

    fn lutris(&self, slug: &str) -> Result<Answer, No> {
        let v = self.json(&format!("https://lutris.net/api/games/{}", enc(slug)))?;
        let mut a = Answer::default();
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

    fn wikidata(&self, slug: &str, id: Option<&str>) -> Result<Answer, No> {
        let (prop, v) = match id {
            Some(i) => ("P1733", i),
            None => ("P7597", slug),
        };
        if v.is_empty()
            || !v
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            return Err(No::NotFound);
        }
        let q = format!(
            "SELECT ?steam ?devLabel ?pubLabel ?seriesLabel ?date WHERE {{ VALUES ?v {{ \"{v}\" }} ?item wdt:{prop} ?v . \
             OPTIONAL{{?item wdt:P1733 ?steam}} OPTIONAL{{?item wdt:P178 ?dev}} OPTIONAL{{?item wdt:P123 ?pub}} \
             OPTIONAL{{?item wdt:P179 ?series}} OPTIONAL{{?item wdt:P577 ?date}} \
             SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en\". }} }} LIMIT 60"
        );
        let v = self.json(&format!(
            "https://query.wikidata.org/sparql?format=json&query={}",
            enc(&q)
        ))?;
        let rows = v["results"]["bindings"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if rows.is_empty() {
            return Err(No::NotFound);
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
        let mut a = Answer::default();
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

    fn name(&self, name: &str) -> Result<Answer, No> {
        let v = self.json(&format!(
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
            .ok_or(No::NotFound)?;
        let mut a = Answer::default();
        a.ids.insert("steam_appid".into(), id);
        Ok(a)
    }

    /// The trailers the Xbox store has of a game that is called just so. Its catalog needs no key.
    fn xbox(&self, name: &str) -> Result<Answer, No> {
        const AT: &str = "https://displaycatalog.mp.microsoft.com/v7.0";
        const FOR: &str = "market=US&languages=en-US";
        let v = self.json(&format!(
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
            return Err(No::NotFound);
        }
        let v = self.json(&format!("{AT}/products?bigIds={}&{FOR}", ids.join(",")))?;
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
                let u = xbox_stream(f["HLS"].as_str()?)?;
                Some((!called.contains("trailer"), u))
            })
            .collect();
        // what is called a trailer before how to play it
        films.sort_by_key(|f| f.0);
        let mut a = Answer::default();
        for (_, u) in films.into_iter().take(4) {
            film(&mut a, u);
        }
        if a.media.is_empty() {
            return Err(No::NotFound);
        }
        Ok(a)
    }

    /// What IGDB knows of a name. A search understands names, so the exact one is picked here.
    fn igdb(&self, name: &str, year: Option<i32>) -> Result<Answer, No> {
        let ask =
            |what: &str, body: &str| self.post(&format!("https://api.igdb.com/v4/{what}"), body);
        let search = |name: &str| -> Result<Vec<Value>, No> {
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
                Err(No::Unavailable(e)) if e.starts_with("answer 400") => ask("games", &of("", 20)),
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
        let g = *hits.first().ok_or(No::NotFound)?;
        let mut a = Answer::default();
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
            .filter_map(|v| tube_page(v["video_id"].as_str()?));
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

fn compat(n: &Value) -> Option<&'static str> {
    match n.as_i64()? {
        3 => Some("Verified"),
        2 => Some("Playable"),
        1 => Some("Unsupported"),
        _ => None,
    }
}

fn steam_item(a: &mut Answer, i: &Value) {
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

fn steam_details(a: &mut Answer, d: &Value) {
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
