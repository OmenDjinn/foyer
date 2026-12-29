//! PresentMon: recording a play session of a game that runs with the layer on, and the sessions page (`Frames`).
//! Steam games get the layer's variables from the `lco-steam-env` launch wrapper. SPDX-License-Identifier: GPL-3.0-only

use lco_media::presentmon::{
    self, Analysis,
    library::{Index, IndexEntry, SessionFile},
    recorder::Recorder,
    texts::Detail,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::AtomicU64};
use std::time::{Duration, Instant};

/// Sessions that are read in the background when the page opens (newest first); the rest are read when one is picked.
pub const READ_AHEAD: usize = 40;
/// How many sessions go into one comparison.
pub const MOST: usize = 6;
/// What the tile "Performance" knows of the sessions is kept this long (the channels are rebuilt at every change).
pub const TILE_FOR: Duration = Duration::from_secs(3);
/// How often the wide picture of a game is looked for while it comes (every 500 ms).
pub const HERO_TRIES: u32 = 10;

#[derive(Default)]
pub struct PresentMon {
    /// the games being recorded, by library key
    pub recorders: RefCell<HashMap<String, Recorder>>,
    /// recordings that were asked to stop and are finishing their file
    pub stopping: RefCell<HashSet<PathBuf>>,
    /// the threads finishing those files (the console waits for them when it ends)
    pub ending: RefCell<Vec<(PathBuf, std::thread::JoinHandle<()>)>>,
    /// our own sessions; `None` until first needed
    pub index: RefCell<Option<Index>>,
    /// the keys that were running at the last look
    pub ran: RefCell<Vec<String>>,
    /// the page: whose sessions these are ("" all)
    pub key: RefCell<String>,
    /// the page: its sessions, newest first
    pub shown: RefCell<Vec<SessionFile>>,
    /// the page: length, average rate and how it ran (the level of `verdict`) of the ones read
    pub read: RefCell<HashMap<PathBuf, (String, String, i32)>>,
    /// the page: the session in front, and the ones in the comparison
    pub chosen: RefCell<Option<PathBuf>>,
    pub picks: RefCell<Vec<PathBuf>>,
    /// the page: what is shown for the session in front (put back when a comparison ends)
    pub detail: RefCell<Option<(Detail, Extra)>>,
    /// the game whose wide picture the page waits for ("" none)
    pub hero_for: RefCell<String>,
    /// the page: the session a "move to the trash" question is about
    pub removing: RefCell<Option<PathBuf>>,
    /// which asking of figures is current: an answer of an older one is not shown
    pub ver: Cell<u64>,
    pub cgen: Cell<u64>,
    /// `cgen` as the comparison workers see it: one that finds it moved on stops reading files
    pub cgen_now: Arc<AtomicU64>,
    /// the pids of each recorded game's processes seen while it ran, by library key
    pub pids: RefCell<HashMap<String, BTreeSet<u32>>>,
    /// a session is being read / a comparison is being made (the busy mark shows while either is)
    pub sbusy: Cell<bool>,
    pub cbusy: Cell<bool>,
    pub rgen: Cell<u64>,
    /// what the tile "Performance" says: when it was worked out, how many sessions, the newest read one
    pub tile: RefCell<Option<(Instant, usize, Option<(PathBuf, String)>)>>,
    /// the average rate of the newest sessions for the tile, and the ones being read for it
    pub tile_fps: RefCell<HashMap<PathBuf, String>>,
    pub tile_asked: RefCell<HashSet<PathBuf>>,
    /// the page's drill-down: the open game, the cursor's row and what the host last showed for them (API 1.21)
    pub page: RefCell<lco_core::frames_page::Page>,
}

/// What the host works out of an analysis besides the texts of `texts::detail`.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    /// "Smooth" | "Some stutter" | "Rough", "" when it cannot be said
    pub verdict: &'static str,
    /// 0 smooth, 1 some stutter, 2 rough, -1 none
    pub level: i32,
    /// the present mode as the recording says it
    pub mode: String,
    /// per tile of `Detail::tiles`: (level, meter 0..1 or -1)
    pub looks: Vec<(i32, f32)>,
    /// the chips: when, how long, the limit, the mode (only those known)
    pub meta: Vec<String>,
    /// "GQI 0.93" for the last chip, "" when there is none
    pub gqi: String,
}

impl Default for Extra {
    fn default() -> Self {
        Extra {
            verdict: "",
            level: -1,
            mode: String::new(),
            looks: vec![],
            meta: vec![],
            gqi: String::new(),
        }
    }
}

/// How a session ran, in one word and a level (0 smooth, 1 some stutter, 2 rough; -1 and "" when the figures are missing).
/// The rule, from the three figures that decide how play feels:
///  * the 1% low as a share of the average says how far the worst moments fall below the usual (a steady game is near 1);
///  * the 1% low itself says whether those moments are slow in themselves (below 30 fps they are felt as stalls);
///  * the dropped frames, as a share of all, say whether the screen missed frames the game made.
/// Rough: the 1% low is under 45 % of the average, or under 20 fps, or more than 10 % of the frames dropped.
/// Smooth: the 1% low is at least 70 % of the average and at least 30 fps, and at most 3 % dropped.
/// Anything between is "Some stutter". A frame rate that is low but steady (30 fps flat) is smooth by this rule: it
/// is slow, not uneven, and the average says so.
pub fn verdict(avg_fps: f64, low1_fps: f64, dropped_pct: f64) -> (&'static str, i32) {
    if !(avg_fps.is_finite() && low1_fps.is_finite() && avg_fps > 0.0) {
        return ("", -1);
    }
    let ratio = low1_fps / avg_fps;
    let dropped = if dropped_pct.is_finite() {
        dropped_pct
    } else {
        0.0
    };
    if ratio < 0.45 || low1_fps < 20.0 || dropped > 10.0 {
        ("Rough", 2)
    } else if ratio >= 0.7 && low1_fps >= 30.0 && dropped <= 3.0 {
        ("Smooth", 0)
    } else {
        ("Some stutter", 1)
    }
}

/// The chart's plot is this tall for its width. Slint fits a Path's viewbox into its element keeping the proportions, so the
/// host draws the lines in a 1000 x (1000 * PLOT_ASPECT) box; the page's `Lv.aspect()` is the same number and its plot is that shape.
pub const PLOT_ASPECT: f32 = 0.24;

/// A path of `texts` (a 1000 x 1000 box) with its heights scaled by `k`: the numbers come as "M x y L x y ... Z", x then y.
pub fn squash(path: &str, k: f32) -> String {
    let mut out = Vec::new();
    let mut want_y = false;
    for tok in path.split_whitespace() {
        if tok == "Z" {
            out.push(tok.to_string());
            continue;
        }
        let (lead, num) = match tok.chars().next() {
            Some(c) if c.is_ascii_alphabetic() => (&tok[..1], &tok[1..]),
            _ => ("", tok),
        };
        if want_y && lead.is_empty() {
            match num.parse::<f32>() {
                Ok(y) => out.push(format!("{:.1}", y * k)),
                Err(_) => out.push(num.to_string()),
            }
            want_y = false;
        } else {
            out.push(tok.to_string());
            want_y = true;
        }
    }
    out.join(" ")
}

/// The present mode as a chip: the recording says "Hardware: Independent Flip"; the chip drops the family.
pub fn mode_chip(mode: &str) -> String {
    let Some((family, m)) = mode.split_once(": ") else {
        return mode.trim().to_string();
    };
    // "Hardware Composed: Independent Flip" is a flip through the compositor: "Composed Flip"
    if family.contains("Composed") && m.trim().ends_with("Flip") {
        return "Composed Flip".into();
    }
    m.trim().to_string()
}

/// The small print of a figure card, one short line: the 1% low's "0.1% low 57.7 fps, GQI 0.93" is "0.1% low 57.7" (it must fit one line; the GQI is a chip of the header).
pub fn short_sub(id: &str, sub: &str) -> String {
    if id == "low"
        && let Some((head, _)) = sub.split_once(" fps, GQI")
    {
        return head.to_string();
    }
    sub.to_string()
}

/// The facts of the refresh-rate card, one to a line: what is said about the screen only and the frame count (the header
/// has the length) go.
pub fn vrr_facts(detail: &str) -> String {
    detail
        .split(" \u{b7} ")
        .flat_map(|l| l.split('\n'))
        .filter(|l| !l.contains(" frames in ") && !l.ends_with(" frames"))
        .map(|l| l.split_once(" (").map_or(l, |(h, _)| h).trim())
        .filter(|l| !l.is_empty())
        .take(4)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The card's title: the verdict alone would repeat the badge above it, so it gets a few words of its own.
pub fn vrr_title(head: &str, verdict: &str) -> String {
    if !head.eq_ignore_ascii_case(verdict) {
        return head.to_string();
    }
    match verdict.to_lowercase().as_str() {
        "stable" => "Holds steady",
        "stutter" => "Frames hitch",
        "varying" => "Follows the game",
        "jittery" => "Jumps now and then",
        "unstable" => "Jumps often",
        "at max" => "At the screen's top",
        _ => return head.to_string(),
    }
    .into()
}

/// The sentence under the title, at most one line or two: its first sentence, without the bracket and what follows a colon.
pub fn vrr_short(text: &str) -> String {
    let first = text.split_once(". ").map_or(text, |(f, _)| f);
    let first = first.trim_end_matches('.');
    let first = first.split_once(": ").map_or(first, |(f, _)| f);
    let first = first.split_once(" (").map_or(first, |(f, _)| f);
    format!("{}.", first.trim())
}

/// The amber note of the refresh-rate card, short.
pub fn vrr_note(caveat: &str, source: &str) -> String {
    if caveat.contains("unknown") {
        "VRR state unknown, judged as on.".into()
    } else {
        source.to_string()
    }
}

/// The chart's heading; a slowest frame above the top of the chart is named in it.
pub fn chart_title(unit: &str, over: &str) -> String {
    if over.is_empty() {
        format!("Frame times ({unit})")
    } else {
        format!("Frame times ({unit}), slowest {over} off the top")
    }
}

/// The names of the figure cards, short enough for a card a quarter of the page wide.
pub fn short_label(id: &str, label: &str) -> String {
    match id {
        "p99" => "99th pct".into(),
        "max" => "Slowest".into(),
        _ => label.replace("Slowest frame", "Slowest"),
    }
}

/// A change against the first session as the comparison says it ("+2,973 %"): one past 999 % reads ">+999 %" (or "<-999 %").
pub fn cap_delta(d: &str) -> String {
    let digits: String = d
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    match (digits.parse::<f64>(), d.contains('%')) {
        (Ok(v), true) if v > 999.0 => {
            if d.trim_start().starts_with('-') {
                "<-999 %".into()
            } else {
                ">+999 %".into()
            }
        }
        _ => d.to_string(),
    }
}

/// A frame-time line (Path commands in a 1000 x 1000 box, "M x y L x y ..." and a new "M" where the data breaks) closed
/// down to the bottom edge, one shape for each unbroken piece, for the area under it.
pub fn area_of(line: &str) -> String {
    let mut out = String::new();
    for piece in line.split('M').map(str::trim).filter(|p| !p.is_empty()) {
        let nums: Vec<&str> = piece
            .split(|c: char| c == 'L' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .collect();
        if nums.len() < 2 {
            continue;
        }
        out += &format!(
            "M{} 1000 L{piece} L{} 1000 Z ",
            nums[0],
            nums[nums.len() - 2]
        );
    }
    out.trim_end().to_string()
}

/// The level (0 fine, 1 worth a look, 2 bad) and the meter (0 to 1, -1 none) of a tile of the figures.
pub fn tile_look(id: &str, a: &Analysis) -> (i32, f32) {
    let share = |x: f64| -> f32 {
        if x.is_finite() {
            x.clamp(0.0, 1.0) as f32
        } else {
            -1.0
        }
    };
    let by_share = |r: f64| -> i32 {
        if !r.is_finite() || r >= 0.7 {
            0
        } else if r >= 0.45 {
            1
        } else {
            2
        }
    };
    match id {
        "average" => (
            if a.avg_fps < 20.0 {
                2
            } else if a.avg_fps < 30.0 {
                1
            } else {
                0
            },
            -1.0,
        ),
        // the 1% low as a share of the average
        "low" => {
            let r = a.low1_fps / a.avg_fps;
            (by_share(r), share(r))
        }
        // the usual frame time as a share of the 99th percentile
        "p99" => {
            let r = a.avg_ms / a.p99_ms;
            (by_share(r), share(r))
        }
        // the usual frame time as a share of the slowest frame: one spike leaves it near empty, which is the point
        "slowest" => (
            if a.max_ms > 100.0 {
                2
            } else if a.max_ms > 50.0 {
                1
            } else {
                0
            },
            share(a.avg_ms / a.max_ms),
        ),
        "displayed" if a.has_display => (
            if a.dropped_pct > 10.0 {
                2
            } else if a.dropped_pct > 3.0 {
                1
            } else {
                0
            },
            share(1.0 - a.dropped_pct / 100.0),
        ),
        _ => (0, -1.0),
    }
}

/// What the host adds to a session's texts.
pub fn extra_of(a: &Analysis, d: &Detail) -> Extra {
    let (verdict, level) = verdict(a.avg_fps, a.low1_fps, a.dropped_pct);
    Extra {
        verdict,
        level,
        mode: a.present_mode.clone(),
        looks: d.tiles.iter().map(|t| tile_look(&t.id, a)).collect(),
        meta: vec![],
        gqi: if a.gqi.is_finite() {
            format!("GQI {:.2}", a.gqi)
        } else {
            String::new()
        },
    }
}

/// The figure of a row of the comparison (the ids of `texts::compare`), for its bar; NaN when it has none.
pub fn metric_of(id: &str, a: &Analysis) -> f64 {
    match id {
        "average" => a.avg_fps,
        "low1" => a.low1_fps,
        "low01" => a.low01_fps,
        "swing" => a.vrr_swing_hz,
        "uneven" => a.vrr_uneven_pct,
        "gqi" => a.gqi,
        "avg_ms" => a.avg_ms,
        "p95" => a.p95_ms,
        "p99" => a.p99_ms,
        "max" => a.max_ms,
        "displayed" => a.display_fps,
        "dropped" => a.dropped_pct,
        "frames" => a.frames as f64,
        "duration" => a.duration_s,
        _ => f64::NAN,
    }
}

/// The bars of one row: each figure as a share of the largest, 0 for one that is not known or is not above 0.
pub fn bars_of(values: &[f64]) -> Vec<f32> {
    let top = values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0, f64::max);
    values
        .iter()
        .map(|v| {
            if top > 0.0 && v.is_finite() && *v > 0.0 {
                (*v / top) as f32
            } else {
                0.0
            }
        })
        .collect()
}

/// Is there a tile "Performance"? When PresentMon can record, or there is something recorded to see.
pub fn tile_shown(available: bool, sessions: usize) -> bool {
    available || sessions > 0
}

/// The line under the tile's name: "12 sessions", and the newest one's game and rate when known ("12 sessions \u{b7} Tropico 6, 60 fps").
pub fn tile_text(sessions: usize, last: Option<(&str, &str)>) -> String {
    let mut out = sessions_line(sessions);
    if let Some((title, fps)) = last
        && !title.is_empty()
    {
        let title: String = if title.chars().count() > 22 {
            title.chars().take(21).collect::<String>() + "\u{2026}"
        } else {
            title.into()
        };
        out += &format!(" \u{b7} {title}");
        if !fps.is_empty() && fps != "\u{2013}" {
            out += &format!(", {fps} fps");
        }
    }
    out
}

/// The one clock (stopped at `LCO_FROZEN_NOW` in the picture net, the real one otherwise).
pub fn unix_now() -> i64 {
    lco_media::data::now()
}

/// Is the answer of a read of `path` (asked as number `ver`) still wanted? Only when no newer ask was made and
/// the session is still the one in front: a trashed one, or one that was left, is not put back.
pub fn shown_answer_wanted(ver: u64, now: u64, chosen: Option<&Path>, path: &Path) -> bool {
    ver == now && chosen == Some(path)
}

/// The sessions of `key` (all of them for ""): the files our own index says belong to that game.
pub fn sessions_for(files: Vec<SessionFile>, index: &Index, key: &str) -> Vec<SessionFile> {
    files
        .into_iter()
        .filter(|f| key.is_empty() || index.get(&f.file_name).is_some_and(|e| e.key == key))
        .collect()
}

/// A game's name as it is compared: lower case, without the signs (™, ®, ©) and without anything that is not a letter or
/// a digit, so "Tropico 6", "TROPICO 6™" and "Tropico: 6" are the same name ("TROPICO 6(TM)" is not: its TM is letters).
pub fn name_form(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The library games by their name: the key of the one game that has that name. Two games with one name have none (it
/// would be a guess). Built once for a fill of the page.
#[derive(Default)]
pub struct NameKeys(
    HashMap<String, Option<String>>,
    std::collections::HashSet<String>,
);

impl NameKeys {
    pub fn of<'a>(games: impl IntoIterator<Item = (i64, &'a str)>) -> NameKeys {
        let mut m: HashMap<String, Option<String>> = HashMap::new();
        let mut ids = std::collections::HashSet::new();
        for (id, name) in games {
            ids.insert(id.to_string());
            let f = name_form(name);
            if f.is_empty() {
                continue;
            }
            match m.entry(f) {
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(Some(id.to_string()));
                }
                std::collections::hash_map::Entry::Occupied(mut o) => {
                    // the same game twice (one id) stays; another game with that name makes it unknown
                    if o.get().as_deref() != Some(id.to_string().as_str()) {
                        o.insert(None);
                    }
                }
            }
        }
        NameKeys(m, ids)
    }
    /// Whether the library has a game with this key.
    pub fn has(&self, key: &str) -> bool {
        self.1.contains(key)
    }
    /// The key of the game called `name`, when there is exactly one.
    pub fn key_of(&self, name: &str) -> Option<String> {
        self.0.get(&name_form(name)).cloned().flatten()
    }
}

/// The library key of a session: the one our index wrote down while that game is still in the library (a deleted or
/// re-added game has another id), else the one game whose name is the session's.
pub fn session_key(entry: Option<&IndexEntry>, title: &str, names: &NameKeys) -> String {
    entry
        .map(|e| e.key.clone())
        .filter(|k| names.has(k))
        .or_else(|| names.key_of(title))
        .unwrap_or_default()
}

/// What a session is called: the game's name we wrote down, else the process in the file's name, else the file's.
pub fn session_title(entry: Option<&IndexEntry>, f: &SessionFile) -> String {
    entry
        .map(|e| e.name.clone())
        .filter(|n| !n.is_empty())
        .or_else(|| Some(f.process.clone()).filter(|p| !p.is_empty()))
        .unwrap_or_else(|| f.file_name.clone())
}

/// The games the user hid, for the lists of every game's sessions: with the newest first they say what was played last.
#[derive(Default)]
pub struct Quiet {
    keys: std::collections::HashSet<String>,
    /// the names (as they are compared) only hidden games have
    names: std::collections::HashSet<String>,
}

impl Quiet {
    /// Of the library's games: id, name, hidden.
    pub fn of<'a>(games: impl IntoIterator<Item = (i64, &'a str, bool)>) -> Quiet {
        let (mut q, mut shown) = (Quiet::default(), std::collections::HashSet::new());
        for (id, name, hidden) in games {
            if hidden {
                q.keys.insert(id.to_string());
                q.names.insert(name_form(name));
            } else {
                shown.insert(name_form(name));
            }
        }
        q.names.retain(|n| !shown.contains(n));
        q
    }

    /// Without the sessions of those games. One that belongs to no game of the library goes by its name.
    pub fn without(
        &self,
        files: Vec<SessionFile>,
        index: &Index,
        names: &NameKeys,
    ) -> Vec<SessionFile> {
        let quiet = |f: &SessionFile| {
            let entry = index.get(&f.file_name);
            let title = session_title(entry, f);
            match session_key(entry, &title, names) {
                k if k.is_empty() => self.names.contains(&name_form(&title)),
                k => self.keys.contains(&k),
            }
        };
        files.into_iter().filter(|f| !quiet(f)).collect()
    }
}

/// The count and the list line of "N sessions".
pub fn sessions_line(n: usize) -> String {
    match n {
        1 => "1 session".into(),
        n => format!("{n} sessions"),
    }
}

/// "3 games · 12 sessions": the page's top-right line.
pub fn games_line(games: usize, sessions: usize) -> String {
    let g = match games {
        1 => "1 game".to_string(),
        n => format!("{n} games"),
    };
    format!("{g} \u{b7} {}", sessions_line(sessions))
}

/// The group a session belongs to: its game's library key, else its title in the form names are compared in (so unknown
/// games with one name sit together).
pub fn group_id(key: &str, title: &str) -> String {
    if key.is_empty() {
        format!("name:{}", name_form(title))
    } else {
        key.to_string()
    }
}

/// How sessions (given by the group of each, newest first) are put together by game: the games in the order of their
/// first (newest) session, each game's sessions together, newest first as they were. Returns the order (`order[n]` is
/// the old index of the session that comes n-th) and each game's (start, count) in that new order.
pub fn group_order(ids: &[String]) -> (Vec<usize>, Vec<(usize, usize)>) {
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut members: Vec<Vec<usize>> = vec![];
    for (i, id) in ids.iter().enumerate() {
        let g = *at.entry(id.as_str()).or_insert_with(|| {
            members.push(vec![]);
            members.len() - 1
        });
        members[g].push(i);
    }
    let mut order = Vec::with_capacity(ids.len());
    let mut groups = Vec::with_capacity(members.len());
    for m in members {
        groups.push((order.len(), m.len()));
        order.extend(m);
    }
    (order, groups)
}

/// The games of sessions that are already put together: runs of equal adjacent ids, as (start, count). Unlike
/// `group_order` it never moves anything, so it always matches the order of `shown` (a key that changed since the list
/// was made can only split a game, never mix up indexes).
pub fn group_runs(ids: &[String]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = vec![];
    for (i, id) in ids.iter().enumerate() {
        match runs.last_mut() {
            Some((start, count)) if ids[*start] == *id => {
                *count += 1;
            }
            _ => runs.push((i, 1)),
        }
    }
    runs
}

pub fn tilde(p: &Path) -> String {
    let t = p.display().to_string();
    match std::env::var("HOME") {
        Ok(h) if !h.is_empty() && t.starts_with(&format!("{h}/")) => format!("~{}", &t[h.len()..]),
        _ => t,
    }
}

pub fn available() -> bool {
    presentmon::layer_installed() && presentmon::presentmon_bin().is_some()
}

#[cfg(test)]
#[path = "presentmon_tests.rs"]
mod tests;
