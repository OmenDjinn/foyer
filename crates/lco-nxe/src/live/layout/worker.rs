//! The thread that makes the pads match the layouts, and the hooks the console runs on its own: heirs of a failed
//! game, the end of the console, the end of an overlay. SPDX-License-Identifier: GPL-3.0-only
use super::*;

// ---- what hooks the console does on its own

/// Clears `reading` from the UI thread when a read thread dies before it reports (a panic), so that the
/// next look is not refused for ever.
pub(super) struct ReadGuard(pub(super) bool);
impl Drop for ReadGuard {
    fn drop(&mut self) {
        if !self.0 {
            post(|h| h.layout.reading.set(false));
        }
    }
}

/// Who owns the pads when the game `failed` (a key) never ran: the latest of the games that do run, else
/// none. `left` is (key, stable id) of the running games, oldest start first.
pub(in crate::live) fn heir_after(
    left: &[(String, Option<String>)],
    failed: &str,
) -> Option<String> {
    left.iter()
        .filter(|(k, _)| k != failed)
        .filter_map(|(_, st)| st.clone())
        .next_back()
}

/// What the worker waits for.
pub(super) trait Waiting {
    fn waiting(&self) -> bool;
}
impl Waiting for Report {
    fn waiting(&self) -> bool {
        matches!(self, Report::Ran(o) if !o.delayed.is_empty())
    }
}

/// Does a failure of a pass deserve the toast "Layout not applied"? A pad that is gone or an InputPlumber
/// that is not there is `keep()`'s to put right, and is not the person's to hear about.
pub(super) fn toast_worthy(rep: &Report) -> bool {
    match rep {
        Report::IpOff => false,
        Report::Ran(o) => o.errors.iter().any(|e| {
            let e = e.to_lowercase();
            !(e.contains("is gone")
                || e.contains("not running")
                || e.contains("unknownobject")
                || e.contains("serviceunknown"))
        }),
    }
}

/// Is the console in front when the overlay ends? Its exit code asks for it, or it got the focus while
/// the overlay lived (that event was dropped then and is not repeated).
pub(in crate::live) fn front_after_overlay(code: Option<i32>, console_focused: bool) -> bool {
    code == Some(lco_core::pad_combo::EXIT_TO_CONSOLE) || console_focused
}

/// The state at the end of the console: no game, the console in front, no overlay, so every pad is neutral.
pub(super) fn exit_state(a: &mut Active) {
    a.game = None;
    a.ui_front = true;
    a.overlay_open = false;
    // every pad back on the base action set, and a radial menu closed
    lco_desktop::layout_sets::reset_all();
}

/// The console ends (a quit, a SIGTERM or SIGHUP that quits the loop): the pads go back to neutral and the
/// gyro worker is told to let go (offset zero, gate off), so that a game that outlives the console is not left
/// remapped. Waits about 2 s at most; a crash is not covered (the next start puts it right in `keep()`).
pub fn release_pads() {
    // the waiting overlay process must not outlive the console
    super::overlay::stop_standby_at_exit();
    // a radial menu closes, keys it holds are let go, its overlay ends
    lco_desktop::layout_sets::stop();
    // The neutral profile and, when the settings ask and no game runs, the turning off of the wireless
    // pads run side by side under ONE budget.
    let off = {
        let wants = lco_desktop::inputplumber::Saved::load();
        super::super::idle::exit_wants_off(&wants, &layout_apply::active())
    };
    let neutral: Box<dyn FnOnce() + Send> = Box::new(|| {
        let p = inputplumber::select();
        layout_apply::update_and_reconcile(&*p, exit_state).log();
    });
    let off_jobs = if off {
        vec![super::super::idle::off_all_job()]
    } else {
        Vec::new()
    };
    let done =
        super::super::idle::release_within(super::super::idle::EXIT_BUDGET, neutral, off_jobs);
    if !done {
        tracing::warn!("layouts: the pads were not put back to neutral in time");
    }
    // the gyro worker sees "no game" at the wake and sends offset zero and gate off
    lco_desktop::gyro::wake();
    std::thread::sleep(Duration::from_millis(300));
}

/// Queues a job; when the worker is dead the job is done at once as if IP were off.
pub(super) fn send_job(job: Job) {
    send_to(jobs(), job);
}

/// Sends `job` to `tx`; when nobody receives, the job is done at once as if IP were off.
pub(super) fn send_to(tx: &mpsc::Sender<Job>, job: Job) {
    if let Err(e) = tx.send(job) {
        tracing::error!("layouts: the worker is gone");
        let Job { f, done } = e.0;
        drop(f);
        if let Some(d) = done {
            d(Report::IpOff);
        }
    }
}

type Change = Box<dyn FnOnce(&mut Active) + Send>;

pub(super) struct Job {
    pub(super) f: Change,
    pub(super) done: Option<Box<dyn FnOnce(Report) + Send>>,
}

/// One thread does every reconcile, in the order the hooks asked: a late pass of one hook cannot undo the
/// next one's.
fn jobs() -> &'static mpsc::Sender<Job> {
    static TX: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    TX.get_or_init(|| {
        // a combo button let go while a load waits for it: run a pass now, not at some later event
        layout_apply::set_release_hook(|| {
            send_job(Job {
                f: Box::new(|_| {}),
                done: None,
            })
        });
        let (tx, rx) = mpsc::channel::<Job>();
        let _ = std::thread::Builder::new()
            .name("lco-layout".into())
            .spawn(move || {
                let mut carry: Option<Job> = None;
                loop {
                    let Some(job) = carry.take().or_else(|| rx.recv().ok()) else {
                        return;
                    };
                    let p = inputplumber::select();
                    let f = job.f;
                    // a panic in a pass must not end the worker: the hooks would wait for it for ever
                    let pass = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        layout_apply::update_and_reconcile(&*p, f)
                    }));
                    let rep = pass.unwrap_or_else(|_| {
                        tracing::error!("layouts: a pass panicked");
                        Report::IpOff
                    });
                    rep.log();
                    // The hook that asked goes on at once; only a combo button held is waited for (a pad
                    // that is gone or a failed load is left to `keep()`).
                    let mut waiting = rep.waiting();
                    if let Some(d) = job.done {
                        d(rep);
                    }
                    let mut tries = 0;
                    while waiting && tries < 5 {
                        match rx.recv_timeout(Duration::from_millis(300)) {
                            // the next hook goes first
                            Ok(next) => {
                                carry = Some(next);
                                break;
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                tries += 1;
                                let rep =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                        layout_apply::reconcile_now(&*p)
                                    }))
                                    .unwrap_or(Report::IpOff);
                                rep.log();
                                waiting = rep.waiting();
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    }
                }
            });
        tx
    })
}

pub(super) fn lock_active() -> std::sync::MutexGuard<'static, Active> {
    layout_apply::ACTIVE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}
