//! How Foyer talks with the parts of it that are small programs of their own (docs/components.md, "Parts that are programs of ours"):
//! one JSON value per line over stdin and stdout. The program greets first: `{"hello": {"interface": "1.0", "version": "1.2.0"}}`. It
//! ends when its stdin does, so none is left behind when Foyer goes.
//!
//! [`Proc`] is Foyer's side, [`serve`] the program's. SPDX-License-Identifier: GPL-3.0-only

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

/// It has to greet within this time.
const GREETS: Duration = Duration::from_secs(8);
/// It has this long to end by itself.
const ENDS: Duration = Duration::from_secs(2);

/// "1.4" as (1, 4).
pub fn numbers(t: &str) -> Option<(u32, u32)> {
    let (a, b) = t.split_once('.')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// Can a program that knows `ours` work with something that speaks `theirs`? The same major number, and no newer minor one.
pub fn speaks(theirs: &str, ours: (u32, u32)) -> bool {
    numbers(theirs).is_some_and(|(a, b)| a == ours.0 && b <= ours.1)
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A program that was started. It is ended when this is dropped.
pub struct Proc {
    to: Mutex<Option<ChildStdin>>,
    child: Arc<Mutex<Child>>,
    alive: Arc<AtomicBool>,
    /// as it greeted
    pub version: String,
}

impl Proc {
    /// Starts it and waits for its greeting. `heard` gets every line after that, on a thread of its own, and `None` when the program
    /// has ended.
    pub fn start(
        program: &Path,
        ours: (u32, u32),
        dress: impl FnOnce(&mut Command),
        mut heard: impl FnMut(Option<Value>) + Send + 'static,
    ) -> Result<Proc, String> {
        let mut c = Command::new(program);
        dress(&mut c);
        c.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = c
            .spawn()
            .map_err(|e| format!("it cannot be started: {e}"))?;
        let (to, from) = (child.stdin.take(), child.stdout.take());
        let child = Arc::new(Mutex::new(child));
        let alive = Arc::new(AtomicBool::new(true));
        let (greet, greeted) = mpsc::channel();
        let (c2, a2) = (child.clone(), alive.clone());
        std::thread::Builder::new()
            .name("lco-link".into())
            .stack_size(256 << 10)
            .spawn(move || {
                let mut greet = Some(greet);
                for l in BufReader::new(from.expect("it is piped")).split(b'\n') {
                    // (what is no JSON is some library talking)
                    let Some(v) = l.ok().map(|l| serde_json::from_slice::<Value>(&l).ok()) else {
                        break;
                    };
                    match (v, &greet) {
                        (Some(v), Some(g)) if v["hello"].is_object() => {
                            let _ = g.send(v["hello"].clone());
                            greet = None;
                        }
                        (Some(v), None) => heard(Some(v)),
                        _ => {}
                    }
                }
                a2.store(false, SeqCst);
                end(&c2);
                if greet.is_none() {
                    heard(None);
                }
            })
            .map_err(|e| e.to_string())?;
        let mut p = Proc {
            to: Mutex::new(to),
            child,
            alive,
            version: String::new(),
        };
        let hello = greeted.recv_timeout(GREETS).map_err(|e| match e {
            mpsc::RecvTimeoutError::Timeout => "it does not answer".to_string(),
            mpsc::RecvTimeoutError::Disconnected => "it ended at once".to_string(),
        })?;
        let speaks_as = hello["interface"].as_str().unwrap_or("");
        if !speaks(speaks_as, ours) {
            return Err(format!("it speaks the interface {speaks_as}"));
        }
        p.version = hello["version"].as_str().unwrap_or("").to_string();
        Ok(p)
    }

    /// Tells it something. An error: it is no longer there.
    pub fn say(&self, v: &Value) -> Result<(), String> {
        let mut to = held(&self.to);
        let w = to.as_mut().ok_or("it has ended")?;
        line(w, v).map_err(|e| {
            self.alive.store(false, SeqCst);
            e.to_string()
        })
    }

    pub fn alive(&self) -> bool {
        self.alive.load(SeqCst)
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        // its end of the line; the thread that listens sees it out
        held(&self.to).take();
        if self.alive.swap(false, SeqCst) {
            let child = self.child.clone();
            let _ = std::thread::Builder::new()
                .name("lco-link-end".into())
                .stack_size(64 << 10)
                .spawn(move || end(&child));
        }
    }
}

/// Waits for its end, and makes one of it when it takes too long.
fn end(child: &Mutex<Child>) {
    let from = Instant::now();
    loop {
        let mut c = held(child);
        match c.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) if from.elapsed() > ENDS => {
                let _ = c.kill();
                let _ = c.wait();
                return;
            }
            Ok(None) => {}
        }
        drop(c);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn line(w: &mut impl Write, v: &Value) -> std::io::Result<()> {
    let mut b = serde_json::to_vec(v)?;
    b.push(b'\n');
    w.write_all(&b)?;
    w.flush()
}

/// The program's voice, for all its threads.
#[derive(Clone, Default)]
pub struct Voice(Arc<Mutex<()>>);

impl Voice {
    pub fn say(&self, v: &Value) {
        let _one = held(&self.0);
        // nobody listens any more: the end of stdin says so too
        let _ = line(&mut std::io::stdout().lock(), v);
    }
}

/// The program's side: greets, and gives every line to `heard` until Foyer has gone.
pub fn serve(voice: &Voice, interface: &str, version: &str, mut heard: impl FnMut(Value)) {
    voice.say(&json!({"hello": {"interface": interface, "version": version}}));
    for l in std::io::stdin().lock().split(b'\n') {
        let Ok(l) = l else { return };
        if let Ok(v) = serde_json::from_slice(&l) {
            heard(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program of a few lines of shell.
    fn start(script: &str) -> Result<(Proc, mpsc::Receiver<Option<Value>>), String> {
        let (tx, rx) = mpsc::channel();
        let script = script.to_string();
        let p = Proc::start(
            Path::new("/bin/sh"),
            (1, 2),
            move |c| {
                c.args(["-c", &script]);
            },
            move |v| {
                let _ = tx.send(v);
            },
        )?;
        Ok((p, rx))
    }
    const HELLO: &str = r#"echo '{"hello":{"interface":"1.1","version":"9"}}';"#;

    #[test]
    fn it_greets_is_told_things_and_ends_with_its_line() {
        let (p, rx) = start(&format!("echo noise; {HELLO} echo more noise; cat")).unwrap();
        assert_eq!((p.version.as_str(), p.alive()), ("9", true));
        p.say(&json!({"a": 1})).unwrap();
        let wait = Duration::from_secs(10);
        assert_eq!(rx.recv_timeout(wait), Ok(Some(json!({"a": 1}))));
        let child = p.child.clone();
        drop(p);
        assert_eq!(rx.recv_timeout(wait), Ok(None));
        assert!(held(&child).try_wait().unwrap().is_some());
    }

    #[test]
    fn one_that_is_not_right_is_no_program_of_ours() {
        for (script, says) in [
            ("exit 1", "ended at once"),
            (
                r#"echo '{"hello":{"interface":"1.3"}}'; cat"#,
                "interface 1.3",
            ),
            (
                r#"echo '{"hello":{"interface":"2.0"}}'; cat"#,
                "interface 2.0",
            ),
            (r#"echo '{"hello":{}}'; cat"#, "interface"),
        ] {
            let e = start(script).err().expect("a no");
            assert!(e.contains(says), "{e}");
        }
        let none = Proc::start(Path::new("/no/such"), (1, 0), |_| {}, |_| {});
        assert!(none.err().unwrap().contains("cannot be started"));
    }

    #[test]
    fn its_end_is_heard_and_nothing_can_be_said_then() {
        let (p, rx) = start(&format!("{HELLO} exit 3")).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(None));
        assert!(!p.alive());
        assert!(p.say(&json!(1)).is_err());
    }

    #[test]
    fn one_that_does_not_go_is_ended() {
        let (p, rx) = start(&format!("{HELLO} exec sleep 60 0<&-")).unwrap();
        let t = Instant::now();
        drop(p);
        assert_eq!(rx.recv_timeout(Duration::from_secs(20)), Ok(None));
        assert!(t.elapsed() < Duration::from_secs(10));
    }
}
