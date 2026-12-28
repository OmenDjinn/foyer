//! Scheduling of extension requests (protocol.md 11.5): the selected game after a dwell, then
//! visible rows, then background prefetch. Selecting another game cancels the previous
//! selected job (queued: dropped; running: its token is set, so the call sends `$/cancel`).
//! Per-extension concurrency is enforced where calls are made ([`crate::host`]); the token
//! bucket for HTTP is in [`crate::broker`].

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Selected = 0,
    Visible = 1,
    Background = 2,
}

type JobFn = Box<dyn FnOnce(&AtomicBool) + Send>;

struct Job {
    prio: Priority,
    seq: u64,
    not_before: Instant,
    token: Arc<AtomicBool>,
    f: JobFn,
}

#[derive(Default)]
struct Queue {
    jobs: Vec<Job>,
    seq: u64,
    selected: Option<Arc<AtomicBool>>,
    shutdown: bool,
    running: usize,
    /// tokens of the jobs running now, so a cancel reaches them too
    running_tokens: Vec<(u64, Priority, Arc<AtomicBool>)>,
}

struct Inner {
    q: Mutex<Queue>,
    cv: Condvar,
    dwell: Duration,
}

/// A handle that cancels its job.
#[derive(Clone)]
pub struct JobHandle(Arc<AtomicBool>);

impl JobHandle {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct Scheduler {
    inner: Arc<Inner>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Scheduler {
    /// `dwell` is the wait before a selected game is asked for (600 ms in the app).
    pub fn new(workers: usize, dwell: Duration) -> Scheduler {
        let inner = Arc::new(Inner {
            q: Mutex::new(Queue::default()),
            cv: Condvar::new(),
            dwell,
        });
        let threads = (0..workers.max(1))
            .map(|i| {
                let inner = inner.clone();
                // with two or more workers, worker 0 never takes background jobs, so the
                // selected game and the visible rows are not stuck behind a long prefetch
                let reserved = workers > 1 && i == 0;
                std::thread::Builder::new()
                    .name(format!("ext-sched-{i}"))
                    .spawn(move || worker(inner, reserved))
                    .expect("spawn scheduler worker")
            })
            .collect();
        Scheduler { inner, threads }
    }

    pub fn submit(
        &self,
        prio: Priority,
        f: impl FnOnce(&AtomicBool) + Send + 'static,
    ) -> JobHandle {
        self.push(
            prio,
            Duration::ZERO,
            Arc::new(AtomicBool::new(false)),
            Box::new(f),
        )
    }

    /// Like `submit`, but not before `delay` has passed.
    pub fn submit_after(
        &self,
        prio: Priority,
        delay: Duration,
        f: impl FnOnce(&AtomicBool) + Send + 'static,
    ) -> JobHandle {
        self.push(prio, delay, Arc::new(AtomicBool::new(false)), Box::new(f))
    }

    /// The selection moved: cancel the previous selected job and schedule this one after the dwell.
    pub fn select(&self, f: impl FnOnce(&AtomicBool) + Send + 'static) -> JobHandle {
        let token = Arc::new(AtomicBool::new(false));
        {
            let mut q = self.inner.q.lock().unwrap();
            if let Some(old) = q.selected.replace(token.clone()) {
                old.store(true, Ordering::SeqCst);
            }
        }
        self.push(Priority::Selected, self.inner.dwell, token, Box::new(f))
    }

    fn push(&self, prio: Priority, delay: Duration, token: Arc<AtomicBool>, f: JobFn) -> JobHandle {
        let mut q = self.inner.q.lock().unwrap();
        q.seq += 1;
        let seq = q.seq;
        q.jobs.push(Job {
            prio,
            seq,
            not_before: Instant::now() + delay,
            token: token.clone(),
            f,
        });
        self.inner.cv.notify_all();
        JobHandle(token)
    }

    /// Jobs waiting or running.
    pub fn pending(&self) -> usize {
        let q = self.inner.q.lock().unwrap();
        q.jobs
            .iter()
            .filter(|j| !j.token.load(Ordering::SeqCst))
            .count()
            + q.running
    }

    /// Cancel every queued and running job of a priority (a running job sees its token set, so
    /// its request sends `$/cancel`).
    pub fn cancel_priority(&self, p: Priority) {
        let q = self.inner.q.lock().unwrap();
        for j in q.jobs.iter().filter(|j| j.prio == p) {
            j.token.store(true, Ordering::SeqCst);
        }
        for (_, rp, t) in &q.running_tokens {
            if *rp == p {
                t.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Cancel everything queued or running (leaving a view, shutting down).
    pub fn cancel_all(&self) {
        let q = self.inner.q.lock().unwrap();
        for j in &q.jobs {
            j.token.store(true, Ordering::SeqCst);
        }
        for (_, _, t) in &q.running_tokens {
            t.store(true, Ordering::SeqCst);
        }
    }

    /// Wait until nothing is queued or running (tests).
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        while Instant::now() < end {
            {
                let q = self.inner.q.lock().unwrap();
                if q.running == 0 && q.jobs.iter().all(|j| j.token.load(Ordering::SeqCst)) {
                    return true;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        {
            let mut q = self.inner.q.lock().unwrap();
            q.shutdown = true;
            for j in &q.jobs {
                j.token.store(true, Ordering::SeqCst);
            }
        }
        self.inner.cv.notify_all();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn worker(inner: Arc<Inner>, reserved: bool) {
    loop {
        let job = {
            let mut q = inner.q.lock().unwrap();
            loop {
                if q.shutdown {
                    return;
                }
                q.jobs.retain(|j| !j.token.load(Ordering::SeqCst));
                let now = Instant::now();
                let pick = q
                    .jobs
                    .iter()
                    .enumerate()
                    .filter(|(_, j)| j.not_before <= now)
                    .filter(|(_, j)| !reserved || j.prio != Priority::Background)
                    .min_by_key(|(_, j)| (j.prio, j.seq))
                    .map(|(i, _)| i);
                if let Some(i) = pick {
                    q.running += 1;
                    let job = q.jobs.swap_remove(i);
                    q.running_tokens
                        .push((job.seq, job.prio, job.token.clone()));
                    break job;
                }
                let wait = q
                    .jobs
                    .iter()
                    .filter(|j| !reserved || j.prio != Priority::Background)
                    .map(|j| j.not_before.saturating_duration_since(now))
                    .min()
                    .unwrap_or(Duration::from_secs(3600));
                q = inner.cv.wait_timeout(q, wait).unwrap().0;
            }
        };
        if !job.token.load(Ordering::SeqCst) {
            let t = job.token.clone();
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (job.f)(&t)));
        }
        {
            let mut q = inner.q.lock().unwrap();
            q.running -= 1;
            q.running_tokens.retain(|(s, _, _)| *s != job.seq);
        }
        inner.cv.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn until(is: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !is() {
            assert!(Instant::now() < end, "waited too long");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn selection_waits_for_the_dwell_and_only_the_last_one_runs() {
        let s = Scheduler::new(2, Duration::from_secs(1));
        let ran = Arc::new(Mutex::new(vec![]));
        for n in 0..5 {
            let r = ran.clone();
            s.select(move |_| r.lock().unwrap().push(n));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ran.lock().unwrap().is_empty(), "nothing before the dwell");
        assert!(s.wait_idle(Duration::from_secs(20)));
        assert_eq!(*ran.lock().unwrap(), vec![4]);
    }

    #[test]
    fn running_selected_job_is_cancelled_by_the_next_selection() {
        let s = Scheduler::new(2, Duration::from_millis(0));
        let saw_cancel = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicBool::new(false));
        let (sc, st) = (saw_cancel.clone(), started.clone());
        s.select(move |tok| {
            st.store(true, Ordering::SeqCst);
            for _ in 0..200 {
                if tok.load(Ordering::SeqCst) {
                    sc.store(true, Ordering::SeqCst);
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        while !started.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        s.select(|_| {});
        assert!(s.wait_idle(Duration::from_secs(3)));
        assert!(saw_cancel.load(Ordering::SeqCst));
    }

    #[test]
    fn priorities_order_the_queue() {
        let s = Scheduler::new(1, Duration::from_millis(0));
        let order = Arc::new(Mutex::new(vec![]));
        // block the single worker so the rest queue up
        let gate = Arc::new(AtomicBool::new(false));
        let g = gate.clone();
        s.submit(Priority::Background, move |_| {
            while !g.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        std::thread::sleep(Duration::from_millis(30));
        for (p, n) in [
            (Priority::Background, "bg"),
            (Priority::Visible, "visible"),
            (Priority::Selected, "selected"),
        ] {
            let o = order.clone();
            s.submit(p, move |_| o.lock().unwrap().push(n));
        }
        gate.store(true, Ordering::SeqCst);
        assert!(s.wait_idle(Duration::from_secs(2)));
        assert_eq!(*order.lock().unwrap(), vec!["selected", "visible", "bg"]);
    }

    #[test]
    fn cancel_priority_reaches_a_running_job_and_one_worker_is_kept_for_the_front() {
        let s = Scheduler::new(2, Duration::from_millis(0));
        // two long background jobs: only one worker may take them
        let started = Arc::new(AtomicUsize::new(0));
        let saw = Arc::new(AtomicBool::new(false));
        for _ in 0..2 {
            let (st, sw) = (started.clone(), saw.clone());
            s.submit(Priority::Background, move |tok| {
                st.fetch_add(1, Ordering::SeqCst);
                for _ in 0..8000 {
                    if tok.load(Ordering::SeqCst) {
                        sw.store(true, Ordering::SeqCst);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
        }
        until(|| started.load(Ordering::SeqCst) > 0);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(started.load(Ordering::SeqCst), 1, "worker 0 is reserved");
        // a visible job runs at once on the reserved worker
        let ran = Arc::new(AtomicBool::new(false));
        let r = ran.clone();
        s.submit(Priority::Visible, move |_| r.store(true, Ordering::SeqCst));
        // not stuck behind the prefetch, which goes on for much longer
        until(|| ran.load(Ordering::SeqCst));
        s.cancel_priority(Priority::Background);
        assert!(s.wait_idle(Duration::from_secs(3)));
        assert!(saw.load(Ordering::SeqCst), "the running job saw its token");
        assert_eq!(
            started.load(Ordering::SeqCst),
            1,
            "the queued one never started"
        );
    }

    #[test]
    fn a_cancelled_queued_job_never_runs_and_a_panic_does_not_kill_the_worker() {
        let s = Scheduler::new(1, Duration::from_millis(0));
        let n = Arc::new(AtomicUsize::new(0));
        s.submit(Priority::Visible, |_| panic!("boom"));
        let n2 = n.clone();
        let h = s.submit(Priority::Background, move |_| {
            n2.fetch_add(1, Ordering::SeqCst);
        });
        h.cancel();
        let n3 = n.clone();
        s.submit(Priority::Background, move |_| {
            n3.fetch_add(10, Ordering::SeqCst);
        });
        assert!(s.wait_idle(Duration::from_secs(2)));
        assert_eq!(n.load(Ordering::SeqCst), 10);
    }
}
