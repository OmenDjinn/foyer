//! SIGTERM, SIGHUP and SIGINT (Ctrl-C in a terminal) end the event loop like a normal quit (r6-ST-2, r9-TH-7), so a logout, a
//! shutdown or a `kill` runs the clean-exit path (boot record cleared, settings flushed, extension
//! host stopped) instead of leaving the start counted as a failed attempt.
//!
//! The handler only writes a byte to a pipe (async-signal-safe); a thread reads it and calls
//! `on_signal`. If the process is still alive `GRACE` later (a stuck UI thread), the default action
//! is restored and the signal sent again, so `kill` still works. The 5 s run from the signal
//! while the event loop is still going. (The NXE host never reports the loop as ended, so the
//! bound after the loop, `post_loop()`, is not used by it; the old Hub did report it.)
//!
//! A second signal kills at once only when it comes a moment after the first: a logout sends
//! SIGHUP and SIGTERM together, and that is one request to quit, not two.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// How long the event loop gets to finish after the signal (the app passes this to `install`).
/// It must outlast the clean exit's own waits (a running Stop, a running settings write), or a
/// Stop still in flight is killed in the middle of its wait (r27-LQ-7).
pub const GRACE: Duration = Duration::from_secs(20);

/// The signals that run the clean exit.
pub const SIGNALS: [libc::c_int; 3] = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT];

/// How long the shutdown work after the event loop gets, counted from the end of the loop. It
/// must cover what `Hub::flush` can wait for (a stop that is still running, with its SIGKILL
/// step, then a settings write) and a little for stopping the extension host; a shorter bound
/// would cut a stop before its SIGKILL step.
pub fn post_loop() -> Duration {
    quit_stop_wait() + QUIT_SAVE_WAIT + Duration::from_secs(2)
}

/// How long quitting waits for a settings write that is still running on its worker.
pub(crate) const QUIT_SAVE_WAIT: Duration = Duration::from_secs(5);

/// How long quitting waits for a stop that is still running (the stop itself ends with SIGKILL
/// after its own grace time).
pub(crate) fn quit_stop_wait() -> Duration {
    lco_core::stop::StopOptions::default().term_timeout
        + lco_core::stop::KILL_GRACE
        + Duration::from_secs(1)
}

/// A second signal within this time of the first is the same request.
pub const SECOND_WINDOW: Duration = Duration::from_secs(1);

static PIPE_WRITE: AtomicI32 = AtomicI32::new(-1);
static LOOP_ENDED_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// Does a signal that arrives now make the process die at once? Only a second one, and only
/// when it is not just the other half of a pair sent together.
fn second_kills(first: Option<Instant>, now: Instant) -> bool {
    first.is_some_and(|f| now.saturating_duration_since(f) >= SECOND_WINDOW)
}

/// When the process dies if it is still alive: `grace` after the signal while the loop runs,
/// `post` after the loop ended once it has.
fn kill_deadline(
    signal_at: Instant,
    ended_at: Option<Instant>,
    grace: Duration,
    post: Duration,
) -> Instant {
    match ended_at {
        Some(e) => e + post,
        None => signal_at + grace,
    }
}

extern "C" fn handler(sig: libc::c_int) {
    let fd = PIPE_WRITE.load(Ordering::Relaxed);
    if fd >= 0 {
        let b = sig as u8;
        // SAFETY: write(2) is async-signal-safe; `b` lives for the call.
        unsafe { libc::write(fd, (&b as *const u8).cast(), 1) };
    }
}

/// Restore the default action of `sig` and send it again.
fn die(sig: i32) {
    // SAFETY: plain libc calls with a valid signal number.
    unsafe {
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

/// Install the handlers for [`SIGNALS`]. `on_signal` runs on a helper thread with the
/// signal number; `grace` later the default action is restored and the signal sent again.
/// Call once.
pub fn install(grace: Duration, on_signal: impl Fn(i32) + Send + 'static) -> std::io::Result<()> {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: `fds` is a valid array of two ints.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let (rd, wr) = (fds[0], fds[1]);
    PIPE_WRITE.store(wr, Ordering::Relaxed);
    std::thread::Builder::new()
        .name("lco-signals".into())
        .spawn(move || {
            let mut first: Option<Instant> = None;
            loop {
                let mut b = 0u8;
                // SAFETY: reads one byte into a local.
                let n = unsafe { libc::read(rd, (&mut b as *mut u8).cast(), 1) };
                if n == 1 {
                    let sig = b as i32;
                    let now = Instant::now();
                    if second_kills(first, now) {
                        // a second signal a while later: the user means it, do what the signal
                        // normally does
                        die(sig);
                    }
                    if first.is_some() {
                        // the other half of a pair: already quitting
                        continue;
                    }
                    first = Some(now);
                    on_signal(sig);
                    // the loop (or the shutdown after it) did not finish in time: same
                    let _ = std::thread::Builder::new()
                        .name("lco-signal-grace".into())
                        .spawn(move || {
                            loop {
                                let ended = LOOP_ENDED_AT.lock().ok().and_then(|g| *g);
                                let deadline = kill_deadline(now, ended, grace, post_loop());
                                let left = deadline.saturating_duration_since(Instant::now());
                                if left.is_zero() {
                                    die(sig);
                                }
                                std::thread::sleep(left.min(Duration::from_millis(100)));
                            }
                        });
                } else if n < 0
                    && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
                {
                    return;
                }
            }
        })?;
    for sig in SIGNALS {
        // SAFETY: `handler` is an `extern "C" fn(c_int)`; a zeroed sigaction with the handler and
        // SA_RESTART set is a valid argument.
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = handler as extern "C" fn(libc::c_int) as usize;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut sa.sa_mask);
            if libc::sigaction(sig, &sa, std::ptr::null_mut()) != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    #[test]
    fn two_signals_sent_together_are_one_request_a_later_one_kills() {
        let t0 = Instant::now();
        assert!(!super::second_kills(None, t0), "the first never kills");
        let ms = |n| t0 + Duration::from_millis(n);
        assert!(
            !super::second_kills(Some(t0), ms(10)),
            "10 ms apart: one request"
        );
        assert!(!super::second_kills(Some(t0), ms(999)));
        assert!(
            super::second_kills(Some(t0), ms(1_000)),
            "a second later: kill"
        );
    }

    #[test]
    fn the_shutdown_after_the_loop_gets_its_own_bound() {
        let t0 = Instant::now();
        let (grace, post) = (Duration::from_secs(5), Duration::from_secs(5));
        // loop still running: 5 s from the signal
        assert_eq!(super::kill_deadline(t0, None, grace, post), t0 + grace);
        // the loop ended after 4 s: the flush gets 5 s from then, not 1 s
        let ended = t0 + Duration::from_secs(4);
        assert_eq!(
            super::kill_deadline(t0, Some(ended), grace, post),
            ended + post
        );
    }

    #[test]
    fn the_shutdown_bound_covers_the_longest_wait_of_the_flush() {
        let flush = super::quit_stop_wait() + super::QUIT_SAVE_WAIT;
        assert!(
            super::post_loop() > flush,
            "{:?} vs {flush:?}",
            super::post_loop()
        );
        assert!(
            super::post_loop()
                >= lco_core::stop::StopOptions::default().term_timeout + lco_core::stop::KILL_GRACE,
            "a signal must not cut a stop before its SIGKILL step"
        );
    }

    #[test]
    fn all_three_signals_are_handled() {
        // r22-EM-3: Ctrl-C used to kill the app without the clean exit
        assert!(super::SIGNALS.contains(&libc::SIGINT));
        assert!(super::SIGNALS.contains(&libc::SIGTERM) && super::SIGNALS.contains(&libc::SIGHUP));
    }

    #[test]
    fn an_interrupt_reaches_the_callback_instead_of_killing_the_process() {
        let (tx, rx) = channel();
        // a long grace: the re-raise must not hit the other tests of this process
        super::install(Duration::from_secs(3600), move |s| {
            let _ = tx.send(s);
        })
        .unwrap();
        // without the handler this would end the test process. Only one signal: a second one
        // means "now" and restores the default action.
        // SAFETY: raising a signal we have a handler for
        unsafe { libc::raise(libc::SIGINT) };
        let got = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("no callback");
        assert_eq!(got, libc::SIGINT);
    }
}
