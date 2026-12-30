//! The ways to start a Steam game (Steam's launch options): their words, and the one Steam remembers, outside a
//! launch. SPDX-License-Identifier: GPL-3.0-only
//!
//! At a launch the plugin hands the options over with Steam's question ([`crate::steam_bridge::Prompt::Start`]). What it learned of
//! a game it also keeps in [`KNOWN_FILE`], so that the console's menu can show it later ([`known`]). A change made there goes into
//! [`WISH_FILE`] ([`wish`]), whether Steam runs or not: the plugin takes it (the file is then called `….taken`), puts it into
//! Steam's own setting and removes the file. Each file has one writer: the first one is the plugin's, the second one ours.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::steam_bridge::{StartOption, replace, start_index};

/// What the plugin knows about the games with more than one way to start, inside [`dir`].
pub const KNOWN_FILE: &str = "starts.json";
/// The changes Steam does not have yet, inside [`dir`].
pub const WISH_FILE: &str = "start-wishes.json";

/// The plugin's folder in the console's state folder.
pub fn dir(state_dir: &Path) -> PathBuf {
    state_dir.join("steam-plugin")
}

/// The ways to start one game, and the one Steam uses without asking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Starts {
    /// As Steam lists them.
    pub options: Vec<StartOption>,
    /// [`StartOption::index`] of the remembered one; `None`: Steam asks every time.
    #[serde(deserialize_with = "start_index")]
    pub start: Option<u32>,
}

impl Starts {
    /// Whether one of the options has this index.
    fn has(&self, index: u32) -> bool {
        self.options.iter().any(|o| o.index == index)
    }
}

/// `{"v":1,"apps":{"<appid>": ..}}`, the form of both files.
#[derive(Deserialize)]
struct File<T> {
    apps: BTreeMap<String, T>,
}

fn read<T: serde::de::DeserializeOwned>(file: &Path) -> BTreeMap<String, T> {
    std::fs::read(file)
        .ok()
        .and_then(|t| serde_json::from_slice::<File<T>>(&t).ok())
        .map(|f| f.apps)
        .unwrap_or_default()
}

/// The changes that are not in Steam yet, the one the plugin works on now among them; -1 is "ask every time".
fn wishes(dir: &Path) -> BTreeMap<String, i64> {
    let mut all = read(&dir.join(format!("{WISH_FILE}.taken")));
    all.extend(read::<i64>(&dir.join(WISH_FILE)));
    all
}

/// The ways to start this game, when there is more than one and the plugin has seen them. A change that Steam does
/// not have yet counts as made.
pub fn known(dir: &Path, appid: u32) -> Option<Starts> {
    let key = appid.to_string();
    let mut s = read::<Starts>(&dir.join(KNOWN_FILE)).remove(&key)?;
    if s.options.len() < 2 {
        return None;
    }
    if let Some(w) = wishes(dir).get(&key) {
        s.start = u32::try_from(*w).ok();
    }
    s.start = s.start.filter(|i| s.has(*i));
    Some(s)
}

/// From now on Steam starts the game this way (`None`: it asks every time).
pub fn wish(dir: &Path, appid: u32, start: Option<u32>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // the plugin drops the older file for this one: what is still open in it goes along
    let mut all = wishes(dir);
    all.insert(appid.to_string(), start.map_or(-1, i64::from));
    let body = serde_json::json!({ "v": 1, "apps": all });
    replace(&dir.join(WISH_FILE), &body.to_string())
}

/// One way to start a game, in words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Way {
    /// [`StartOption::index`].
    pub index: u32,
    /// What it does: "Play in VR".
    pub label: String,
    /// What sets it apart from another of the same label, else "": "OpenXR".
    pub note: String,
    /// The name of its sign (`icons/<name>.svg` of a theme).
    pub sign: &'static str,
}

impl Way {
    /// It in one line: "Play in VR (OpenXR)".
    pub fn words(&self) -> String {
        match self.note.as_str() {
            "" => self.label.clone(),
            note => format!("{} ({note})", self.label),
        }
    }
}

/// Steam's `ELaunchOptionType`: the words, the note and the sign. The types a game uses for ways to play it that are its
/// own business (none, default, option 1 to 3) are plain "Play".
fn of_kind(kind: u32) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match kind {
        0 | 1 | 10..=12 => ("Play", "", PLAY),
        2 => ("Play in safe mode", "", "shield"),
        3 => ("Play multiplayer", "", "users"),
        4 => ("Controller layout tool", "", "sliders"),
        5 => ("Play in VR", "SteamVR", VR),
        6 => ("Dedicated server", "", "globe"),
        7 => ("Game editor", "", "edit"),
        8 => ("Show the manual", "", "book"),
        9 => ("Benchmark", "", "speed"),
        13 => ("Play in VR", "Oculus", VR),
        14 => ("SteamVR overlay", "", VR),
        15 => ("Play in VR", "OSVR", VR),
        16 => ("Play in VR", "OpenXR", VR),
        _ => return None,
    })
}

const PLAY: &str = "gamepad";
const VR: &str = "vr";
/// The token of Steam's words for a program that is no game.
const APPLICATION: &str = "#Steam_LaunchOption_Application";

/// A sign for words of a game's own that name a tool or a special mode; most games give those no type.
const SIGN_WORDS: [(&[&str], &str); 7] = [
    (&["safe mode", "no mods", "without mods"], "shield"),
    (&["editor", "builder", "modding", "workshop"], "edit"),
    (
        &[
            "config",
            "settings",
            "setup",
            "preferences",
            "options",
            "reset",
            "restore",
            "clean",
        ],
        "sliders",
    ),
    (&["multiplayer", "online", "co-op"], "users"),
    (&["benchmark"], "speed"),
    (&["server"], "globe"),
    (&["support", "manual", "readme", "information"], "book"),
];

/// The game's own words for an option, without what the page says already: "Ready or Not (DirectX 12)" is "DirectX 12" on a page
/// about Ready or Not. "" when nothing but the game's name is left.
fn own_words(text: &str, game: &str) -> String {
    let text = text.trim();
    let game = game.trim();
    let Some(rest) = text
        .get(..game.len())
        .filter(|t| !game.is_empty() && t.eq_ignore_ascii_case(game))
        .map(|_| text[game.len()..].trim_start())
    else {
        return text.into();
    };
    let inner = rest
        .strip_prefix('(')
        .and_then(|r| r.strip_suffix(')'))
        .filter(|r| !r.contains(['(', ')']))
        .or_else(|| rest.strip_prefix(['-', '\u{2013}', ':']))
        .map(str::trim);
    let mut first = inner.unwrap_or(rest).chars();
    match first.next() {
        None => String::new(),
        // "City Game Studio (fix sound)"
        Some(c) if inner.is_some() => c.to_uppercase().chain(first).collect(),
        // "BioShock 2 Multiplayer", but not "VRChat Beta" of a "VR", nor "Doom and its editor"
        Some(c)
            if text[game.len()..].starts_with(' ') && (c.is_uppercase() || c.is_ascii_digit()) =>
        {
            rest.into()
        }
        Some(_) => text.into(),
    }
}

/// The words of every option, in Steam's order. `game` is the name the page has over them.
pub fn ways(options: &[StartOption], game: &str) -> Vec<Way> {
    let mut all: Vec<Way> = options
        .iter()
        .map(|o| {
            let (label, note, sign) = of_kind(o.kind).unwrap_or(("", "", PLAY));
            let own = if o.token.is_empty() {
                own_words(&o.text, game)
            } else {
                String::new()
            };
            let low = own.to_lowercase();
            let sign = match sign {
                _ if o.vr => VR,
                PLAY => SIGN_WORDS
                    .iter()
                    .find(|(words, _)| words.iter().any(|w| low.contains(w)))
                    .map_or(PLAY, |s| s.1),
                s => s,
            };
            let label = match (own.is_empty(), label) {
                (false, _) => own,
                (true, "") => o.text.trim().into(),
                (true, "Play") if o.token == APPLICATION => "Start".into(),
                (true, l) => l.into(),
            };
            Way {
                index: o.index,
                label,
                note: note.into(),
                sign,
            }
        })
        .collect();
    let said: Vec<(String, String)> = all
        .iter()
        .map(|w| (w.label.to_lowercase(), w.note.clone()))
        .collect();
    for (i, w) in all.iter_mut().enumerate() {
        let twins = said.iter().filter(|s| **s == said[i]).count();
        if w.label.is_empty() {
            w.label = format!("Option {}", i + 1);
        } else if twins > 1 {
            w.note = match w.note.as_str() {
                "" => format!("Option {}", i + 1),
                n => format!("{n}, option {}", i + 1),
            };
        }
    }
    all
}

/// [`ways`] in as few words as tell them apart: a note stays only where two have the same label.
pub fn plain_ways(options: &[StartOption], game: &str) -> Vec<Way> {
    let mut all = ways(options, game);
    let labels: Vec<String> = all.iter().map(|w| w.label.to_lowercase()).collect();
    for (i, w) in all.iter_mut().enumerate() {
        if labels.iter().filter(|l| **l == labels[i]).count() < 2 {
            w.note.clear();
        }
    }
    all
}

/// The most ways that stand side by side as large tiles.
const TILES: usize = 4;

/// [`ways`] for the question itself, and whether they are few and their words short enough for large tiles side by side (two
/// lines of a tile hold each label); a list has room for the others, and for every note.
pub fn question(options: &[StartOption], game: &str) -> (Vec<Way>, bool) {
    let all = ways(options, game);
    // letters in a line of a tile: four tiles are narrower than two or three
    let line = if all.len() < TILES { 17 } else { 13 };
    let tiles = all.len() <= TILES && all.iter().all(|w| lines(&w.label, line) <= 2);
    if tiles {
        (plain_ways(options, game), true)
    } else {
        (all, false)
    }
}

/// How many lines of `width` letters the words need; a word that is longer than a line counts as too many.
fn lines(text: &str, width: usize) -> usize {
    let mut lines = 1;
    let mut used = 0;
    for w in text.split_whitespace() {
        let n = w.chars().count();
        if n > width {
            return usize::MAX;
        }
        if used == 0 {
            used = n;
        } else if used + 1 + n <= width {
            used += 1 + n;
        } else {
            lines += 1;
            used = n;
        }
    }
    lines
}

#[cfg(test)]
#[path = "steam_starts_tests.rs"]
mod tests;
