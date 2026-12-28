//! Hot settings (Theme API 1.35): the rows of the guide whose value is changed where they stand. The System tab has
//! the PC's sound volume and the screens' brightness, the player's tab the volume of the game that runs. The steps,
//! the words and the rows are `lco_core::hot`; the programs behind them are `lco_desktop::hot`; this file keeps what is
//! known, reads it again while the guide is up and sends the changes. Since 1.39 the two rows of the System tab are one
//! row that opens a small menu with them (`guide_menu.rs` writes it). SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide_menu::Slot;
use lco_core::hot::{self as hs, Change, State};
use lco_desktop::hot::{self as sys, Backend};
use std::sync::Arc;

/// While the guide is up the values are read again this often (the volume keys of the keyboard, a game that starts to
/// play, another program that sets the brightness).
const AGAIN: Duration = Duration::from_secs(2);
/// After a step no read starts for this long: the worker has to tell the system first (a screen takes its time), and a
/// read before that would put the old value back into the row.
const SETTLE: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Hot {
    backend: OnceCell<Arc<dyn Backend>>,
    worker: OnceCell<sys::Worker>,
    /// what the rows show
    state: Cell<State>,
    /// a read is on its way
    reading: Cell<bool>,
    /// counts the changes made here: a read that started before the last one is thrown away (it has the old value)
    serial: Cell<u64>,
    /// when the last change was made here
    changed: Cell<Option<Instant>>,
    /// the small menu of the row "Volume and brightness" is open (1.39)
    open: Cell<bool>,
    /// the theme shown is older than 1.39: the two rows stand in the System tab as before
    flat: Cell<bool>,
    tick: Timer,
}

impl Live {
    /// The real programs, or the fake in a trial and in a test world.
    fn hot_backend(&self) -> Arc<dyn Backend> {
        self.hot
            .backend
            .get_or_init(|| {
                if self.trial {
                    Arc::new(sys::Fake::default())
                } else {
                    sys::select_backend()
                }
            })
            .clone()
    }

    /// The pids of the windows of the newest game that runs; `None` without one.
    fn hot_roots(&self) -> Option<Vec<i32>> {
        // the picture walk's game (step `share-game`) has no process
        if self.share_faked() {
            return Some(Vec::new());
        }
        if self.trial {
            return (!self.trial_games.borrow().is_empty()).then(Vec::new);
        }
        self.running
            .borrow()
            .iter()
            .rev()
            .find(|g| g.is_running())
            .map(|g| g.window_pids.clone())
    }

    fn hot_guide_up(&self) -> bool {
        self.layers.borrow().iter().any(|l| l.0 == "main-menu")
    }

    /// What was read is shown: the rows of the guide are written again (an equal list is not).
    fn hot_show(&self, now: State) {
        if self.hot.state.replace(now) != now {
            if hs::levels_row(&now).is_none() {
                self.hot.open.set(false);
            }
            self.guide_menu();
        }
    }

    /// Read the values again, off this thread; the rows follow when the answer is there. (Also once when the console
    /// starts, so that the first guide has its rows from its first picture.)
    pub(crate) fn hot_refresh(self: &Rc<Live>) {
        let b = self.hot_backend();
        let roots = self.hot_roots();
        if b.instant() {
            self.hot_show(sys::read_roots(&*b, roots.as_deref()));
            return;
        }
        if self.hot.reading.replace(true) {
            return;
        }
        let serial = self.hot.serial.get();
        std::thread::spawn(move || {
            let now = sys::read_roots(&*b, roots.as_deref());
            post(move |h| {
                h.hot.reading.set(false);
                // a step that was made while the read ran: what it read is older than the row (the next tick reads)
                if h.hot.serial.get() == serial {
                    h.hot_show(now);
                }
            });
        });
    }

    /// The guide came up: read now, and again and again while it stays.
    pub(super) fn hot_wake(self: &Rc<Live>) {
        self.hot_refresh();
        if self.hot.tick.running() {
            return;
        }
        let me = Rc::downgrade(self);
        self.hot.tick.start(TimerMode::Repeated, AGAIN, move || {
            let Some(h) = me.upgrade() else { return };
            if !h.hot_guide_up() {
                h.hot.tick.stop();
            } else if h.hot.changed.get().is_none_or(|t| t.elapsed() >= SETTLE) {
                h.hot_refresh();
            }
        });
    }

    /// The row shows the new value at once; the system is told on the worker's thread.
    fn hot_change(self: &Rc<Live>, next: State, c: Change) {
        self.hot.serial.set(self.hot.serial.get() + 1);
        self.hot.changed.set(Some(Instant::now()));
        self.hot_show(next);
        let b = self.hot_backend();
        let roots = self.hot_roots().unwrap_or_default();
        if b.instant() {
            let _ = sys::apply_roots(&*b, c, &roots);
            return;
        }
        self.hot
            .worker
            .get_or_init(|| {
                sys::Worker::start(b, |e| {
                    post(move |h| {
                        // the row said more than happened: show what is, and why
                        h.toast(&format!("That did not change: {e}"));
                        h.hot.serial.set(h.hot.serial.get() + 1);
                        h.hot_refresh();
                    });
                })
            })
            .send(c, roots);
    }

    /// `GuideMenu.nudge`: one step of a hot row.
    pub(super) fn hot_nudge(self: &Rc<Live>, id: &str, dir: i32) {
        if let Some((next, c)) = hs::nudge(&self.hot.state.get(), id, dir) {
            self.hot_change(next, c);
        }
    }

    /// `Actions.invoke` of a hot row (A on it): true when `id` is one, whether or not A does something there.
    pub(super) fn hot_press(self: &Rc<Live>, id: &str) -> bool {
        if !hs::is_hot(id) {
            return false;
        }
        if id == hs::LEVELS {
            let open = !self.hot.open.get() && hs::levels_row(&self.hot.state.get()).is_some();
            if open {
                // one small menu at a time
                self.guide_menu_close();
            }
            if !self.theme_said() {
                self.accept();
            }
            self.hot.open.set(open);
            self.guide_menu();
            return true;
        }
        if let Some((next, c)) = hs::press(&self.hot.state.get(), id) {
            self.accept();
            self.hot_change(next, c);
        }
        true
    }

    /// How many hot rows the player's tab and the System tab have now.
    pub(super) fn hot_counts(&self) -> (usize, usize) {
        let st = self.hot.state.get();
        let system = hs::system_top(&st, !self.hot.flat.get());
        (hs::player_rows(&st).len(), system.len())
    }

    /// The theme shown is older than 1.39: it cannot draw a small menu, so the two rows stay in the System tab.
    pub(crate) fn hot_flat(&self) {
        self.hot.flat.set(true);
        self.hot.open.set(false);
        self.guide_menu();
    }

    /// The theme is older than 1.39: it has no small menus.
    pub(super) fn hot_is_flat(&self) -> bool {
        self.hot.flat.get()
    }

    /// The rows of the open menu of "Volume and brightness"; `None` while it is closed.
    pub(super) fn hot_menu(&self) -> Option<Vec<Value>> {
        self.hot.open.get().then(|| {
            hs::system_rows(&self.hot.state.get())
                .iter()
                .map(|r| self.hot_action(r, r.off))
                .collect()
        })
    }

    /// Close that menu; true when it was open (the lists are written again by the caller).
    pub(super) fn hot_menu_close(&self) -> bool {
        self.hot.open.replace(false)
    }

    /// The layers changed: the menu does not outlive the guide it belongs to.
    pub(super) fn hot_gate(&self) {
        if self.hot.open.get() && !self.hot_guide_up() {
            self.guide_menu_close();
        }
    }

    /// The row of a hot place of the guide's lists; `None` for a place that is not hot (or is gone since the sort).
    pub(super) fn hot_row(&self, slot: Slot) -> Option<Value> {
        let st = self.hot.state.get();
        let r = match slot {
            Slot::HotPlayer(i) => hs::player_rows(&st).into_iter().nth(i),
            Slot::HotSystem(i) => hs::system_top(&st, !self.hot.flat.get()).into_iter().nth(i),
            _ => None,
        }?;
        Some(self.hot_action(&r, false))
    }

    /// A hot row as the theme gets it. `off` is `ActionItem.checked`, which only the rows of the small menu say (1.39): a
    /// theme of 1.35 would draw a check mark on its own row.
    fn hot_action(&self, r: &hs::Row, off: bool) -> Value {
        self.made(
            "action",
            &[
                ("id", s(r.id)),
                ("label", s(&r.label)),
                ("group", s(r.group())),
                ("enabled", b(r.enabled)),
                ("checked", b(off)),
                ("has-submenu", b(r.opens())),
                ("hint", s(&r.hint)),
                ("glyph", s(if r.switch { hs::SWITCH_GLYPH } else { "" })),
                ("level", n(f64::from(r.level))),
            ],
        )
    }
}
