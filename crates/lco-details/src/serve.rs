//! The program `foyer-details`: [`crate::answer`] for a Foyer at the other end of stdin and stdout. Every question has a thread of its
//! own, so a slow page holds up none of the others. SPDX-License-Identifier: GPL-3.0-only

use crate::{Ask, Host, No, Set, answer_with};
use lco_link::Voice;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

/// It ends after so long without a question.
const IDLE: Duration = Duration::from_secs(60);
/// The least: a test may want it sooner.
const ENV_IDLE: &str = "FOYER_DETAILS_IDLE_MS";

/// Foyer, as one question sees it.
struct Far {
    id: u64,
    voice: Voice,
    got: mpsc::Receiver<Value>,
    stop: Arc<AtomicBool>,
}

impl Far {
    /// Asks, and waits for the answer.
    fn ask(&self, key: &str, v: Value) -> Result<Value, No> {
        if self.stopped() {
            return Err(No::Stopped);
        }
        self.voice.say(&json!({"id": self.id, key: v}));
        let mut got = self.got.recv().map_err(|_| No::Stopped)?;
        match got.get_mut("no") {
            Some(no) => {
                Err(serde_json::from_value(no.take()).unwrap_or_else(|e| No::Other(e.to_string())))
            }
            None => Ok(got["ok"].take()),
        }
    }
}

impl Host for Far {
    fn send(&self, ask: &Ask) -> Result<String, No> {
        match self.ask("ask", json!(ask))? {
            Value::String(t) => Ok(t),
            _ => Err(No::Other("no text came".into())),
        }
    }
    fn kept(&self, name: &str) -> Option<(Value, bool)> {
        serde_json::from_value(self.ask("kept", json!(name)).ok()?).ok()?
    }
    fn keep(&self, name: &str, v: &Value, ttl_s: i64) {
        self.voice
            .say(&json!({"id": self.id, "keep": [name, v, ttl_s]}));
    }
    fn tell(&self, v: Value) {
        self.voice.say(&json!({"id": self.id, "tell": v}));
    }
    fn stopped(&self) -> bool {
        self.stop.load(SeqCst)
    }
}

type Open = Arc<
    Mutex<(
        HashMap<u64, (mpsc::Sender<Value>, Arc<AtomicBool>)>,
        Instant,
    )>,
>;

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Until Foyer has gone, or nothing was asked for a while.
pub fn run() {
    let idle = std::env::var(ENV_IDLE).ok().and_then(|t| t.parse().ok());
    let idle = idle.map_or(IDLE, Duration::from_millis);
    let open: Open = Arc::new(Mutex::new((HashMap::new(), Instant::now())));
    let (voice, o) = (Voice::default(), open.clone());
    std::thread::spawn(move || {
        loop {
            std::thread::sleep((idle / 4).max(Duration::from_millis(20)));
            let o = held(&o);
            if o.0.is_empty() && o.1.elapsed() >= idle {
                std::process::exit(0);
            }
        }
    });
    let me = Set::mine();
    lco_link::serve(&voice.clone(), &me.interface, &me.version, |mut v| {
        let Some(id) = v["id"].as_u64() else { return };
        if let Some(what) = v["do"].as_str().map(str::to_string) {
            let (tx, rx) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            held(&open).0.insert(id, (tx, stop.clone()));
            let (with, open, voice) = (v["with"].take(), open.clone(), voice.clone());
            let me2 = me.clone();
            std::thread::spawn(move || {
                let far = Far {
                    id,
                    voice: voice.clone(),
                    got: rx,
                    stop,
                };
                let done = match answer_with(&me2, &far, &what, &with) {
                    Ok(v) => json!({"ok": v}),
                    Err(no) => json!({"no": no}),
                };
                {
                    let mut o = held(&open);
                    o.0.remove(&id);
                    o.1 = Instant::now();
                }
                voice.say(&json!({"id": id, "done": done}));
            });
        } else if v["stop"].as_bool() == Some(true) {
            // what it waits for does not come any more
            if let Some((_, stop)) = held(&open).0.remove(&id) {
                stop.store(true, SeqCst);
            }
        } else if let Some((tx, _)) = held(&open).0.get(&id) {
            let _ = tx.send(v["got"].take());
        }
    });
}
