//! The pages as data: what each shows, and for every row its test, its command and what comes before it.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod end;
mod extras;
mod first;

use crate::facts::{Facts, Lock, Sudo, Tool, Updates};
use crate::model::*;
use crate::settings::Notes;
use crate::shell;
use lco_core::config::Config;
use lco_parts::check::Word;
use lco_parts::parts::{CONTROLLERS, RECORDER, STEAM_ADDON};
use lco_parts::words;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) use end::{away_value, keep_command, keeps};
pub(crate) use first::how_many_missing;

const PARU_AUR: &str = "https://aur.archlinux.org/packages/paru-bin";
const SUDO_WIKI: &str = "https://wiki.archlinux.org/title/Sudo";
/// Built in a fresh folder, in brackets so that the terminal stays where it was. `makepkg -i` would ask for the password once more, whoever
/// gave it a moment ago (it calls `sudo -k`), so the package is installed after it.
const PARU_BUILD: &str = "sudo pacman -S --needed --noconfirm base-devel git && (d=$(mktemp -d) && git clone https://aur.archlinux.org/paru-bin.git \"$d\" && cd \"$d\" && PKGDEST=\"$d\" makepkg --noconfirm && sudo pacman -U --noconfirm \"$d\"/paru-bin-[0-9]*.pkg.tar.*)";

/// A row's command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cmd {
    /// Goes before everything else (the update, the multilib list).
    First(String),
    /// Packages from the system's lists.
    Repo(Tool, Vec<String>),
    /// Community packages.
    Aur(&'static str, Vec<String>),
    /// Foyer's own parts, by id: Foyer installs them itself. `run` starts it, `then` comes after it.
    Parts {
        run: String,
        ids: Vec<&'static str>,
        then: Option<&'static str>,
    },
    /// Any other line. `root`: it asks for the password.
    Line { line: String, root: bool },
}

impl Cmd {
    pub fn line(&self) -> String {
        match self {
            Cmd::First(l) | Cmd::Line { line: l, .. } => l.clone(),
            // the button was the question: what pacman would do by itself is done
            Cmd::Repo(tool, p) => match tool {
                Tool::Apt => format!(
                    "sudo apt-get update && sudo apt-get install -y {}",
                    p.join(" ")
                ),
                Tool::Dnf => format!("sudo dnf install -y {}", p.join(" ")),
                _ => format!("sudo pacman -S --needed --noconfirm {}", p.join(" ")),
            },
            // (community packages are for the user to look at: the helper goes on asking)
            Cmd::Aur(helper, p) => format!("{helper} -S --needed --sudoloop {}", p.join(" ")),
            Cmd::Parts { run, ids, then } => {
                let steam = match ids.contains(&STEAM_ADDON) {
                    true => " --restart-steam",
                    false => "",
                };
                let then = then.map_or(String::new(), |t| format!(" && {t}"));
                format!("{run} --components install {}{steam}{then}", ids.join(" "))
            }
        }
    }
    /// pacman does it, and nobody else may be at work with it.
    pub fn packaged(&self) -> bool {
        matches!(
            self,
            Cmd::First(_) | Cmd::Repo(Tool::Pacman, _) | Cmd::Aur(..)
        )
    }
    /// It is needed that the system is up to date, and that there is a way to install packages.
    fn from_the_lists(&self) -> bool {
        self.packaged() || matches!(self, Cmd::Line { line, .. } if line == PARU_BUILD)
    }
    /// It asks for the password.
    pub fn as_root(&self) -> bool {
        match self {
            Cmd::First(_) | Cmd::Repo(..) | Cmd::Aur(..) => true,
            // the service, and the right of the recorder
            Cmd::Parts { ids, .. } => ids.contains(&CONTROLLERS) || ids.contains(&RECORDER),
            Cmd::Line { root, .. } => *root,
        }
    }
    /// It has questions of its own, besides the password.
    pub fn asks(&self) -> bool {
        matches!(self, Cmd::Aur(..))
    }
    /// Steam closes and starts again.
    pub fn restarts_steam(&self) -> bool {
        matches!(self, Cmd::Parts { ids, .. } if ids.contains(&STEAM_ADDON))
    }
    /// A game would go with it: Steam starts again, or the controller service.
    pub fn stops_a_game(&self) -> bool {
        self.restarts_steam()
            || matches!(self, Cmd::Parts { ids, .. } if ids.contains(&CONTROLLERS))
    }
}

/// One requirement.
#[derive(Debug, Clone, Default)]
pub(crate) struct Step {
    pub id: &'static str,
    pub name: String,
    pub why: String,
    pub ready: bool,
    /// Foyer is not ready without it.
    pub required: bool,
    pub cmd: Option<Cmd>,
    /// What must come first; set only while it has not.
    pub wait: Option<String>,
    /// The user's own to do.
    pub hand: bool,
    /// The word while it is not ready, instead of the state's own.
    pub word: Option<String>,
    /// Its command is the user's to copy: the window never runs it.
    pub copy_only: bool,
    /// Its command cannot be copied: it only works while the window is open.
    pub no_copy: bool,
    /// Cannot be had here: the word that says why.
    pub unavailable: Option<String>,
    /// The page's button takes it.
    pub all: bool,
    /// A switch above it says what it is: it shows only when there is more to say.
    pub quiet: bool,
    pub buttons: Vec<ButtonView>,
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
    /// A line that asks for the password.
    pub fn root(self, line: impl Into<String>) -> Self {
        self.cmd(Cmd::Line {
            line: line.into(),
            root: true,
        })
    }
    /// Waits for `what` while `unmet`.
    pub fn after(mut self, unmet: bool, what: &str) -> Self {
        if unmet && self.wait.is_none() {
            self.wait = Some(what.into());
        }
        self
    }
    pub fn hand(mut self) -> Self {
        self.hand = true;
        self.all = false;
        self
    }
    pub fn word(mut self, word: &str) -> Self {
        self.word = Some(word.into());
        self
    }
    pub fn why(mut self, why: &str) -> Self {
        self.why = why.into();
        self
    }
    /// Only its own button runs it.
    pub fn alone(mut self) -> Self {
        self.all = false;
        self
    }
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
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
    /// Can its command run now?
    pub fn runnable(&self) -> bool {
        !self.ready
            && !self.copy_only
            && self.wait.is_none()
            && self.unavailable.is_none()
            && self.cmd.is_some()
    }
    /// Its command is still to come, now or after something else.
    fn to_come(&self) -> Option<&Cmd> {
        (self.cmd.as_ref()).filter(|_| !self.ready && self.unavailable.is_none())
    }
}

/// What a page is made of.
#[derive(Debug, Clone)]
pub(crate) enum Entry {
    Step(Step),
    Item(Item),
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
    /// ", optional"
    pub kicker: &'static str,
    pub title: String,
    pub lead: String,
    pub notes: Vec<(String, String)>,
    pub blocks: Vec<(Option<String>, Vec<Entry>)>,
    /// The words on the button that does everything.
    pub all: &'static str,
    pub footer_note: String,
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
    /// Every requirement on the page.
    pub fn steps(&self) -> Vec<&Step> {
        let all = self.blocks.iter().flat_map(|(_, items)| items);
        all.filter_map(|e| match e {
            Entry::Step(s) => Some(s),
            Entry::Item(_) => None,
        })
        .collect()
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
    /// Pages whose choices are waiting for Foyer to be closed.
    pub unsaved: &'a BTreeMap<PageId, String>,
    /// sudo turned a command away since the window opened.
    pub sudo_refused: bool,
    /// Seconds since 1970.
    pub now: u64,
}

/// The next command of the page's button: the first kind that has something, all of that kind in one. Without the rows `left`,
/// which did not work a moment ago.
pub(crate) fn batch(page: &Page, left: &BTreeSet<&str>) -> Option<(Cmd, Vec<&'static str>)> {
    let steps: Vec<(&'static str, &Cmd)> = page
        .steps()
        .into_iter()
        .filter(|s| s.all && s.runnable() && !left.contains(s.id))
        .filter_map(|s| Some((s.id, s.cmd.as_ref()?)))
        .collect();
    let ids = |want: fn(&Cmd) -> bool| -> Vec<(&'static str, &Cmd)> {
        steps.iter().filter(|(_, c)| want(c)).copied().collect()
    };
    let first = ids(|c| matches!(c, Cmd::First(_)));
    if let Some((id, cmd)) = first.first() {
        return Some(((*cmd).clone(), vec![*id]));
    }
    for kind in [
        (|c| matches!(c, Cmd::Repo(..))) as fn(&Cmd) -> bool,
        |c| matches!(c, Cmd::Parts { .. }),
        |c| matches!(c, Cmd::Aur(..)),
    ] {
        let found = ids(kind);
        let Some((_, one)) = found.first() else {
            continue;
        };
        let mut all = (*one).clone();
        for (_, more) in &found[1..] {
            match (&mut all, more) {
                (Cmd::Repo(_, a), Cmd::Repo(_, b)) | (Cmd::Aur(_, a), Cmd::Aur(_, b)) => {
                    let new = b.iter().filter(|x| !a.contains(x)).cloned();
                    let new: Vec<String> = new.collect();
                    a.extend(new);
                }
                (
                    Cmd::Parts { ids, then, .. },
                    Cmd::Parts {
                        ids: b, then: also, ..
                    },
                ) => {
                    ids.extend(b);
                    *then = then.or(*also);
                }
                _ => {}
            }
        }
        return Some((all, found.iter().map(|(id, _)| *id).collect()));
    }
    let line = ids(|c| matches!(c, Cmd::Line { .. }));
    line.first().map(|(id, c)| ((*c).clone(), vec![*id]))
}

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
        PageId::Extras => extras::extras(ctx),
        PageId::Finish => end::finish(ctx),
    }
}

/// What a package is called here. The names are those of Arch.
fn named(tool: Tool, package: &str) -> &str {
    match (tool, package) {
        (Tool::Apt, "spectacle") => "kde-spectacle",
        _ => package,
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

    /// Packages from the system's lists. Where those cannot be used, their names, for the user to install.
    pub fn repo(&self, mut step: Step, packages: &[&str]) -> Step {
        let tool = self.facts.system.tool;
        if step.ready {
            return step;
        }
        if tool == Tool::Unknown {
            step.why = format!(
                "{} Install {} the way your system does that.",
                step.why,
                packages.join(", ")
            );
            return step.hand();
        }
        let missing = packages.iter().filter(|p| !self.facts.has(p));
        let missing: Vec<&str> = missing.map(|p| named(tool, p)).collect();
        let all = match missing.is_empty() {
            true => packages.iter().map(|p| named(tool, p)).collect(),
            false => missing,
        };
        let all = all.into_iter().map(str::to_owned).collect();
        self.after_the_basics(step.cmd(Cmd::Repo(tool, all)))
    }

    /// How Foyer is started from a terminal: out of the image, or as the installed program.
    fn foyer(&self) -> Option<String> {
        match &self.facts.image {
            Some(image) => quote(image.join("AppRun").to_str()?),
            None => Some("lutris-console".into()),
        }
    }

    /// The command that puts these parts in.
    pub fn install(
        &self,
        mut step: Step,
        ids: Vec<&'static str>,
        then: Option<&'static str>,
    ) -> Step {
        match self.foyer() {
            Some(run) => {
                // the image is gone once the window is closed
                step.no_copy = self.facts.image.is_some();
                step.cmd(Cmd::Parts { run, ids, then })
            }
            None => step.unavailable("Not from this folder"),
        }
    }

    /// One of Foyer's own parts, as Foyer's own check sees it. Foyer installs it itself: from what came with it, or from the internet.
    pub fn part(&self, mut step: Step, id: &'static str) -> Step {
        let Some(v) = self.facts.parts.view(id) else {
            return step.unavailable("Not in this version");
        };
        let word = &v.report.word;
        step.ready = matches!(
            word,
            Word::Ready | Word::Older(_) | Word::StillOld | Word::Own
        );
        if step.ready {
            return step;
        }
        // Millennium is installed on the same page before it
        let first = id == STEAM_ADDON && !self.facts.addon.millennium;
        let to_come = v.offer.fits.is_some() || v.aside.is_some() || first;
        match word {
            Word::Later(_) => step.why = words::why(word),
            Word::Damaged(_) | Word::Broken(_) => {
                step.why = words::why(word);
                // one of our packages that needs newer libraries than are here
                if !to_come && v.report.origin.is_some() {
                    step.why
                        .push_str(" Foyer works without it. A newer one may start here.");
                    return step.unavailable("Does not start");
                }
                step.why.push_str(" It is installed again.");
            }
            _ => {
                // the newest one is known, and that it cannot work here
                if let (false, Some((r, why))) = (to_come, &v.offer.not) {
                    step.why = words::unfit(&r.version, why);
                    return step.unavailable("Does not run here");
                }
                let why = words::why(word);
                if !why.is_empty() {
                    step.why = format!("{} {why}", step.why);
                }
            }
        }
        if *word != Word::Missing {
            step = step.word(words::state(word));
        }
        self.install(step, vec![id], None)
    }

    /// Community packages: from the system's own lists where it has them all, else through the AUR helper.
    pub fn extra(&self, step: Step, packages: &[&str]) -> Step {
        let lists = self.facts.system.distro.lists;
        if packages.iter().all(|p| lists.contains(p)) {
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
        self.after_the_basics(step)
    }

    /// Nothing is installed over an old lock or on an out of date system.
    fn after_the_basics(&self, step: Step) -> Step {
        step.after(self.facts.system.lock == Lock::Left, "the old lock")
            .after(self.update_first(), "System updates")
    }

    /// What has to come before these rows, which go after it: rights, an old lock, the system's updates, the helper for community
    /// packages. Where nothing is to be installed from the system's lists, none of it is asked for.
    pub fn with_the_basics(&self, rows: Vec<Step>) -> Vec<Step> {
        let s = &self.facts.system;
        let some = |want: &dyn Fn(&Cmd) -> bool| rows.iter().filter_map(Step::to_come).any(want);
        let lists = some(&|c| c.from_the_lists());
        let mut out = Vec::new();
        if some(&|c| c.as_root()) {
            out.extend(self.rights());
        }
        if s.arch && lists {
            let left = s.lock == Lock::Left;
            if left {
                // before the update: pacman does nothing while it is there
                let why = "An earlier install was cut off, and pacman waits for it for ever. No package program is running now.";
                out.push(
                    Step::new("pc.lock", "Left-over package lock", why, false)
                        .required()
                        .cmd(Cmd::First("sudo rm /var/lib/pacman/db.lck".into())),
                );
            }
            if self.update_first() {
                let mut step = Step::new(
                    "pc.updates",
                    "System updates",
                    "Installing on an out of date system can break it, so this comes first.",
                    false,
                )
                .required()
                .cmd(Cmd::First(s.distro.update.into()))
                .after(left, "the old lock");
                step.word = Some(match s.updates {
                    Updates::Waiting(n) => format!("{n} waiting"),
                    _ => "Comes first".into(),
                });
                out.push(step);
            }
            if s.aur.is_none() && some(&|c| matches!(c, Cmd::Aur(..))) {
                let why = "Installs community packages (AUR), which one of the rows here is.";
                let name = format!("AUR helper ({})", s.helper());
                let step = Step::new("pc.aur", &name, why, false);
                out.push(match s.distro.helper {
                    Some(helper) => self.repo(step, &[helper]),
                    None => self
                        .after_the_basics(step.root(PARU_BUILD))
                        .button("Open page", Action::OpenUrl(PARU_AUR.into())),
                });
            }
        }
        out.extend(rows);
        out
    }

    /// How to get the right to install, where the user seems not to have it.
    fn rights(&self) -> Option<Step> {
        let s = &self.facts.system;
        let missing = s.sudo == Sudo::Missing;
        if s.sudo == Sudo::Ready && !self.sudo_refused {
            return None;
        }
        let (line, how) = shell::sudo_fix(self.facts.rights(), !missing);
        let why = if missing {
            "Installing needs sudo, and this PC has none.".to_owned()
        } else if self.sudo_refused {
            "sudo turned your account away.".to_owned()
        } else {
            let group = s.tool.group();
            format!("You are not in the group {group}, so installing may be refused.")
        };
        let name = if missing {
            "sudo"
        } else {
            "Administrator rights"
        };
        let why = format!("{why} Copy the line into a terminal. {how}");
        let mut step = Step::new("pc.sudo", name, &why, false)
            .hand()
            .root(line)
            .button("Open page", Action::OpenUrl(SUDO_WIKI.into()));
        step.copy_only = true;
        Some(if missing {
            step.required().word("Missing")
        } else {
            step
        })
    }

    /// A switch or pick as the user left it, else what is set.
    pub fn choice(&self, id: &str, set: usize) -> usize {
        self.drafts.get(id).copied().unwrap_or(set)
    }
    pub fn on(&self, id: &str, set: bool) -> bool {
        self.choice(id, usize::from(set)) != 0
    }
}

/// A switch of a page.
fn switch(id: &str, name: &str, why: &str, on: bool) -> Entry {
    Item::Switch(SwitchView {
        id: id.into(),
        name: name.into(),
        why: why.into(),
        on,
    })
    .into()
}
