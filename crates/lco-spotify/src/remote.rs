//! Foyer's side: keeps the program of the extension running, hears it and tells it things.

use crate::{Ask, INTERFACE, News, Player, Said, Tell};
use lco_link::Proc;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Whether the program does its work: `Ok` when a player was first looked for, `Err` each time it could not be started or ended by itself.
pub type Health = Arc<dyn Fn(Result<(), String>) + Send + Sync>;

/// After an end that nobody asked for it is started again after these times, and then no more.
const RESTS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(60),
];
/// One that ran so long before begins anew with that.
const LONG: Duration = Duration::from_secs(600);

enum Do {
    Ask(Ask),
    /// another version may be in use, or none
    Again,
    /// what the program of this start said; `None`: it ended
    Heard(u64, Option<Value>),
}

/// The extension, as a player.
pub struct Remote(mpsc::Sender<Do>);

impl Remote {
    /// `find`: the program in use now, `None` when the extension is not installed. `dress`: its surroundings.
    pub fn new(
        find: impl Fn() -> Option<PathBuf> + Send + 'static,
        dress: impl Fn(&mut Command) + Send + 'static,
        said: Said,
        health: Health,
    ) -> Remote {
        let (tx, rx) = mpsc::channel();
        let mut k = Keeper {
            find: Box::new(find),
            dress: Box::new(dress),
            said,
            health,
            back: tx.clone(),
            run: None,
            path: None,
            turn: 0,
            began: Instant::now(),
            ends: 0,
            due: None,
            good: false,
        };
        let made = std::thread::Builder::new()
            .name("nxe-spotify".into())
            .stack_size(512 << 10)
            .spawn(move || {
                k.again();
                loop {
                    let d = match k.due {
                        Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                        None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                    };
                    match d {
                        Ok(d) => k.does(d),
                        Err(mpsc::RecvTimeoutError::Timeout) => k.start(),
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
        if let Err(e) = made {
            tracing::warn!("spotify: no thread: {e}");
        }
        Remote(tx)
    }
}

impl Player for Remote {
    fn again(&self) {
        let _ = self.0.send(Do::Again);
    }
    fn tell(&self, t: Tell) {
        let _ = self.0.send(Do::Ask(Ask::Tell(t)));
    }
    fn lists(&self) {
        let _ = self.0.send(Do::Ask(Ask::Lists));
    }
    fn songs(&self, list: &str) {
        let _ = self.0.send(Do::Ask(Ask::Songs(list.into())));
    }
}

struct Keeper {
    find: Box<dyn Fn() -> Option<PathBuf> + Send>,
    dress: Box<dyn Fn(&mut Command) + Send>,
    said: Said,
    health: Health,
    back: mpsc::Sender<Do>,
    run: Option<Proc>,
    path: Option<PathBuf>,
    /// how often it was started: what an earlier one still says does not count
    turn: u64,
    began: Instant,
    /// so often it ended by itself, one after the other
    ends: usize,
    due: Option<Instant>,
    good: bool,
}

impl Keeper {
    fn does(&mut self, d: Do) {
        match d {
            Do::Ask(a) => {
                let v = serde_json::to_value(&a).unwrap_or_default();
                let told = self.run.as_ref().is_some_and(|p| p.say(&v).is_ok());
                if !told {
                    (self.said)(News::Failed("no player is running".into()));
                }
            }
            Do::Again => self.again(),
            Do::Heard(t, _) if t != self.turn => {}
            Do::Heard(_, Some(v)) => match serde_json::from_value(v) {
                Ok(n) => self.heard(n),
                // (a later program may say more)
                Err(e) => tracing::debug!("spotify: not understood: {e}"),
            },
            Do::Heard(_, None) => {
                self.run = None;
                (self.said)(News::Now(None));
                self.fell("it ended by itself".into());
            }
        }
    }

    fn heard(&mut self, mut n: News) {
        if let News::Now(now) = &mut n {
            if let Some(x) = now {
                x.seen = Some(Instant::now());
            }
            if !self.good {
                self.good = true;
                (self.health)(Ok(()));
            }
        }
        (self.said)(n);
    }

    fn again(&mut self) {
        let path = (self.find)().map(|p| p.canonicalize().unwrap_or(p));
        if path == self.path && self.run.as_ref().is_some_and(Proc::alive) {
            return;
        }
        self.path = path;
        self.turn += 1;
        if self.run.take().is_some() {
            (self.said)(News::Now(None));
        }
        self.ends = 0;
        self.start();
    }

    fn start(&mut self) {
        self.due = None;
        let Some(path) = self.path.clone() else {
            return;
        };
        self.turn += 1;
        self.good = false;
        self.began = Instant::now();
        let (turn, back) = (self.turn, self.back.clone());
        let heard = move |v| {
            let _ = back.send(Do::Heard(turn, v));
        };
        match Proc::start(&path, INTERFACE, |c| (self.dress)(c), heard) {
            Ok(p) => {
                tracing::info!("spotify: version {} is running", p.version);
                self.run = Some(p);
            }
            Err(e) => self.fell(e),
        }
    }

    fn fell(&mut self, why: String) {
        tracing::warn!("spotify: {why}");
        if self.began.elapsed() > LONG {
            self.ends = 0;
        }
        self.due = RESTS.get(self.ends).map(|r| Instant::now() + *r);
        self.ends += 1;
        (self.health)(Err(why));
    }
}
