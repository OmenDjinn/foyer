//! The page of a game, as plain data (End 3, E3-2b.2): what is known of the game, the facts of its page in order, the lists
//! the page shows (the four tiles, `more`, the two glances, the strip, the details and the three lines under the film), the
//! words and numbers of the bar of times, and the count of fresh news. Nothing here knows a host: the NXE host turns
//! [`FieldData`] into Slint values, the Hub into typed `Field`s, so a fact reads the same on both.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::data::{self, Row};
use crate::facts::{self, disk, news};
use lco_core::library::Game;
use lco_ext::merge::Merged;
use lco_ext::metadata::GameMeta;
use std::collections::HashSet;

/// News items a page shows.
pub const NEWS: usize = 8;
/// Screenshots a page shows.
pub const SHOTS: usize = 12;
/// A picture in a row.
pub const SMALL: (u32, u32) = (600, 338);
/// A picture that fills the screen.
pub const LARGE: (u32, u32) = (1920, 1080);
/// A week of seconds: what is new.
pub const WEEK: i64 = 7 * 86_400;

/// An address and the size it is shown at.
pub type Key = (String, (u32, u32));

/// 18 September 2023, or what there is of it
pub fn spoken(d: &str) -> String {
    let p: Vec<&str> = d.split('-').collect();
    let month = |m: &str| {
        m.parse::<u32>()
            .ok()
            .filter(|m| (1..=12).contains(m))
            .map(data::month_name)
    };
    match p.as_slice() {
        [y, m, d] if month(m).is_some() => {
            format!(
                "{} {} {y}",
                d.trim_start_matches('0'),
                month(m).unwrap_or("")
            )
        }
        [y, m] if month(m).is_some() => format!("{} {y}", month(m).unwrap_or("")),
        _ => d.to_string(),
    }
}

/// The first of a list, else the words of the fact.
pub fn first_of(m: &Merged) -> String {
    let one = m.value.as_array().and_then(|a| a.first()?.as_str());
    one.unwrap_or(&m.display).to_string()
}

/// Hours of a fact in seconds, to the half hour.
pub fn hours(m: Option<&Merged>) -> f64 {
    m.and_then(|m| m.value.as_f64())
        .map_or(0.0, |s| (s / 1800.0).round() / 2.0)
}

/// The colour of a word that says how well it runs.
pub fn how(t: &str) -> &'static str {
    match t.to_ascii_lowercase().as_str() {
        "platinum" | "verified" | "supported" | "running" | "native" => "good",
        "gold" | "silver" | "playable" | "planned" => "ok",
        "bronze" | "borked" | "unsupported" | "broken" | "denied" => "bad",
        _ => "",
    }
}

/// What the rating of Steam's players is called ends before its number: "Very Positive, 59,921 reviews".
pub fn short(note: &str) -> &str {
    note.strip_suffix(" reviews").unwrap_or(note)
}

/// One fact of the page, before it is a `Field`.
pub struct One {
    /// its short key ("tier", "players", ...)
    pub key: &'static str,
    /// its label
    pub label: &'static str,
    /// what it says
    pub value: String,
    /// the small words beside it
    pub note: String,
    /// "live", a verdict ("good", "ok", "bad"), "tier" or ""
    pub kind: &'static str,
}

/// The addresses of one role of a game's media.
pub fn urls(meta: &GameMeta, role: &str) -> Vec<String> {
    let l = meta.media.get(role).into_iter().flatten();
    l.filter_map(|m| Some(m.media.get("url")?.as_str()?.to_string()))
        .collect()
}

/// What a fact of the game page is as a theme API `Field`: its key (the core ids of api.slint where there is one), kind,
/// group and rank (theme API 1.14: higher matters more, 0 = no rank).
#[derive(Debug, PartialEq)]
pub struct Typed {
    /// the key of the field
    pub key: &'static str,
    /// its kind
    pub kind: &'static str,
    /// its group
    pub group: &'static str,
    /// its rank
    pub rank: i32,
}

/// The `Field` of a fact of `Known::all`, by its key. The ranks follow NXE's own game page: the ProtonDB tier, the players
/// now, the reviews, the time played and the size come first (the time played is the console's own "playtime" field).
pub fn typed(key: &'static str) -> Typed {
    let t = |key, kind, group, rank| Typed {
        key,
        kind,
        group,
        rank,
    };
    match key {
        "tier" => t("protondb_tier", "tier", "badges", 5),
        "players" => t("players", "number", "stats", 4),
        "reviews" => t("reviews", "rating", "stats", 3),
        "size" => t("disk_size", "size", "system", 1),
        "deck" => t("deck", "chip", "badges", 0),
        "anticheat" => t("anticheat", "chip", "badges", 0),
        "pad" => t("controller_support", "controller", "badges", 0),
        "released" => t("release_date", "date", "details", 0),
        "modes" => t("game_modes", "text", "details", 0),
        "beat-a" => t("hltb_main", "duration", "stats", 0),
        "beat-b" => t("hltb_plus", "duration", "stats", 0),
        "beat-c" => t("hltb_complete", "duration", "stats", 0),
        "achievements" => t("achievements", "number", "achievements", 0),
        "metacritic" => t("metacritic", "rating", "stats", 0),
        "short_description" => t("short_description", "text", "about", 0),
        "from" => t("from", "text", "links", 0),
        k => t(k, "text", "details", 0),
    }
}

/// The screenshots of a game.
pub fn screenshots(meta: &GameMeta) -> Vec<String> {
    urls(meta, "screenshot")
}

/// 1.49: the screenshot of the game that stands in for its news item `at` when that comes without a picture that may be shown. The first and
/// the last of them mostly stand on cards of their own beside the news: these begin in the middle.
pub fn stand_in(shots: &[String], at: usize) -> Option<&String> {
    shots.get((shots.len() / 2 + at) % shots.len().max(1))
}

/// The trailers of a game, the one that plays best first.
pub fn trailers(meta: &GameMeta) -> Vec<String> {
    let mut l = urls(meta, "trailer");
    l.retain(|u| facts::trailer::asked(u));
    l.sort_by_key(|u| facts::trailer::rank(u));
    l
}

/// What the library says of a game, which the page shows beside the facts from outside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mine {
    /// unix seconds of the last play
    pub last: Option<i64>,
    /// seconds played
    pub seconds: i64,
    /// the platform
    pub platform: String,
    /// the runner
    pub runner: String,
    /// the runner as it is called
    pub runner_label: String,
    /// where it comes from (service or runner)
    pub source: String,
    /// the same as it is called
    pub source_label: String,
    /// the categories it shows
    pub categories: Vec<String>,
}

impl Mine {
    /// From a row of the NXE host.
    pub fn of_row(r: &Row) -> Mine {
        Mine {
            last: r.last,
            seconds: r.seconds,
            platform: r.platform.clone(),
            runner: r.runner.clone(),
            runner_label: r.runner_label.clone(),
            source: r.source.clone(),
            source_label: r.source_label.clone(),
            categories: r.categories.clone(),
        }
    }
    /// From a game of the library: the same words `data::row` makes.
    pub fn of_game(g: &Game) -> Mine {
        let source = data::source_of(g);
        Mine {
            last: g.lastplayed.filter(|t| *t > 0),
            seconds: (g.playtime_hours * 3600.0).round() as i64,
            platform: g.platform.clone(),
            runner: g.runner.clone(),
            runner_label: data::label_of(&g.runner),
            source_label: data::label_of(&source),
            source,
            categories: data::shown_categories(g),
        }
    }
}

/// What is known of the game whose page is open: the parts of a host's own record that the page is made of.
pub struct Known<'a> {
    /// the merged facts, pictures' addresses
    pub meta: &'a GameMeta,
    /// players now
    pub players: Option<u64>,
    /// its size on disk
    pub size: Option<disk::Size>,
    /// addresses that did not come
    pub failed: &'a HashSet<Key>,
}

impl Known<'_> {
    /// A fact that has words.
    pub fn m(&self, k: &str) -> Option<&Merged> {
        self.meta.fields.get(k).filter(|m| !m.display.is_empty())
    }
    /// The words of a fact, or none.
    pub fn text(&self, k: &str) -> String {
        self.m(k).map(|m| m.display.clone()).unwrap_or_default()
    }
    /// The small words of a fact, or none.
    pub fn note(&self, k: &str) -> String {
        self.m(k)
            .and_then(|m| m.secondary.clone())
            .unwrap_or_default()
    }
    /// The addresses of one role.
    pub fn media(&self, role: &str) -> Vec<String> {
        urls(self.meta, role)
    }
    /// The screenshots of the page.
    pub fn shots(&self) -> Vec<String> {
        let mut l = self.media("screenshot");
        l.truncate(SHOTS);
        l
    }
    /// Did IGDB help?
    pub fn igdb(&self) -> bool {
        self.meta.fields.values().any(|m| m.source == "igdb")
            || self
                .meta
                .media
                .values()
                .flatten()
                .any(|m| m.source == "igdb")
    }
    /// The trailer that is next: those that did not come are left out.
    pub fn trailer(&self) -> Option<String> {
        trailers(self.meta)
            .into_iter()
            .find(|u| !self.failed.contains(&(u.clone(), (0, 0))))
    }
    /// All that is known, the things that matter most first.
    pub fn all(&self, r: &Mine) -> Vec<One> {
        let mut l: Vec<One> = vec![];
        let mut add = |key, label, value: String, note: String, kind| {
            if !value.is_empty() {
                l.push(One {
                    key,
                    label,
                    value,
                    note,
                    kind,
                });
            }
        };
        let tier = self.text("protondb_tier");
        add("tier", "ProtonDB", tier, self.note("protondb_tier"), "tier");
        let players = self
            .players
            .map(facts::sources::grouped)
            .unwrap_or_default();
        add("players", "Playing now", players, "on Steam".into(), "live");
        // those of Steam's players, or what IGDB has
        let from = ["x.steam.review", "x.igdb.rating"];
        let from = from.into_iter().find(|k| self.m(k).is_some()).unwrap_or("");
        let review = self.m(from).and_then(|m| m.value.as_f64());
        let note = short(&self.note(from)).to_string();
        add(
            "reviews",
            "Reviews",
            review.map(|v| format!("{v:.0} %")).unwrap_or_default(),
            note,
            "",
        );
        add(
            "size",
            "Size on disk",
            self.size.map(disk::spoken).unwrap_or_default(),
            String::new(),
            "",
        );
        let last = data::played_text(r.last);
        add("played", "Played", data::hours_text(r.seconds), last, "");
        // "Linux, Linux" says it twice
        let on = if r.platform == r.runner_label {
            String::new()
        } else {
            r.platform.clone()
        };
        add("runner", "Runs with", r.runner_label.clone(), on, "");
        let deck = self.text("x.steam.deck");
        let k = how(&deck);
        add("deck", "Steam Deck", deck, String::new(), k);
        let cheat = self.text("x.anticheat.status");
        let k = how(&cheat);
        add(
            "anticheat",
            "Anti-cheat",
            cheat,
            self.note("x.anticheat.status"),
            k,
        );
        let pad = match self.m("controller_support").and_then(|m| m.value.as_str()) {
            Some("full") => "Full support".into(),
            Some("partial") => "Partly".into(),
            Some("none") => "Not supported".into(),
            _ => String::new(),
        };
        add("pad", "Controller", pad, String::new(), "");
        add(
            "developer",
            "Developer",
            self.text("developer"),
            String::new(),
            "",
        );
        add(
            "publisher",
            "Publisher",
            self.text("publisher"),
            String::new(),
            "",
        );
        let date = self
            .m("release_date")
            .and_then(|m| m.value.as_str())
            .unwrap_or("");
        add("released", "Released", spoken(date), String::new(), "");
        add("genre", "Genre", self.text("genre"), String::new(), "");
        add(
            "franchise",
            "Franchise",
            self.text("franchise"),
            String::new(),
            "",
        );
        add("modes", "Modes", self.text("game_modes"), String::new(), "");
        let a = self
            .m("x.steam.achievements")
            .and_then(|m| m.value.as_u64())
            .filter(|a| *a > 0);
        add(
            "achievements",
            "Achievements",
            a.map(|a| format!("{a} to earn")).unwrap_or_default(),
            String::new(),
            "",
        );
        add(
            "metacritic",
            "Metacritic",
            self.text("x.steam.metacritic"),
            String::new(),
            "",
        );
        for (key, label, f) in [
            ("beat-a", "Main story", "hltb_main"),
            ("beat-b", "With extras", "hltb_plus"),
            ("beat-c", "All of it", "hltb_complete"),
        ] {
            let t = if hours(self.m(f)) > 0.0 {
                self.text(f)
            } else {
                String::new()
            };
            add(key, label, t, String::new(), "");
        }
        if r.source != r.runner {
            add("store", "Source", r.source_label.clone(), String::new(), "");
        }
        add(
            "categories",
            "Collections",
            r.categories.join(", "),
            String::new(),
            "",
        );
        // IGDB wants to be named where it has helped
        if self.igdb() {
            add("from", "Also from", "IGDB".into(), "igdb.com".into(), "");
        }
        l
    }
}

/// A fact as the plain data of a theme API `Field`: every member a page sets. `state` is always "value", `progress` and
/// `as-of-s` are -1.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldData {
    /// the key (the core id where there is one)
    pub key: &'static str,
    /// the label
    pub label: &'static str,
    /// the kind
    pub kind: &'static str,
    /// the words
    pub text: String,
    /// the number behind the words, for bars and sorting (-1: none)
    pub num: f64,
    /// the group
    pub group: &'static str,
    /// the small words
    pub secondary: String,
    /// the raw word, for colours
    pub raw: String,
    /// the rank
    pub rank: i32,
    /// "good", "ok", "bad" or ""
    pub verdict: &'static str,
    /// the number moves
    pub live: bool,
    /// the words of a badge
    pub badge: String,
    /// the parts of a list, where `text` is one
    pub items: Vec<String>,
}

/// A fact as a `Field`'s data: `text` and `secondary` as the page shows them.
pub fn field_data(k: &Known, o: &One, text: &str, secondary: &str) -> FieldData {
    let ty = typed(o.key);
    // the number behind the words, for bars and sorting (-1: none), and the raw word for colours
    let num = match o.key {
        "players" => k.players.map(|p| p as f64),
        "reviews" => ["x.steam.review", "x.igdb.rating"]
            .into_iter()
            .find_map(|n| k.m(n).and_then(|m| m.value.as_f64())),
        "size" => k.size.map(|z| z.bytes as f64),
        "beat-a" => Some(hours(k.m("hltb_main"))),
        "beat-b" => Some(hours(k.m("hltb_plus"))),
        "beat-c" => Some(hours(k.m("hltb_complete"))),
        "achievements" => k.m("x.steam.achievements").and_then(|m| m.value.as_f64()),
        "metacritic" => o.value.trim().parse().ok(),
        _ => None,
    };
    let raw = match o.key {
        "tier" | "deck" | "anticheat" => o.value.to_ascii_lowercase(),
        "pad" => k
            .m("controller_support")
            .and_then(|m| m.value.as_str())
            .unwrap_or("")
            .to_string(),
        "released" => k
            .m("release_date")
            .and_then(|m| m.value.as_str())
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    };
    let verdict = if matches!(o.kind, "good" | "ok" | "bad") {
        o.kind
    } else if o.kind == "tier" {
        how(&o.value)
    } else {
        ""
    };
    FieldData {
        key: ty.key,
        label: o.label,
        kind: ty.kind,
        text: text.to_string(),
        num: num.unwrap_or(-1.0),
        group: ty.group,
        secondary: secondary.to_string(),
        raw,
        rank: ty.rank,
        verdict,
        live: o.kind == "live",
        // 1.21: the words of a badge for the facts a page shows as badges
        badge: lco_core::ui_words::badge_text(ty.key, o.label, text),
        items: vec![],
    }
}

/// A fact as the page lists it: its words, and its small words beside them.
fn fact(k: &Known, o: &One) -> FieldData {
    field_data(k, o, &o.value, &o.note)
}

/// What the page of one game shows, as plain data.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageView {
    /// the ProtonDB tier as the fact has it
    pub tier: String,
    /// developer, release and genre in one line
    pub line: String,
    /// the short description
    pub about: String,
    /// hours played
    pub played_hours: f64,
    /// the time to beat: main story, with extras, all of it (hours, 0 = unknown)
    pub beat_main: f64,
    /// with extras
    pub beat_extras: f64,
    /// all of it
    pub beat_all: f64,
    /// what the bar says of the times
    pub beat_words: String,
    /// the time played in words
    pub played_text: String,
    /// the main story in words
    pub beat_main_text: String,
    /// with extras in words
    pub beat_extras_text: String,
    /// all of it in words
    pub beat_all_text: String,
    /// the four tiles
    pub tiles: Vec<FieldData>,
    /// all the rest, but not the times of the bar
    pub more: Vec<FieldData>,
    /// the facts at a glance (four with the bar of times, else seven)
    pub glance: Vec<FieldData>,
    /// the strip of four
    pub strip: Vec<FieldData>,
    /// every fact, and the others of the same family
    pub details: Vec<FieldData>,
    /// developer, release date, genre: `None` where nobody knows the fact
    pub sub_lines: Vec<Option<FieldData>>,
}

/// The tiles of a page, in the order they are looked for.
pub const TILES: [&str; 10] = [
    "tier",
    "players",
    "reviews",
    "played",
    "size",
    "runner",
    "publisher",
    "released",
    "categories",
    "store",
];

/// Everything the page of a game shows. `others` are the library's other games as (key, name): those that carry the
/// franchise's name are named under "You also have".
pub fn view<'a>(
    k: &Known,
    mine: &Mine,
    key: &str,
    others: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> PageView {
    let l = k.all(mine);
    let one = |n: &str| l.iter().find(|o| o.key == n);
    let some = |keys: &[&str], most: usize| -> Vec<FieldData> {
        keys.iter()
            .filter_map(|n| one(n))
            .take(most)
            .map(|o| fact(k, o))
            .collect()
    };
    let tier = k.m("protondb_tier");
    let line = [
        k.m("developer").map(first_of).unwrap_or_default(),
        one("released").map(|o| o.value.clone()).unwrap_or_default(),
        k.m("genre").map(first_of).unwrap_or_default(),
    ];
    let line: Vec<&str> = line
        .iter()
        .map(String::as_str)
        .filter(|t| !t.is_empty())
        .collect();
    let line = if line.is_empty() {
        mine.runner_label.clone()
    } else {
        line.join("  ·  ")
    };
    let played = data::hours_text(mine.seconds);
    // a bar has its marks in order
    let a = hours(k.m("hltb_main"));
    let b2 = hours(k.m("hltb_plus"));
    let c = hours(k.m("hltb_complete"));
    let b2 = if b2 > a { b2 } else { 0.0 };
    let c = if c > a.max(b2) { c } else { 0.0 };
    let beat_words = if played.is_empty() {
        "Time to beat".into()
    } else {
        format!("Your {played} against time to beat")
    };
    use lco_core::ui_words::beat_hours_text as t;
    let front: Vec<&str> = TILES
        .into_iter()
        .filter(|n| one(n).is_some())
        .take(4)
        .collect();
    // the time played has its bar there when the other times are known
    let beat = a.max(b2).max(c) > 0.0;
    let glance: &[&str] = if beat {
        &[
            "tier", "players", "reviews", "deck", "size", "played", "runner", "released", "genre",
        ]
    } else {
        &[
            "tier",
            "players",
            "reviews",
            "played",
            "size",
            "deck",
            "developer",
            "released",
            "runner",
            "store",
            "categories",
        ]
    };
    let mut details: Vec<FieldData> = l.iter().map(|o| fact(k, o)).collect();
    // others of the same family
    let family = k.text("franchise").to_lowercase();
    if family.chars().count() > 3 {
        let yours: Vec<&str> = others
            .into_iter()
            .filter(|(other, name)| *other != key && name.to_lowercase().contains(&family))
            .map(|(_, name)| name)
            .take(3)
            .collect();
        if !yours.is_empty() {
            let mut all = fact(
                k,
                &One {
                    key: "yours",
                    label: "You also have",
                    value: yours.join(", "),
                    note: String::new(),
                    kind: "",
                },
            );
            all.items = yours.iter().map(|n| n.to_string()).collect();
            details.push(all);
        }
    }
    // 1.21: the three lines under the film: developer, release date, genre; a slot of a fact nobody knows stays empty
    let keys: Vec<&str> = details.iter().map(|d| d.key).collect();
    let sub_lines =
        lco_core::ui_words::slot_indexes(&["developer", "release_date", "genre"], &keys)
            .into_iter()
            .map(|i| i.map(|i| details[i].clone()))
            .collect();
    PageView {
        tier: tier
            .and_then(|m| m.value.as_str())
            .unwrap_or("")
            .to_string(),
        line,
        about: k.text("short_description"),
        played_hours: mine.seconds.max(0) as f64 / 3600.0,
        beat_main: a,
        beat_extras: b2,
        beat_all: c,
        beat_words,
        played_text: played,
        beat_main_text: t(a),
        beat_extras_text: t(b2),
        beat_all_text: t(c),
        tiles: some(&TILES, 4),
        more: l
            .iter()
            .filter(|o| !front.contains(&o.key) && !o.key.starts_with("beat"))
            .map(|o| fact(k, o))
            .collect(),
        glance: some(glance, if beat { 4 } else { 7 }),
        strip: some(
            &[
                "players",
                "played",
                "size",
                "achievements",
                "publisher",
                "runner",
            ],
            4,
        ),
        details,
        sub_lines,
    }
}

/// How many of the news of a page are fresh: those of the first `NEWS` that came within the last week.
pub fn fresh_count(items: &[news::Item], today: i64) -> usize {
    items
        .iter()
        .take(NEWS)
        .filter(|i| i.at > today - WEEK)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_ext::merge::Merged;

    fn fact(field: &str, display: &str, value: serde_json::Value) -> Merged {
        Merged {
            field: field.into(),
            kind: "text".into(),
            value,
            display: display.into(),
            secondary: None,
            url: None,
            color: None,
            icon: None,
            source: "steam".into(),
            as_of: None,
            fetched_at: None,
            stale: false,
            user_override: false,
            others: vec![],
        }
    }

    fn mine() -> Mine {
        Mine {
            last: None,
            seconds: 7200,
            platform: "Linux".into(),
            runner: "linux".into(),
            runner_label: "Linux".into(),
            source: "steam".into(),
            source_label: "Steam".into(),
            categories: vec![],
        }
    }

    fn keys(l: &[FieldData]) -> Vec<&str> {
        l.iter().map(|d| d.key).collect()
    }

    #[test]
    fn a_page_of_a_game_with_nothing_known_says_what_the_library_knows() {
        let meta = GameMeta::default();
        let failed = HashSet::new();
        let k = Known {
            meta: &meta,
            players: None,
            size: None,
            failed: &failed,
        };
        let v = view(&k, &mine(), "g1", std::iter::empty());
        assert_eq!(v.line, "Linux");
        assert_eq!(keys(&v.tiles), ["played", "runner", "store"]);
        assert!((v.played_hours - 2.0).abs() < 1e-9);
        assert!(v.beat_words.starts_with("Your "));
        assert!(v.sub_lines.len() == 3 && v.sub_lines.iter().all(Option::is_none));
    }

    #[test]
    fn the_facts_make_the_tiles_the_line_and_the_family() {
        let mut meta = GameMeta::default();
        for (f, d, v) in [
            ("protondb_tier", "Platinum", serde_json::json!("platinum")),
            ("developer", "Studio", serde_json::json!(["Studio"])),
            ("genre", "RPG", serde_json::json!(["RPG"])),
            ("franchise", "Witcher", serde_json::json!("Witcher")),
            (
                "release_date",
                "2015-05-19",
                serde_json::json!("2015-05-19"),
            ),
        ] {
            meta.fields.insert(f.into(), fact(f, d, v));
        }
        let failed = HashSet::new();
        let k = Known {
            meta: &meta,
            players: Some(12_345),
            size: None,
            failed: &failed,
        };
        let others = [
            ("g1", "The Witcher 3"),
            ("g2", "The Witcher 2"),
            ("g3", "Other"),
        ];
        let v = view(&k, &mine(), "g1", others);
        assert_eq!(v.tier, "platinum");
        assert_eq!(v.line, "Studio  ·  19 May 2015  ·  RPG");
        assert_eq!(
            keys(&v.tiles),
            ["protondb_tier", "players", "played", "runner"]
        );
        assert_eq!(v.tiles[0].verdict, "good");
        assert_eq!(v.tiles[1].text, "12,345");
        assert!(v.tiles[1].live);
        // the family: the other game that carries the name, not this one
        let you = v.details.last().unwrap();
        assert_eq!((you.key, you.text.as_str()), ("yours", "The Witcher 2"));
        assert_eq!(you.items, ["The Witcher 2"]);
        // the three lines under the film: developer, release date, genre
        assert!(v.sub_lines.iter().all(Option::is_some));
        assert_eq!(v.sub_lines[0].as_ref().unwrap().text, "Studio");
    }

    #[test]
    fn the_news_of_the_week_are_counted_among_the_first_eight() {
        let at = |at| news::Item {
            at,
            ..Default::default()
        };
        let today = 1_000_000_000;
        let mut l: Vec<news::Item> = vec![at(today - 10), at(today - WEEK - 1), at(today - 5)];
        assert_eq!(fresh_count(&l, today), 2);
        l.extend((0..NEWS).map(|_| at(today - 1)));
        // the ninth and later do not count
        assert_eq!(fresh_count(&l, today), 7);
    }

    /// The order the page lists come in, written out by hand: a reorder in `view` fails this (the Hub's and the NXE host's
    /// tests read the same lists).
    #[test]
    fn the_lists_have_their_keys_in_this_order() {
        let mut meta = GameMeta::default();
        for (f, d, v) in [
            ("protondb_tier", "Platinum", serde_json::json!("platinum")),
            ("developer", "Studio", serde_json::json!(["Studio"])),
            ("publisher", "Pub", serde_json::json!(["Pub"])),
            ("genre", "RPG", serde_json::json!(["RPG"])),
            ("franchise", "Witcher", serde_json::json!("Witcher")),
            (
                "release_date",
                "2015-05-19",
                serde_json::json!("2015-05-19"),
            ),
        ] {
            meta.fields.insert(f.into(), fact(f, d, v));
        }
        let failed = HashSet::new();
        let k = Known {
            meta: &meta,
            players: Some(12_345),
            size: None,
            failed: &failed,
        };
        let others = [
            ("g1", "The Witcher 3"),
            ("g2", "The Witcher 2"),
            ("g3", "Witcher Tales"),
            ("g4", "Other"),
        ];
        let v = view(&k, &mine(), "g1", others);
        assert_eq!(
            keys(&v.tiles),
            ["protondb_tier", "players", "played", "runner"]
        );
        assert_eq!(
            keys(&v.more),
            [
                "developer",
                "publisher",
                "release_date",
                "genre",
                "franchise",
                "store"
            ]
        );
        assert_eq!(
            keys(&v.glance),
            [
                "protondb_tier",
                "players",
                "played",
                "developer",
                "release_date",
                "runner",
                "store"
            ]
        );
        assert_eq!(keys(&v.strip), ["players", "played", "publisher", "runner"]);
        assert_eq!(
            keys(&v.details),
            [
                "protondb_tier",
                "players",
                "played",
                "runner",
                "developer",
                "publisher",
                "release_date",
                "genre",
                "franchise",
                "store",
                "yours"
            ]
        );
        let sub: Vec<_> = v
            .sub_lines
            .iter()
            .map(|d| d.as_ref().map(|d| d.key))
            .collect();
        assert_eq!(
            sub,
            [Some("developer"), Some("release_date"), Some("genre")]
        );
        // the family: the games that carry the name, not this one, three at most
        assert_eq!(
            v.details.last().unwrap().text,
            "The Witcher 2, Witcher Tales"
        );
    }

    #[test]
    fn what_stands_in_for_the_picture_of_a_news_item_is_on_no_other_card() {
        let of = |n: usize| -> Vec<String> { (0..n).map(|i| i.to_string()).collect() };
        let first = |n: usize| stand_in(&of(n), 0).cloned();
        assert_eq!(first(0), None);
        assert_eq!(first(1).as_deref(), Some("0"));
        // from four on it is neither the first, the second nor the last
        for n in 4..=12 {
            let i: usize = first(n).unwrap().parse().unwrap();
            assert!(i > 1 && i < n - 1, "{n}: {i}");
        }
        // each item has another one, as long as there are enough
        let shots = of(8);
        let all: HashSet<_> = (0..8).map(|at| stand_in(&shots, at).unwrap()).collect();
        assert_eq!(all.len(), 8);
    }
}
