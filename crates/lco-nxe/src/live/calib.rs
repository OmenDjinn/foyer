//! The stick calibration of the controller settings (Theme API 1.26 `Calibration`): the glue between the pure wizard of
//! `lco_services::calib` and the window, the tester's feed and the saved calibration (the corrections of a stick's centre
//! and range where the running InputPlumber can apply them, the dead zones and outer limits where it cannot). The wizard opens over the Calibration
//! page (form page "pad-calib") from its Left/Right thumbstick rows. While it is open the pad's D-pad, A and B go to it
//! (`controller.rs`), the tester's looks at the stick feed it (`tester.rs`), and the form's rows stay behind it. Its
//! measuring steps drop the stick's calibration from the pad (the raw stick is what they measure) and put them back on a
//! cancel; its result is saved like a step of the sliders and the pad follows at once.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_desktop::pad_watch::Sample;
use lco_input::source::Btn;
use lco_services::calib::{self, Act, Found, PadCal, Step, Stick, View, Wizard, Written};
use lco_services::pads::{CALIB_NEEDS_IP, Files, restore_calibrating, save_calibrating};

/// How often the wizard is told that time passed while no look came (the feed sends only changes; the still time of the
/// rest step and the chart's verdicts move with the clock).
const TICK: Duration = Duration::from_millis(100);
/// The pause between two samples of a made-up rotation (the hidden rig's `spin` step).
const SPIN_TICK: Duration = Duration::from_millis(33);
/// How many samples one made-up rotation takes.
const SPIN_STEPS: u32 = 30;

/// What the host keeps for the wizard.
#[derive(Default)]
pub(super) struct Host {
    pub(super) wiz: RefCell<Option<Wizard>>,
    /// the key of the pad the wizard is about
    key: RefCell<String>,
    /// the pad's calibration before the measuring dropped the stick's (Some: a cancel puts it back)
    old: Cell<Option<PadCal>>,
    opened: Cell<Option<Instant>>,
    tick: slint::Timer,
    /// the D-pad buttons down at the last look of the pad's held set (up 1, down 2, left 4, right 8)
    dpad: Cell<u8>,
    /// the hidden rig's made-up rotation
    spin: slint::Timer,
    /// counts the measurings: the arm that follows a pad reload is for the measuring that asked for it
    round: Cell<u32>,
    /// `layouts.json` marks that a stick's zones are dropped (a crash now is put right at the next start)
    marked: Cell<bool>,
    /// the cut-short calibration of an earlier run was looked for
    recovered: Cell<bool>,
    /// what the theme was last told: only what changed is put again
    last: RefCell<Option<View>>,
}

impl Live {
    /// Seconds since the wizard opened (its clock).
    fn calib_now(&self) -> f32 {
        self.calib
            .opened
            .get()
            .map_or(0.0, |t| t.elapsed().as_secs_f32())
    }

    /// A thumbstick row of the Calibration page was pressed: the wizard opens on its test step. Without the updated
    /// InputPlumber (no device nodes) the pad cannot be made to follow the zones, so there is nothing to calibrate with.
    pub(super) fn calib_open(self: &Rc<Live>, stick: Stick) {
        let Some((pad, _)) = self.pads.open_pad() else {
            return;
        };
        if pad.dev_nodes.is_empty() && !self.trial {
            self.refuse(CALIB_NEEDS_IP);
            return;
        }
        *self.calib.key.borrow_mut() = pad.key.clone();
        self.calib.old.set(None);
        self.calib.opened.set(Some(Instant::now()));
        let corrects = self.pads.env.borrow().as_ref().is_some_and(|e| e.corrects);
        *self.calib.wiz.borrow_mut() = Some(Wizard::open(
            stick,
            calib::help_lines(&pad.key, &pad.name),
            corrects,
        ));
        self.sound("page-in");
        let me = Rc::downgrade(self);
        self.calib
            .tick
            .start(slint::TimerMode::Repeated, TICK, move || {
                if let Some(h) = me.upgrade() {
                    h.calib_tick();
                }
            });
        self.tester_highlight();
        self.calib_show();
    }

    /// The wizard is open, in front, and takes the pad: its D-pad, A and B are the wizard's.
    pub(super) fn calib_owns_pad(&self) -> bool {
        self.focused.get()
            && self.layers.borrow().is_empty()
            && self.calib.wiz.borrow().is_some()
            && self.pads_page_now() == Some("pad-calib")
    }

    /// `Calibration.key`, and the pad's A and B while the wizard takes the pad.
    pub(super) fn calib_key(self: &Rc<Live>, k: &str) {
        let act = {
            let mut w = self.calib.wiz.borrow_mut();
            let Some(w) = w.as_mut() else {
                return;
            };
            w.key(k)
        };
        self.calib_act(act);
    }

    /// `Calibration.activate`: a press of button `i`.
    pub(super) fn calib_activate(self: &Rc<Live>, i: usize) {
        if let Some(w) = self.calib.wiz.borrow_mut().as_mut()
            && i < calib::buttons(w.step).len()
        {
            w.current = i;
        }
        self.calib_key("activate");
    }

    /// `Calibration.pointed`: the pointer is over button `i`.
    pub(super) fn calib_pointed(self: &Rc<Live>, i: usize) {
        let moved = match self.calib.wiz.borrow_mut().as_mut() {
            Some(w) if i < calib::buttons(w.step).len() && w.current != i => {
                w.current = i;
                true
            }
            _ => false,
        };
        if moved {
            self.sound("list-click");
            self.calib_show();
        }
    }

    /// The pad's held set (every change): a D-pad button newly down is a key of the wizard. The stick's NavPress cannot
    /// be told from the D-pad's, and the stick is the one under test, so the held set is what moves the wizard.
    pub(super) fn calib_buttons(self: &Rc<Live>, down: &[Btn]) {
        const BITS: [(Btn, u8, &str); 4] = [
            (Btn::DPadUp, 1, "up"),
            (Btn::DPadDown, 2, "down"),
            (Btn::DPadLeft, 4, "left"),
            (Btn::DPadRight, 8, "right"),
        ];
        let now = BITS
            .iter()
            .filter(|(b, ..)| down.contains(b))
            .fold(0u8, |a, (_, bit, _)| a | bit);
        let was = self.calib.dpad.replace(now);
        if !self.calib_owns_pad() {
            return;
        }
        for (_, bit, key) in BITS {
            if now & bit != 0 && was & bit == 0 {
                self.calib_key(key);
            }
        }
    }

    fn calib_act(self: &Rc<Live>, act: Act) {
        match act {
            Act::Nothing => {}
            Act::Moved => {
                self.sound("list-click");
                self.calib_show();
            }
            Act::Back => {
                self.sound("back");
                self.calib_show();
            }
            Act::Measure => self.calib_measure(),
            Act::Finish(found) => self.calib_finish(found),
            Act::Close { keep } => self.calib_close(keep),
        }
        self.tester_highlight();
    }

    /// The measuring begins: this stick's calibration is dropped from the pad (kept, to be put back on a cancel, and marked
    /// in `layouts.json` against a crash), the pad is made to follow, and the wizard measures the raw stick a moment after
    /// the pad says it does.
    fn calib_measure(self: &Rc<Live>) {
        self.sound("accept");
        let key = self.calib.key.borrow().clone();
        let Some(stick) = self.calib.wiz.borrow().as_ref().map(|w| w.stick) else {
            return;
        };
        let now = self.calib_now_of(&key);
        if self.calib.old.get().is_none() {
            self.calib.old.set(Some(now));
        }
        self.calib_mark(Some(now));
        self.cal_put(&key, now.dropped(stick));
        let round = self.calib.round.get().wrapping_add(1);
        self.calib.round.set(round);
        self.tester_flush_then(move |h| {
            if h.calib.round.get() != round {
                return;
            }
            let t = h.calib_now();
            if let Some(w) = h.calib.wiz.borrow_mut().as_mut() {
                w.arm(t);
            }
        });
        self.calib_show();
    }

    /// The calibration of the pad `key` as the page has it.
    fn calib_now_of(&self, key: &str) -> PadCal {
        let env = self.pads.env.borrow();
        env.as_ref().map(|e| e.cal(key)).unwrap_or_default()
    }

    /// The measuring ended: what is made from it is saved (what was there before, when the stick is further off than can
    /// be corrected), the pad follows now, and a measuring cancelled after this ("Try again", then B) goes back to it.
    fn calib_finish(self: &Rc<Live>, found: Found) {
        let key = self.calib.key.borrow().clone();
        let stick = match self.calib.wiz.borrow().as_ref() {
            Some(w) => w.stick,
            None => return,
        };
        let was = self.calib.old.get();
        let c = found.apply(was.unwrap_or_else(|| self.calib_now_of(&key)), stick);
        self.cal_put(&key, c);
        self.calib.old.set(Some(c));
        self.calib_mark(None);
        self.tester_flush_now();
        self.sound(if found.written == Written::Refused {
            "error"
        } else {
            "accept-layer"
        });
        self.calib_show();
    }

    /// The wizard is left: what it saved stays, or (a cancel while it measured) the calibration from before goes
    /// back.
    fn calib_close(self: &Rc<Live>, keep: bool) {
        let old = self.calib.old.take();
        self.calib_end();
        if !keep && let Some(old) = old {
            let key = self.calib.key.borrow().clone();
            self.cal_put(&key, old);
        }
        self.calib_mark(None);
        self.tester_flush_now();
        self.sound("back");
        self.calib_show();
        self.tester_highlight();
    }

    /// The page went while the wizard was open (B held on the test, the pad unplugged, a theme swap, the console
    /// quitting): it closes without a sound, putting back what a measuring step had dropped.
    pub(super) fn calib_abandon(self: &Rc<Live>) {
        let measuring = match self.calib.wiz.borrow().as_ref() {
            Some(w) => matches!(w.step, Step::Rotate | Step::Centre),
            None => return,
        };
        let old = self.calib.old.take();
        self.calib_end();
        if measuring && let Some(old) = old {
            let key = self.calib.key.borrow().clone();
            self.cal_put(&key, old);
        }
        self.calib_mark(None);
        self.tester_flush_now();
        self.calib_show();
    }

    fn calib_end(&self) {
        self.calib.tick.stop();
        self.calib.spin.stop();
        *self.calib.wiz.borrow_mut() = None;
        self.calib.opened.set(None);
        self.calib.dpad.set(0);
    }

    /// Marks in `layouts.json` that this pad's calibration measures (`Some(before)`: what a crash must bring back),
    /// or clears the mark (`None`; nothing is written when none stands). A demo writes nothing.
    fn calib_mark(self: &Rc<Live>, before: Option<PadCal>) {
        let demo = self.trial || lco_desktop::fakes_required();
        if demo || (before.is_none() && !self.calib.marked.get()) {
            return;
        }
        self.calib.marked.set(before.is_some());
        let key = self.calib.key.borrow().clone();
        if let Some(f) = Files::real()
            && let Err(why) = save_calibrating(&f.layouts, &key, before)
        {
            tracing::warn!("calibration mark: {why}");
        }
    }

    /// Once, at the first read of the pads: a calibration an earlier run stopped in the middle of (a crash, a kill) left
    /// a stick's calibration dropped; it goes back and the pad follows. A demo has nothing saved.
    pub(super) fn calib_recover(&self) {
        if self.calib.recovered.replace(true) || self.trial || lco_desktop::fakes_required() {
            return;
        }
        let Some(f) = Files::real() else {
            return;
        };
        match restore_calibrating(&f.layouts) {
            Ok(0) => {}
            Ok(n) => {
                tracing::info!("calibration: put back for {n} pad(s) after a cut-short one");
                self.tester_flush_now();
            }
            Err(why) => tracing::warn!("calibration: {why}"),
        }
    }

    /// A look of the tester's feed (every change of the pad, and once a second).
    pub(super) fn calib_feed(self: &Rc<Live>, v: &Sample) {
        let t = self.calib_now();
        let act = {
            let mut w = self.calib.wiz.borrow_mut();
            let Some(w) = w.as_mut() else {
                return;
            };
            let (x, y) = w.stick.axes(v.lx, v.ly, v.rx, v.ry);
            w.feed(t, x, y)
        };
        self.calib_act(act);
        self.calib_show();
    }

    /// Time passed with no look: the stick is where it was.
    fn calib_tick(self: &Rc<Live>) {
        let t = self.calib_now();
        let act = {
            let mut w = self.calib.wiz.borrow_mut();
            let Some(w) = w.as_mut() else {
                return;
            };
            w.tick(t)
        };
        self.calib_act(act);
        self.calib_show();
    }

    /// `Calibration.*`, from the wizard (or the closed view): the members that differ from what the theme was last told
    /// (every one, the first time), since this runs on every look of the stick and every tick. The views are compared
    /// field by field: a list built anew would never equal the last one.
    pub(super) fn calib_show(&self) {
        let v = match self.calib.wiz.borrow().as_ref() {
            Some(w) => w.view(),
            None => View::closed(),
        };
        let mut last = self.calib.last.borrow_mut();
        let was = last.as_ref();
        fn changed<T: PartialEq + ?Sized>(
            was: Option<&View>,
            now: &View,
            pick: impl Fn(&View) -> &T,
        ) -> bool {
            was.is_none_or(|w| pick(w) != pick(now))
        }
        let words = |l: &[String]| rows(l.iter().map(|x| s(x)).collect());
        let put = |name: &str, val: Value| self.put("Calibration", name, val);
        if changed(was, &v, |v| v.step) {
            put("step", s(v.step));
        }
        if changed(was, &v, |v| v.stick) {
            put("stick", s(v.stick));
        }
        if changed(was, &v, |v| &v.heading) {
            put("heading", s(&v.heading));
        }
        if changed(was, &v, |v| &v.body) {
            put("body", s(&v.body));
        }
        if changed(was, &v, |v| &v.lines) {
            put("lines", words(&v.lines));
        }
        if changed(was, &v, |v| &v.buttons) {
            put("buttons", words(&v.buttons));
        }
        if changed(was, &v, |v| &v.current) {
            put("current", n(f64::from(v.current)));
        }
        if changed(was, &v, |v| &v.hint) {
            put("hint", s(&v.hint));
        }
        if changed(was, &v, |v| &v.legend) {
            put("legend", words(&v.legend));
        }
        if changed(was, &v, |v| &v.turns) {
            put("turns", n(f64::from(v.turns)));
        }
        if changed(was, &v, |v| &v.turns_total) {
            put("turns-total", n(f64::from(v.turns_total)));
        }
        if changed(was, &v, |v| &v.progress) {
            put("progress", n(f64::from(v.progress)));
        }
        if changed(was, &v, |v| &v.rim) {
            put(
                "rim",
                rows(v.rim.iter().map(|r| n(f64::from(*r))).collect()),
            );
        }
        if changed(was, &v, |v| &v.x) {
            put("x", n(f64::from(v.x)));
        }
        if changed(was, &v, |v| &v.y) {
            put("y", n(f64::from(v.y)));
        }
        if changed(was, &v, |v| v.centre_verdict) {
            put("centre-verdict", s(v.centre_verdict));
        }
        if changed(was, &v, |v| v.range_verdict) {
            put("range-verdict", s(v.range_verdict));
        }
        if changed(was, &v, |v| &v.rim_reached) {
            put(
                "rim-reached",
                rows(v.rim_reached.iter().map(|r| b(*r)).collect()),
            );
        }
        if changed(was, &v, |v| v.written) {
            put("written", s(v.written));
        }
        if changed(was, &v, |v| v.written_text) {
            put("written-text", s(v.written_text));
        }
        *last = Some(v);
    }

    /// The hidden rig: `spin left 6 0.97 0.03 0` turns the stick `turns` times along a circle of radius `r` round
    /// (ox, oy), one sample every 33 ms, and leaves it at (ox, oy) after.
    pub(crate) fn step_spin(self: &Rc<Live>, stick: Stick, turns: u32, r: f32, ox: f32, oy: f32) {
        let total = turns * SPIN_STEPS;
        let i = Rc::new(Cell::new(0u32));
        let me = Rc::downgrade(self);
        self.calib
            .spin
            .start(slint::TimerMode::Repeated, SPIN_TICK, move || {
                let Some(h) = me.upgrade() else {
                    return;
                };
                let k = i.get();
                i.set(k + 1);
                if k > total {
                    h.calib.spin.stop();
                    return;
                }
                let (x, y) = if k == total {
                    (ox, oy)
                } else {
                    let a = k as f32 / SPIN_STEPS as f32 * std::f32::consts::TAU;
                    (ox + r * a.cos(), oy + r * a.sin())
                };
                h.step_stick(stick, x, y);
            });
    }
}
