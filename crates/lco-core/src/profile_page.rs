//! What the profile page and its panels used to work out for themselves (Theme API 1.21), made once for every host:
//! the fact in turn (`Profile.fact`), the two value bars and a game's bars (`Profile.bars`, `Game.playtime-part`),
//! the speech bubble (`Profile.says`), the rows of the first slate (`Profile.rows`) and the theme picker's cursor.
//!
//! Each function holds what a `.slint` file did; the tests in `profile_page_tests.rs` pin the old results, the facts
//! rotation against a copy of the old chain of ternaries.
use crate::ui_words::tr;

/// One fact of the profile, as `Profile.facts` has it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fact<'a> {
    /// "games", "installed", "playtime", "last-played", "favourites", "longest", "week"
    pub key: &'a str,
    /// the fact in words; "" while it is not known
    pub text: &'a str,
    /// "value", "unknown", "loading"
    pub state: &'a str,
    /// the fact as a number
    pub num: f64,
}

/// How many facts the profile page looks at (the old theme had a term for each of eight).
pub const FACTS_SEEN: usize = 8;
/// How far the turn looks ahead for the next fact that is shown.
const LOOK_AHEAD: usize = 7;

fn known(f: &Fact) -> bool {
    !f.text.is_empty() && f.state != "unknown" && f.state != "loading"
}

/// "installed" that says what "games" says already (a host that lists only installed games has the same number twice).
fn said_already(facts: &[Fact], f: &Fact) -> bool {
    f.key == "installed"
        && facts
            .iter()
            .any(|g| g.key == "games" && known(g) && g.text == f.text)
}

/// A fact the profile block may show: known, not "longest" (a bar's measure, not a line), and what the theme's `fact`
/// parameter (`only`) lets through: "" and "all" every one (but not the same number twice, see `said_already`), "none" no
/// one, a key that one. `i` outside the list is not shown.
pub fn fact_shown(facts: &[Fact], only: &str, i: usize) -> bool {
    facts.get(i).is_some_and(|f| {
        known(f)
            && f.key != "longest"
            && only != "none"
            && (((only.is_empty() || only == "all") && !said_already(facts, f)) || f.key == only)
    })
}

/// The word after the value of a fact ("16" "games", "402 h" "played"); "" for a fact whose value says it all.
fn word_after(f: &Fact) -> String {
    let one = f.num == 1.0;
    match f.key {
        "games" if one => tr("game"),
        "games" => tr("games"),
        "installed" => tr("installed"),
        "playtime" => tr("played"),
        "favourites" if one => tr("favourite"),
        "favourites" => tr("favourites"),
        "week" => tr("this week"),
        _ => String::new(),
    }
}

/// `Profile.fact-line` (1.41): a fact as words that stand alone ("16 games", "402 h played", "Played today"); "" while it is
/// not known.
pub fn fact_line(f: &Fact) -> String {
    if !known(f) {
        return String::new();
    }
    if f.key == "last-played" {
        return format!("{} {}", tr("Played"), f.text);
    }
    let after = word_after(f);
    if after.is_empty() {
        f.text.to_string()
    } else {
        format!("{} {after}", f.text)
    }
}

/// One line of `Profile.card` (1.41): the key of its fact, the value and the word after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLine {
    /// "games", "playtime" or "favourites"
    pub key: &'static str,
    /// "402 h"
    pub value: String,
    /// "played"
    pub word: String,
}

/// `Profile.card` (1.41): what a small card about the user lists, always in this order; a fact that is not known is left out.
pub fn card(facts: &[Fact]) -> Vec<CardLine> {
    ["games", "playtime", "favourites"]
        .into_iter()
        .filter_map(|key| {
            let f = facts.iter().find(|f| f.key == key && known(f))?;
            Some(CardLine {
                key,
                value: f.text.to_string(),
                word: word_after(f),
            })
        })
        .collect()
}

fn at_most(len: usize, i: usize) -> usize {
    if len > 0 { i % len } else { 0 }
}

/// The next fact that is shown, going round the list; `i` itself when there is none within seven steps.
pub fn fact_next(facts: &[Fact], only: &str, i: usize) -> usize {
    (1..=LOOK_AHEAD)
        .map(|k| at_most(facts.len(), i + k))
        .find(|&j| fact_shown(facts, only, j))
        .unwrap_or(i)
}

/// The fact in turn: `at` when it is shown, else the next one; `None` when no fact is shown.
pub fn fact_now(facts: &[Fact], only: &str, at: usize) -> Option<usize> {
    let now = if fact_shown(facts, only, at) {
        at
    } else {
        fact_next(facts, only, at)
    };
    fact_shown(facts, only, now).then_some(now)
}

/// Is there a second fact to turn to: the next one after `now` is not `now` itself.
pub fn fact_several(facts: &[Fact], only: &str, at: usize) -> bool {
    let now = if fact_shown(facts, only, at) {
        at
    } else {
        fact_next(facts, only, at)
    };
    fact_next(facts, only, now) != now
}

/// Where the turn goes when the theme says it is half way: the next one after the one in turn (`at` when none is shown).
pub fn fact_after(facts: &[Fact], only: &str, at: usize) -> usize {
    let now = if fact_shown(facts, only, at) {
        at
    } else {
        fact_next(facts, only, at)
    };
    fact_next(facts, only, now)
}

fn counts(f: &Fact, key: &str) -> bool {
    f.key == key && f.state != "unknown" && f.state != "loading"
}

/// The sum of the numbers of the facts of `key` that are known, among the first eight (f32 as in a theme).
pub fn fact_sum(facts: &[Fact], key: &str) -> f32 {
    facts.iter().take(FACTS_SEEN).fold(0.0f32, |a, f| {
        a + if counts(f, key) { f.num as f32 } else { 0.0 }
    })
}

/// The words of the facts of `key` that are known, among the first eight, one after the other.
pub fn fact_words(facts: &[Fact], key: &str) -> String {
    facts
        .iter()
        .take(FACTS_SEEN)
        .filter(|f| counts(f, key))
        .map(|f| f.text)
        .collect()
}

/// The dash of a value that is not known.
pub const DASH: &str = "\u{2014}";

/// A part of a whole as "23/128"; a dash when either is empty.
pub fn pair(a: &str, b: &str) -> String {
    if a.is_empty() || b.is_empty() {
        DASH.to_string()
    } else {
        format!("{a}/{b}")
    }
}

/// `a / b` when both are above zero, else -1 (not known).
pub fn ratio(a: f32, b: f32) -> f32 {
    if a > 0.0 && b > 0.0 { a / b } else { -1.0 }
}

/// One of the two value bars of the profile page.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    /// "installed" or "week"
    pub key: &'static str,
    /// the label ("Installed", "This week")
    pub label: String,
    /// 0..1, -1 while not known
    pub progress: f32,
    /// "23/128", or a dash
    pub text: String,
}

/// `Profile.bars`: "Installed" (installed games against all games) and "This week" (this week's time against all time).
pub fn bars(facts: &[Fact]) -> [Bar; 2] {
    [
        Bar {
            key: "installed",
            label: tr("Installed"),
            progress: ratio(fact_sum(facts, "installed"), fact_sum(facts, "games")),
            text: pair(&fact_words(facts, "installed"), &fact_words(facts, "games")),
        },
        Bar {
            key: "week",
            label: tr("This week"),
            progress: ratio(fact_sum(facts, "week"), fact_sum(facts, "playtime")),
            text: pair(&fact_words(facts, "week"), &fact_words(facts, "playtime")),
        },
    ]
}

/// The two measures a game's bars are drawn against, in seconds; 0 = not known.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Totals {
    /// the longest time of one game
    pub longest: f32,
    /// all time together
    pub all: f32,
}

impl Totals {
    /// Out of the facts.
    pub fn of(facts: &[Fact]) -> Totals {
        Totals {
            longest: fact_sum(facts, "longest"),
            all: fact_sum(facts, "playtime"),
        }
    }
    /// `Game.playtime-part`: the game's time against the longest, -1 when either is not known.
    pub fn part(&self, playtime_s: f32) -> f32 {
        ratio(playtime_s, self.longest)
    }
    /// `Game.playtime-share`: the game's time against all time, -1 when either is not known.
    pub fn share(&self, playtime_s: f32) -> f32 {
        ratio(playtime_s, self.all)
    }
    /// `Game.playtime-share-text`: "43 %", "< 1 %", a dash while not known.
    pub fn share_text(&self, playtime_s: f32) -> String {
        let share = self.share(playtime_s);
        if share < 0.0 {
            DASH.to_string()
        } else if share < 0.01 {
            "< 1 %".to_string()
        } else {
            format!("{} %", (100.0 * share).round() as i64)
        }
    }
}

/// `Profile.says`: what the figure's bubble says: the game that runs, else the user's motto ("" = no bubble).
pub fn says(running_name: Option<&str>, motto: &str) -> String {
    match running_name {
        Some(name) => format!("{}: {name}", tr("Playing")),
        None => motto.to_string(),
    }
}

/// One row of the first slate of the profile page.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileRow {
    /// "continue", "profile", "avatar"
    pub id: &'static str,
    /// the row's words
    pub label: String,
    /// the game's name for "continue", else ""
    pub value: String,
    /// false when there is nothing to continue with
    pub enabled: bool,
}

/// `Profile.rows`: "Back to the game" (a game runs) or "Continue" (the game played last), "Profile", "My avatar".
pub fn profile_rows(running_name: Option<&str>, last_name: Option<&str>) -> [ProfileRow; 3] {
    let (label, value, enabled) = match (running_name, last_name) {
        (Some(n), _) => (tr("Back to the game"), n.to_string(), true),
        (None, Some(n)) => (tr("Continue"), n.to_string(), true),
        (None, None) => (tr("Continue"), String::new(), false),
    };
    [
        ProfileRow {
            id: "continue",
            label,
            value,
            enabled,
        },
        ProfileRow {
            id: "profile",
            label: tr("Profile"),
            value: String::new(),
            enabled: true,
        },
        ProfileRow {
            id: "avatar",
            label: tr("My avatar"),
            value: String::new(),
            enabled: true,
        },
    ]
}

/// What "continue" does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Continue {
    /// go back to the game that runs
    Focus(String),
    /// play the game played last
    Launch(String),
    /// nothing to go on with
    Nothing,
}

/// The decision of "continue": the game that runs, else the one played last, else nothing.
pub fn continue_with(running_key: Option<&str>, last_key: Option<&str>) -> Continue {
    match (running_key, last_key) {
        (Some(k), _) => Continue::Focus(k.to_string()),
        (None, Some(k)) => Continue::Launch(k.to_string()),
        (None, None) => Continue::Nothing,
    }
}

/// `Themes.active-index`: the place of the first active theme, 0 when none is.
pub fn active_theme_index(active: &[bool]) -> usize {
    active.iter().position(|&a| a).unwrap_or(0)
}

/// Is a message of `Themes.diagnostics` one the picker says about the active theme: its theme is that one and it is not "info".
pub fn is_active_message(active_theme_id: &str, theme_id: &str, level: &str) -> bool {
    theme_id == active_theme_id && level != "info"
}

#[cfg(test)]
#[path = "profile_page_tests.rs"]
mod tests;
