//! The page "updates" (Theme API 1.64, `Updates`): one update for Foyer and all its parts, and what is new in it. What is looked for, fetched and
//! put in is the work of `updates.rs` and `parts.rs`, the words are `update_page_words`'; here are the cursor, the keys and the presses. A theme
//! has the page when it lists "updates" in `pages`; without it the Settings keep their list of parts. SPDX-License-Identifier: GPL-3.0-only
use super::mods_menu::word_prompts;
use super::update_page_words::{self as words, Seen};
use super::*;
use lco_api::mirror::UpdateRow;
use lco_api::services::UpdatesState;

pub(super) const PAGE: &str = "updates";
/// A press that soon after the buttons changed under the cursor was meant for the one that stood there before.
const SETTLES: Duration = Duration::from_millis(600);
/// The heading of the right side.
const NEWS: &str = "What is new";

#[derive(Default)]
pub(super) struct UpdatePage {
    /// the page is in front
    front: Cell<bool>,
    /// the id of the row in front
    at: RefCell<String>,
    /// the cursor was moved by the page, not by somebody
    moved: Cell<Option<Instant>>,
    reading: Cell<bool>,
    /// "Update now" was pressed here: Foyer starts again by itself once its new version is there
    goes: Cell<bool>,
    /// the settings stand on a page that was opened by itself, so their list of parts is the one behind "Versions and repair"
    direct: Cell<bool>,
    last: RefCell<UpdatesState>,
}

impl Live {
    /// The theme in front draws the page.
    pub(super) fn update_page_there(&self) -> bool {
        (self
            .table("screens")
            .get("pages")
            .and_then(|v| v.as_array()))
        .is_some_and(|l| l.iter().any(|p| p.as_str() == Some(PAGE)))
    }

    /// The page is open and in front.
    pub(super) fn on_update_page(&self) -> bool {
        self.update_page.front.get()
    }

    /// The settings are opened with this (their form is made before the place changes).
    pub(super) fn update_page_settings(&self, params: &str) {
        self.update_page.direct.set(!params.is_empty());
    }

    /// The list of parts is asked for, not the few words beside "Updates" in the list of the Settings.
    pub(super) fn update_page_list(&self) -> bool {
        !self.update_page_there() || self.update_page.direct.get()
    }

    /// The place changed.
    pub(super) fn update_page_gate(self: &Rc<Live>) {
        let top = self.top();
        let front = top.route == "home" && top.page == PAGE;
        let p = &self.update_page;
        if top.route == "settings" {
            let direct = !top.params.is_empty();
            if p.direct.replace(direct) != direct && self.on_form(super::parts::LIST) {
                self.show_form();
            }
        }
        if p.front.replace(front) == front {
            return;
        }
        if front {
            p.at.borrow_mut().clear();
            p.reading.set(false);
            self.parts_look_again();
            self.update_page_sync();
        } else {
            p.goes.set(false);
        }
    }

    fn update_page_seen<R>(&self, f: impl FnOnce(&Seen) -> R) -> R {
        let parts = self.parts_told();
        let auto = self.shared.share_config().component_auto;
        self.updates_view(|foyer| {
            f(&Seen {
                foyer,
                parts: &parts,
                auto,
                goes: self.update_page.goes.get(),
            })
        })
    }

    /// Everything of `Updates` as it is now.
    pub(super) fn update_page_sync(self: &Rc<Live>) {
        let p = &self.update_page;
        if !p.front.get() {
            return;
        }
        if p.goes.get() && self.update_page_goes() {
            return;
        }
        let (card, below, (side, news)) =
            self.update_page_seen(|x| (x.card(), x.below(), x.news()));
        let buttons = card.buttons.len();
        let rows: Vec<UpdateRow> = card.buttons.into_iter().chain(below).collect();
        let at = p.at.borrow().clone();
        let cursor = rows.iter().position(|r| r.id == at).unwrap_or_else(|| {
            if !at.is_empty() {
                p.moved.set(Some(Instant::now()));
            }
            0
        });
        *p.at.borrow_mut() = rows[cursor].id.clone();
        if news.is_empty() {
            p.reading.set(false);
        }
        let empty = match card.state {
            "" | "looking" => "What is new stands here once Foyer has checked.",
            _ => "Nothing was written about this version.",
        };
        let now = UpdatesState {
            state: card.state.into(),
            title: card.title,
            lines: card.lines,
            tone: card.tone.into(),
            progress: card.progress,
            rows,
            buttons: buttons as i32,
            cursor: cursor as i32,
            news_title: NEWS.into(),
            news_side: side,
            news_empty: if news.is_empty() { empty } else { "" }.into(),
            news,
            reading: p.reading.get(),
        };
        if *p.last.borrow() != now {
            *p.last.borrow_mut() = now.clone();
            self.spike.updates_state(now);
            // (the prompts)
            self.poll();
        }
    }

    /// The new Foyer that "Update now" fetched is there: it starts again, as the page said.
    fn update_page_goes(self: &Rc<Live>) -> bool {
        let ready = self.update_page_seen(|x| x.card().state == "restart");
        if !ready || !self.safe_ok() {
            return false;
        }
        self.update_page.goes.set(false);
        if self.trial {
            return false;
        }
        self.updates_press(super::updates_words::RESTART);
        true
    }

    /// `Updates.key(...)`.
    pub(super) fn update_page_key(self: &Rc<Live>, key: &str) {
        let p = &self.update_page;
        if p.reading.get() {
            if matches!(key, "left" | "lb" | "back") {
                p.reading.set(false);
                self.sound("list-click");
                self.update_page_sync();
            }
            return;
        }
        let (at, buttons, n, news) = {
            let l = p.last.borrow();
            let n = l.rows.len() as i32;
            (l.cursor, l.buttons, n, !l.news.is_empty())
        };
        let on_buttons = at < buttons;
        let to = match key {
            "activate" => return self.update_page_press(at, false),
            "back" => return self.back_pressed(),
            "left" if on_buttons => at - 1,
            "right" if on_buttons && at + 1 < buttons => at + 1,
            "right" | "rb" => {
                if news {
                    p.reading.set(true);
                    self.sound("list-click");
                    self.update_page_sync();
                }
                return;
            }
            "up" if at == buttons => 0,
            "up" if !on_buttons => at - 1,
            "down" if on_buttons => buttons,
            "down" => at + 1,
            _ => return,
        };
        if (0..n).contains(&to) && to != at {
            self.sound("list-click");
            self.update_page_select(to);
        }
    }

    /// `Updates.select(i)`.
    pub(super) fn update_page_select(self: &Rc<Live>, i: i32) {
        let p = &self.update_page;
        let id = {
            let l = p.last.borrow();
            let Some(r) = usize::try_from(i).ok().and_then(|i| l.rows.get(i)) else {
                return;
            };
            r.id.clone()
        };
        *p.at.borrow_mut() = id;
        p.reading.set(false);
        self.update_page_sync();
    }

    /// `Updates.press(i)`, and A on the row in front. `pointer`: it was pressed where it stands, so it was meant.
    pub(super) fn update_page_press(self: &Rc<Live>, i: i32, pointer: bool) {
        let p = &self.update_page;
        let Some(r) = (usize::try_from(i).ok()).and_then(|i| p.last.borrow().rows.get(i).cloned())
        else {
            return;
        };
        if pointer {
            *p.at.borrow_mut() = r.id.clone();
            p.reading.set(false);
        } else if p.moved.get().is_some_and(|t| t.elapsed() < SETTLES) {
            return;
        }
        if !r.enabled {
            return self.sound("error");
        }
        use super::updates_words as foyer;
        match r.id.as_str() {
            words::UPDATE => {
                self.accept();
                p.goes.set(true);
                self.updates_press(foyer::GET);
            }
            words::PARTS => {
                self.accept();
                self.parts_all_asked();
            }
            words::LATER => {
                self.updates_later();
                return self.back_pressed();
            }
            words::STOP => {
                self.accept();
                p.goes.set(false);
                self.updates_press(foyer::STOP);
            }
            words::STOP_PARTS => {
                self.accept();
                self.parts_stop();
            }
            words::RESTART => {
                self.updates_press(foyer::RESTART);
            }
            words::RESTART_PARTS => self.start_anew(),
            words::BACK => {
                self.updates_press(foyer::BACK);
            }
            words::LOOK => {
                self.accept();
                self.parts_look_asked();
            }
            words::AUTO => {
                self.accept();
                self.update_page_auto(!r.flag);
            }
            words::VERSIONS => {
                self.accept();
                return self.go("settings", super::parts::LIST, "");
            }
            _ => {}
        }
        self.update_page_sync();
    }

    /// "Update by itself": it needs the look of each day, and goes for Foyer itself, too.
    fn update_page_auto(self: &Rc<Live>, on: bool) {
        if on && !self.shared.share_config().update_look {
            self.updates_auto(true);
        }
        self.parts_auto_flag(on);
        if on {
            self.updates_take();
        }
    }

    /// What the prompts at the foot say.
    pub(super) fn update_page_prompts(&self) -> Vec<(String, String)> {
        let l = self.update_page.last.borrow();
        if l.reading {
            return word_prompts(&[("b", "Back")]);
        }
        let read = if l.news.is_empty() { "" } else { "Read" };
        word_prompts(&[("a", "Select"), ("rb", read), ("b", "Back")])
    }

    /// What the list of the Settings shows beside "Updates" while the page is there: how things stand, nothing to press.
    pub(super) fn update_page_brief(&self) -> Vec<Value> {
        let (title, lines) = self.update_page_seen(|x| {
            let c = x.card();
            (c.title, c.lines)
        });
        let mut l = vec![self.row("updates-brief", "info", &title, &[])];
        l.extend(
            (lines.iter().enumerate())
                .map(|(i, t)| self.row(&format!("updates-brief-{i}"), "info", t, &[])),
        );
        l
    }
}

#[cfg(test)]
#[path = "update_page_tests.rs"]
mod tests;
