//! What the page "updates" says (Theme API 1.64, `Updates`): one update for Foyer and all its parts, and what is new in it. Made from what the
//! updater (`updates_words::View`) and the parts know; no window, no files and no clock here. SPDX-License-Identifier: GPL-3.0-only
use super::updates_words::{self as foyer, Busy as FoyerBusy, Place, View};
use lco_api::mirror::{UpdateNews, UpdateRow};
use lco_core::captures::when_text;
use lco_core::downloads::size_text;
use lco_parts::page::Busy;
use std::time::{Duration, UNIX_EPOCH};

/// What a press of a row does.
pub const UPDATE: &str = "update";
pub const PARTS: &str = "parts";
pub const LATER: &str = "later";
pub const STOP: &str = "stop";
pub const STOP_PARTS: &str = "stop-parts";
pub const RESTART: &str = "restart";
pub const RESTART_PARTS: &str = "restart-parts";
pub const BACK: &str = "return";
pub const LOOK: &str = "look";
pub const AUTO: &str = "auto";
pub const VERSIONS: &str = "versions";

/// A newer version of a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub version: String,
    pub notes: String,
    pub size: u64,
}

/// What is done with a part now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub name: &'static str,
    pub busy: Busy,
    /// so many come after it
    pub more: usize,
}

/// What is known of the parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parts {
    pub new: Vec<Part>,
    /// the controllers are among them: the desktop asks for the password
    pub asks: bool,
    pub looking: bool,
    pub job: Option<Job>,
    /// what went wrong, a sentence for each
    pub wrong: Vec<String>,
    /// themes that were exchanged: they are drawn when Foyer starts again. (A program is not among them: its next start is
    /// the new one, whatever Foyer does.)
    pub old: Vec<Part>,
}

/// What the page is made from.
pub struct Seen<'a> {
    pub foyer: &'a View<'a>,
    pub parts: &'a Parts,
    pub auto: bool,
    /// Foyer starts again by itself when it has its new version: "Update now" was pressed, and the page is still open
    pub goes: bool,
}

/// The left side: how things stand and what can be done about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub state: &'static str,
    pub title: String,
    pub lines: Vec<String>,
    pub tone: &'static str,
    /// 0..1, or -1
    pub progress: f32,
    pub buttons: Vec<UpdateRow>,
}

fn button(id: &str, text: impl Into<String>) -> UpdateRow {
    UpdateRow {
        id: id.into(),
        kind: "button".into(),
        text: text.into(),
        enabled: true,
        ..UpdateRow::default()
    }
}

fn card(state: &'static str, title: impl Into<String>, lines: &[&str]) -> Card {
    Card {
        state,
        title: title.into(),
        lines: (lines.iter().filter(|l| !l.is_empty()))
            .map(|l| l.to_string())
            .collect(),
        tone: "",
        progress: -1.0,
        buttons: vec![],
    }
}

impl Card {
    fn with(mut self, l: impl IntoIterator<Item = UpdateRow>) -> Card {
        self.buttons.extend(l);
        self
    }
    fn tone(self, tone: &'static str) -> Card {
        Card { tone, ..self }
    }
}

/// "Recorder", "Recorder and Lutris", "Recorder, Lutris and Downloads".
fn names(l: &[&str]) -> String {
    match l {
        [] => String::new(),
        [one] => one.to_string(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// How far it is, 0..1.
fn part_of(there: u64, size: u64) -> f32 {
    match size {
        0 => -1.0,
        _ => (there as f64 / size as f64).clamp(0.0, 1.0) as f32,
    }
}

impl Seen<'_> {
    pub fn card(&self) -> Card {
        let p = self.parts;
        let mut c = self
            .placed()
            .or_else(|| self.foyer_works())
            .or_else(|| self.looks())
            .or_else(|| self.part_works())
            .or_else(|| self.foyer_offer())
            .or_else(|| self.parts_offer())
            .or_else(|| self.only_restart())
            .unwrap_or_else(|| self.nothing());
        // a part that failed is no news while something else goes on
        if matches!(c.state, "ready" | "current" | "") && !p.wrong.is_empty() {
            c.lines.extend(p.wrong.iter().take(2).cloned());
            c.tone = "warn";
        }
        c
    }

    /// Something else lies where Foyer was started from, or its files are half exchanged.
    fn placed(&self) -> Option<Card> {
        let v = self.foyer;
        if !v.kind.updates() || !(v.half || v.place != Place::Itself) {
            return None;
        }
        let r = v.main();
        Some(match r.id {
            foyer::RESTART => {
                card("restart", "Foyer has to restart", &[&r.help]).with([UpdateRow {
                    enabled: r.on,
                    ..button(RESTART, "Restart now")
                }])
            }
            _ => card("trouble", "No updates now", &[&r.help]).tone("warn"),
        })
    }

    fn foyer_works(&self) -> Option<Card> {
        let v = self.foyer;
        let s = v.state;
        let offer = s.offer(v.here).filter(|_| v.kind.updates());
        let size = offer.and_then(|i| s.package(i)).map_or(0, |p| p.size);
        let comes = offer.map_or("Foyer is on its way".into(), |i| {
            format!("Foyer {} is on its way", i.version)
        });
        let leave = match self.goes {
            true => "Foyer restarts by itself when it is done.",
            false => "You can leave this page. Foyer says when it is ready.",
        };
        match v.busy {
            FoyerBusy::Fetching(n) => {
                let far = format!("{} of {}", size_text(n.min(size)), size_text(size));
                let mut c = card("working", comes, &[&far, leave]).with([button(STOP, "Stop")]);
                c.progress = part_of(n, size);
                return Some(c);
            }
            FoyerBusy::Checking => {
                return Some(
                    card("working", comes, &["Checking the download...", leave])
                        .with([button(STOP, "Stop")]),
                );
            }
            FoyerBusy::Looking | FoyerBusy::No => {}
        }
        if let Some(n) = &s.next {
            let r = v.main();
            let line = match r.on {
                true => "It goes in when Foyer starts again, which takes a few seconds.",
                false => &r.help,
            };
            let restart = UpdateRow {
                enabled: r.on,
                ..button(RESTART, "Restart now")
            };
            let title = format!("Foyer {} is here", n.set.version);
            return Some(card("restart", title, &[line]).with([restart, button(LATER, "Later")]));
        }
        if offer.is_some() && s.wanted && v.wrong.is_none_or(|w| !w.get) {
            let line = match v.game {
                true => "The download goes on when the game is closed.",
                false => "Starting the download...",
            };
            return Some(card("working", comes, &[line]).with([button(STOP, "Stop")]));
        }
        None
    }

    fn looks(&self) -> Option<Card> {
        let v = self.foyer;
        (v.busy == FoyerBusy::Looking || self.parts.looking).then(|| {
            let have = format!("You have Foyer {}.", v.here);
            let wait = UpdateRow {
                enabled: false,
                ..button(LOOK, "Checking...")
            };
            card("looking", "Checking for updates", &[&have]).with([wait])
        })
    }

    fn part_works(&self) -> Option<Card> {
        let j = self.parts.job.as_ref()?;
        let line = match j.busy {
            Busy::Fetching(n, all) => format!("{} of {}", size_text(n.min(all)), size_text(all)),
            Busy::Waiting(lco_parts::page::For::Game) => {
                "It waits until the game is closed.".into()
            }
            Busy::Waiting(_) => "It waits until its work is done.".into(),
            Busy::Checking | Busy::No => "Checking and putting it in...".into(),
        };
        let more = match j.more {
            0 => String::new(),
            1 => "One more comes after it.".into(),
            n => format!("{n} more come after it."),
        };
        let mut c = card("working", format!("Updating: {}", j.name), &[&line, &more])
            .with([button(STOP_PARTS, "Stop")]);
        if let Busy::Fetching(n, all) = j.busy {
            c.progress = part_of(n, all);
        }
        Some(c)
    }

    /// A newer Foyer, which brings the newer parts along.
    fn foyer_offer(&self) -> Option<Card> {
        let v = self.foyer;
        let s = v.state;
        let i = s.offer(v.here).filter(|_| v.kind.updates())?;
        let size = s.package(i).map_or(0, |p| p.size);
        let r = v.main();
        let have = format!("You have {}.", v.here);
        let again = r.label == "Try again";
        let later = button(LATER, "Later");
        Some(match r.id {
            foyer::GET if !again => {
                let how = format!("{}. Foyer restarts once at the end.", size_text(size));
                card(
                    "ready",
                    format!("Foyer {} is ready", i.version),
                    &[&how, &have],
                )
                .with([button(UPDATE, "Update now"), later])
            }
            foyer::BACK if !again => {
                let went = format!(
                    "You went back to {}. The newer one is still on this PC.",
                    v.here
                );
                let back = UpdateRow {
                    enabled: r.on,
                    ..button(BACK, r.label.clone())
                };
                card(
                    "ready",
                    format!("Foyer {} is there again", i.version),
                    &[if r.on { &went } else { &r.help }],
                )
                .with([back, later])
            }
            _ => {
                let title = match v.wrong.filter(|w| w.get) {
                    Some(_) => "The download did not come through".into(),
                    None => format!("Foyer {} did not go in", i.version),
                };
                let id = if r.id == foyer::BACK { BACK } else { UPDATE };
                let more = s.wanted.then(|| button(STOP, "Stop"));
                let retry = UpdateRow {
                    enabled: r.on,
                    ..button(id, "Try again")
                };
                card("trouble", title, &[&r.help, &have])
                    .tone("warn")
                    .with([retry, more.unwrap_or(later)])
            }
        })
    }

    fn parts_offer(&self) -> Option<Card> {
        let p = self.parts;
        let title = match &p.new[..] {
            [] => return None,
            [one] => format!("{} {} is ready", one.name, one.version),
            l => format!("{} updates are ready", l.len()),
        };
        let all: Vec<&str> = p.new.iter().map(|x| x.name).collect();
        let which = match all.len() {
            1 => String::new(),
            _ => format!("{}.", names(&all)),
        };
        let size = size_text(p.new.iter().map(|x| x.size).sum());
        let how = match (self.foyer.game, p.asks) {
            (true, _) => format!("{size}. It goes in when the game is closed."),
            (_, true) => format!("{size}. Your desktop asks for your password."),
            _ => format!("{size}. Foyer goes on running."),
        };
        Some(
            card("ready", title, &[&which, &how])
                .with([button(PARTS, "Update now"), button(LATER, "Later")]),
        )
    }

    /// Everything is in, and a theme waits for the next start.
    fn only_restart(&self) -> Option<Card> {
        let l: Vec<&str> = self.parts.old.iter().map(|p| p.name).collect();
        let line = format!(
            "{} {} when Foyer starts again.",
            names(&l),
            if l.len() == 1 { "changes" } else { "change" }
        );
        let restart = UpdateRow {
            enabled: !self.foyer.game,
            ..button(RESTART_PARTS, "Restart now")
        };
        (!l.is_empty()).then(|| {
            card("restart", "One restart is left", &[&line]).with([restart, button(LATER, "Later")])
        })
    }

    fn nothing(&self) -> Card {
        let v = self.foyer;
        let s = v.state;
        let here = format!("Version {}", v.here);
        let look = button(LOOK, "Check for updates");
        let newer = (s.found.as_ref()).filter(|i| lco_update::index::newer(&i.version, v.here));
        let r = v.main();
        if v.wrong.is_some_and(|w| !w.get) {
            return card("trouble", "Foyer could not check", &[&r.help, &here])
                .tone("warn")
                .with([button(LOOK, "Try again")]);
        }
        // a copy that cannot change itself says who can
        if let Some(i) = newer.filter(|_| !v.kind.updates()) {
            let title = format!("Foyer {} is out", i.version);
            return card("ready", title, &[&r.help, &here]).with([look]);
        }
        if s.looked == 0 {
            return card("", format!("Foyer {}", v.here), &["Not checked yet."]).with([look]);
        }
        let when = when_text(UNIX_EPOCH + Duration::from_secs(s.looked), v.now);
        let when = format!("Last check: {when}");
        let ahead = (s.found.as_ref()).filter(|i| v.here.cmp_precedence(&i.version).is_gt());
        let line = ahead.map_or(here, |_| r.help);
        card("current", "Foyer is up to date", &[&line, &when])
            .tone("good")
            .with([look])
    }

    /// What stands below the buttons.
    pub fn below(&self) -> [UpdateRow; 2] {
        [
            UpdateRow {
                id: AUTO.into(),
                kind: "toggle".into(),
                text: "Update by itself".into(),
                help: BY_ITSELF.into(),
                flag: self.auto,
                enabled: true,
            },
            UpdateRow {
                id: VERSIONS.into(),
                kind: "page".into(),
                text: "Versions and repair".into(),
                help: "The version of each part, the way back to an older one, and repair.".into(),
                enabled: true,
                ..UpdateRow::default()
            },
        ]
    }

    /// The right side: a few words beside its heading, and the news.
    pub fn news(&self) -> (String, Vec<UpdateNews>) {
        let (v, p) = (self.foyer, self.parts);
        let found = v.news().filter(|_| v.kind.updates() || p.new.is_empty());
        let offered = found.filter(|(n, _)| lco_update::index::newer(n, v.here));
        // what can be had, else what came and waits for the restart
        let parts = [&p.new, &p.old].into_iter().find(|l| !l.is_empty());
        if let (None, Some(parts)) = (offered, parts) {
            let side = match &parts[..] {
                [one] => format!("{} {}", one.name, one.version),
                _ => String::new(),
            };
            let titled = parts.len() > 1;
            let l = parts.iter().flat_map(|x| {
                let title = titled.then(|| UpdateNews {
                    kind: "title".into(),
                    text: format!("{} {}", x.name, x.version),
                    ..UpdateNews::default()
                });
                let said = match x.notes.trim() {
                    "" => "Nothing was written about it.",
                    t => t,
                };
                title.into_iter().chain(pieces(said))
            });
            return (side, l.collect());
        }
        match found {
            Some((n, t)) => (format!("Foyer {n}"), pieces(t)),
            None => (String::new(), vec![]),
        }
    }
}

/// What the switch does, here and in the list of a theme without the page.
pub const BY_ITSELF: &str = "Once a day Foyer looks for updates and fetches them, never while you play. Parts go in at once, a new Foyer when it starts the next time.";

/// What a page of a release says to somebody who has Foyer already is left out of its news.
const NOT_HERE: [&str; 5] = [
    "Download",
    "Your PC needs",
    "Known limits",
    "Source",
    "Licences",
];

/// Notes as the release tool takes them ("- one thing" per line, or a page in Markdown) in pieces.
pub fn pieces(t: &str) -> Vec<UpdateNews> {
    let mut l: Vec<UpdateNews> = vec![];
    let mut skips = false;
    // a line that goes on from the one before
    let mut open = false;
    let lines: Vec<&str> = t.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let inner = line.trim();
        if inner.is_empty() {
            open = false;
            continue;
        }
        let item = ["- ", "* ", "\u{2022} "]
            .iter()
            .find_map(|m| inner.strip_prefix(m));
        let next = lines[i + 1..]
            .iter()
            .map(|x| x.trim())
            .find(|x| !x.is_empty());
        let marked = inner.trim_start_matches('#');
        let heads = marked.len() < inner.len() && marked.starts_with(' ');
        // the name of the whole text says nothing the heading does not
        if inner.starts_with("# ") {
            continue;
        }
        let short = item.is_none()
            && !open
            && inner.chars().count() <= 24
            && !inner.ends_with(['.', '!', '?', ',', ';'])
            && next.is_some_and(|n| n.starts_with("- "));
        if heads || short {
            let text = plain(marked.trim().trim_end_matches(':'));
            skips = NOT_HERE.contains(&text.as_str());
            open = false;
            if !skips {
                l.push(UpdateNews {
                    kind: "head".into(),
                    text,
                    ..UpdateNews::default()
                });
            }
            continue;
        }
        if skips {
            continue;
        }
        match item {
            Some(t) => {
                let (lead, text) = lead_of(t);
                l.push(UpdateNews {
                    kind: "item".into(),
                    lead,
                    text,
                });
            }
            None if open => {
                if let Some(x) = l.last_mut() {
                    x.text = format!("{} {}", x.text, plain(inner)).trim().into();
                }
            }
            None => l.push(UpdateNews {
                kind: "text".into(),
                text: plain(inner),
                ..UpdateNews::default()
            }),
        }
        open = true;
    }
    // a heading with nothing below it
    let bare: Vec<bool> = (0..l.len())
        .map(|i| l[i].kind == "head" && l.get(i + 1).is_none_or(|n| n.kind == "head"))
        .collect();
    let mut bare = bare.into_iter();
    l.retain(|_| !bare.next().unwrap_or(false));
    l
}

/// The words an item begins with: those in `**`, or a first sentence that is short and not the only one.
fn lead_of(t: &str) -> (String, String) {
    if let Some((lead, rest)) = t.strip_prefix("**").and_then(|t| t.split_once("**")) {
        // "**Lumen has a button** in the library": the sentence goes on, so it stays in one piece
        let ends = lead.ends_with(['.', '!', '?', ':']) || rest.trim().is_empty();
        if ends && !rest.trim().is_empty() {
            return (plain(lead.trim_end_matches(':')), plain(rest.trim()));
        }
        return (String::new(), plain(t));
    }
    match t.split_once(". ") {
        Some((a, rest)) if a.chars().count() <= 48 && !rest.trim().is_empty() => {
            (format!("{}.", plain(a)), plain(rest.trim()))
        }
        _ => (String::new(), plain(t)),
    }
}

/// Without the marks of Markdown: `**`, backquotes, and links as their words.
fn plain(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('[') {
        let (before, from) = rest.split_at(i);
        out.push_str(before);
        let link = from[1..]
            .split_once("](")
            .and_then(|(words, more)| Some((words, more.split_once(')')?.1)));
        match link.filter(|(w, _)| !w.contains(['[', ']'])) {
            Some((words, after)) => {
                out.push_str(words);
                rest = after;
            }
            None => {
                out.push('[');
                rest = &from[1..];
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "")
}

#[cfg(test)]
#[path = "update_page_words_tests.rs"]
mod tests;
