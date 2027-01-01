//! The controller: its buttons are keys, and what comes of the console gaining or losing focus.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// The key a direction of the pad is.
fn dir_key(d: Dir) -> Key {
    match d {
        Dir::Up => Key::UpArrow,
        Dir::Down => Key::DownArrow,
        Dir::Left => Key::LeftArrow,
        Dir::Right => Key::RightArrow,
    }
}

impl Live {
    fn nav_press(self: &Rc<Live>, d: Dir) {
        self.repeat.borrow_mut().press(d, Instant::now());
        self.key(dir_key(d), "press");
        self.arm();
    }

    fn nav_release(self: &Rc<Live>, d: Dir) {
        self.repeat.borrow_mut().release(d);
        self.key(dir_key(d), "release");
        self.arm();
    }

    fn pads_connected(&self, count: usize) {
        self.connected_pads.set(count);
        self.put("Input", "pad-connected", b(count > 0));
    }

    // ---- the controller: its buttons are keys
    pub fn pad_event(self: &Rc<Live>, e: PadEvent) {
        if matches!(e, PadEvent::Back) {
            // seen before B acts (it may close the guide over the controller test): only a B
            // pressed with the test in front may be held to leave it (`tester_hold`)
            self.tester_back();
        }
        match &e {
            PadEvent::PadAdded { family, .. } => {
                self.put_pad_family(*family == lco_input::GlyphFamily::PlayStation);
                self.pads_family_refresh();
                // the public `Pads.items` follows the plug, the 3 s throttle set aside
                self.pads_refresh_now();
                self.pads_connected(self.connected_pads.get() + 1);
                return;
            }
            PadEvent::PadRemoved => {
                // a pad that went with a button down no longer holds it
                layout_apply::set_pad_down(&[]);
                self.chords.borrow_mut().reset();
                self.chord_timer.stop();
                self.pads_family_refresh();
                self.pads_refresh_now();
                self.pads_connected(self.connected_pads.get().saturating_sub(1));
                self.repeat.borrow_mut().clear();
                self.menu_nav.borrow_mut().reset();
                return;
            }
            PadEvent::Held { .. } => return,
            PadEvent::Buttons { down, lt, rt } => {
                self.tester_buttons(down, *lt, *rt);
                self.tester_hold(down.contains(&lco_input::source::Btn::East));
                // 1.26: the D-pad moves the calibration wizard (its stick is under test, so NavPress is not trusted)
                self.calib_buttons(down);
                self.buttons_held(down, *lt, *rt);
                return;
            }
            PadEvent::RightStick { x, y } => {
                if !self.focused.get() {
                    // the browser app may be in front: the stick scrolls its page
                    self.web_stick(*x, *y);
                } else {
                    self.web_stick(0.0, 0.0);
                    if !self.attract_pad(&e) {
                        // 1.39: in a small menu it is a direction pad, like the left one
                        let (x, y) = if self.small_menu_open() {
                            self.menu_stick(*x, *y);
                            (0.0, 0.0)
                        } else {
                            self.menu_stick_up();
                            (*x, *y)
                        };
                        self.put("Input", "right-stick-x", n(x as f64));
                        self.put("Input", "right-stick-y", n(y as f64));
                    }
                }
                return;
            }
            _ => {}
        }
        if !self.focused.get() {
            if let PadEvent::NavRelease(_) = e {
                self.repeat.borrow_mut().clear();
            }
            return;
        }
        if self.attract_pad(&e) {
            if matches!(e, PadEvent::Guide) && self.chords_on() {
                self.chords.borrow_mut().woke_by_guide();
            }
            return;
        }
        self.used(true);
        // the controller test: every button is there to be tried (its lamp lights), none moves the
        // console; B held leaves it (`tester_hold`), the Guide button still opens the guide
        if self.test_owns_pad() && !matches!(e, PadEvent::Guide | PadEvent::NavRelease(_)) {
            return;
        }
        // 1.26: the stick calibration: A and B go to its step, the D-pad came by the held set (`calib_buttons`), and the
        // stick under test moves nothing; the Guide button still opens the guide, and a release ends a nav repeat
        if self.calib_owns_pad() && !matches!(e, PadEvent::Guide | PadEvent::NavRelease(_)) {
            match e {
                PadEvent::Accept => {
                    self.pressed();
                    self.down("a");
                    self.calib_key("activate");
                }
                PadEvent::Back => self.calib_key("back"),
                _ => {}
            }
            return;
        }
        match e {
            PadEvent::NavPress(d) => self.nav_press(d),
            PadEvent::NavRelease(d) => self.nav_release(d),
            PadEvent::Accept => {
                self.pressed();
                self.down("a");
                self.tap(Key::Return);
            }
            PadEvent::Back => self.tap(Key::Escape),
            PadEvent::PageUp => self.tap(Key::PageUp),
            PadEvent::PageDown => self.tap(Key::PageDown),
            PadEvent::Secondary => {
                self.pressed();
                self.tap(Key::F2)
            }
            PadEvent::Search => self.tap(Key::F3),
            PadEvent::Start => self.tap(Key::Menu),
            PadEvent::Select => self.tap(Key::F4),
            PadEvent::TriggerLeft => {
                self.down("lt");
                self.tap(Key::Home)
            }
            PadEvent::TriggerRight => {
                self.down("rt");
                self.tap(Key::End)
            }
            PadEvent::LeftStickClick => self.tap(Key::F7),
            PadEvent::RightStickClick => self.tap(Key::F8),
            // with the chords on, Guide is judged when it is let go (`chords_step`)
            PadEvent::Guide if !self.chords_on() => self.guide(),
            _ => {}
        }
    }
    /// The right stick while a small menu of the guide is open (1.39): the direction keys, held and let go like the left
    /// stick's.
    fn menu_stick(self: &Rc<Live>, x: f32, y: f32) {
        let events = self.menu_nav.borrow_mut().update(x, y);
        for e in events {
            match e {
                PadEvent::NavPress(d) => {
                    self.used(true);
                    self.nav_press(d);
                }
                PadEvent::NavRelease(d) => self.nav_release(d),
                _ => {}
            }
        }
    }

    /// The menu closed: a stick that is still pushed over repeats nothing any more. (The key goes up with the next word from
    /// the stick, `menu_stick_up`: this runs inside a key press of the window.)
    pub(super) fn menu_stick_rest(&self) {
        let held = self.menu_nav.borrow().held();
        if let Some(d) = held {
            self.repeat.borrow_mut().release(d);
        }
    }

    /// The right stick moves with no menu open: the direction it still held there is let go.
    fn menu_stick_up(self: &Rc<Live>) {
        let held = self.menu_nav.borrow().held();
        if let Some(d) = held {
            self.menu_nav.borrow_mut().reset();
            self.nav_release(d);
        }
    }

    /// the Guide button, or F1: opens the guide, and closes it
    pub fn guide(self: &Rc<Live>) {
        if self.top().route == "splash" {
            return;
        }
        // 1.60: a message stands there: its chat
        if self.notice_followed() {
            return;
        }
        if self.layers.borrow().is_empty() {
            self.open_layer("main-menu", "");
        } else {
            self.sound("close");
            self.close_layers();
        }
    }
    pub fn used(&self, pad: bool) {
        self.last_input.set(Instant::now());
        if self.pad.get() != pad {
            self.pad.set(pad);
            self.put(
                "Input",
                "last-device",
                s(if pad { "pad" } else { "keyboard" }),
            );
        }
        if self.get("Motion", "idle") == b(true) {
            self.put("Motion", "idle", b(false));
            self.gates();
        }
    }
    /// a press that the user made himself (an avatar is only taken after one)
    pub fn pressed(&self) {
        if let Some(v) = self.avatar.get() {
            v.press();
        }
    }
    fn down(self: &Rc<Live>, what: &str) {
        self.put("Input", "down", s(what));
        let me = Rc::downgrade(self);
        let t = Timer::default();
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(140),
            move || {
                if let Some(h) = me.upgrade() {
                    h.put("Input", "down", s(""));
                }
            },
        );
        *self.down_timer.borrow_mut() = Some(t);
    }
    fn tap(self: &Rc<Live>, k: Key) {
        self.key(k, "press");
        self.key(k, "release");
        self.poll();
    }
    fn key(&self, k: Key, what: &str) {
        let Some(c) = self.c() else { return };
        let t: SharedString = k.into();
        let e = match what {
            "press" => WindowEvent::KeyPressed { text: t },
            "repeat" => WindowEvent::KeyPressRepeated { text: t },
            _ => WindowEvent::KeyReleased { text: t },
        };
        let _ = c.window().dispatch_event_with_result(e);
    }
    fn arm(self: &Rc<Live>) {
        let Some(at) = self.repeat.borrow().next_deadline() else {
            self.repeat_timer.stop();
            return;
        };
        let me = Rc::downgrade(self);
        self.repeat_timer.start(
            TimerMode::SingleShot,
            at.saturating_duration_since(Instant::now()),
            move || {
                if let Some(h) = me.upgrade() {
                    let due = h.repeat.borrow_mut().poll(Instant::now());
                    for d in due {
                        h.key(dir_key(d), "repeat");
                    }
                    h.arm();
                }
            },
        );
    }
    pub fn focus_changed(self: &Rc<Live>, on: bool) {
        if self.focused.replace(on) == on {
            return;
        }
        tracing::info!("console focus: {on}");
        self.memory_log_focus(on);
        if on {
            self.memory_back();
        }
        self.audio.send(Cmd::Active(on));
        self.layout_focus(on);
        self.repeat.borrow_mut().clear();
        self.menu_nav.borrow_mut().reset();
        self.repeat_timer.stop();
        if on {
            self.last_input.set(Instant::now());
            // the in-game overlay may have saved a capture meanwhile
            self.gallery_refresh();
            // and the user may have been in the folder of their intros
            self.intro_again();
        }
        if !on {
            self.attract_end();
            self.captures_unfocused();
            self.gallery_unfocused();
            let overlay = self.shared.overlay_on();
            self.shared.reload();
            if self.shared.overlay_on() != overlay {
                self.overlay_changed();
            }
        }
        self.overlay_focus();
        self.friends_focus();
        self.arrival_focus(on);
        let is_asked = self.halt.asked.get();
        if on {
            self.halt.asked.set(false);
        }
        self.halt_sync();
        self.start_page_look();
        self.comes_back_focus(on, is_asked);
        self.put("Motion", "idle", b(!on));
        self.gates();
        self.film_look();
        if on && let Some(v) = self.avatar.get() {
            v.with(|x, _| x.look_into_folder());
        }
        if let Some(t) = self.tracker.borrow().as_ref() {
            t.poke();
        }
    }
}
