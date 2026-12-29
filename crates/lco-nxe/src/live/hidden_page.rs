//! The settings page "Hidden games" (1.54): the way to the games that show nowhere else, and whether what is hidden in Steam is
//! hidden here too (`lco_core::steam_hidden` does that; here are when it looks and what is said about it).
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::steam_hidden::{self as steam, Report, Stamp};

/// The page, and its switch.
pub(super) const PAGE: &str = "hidden";
const SWITCH: &str = "steam-hidden";
const WALL: &str = "hidden-games";

/// Steam's list is asked for by the second, so many seconds apart: a look at the dates of a few files.
const EVERY: u32 = 5;
/// Nothing is said while the console still opens (as [`super::updates`]).
const OPENED: u32 = 8;

#[derive(Default)]
pub(super) struct HiddenPage {
    ticks: Cell<u32>,
    /// what Steam's files were like at the last look that went well
    seen: RefCell<Option<Option<Stamp>>>,
    /// what that look found; `None`: none yet
    report: Cell<Option<Report>>,
    /// games hidden and shown again since something was last said
    news: Cell<(usize, usize)>,
    /// the Steam folders and the file of a test: a test never sees the Steam of the PC it runs on
    #[cfg(test)]
    pub(super) world: RefCell<Option<(Vec<PathBuf>, PathBuf)>>,
}

/// One look: where Steam is and what was done so far, whether its list is followed, and what it is like now.
struct Look {
    roots: Vec<PathBuf>,
    file: PathBuf,
    on: bool,
    at: Option<Stamp>,
}

/// Where Steam is, and the file that keeps what was done.
fn world(_live: &Live) -> Option<(Vec<PathBuf>, PathBuf)> {
    #[cfg(test)]
    return _live.hidden_page.world.borrow().clone();
    #[cfg(not(test))]
    Some((
        lco_core::steam_names::home_roots(),
        lco_core::lutris_helper::console_data_dir().join("steam-hidden.json"),
    ))
}

/// What is said when Steam's list changed something here.
fn news(hid: usize, shown: usize) -> Vec<String> {
    let mut l = vec![];
    if hid > 0 {
        let (is, it) = if hid == 1 {
            ("is", "it")
        } else {
            ("are", "them")
        };
        l.push(format!(
            "{} you hid in Steam {is} hidden here too. Find {it} in Settings, under Hidden games.",
            games_text(hid)
        ));
    }
    if shown > 0 {
        let is = if shown == 1 { "is" } else { "are" };
        l.push(format!(
            "{} {is} no longer hidden in Steam, so not here either.",
            games_text(shown)
        ));
    }
    l
}

impl Live {
    /// Once a second. Steam's list is followed while nobody plays: also a game that was hidden while the console was closed.
    pub(super) fn hidden_tick(self: &Rc<Live>) {
        let p = &self.hidden_page;
        let t = p.ticks.get();
        p.ticks.set(t.saturating_add(1));
        if self.trial {
            return;
        }
        if t >= OPENED && p.news.get() != (0, 0) {
            let (hid, shown) = p.news.take();
            for t in news(hid, shown) {
                self.toast(&t);
            }
        }
        if t % EVERY == 1 {
            self.hidden_look();
        }
    }

    /// The library was read anew: a game that came in may be one of Steam's hidden ones.
    pub(super) fn hidden_again(&self) {
        *self.hidden_page.seen.borrow_mut() = None;
    }

    /// Follow Steam's list, or give back what was hidden for it. Nothing is done while nothing has changed.
    pub(super) fn hidden_look(self: &Rc<Live>) {
        if let Some(Look {
            roots,
            file,
            on,
            at,
        }) = self.hidden_due()
        {
            self.write(
                move |w| steam::follow(w, &roots, &file, on),
                move |h, r| h.hidden_looked(at, r),
            );
        }
    }

    /// The look that is due now, if one is: something is not as it was at the last one, nobody plays and nothing else is
    /// being written.
    fn hidden_due(&self) -> Option<Look> {
        if self.writer.is_none()
            || self.writing.get()
            || !self.running.borrow().is_empty()
            || self.launching.borrow().is_some()
        {
            return None;
        }
        let (roots, file) = world(self)?;
        let on = self.shared.steam_hidden();
        let at = on.then(|| steam::stamp(&roots)).flatten();
        (self.hidden_page.seen.borrow().as_ref() != Some(&at)).then_some(Look {
            roots,
            file,
            on,
            at,
        })
    }

    fn hidden_looked(self: &Rc<Live>, at: Option<Stamp>, r: lco_core::Result<Report>) {
        let p = &self.hidden_page;
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                // (one that cannot write now, for Lutris is busy: the next look does it)
                tracing::warn!("Steam's hidden games: {e}");
                return;
            }
        };
        if r.changed() {
            // no names: the log may be shown to somebody
            tracing::info!(
                "Steam's hidden games: {} hidden, {} shown again, {} new in Lutris",
                r.hid,
                r.shown,
                r.added
            );
            let (hid, shown) = p.news.get();
            p.news.set((hid + r.hid, shown + r.shown));
            self.reread();
        }
        // (after the library was read: that asks for one more look)
        *p.seen.borrow_mut() = Some(at);
        p.report.set(Some(r));
        self.hidden_page_put();
    }

    /// The page is made anew when it is the one that shows.
    fn hidden_page_put(&self) {
        if self.on_form(PAGE) {
            self.show_form();
        }
    }

    /// The rows of the page.
    pub(super) fn hidden_page(&self) -> Vec<Value> {
        let k = self.rows.borrow().iter().filter(|r| r.hidden).count();
        let on = self.shared.steam_hidden();
        {
            let mut t = self.told.borrow_mut();
            if let Some(r) = self.hidden_page.report.get().filter(|_| on) {
                t.title = "Steam".into();
                if !r.found {
                    t.fact("Hidden there", "No list was found");
                } else if r.in_steam == 0 {
                    t.fact("Hidden there", "None");
                } else {
                    t.fact("Hidden there", &games_text(r.in_steam));
                    // only a game that is on this PC is in the library at all
                    t.fact("Of them on this PC", &r.installed.to_string());
                }
            }
            t.foot = "To hide a game, open its options and choose Hide game.".into();
        }
        vec![
            self.row(
                WALL,
                "button",
                "Your hidden games",
                &[
                    (
                        "text",
                        s(&if k == 0 { "None".into() } else { games_text(k) }),
                    ),
                    ("enabled", b(k > 0)),
                    (
                        "help",
                        s(if k == 0 {
                            "No game is hidden. To hide one, open its options and choose Hide game."
                        } else {
                            "They show nowhere else: not on Home, not in the library, not in Search and not among the games \
                             you played last."
                        }),
                    ),
                ],
            ),
            self.row(
                SWITCH,
                "toggle",
                "Hide what is hidden in Steam",
                &[
                    ("flag", b(on)),
                    (
                        "help",
                        s("A game you hide in Steam's own library is hidden here too. Show it again there and it comes back here. \
                           One you show again here stays shown."),
                    ),
                ],
            ),
        ]
    }

    /// The row that opens the wall was pressed.
    pub(super) fn hidden_press(self: &Rc<Live>, id: &str) -> bool {
        if id != WALL {
            return false;
        }
        if self.rows.borrow().iter().any(|r| r.hidden) {
            self.open_collection("hidden");
        } else {
            self.refuse("No game is hidden.");
        }
        true
    }

    /// The switch was turned: what it hid comes back at once, or is hidden again.
    pub(super) fn hidden_flag(self: &Rc<Live>, on: bool) {
        if !self.shared.set_steam_hidden(on) {
            self.toast("It could not be saved.");
            return;
        }
        self.hidden_page.report.set(None);
        self.hidden_again();
        if !self.trial {
            self.hidden_look();
        }
    }
}

#[cfg(test)]
#[path = "hidden_page_tests.rs"]
mod tests;
