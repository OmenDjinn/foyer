//! The page of one part: what it says and what can be done, made from what is known about it. No window, no files and no clock,
//! so the tests go through every case. SPDX-License-Identifier: GPL-3.0-only

use crate::check::{Report, Word, check};
use crate::fits::Facts;
use crate::list::{Release, Section};
use crate::outside::{Origin, by_setup};
use crate::parts::{BROWSER, CONTROLLERS, DETAILS, Known, SPOTIFY, STEAM_ADDON, is_theme};
use crate::store::{Offer, Store};
use crate::words;

/// All that a page needs to know of a part. It is made beside the window: files are read and the program is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub report: Report,
    pub offer: Offer,
    /// the version one can go back to
    pub before: Option<String>,
    /// what the list says of the version in use
    pub now: Option<Release>,
    /// there is one of the user's own, although ours is used
    pub own: bool,
    /// ours lies here, although the user's own is used
    pub ours: bool,
    /// it can be taken away: it was fetched, or our setup put it into the home folder
    pub goes: bool,
    /// the version that came with Foyer, of an extension that is not switched on
    pub aside: Option<String>,
    /// the last version that was thrown out, and why
    pub failed: Option<(String, String)>,
    /// it is the controller service
    pub service: bool,
    /// a version of it lies packed beside this Foyer, as in its AppImage: nothing has to be fetched
    pub packed: bool,
}

impl View {
    pub fn of(s: &Store, k: &Known, f: &Facts) -> View {
        let report = check(s, k, f);
        let out = s.outside(k);
        let own = out.as_ref().is_some_and(|o| o.origin == Origin::Own);
        let current = s.current(k.id).is_some();
        View {
            now: (report.version.as_ref()).and_then(|v| s.release(k.id, v).cloned()),
            offer: s.offer(k, f),
            before: s.before(k, f),
            goes: k.section != Section::Core
                && (current || out.is_some_and(|o| k.id == SPOTIFY || by_setup(k, &s.dirs, &o))),
            aside: s.aside(k).and_then(|o| o.version),
            own: own && current,
            ours: own && !current && !s.installed(k.id).is_empty(),
            failed: (s.remembered(k.id).failed.pop()).map(|f| (f.version, f.why)),
            service: k.id == CONTROLLERS,
            packed: s.packed(k),
            report,
        }
    }

    /// Is it there at all, whatever is wrong with it?
    pub fn there(&self) -> bool {
        self.report.word != Word::Missing
    }

    /// The newer version that can be installed.
    pub fn newer(&self) -> Option<&Release> {
        self.offer
            .fits
            .as_ref()
            .filter(|_| self.there() && self.report.word != Word::Own)
            // (the service of the distribution is exchanged when somebody asks for ours, not by the way)
            .filter(|_| !(self.service && self.report.word == Word::Spare))
    }
}

/// What goes on with the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Busy {
    #[default]
    No,
    Waiting(For),
    /// so many bytes are there, of so many
    Fetching(u64, u64),
    Checking,
}

/// What it waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// a game runs
    Game,
    /// it is at work itself: shaders are made, a backup runs
    Itself,
    /// another part comes first
    Turn,
}

/// What a press of a row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// fetch this version and use it
    Get(String),
    /// use the one that came with Foyer
    Aside,
    Stop,
    News,
    Back,
    /// use the one the user installed
    Own,
    /// use ours, which lies here
    Ours,
    Check,
    /// close Steam, or for a theme Foyer itself, and start it again
    Restart,
    Remove,
}

impl Do {
    /// The word in the id of its row. The version is not in it: the row stays the same one when a newer version comes.
    pub fn word(&self) -> &'static str {
        match self {
            Do::Nothing => "now",
            Do::Get(_) => "get",
            Do::Aside => "aside",
            Do::Stop => "stop",
            Do::News => "news",
            Do::Back => "back",
            Do::Own => "own",
            Do::Ours => "ours",
            Do::Check => "check",
            Do::Restart => "restart",
            Do::Remove => "remove",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub act: Do,
    pub label: String,
    /// at its right
    pub text: String,
    pub help: String,
}

fn row(act: Do, label: impl Into<String>, text: impl Into<String>, help: impl Into<String>) -> Row {
    Row {
        act,
        label: label.into(),
        text: text.into(),
        help: help.into(),
    }
}

/// `0.3 MB`
pub fn size(b: u64) -> String {
    let tenths = b.div_ceil(100_000);
    match tenths {
        0..100 => format!("{}.{} MB", tenths / 10, tenths % 10),
        _ => format!("{} MB", tenths.div_ceil(10)),
    }
}

fn percent(have: u64, all: u64) -> u64 {
    (have.saturating_mul(100) / all.max(1)).min(100)
}

/// `3 Jan 2027`
fn day(time: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (y, m, d) = lco_base::date::civil_from_days((time / 86_400) as i64);
    format!("{d} {} {y}", MONTHS[(m as usize + 11) % 12])
}

pub fn bytes(r: &Release) -> u64 {
    r.builds.first().map_or(0, |b| b.package.size)
}

/// What stands behind the name of the part in a list.
pub fn summary(v: Option<&View>, busy: Busy) -> String {
    let Some(v) = v else { return String::new() };
    match busy {
        Busy::Waiting(For::Game) => return "After the game".into(),
        Busy::Waiting(_) => return "Waiting".into(),
        Busy::Fetching(a, b) => return format!("Downloading, {} %", percent(a, b)),
        Busy::Checking => return "Installing".into(),
        Busy::No => {}
    }
    match (&v.report.word, v.newer()) {
        (Word::Ready | Word::Older(_) | Word::StillOld | Word::Spare, Some(r)) => {
            format!("{} is available", r.version)
        }
        (Word::Ready | Word::Older(_) | Word::StillOld, None) => words::version(&v.report),
        (w, _) => words::state(w).into(),
    }
}

/// The rows, from the top.
pub fn rows(k: &Known, v: &View, busy: Busy) -> Vec<Row> {
    let mut l = vec![];
    match busy {
        Busy::Fetching(a, b) => l.push(row(
            Do::Stop,
            "Stop the download",
            format!("{} %", percent(a, b)),
            format!(
                "{} of {} are here. The next try goes on from there.",
                size(a),
                size(b)
            ),
        )),
        Busy::Waiting(why) => {
            let help = match why {
                For::Game => "It goes on when your game has ended.",
                For::Itself => "It goes on when what it is doing now is done.",
                For::Turn => "Another part comes first.",
            };
            l.push(row(
                Do::Stop,
                "Do not do it now",
                summary(Some(v), busy),
                help,
            ));
        }
        Busy::Checking => l.push(row(Do::Nothing, "Installing...", "", "")),
        Busy::No => l.extend(main(k, v)),
    }
    let news = v.offer.fits.as_ref().or(v.now.as_ref());
    if let Some(r) = news.filter(|r| !r.notes.is_empty()) {
        l.push(row(
            Do::News,
            "What is new",
            "",
            format!("In version {}.", r.version),
        ));
    }
    if busy != Busy::No {
        return l;
    }
    if let Some(b) = &v.before {
        l.push(row(
            Do::Back,
            format!("Go back to {b}"),
            "Kept on this PC",
            "Foyer then stays with it until there is another new one.",
        ));
    }
    if let (None, Some(r)) = (&v.offer.fits, &v.offer.left) {
        l.push(row(
            Do::Get(r.version.clone()),
            format!("Use {} again", r.version),
            size(bytes(r)),
            "You went back from it.",
        ));
    }
    if v.own {
        l.push(row(
            Do::Own,
            "Use the one you installed",
            "",
            "Foyer then uses your own copy again and does not change it.",
        ));
    }
    if v.there() {
        l.push(row(
            Do::Check,
            "Check it",
            "",
            match is_theme(k) || k.id == BROWSER {
                true => "Looks at every file of it.",
                false => "Looks at every file of it and starts it for a try.",
            },
        ));
    }
    if k.section != Section::Core && v.goes && v.there() {
        l.push(row(
            Do::Remove,
            "Remove",
            "",
            format!(
                "{} then stop working. What you set, recorded and backed up stays.",
                k.without
            ),
        ));
    }
    l
}

/// What there is to do now.
fn main(k: &Known, v: &View) -> Option<Row> {
    let fits = v.offer.fits.as_ref();
    let get = |r: &Release, label: String, help: String| {
        row(Do::Get(r.version.clone()), label, size(bytes(r)), help)
    };
    match &v.report.word {
        Word::Missing if let Some(a) = &v.aside => Some(row(
            Do::Aside,
            format!("Install {a}"),
            "",
            "It came with Foyer, so nothing is downloaded. You can remove it at any time.",
        )),
        Word::Missing => match fits {
            Some(r) => Some(get(
                r,
                format!("Install {}", r.version),
                match k.section {
                    Section::Core => "Foyer downloads it and checks it.".into(),
                    _ => "Foyer downloads it and checks it. You can remove it at any time.".into(),
                },
            )),
            None => Some(row(Do::Nothing, "Not available yet", "", none(v))),
        },
        Word::Own | Word::Other if v.ours => Some(row(
            Do::Ours,
            "Use Foyer's own instead",
            "",
            "Your copy stays where it is, and you can go back to it.",
        )),
        Word::Spare => fits.map(|r| {
            let help = "Foyer then uses its own. The one of your system stays as it is.";
            get(
                r,
                format!("Install Foyer's own, {}", r.version),
                help.into(),
            )
        }),
        Word::Own | Word::Other => fits.map(|r| {
            let help = "Your copy stays where it is, and you can go back to it.";
            get(
                r,
                format!("Use Foyer's own instead, {}", r.version),
                help.into(),
            )
        }),
        Word::Damaged(_) | Word::Broken(_) => {
            // the same version again, or a newer one when there is one
            let same = v
                .now
                .as_ref()
                .filter(|r| !r.builds.is_empty())
                .filter(|_| v.report.origin.is_none() || k.id == STEAM_ADDON);
            match (fits, same, &v.report.word) {
                (Some(r), _, _) => Some(get(r, format!("Update to {}", r.version), String::new())),
                (None, Some(r), Word::Damaged(_)) => Some(get(
                    r,
                    "Repair it".into(),
                    format!("Version {} is fetched again.", r.version),
                )),
                (None, Some(r), Word::Broken(_)) if k.id == STEAM_ADDON => Some(get(
                    r,
                    "Switch it on again".into(),
                    "It was switched off in Steam, in the settings of Millennium.".into(),
                )),
                _ => None,
            }
        }
        Word::Later(why) if fits.is_none() => Some(match why == crate::steam::RUNS {
            true => row(
                Do::Restart,
                "Restart Steam now",
                "",
                "Steam closes and starts again. Or do nothing: it is put in when Foyer starts Steam the next time.",
            ),
            false => row(
                Do::Nothing,
                "Not in Steam yet",
                "",
                words::why(&v.report.word),
            ),
        }),
        Word::StillOld if is_theme(k) && fits.is_none() => Some(row(
            Do::Restart,
            "Start Foyer again now",
            "",
            "The new version is used from then on. Or do nothing: it is used when Foyer starts the next time.",
        )),
        Word::Ready | Word::Older(_) | Word::StillOld | Word::Later(_) => Some(match fits {
            Some(r) => {
                let help = match k.id {
                    CONTROLLERS => {
                        "Your desktop asks for your password. Controllers stop for a moment while the service starts again."
                    }
                    STEAM_ADDON => {
                        "Steam is not stopped. The new version is put in when Steam is closed."
                    }
                    BROWSER => "It is used when the web browser starts the next time.",
                    DETAILS => "It is used at once. What you see of a game is looked up again.",
                    SPOTIFY => "It is used at once. The music plays on.",
                    _ if is_theme(k) => {
                        "Foyer compiles it for a try first. It is used when Foyer starts the next time."
                    }
                    _ => {
                        "What runs now is not stopped. The new version is used from the next time on."
                    }
                };
                get(r, format!("Update to {}", r.version), help.into())
            }
            None => row(Do::Nothing, "Up to date", "", none(v)),
        }),
    }
}

/// Why there is nothing (more) to install.
fn none(v: &View) -> String {
    match &v.offer.not {
        Some((r, why)) => words::unfit(&r.version, why),
        None => String::new(),
    }
}

/// Label, value, and whether it is something bad.
pub fn facts(v: &View) -> Vec<(&'static str, String, bool)> {
    let r = &v.report;
    let mut l = vec![];
    if v.there() {
        l.push(("Installed", words::version(r), false));
    }
    if let Some(n) = v.offer.fits.as_ref().or(v.offer.not.as_ref().map(|n| &n.0)) {
        l.push(("Newest", format!("{}, {}", n.version, day(n.time)), false));
    }
    if v.there() {
        l.push(("From", words::origin(r.origin).into(), false));
    }
    let based = match (r.based_on.is_empty(), &v.offer.fits) {
        (false, _) => r.based_on.clone(),
        (true, Some(n)) => n.based_on.clone(),
        _ => String::new(),
    };
    if !based.is_empty() {
        l.push(("Based on", based, false));
    }
    let needs = v
        .offer
        .fits
        .as_ref()
        .or(v.now.as_ref())
        .map(|r| r.needs.foyer.clone());
    if let Some(n) = needs.filter(|n| !n.is_empty()) {
        l.push(("Works with", format!("Foyer {n} and newer"), false));
    }
    let bad = v.there() && !r.usable();
    l.push(("Status", words::state(&r.word).into(), bad));
    l
}

/// The words under the facts.
pub fn foot(k: &Known, v: &View, wrong: Option<&str>) -> String {
    let mut l: Vec<String> = vec![];
    l.extend(wrong.map(String::from));
    l.push(words::why(&v.report.word));
    if let Some((version, why)) = &v.failed {
        l.push(format!(
            "Version {version} did not work here: {}.",
            why.trim_end_matches('.')
        ));
    }
    l.push(k.summary.into());
    if k.section == Section::Core {
        l.push("It belongs to Foyer and cannot be removed.".into());
    }
    l.retain(|t| !t.is_empty());
    l.join("\n\n")
}
