//! Request slots, the activity clock and the token bucket of one extension process.

use super::*;

/// Request slots of one process. A request that timed out or was cancelled keeps its slot
/// ("parked") until the extension answers it, the connection closes, or `cancel_grace` is over:
/// a sequential extension is still working on it, so the next request must not pile on top.
pub(super) struct Semaphore {
    st: Mutex<SemState>,
    cv: Condvar,
}

struct SemState {
    free: usize,
    /// (request id, give up waiting for its answer at)
    parked: Vec<(i64, Instant)>,
}

impl Semaphore {
    pub(super) fn new(n: usize) -> Semaphore {
        Semaphore {
            st: Mutex::new(SemState {
                free: n,
                parked: Vec::new(),
            }),
            cv: Condvar::new(),
        }
    }
    /// Take a slot; gives up at once when `cancel` is set. `Err(true)`: cancelled, `Err(false)`:
    /// timed out. `owed` says whether a parked request still has no answer.
    pub(super) fn acquire_cancellable(
        &self,
        wait: Duration,
        cancel: Option<&AtomicBool>,
        owed: &dyn Fn(i64) -> bool,
    ) -> Result<(), bool> {
        let end = Instant::now() + wait;
        let mut g = self.st.lock().unwrap();
        loop {
            Self::reap(&mut g, owed);
            if g.free > 0 {
                g.free -= 1;
                return Ok(());
            }
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                return Err(true);
            }
            let Some(left) = end.checked_duration_since(Instant::now()) else {
                return Err(false);
            };
            g = self
                .cv
                .wait_timeout(g, left.min(Duration::from_millis(20)))
                .unwrap()
                .0;
        }
    }
    fn reap(g: &mut SemState, owed: &dyn Fn(i64) -> bool) {
        let now = Instant::now();
        let before = g.parked.len();
        g.parked.retain(|(id, until)| *until > now && owed(*id));
        g.free += before - g.parked.len();
    }
    pub(super) fn release(&self) {
        self.st.lock().unwrap().free += 1;
        self.cv.notify_one();
    }
    /// The request `id` gave up waiting; its slot stays taken until `until` or its answer.
    pub(super) fn park(&self, id: i64, until: Instant) {
        self.st.lock().unwrap().parked.push((id, until));
        self.cv.notify_one();
    }
}

/// What the extension does on its own initiative (requests and notifications it sends). The
/// idle stop and the long-job inactivity timer both read it.
pub(super) struct Activity {
    /// host.* requests being answered right now
    incoming: std::sync::atomic::AtomicUsize,
    last: Mutex<Instant>,
    /// The process is being or has been stopped: its prompts are dropped.
    pub(super) stopped: AtomicBool,
    /// The host stopped it on purpose (idle stop, disable), not a crash or a timeout kill.
    pub(super) purposeful: AtomicBool,
}

impl Activity {
    pub(super) fn new() -> Arc<Activity> {
        Arc::new(Activity {
            incoming: Default::default(),
            last: Mutex::new(Instant::now()),
            stopped: AtomicBool::new(false),
            purposeful: AtomicBool::new(false),
        })
    }
    pub(super) fn touch(&self) {
        *self.last.lock().unwrap() = Instant::now();
    }
    pub(super) fn since_last(&self) -> Duration {
        self.last.lock().unwrap().elapsed()
    }
    pub(super) fn busy(&self) -> bool {
        self.incoming.load(Ordering::SeqCst) > 0
    }
}

pub(super) struct ActivityGuard(Arc<Activity>);
impl ActivityGuard {
    pub(super) fn new(a: &Arc<Activity>) -> ActivityGuard {
        a.incoming.fetch_add(1, Ordering::SeqCst);
        a.touch();
        ActivityGuard(a.clone())
    }
}
impl Drop for ActivityGuard {
    fn drop(&mut self) {
        self.0.incoming.fetch_sub(1, Ordering::SeqCst);
        self.0.touch();
    }
}

/// A small token bucket for what an extension can flood (toasts, progress, log lines).
pub(super) struct Bucket {
    cap: f64,
    per_s: f64,
    tokens: f64,
    at: Instant,
}

impl Bucket {
    pub(super) fn new(cap: f64, per_s: f64) -> Bucket {
        Bucket {
            cap,
            per_s,
            tokens: cap,
            at: Instant::now(),
        }
    }
    pub(super) fn take(&mut self) -> bool {
        let t = Instant::now();
        self.tokens =
            (self.tokens + t.duration_since(self.at).as_secs_f64() * self.per_s).min(self.cap);
        self.at = t;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}
