//! Foyer's side of a version that is a program of its own. When that program does not do its work, what is built in answers, and
//! whoever listens hears of it: a new version then goes back (docs/components.md, "The trial"). SPDX-License-Identifier: GPL-3.0-only

use crate::{Ask, Host, INTERFACE, No, Set, answer};
use lco_link::Proc;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, mpsc};
use std::time::{Duration, Instant};

/// It may think so long without a word.
const THINKS: Duration = Duration::from_secs(20);
/// One that failed is left alone for a while: what is built in does its work.
const RESTS: Duration = Duration::from_secs(60);

type Calls = Arc<Mutex<HashMap<u64, mpsc::Sender<Value>>>>;

struct Running {
    program: PathBuf,
    proc: Proc,
    calls: Calls,
    next: AtomicU64,
    /// it was said that it works
    worked: AtomicBool,
}

#[derive(Default)]
struct State {
    running: Option<Arc<Running>>,
    rests: Option<(PathBuf, Instant)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    running: None,
    rests: None,
});

type Heard = Box<dyn Fn(Result<(), String>) + Send + Sync>;
static HEARD: OnceLock<Heard> = OnceLock::new();

/// Who hears whether the program does its work: once after each start that it does, and every time that it does not. On other threads.
pub fn listen(f: impl Fn(Result<(), String>) + Send + Sync + 'static) {
    let _ = HEARD.set(Box::new(f));
}

fn say(r: Result<(), String>) {
    if let Some(f) = HEARD.get() {
        f(r);
    }
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The program that runs, or a new one.
fn running(program: &Path) -> Result<Arc<Running>, String> {
    // (whoever asks meanwhile waits for the same one)
    let mut s = held(&STATE);
    let fits = |r: &&Arc<Running>| r.program == program && r.proc.alive();
    if let Some(r) = s.running.as_ref().filter(fits) {
        return Ok(r.clone());
    }
    s.running = None;
    let calls = Calls::default();
    let c = calls.clone();
    let proc = Proc::start(
        program,
        INTERFACE,
        |_| {},
        move |v| match v {
            Some(v) => {
                let id = v["id"].as_u64().unwrap_or(0);
                if let Some(tx) = held(&c).get(&id) {
                    let _ = tx.send(v);
                }
            }
            // nobody gets an answer any more
            None => held(&c).clear(),
        },
    )?;
    let r = Arc::new(Running {
        program: program.into(),
        proc,
        calls,
        next: AtomicU64::new(1),
        worked: AtomicBool::new(false),
    });
    s.running = Some(r.clone());
    Ok(r)
}

/// Why nothing came through.
enum Lost {
    /// it ended, maybe because it had nothing to do just before
    Ended,
    Bad(String),
}

impl Running {
    fn call(&self, host: &dyn Host, what: &str, with: &Value) -> Result<Result<Value, No>, Lost> {
        let id = self.next.fetch_add(1, SeqCst);
        let (tx, rx) = mpsc::channel();
        held(&self.calls).insert(id, tx);
        let r = self.talk(id, &rx, host, what, with);
        held(&self.calls).remove(&id);
        r
    }

    fn talk(
        &self,
        id: u64,
        rx: &mpsc::Receiver<Value>,
        host: &dyn Host,
        what: &str,
        with: &Value,
    ) -> Result<Result<Value, No>, Lost> {
        let tell = |v: Value| self.proc.say(&v).map_err(|_| Lost::Ended);
        tell(json!({"id": id, "do": what, "with": with}))?;
        // (it may have ended before the question was on the list)
        if !self.proc.alive() {
            return Err(Lost::Ended);
        }
        let mut word = Instant::now();
        loop {
            if host.stopped() {
                let _ = tell(json!({"id": id, "stop": true}));
                return Ok(Err(No::Stopped));
            }
            let mut v = match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(v) => v,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Lost::Ended),
                Err(mpsc::RecvTimeoutError::Timeout) if word.elapsed() > THINKS => {
                    return Err(Lost::Bad("it does not answer".into()));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
            };
            let got = if let Some(done) = v.get_mut("done") {
                if let Some(no) = done.get_mut("no") {
                    let no = serde_json::from_value(no.take());
                    return Ok(Err(no.map_err(|e| Lost::Bad(e.to_string()))?));
                }
                return Ok(Ok(done["ok"].take()));
            } else if let Some(a) = v.get_mut("ask") {
                let a: Ask = serde_json::from_value(a.take())
                    .map_err(|e| Lost::Bad(format!("a question that is none: {e}")))?;
                Some(match host.send(&a) {
                    Ok(t) => json!({"ok": t}),
                    Err(no) => json!({"no": no}),
                })
            } else if let Some(name) = v["kept"].as_str() {
                Some(json!({"ok": host.kept(name)}))
            } else if let Some([name, k, ttl]) = v["keep"].as_array().map(Vec::as_slice) {
                if let (Some(name), Some(ttl)) = (name.as_str(), ttl.as_i64()) {
                    host.keep(name, k, ttl);
                }
                None
            } else {
                if let Some(t) = v.get_mut("tell") {
                    host.tell(t.take());
                }
                None
            };
            if let Some(got) = got {
                tell(json!({"id": id, "got": got}))?;
            }
            word = Instant::now();
        }
    }
}

/// [`answer`] by that version; by what is built in when it cannot.
pub fn ask<T: DeserializeOwned>(
    set: &Set,
    host: &dyn Host,
    what: &str,
    with: &Value,
) -> Result<T, No> {
    let own = || {
        let v = answer(host, what, with)?;
        serde_json::from_value(v).map_err(|e| No::Other(e.to_string()))
    };
    let Some(program) = &set.program else {
        return own();
    };
    let rests = |r: &(PathBuf, Instant)| r.0 == *program && r.1.elapsed() < RESTS;
    if held(&STATE).rests.as_ref().is_some_and(rests) {
        return own();
    }
    match through(program, host, what, with) {
        Ok(r) => r,
        Err(why) => {
            {
                let mut s = held(&STATE);
                s.rests = Some((program.clone(), Instant::now()));
                s.running = None;
            }
            say(Err(why));
            own()
        }
    }
}

fn through<T: DeserializeOwned>(
    program: &Path,
    host: &dyn Host,
    what: &str,
    with: &Value,
) -> Result<Result<T, No>, String> {
    let mut again = true;
    loop {
        let r = running(program)?;
        match r.call(host, what, with) {
            Ok(Ok(v)) => {
                let v = serde_json::from_value(v)
                    .map_err(|e| format!("its answer to {what} is not understood: {e}"))?;
                if !r.worked.swap(true, SeqCst) {
                    say(Ok(()));
                }
                return Ok(Ok(v));
            }
            Ok(Err(no)) => return Ok(Err(no)),
            Err(Lost::Ended) if again => again = false,
            Err(Lost::Ended) => return Err("it stopped in the middle of its work".into()),
            Err(Lost::Bad(e)) => return Err(e),
        }
    }
}
