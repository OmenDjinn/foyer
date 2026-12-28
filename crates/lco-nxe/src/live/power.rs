//! The Power menu: sleep, restart and shut down the computer, and quit the console. SPDX-License-Identifier: GPL-3.0-only
use super::*;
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

fn id_of(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Sleep => "power.sleep",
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

impl Live {
    /// The backend, made once on a worker; tests and the sandbox get a fake that only writes it down.
    fn power_backend(&self) -> Arc<OnceLock<Arc<dyn PowerBackend>>> {
        self.power.backend.clone()
    }
    /// The menu, and what the computer allows of it, asked on a worker. Log out is not offered (the user's choice,
    /// 2026-12-24); its id still works with `Actions.invoke`.
    pub(super) fn power_rows(&self) {
        let avail = self.power.avail.borrow().clone();
        let mut l: Vec<Value> = PowerAction::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, a)| *a != PowerAction::LogOut)
            .filter(|(i, _)| avail.get(*i).is_none_or(|a| *a != Avail::Na))
            .map(|(i, a)| {
                let on = avail.get(i).is_none_or(|a| a.usable());
                self.made(
                    "action",
                    &[
                        ("id", s(id_of(a))),
                        ("label", s(a.label())),
                        ("icon", s("power")),
                        ("group", s("power")),
                        ("enabled", b(on)),
                    ],
                )
            })
            .collect();
        // 1.9: the row that ends the console carries the flag the guide reads (not its id or place)
        l.push(self.made(
            "action",
            &[
                ("id", s("power.quit")),
                ("label", s("Quit the console")),
                ("icon", s("power")),
                ("group", s("main")),
                ("enabled", b(true)),
                ("quit", b(true)),
            ],
        ));
        self.put("Actions", "power", rows(l));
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
                post(move |h| {
                    *h.power.avail.borrow_mut() = avail;
                    h.power_rows();
                });
            })
            .map_err(|e| tracing::warn!("power: {e}"))
            .ok();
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
        let Some(p) = self.power_backend().get().cloned() else {
            self.toast("Power is not ready yet. Try again in a moment.");
            return;
        };
        if self.trial {
            tracing::info!("power: {} was asked for", a.label());
        }
        std::thread::spawn(move || {
            let r = p.perform(a);
            post(move |h| match r {
                Ok(()) => {}
                Err(PowerError::NoAnswer) => h.toast("Waiting for permission…"),
                Err(PowerError::Blocked) => {
                    h.toast(&format!("{}: an app is blocking it.", a.label()))
                }
                Err(e) => h.toast(&format!("{} did not work: {e}", a.label())),
            });
        });
    }
}

#[cfg(test)]
#[path = "power_tests.rs"]
mod tests;
