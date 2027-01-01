//! Turns a page into what the window draws.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::Wizard;
use crate::facts::Facts;
use crate::model::*;
use crate::pages::{self, Cmd, Entry, Page, Step};
use crate::settings;
use crate::shell;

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
    /// The "Install all missing" of a page, where its footer has that button.
    fn offered(&self, page: &Page) -> Option<(Cmd, Vec<&'static str>)> {
        pages::batch(page, &self.given_up(page)).filter(|(_, ids)| {
            // a page that cannot be skipped is only held up by what it needs, and by what was switched on there
            page.skip_text.is_some()
                || page.wanted
                || (page.steps().iter()).any(|s| s.required && ids.contains(&s.id))
        })
    }

    pub fn spine(&self) -> Vec<SpineEntry> {
        PAGES
            .iter()
            .map(|p| SpineEntry {
                page: *p,
                mark: self.mark(*p),
                current: *p == self.page,
            })
            .collect()
    }

    fn mark(&self, id: PageId) -> Mark {
        let Some(page) = self.built(id).filter(|_| !self.unsaved.contains_key(&id)) else {
            return Mark::Number;
        };
        if page.skip_text.is_some() && self.notes.skips(id) {
            return Mark::Skipped;
        }
        if id == PageId::Overlay && self.passed.contains(&id) {
            let on = self
                .drafts
                .get("overlay")
                .map_or(self.config.in_game_overlay, |v| *v == 0);
            return if on { Mark::Done } else { Mark::Skipped };
        }
        let steps = page.steps();
        let needed: Vec<&Step> = steps.into_iter().filter(|s| s.required).collect();
        let ready = !needed.is_empty() && needed.iter().all(|s| s.ready) && id != PageId::Finish;
        if ready || (needed.is_empty() && self.passed.contains(&id)) {
            Mark::Done
        } else {
            Mark::Number
        }
    }

    /// A settings file that cannot be read, on the pages whose switches would show what is in it.
    fn unreadable(&self, page: PageId) -> Vec<(String, String)> {
        let shows = matches!(
            page,
            PageId::Overlay | PageId::Steam | PageId::Recording | PageId::Behave | PageId::Finish
        );
        let Some(facts) = self.facts.as_ref().filter(|_| shows) else {
            return Vec::new();
        };
        let own = if page == PageId::Finish {
            ""
        } else {
            " The switches here show Foyer's own defaults."
        };
        self.broken_files(page, facts)
            .into_iter()
            .map(|(name, error)| {
                let text = format!(
                    "{name} cannot be read, and is left as it is. {}{own}",
                    settings::where_it_breaks(&error)
                );
                ("Settings file".to_owned(), text)
            })
            .collect()
    }

    /// The settings files this page writes to that cannot be read: the path as shown, and why.
    fn broken_files(&self, page: PageId, facts: &Facts) -> Vec<(String, String)> {
        let paths = settings::Paths::of(self.host.as_ref());
        let files = [
            (
                paths.config_toml(),
                facts.config_text.as_deref().and_then(|t| {
                    lco_core::config::Config::parse(t, "config.toml")
                        .err()
                        .map(|e| e.to_string())
                }),
                true,
            ),
            (
                paths.nxe_toml(),
                facts.nxe_text.as_deref().and_then(|t| {
                    t.parse::<toml_edit::DocumentMut>()
                        .err()
                        .map(|e| e.to_string())
                }),
                matches!(page, PageId::Behave | PageId::Finish),
            ),
        ];
        files
            .into_iter()
            .filter(|(_, _, used)| *used)
            .filter_map(|(path, error, _)| {
                Some((settings::shown(self.host.as_ref(), &path), error?))
            })
            .collect()
    }

    /// Why the choices of this page are not being saved.
    fn not_saved(&self) -> Option<String> {
        let shows = matches!(self.page, PageId::Overlay | PageId::Behave);
        let why = self.unsaved.get(&self.page).cloned().or_else(|| {
            let facts = self.facts.as_ref().filter(|_| shows)?;
            let (name, _) = self.broken_files(self.page, facts).into_iter().next()?;
            Some(format!("{name} cannot be read."))
        })?;
        Some(format!("Not saved: {why}"))
    }

    fn row(&self, step: &Step, skipped: bool) -> RowView {
        let running = self.run.has(step.id);
        let (state, word) = if running {
            let word = if self.run.code.is_some() {
                "Checking"
            } else {
                "Running now"
            };
            (State::Running, word.to_owned())
        } else if step.ready {
            (State::Ready, "Ready".to_owned())
        } else if let Some(word) = &step.skipped {
            (State::Skipped, word.clone())
        } else if skipped {
            (State::Skipped, "Skipped".to_owned())
        } else if let Some(word) = &step.unavailable {
            (State::Unavailable, word.clone())
        } else if let Some(what) = &step.wait {
            let word = step
                .word
                .clone()
                .unwrap_or_else(|| format!("Waiting for {what}"));
            (State::Waiting, word)
        } else if let Some(word) = self.run.failed.get(step.id) {
            (State::Missing, word.clone())
        } else {
            let (state, word) = if step.hand {
                (State::Hand, "By hand")
            } else if step.required {
                (State::Missing, "Missing")
            } else {
                (State::Optional, "Optional")
            };
            (state, step.word.clone().unwrap_or_else(|| word.to_owned()))
        };
        let shown = running || matches!(state, State::Missing | State::Optional | State::Hand);
        let command = step.cmd.as_ref().filter(|_| shown).map(Cmd::line);
        let mut buttons = Vec::new();
        if !step.ready && !running && (state != State::Skipped || step.skipped.is_some()) {
            if state != State::Unavailable {
                buttons = step.buttons.clone();
            }
            if state == State::Waiting {
                // what is not installed cannot be opened
                buttons.retain(|b| !matches!(b.action, Action::Start(_)));
            }
            if step.hand
                && command.is_none()
                && state == State::Hand
                && !step.id.starts_with("end.")
                // no look at the PC changes this one
                && step.id != "pc.system"
            {
                buttons.push(button("Check again", Action::Check));
            }
        }
        let fields = if state == State::Unavailable {
            Vec::new()
        } else {
            step.fields.clone()
        };
        RowView {
            id: step.id.into(),
            state,
            word,
            name: step.name.clone(),
            why: step.why.clone(),
            one_line: step.one_line && command.is_none(),
            copy_only: step.copy_only,
            no_copy: step.no_copy,
            command,
            buttons,
            fields,
        }
    }

    fn items(&self, entries: &[Entry], skipped: bool) -> Vec<Item> {
        entries
            .iter()
            .map(|e| match e {
                Entry::Step(s) => Item::Row(self.row(s, skipped)),
                Entry::Item(i) => i.clone(),
                Entry::Fold {
                    id,
                    name,
                    why,
                    items,
                } => {
                    let inner = self.items(items, skipped);
                    // the first requirement in it speaks for the entry
                    let (state, word) = inner
                        .iter()
                        .find_map(|i| match i {
                            Item::Row(r) => Some((r.state, r.word.clone())),
                            _ => None,
                        })
                        .unwrap_or((State::Optional, "Optional".into()));
                    Item::Fold(FoldView {
                        id: (*id).into(),
                        state,
                        word,
                        name: name.clone(),
                        why: why.clone(),
                        open: self.open.as_deref() == Some(*id),
                        items: inner,
                    })
                }
            })
            .collect()
    }

    /// The words on the button that installs what this page misses. It may take several commands, one after another.
    fn batch_label(&self, page: &Page) -> &'static str {
        let left = self.given_up(page);
        let steps = page.steps().into_iter();
        let coming = steps.filter(|s| s.all && s.runnable() && !left.contains(s.id));
        if coming.count() > 1 || matches!(self.page, PageId::YourPc | PageId::Lutris) {
            "Install all missing"
        } else {
            "Install"
        }
    }

    fn footer(&self, page: &Page, skipped: bool) -> Footer {
        let here = self.run.on(self.page);
        let batch = self.offered(page).filter(|_| !skipped);
        let mut enabled = true;
        let mut note = page.footer_note.clone();
        let primary = if here {
            enabled = false;
            let label = if self.run.password {
                "Type password in terminal"
            } else {
                "Installing…"
            };
            button(label, Action::RunAll)
        } else if self.page == PageId::Finish {
            button("Open Foyer", Action::OpenFoyer)
        } else if batch.is_some() {
            enabled = self.run.job.is_none();
            button(self.batch_label(page), Action::RunAll)
        } else {
            if self.page == PageId::Lutris && self.facts.as_ref().is_some_and(|f| f.system.arch) {
                // what cannot be had at all does not hold the user here
                let steps = page.steps();
                let mut open = steps
                    .iter()
                    .filter(|s| s.required && !s.ready && s.unavailable.is_none());
                if let Some(s) = open.next() {
                    enabled = false;
                    if note.is_empty() {
                        // (its row may be further down)
                        note = format!("Still needed: {}.", s.name);
                    }
                }
            }
            button(page.go_on.unwrap_or("Continue"), Action::Next)
        };
        Footer {
            back: self.page != PageId::YourPc,
            skip: page.skip_text.is_some()
                && !skipped
                && !here
                && !page.steps().iter().all(|s| s.ready || s.is_test()),
            note,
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
                skipped: None,
                blocks: Vec::new(),
                footer: Footer {
                    back: id != PageId::YourPc,
                    skip: false,
                    note: String::new(),
                    primary: button("Continue", Action::Next),
                    primary_enabled: false,
                },
            };
        };
        let skipped = page.skip_text.is_some() && self.notes.skips(id);
        let footer = self.footer(&page, skipped);
        PageView {
            welcome: self.welcome.then(|| self.welcome_box()).flatten(),
            id,
            kicker: format!("Page {} of {}{}", id.number(), PAGES.len(), page.kicker),
            title: page.title.clone(),
            lead: page.lead.clone(),
            notes: page
                .notes
                .iter()
                .cloned()
                .chain(self.unreadable(id))
                .collect(),
            skipped: page.skip_text.filter(|_| skipped).map(str::to_owned),
            blocks: page
                .blocks
                .iter()
                .map(|(heading, entries)| Block {
                    heading: heading.clone(),
                    items: self.items(entries, skipped),
                })
                .collect(),
            footer,
        }
    }

    pub fn terminal(&self) -> TerminalView {
        let view = |status: &str, live: bool, head: &str, text: &str, ask: bool| TerminalView {
            status: status.into(),
            live,
            head: head.into(),
            text: text.into(),
            ask,
        };
        if let Some(job) = self.run.job.as_ref().filter(|_| self.run.code.is_none()) {
            if self.run.password {
                return view(
                    "Waiting for you",
                    true,
                    "Type your password above, then press Enter",
                    "Nothing shows while you type. The password goes to the system. The wizard never sees it.",
                    true,
                );
            }
            let line = job.cmd.line();
            // the old packages that pacman will ask about, all in one command
            let removes: Vec<&str> = job
                .rows
                .iter()
                .filter_map(|r| match r.0 {
                    pages::IP_ROW => Some("inputplumber"),
                    _ => None,
                })
                .filter(|old| self.facts.as_ref().is_some_and(|f| f.has(old)))
                .collect();
            if !removes.is_empty() && line.starts_with("sudo pacman -U ") {
                let old = removes.join(" and ");
                return view(
                    "Installing",
                    true,
                    "Answer pacman's questions above",
                    &format!(
                        "If it asks to remove {old}, type y and press Enter. If it asks whether to go on, press Enter."
                    ),
                    true,
                );
            }
            if pages::extensions::restarts_steam(&job.cmd) {
                return view(
                    "Running",
                    true,
                    "Installing",
                    "Steam closes and starts again for its add-on. This can take a while.",
                    false,
                );
            }
            return if matches!(job.cmd, Cmd::Parts { .. }) {
                view(
                    "Running",
                    true,
                    "Installing",
                    "Foyer fetches it and checks it. You can leave the window open.",
                    false,
                )
            } else if matches!(job.cmd, Cmd::Line { .. }) && !shell::uses_sudo(&line) {
                view(
                    "Running",
                    true,
                    "Running your command",
                    "The output appears above. You can leave the window open.",
                    false,
                )
            } else {
                view(
                    "Running",
                    true,
                    "Installing",
                    "This can take a while. You can leave the window open. Answer any question it asks.",
                    true,
                )
            };
        }
        if let Some((head, text)) = &self.run.result {
            return view("Idle", false, head, text, false);
        }
        let not_saved = self.not_saved();
        let waiting = self.facts.as_ref().is_some_and(|f| f.foyer_running);
        let page = self
            .built(self.page)
            .filter(|_| !self.notes.skips(self.page));
        let runs = page
            .as_ref()
            .is_some_and(|p| p.steps().iter().any(|s| s.runnable()));
        let batch = page.as_ref().and_then(|p| {
            self.offered(p)?;
            let label = self.batch_label(p);
            Some(format!(
                "Press Run or {label}. Every command shows here before and while it runs."
            ))
        });
        let (head, text) = match self.page {
            _ if self.listening == Some(true) => (
                "Listening for Home",
                "Only the Home button is being checked.",
            ),
            _ if self.listening == Some(false) => (
                "Listening for your controllers",
                "Press any button on each one.",
            ),
            PageId::Overlay | PageId::Steam | PageId::Recording | PageId::Behave if waiting => (
                "Foyer is running",
                "These choices are not saved until you close it.",
            ),
            PageId::Overlay
                if self
                    .facts
                    .as_ref()
                    .is_some_and(|f| f.system.layer_shell == Some(false)) =>
            {
                (
                    "Nothing to run on this page",
                    "There is nothing to choose on this desktop.",
                )
            }
            PageId::Overlay | PageId::Behave if not_saved.is_some() => (
                "Nothing to run on this page",
                not_saved.as_deref().unwrap_or_default(),
            ),
            PageId::Overlay => (
                "Nothing to run on this page",
                "Your choice is saved when you leave the page. You can change it later.",
            ),
            PageId::Behave => (
                "Nothing to run on this page",
                "Your choices are saved when you leave the page.",
            ),
            PageId::Extras => (
                "Nothing is running",
                "Open an item and press Run. Keys never appear here.",
            ),
            PageId::Finish if self.run.ran => (
                "Setup has finished its commands",
                "Everything it ran is listed above.",
            ),
            PageId::Finish => ("Nothing is running", "Setup has run no commands."),
            _ if batch.is_some() => ("Nothing is running", batch.as_deref().unwrap_or_default()),
            _ if runs => (
                "Nothing is running",
                "Press Run. Every command shows here before and while it runs.",
            ),
            _ => ("Nothing is running", "Nothing to run on this page."),
        };
        view("Idle", false, head, text, false)
    }
}
