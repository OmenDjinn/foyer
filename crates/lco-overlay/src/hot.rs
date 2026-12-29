//! Hot settings in the guide over a game (Theme API 1.35): the PC's volume and the screens' brightness on the System
//! tab, the game's own volume on the player's tab. The rows and their steps are `lco_core::hot`, the programs
//! `lco_desktop::hot`; this file keeps what is known for the loop of the overlay: it reads off the loop's thread, shows a
//! step at once and hands it to the worker.

use lco_core::hot::{self as hs, Change, State};
use lco_desktop::hot::{self as sys, Backend};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// While the guide is up the values are read again this often.
const AGAIN: Duration = Duration::from_secs(2);
/// A read that is on its way is looked for this often.
const SOON: Duration = Duration::from_millis(30);
/// The guide waits this long at most for the first read, so that its rows are there with its first picture.
const FIRST: Duration = Duration::from_millis(120);
/// After a step no read starts for this long: the worker has to tell the system first (a screen takes its time), and a
/// read before that would put the old value back into the row.
const SETTLE: Duration = Duration::from_secs(1);
/// When the guide closes, its last steps have this long to be made.
const LAST: Duration = Duration::from_millis(800);

pub struct Hot {
    backend: Arc<dyn Backend>,
    worker: Option<sys::Worker>,
    state: State,
    /// the pids of the windows of the game the guide is over; `None`: no game is known
    roots: Option<Vec<i32>>,
    /// a read on its way, and the count of changes when it started
    reading: Option<(mpsc::Receiver<State>, u64)>,
    /// counts the changes made here: a read that started before the last one has the old value
    serial: u64,
    next_read: Instant,
    /// a change did not work: what the row says is not so, read again
    failed: Arc<AtomicBool>,
}

impl Hot {
    /// Starts the first read. `roots`: `RunningGame::window_pids` of the game, `None` without one.
    pub fn new(roots: Option<Vec<i32>>, now: Instant) -> Hot {
        Hot::with(sys::select_backend(), roots, now)
    }

    pub fn with(backend: Arc<dyn Backend>, roots: Option<Vec<i32>>, now: Instant) -> Hot {
        let mut h = Hot {
            backend,
            worker: None,
            state: State::default(),
            roots,
            reading: None,
            serial: 0,
            next_read: now,
            failed: Arc::new(AtomicBool::new(false)),
        };
        h.read(now);
        h
    }

    pub fn state(&self) -> State {
        self.state
    }

    fn read(&mut self, now: Instant) {
        self.next_read = now + AGAIN;
        if self.backend.instant() {
            self.state = sys::read_roots(&*self.backend, self.roots.as_deref());
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (b, roots) = (self.backend.clone(), self.roots.clone());
        std::thread::spawn(move || {
            let _ = tx.send(sys::read_roots(&*b, roots.as_deref()));
        });
        self.reading = Some((rx, self.serial));
    }

    /// Take the answer of a read when it is there; true when the rows have to be written again.
    fn take(&mut self) -> bool {
        let Some((rx, serial)) = &self.reading else {
            return false;
        };
        match rx.try_recv() {
            Ok(s) => {
                let fresh = *serial == self.serial;
                self.reading = None;
                if !fresh {
                    // a step was made while it ran: what it read is older than the row (`change` set the next read)
                    return false;
                }
                let changed = s != self.state;
                self.state = s;
                changed
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.reading = None;
                false
            }
        }
    }

    /// Wait for the first read, [`FIRST`] at most.
    pub fn settle(&mut self) {
        if let Some((rx, _)) = &self.reading
            && let Ok(s) = rx.recv_timeout(FIRST)
        {
            self.state = s;
            self.reading = None;
        }
    }

    /// Once per turn of the loop: true when the rows have to be written again.
    pub fn tick(&mut self, now: Instant) -> bool {
        let changed = self.take();
        if self.failed.swap(false, Ordering::SeqCst) {
            self.serial += 1;
            self.next_read = now;
        }
        if self.reading.is_none() && now >= self.next_read {
            let before = self.state;
            self.read(now);
            return changed || self.state != before;
        }
        changed
    }

    /// When the loop should come back for this.
    pub fn wake(&self, now: Instant) -> Instant {
        if self.reading.is_some() {
            now + SOON
        } else {
            self.next_read
        }
    }

    fn change(&mut self, next: State, c: Change) {
        self.serial += 1;
        self.state = next;
        self.next_read = Instant::now() + SETTLE;
        let roots = self.roots.clone().unwrap_or_default();
        if self.backend.instant() {
            let _ = sys::apply_roots(&*self.backend, c, &roots);
            return;
        }
        let (b, failed) = (self.backend.clone(), self.failed.clone());
        self.worker
            .get_or_insert_with(|| {
                sys::Worker::start(b, move |_| failed.store(true, Ordering::SeqCst))
            })
            .send(c, roots);
    }

    /// The guide closes and its process ends: the last steps are made first, or they would be lost with it.
    pub fn finish(&self) {
        if let Some(w) = &self.worker {
            w.finish(LAST);
        }
    }

    /// `GuideMenu.nudge`: true when the row changed.
    pub fn nudge(&mut self, id: &str, dir: i32) -> bool {
        match hs::nudge(&self.state, id, dir) {
            Some((next, c)) => {
                self.change(next, c);
                true
            }
            None => false,
        }
    }

    /// A on a hot row: true when the row changed.
    pub fn press(&mut self, id: &str) -> bool {
        match hs::press(&self.state, id) {
            Some((next, c)) => {
                self.change(next, c);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_core::hot::{GameSound, Level};

    fn fake(roots: Option<Vec<i32>>) -> Hot {
        Hot::with(Arc::new(sys::Fake::default()), roots, Instant::now())
    }

    #[test]
    fn the_first_read_is_there_and_steps_show_at_once() {
        let mut h = fake(Some(vec![]));
        assert_eq!(
            h.state(),
            State {
                volume: Some(Level {
                    pct: 65,
                    muted: false
                }),
                brightness: Some(80),
                game: GameSound::Level(100),
                ..State::default()
            }
        );
        assert!(h.nudge(hs::VOLUME, 1));
        assert!(h.nudge(hs::BRIGHTNESS, -1));
        assert!(h.nudge(hs::GAME_VOLUME, -1));
        // at its top already, and a row that is no hot row
        assert!(!h.nudge(hs::GAME_VOLUME, 0));
        assert!(!h.nudge("nav.home", 1));
        assert_eq!(
            h.state().volume,
            Some(Level {
                pct: 70,
                muted: false
            })
        );
        assert_eq!(h.state().brightness, Some(75));
        assert_eq!(h.state().game, GameSound::Level(95));
        // A mutes the volume and is nothing on the others
        assert!(h.press(hs::VOLUME));
        assert!(!h.press(hs::BRIGHTNESS));
        assert_eq!(
            h.state().volume,
            Some(Level {
                pct: 70,
                muted: true
            })
        );
        // the next read finds what the steps left
        let later = Instant::now() + AGAIN + Duration::from_millis(1);
        assert!(!h.tick(later), "the read says what the rows say");
        assert_eq!(h.state().brightness, Some(75));
    }

    #[test]
    fn without_a_game_there_is_no_game_volume() {
        let h = fake(None);
        assert_eq!(h.state().game, GameSound::NoGame);
        assert!(hs::player_rows(&h.state()).is_empty());
        assert_eq!(hs::system_rows(&h.state()).len(), 2);
    }

    #[test]
    fn the_loop_comes_back_for_the_next_read() {
        let now = Instant::now();
        let h = Hot::with(Arc::new(sys::Fake::default()), None, now);
        assert_eq!(h.wake(now), now + AGAIN);
    }
}
