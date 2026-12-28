//! The controller tester of the settings ("Test device inputs", "Calibration" and its "Advanced settings"): a feed
//! thread reads the evdev nodes of the pad (`PadWatch`) about 30 times a second and the host puts what it saw into
//! `PadTest.*` (and feeds the calibration wizard, `calib.rs`). It runs only while one of these pages is open. An InputPlumber that does not publish the nodes has no
//! live view of the sticks: the buttons come from the console's own `PadEvent::Buttons` stream then, and the
//! page says so. The calibration is saved at every step; the InputPlumber profiles follow once the player
//! stops (debounced), or when the page is left. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::pad_combo::PadButton;
use lco_desktop::inputplumber::Plumber;
use lco_desktop::pad_watch::{self as pw, PadWatch, Sample};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// How long after the last change of a slider the pads are made to match.
pub(super) const RECONCILE_AFTER: Duration = Duration::from_millis(400);
/// The pause between two looks at the nodes (about 30 Hz).
const TICK: Duration = Duration::from_millis(33);
/// How often the feed asks InputPlumber which pads there are.
const RESYNC: Duration = Duration::from_secs(2);
/// An unchanged sample is still sent this often (the page notices when it is left).
const HEARTBEAT: Duration = Duration::from_secs(1);
/// How long B is held to leave the controller test: there a press of B is a button to try.
pub(super) const LEAVE_HOLD: Duration = Duration::from_millis(1200);
/// How often the ring of the hold is drawn again while B is held.
const LEAVE_TICK: Duration = Duration::from_millis(30);

/// B on the controller test: a press is a button to try, a long hold leaves the page. Only a press
/// seen while the page is in front begins a hold (a B still down from before does not).
#[derive(Debug, Default)]
pub(super) struct Hold {
    /// B was down at the last look
    down: bool,
    /// the pad's Back of this press of B came while the test took the pad (a B that closed the
    /// guide over the test, or did anything else, is no hold)
    back_here: bool,
    /// when the hold that may leave began
    since: Option<Instant>,
}

impl Hold {
    /// The pad's Back, sent just before B shows in the held set, before it acts: `here` as for `set`.
    pub(super) fn back(&mut self, here: bool) {
        self.back_here = here;
    }

    /// B's state at `now`; `here`: the test is in front and takes the pad. True: a hold began.
    pub(super) fn set(&mut self, down: bool, here: bool, now: Instant) -> bool {
        let began = down && !self.down && here && self.back_here;
        self.down = down;
        if !down {
            self.back_here = false;
        }
        if began {
            self.since = Some(now);
        } else if !down || !here {
            self.since = None;
        }
        began
    }

    /// How far the hold is, 0..1 (1: the page is left); `None`: there is none.
    pub(super) fn part(&self, now: Instant) -> Option<f32> {
        self.since
            .map(|t| (now.duration_since(t).as_secs_f32() / LEAVE_HOLD.as_secs_f32()).min(1.0))
    }

    /// The hold is over (done, or the page went); B stays down until it is let go.
    pub(super) fn end(&mut self) {
        self.since = None;
    }
}

/// What the tester does when the page or the pad changes.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Plan {
    /// Nothing is shown (or no pad): the feed ends.
    Stop,
    /// The feed that runs is the right one.
    Keep,
    /// A feed for this pad key (the one that ran, if any, ends).
    Start(String),
}

/// `page` is the pad page that is open, `running` the key the feed reads, `pad` the key of the pad the page
/// is about (when it is known and connected).
pub(super) fn plan(page: Option<&str>, running: Option<&str>, pad: Option<&str>) -> Plan {
    match (page, pad) {
        (Some(p), Some(k)) if pads::is_live_page(p) && running == Some(k) => Plan::Keep,
        (Some(p), Some(k)) if pads::is_live_page(p) => Plan::Start(k.to_owned()),
        _ => Plan::Stop,
    }
}

/// Waits for the player to stop moving a slider.
#[derive(Debug, Default)]
pub(super) struct Debounce {
    last: Option<Instant>,
}

impl Debounce {
    /// Something changed at `now`.
    pub(super) fn touch(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// Something changed and `wait` has passed since the last change (the timer of the host is this).
    #[cfg(test)]
    pub(super) fn ready(&self, now: Instant, wait: Duration) -> bool {
        self.last.is_some_and(|t| now.duration_since(t) >= wait)
    }

    /// Whether anything is waiting; it is not any more afterwards.
    pub(super) fn take(&mut self) -> bool {
        self.last.take().is_some()
    }
}

/// Decides which looks go to the window: a change, or a heartbeat.
#[derive(Default)]
struct Beat {
    last: Option<(Option<Sample>, bool)>,
    at: Option<Instant>,
}

impl Beat {
    fn due(&mut self, now_sample: (Option<Sample>, bool), now: Instant) -> bool {
        let same = self.last == Some(now_sample);
        let fresh = self.at.is_some_and(|t| now.duration_since(t) < HEARTBEAT);
        if same && fresh {
            return false;
        }
        self.last = Some(now_sample);
        self.at = Some(now);
        true
    }
}

/// The feed: reads the nodes of the pad `key` until `stop`. `emit(sample, nodes)` gets a look on every
/// change and about once a second otherwise; `nodes` is whether the pad has nodes that are open to
/// read (a pad whose nodes cannot be opened, or that died, falls back to the console's pad stream).
fn run_feed(
    p: &dyn Plumber,
    key: &str,
    stop: &AtomicBool,
    tick: Duration,
    emit: &mut dyn FnMut(Option<Sample>, bool),
) {
    let mut watch = PadWatch::new();
    let mut beat = Beat::default();
    let mut listed = false;
    let mut resync: Option<Instant> = None;
    let mut changes = lco_desktop::inputplumber::player_changes();
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        let latest = lco_desktop::inputplumber::player_changes();
        let is_changed = std::mem::replace(&mut changes, latest) != latest;
        if is_changed || resync.is_none_or(|t| now >= t) {
            if let Ok(st) = p.state() {
                watch.sync(&st.pads);
                listed = st
                    .pads
                    .iter()
                    .any(|d| d.key == key && !d.dev_nodes.is_empty());
            }
            resync = Some(now + RESYNC);
        }
        let cur = watch
            .poll()
            .into_iter()
            .find(|u| u.key == key)
            .map(|u| u.sample);
        let nodes = listed && watch.has_open(key);
        if beat.due((cur, nodes), now) && !stop.load(Ordering::Relaxed) {
            emit(cur, nodes);
        }
        std::thread::sleep(tick);
    }
}

/// The buttons of the console's own pad stream as the tester's sample (no sticks: the stream has none).
pub(super) fn sample_of_held(held: &BTreeSet<PadButton>) -> Sample {
    let mut buttons = 0;
    for b in held {
        buttons |= match b {
            PadButton::A => pw::BIT_A,
            PadButton::B => pw::BIT_B,
            PadButton::X => pw::BIT_X,
            PadButton::Y => pw::BIT_Y,
            PadButton::Lb => pw::BIT_LB,
            PadButton::Rb => pw::BIT_RB,
            PadButton::Start => pw::BIT_START,
            PadButton::Back => pw::BIT_SELECT,
            PadButton::Up => pw::BIT_UP,
            PadButton::Down => pw::BIT_DOWN,
            PadButton::Left => pw::BIT_LEFT,
            PadButton::Right => pw::BIT_RIGHT,
            PadButton::Ls => pw::BIT_L3,
            PadButton::Rs => pw::BIT_R3,
            PadButton::Guide => pw::BIT_GUIDE,
            PadButton::Lt | PadButton::Rt => 0,
        };
    }
    let pulled = |b| if held.contains(&b) { 1.0 } else { 0.0 };
    Sample {
        buttons,
        lt: pulled(PadButton::Lt),
        rt: pulled(PadButton::Rt),
        ..Sample::default()
    }
}

struct Feed {
    stop: Arc<AtomicBool>,
    key: String,
}

/// What the host keeps for the tester.
#[derive(Default)]
pub(super) struct Host {
    feed: RefCell<Option<Feed>>,
    /// bumped at every start and stop: a look of an older feed is dropped
    epoch: Cell<u64>,
    /// the feed says the pad has nodes (the live view is real)
    nodes: Cell<bool>,
    debounce: RefCell<Debounce>,
    timer: slint::Timer,
    /// B held on the test page, and the timer that fills its ring
    hold: RefCell<Hold>,
    hold_timer: slint::Timer,
    /// the last sample shown (the console's button stream keeps its sticks; the hidden rig moves them by hand)
    last: RefCell<Sample>,
}

impl Host {
    /// A feed is running.
    #[cfg(test)]
    pub(super) fn running(&self) -> bool {
        self.feed.borrow().is_some()
    }
}

impl Live {
    /// A property of `PadTest` that a theme without the global does not have: no complaint then.
    fn soft(&self, p: &str, v: Value) {
        // E3-4c: the member goes out as typed state, one member per write (a theme without the global is not written
        // to, and nothing is told, by the spike); one that is not taken is dropped, with an error logged once
        if !self.spike.take("PadTest", p, &v) {
            self.spike.dropped("PadTest", p);
        }
    }

    /// The page changed (or the pads did): starts, keeps or ends the feed and sets what does not move.
    pub(super) fn tester_sync(self: &Rc<Live>) {
        let page = self.pads_page_now().filter(|p| pads::is_live_page(p));
        let pad = page.and_then(|_| self.pads.open_pad());
        let running = self.tester.feed.borrow().as_ref().map(|f| f.key.clone());
        match plan(
            page,
            running.as_deref(),
            pad.as_ref().map(|p| p.0.key.as_str()),
        ) {
            Plan::Stop => {
                self.tester_stop();
                return;
            }
            Plan::Keep => {}
            Plan::Start(key) => {
                self.tester_stop();
                self.tester_start(key);
            }
        }
        let (Some(page), Some((p, family))) = (page, pad) else {
            return;
        };
        let z = self.pads.open_zone();
        self.soft("active", b(true));
        self.soft("title", s(&p.display_name()));
        self.soft("family", s(&family));
        self.soft("model", s(p.model()));
        self.soft("show-zones", b(page == "pad-zones" || !z.is_identity()));
        for (k, v) in [
            ("dz-l-inner", z.left_inner),
            ("dz-l-outer", z.left_outer),
            ("dz-r-inner", z.right_inner),
            ("dz-r-outer", z.right_outer),
            ("dz-lt", z.lt_min),
            ("dz-rt", z.rt_min),
        ] {
            self.soft(k, n(f64::from(v)));
        }
        self.tester_highlight();
    }

    /// `PadTest.highlight` (1.26): the stick the calibration wizard is about, else the stick of the row under the cursor
    /// of the Calibration page, else none.
    pub(super) fn tester_highlight(&self) {
        let h = if let Some(w) = self.calib.wiz.borrow().as_ref() {
            w.stick.id()
        } else if self.pads_page_now() == Some("pad-calib") {
            let ids = self.pads.row_ids.borrow();
            ids.get(self.pads.cursor.get())
                .and_then(|id| lco_services::calib::Stick::of_row(id))
                .map_or("", |s| s.id())
        } else {
            ""
        };
        self.soft("highlight", s(h));
    }

    fn tester_start(self: &Rc<Live>, key: String) {
        let demo = self.trial || lco_desktop::fakes_required();
        let epoch = self.tester.epoch.get() + 1;
        self.tester.epoch.set(epoch);
        self.tester.nodes.set(false);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let k = key.clone();
        let spawned = std::thread::Builder::new()
            .name("lco-pad-test".into())
            .spawn(move || {
                let p = pads::plumber(demo);
                run_feed(&*p, &k, &flag, TICK, &mut |sample, nodes| {
                    post(move |h| h.tester_feed(epoch, sample, nodes));
                });
            });
        if spawned.is_ok() {
            *self.tester.feed.borrow_mut() = Some(Feed { stop, key });
        }
    }

    /// Ends the feed, clears the tester and lets the pads follow a calibration that is still waiting.
    pub(super) fn tester_stop(self: &Rc<Live>) {
        // the calibration wizard cannot outlive its page (1.26): it puts back what its measuring dropped
        self.calib_abandon();
        let t = &self.tester;
        if let Some(f) = t.feed.borrow_mut().take() {
            f.stop.store(true, Ordering::Relaxed);
        }
        t.epoch.set(t.epoch.get() + 1);
        t.nodes.set(false);
        t.hold.borrow_mut().end();
        self.tester_hold_end();
        // the next test starts from a pad at rest: B of the hold that left the page (still down as it went) does not stay lit there
        self.tester_put(&Sample::default());
        self.soft("active", b(false));
        self.soft("show-zones", b(false));
        self.tester_flush();
    }

    /// The controller test is in front and takes the pad: its buttons are there to be tried.
    pub(super) fn test_owns_pad(&self) -> bool {
        self.focused.get()
            && self.layers.borrow().is_empty()
            && self.pads_page_now() == Some("pad-test")
    }

    /// The pad's Back, before it acts: whether this press of B is the controller test's.
    pub(super) fn tester_back(&self) {
        let here = self.test_owns_pad();
        self.tester.hold.borrow_mut().back(here);
    }

    /// B of the pad (from the held set): held long enough on the controller test, it leaves it.
    pub(super) fn tester_hold(self: &Rc<Live>, down: bool) {
        let now = Instant::now();
        let began = self
            .tester
            .hold
            .borrow_mut()
            .set(down, self.test_owns_pad(), now);
        if began {
            let me = Rc::downgrade(self);
            self.tester
                .hold_timer
                .start(slint::TimerMode::Repeated, LEAVE_TICK, move || {
                    if let Some(h) = me.upgrade() {
                        h.tester_hold_tick();
                    }
                });
            self.soft("leave", n(0.0));
        } else if self.tester.hold.borrow().part(now).is_none() {
            self.tester_hold_end();
        }
    }

    fn tester_hold_tick(self: &Rc<Live>) {
        if !self.test_owns_pad() {
            self.tester.hold.borrow_mut().end();
        }
        let part = self.tester.hold.borrow().part(Instant::now());
        let Some(p) = part else {
            self.tester_hold_end();
            return;
        };
        self.soft("leave", n(f64::from(p)));
        if p >= 1.0 {
            self.tester.hold.borrow_mut().end();
            self.tester_hold_end();
            self.back_pressed();
        }
    }

    fn tester_hold_end(&self) {
        self.tester.hold_timer.stop();
        self.soft("leave", n(0.0));
    }

    /// A look of the feed.
    fn tester_feed(self: &Rc<Live>, epoch: u64, sample: Option<Sample>, nodes: bool) {
        if epoch != self.tester.epoch.get() {
            return;
        }
        // the page was left by a way that did not draw the form again
        if !self.pads_page_now().is_some_and(pads::is_live_page) {
            self.tester_stop();
            return;
        }
        self.tester.nodes.set(nodes);
        if nodes {
            self.tester_put(&sample.unwrap_or_default());
        }
    }

    /// The buttons of the console's pad stream: the live view of an InputPlumber without nodes.
    pub(super) fn tester_buttons(
        self: &Rc<Live>,
        down: &[lco_input::source::Btn],
        lt: bool,
        rt: bool,
    ) {
        if self.tester.feed.borrow().is_none() || self.tester.nodes.get() {
            return;
        }
        // the stream has no sticks: they stay where the last look (or the hidden rig) put them
        let last = *self.tester.last.borrow();
        let mut v = sample_of_held(&overlay::held_set(down, lt, rt));
        (v.lx, v.ly, v.rx, v.ry) = (last.lx, last.ly, last.rx, last.ry);
        self.tester_put(&v);
    }

    /// The hidden rig moves a stick of the tester by hand (the steps `stick` and `spin` of lib.rs).
    pub(crate) fn step_stick(self: &Rc<Live>, stick: lco_services::calib::Stick, x: f32, y: f32) {
        let mut v = *self.tester.last.borrow();
        match stick {
            lco_services::calib::Stick::Left => (v.lx, v.ly) = (x, y),
            lco_services::calib::Stick::Right => (v.rx, v.ry) = (x, y),
        }
        self.tester_put(&v);
    }

    fn tester_put(self: &Rc<Live>, v: &Sample) {
        *self.tester.last.borrow_mut() = *v;
        self.soft("buttons", n(f64::from(v.buttons)));
        for (k, x) in [
            ("lx", v.lx),
            ("ly", v.ly),
            ("rx", v.rx),
            ("ry", v.ry),
            ("lt", v.lt),
            ("rt", v.rt),
        ] {
            self.soft(k, n(f64::from(x)));
        }
        // 1.21: how far each stick is pushed
        self.soft(
            "l-mag",
            n(f64::from(lco_core::ui_words::stick_magnitude(v.lx, v.ly))),
        );
        self.soft(
            "r-mag",
            n(f64::from(lco_core::ui_words::stick_magnitude(v.rx, v.ry))),
        );
        // 1.26: the calibration wizard measures the stick it is about
        self.calib_feed(v);
    }

    /// Makes the pads match the calibration now (the wizard's steps cannot wait for the debounce).
    pub(super) fn tester_flush_now(&self) {
        self.tester.debounce.borrow_mut().touch(Instant::now());
        self.tester_flush();
    }

    /// Makes the pads match the calibration now, then `done` on the UI thread once they do (the calibration wizard
    /// measures the raw stick only from then). In a demo there is nothing to wait for.
    pub(super) fn tester_flush_then(&self, done: impl FnOnce(&Rc<Live>) + Send + 'static) {
        self.tester.timer.stop();
        let _ = self.tester.debounce.borrow_mut().take();
        let demo = self.trial || lco_desktop::fakes_required();
        if demo {
            post(done);
            return;
        }
        std::thread::spawn(move || {
            let p = pads::plumber(false);
            lco_desktop::layout_apply::reconcile_now(&*p);
            post(done);
        });
    }

    /// A calibration value changed (and was saved): the pads follow 400 ms after the last change.
    pub(super) fn zones_changed(self: &Rc<Live>) {
        self.tester.debounce.borrow_mut().touch(Instant::now());
        let me = Rc::downgrade(self);
        self.tester
            .timer
            .start(slint::TimerMode::SingleShot, RECONCILE_AFTER, move || {
                if let Some(h) = me.upgrade() {
                    h.tester_flush();
                }
            });
    }

    /// Makes the pads match the calibration now, when a change is waiting.
    fn tester_flush(&self) {
        self.tester.timer.stop();
        if !self.tester.debounce.borrow_mut().take() {
            return;
        }
        let demo = self.trial || lco_desktop::fakes_required();
        if demo {
            return;
        }
        std::thread::spawn(|| {
            let p = pads::plumber(false);
            lco_desktop::layout_apply::reconcile_now(&*p);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_desktop::inputplumber::{Fake, Pad, State};

    fn world() -> Fake {
        Fake::new(State {
            managing: true,
            pads: vec![Pad {
                path: "/p/1".into(),
                name: "Pad".into(),
                key: "k1".into(),
                on: true,
                ..Pad::default()
            }],
        })
    }

    #[test]
    fn the_feed_follows_the_page_and_the_pad() {
        assert_eq!(
            plan(Some("pad-test"), None, Some("k1")),
            Plan::Start("k1".into())
        );
        assert_eq!(plan(Some("pad-calib"), Some("k1"), Some("k1")), Plan::Keep);
        assert_eq!(plan(Some("pad-zones"), Some("k1"), Some("k1")), Plan::Keep);
        // another pad: a new feed
        assert_eq!(
            plan(Some("pad-test"), Some("k1"), Some("k2")),
            Plan::Start("k2".into())
        );
        // another page, no page, or a pad that is gone: it ends
        assert_eq!(plan(Some("pad-detail"), Some("k1"), Some("k1")), Plan::Stop);
        assert_eq!(plan(None, Some("k1"), Some("k1")), Plan::Stop);
        assert_eq!(plan(Some("pad-test"), Some("k1"), None), Plan::Stop);
    }

    #[test]
    fn the_calibration_waits_for_the_player_to_stop() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut d = Debounce::default();
        assert!(!d.ready(t0, RECONCILE_AFTER), "nothing changed");
        assert!(!d.take());
        d.touch(t0);
        assert!(!d.ready(t0 + ms(399), RECONCILE_AFTER));
        // another step moves the wait
        d.touch(t0 + ms(300));
        assert!(!d.ready(t0 + ms(600), RECONCILE_AFTER));
        assert!(d.ready(t0 + ms(700), RECONCILE_AFTER));
        // leaving the page takes it at once, and only once
        assert!(d.take());
        assert!(!d.take());
        assert!(!d.ready(t0 + ms(2000), RECONCILE_AFTER));
    }

    #[test]
    fn a_look_goes_out_on_a_change_and_as_a_heartbeat() {
        let t0 = Instant::now();
        let mut b = Beat::default();
        let still = (Some(Sample::default()), true);
        assert!(b.due(still, t0), "the first look");
        assert!(!b.due(still, t0 + Duration::from_millis(500)));
        let moved = (
            Some(Sample {
                lx: 0.5,
                ..Sample::default()
            }),
            true,
        );
        assert!(b.due(moved, t0 + Duration::from_millis(600)));
        assert!(!b.due(moved, t0 + Duration::from_millis(900)));
        assert!(
            b.due(moved, t0 + Duration::from_millis(1700)),
            "the heartbeat"
        );
        assert!(
            b.due((None, false), t0 + Duration::from_millis(1800)),
            "the nodes are gone"
        );
    }

    #[test]
    fn the_feed_ends_when_told_and_says_when_a_pad_has_no_nodes() {
        let f = world();
        let stop = AtomicBool::new(false);
        let mut seen = vec![];
        run_feed(
            &f,
            "k1",
            &stop,
            Duration::from_millis(1),
            &mut |s, nodes| {
                seen.push((s, nodes));
                stop.store(true, Ordering::Relaxed);
            },
        );
        // the Fake has no evdev nodes: no sample, and the page is told
        assert_eq!(seen, vec![(None, false)]);
        // a feed that is stopped before it starts says nothing
        let mut seen = 0;
        run_feed(&f, "k1", &stop, Duration::from_millis(1), &mut |_, _| {
            seen += 1
        });
        assert_eq!(seen, 0);
    }

    #[test]
    fn a_pad_whose_nodes_cannot_be_opened_says_no_nodes() {
        let f = Fake::new(State {
            managing: true,
            pads: vec![Pad {
                path: "/p/1".into(),
                name: "Pad".into(),
                key: "k1".into(),
                on: true,
                dev_nodes: vec!["/nonexistent/event99".into()],
                ..Pad::default()
            }],
        });
        let stop = AtomicBool::new(false);
        let mut seen = vec![];
        run_feed(
            &f,
            "k1",
            &stop,
            Duration::from_millis(1),
            &mut |s, nodes| {
                seen.push((s, nodes));
                stop.store(true, Ordering::Relaxed);
            },
        );
        assert_eq!(seen, vec![(None, false)]);
    }

    #[test]
    fn the_console_stream_fills_the_buttons_when_there_are_no_nodes() {
        let held: BTreeSet<_> = [
            PadButton::A,
            PadButton::Lb,
            PadButton::Ls,
            PadButton::Lt,
            PadButton::Back,
        ]
        .into_iter()
        .collect();
        let s = sample_of_held(&held);
        assert_eq!(
            s.buttons,
            pw::BIT_A | pw::BIT_LB | pw::BIT_L3 | pw::BIT_SELECT
        );
        assert_eq!((s.lt, s.rt, s.lx), (1.0, 0.0, 0.0));
        assert_eq!(sample_of_held(&BTreeSet::new()), Sample::default());
    }

    #[test]
    fn a_hold_of_b_leaves_the_test_and_a_press_does_not() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut h = Hold::default();
        assert_eq!(h.part(t0), None);
        // a press begins a hold (its Back came first, on the test); let go early, nothing is left
        h.back(true);
        assert!(h.set(true, true, at(0)));
        assert_eq!(h.part(at(0)), Some(0.0));
        let half = h.part(at(LEAVE_HOLD.as_millis() as u64 / 2)).unwrap();
        assert!((half - 0.5).abs() < 0.01, "{half}");
        assert!(!h.set(false, true, at(300)));
        assert_eq!(h.part(at(5000)), None);
        // held through: it reaches 1 and stays there
        h.back(true);
        assert!(h.set(true, true, at(6000)));
        assert_eq!(h.part(at(6000) + LEAVE_HOLD), Some(1.0));
        assert_eq!(h.part(at(9000) + LEAVE_HOLD), Some(1.0));
        // another button changing while B is held does not begin it again
        assert!(!h.set(true, true, at(6100)));
        assert!(h.part(at(6100)).is_some());
        // done: B is still down, the hold is not there until a new press
        h.end();
        assert!(!h.set(true, true, at(9500)));
        assert_eq!(h.part(at(9500)), None);
        assert!(!h.set(false, true, at(9600)));
        h.back(true);
        assert!(h.set(true, true, at(9700)));
    }

    #[test]
    fn b_down_before_the_test_or_away_from_it_begins_no_hold() {
        let t0 = Instant::now();
        let mut h = Hold::default();
        // down on another page, then the test opens with it still down
        h.back(false);
        assert!(!h.set(true, false, t0));
        assert!(!h.set(true, true, t0));
        assert_eq!(h.part(t0), None);
        // a hold on the test that the guide covered ends there
        assert!(!h.set(false, true, t0));
        h.back(true);
        assert!(h.set(true, true, t0));
        assert!(!h.set(true, false, t0));
        assert_eq!(h.part(t0), None);
    }

    #[test]
    fn a_b_that_closed_the_guide_over_the_test_begins_no_hold() {
        let t0 = Instant::now();
        let mut h = Hold::default();
        // the guide covered the test when B's Back came: Back closed it, and the held set that
        // follows finds the test in front, but this press was the guide's
        h.back(false);
        assert!(!h.set(true, true, t0));
        assert_eq!(h.part(t0), None);
        assert!(!h.set(true, true, t0 + LEAVE_HOLD));
        // let go: the next press is the test's again
        assert!(!h.set(false, true, t0 + LEAVE_HOLD));
        h.back(true);
        assert!(h.set(true, true, t0 + LEAVE_HOLD * 2));
        // a B with no Back of its own (one let go clears it) begins none either
        assert!(!h.set(false, true, t0 + LEAVE_HOLD * 3));
        assert!(!h.set(true, true, t0 + LEAVE_HOLD * 3));
    }

    #[test]
    fn the_test_keeps_its_buttons_but_the_guide_and_a_hold_of_b() {
        let src = include_str!("controller.rs");
        let gate = src
            .find("if self.test_owns_pad()")
            .expect("the test's gate");
        // after the focus gate and the attract's, before any button acts
        assert!(src.find("self.used(true);").unwrap() < gate);
        assert!(gate < src.find("PadEvent::Back => self.tap(Key::Escape)").unwrap());
        assert!(src[gate..].starts_with(
            "if self.test_owns_pad() && !matches!(e, PadEvent::Guide | PadEvent::NavRelease(_))"
        ));
        // the held set feeds the hold before the gate (B is East, as the pad's Back)
        let held = src.find("self.tester_hold(down.contains(&lco_input::source::Btn::East))");
        assert!(held.is_some_and(|i| i < gate));
    }

    /// 1.26: the calibration wizard's gate stands after the test's, lets the Guide and a stick's release through (a nav
    /// repeat must end), and the D-pad reaches it by the held set before any gate.
    #[test]
    fn the_calibration_takes_a_and_b_and_the_d_pad_but_the_guide_and_a_release() {
        let src = include_str!("controller.rs");
        let test_gate = src.find("if self.test_owns_pad()").unwrap();
        let gate = src
            .find("if self.calib_owns_pad()")
            .expect("the calibration's gate");
        assert!(test_gate < gate);
        assert!(gate < src.find("PadEvent::Back => self.tap(Key::Escape)").unwrap());
        assert!(src[gate..].starts_with(
            "if self.calib_owns_pad() && !matches!(e, PadEvent::Guide | PadEvent::NavRelease(_))"
        ));
        let dpad = src.find("self.calib_buttons(down);").unwrap();
        assert!(dpad < src.find("self.used(true);").unwrap());
    }

    #[test]
    fn a_running_feed_is_visible_to_the_tests_of_the_host() {
        let h = Host::default();
        assert!(!h.running());
    }
}
