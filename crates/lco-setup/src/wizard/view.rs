//! Turns a page into what the window draws.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::Wizard;
use crate::model::*;
use crate::pages::{self, Cmd, Entry, Page, Step};

fn button(label: &str, action: Action) -> ButtonView {
    ButtonView {
        label: label.into(),
        action,
    }
}

impl Wizard {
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
        let Some(page) = self.built(id) else {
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
        let needed: Vec<&Step> = page.steps().into_iter().filter(|s| s.required).collect();
        let ready = !needed.is_empty() && needed.iter().all(|s| s.ready) && id != PageId::Finish;
        if ready || (needed.is_empty() && self.passed.contains(&id)) {
            Mark::Done
        } else {
            Mark::Number
        }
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

    /// The words on the button that runs `ids`.
    fn batch_label(&self, ids: &[&str]) -> &'static str {
        if ids.len() > 1 || matches!(self.page, PageId::YourPc | PageId::Lutris) {
            "Install all missing"
        } else {
            "Install"
        }
    }

    fn footer(&self, page: &Page, skipped: bool) -> Footer {
        let here = self.run.on(self.page);
        let batch = pages::batch(page).filter(|(_, ids)| {
            // a page that cannot be skipped is only held up by what it needs
            !skipped
                && (page.skip_text.is_some()
                    || page
                        .steps()
                        .iter()
                        .any(|s| s.required && ids.contains(&s.id)))
        });
        let mut enabled = true;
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
        } else if let Some((_, ids)) = batch {
            enabled = self.run.job.is_none();
            button(self.batch_label(&ids), Action::RunAll)
        } else {
            if self.page == PageId::Lutris && self.facts.as_ref().is_some_and(|f| f.system.arch) {
                // what cannot be had at all does not hold the user here
                enabled = page
                    .steps()
                    .iter()
                    .all(|s| !s.required || s.ready || s.unavailable.is_some());
            }
            button(page.go_on.unwrap_or("Continue"), Action::Next)
        };
        Footer {
            back: self.page != PageId::YourPc,
            skip: page.skip_text.is_some()
                && !skipped
                && !here
                && !page.steps().iter().all(|s| s.ready || s.is_test()),
            note: page.footer_note.clone(),
            primary,
            primary_enabled: enabled,
        }
    }

    pub fn view(&self) -> PageView {
        let id = self.page;
        let Some(page) = self.built(id) else {
            return PageView {
                id,
                kicker: format!("Page {} of 12", id.number()),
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
            id,
            kicker: format!("Page {} of 12{}", id.number(), page.kicker),
            title: page.title.clone(),
            lead: page.lead.clone(),
            notes: page.notes.clone(),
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
                    "lutris.ours" => Some("lutris"),
                    "pads.inputplumber" => Some("inputplumber"),
                    "pm.ours" => Some("presentmon-linux"),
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
            return if matches!(job.cmd, Cmd::Line { .. }) {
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
        let waiting = self.facts.as_ref().is_some_and(|f| f.foyer_running);
        let page = self
            .built(self.page)
            .filter(|_| !self.notes.skips(self.page));
        let runs = page
            .as_ref()
            .is_some_and(|p| p.steps().iter().any(|s| s.runnable()));
        let batch = page.as_ref().and_then(pages::batch).map(|(_, ids)| {
            format!(
                "Press Run or {}. Every command shows here before and while it runs.",
                self.batch_label(&ids)
            )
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
