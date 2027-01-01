//! The Power menu: sleep, restart and shut down the computer, and quit the console. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide_menu::sign;
use lco_desktop::power::{Avail, FakePower, PowerAction, PowerBackend, PowerError};
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(super) struct Power {
    /// made on a worker: the real one asks the bus, which takes its time
    backend: Arc<OnceLock<Arc<dyn PowerBackend>>>,
    /// what the computer allows, in the order of `PowerAction::ALL`
    avail: RefCell<Vec<Avail>>,
    /// what the open question is about
    asked: RefCell<Option<PowerAction>>,
}

/// The row that ends the console.
const QUIT: &str = "power.quit";

/// How long a notice over a game stands.
const SAID_MS: u32 = 5000;

fn id_of(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Sleep => lco_core::guide_menu::SLEEP,
        PowerAction::Restart => "power.restart",
        PowerAction::ShutDown => "power.shutdown",
        PowerAction::LogOut => "power.logout",
    }
}

fn action_of(id: &str) -> Option<PowerAction> {
    PowerAction::ALL.into_iter().find(|a| id_of(*a) == id)
}

/// What is asked before it is done: the title, what happens, and the button.
fn question(a: PowerAction) -> Option<(&'static str, &'static str, &'static str)> {
    match a {
        PowerAction::Sleep => None,
        PowerAction::Restart => Some((
            "Restart the computer?",
            "Games that are open are closed, and what is not saved in them is lost.",
            "Restart",
        )),
        PowerAction::ShutDown => Some((
            "Shut down the computer?",
            "Games that are open are closed, and what is not saved in them is lost.",
            "Shut down",
        )),
        PowerAction::LogOut => Some((
            "Log out?",
            "Your session ends: the console and the games that are open are closed.",
            "Log out",
        )),
    }
}

/// The notice for an answer of the computer; none when it did it.
fn said(a: PowerAction, r: Result<(), PowerError>) -> Option<String> {
    let what = a.label();
    Some(match r {
        Ok(()) => return None,
        Err(PowerError::NoAnswer) => "Waiting for permission…".to_string(),
        Err(PowerError::Blocked) => format!("{what}: an app is blocking it."),
        Err(e) => format!("{what} did not work: {e}"),
    })
}

impl Live {
    /// The backend, made once on a worker; tests and the sandbox get a fake that only writes it down.
    fn power_backend(&self) -> Arc<OnceLock<Arc<dyn PowerBackend>>> {
        self.power.backend.clone()
    }
    /// The menu, and what the computer allows of it, asked on a worker. Log out is not offered (the user's choice,
    /// 2026-12-24); its id still works with `Actions.invoke`.
    pub(super) fn power_rows(&self) {
        let mut l: Vec<Value> = self
            .power_offers()
            .into_iter()
            .map(|(a, on)| {
                self.made(
                    "action",
                    &[
                        ("id", s(id_of(a))),
                        ("label", s(a.label())),
                        ("icon", s("power")),
                        ("group", s("power")),
                        ("enabled", b(on)),
                        ("sign", s(sign(id_of(a)))),
                    ],
                )
            })
            .collect();
        // 1.9: the row that ends the console carries the flag the guide reads (not its id or place)
        l.push(self.made(
            "action",
            &[
                ("id", s(QUIT)),
                ("label", s("Quit")),
                ("icon", s("power")),
                ("group", s("main")),
                ("enabled", b(true)),
                ("quit", b(true)),
                ("sign", s(sign(QUIT))),
            ],
        ));
        self.put("Actions", "power", rows(l));
    }
    /// What is offered of it, and whether it can be done now.
    fn power_offers(&self) -> Vec<(PowerAction, bool)> {
        let avail = self.power.avail.borrow();
        PowerAction::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, a)| *a != PowerAction::LogOut)
            .filter(|(i, _)| avail.get(*i).is_none_or(|a| *a != Avail::Na))
            .map(|(i, a)| (a, avail.get(i).is_none_or(|a| a.usable())))
            .collect()
    }

    /// The same for the guide over a game (1.53).
    pub(super) fn power_told(&self) -> Vec<lco_core::guide::SnapRow> {
        let row = |(a, enabled): (PowerAction, bool)| lco_core::guide::SnapRow {
            id: id_of(a).into(),
            label: a.label().into(),
            enabled,
            hint: String::new(),
        };
        self.power_offers().into_iter().map(row).collect()
    }

    pub(super) fn power_start(&self) {
        self.power_rows();
        let cell = self.power_backend();
        let trial = self.trial;
        std::thread::Builder::new()
            .name("nxe-power".into())
            .spawn(move || {
                let p: Arc<dyn PowerBackend> = if trial {
                    Arc::new(FakePower::new())
                } else {
                    Arc::from(lco_desktop::power::select_backend())
                };
                let avail: Vec<Avail> = PowerAction::ALL
                    .into_iter()
                    .map(|a| p.available(a).unwrap_or(Avail::No))
                    .collect();
                let _ = cell.set(p);
                post(move |h| h.power_allows(avail));
            })
            .map_err(|e| tracing::warn!("power: {e}"))
            .ok();
    }
    /// The computer said what it allows, in the order of `PowerAction::ALL`.
    pub(super) fn power_allows(&self, avail: Vec<Avail>) {
        *self.power.avail.borrow_mut() = avail;
        self.power_rows();
    }
    /// An entry of the menu was pressed. False: it is not one of ours.
    pub(super) fn power_invoke(self: &Rc<Live>, id: &str) -> bool {
        let Some(a) = action_of(id) else {
            return false;
        };
        match question(a) {
            Some((title, body, yes)) => {
                *self.power.asked.borrow_mut() = Some(a);
                self.ask("power", title, body, &[yes, "Cancel"]);
            }
            None => self.power_do(a),
        }
        true
    }
    /// The question was answered with yes.
    pub(super) fn power_yes(self: &Rc<Live>) {
        if let Some(a) = self.power.asked.borrow_mut().take() {
            self.power_do(a);
        }
    }
    pub(super) fn power_do(self: &Rc<Live>, a: PowerAction) {
        self.close_layers();
        self.power_run(a, false);
    }
    /// Sleep was pressed in the guide over a game (1.53): that guide stays up, so the game still stands when the computer is awake
    /// again, and nothing changes in the console behind it.
    pub(super) fn power_under_guide(self: &Rc<Live>, id: &str) {
        if action_of(id) == Some(PowerAction::Sleep) {
            self.power_run(PowerAction::Sleep, true);
        }
    }
    /// What went wrong is said where it was asked for: `over_game`, over that game.
    fn power_run(self: &Rc<Live>, a: PowerAction, over_game: bool) {
        let say = move |h: &Rc<Live>, t: &str| {
            let n = || lco_core::guide::Notice::new(t, "", "info", SAID_MS);
            if !(over_game && h.notice_any(&n())) {
                h.toast(t);
            }
        };
        let Some(p) = self.power_backend().get().cloned() else {
            say(self, "Power is not ready yet. Try again in a moment.");
            return;
        };
        tracing::info!("power: {} was asked for", a.label());
        std::thread::spawn(move || {
            if let Some(t) = said(a, p.perform(a)) {
                post(move |h| say(h, &t));
            }
        });
    }
}

#[cfg(test)]
#[path = "power_tests.rs"]
mod tests;
