//! The controllers that are really there and their batteries (`lco_desktop::pad_battery`): the thread that watches
//! them, `Input.pad-battery*` and `Input.pad-model` for the one in use, the numbers of the lists, and the notices when one comes, goes or
//! runs low. In front the console says it itself; over a game the overlay does.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::notices::Comes;
use lco_core::notices::{Charge, Told};
use lco_desktop::inputplumber::Saved;
use lco_desktop::pad_battery::{
    self, Battery, Said, Scanner, Tracker, pad_in_use, say, use_given_names, was_turned_off,
};
use std::collections::VecDeque;

/// How often the watcher wakes: it reads the names of the input nodes, and the rest when they changed.
const LOOK: Duration = Duration::from_secs(1);
/// The time between two notices: one takes the place of the other on the screen.
const APART: Duration = Duration::from_millis(2600);
/// How long a notice stands over a game.
const NOTICE_MS: u32 = 5000;

/// The four members a battery has in the API, for "pad-" in `Input` and for `PadItem` and `GuideRow`.
pub(super) fn fields(battery: Option<Battery>) -> [(&'static str, Value); 4] {
    [
        (
            "battery",
            n(battery.map_or(-1.0, |b| f64::from(b.number()))),
        ),
        (
            "battery-bars",
            n(battery.map_or(-1.0, |b| f64::from(b.bars()))),
        ),
        (
            "battery-text",
            s(&battery.map(|b| b.short()).unwrap_or_default()),
        ),
        ("charging", b(battery.is_some_and(|b| b.charging))),
    ]
}

/// The toast's kind: "pad" has the controller's sign, a low battery is a warning.
fn kind(said: &Said) -> &'static str {
    if said.warn { "warn" } else { "pad" }
}

impl Live {
    /// Shows what is known and starts the watcher, once per process (a theme reload comes through here again). Tests
    /// and demos have no watcher: what `LCO_FAKE_PAD_BATTERY` says is shown.
    pub(super) fn batteries_start(&self) {
        if self.trial || lco_desktop::fakes_required() {
            if !pad_battery::now().is_empty() {
                self.batteries_put();
            }
            return;
        }
        self.batteries_put();
        static WATCH: std::sync::Once = std::sync::Once::new();
        WATCH.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("lco-pad-battery".into())
                .spawn(watch);
        });
    }

    /// `Input.pad-battery`, its words and `Input.pad-model`: the pad that last had input; before any had, the first one
    /// that is known. The overlay is told which one it is.
    pub(super) fn batteries_put(&self) {
        let now = pad_battery::now();
        let last = self.pads.last_pad().map(|p| p.key);
        let battery = pad_in_use(&now, last.as_deref()).and_then(|p| p.battery);
        self.pad_show(battery, &self.pad_model_in_use());
        if !self.trial && !lco_desktop::fakes_required() {
            pad_battery::set_last(last);
        }
    }

    /// The pad `node` (its path or key) had input, another one than before: what shows the pad in use follows.
    pub(super) fn pad_used(&self, node: Option<String>) {
        self.pads.set_last(node);
        self.batteries_put();
        self.form_pad_put();
    }

    /// Which controller a picture of the one in use shows (`Input.pad-model`): "" when none is there.
    pub(super) fn pad_model_in_use(&self) -> String {
        if let Some(p) = self.pads.last_pad() {
            return p.model().to_owned();
        }
        if let Some(p) = pad_in_use(&pad_battery::now(), None) {
            return p.model.clone();
        }
        let env = self.pads.env.borrow();
        env.as_ref()
            .and_then(|e| e.pads.iter().find(|p| !p.empty))
            .map_or("", |p| p.model())
            .to_owned()
    }

    /// The pad in use: its battery and its picture (test runs give them by hand: the step "pad").
    pub(crate) fn pad_show(&self, battery: Option<Battery>, model: &str) {
        let [number, bars, text, charging] = fields(battery);
        self.put("Input", "pad-battery", number.1);
        self.put("Input", "pad-battery-bars", bars.1);
        self.put("Input", "pad-battery-text", text.1);
        self.put("Input", "pad-charging", charging.1);
        self.put("Input", "pad-model", s(model));
    }

    /// A pad came or went, or a battery changed: everything that shows one is written again.
    fn batteries_seen(self: &Rc<Live>) {
        self.batteries_put();
        self.pads_batteries();
        self.order_profiles_changed();
    }

    /// A step of the picture walk: made-up batteries for the demo pads (`pad_battery::ENV_FAKE` has the form).
    pub(crate) fn step_batteries(self: &Rc<Live>, list: &str) {
        pad_battery::set_fake(list.trim());
        self.batteries_seen();
    }

    /// A step of the picture walk: a notice as the watcher gives it. "85|Pad A connected": of a pad with that much in its battery,
    /// "+|…": of one that charges.
    pub(crate) fn step_pad_said(self: &Rc<Live>, text: &str, warn: bool) {
        let (charge, text) = text.split_once('|').unwrap_or(("", text));
        let battery = match charge.trim() {
            "+" => Some(Battery {
                percent: None,
                level: None,
                charging: true,
            }),
            c => c.parse().ok().map(Battery::at),
        };
        self.pad_said(Said {
            text: text.trim().to_owned(),
            warn,
            battery,
        });
    }

    /// A notice of the watcher: a toast of the console when it is in front, over a game one of the overlay. With
    /// neither the console has it (it may stand on another screen).
    pub(super) fn pad_said(self: &Rc<Live>, said: Said) {
        // 1.49: a theme with a list of notices has them wait for each other
        if self.notices_on() {
            let t = Told {
                charge: said.battery.map(|b| Charge {
                    bars: b.bars(),
                    charging: b.charging,
                }),
                ..Told::of(kind(&said), "Controller", &said.text)
            };
            let how = match said.warn {
                true => Comes::Urgent,
                false => Comes::Passing,
            };
            self.notice_came(t, how);
            return;
        }
        if !self.focused.get()
            && self.notice_any(&lco_core::guide::Notice::new(
                &said.text,
                "",
                kind(&said),
                NOTICE_MS,
            ))
        {
            return;
        }
        // the toast with an Undo on it is not taken away for this: it goes by itself in some seconds
        if self.org_undo.borrow().is_some() {
            let me = Rc::downgrade(self);
            Timer::single_shot(LOOK, move || {
                if let Some(h) = me.upgrade() {
                    h.pad_said(said);
                }
            });
            return;
        }
        self.toast_as(&said.text, kind(&said));
    }
}

/// The watcher. It only reads; everything goes to the UI thread and to the file the overlay reads.
fn watch() {
    let t0 = Instant::now();
    let mut scanner = Scanner::default();
    let mut tracker = Tracker::default();
    let mut seen = None;
    let mut waiting: VecDeque<Said> = VecDeque::new();
    let mut last: Option<Instant> = None;
    let mut slept = pad_battery::slept();
    loop {
        let now = t0.elapsed();
        let s = pad_battery::slept();
        if s > slept + LOOK {
            tracker.woke(now);
        }
        slept = s;
        if let Some(mut l) = scanner.look(now) {
            use_given_names(&mut l, &Saved::load());
            if seen.as_ref() != Some(&l) {
                pad_battery::publish(&l);
                seen = Some(l);
                post(|h| h.batteries_seen());
            }
        }
        let l = seen.as_deref().unwrap_or_default();
        waiting.extend(say(&tracker.observe(l, now, &was_turned_off)));
        if last.is_none_or(|t| t.elapsed() >= APART)
            && let Some(said) = waiting.pop_front()
        {
            last = Some(Instant::now());
            tracing::info!("pads: {}", said.text);
            post(move |h| h.pad_said(said));
        }
        std::thread::sleep(LOOK);
    }
}

#[cfg(test)]
#[path = "batteries_tests.rs"]
mod tests;
