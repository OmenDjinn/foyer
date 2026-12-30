//! The pages as data: what each shows, and for every row its test, its command and what comes before it.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod end;
mod first;
mod rest;

use crate::facts::{Facts, Lock, Updates};
use crate::model::*;
use crate::settings::Notes;
use lco_core::config::Config;
use std::collections::BTreeMap;

/// Where our package is copied to before its command names it. No `$HOME` in any command.
pub(crate) const CACHE: &str = "~/.cache/foyer-setup";

const NOT_BY_FOYER: &str =
    "This Foyer comes with a newer version. Updating Foyer itself does not install it.";

/// What steaminput-shim is called here: by the game it is for.
const STEAM_ONLY: &str = "Monster Hunter Wilds controller fix";

/// A row's command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cmd {
    /// Goes before everything else (the update, the multilib list).
    First(String),
    /// Packages from the system's lists.
    Repo(Vec<String>),
    /// Our packages, by file name.
    Ours(Vec<String>),
    /// Community packages.
    Aur(&'static str, Vec<String>),
    /// Any other line. `stop`: Ctrl+C does no harm.
    Line { line: String, stop: bool },
}

impl Cmd {
    pub fn line(&self) -> String {
        match self {
            Cmd::First(l) | Cmd::Line { line: l, .. } => l.clone(),
            Cmd::Repo(p) => format!("sudo pacman -S --needed {}", p.join(" ")),
            Cmd::Ours(files) => {
                let paths: Vec<String> = files.iter().map(|f| format!("{CACHE}/{f}")).collect();
                format!("sudo pacman -U {}", paths.join(" "))
            }
            Cmd::Aur(helper, p) => format!("{helper} -S --needed --sudoloop {}", p.join(" ")),
        }
    }
    /// A package transaction is never interrupted.
    pub fn stoppable(&self) -> bool {
        matches!(self, Cmd::Line { stop: true, .. })
    }
}

/// One requirement.
#[derive(Debug, Clone, Default)]
pub(crate) struct Step {
    pub id: &'static str,
    pub name: String,
    pub why: String,
    pub ready: bool,
    /// The page is not done without it.
    pub required: bool,
    pub cmd: Option<Cmd>,
    /// What must come first; set only while it has not.
    pub wait: Option<String>,
    /// The user's own to do.
    pub hand: bool,
    /// The word while it is not ready, instead of the state's own.
    pub word: Option<String>,
    pub one_line: bool,
    /// Its command is the user's to copy: the window never runs it.
    pub copy_only: bool,
    /// Its command cannot be copied: it only works while the window is open.
    pub no_copy: bool,
    /// It is here and works, and a newer one came with this Foyer.
    pub older: bool,
    /// Cannot be had here: the word that says why.
    pub unavailable: Option<String>,
    pub skipped: Option<String>,
    /// "Install all missing" takes it.
    pub all: bool,
    pub buttons: Vec<ButtonView>,
    pub fields: Vec<FieldView>,
}

impl Step {
    pub fn new(id: &'static str, name: &str, why: &str, ready: bool) -> Step {
        Step {
            id,
            name: name.into(),
            why: why.into(),
            ready,
            all: true,
            ..Step::default()
        }
    }
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub fn cmd(mut self, cmd: Cmd) -> Self {
        self.cmd = Some(cmd);
        self
    }
    pub fn line(self, line: impl Into<String>) -> Self {
        self.cmd(Cmd::Line {
            line: line.into(),
            stop: true,
        })
    }
    /// Waits for `what` while `unmet`.
    pub fn after(mut self, unmet: bool, what: &str) -> Self {
        if unmet && self.wait.is_none() {
            self.wait = Some(what.into());
        }
        self
    }
    pub fn copy_only(mut self) -> Self {
        self.copy_only = true;
        self.all = false;
        self
    }
    pub fn hand(mut self) -> Self {
        self.hand = true;
        self
    }
    pub fn word(mut self, word: &str) -> Self {
        self.word = Some(word.into());
        self
    }
    pub fn one_line(mut self) -> Self {
        self.one_line = true;
        self
    }
    pub fn not_in_all(mut self) -> Self {
        self.all = false;
        self
    }
    /// Only looks whether what is there works: without it the part is still set up.
    pub fn is_test(&self) -> bool {
        matches!(
            self.id,
            "addon.check" | "record.test" | "pm.test" | "pm.steam" | "scsk.check"
        )
    }
    pub fn unavailable(mut self, word: &str) -> Self {
        self.unavailable = Some(word.into());
        self
    }
    pub fn button(mut self, label: &str, action: Action) -> Self {
        self.buttons.push(ButtonView {
            label: label.into(),
            action,
        });
        self
    }
    pub fn field(mut self, id: &str, label: &str) -> Self {
        self.fields.push(FieldView {
            id: id.into(),
            label: label.into(),
        });
        self
    }
    /// Can its command run now?
    pub fn runnable(&self) -> bool {
        !self.ready
            && self.wait.is_none()
            && self.unavailable.is_none()
            && self.skipped.is_none()
            && self.cmd.is_some()
    }
}

/// What a page is made of.
#[derive(Debug, Clone)]
pub(crate) enum Entry {
    Step(Step),
    Item(Item),
    Fold {
        id: &'static str,
        name: String,
        why: String,
        items: Vec<Entry>,
    },
}

impl From<Step> for Entry {
    fn from(s: Step) -> Entry {
        Entry::Step(s)
    }
}
impl From<Item> for Entry {
    fn from(i: Item) -> Entry {
        Entry::Item(i)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Page {
    /// ", required"
    pub kicker: &'static str,
    pub title: String,
    pub lead: String,
    pub notes: Vec<(String, String)>,
    pub blocks: Vec<(Option<String>, Vec<Entry>)>,
    /// Set on the pages that can be skipped: what that means.
    pub skip_text: Option<&'static str>,
    pub footer_note: String,
    /// The word on the button that moves on.
    pub go_on: Option<&'static str>,
}

impl Page {
    pub fn titled(title: &str, lead: &str) -> Page {
        Page {
            title: title.into(),
            lead: lead.into(),
            ..Page::default()
        }
    }
    pub fn note(mut self, head: &str, text: &str) -> Page {
        self.notes.push((head.into(), text.into()));
        self
    }
    pub fn block(mut self, heading: Option<&str>, items: Vec<Entry>) -> Page {
        if !items.is_empty() {
            self.blocks.push((heading.map(str::to_owned), items));
        }
        self
    }
    /// Every requirement on the page, inside folds too.
    pub fn steps(&self) -> Vec<&Step> {
        fn walk<'a>(items: &'a [Entry], out: &mut Vec<&'a Step>) {
            for e in items {
                match e {
                    Entry::Step(s) => out.push(s),
                    Entry::Fold { items, .. } => walk(items, out),
                    Entry::Item(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        for (_, items) in &self.blocks {
            walk(items, &mut out);
        }
        out
    }
}

/// What the pages are made from.
pub(crate) struct Ctx<'a> {
    pub facts: &'a Facts,
    pub notes: &'a Notes,
    /// Foyer's settings as they are (the defaults when there is no file).
    pub config: &'a Config,
    /// What the user changed and is not written yet: id of the switch or pick to its value.
    pub drafts: &'a BTreeMap<String, usize>,
    pub pad_running: Option<bool>,
    pub pad_heard: &'a str,
    /// Pages whose choices are waiting for Foyer to be closed.
    pub unsaved: &'a BTreeMap<PageId, String>,
    /// sudo turned a command away since the window opened.
    pub sudo_refused: bool,
    /// Seconds since 1970.
    pub now: u64,
}

/// The next command of "Install all missing": the first kind that has something, all of that kind in one.
pub(crate) fn batch(page: &Page) -> Option<(Cmd, Vec<&'static str>)> {
    let steps: Vec<&Step> = page
        .steps()
        .into_iter()
        .filter(|s| s.all && s.runnable())
        .collect();
    let ids = |want: fn(&Cmd) -> bool| -> Vec<(&'static str, &Cmd)> {
        steps
            .iter()
            .filter_map(|s| Some((s.id, s.cmd.as_ref()?)))
            .filter(|(_, c)| want(c))
            .collect()
    };
    let first = ids(|c| matches!(c, Cmd::First(_)));
    if let Some((id, cmd)) = first.first() {
        return Some(((*cmd).clone(), vec![id]));
    }
    let merge = |found: &[(&'static str, &Cmd)]| {
        let mut all: Vec<String> = Vec::new();
        for (_, c) in found {
            if let Cmd::Repo(p) | Cmd::Ours(p) | Cmd::Aur(_, p) = c {
                for x in p {
                    if !all.contains(x) {
                        all.push(x.clone());
                    }
                }
            }
        }
        (all, found.iter().map(|(id, _)| *id).collect::<Vec<_>>())
    };
    let repo = ids(|c| matches!(c, Cmd::Repo(_)));
    if !repo.is_empty() {
        let (all, ids) = merge(&repo);
        return Some((Cmd::Repo(all), ids));
    }
    let ours = ids(|c| matches!(c, Cmd::Ours(_)));
    if !ours.is_empty() {
        let (all, ids) = merge(&ours);
        return Some((Cmd::Ours(all), ids));
    }
    let aur = ids(|c| matches!(c, Cmd::Aur(..)));
    if let Some((_, Cmd::Aur(helper, _))) = aur.first() {
        let (all, ids) = merge(&aur);
        return Some((Cmd::Aur(helper, all), ids));
    }
    let line = ids(|c| matches!(c, Cmd::Line { .. }));
    line.first().map(|(id, c)| ((*c).clone(), vec![*id]))
}

/// Are these rows nothing but updates of what is there?
pub(crate) fn only_updates(page: &Page, ids: &[&str]) -> bool {
    let steps = page.steps();
    ids.iter()
        .all(|id| steps.iter().any(|s| s.id == *id && s.older))
}

pub(crate) use end::{how_many_missing, nothing_required_missing};
pub(crate) use rest::{away_value, theme_music};

/// Quotes a path for the shell. `None` when it holds something no quoting makes safe to feed to a terminal.
pub(crate) fn quote(path: &str) -> Option<String> {
    if path.chars().any(char::is_control) {
        return None;
    }
    let safe = !path.is_empty()
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._+-".contains(c));
    Some(if safe {
        path.to_owned()
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    })
}

pub(crate) fn page(ctx: &Ctx, id: PageId) -> Page {
    match id {
        PageId::YourPc => first::your_pc(ctx),
        PageId::Lutris => first::lutris(ctx),
        PageId::Steam => first::steam(ctx),
        PageId::SteamAddon => first::addon(ctx),
        PageId::Overlay => first::overlay(ctx),
        PageId::Controllers => first::controllers(ctx),
        PageId::Recording => rest::recording(ctx),
        PageId::PresentMon => rest::presentmon(ctx),
        PageId::ScsKiller => rest::scskiller(ctx),
        PageId::Saves => rest::saves(ctx),
        PageId::Extras => rest::extras(ctx),
        PageId::Behave => rest::behave(ctx),
        PageId::Finish => end::finish(ctx),
    }
}

impl Ctx<'_> {
    /// Is the system to be updated before anything is installed? Also when nobody can say: an old system gets packages
    /// that need newer libraries than it has, and downloads that are gone.
    pub fn update_first(&self) -> bool {
        self.facts.system.arch
            && self.facts.system.updates != Updates::None
            && !self.notes.updated_lately(self.now)
    }

    /// Packages from the lists, or what stands in the way on this system.
    pub fn repo(&self, step: Step, packages: &[&str]) -> Step {
        let missing: Vec<String> = packages
            .iter()
            .filter(|p| !self.facts.has(p))
            .map(|p| (*p).to_owned())
            .collect();
        let all = if missing.is_empty() {
            packages.iter().map(|p| (*p).to_owned()).collect()
        } else {
            missing
        };
        self.after_the_basics(self.on_arch(step.cmd(Cmd::Repo(all))))
    }

    /// One of our packages.
    pub fn ours(&self, step: Step, name: &str) -> Step {
        match self.facts.bundle.get(name) {
            _ if step.ready => step,
            Some(p) => {
                let mut step = step.cmd(Cmd::Ours(vec![p.file.clone()]));
                step.older = self.facts.has(name);
                self.after_the_basics(self.on_arch(step))
            }
            None => step.unavailable("Not in this version"),
        }
    }

    /// The parts of ours that are here in an older version than the ones that came with this Foyer, all in one row. Foyer's own update
    /// leaves them as they are. Lutris and InputPlumber are not among them: replacing those has conditions, which their pages see to.
    fn newer_parts(&self) -> Option<Step> {
        const PARTS: [(&str, &str); 6] = [
            ("foyer-presentmon", "PresentMon"),
            ("foyer-recorder", "Recorder"),
            ("foyer-steamgrid", "Artwork inside Lutris"),
            ("foyer-aria2", "aria2"),
            ("foyer-ludusavi", "Ludusavi Smart Sync"),
            ("foyer-steaminput", STEAM_ONLY),
        ];
        let f = self.facts;
        let (names, files): (Vec<&str>, Vec<String>) = PARTS
            .into_iter()
            .filter(|(p, _)| f.has(p) && !f.ours_current(p))
            .filter_map(|(p, name)| Some((name, f.bundle.get(p)?.file.clone())))
            .unzip();
        if names.is_empty() {
            return None;
        }
        let mut step =
            Step::new("pc.parts", &names.join(", "), NOT_BY_FOYER, false).cmd(Cmd::Ours(files));
        step.older = true;
        Some(self.after_the_basics(step))
    }

    /// What Foyer's own update left in an older version: a row each for its packages and for the add-on in Steam.
    pub fn updates(&self) -> Vec<Step> {
        self.newer_parts()
            .into_iter()
            .chain(first::newer_addon(self))
            .collect()
    }

    /// Community packages: from the system's own lists where it has them all, else through the AUR helper.
    pub fn extra(&self, step: Step, packages: &[&str]) -> Step {
        let lists = self.facts.system.distro.lists;
        // headers are in every system's lists
        if (packages.iter()).all(|p| lists.contains(p) || p.ends_with("-headers")) {
            self.repo(step, packages)
        } else {
            self.aur(step, packages)
        }
    }

    /// From the community's lists, through whichever helper is here.
    pub fn aur(&self, step: Step, packages: &[&str]) -> Step {
        let helper = self.facts.system.aur;
        let step = step
            .cmd(Cmd::Aur(
                self.facts.system.helper(),
                packages.iter().map(|p| (*p).to_owned()).collect(),
            ))
            .after(helper.is_none(), "the AUR helper");
        self.after_the_basics(self.on_arch(step))
    }

    /// Nothing is installed over an old lock or on an out of date system.
    fn after_the_basics(&self, step: Step) -> Step {
        step.after(self.facts.system.lock == Lock::Left, "the old lock")
            .after(self.update_first(), "System updates")
    }

    fn on_arch(&self, step: Step) -> Step {
        if !step.ready && !self.facts.system.arch {
            step.unavailable("Not on this system yet")
        } else {
            step
        }
    }

    /// A switch or pick as the user left it, else what is set.
    pub fn choice(&self, id: &str, set: usize) -> usize {
        self.drafts.get(id).copied().unwrap_or(set)
    }
    pub fn on(&self, id: &str, set: bool) -> bool {
        self.choice(id, usize::from(set)) != 0
    }
}
