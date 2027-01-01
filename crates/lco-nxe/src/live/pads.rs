//! The controller settings in Settings: the pages "pads" (the connected controllers), "pads-adv" (the
//! settings of all of them), "pads-chords" (what Guide plus a button does), "pad-detail" (one controller),
//! and the stands of "pad-test" and "pad-calib" that the live view and the calibration fill in.
//!
//! The pages are made of the usual form rows. What they say comes from [`Env`] (what InputPlumber, the
//! saved choices and the layouts file say), read off the UI thread; [`rows`], [`press`], [`flag`] and
//! [`choose`] are pure functions of it, and [`apply`] writes a [`Change`] (blocking: for a worker thread).
//! Only the thin glue at the bottom touches the window. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_desktop::inputplumber::Saved;
use lco_desktop::joycon;
use lco_desktop::layout::Layouts;
use lco_services::calib::PadCal;
use lco_services::pads::rows;
pub(super) use lco_services::pads::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

// ---------------------------------------------------------------------------------------------
// The window

impl Live {
    /// `go("settings", page)` is about to show `page`: the rows left before are forgotten, unless B can still come back
    /// to one of these pages (`under.rs`).
    pub(super) fn pads_entering(&self, page: &str) {
        self.pads.mem.borrow_mut().opened();
        if is_page(page) {
            if !self.under_pads() {
                self.pads.mem.borrow_mut().clear();
            }
            self.pads.env_at.set(None);
        }
    }

    /// B came back to a form of the settings: `page` is a page of these (the row it was opened from is put
    /// back), or none (what was kept is forgotten, unless one of these pages lies further down).
    pub(super) fn pads_back_to(&self, page: Option<&str>) {
        let below = self.under_pads();
        let mut m = self.pads.mem.borrow_mut();
        match page {
            Some(p) if is_page(p) => m.back_to(p),
            _ if below => m.opened(),
            _ => m.clear(),
        }
    }

    /// The key and start row for the form that is published now (taken: the next form brings its own).
    pub(super) fn pads_meta(&self) -> (String, i64) {
        self.pads.meta.take()
    }

    /// The button on the Controllers page that opens the controller settings.
    pub(super) fn pads_open_row(&self) -> Option<Value> {
        Some(self.row(
            "pads",
            "button",
            "Controller settings",
            &[
                ("text", s("Open")),
                ("opens", s("rows")),
                (
                    "help",
                    s("The controllers that are connected, and what they do."),
                ),
            ],
        ))
    }

    pub(super) fn pads_page_now(&self) -> Option<&'static str> {
        let id = self.form_now().0;
        (self.top().route == "settings" && is_page(id)).then_some(id)
    }

    pub(super) fn pads_rows(&self, page: &str) -> Vec<Value> {
        self.pads_refresh();
        let env = self.pads.env.borrow();
        let key = self.pads.key.borrow();
        let specs = match env.as_ref() {
            None => vec![Spec::info(
                "pads-wait",
                "Looking for controllers\u{2026}",
                "",
            )],
            Some(e) => rows(page, e, &key),
        };
        // the window puts the cursor on `start` when `page-key` changes (see settings.slint)
        let items: Vec<(String, String, bool)> = specs
            .iter()
            .map(|x| (x.id.clone(), x.kind.to_owned(), x.enabled))
            .collect();
        let start = start_row(&items, self.pads.mem.borrow().restore());
        *self.pads.meta.borrow_mut() = (page_key(page, &key, env.is_none()), start as i64);
        // 1.26: the Calibration page marks the stick of the row under the cursor
        *self.pads.row_ids.borrow_mut() = specs.iter().map(|x| x.id.clone()).collect();
        self.pads.cursor.set(start);
        specs.iter().map(|x| self.spec_row(x)).collect()
    }

    pub(super) fn spec_row(&self, x: &Spec) -> Value {
        self.row(
            &x.id,
            x.kind,
            &x.label,
            &[
                ("help", s(&x.help)),
                ("text", s(&x.text)),
                ("flag", b(x.flag)),
                ("choices", self.choices(&x.choices)),
                ("selected", n(x.selected as f64)),
                ("enabled", b(x.enabled)),
                ("num", n(x.num)),
                ("min", n(x.min)),
                ("max", n(x.max)),
                ("step", n(x.step)),
                ("unit", s(x.unit)),
            ],
        )
    }

    /// The cursor stands on list index `i` of the form (every cursor step, `Forms.look`): on the Calibration page the
    /// pad's drawing marks the stick of that row (1.26).
    pub(super) fn pads_look(&self, i: i32) {
        if i >= 0 && self.pads_page_now() == Some("pad-calib") {
            self.pads.cursor.set(i as usize);
            self.tester_highlight();
        }
    }

    /// `pads_refresh` with the 3 s throttle set aside: a pad was plugged or pulled.
    /// A read that is on its way will not see it: it is done again after that one.
    pub(super) fn pads_refresh_now(&self) {
        self.pads.env_at.set(None);
        if self.pads.reading.get() {
            self.pads.again.set(true);
        } else {
            self.pads_refresh();
        }
    }

    /// How many changes the worker has not done yet.
    pub(super) fn pads_pending(&self) -> usize {
        self.pads
            .changes
            .borrow()
            .as_ref()
            .map_or(0, |(_, n)| n.load(Ordering::SeqCst))
    }

    /// Look at the pads and the saved choices again, off the UI thread: not more often than every 3 s.
    pub(super) fn pads_refresh(&self) {
        // once: a calibration Foyer stopped in the middle of left a stick's zones dropped (1.26)
        self.calib_recover();
        let fresh = self
            .pads
            .env_at
            .get()
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        // a change still waits for the worker: a read now would see the old state and put it back on the page
        if self.pads.reading.get() || fresh || self.pads_pending() > 0 {
            return;
        }
        self.pads.reading.set(true);
        self.pads.env_at.set(Some(Instant::now()));
        self.pads.again.set(false);
        let epoch = self.pads.epoch.get();
        let demo = self.trial || lco_desktop::fakes_required();
        std::thread::spawn(move || {
            let p = plumber(demo);
            let (saved, lay, joy) = if demo {
                (
                    Saved::default(),
                    Layouts::default(),
                    joycon::State::default(),
                )
            } else {
                (Saved::load(), Layouts::load(), joycon::joycon_state())
            };
            let mut env = read(&*p, saved, &lay, joy);
            env.steam_fix = (!demo).then(lco_parts::fix_on).flatten();
            post(move |h| h.pads_env_done(env, epoch));
        });
    }

    /// The public `Pads` global: the pads in player order, with their batteries (-1 when not known).
    fn pads_publish(&self) {
        // collect under the borrow, drop it, then put: a typed send can call back into Live
        let (ip, items) = {
            let env = self.pads.env.borrow();
            let Some(env) = env.as_ref() else {
                return;
            };
            let items: Vec<Value> = env
                .pads
                .iter()
                .map(|p| {
                    let mut f = vec![
                        ("id", s(&p.key)),
                        ("name", s(&p.display_name())),
                        ("kind", s(&env.family(p))),
                        ("connected", b(p.on && !p.empty)),
                    ];
                    f.extend(batteries::fields(env.batteries.get(&p.key).copied()));
                    self.made("pad-item", &f)
                })
                .collect();
            (env.ip, items)
        };
        self.put("Pads", "managed", b(ip));
        self.put("Pads", "items", super::rows(items));
    }

    /// The watcher saw a battery change: the lists have it without a new look at the pads.
    pub(super) fn pads_batteries(self: &Rc<Live>) {
        let now = lco_services::pads::batteries(&lco_desktop::pad_battery::now());
        let changed = match self.pads.env.borrow_mut().as_mut() {
            Some(e) if e.batteries != now => {
                e.batteries = now;
                true
            }
            _ => false,
        };
        if changed {
            self.pads_publish();
            if matches!(self.pads_page_now(), Some("pads" | "pad-detail")) {
                self.show_form();
            }
        }
    }

    /// `Pads.identify`: a short rumble of the pad with this id, off the UI thread. A refusal is said.
    pub(super) fn pads_identify(&self, id: &str) {
        let demo = self.trial || lco_desktop::fakes_required();
        let id = id.to_string();
        std::thread::spawn(move || {
            let p = plumber(demo);
            let r = p
                .state()
                .and_then(|state| match state.pads.iter().find(|pad| pad.key == id) {
                    Some(pad) => p.identify(&pad.path),
                    None => Ok(()),
                });
            post(move |h| h.pads_done(r));
        });
    }

    /// `Pads.move`: the pad with this id goes to the place `to` (absolute, 0 first) among the pads; the
    /// order of the pads that are on follows. A refusal is said.
    pub(super) fn pads_move(&self, id: &str, to: i64) {
        let demo = self.trial || lco_desktop::fakes_required();
        let id = id.to_string();
        self.put("Pads", "busy", b(true));
        std::thread::spawn(move || {
            let p = plumber(demo);
            let r = p.state().and_then(|state| {
                let Some(from) = state.pads.iter().position(|pad| pad.key == id) else {
                    return Ok(());
                };
                let mut pads = state.pads;
                let moved = pads.remove(from);
                let at = (to.max(0) as usize).min(pads.len());
                pads.insert(at, moved);
                let order: Vec<String> = pads
                    .iter()
                    .filter(|pad| pad.on)
                    .map(|pad| pad.path.clone())
                    .collect();
                p.set_order(&order)?;
                // the layouts follow the player slot to the pads in their new places
                let _ = lco_desktop::layout_apply::after_order(&*p);
                Ok(())
            });
            post(move |h| {
                h.put("Pads", "busy", b(false));
                h.pads_done(r);
            });
        });
    }

    fn pads_env_done(self: &Rc<Live>, env: Env, epoch: u64) {
        self.pads.reading.set(false);
        let again = self.pads.again.replace(false);
        // an edit was made since the read began: what it saw is older than the page, so it is read anew
        if epoch != self.pads.epoch.get() {
            self.pads_refresh_now();
            return;
        }
        let changed = self.pads.env.borrow().as_ref() != Some(&env);
        // the detail pages of a pad that was unplugged have nothing left to show
        let gone = self
            .pads_page_now()
            .is_some_and(|p| p == "pad-detail" || is_live_page(p))
            && env.pad(&self.pads.key.borrow()).is_none_or(|pad| pad.empty)
            && self.pads.env.borrow().is_some();
        let players = self.slot_models();
        *self.pads.env.borrow_mut() = Some(env);
        self.pads_publish();
        // the players' rows of "Controller layouts" have a picture of their controllers
        if players != self.slot_models() {
            self.layout_profiles_redraw();
        }
        if gone {
            self.back();
        } else if changed && self.pads_page_now().is_some() {
            self.show_form();
        }
        // a pad came or went while that read ran
        if again {
            self.pads_refresh_now();
        }
    }

    /// A press on a row. True: it is one of these pages.
    pub(super) fn pads_press(self: &Rc<Live>, id: &str) -> bool {
        if id == "pads" && self.form_now().0 == "controllers" {
            self.go("settings", "pads", "");
            return true;
        }
        let Some(page) = self.pads_page_now() else {
            return false;
        };
        let d = {
            let env = self.pads.env.borrow();
            match env.as_ref() {
                Some(e) => press(page, e, &self.pads.key.borrow(), id),
                None => Do::Nothing,
            }
        };
        // the row that opens a page is the one the cursor comes back to
        if matches!(d, Do::Go(_) | Do::Pad(_)) {
            self.pads.mem.borrow_mut().left(page, id);
        }
        match d {
            Do::Go(p) => self.go("settings", p, ""),
            Do::Pad(k) => {
                *self.pads.key.borrow_mut() = k;
                self.go("settings", "pad-detail", "");
            }
            Do::Name(now) => {
                self.put("TextEntry", "title", s("Controller Name"));
                self.put(
                    "TextEntry",
                    "hint",
                    s("Leave it empty to give back the name the controller came with."),
                );
                self.type_in(
                    "text-entry",
                    Entry {
                        owner: "form:pad-name".into(),
                        cursor: now.chars().count(),
                        value: now.chars().collect(),
                        shift: false,
                        page: "alpha",
                    },
                );
            }
            Do::Ping(path) => self.pads_change(Change::Ping { path }),
            Do::ResetZones => self.zone_reset(),
            Do::Calibrate(stick) => self.calib_open(stick),
            Do::Nothing => {}
        }
        true
    }

    /// A switch. True: it is one of these pages.
    pub(super) fn pads_set(self: &Rc<Live>, id: &str, on: bool) -> bool {
        let Some(page) = self.pads_page_now() else {
            return false;
        };
        let c = self
            .pads
            .env
            .borrow()
            .as_ref()
            .and_then(|e| flag(page, e, &self.pads.key.borrow(), id, on));
        match c {
            Some(c) => self.pads_change(c),
            None => {
                if id == "pads-joycon" {
                    self.toast("Joy-Con pairs are not installed.");
                }
                self.show_form();
            }
        }
        true
    }

    /// A choice. True: it is one of these pages.
    pub(super) fn pads_choose(self: &Rc<Live>, id: &str, i: usize) -> bool {
        let Some(page) = self.pads_page_now() else {
            return false;
        };
        let c = self
            .pads
            .env
            .borrow()
            .as_ref()
            .and_then(|e| choose(page, e, id, i));
        match c {
            Some(c) => self.pads_change(c),
            None => self.show_form(),
        }
        true
    }

    /// Left or right on a row of these pages. True: they have nothing else to do with it (a choice
    /// steps through [`Live::form_choose`]).
    pub(super) fn pads_step(self: &Rc<Live>, id: &str, d: f64) -> bool {
        let Some(page) = self.pads_page_now() else {
            return false;
        };
        if page == "pad-zones" && id.starts_with("zone-") {
            self.zone_step(id, d);
            return true;
        }
        if let Value::Model(m) = field(&self.get("Forms", "current"), "rows")
            && let Some(r) = m.iter().find(|r| text(&field(r, "id")) == id)
            && let Value::Model(c) = field(&r, "choices")
        {
            let k = c.row_count() as i64;
            if k > 0 && matches!(field(&r, "enabled"), Value::Bool(true)) {
                let i = (num(&field(&r, "selected")) as i64 + d as i64).rem_euclid(k);
                self.sound("list-click");
                self.form_choose(id, i as usize);
            }
        }
        true
    }

    /// A calibration slider one step. Saved at once (the lock file keeps the overlay's writes apart); the
    /// pad itself follows once the player stops (see `tester.rs`).
    fn zone_step(self: &Rc<Live>, id: &str, d: f64) {
        let key = self.pads.key.borrow().clone();
        let (on, now) = match self.pads.env.borrow().as_ref() {
            Some(e) => (e.devnodes, e.cal(&key)),
            None => return,
        };
        if !on {
            self.sound("error");
            return;
        }
        // (the correction the wizard made of a stick stays: a slider is a step on top of it)
        match zone_step(now.zones, id, d) {
            Some(zones) => {
                self.sound("list-click");
                self.cal_put(&key, PadCal { zones, ..now });
            }
            None => self.sound("error"),
        }
    }

    fn zone_reset(self: &Rc<Live>) {
        let key = self.pads.key.borrow().clone();
        self.sound("accept");
        self.cal_put(&key, PadCal::default());
    }

    /// Saves the calibration of `key` and shows it.
    pub(super) fn cal_put(self: &Rc<Live>, key: &str, c: PadCal) {
        self.pads.epoch.set(self.pads.epoch.get() + 1);
        if let Some(e) = self.pads.env.borrow_mut().as_mut() {
            e.set_cal(key, c);
        }
        let demo = self.trial || lco_desktop::fakes_required();
        if !demo
            && let Some(f) = Files::real()
            && let Err(why) = save_cal(&f.layouts, key, &c)
        {
            self.refuse(&why);
        }
        self.zones_changed();
        self.show_form();
    }

    /// The name was typed.
    pub(super) fn pad_named(self: &Rc<Live>, v: &str) {
        self.sound("accept-layer");
        self.close_layer();
        let key = self.pads.key.borrow().clone();
        let name = named(self.pads.env.borrow().as_ref(), &key, v);
        self.pads_change(Change::Name { key, name });
    }

    /// Does `c`: the page shows it at once, the one worker thread does it (changes go in the order they were
    /// made), and a refusal is said and taken back.
    fn pads_change(self: &Rc<Live>, c: Change) {
        self.pads.epoch.set(self.pads.epoch.get() + 1);
        if let Some(e) = self.pads.env.borrow_mut().as_mut() {
            preview(e, &c);
        }
        if let Change::Ping { .. } = c {
            self.toast("The controller buzzes.");
        } else {
            self.show_form();
        }
        // read the slot first, then set it: never hold a borrow across the other
        let made = self.pads.changes.borrow().clone();
        let (tx, pending) = match made {
            Some(x) => x,
            None => {
                let x = self.pads_worker();
                *self.pads.changes.borrow_mut() = Some(x.clone());
                x
            }
        };
        pending.fetch_add(1, Ordering::SeqCst);
        if let Err(mpsc::SendError(c)) = tx.send(c) {
            // the worker is gone (it panicked): make a new one and try once more
            pending.fetch_sub(1, Ordering::SeqCst);
            let x = self.pads_worker();
            *self.pads.changes.borrow_mut() = Some(x.clone());
            x.1.fetch_add(1, Ordering::SeqCst);
            if x.0.send(c).is_err() {
                x.1.fetch_sub(1, Ordering::SeqCst);
                self.toast("The change could not be made.");
            }
        }
    }

    /// The thread that does the changes one after the other; the page is read again when its inbox is empty.
    fn pads_worker(&self) -> (mpsc::Sender<Change>, Arc<AtomicUsize>) {
        let demo = self.trial || lco_desktop::fakes_required();
        let (tx, rx) = mpsc::channel::<Change>();
        let pending = Arc::new(AtomicUsize::new(0));
        let left = pending.clone();
        std::thread::spawn(move || {
            let p = plumber(demo);
            let files = if demo { None } else { Files::real() };
            for c in rx {
                let r = match c {
                    Change::SteamFix(on) if !demo => lco_parts::switch_fix(on),
                    _ => apply(&*p, files.as_ref(), &c),
                };
                if r.is_ok() && matches!(c, Change::Nintendo { .. }) && !demo {
                    // a changed layout takes effect on the pad now (and in a game)
                    lco_desktop::layout_apply::reconcile_now(&*p);
                }
                let last = left.fetch_sub(1, Ordering::SeqCst) == 1;
                post(move |h| h.pads_done_at(r, last));
            }
        });
        (tx, pending)
    }

    fn pads_done(self: &Rc<Live>, r: Result<(), String>) {
        self.pads_done_at(r, true);
    }

    /// A change (or move) is done; `refresh` is false while more changes wait in the queue.
    fn pads_done_at(self: &Rc<Live>, r: Result<(), String>, refresh: bool) {
        if let Err(why) = r {
            self.sound("error");
            self.toast(&why);
        }
        if !refresh {
            return;
        }
        // what is there now: a refusal puts the page back
        self.pads_refresh_now();
        self.pads_family_refresh();
    }

    /// Look at the pads and choices that the prompts' look comes from, off the UI thread, then show it.
    pub(super) fn pads_family_refresh(&self) {
        let demo = self.trial || lco_desktop::fakes_required();
        let epoch = self.pads.fam_gen.get() + 1;
        self.pads.fam_gen.set(epoch);
        std::thread::spawn(move || {
            let pads = plumber(demo).state().map(|s| s.pads).unwrap_or_default();
            let (saved, lay) = if demo {
                (Saved::default(), Layouts::default())
            } else {
                (Saved::load(), Layouts::load())
            };
            post(move |h| {
                // a newer look is on its way: this one is older than it
                if epoch != h.pads.fam_gen.get() {
                    return;
                }
                let last = h.pads.family.borrow().last.clone();
                *h.pads.family.borrow_mut() = Family {
                    pads,
                    lay,
                    saved,
                    last,
                };
                h.put_pad_family(h.pads.ps.get());
                // the pad in use is looked up in these pads
                if !demo {
                    h.batteries_put();
                }
            });
        });
    }

    /// `put_pad_family` remembers the two-valued family it was given, for the next refresh.
    pub(super) fn pads_ps(&self, playstation: bool) {
        self.pads.ps.set(playstation);
    }
}

#[cfg(test)]
#[path = "pads_tests.rs"]
mod tests;
