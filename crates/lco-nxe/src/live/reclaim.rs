//! Steam's memory while a game runs: the host side of `lco_core::steam_reclaim`. The first game seen running arms
//! a schedule (half a minute in, five minutes in, then every ten minutes); the 1 s tick starts a pass on a worker
//! thread when one is due and the setting is on; the last game leaving disarms it and stops a pass on its way.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::steam_reclaim as sr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub(super) struct Reclaim {
    /// since when a game runs (none: no game)
    since: Cell<Option<Instant>>,
    /// passes started in this run of the game
    passes: Cell<u32>,
    /// a pass is on its thread
    busy: Arc<AtomicBool>,
    /// the pass on its thread stops before its next chunk
    stop: Arc<AtomicBool>,
    /// what the last pass did, in plain words, for the settings page
    pub(super) last: RefCell<String>,
}

impl Live {
    /// The games that run changed (from `games_changed`): the first game arms the schedule, the last one leaving
    /// disarms it and stops a pass on its way. Apps (YouTube and the like) count for nothing.
    pub(super) fn reclaim_after(&self) {
        let any = self
            .running
            .borrow()
            .iter()
            .any(|g| g.is_running() && !g.is_app());
        let r = &self.reclaim;
        match (any, r.since.get()) {
            (true, None) => {
                r.since.set(Some(Instant::now()));
                r.passes.set(0);
                r.stop.store(false, Ordering::Relaxed);
            }
            (false, Some(_)) => {
                r.since.set(None);
                r.passes.set(0);
                r.stop.store(true, Ordering::Relaxed);
            }
            _ => {}
        }
    }

    /// Once a second (from `watch`): a pass on a worker thread when one is due and the setting is on. Never in a
    /// trial (the picture net would write to the user's Steam).
    pub(super) fn reclaim_tick(self: &Rc<Live>) {
        if self.trial || !self.shared.steam_reclaim() {
            return;
        }
        let r = &self.reclaim;
        let Some(since) = r.since.get() else { return };
        if r.busy.load(Ordering::Relaxed) || since.elapsed() < sr::due(r.passes.get()) {
            return;
        }
        r.passes.set(sr::caught_up(r.passes.get(), since.elapsed()));
        r.stop.store(false, Ordering::Relaxed);
        // every process the tracker knows of the running games: none of them may share the client's cgroup
        let pids: Vec<u32> = self
            .running
            .borrow()
            .iter()
            .flat_map(|g| {
                g.pids
                    .iter()
                    .copied()
                    .chain(g.window_pids.iter().filter_map(|p| u32::try_from(*p).ok()))
                    .collect::<Vec<_>>()
            })
            .collect();
        r.busy.store(true, Ordering::Relaxed);
        let (busy, stop) = (r.busy.clone(), r.stop.clone());
        let spawned = std::thread::Builder::new()
            .name("lco-steam-reclaim".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    sr::pass_here(&pids, &stop)
                }));
                busy.store(false, Ordering::Relaxed);
                let line = match r {
                    Ok(Ok(o)) => {
                        tracing::info!("steam memory: {}", o.line());
                        Some(o.plain())
                    }
                    Ok(Err(sr::Skip::TooLittle(n))) => {
                        tracing::info!(
                            "steam memory: only {} MB anonymous, nothing to move",
                            n >> 20
                        );
                        None
                    }
                    Ok(Err(e)) => {
                        tracing::info!("steam memory: no pass: {e}");
                        None
                    }
                    Err(_) => {
                        tracing::error!("steam memory: the pass panicked");
                        None
                    }
                };
                if let Some(line) = line {
                    post(move |h| {
                        *h.reclaim.last.borrow_mut() = line;
                    });
                }
            });
        if spawned.is_err() {
            r.busy.store(false, Ordering::Relaxed);
            tracing::warn!("steam memory: no thread for the pass");
        }
    }

    /// The Settings row "Steam's memory while you play": Off (0) or On (1).
    pub(super) fn reclaim_choose(self: &Rc<Live>, i: usize) {
        if !self.shared.set_steam_reclaim(i == 1) {
            self.toast("It could not be saved.");
            return;
        }
        if i == 0 {
            // a pass on its way stops before its next chunk
            self.reclaim.stop.store(true, Ordering::Relaxed);
        }
    }

    /// The row of the Overlay options page.
    pub(super) fn reclaim_row(&self) -> Value {
        let on = self.shared.steam_reclaim();
        let c = vec![
            ("off".to_string(), "Off".to_string()),
            ("on".to_string(), "On".to_string()),
        ];
        let at = usize::from(on);
        let mut help = String::from(
            "While a game runs, Steam's idle memory (about a gigabyte) is moved out of RAM and kept compressed \
             on the side, half a minute in and again now and then. Steam takes it back as it needs it.",
        );
        let last = self.reclaim.last.borrow();
        if !last.is_empty() {
            help.push_str(&format!(" Last time: {}.", last.trim_end_matches('.')));
        }
        self.row(
            "steam-memory",
            "choice",
            "Steam's memory while you play",
            &[
                ("choices", self.choices(&c)),
                ("selected", n(at as f64)),
                ("text", s(&c[at].1)),
                ("help", s(&help)),
            ],
        )
    }
}

#[cfg(test)]
#[path = "reclaim_tests.rs"]
mod tests;
