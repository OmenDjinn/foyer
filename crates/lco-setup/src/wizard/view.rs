//! Turns a page into what the window draws.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::Wizard;
use crate::model::*;
use crate::pages::{self, Cmd, Entry, Page, Step};
use crate::settings;
use lco_core::config::Config;

fn in_words(n: usize) -> String {
    const WORDS: [&str; 11] = [
        "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve",
    ];
    let word = n.checked_sub(2).and_then(|i| WORDS.get(i));
    word.map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

fn button(label: &str, action: Action) -> ButtonView {
    ButtonView {
        label: label.into(),
        action,
    }
}

impl Wizard {
    /// What the page's button would do now.
    fn offered(&self, page: &Page) -> Option<(Cmd, Vec<&'static str>)> {
        pages::batch(page, &self.given_up(page))
    }

    pub fn spine(&self) -> Vec<SpineEntry> {
        PAGES
            .iter()
            .map(|p| SpineEntry {
                page: *p,
                done: self.done(*p),
                current: *p == self.page,
            })
            .collect()
    }

    fn done(&self, id: PageId) -> bool {
        let Some(page) = self.built(id).filter(|_| !self.unsaved.contains_key(&id)) else {
            return false;
        };
        let steps = page.steps();
        match id {
            PageId::YourPc => {
                steps.iter().all(|s| s.ready || !s.required)
                    && (self.passed.contains(&id) || self.offered(&page).is_none())
            }
            PageId::Extras => self.passed.contains(&id),
            PageId::Finish => false,
        }
    }

    /// A settings file that cannot be read, on the pages that show what is in it.
    fn unreadable(&self, page: PageId) -> Option<(String, String)> {
        let text = self.facts.as_ref()?.config_text.as_deref()?;
        let error = Config::parse(text, "config.toml").err()?.to_string();
        let path = settings::Paths::of(self.host.as_ref()).config_toml();
        let name = settings::shown(self.host.as_ref(), &path);
        (page != PageId::YourPc).then(|| {
            let text = format!(
                "{name} cannot be read, and is left as it is. {} The switches here show Foyer's own defaults.",
                settings::where_it_breaks(&error)
            );
            ("Settings file".to_owned(), text)
        })
    }

    /// What this one waits for is the user's to do, and no button can.
    fn held(&self, step: &Step) -> bool {
        let by_hand = |f: &crate::facts::Facts| f.system.arch && !f.system.multilib_commented;
        match step.wait.as_deref() {
            Some("Steam") => true,
            Some("32-bit packages") => self.facts.as_ref().is_some_and(by_hand),
            _ => false,
        }
    }

    fn row(&self, step: &Step) -> Option<RowView> {
        let running = self.run.has(step.id);
        let failed = self.run.failed.get(step.id);
        let own = |word: &str| step.word.clone().unwrap_or_else(|| word.to_owned());
        let (state, word) = if running {
            let word = match self.run.code {
                Some(_) => "Checking",
                None => "Working on it",
            };
            (State::Running, word.to_owned())
        } else if step.ready {
            (State::Ready, "Ready".to_owned())
        } else if let Some(word) = &step.unavailable {
            (State::Unavailable, word.clone())
        } else if self.held(step) {
            let what = step.wait.as_deref().unwrap_or_default();
            (State::Waiting, format!("Waiting for {what}"))
        } else if let Some(word) = failed {
            (State::Missing, word.clone())
        } else if step.hand {
            (State::Hand, own("By hand"))
        } else if step.all {
            (State::Missing, own("Missing"))
        } else {
            (State::Optional, own("Optional"))
        };
        let plain = matches!(
            state,
            State::Ready | State::Missing | State::Waiting | State::Optional
        );
        if step.quiet && plain && failed.is_none() && !self.commands {
            return None;
        }
        let open = !step.ready && state != State::Unavailable;
        let command = (step.cmd.as_ref())
            .filter(|_| open && (self.commands || step.copy_only))
            .map(Cmd::line);
        let mut buttons = Vec::new();
        if open && !running {
            buttons = step.buttons.clone();
            // the page's button does not take it, or no longer does
            if step.runnable() && command.is_none() && (!step.all || failed.is_some()) {
                let label = if failed.is_some() {
                    "Try again"
                } else {
                    "Install"
                };
                buttons.push(button(label, Action::Run(step.id.into())));
            }
            if step.hand && command.is_none() && !step.id.starts_with("end.") {
                buttons.push(button("Check again", Action::Check));
            }
        }
        Some(RowView {
            id: step.id.into(),
            state,
            word,
            name: step.name.clone(),
            why: step.why.clone(),
            // what waits for something cannot be run yet
            copy_only: step.copy_only || !step.runnable(),
            no_copy: step.no_copy,
            command,
            buttons,
        })
    }

    fn items(&self, entries: &[Entry]) -> Vec<Item> {
        let item = |e: &Entry| match e {
            Entry::Step(s) => self.row(s).map(Item::Row),
            Entry::Item(i) => Some(i.clone()),
        };
        entries.iter().filter_map(item).collect()
    }

    fn footer(&self, page: &Page) -> Footer {
        let here = self.run.on(self.page);
        let batch = self.offered(page);
        // (a row that only works less well without it is left out by itself)
        let failed = batch
            .iter()
            .flat_map(|(_, ids)| ids)
            .any(|id| self.run.failed.contains_key(id));
        let mut enabled = true;
        let primary = if here {
            enabled = false;
            let label = match self.page {
                _ if self.run.password => "Type your password",
                PageId::YourPc => "Getting ready…",
                PageId::Extras => "Adding…",
                PageId::Finish => "One moment…",
            };
            button(label, Action::RunAll)
        } else if self.page == PageId::Finish {
            button("Open Foyer", Action::OpenFoyer)
        } else if batch.is_some() {
            enabled = self.run.job.is_none();
            button(if failed { "Try again" } else { page.all }, Action::RunAll)
        } else {
            button("Continue", Action::Next)
        };
        let other = match self.page {
            _ if here || batch.is_none() => None,
            PageId::Finish => None,
            _ if failed => Some("Continue anyway"),
            PageId::YourPc => Some("Not now"),
            // (the switches say it)
            PageId::Extras => None,
        };
        let shown = self.commands || self.run.eye;
        let some = page.steps().iter().any(|s| !s.ready && s.cmd.is_some());
        let commands = match (shown, some) {
            (true, _) => Some(button("Hide the commands", Action::Commands(false))),
            (false, true) => Some(button("Show the commands", Action::Commands(true))),
            (false, false) => None,
        };
        Footer {
            back: self.page != PageId::YourPc,
            commands,
            note: page.footer_note.clone(),
            other: other.map(|l| button(l, Action::Next)),
            primary,
            primary_enabled: enabled,
        }
    }

    /// Counted from what is missing now, not from what was when the user left.
    fn welcome_box(&self) -> Option<Welcome> {
        let facts = self.facts.as_ref()?;
        let more = match pages::how_many_missing(&self.ctx(facts)) {
            0 => None,
            1 => Some("One thing Foyer needs is not done yet.".to_owned()),
            n => Some(format!(
                "{} things Foyer needs are not done yet.",
                in_words(n)
            )),
        };
        Some(Welcome {
            hello: "Welcome back. You stopped here last time.".into(),
            more,
            out: button("Open Foyer anyway", Action::OpenFoyer),
        })
    }

    pub fn view(&self) -> PageView {
        let id = self.page;
        let Some(page) = self.built(id) else {
            return PageView {
                welcome: None,
                id,
                kicker: format!("Page {} of {}", id.number(), PAGES.len()),
                title: id.name().into(),
                lead: "Looking at your PC…".into(),
                notes: Vec::new(),
                blocks: Vec::new(),
                footer: Footer {
                    back: id != PageId::YourPc,
                    commands: None,
                    note: String::new(),
                    other: None,
                    primary: button("Continue", Action::Next),
                    primary_enabled: false,
                },
            };
        };
        let blocks = page.blocks.iter().map(|(heading, entries)| Block {
            heading: heading.clone(),
            items: self.items(entries),
        });
        PageView {
            welcome: self.welcome.then(|| self.welcome_box()).flatten(),
            id,
            kicker: format!("Page {} of {}{}", id.number(), PAGES.len(), page.kicker),
            title: page.title.clone(),
            lead: page.lead.clone(),
            notes: (page.notes.iter().cloned())
                .chain(self.unreadable(id))
                .collect(),
            blocks: blocks.filter(|b| !b.items.is_empty()).collect(),
            footer: self.footer(&page),
        }
    }

    pub fn terminal(&self) -> TerminalView {
        let view = |status: &str, live: bool, head: &str, text: &str, ask: bool| TerminalView {
            shown: self.commands || self.run.eye,
            status: status.into(),
            live,
            head: head.into(),
            text: text.into(),
            ask,
        };
        let running = self.run.job.as_ref().filter(|_| self.run.code.is_none());
        if running.is_some() && self.run.password {
            return view(
                "Waiting for you",
                true,
                "Type your password above, then press Enter",
                "Nothing shows while you type. The password goes to the system. The wizard never sees it.",
                true,
            );
        }
        if let Some(job) = running {
            return match &job.cmd {
                c if c.asks() => view(
                    "Waiting for you",
                    true,
                    "Answer its questions above",
                    "It builds a community package and lets you look at it first. Enter says yes. A text that fills this panel closes with q.",
                    true,
                ),
                c if c.restarts_steam() => view(
                    "Running",
                    true,
                    "Installing",
                    "Steam closes and starts again for its add-on. This can take a while.",
                    false,
                ),
                _ => view(
                    "Running",
                    true,
                    "Installing",
                    "This can take a while. You can leave the window open.",
                    false,
                ),
            };
        }
        if let Some((head, text)) = &self.run.result {
            return view("Idle", false, head, text, false);
        }
        view(
            "Idle",
            false,
            "Nothing is running",
            "Every command shows here while it runs.",
            false,
        )
    }
}
