//! Wireless pads that turn off: after the idle time the settings say, and when the console ends. The thread
//! beside the layout worker looks at every managed pad's virtual gamepad (`PadWatch`), feeds the clock
//! (`IdleMonitor`) and turns off what is idle (`Plumber::power_off`: the pad's own off command, then the link). The pure parts are tested; the thread is the glue.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_desktop::inputplumber::{self, Pad, Saved};
use lco_desktop::layout_apply::Active;
use lco_desktop::pad_watch::{IdleMonitor, PadWatch, Update, World};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

/// How long the console gives the pads at its end, for the neutral profile and the turning off together.
pub(super) const EXIT_BUDGET: Duration = Duration::from_secs(2);

/// How often the loop takes its full look at the controllers.
const LOOK: Duration = Duration::from_secs(3);
/// The same while a game runs: a full look is many round trips inside InputPlumber, and in a game nobody is turned
/// off for being idle. What InputPlumber reports is still looked at at once.
const LOOK_IN_GAME: Duration = Duration::from_secs(30);
/// After such a report the short rhythm holds this long: the nodes of a new gamepad can come after the report,
/// and InputPlumber says nothing when they do.
const SETTLING: Duration = Duration::from_secs(10);

/// The time between two full looks. `unsure`: the last one may not have seen all there is.
fn look_every(game_running: bool, unsure: bool) -> Duration {
    if game_running && !unsure {
        LOOK_IN_GAME
    } else {
        LOOK
    }
}

/// Whether a controller has a virtual gamepad that is not open to read: it died, or it could not be opened yet.
fn unread(pads: &[Pad], open: impl Fn(&str) -> bool) -> bool {
    pads.iter()
        .any(|p| p.on && !p.dev_nodes.is_empty() && !open(&p.key))
}

/// The guide (a layer of the console) is open: the player is at the pad.
static GUIDE_OPEN: AtomicBool = AtomicBool::new(false);

pub(super) fn set_guide_open(open: bool) {
    GUIDE_OPEN.store(open, Ordering::Relaxed);
}

/// What the idle clock knows of the world now: a game runs, or the guide or the overlay is open.
pub(super) fn world(a: &Active, guide_open: bool) -> World {
    World {
        game_running: a.game.is_some(),
        guide_open: guide_open || a.overlay_open,
    }
}

/// How long the exit waits for a pad to drop the link after its off command: half the budget goes to the
/// wait, the rest to BlueZ's Disconnect for a pad that ignored the command.
pub(super) const EXIT_WAIT: Duration = Duration::from_millis(500);

/// The idle time of the settings (`None`: never).
pub(super) fn timeout_of(s: &Saved) -> Option<Duration> {
    // a value the row does not offer counts as the nearest one it does (what the row shows)
    let m = pads::idle_snap(s.idle_minutes.unwrap_or(pads::IDLE_DEFAULT));
    (m > 0).then(|| Duration::from_secs(u64::from(m) * 60))
}

/// One look: the updates go to the clock, the pads that left are forgotten, and the wireless pads that
/// have been idle for the timeout are returned (their paths).
pub(super) fn tick(
    mon: &mut IdleMonitor,
    updates: &[Update],
    pads: &[Pad],
    now: Duration,
    w: World,
) -> Vec<Pad> {
    for u in updates {
        mon.observe(&u.key, u.sample, now);
    }
    let keys: Vec<&str> = updates.iter().map(|u| u.key.as_str()).collect();
    mon.retain(&keys);
    let idle = mon.idle(now, w);
    let out: Vec<Pad> = pads
        .iter()
        .filter(|p| p.wireless && idle.contains(&p.key))
        .cloned()
        .collect();
    // a pad that was told to go is not told again at every look
    for p in &out {
        mon.touch(&p.key, now);
    }
    out
}

/// Does the end of the console turn the wireless pads off? The setting says so and no game runs (a game
/// that outlives the console keeps its pads).
pub(super) fn exit_wants_off(s: &Saved, a: &Active) -> bool {
    s.off_on_exit && a.game.is_none()
}

/// Runs every job on its own thread and waits until `budget` is over at most; true when all finished.
pub(super) fn within(budget: Duration, jobs: Vec<Box<dyn FnOnce() + Send>>) -> bool {
    let n = jobs.len();
    let (tx, rx) = mpsc::channel::<()>();
    let mut started = 0;
    for j in jobs {
        let tx = tx.clone();
        let ok = std::thread::Builder::new()
            .name("lco-layout-exit".into())
            .spawn(move || {
                j();
                let _ = tx.send(());
            })
            .is_ok();
        started += usize::from(ok);
    }
    drop(tx);
    let end = Instant::now() + budget;
    let mut done = 0;
    while done < n {
        let left = end.saturating_duration_since(Instant::now());
        if rx.recv_timeout(left).is_err() {
            break;
        }
        done += 1;
    }
    started == n && done == n
}

/// The end of the console: `neutral` (the profile load) and, when `off`, the turning off of every wireless
/// pad run side by side under one budget.
pub(super) fn release_within(
    budget: Duration,
    neutral: Box<dyn FnOnce() + Send>,
    off: Vec<Box<dyn FnOnce() + Send>>,
) -> bool {
    let mut jobs = vec![neutral];
    jobs.extend(off);
    within(budget, jobs)
}

/// The jobs that turn the wireless pads off (one each, with a plumber of its own).
pub(super) fn off_jobs(pads: Vec<Pad>) -> Vec<Box<dyn FnOnce() + Send>> {
    pads.into_iter()
        .filter(|p| p.wireless)
        .map(|p| -> Box<dyn FnOnce() + Send> {
            Box::new(move || {
                let pl = inputplumber::select();
                if let Err(e) = pl.power_off_within(&p.path, EXIT_WAIT) {
                    tracing::warn!("pads: {} was not turned off at exit: {e}", p.display_name());
                }
            })
        })
        .collect()
}

/// One job for the exit budget that reads the pads and then turns the wireless ones off side by side.
/// The read (a D-Bus call that can hang) is inside the job, so the budget covers it too.
pub(super) fn off_all_job() -> Box<dyn FnOnce() + Send> {
    Box::new(|| {
        let pads = inputplumber::select()
            .state()
            .map(|s| s.pads)
            .unwrap_or_default();
        let hands: Vec<_> = off_jobs(pads).into_iter().map(std::thread::spawn).collect();
        for h in hands {
            let _ = h.join();
        }
    })
}

impl Live {
    /// Starts the idle thread (not in a demo: the real pads only).
    pub(super) fn idle_start(&self) {
        if self.trial || lco_desktop::fakes_required() {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("lco-pad-idle".into())
            .spawn(idle_loop);
    }
}

fn idle_loop() {
    let t0 = Instant::now();
    let p = inputplumber::select();
    let mut watch = PadWatch::new();
    let mut mon = IdleMonitor::new(None);
    let mut pads: Vec<Pad> = Vec::new();
    let mut last_look: Option<Instant> = None;
    let mut last_seen: Option<String> = None;
    let mut changes = inputplumber::player_changes();
    let mut changed_at: Option<Instant> = None;
    let mut failed = false;
    loop {
        let before = std::mem::replace(&mut changes, inputplumber::player_changes());
        let is_changed = changes != before;
        if is_changed {
            changed_at = Some(Instant::now());
            post(|h| {
                h.pads_family_refresh();
                h.pads_refresh_now();
            });
        }
        let a = layout_apply::active();
        // the pads and the settings are looked at every few seconds (less often in a game), the nodes every tenth
        // of a second
        let unsure = failed
            || changed_at.is_some_and(|t| t.elapsed() < SETTLING)
            || unread(&pads, |k| watch.has_open(k));
        let every = look_every(a.game.is_some(), unsure);
        if is_changed || last_look.is_none_or(|t| t.elapsed() >= every) {
            last_look = Some(Instant::now());
            let state = p.state();
            failed = state.is_err();
            pads = state.map(|s| s.pads).unwrap_or_default();
            watch.sync(&pads);
            mon.set_timeout(timeout_of(&Saved::load()));
        }
        let updates = watch.poll();
        let w = world(&a, GUIDE_OPEN.load(Ordering::Relaxed));
        for pad in tick(&mut mon, &updates, &pads, t0.elapsed(), w) {
            tracing::info!("pads: {} was idle, turning it off", pad.display_name());
            // on a thread of its own: a pad that ignores its command is waited for up to 1.5 s, and the
            // loop goes on watching the other pads meanwhile
            let _ = std::thread::Builder::new()
                .name("lco-pad-off".into())
                .spawn(move || {
                    if let Err(e) = inputplumber::select().power_off(&pad.path) {
                        tracing::warn!("pads: could not turn {} off: {e}", pad.display_name());
                    }
                });
        }
        // the pad the player uses is the one that last changed
        let now_last = watch.last_input().map(str::to_owned);
        if now_last != last_seen {
            last_seen = now_last.clone();
            post(move |h| h.pad_used(now_last));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_desktop::pad_watch::Sample;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    fn pad(key: &str, wireless: bool) -> Pad {
        Pad {
            path: format!("/{key}"),
            name: key.into(),
            key: key.into(),
            on: true,
            wireless,
            rumble: true,
            ..Pad::default()
        }
    }

    fn up(key: &str, s: Sample) -> Update {
        Update {
            key: key.into(),
            path: format!("/{key}"),
            sample: s,
            changed: false,
        }
    }

    const MIN: Duration = Duration::from_secs(60);

    #[test]
    fn only_idle_wireless_pads_are_returned_once() {
        let mut mon = IdleMonitor::new(Some(MIN * 5));
        let pads = [pad("a", true), pad("b", false)];
        let ups = [up("a", Sample::default()), up("b", Sample::default())];
        let w = World::default();
        assert!(tick(&mut mon, &ups, &pads, Duration::ZERO, w).is_empty());
        assert!(tick(&mut mon, &ups, &pads, MIN * 4, w).is_empty());
        let out = tick(&mut mon, &ups, &pads, MIN * 5, w);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].key, "a");
        // not again at the next look
        assert!(
            tick(
                &mut mon,
                &ups,
                &pads,
                MIN * 5 + Duration::from_millis(100),
                w
            )
            .is_empty()
        );
    }

    #[test]
    fn a_game_or_the_guide_keeps_the_pads_on() {
        let mut mon = IdleMonitor::new(Some(MIN));
        let pads = [pad("a", true)];
        let ups = [up("a", Sample::default())];
        tick(&mut mon, &ups, &pads, Duration::ZERO, World::default());
        let game = World {
            game_running: true,
            guide_open: false,
        };
        assert!(tick(&mut mon, &ups, &pads, MIN * 3, game).is_empty());
        // the clock restarted at the end of the game
        assert!(tick(&mut mon, &ups, &pads, MIN * 3 + MIN / 2, World::default()).is_empty());
        assert_eq!(
            tick(&mut mon, &ups, &pads, MIN * 4, World::default()).len(),
            1
        );
    }

    #[test]
    fn a_game_makes_the_full_look_rare_once_all_is_seen() {
        assert_eq!(look_every(false, false), Duration::from_secs(3));
        assert_eq!(look_every(false, true), Duration::from_secs(3));
        assert_eq!(look_every(true, false), Duration::from_secs(30));
        assert_eq!(look_every(true, true), Duration::from_secs(3));
    }

    #[test]
    fn a_gamepad_that_is_not_open_is_still_looked_for() {
        let mut p = pad("a", true);
        // a pad without a virtual gamepad has nothing to open
        assert!(!unread(&[p.clone()], |_| false));
        p.dev_nodes = vec!["/dev/input/event900".into()];
        assert!(unread(&[p.clone()], |_| false));
        assert!(!unread(&[p.clone()], |_| true));
        p.on = false;
        assert!(!unread(&[p], |_| false));
    }

    #[test]
    fn the_world_counts_the_overlay_as_the_guide() {
        let a = Active {
            game: Some("g".into()),
            ui_front: false,
            overlay_open: true,
        };
        let w = world(&a, false);
        assert!(w.game_running && w.guide_open);
        assert!(!world(&Active::default(), false).guide_open);
        assert!(world(&Active::default(), true).guide_open);
    }

    #[test]
    fn the_timeout_follows_the_setting() {
        let mut s = Saved::default();
        assert_eq!(timeout_of(&s), Some(MIN * pads::IDLE_DEFAULT));
        s.idle_minutes = Some(0);
        assert_eq!(timeout_of(&s), None);
        s.idle_minutes = Some(5);
        assert_eq!(timeout_of(&s), Some(MIN * 5));
        // a hand-edited value snaps to the nearest choice
        s.idle_minutes = Some(25);
        assert_eq!(timeout_of(&s), Some(MIN * 20));
    }

    #[test]
    fn the_exit_turns_pads_off_only_without_a_game() {
        let mut s = Saved::default();
        let none = Active::default();
        let game = Active {
            game: Some("g".into()),
            ..Active::default()
        };
        assert!(!exit_wants_off(&s, &none), "off by default");
        s.off_on_exit = true;
        assert!(exit_wants_off(&s, &none));
        assert!(!exit_wants_off(&s, &game), "a running game keeps its pads");
    }

    #[test]
    fn the_exit_work_shares_one_budget() {
        let done = Arc::new(AtomicUsize::new(0));
        let job = |ms: u64, c: Arc<AtomicUsize>| -> Box<dyn FnOnce() + Send> {
            Box::new(move || {
                std::thread::sleep(Duration::from_millis(ms));
                c.fetch_add(1, Ordering::SeqCst);
            })
        };
        // side by side: three 150 ms jobs take about 150 ms, not 450
        let t = Instant::now();
        let ok = release_within(
            Duration::from_secs(2),
            job(150, done.clone()),
            vec![job(150, done.clone()), job(150, done.clone())],
        );
        assert!(ok && done.load(Ordering::SeqCst) == 3);
        assert!(
            t.elapsed() < Duration::from_millis(400),
            "{:?}",
            t.elapsed()
        );
        // one that hangs does not hold the exit past the budget
        let t = Instant::now();
        let ok = release_within(
            Duration::from_millis(200),
            job(10, done.clone()),
            vec![job(3000, done.clone())],
        );
        assert!(!ok);
        assert!(
            t.elapsed() < Duration::from_millis(900),
            "{:?}",
            t.elapsed()
        );
    }
}
