//! The Share tab of the guide over a game (Theme API 1.25): its rows, and what they do without closing the guide. The
//! words and the work are in [`lco_core::share`]; the console knows the recorder when the guide opens (the snapshot), and
//! this process asks it again every second while the guide is up. SPDX-License-Identifier: GPL-3.0-only
use crate::globals::Pictures;
use lco_core::guide::{GuideSnapshot, Notice};
use lco_core::guide_pictures::{Shape, Size, Sizes};
use lco_core::notices::Told;
use lco_core::share::{self as sh, Recorder};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A notice stands this long.
const NOTICE_MS: u32 = 2600;
/// The recorder is asked how it is this often.
const POLL: Duration = Duration::from_secs(1);
/// A recorder that did not start is asked again this often (the console may have started it again).
const POLL_FAILED: Duration = Duration::from_secs(3);
/// How long a poll may take.
const POLL_WAIT: Duration = Duration::from_millis(300);
/// The state after a poll (the console's rule, shared): one miss changes nothing; a miss while a row runs does not
/// count at all.
pub(crate) use lco_core::share::after_poll;

/// The longest the closing guide waits for a row that is still working (a long clip is written to disk).
pub(crate) const LEAVE_WAIT: Duration = Duration::from_secs(60);

/// May the process exit now? Not while a row works (its file is still in `.incoming` and the thread would die before
/// the move), unless it has taken longer than [`LEAVE_WAIT`] since the close began.
pub(crate) fn may_exit(busy: bool, waited: Duration) -> bool {
    !busy || waited >= LEAVE_WAIT
}

/// What a picked row needs from the loop.
#[derive(Debug, PartialEq, Eq)]
pub enum Pick {
    /// nothing (busy, off, or not a Share row)
    Nothing,
    /// started on a thread; the answer comes through [`Share::tick`]
    Started,
    /// a screenshot with no recorder: the loop hides its surface and calls [`Share::shoot`]
    Shoot,
}

pub struct Share {
    facts: sh::Facts,
    job: Option<mpsc::Receiver<sh::act::Done>>,
    poll: Option<mpsc::Receiver<Option<sh::Status>>>,
    polled: Instant,
    misses: u32,
    notice_until: Option<Instant>,
    serial: u64,
    /// the theme has a list of notices (1.49), and how large it draws their pictures: a capture is one of them
    told: Option<Pictures>,
}

/// The picture of a capture that was just saved is made before anybody hears of it: the loop only reads it.
fn make_picture(pics: Option<&Pictures>, d: &sh::act::Done) {
    make(pics, d, |s| [s.notice, None]);
}

/// Those of its card, for the next time the guide opens. Nobody waits for them.
fn make_card(pics: Option<&Pictures>, d: &sh::act::Done) {
    make(pics, d, |s| [s.card, s.wide]);
}

fn make(pics: Option<&Pictures>, d: &sh::act::Done, sizes: fn(&Sizes) -> [Option<Size>; 2]) {
    if let Some(p) = pics
        && let (Some(store), Some(file)) = (&p.store, &d.file)
    {
        for (w, h) in sizes(&p.sizes).into_iter().flatten() {
            let _ = store.make(file, Shape::Fill(w, h));
        }
    }
}

impl Share {
    pub fn new(snap: Option<&GuideSnapshot>) -> Option<Share> {
        let facts = snap?.share.clone()?;
        Some(Share {
            facts,
            job: None,
            poll: None,
            polled: Instant::now(),
            misses: 0,
            notice_until: None,
            serial: 0,
            told: None,
        })
    }

    /// For a theme with a list of notices (1.49), whose guide draws its pictures as `pics` says.
    pub fn keep_notices(&mut self, pics: &Pictures) {
        self.told = Some(pics.clone());
    }

    /// What there is for that list: the capture that was saved.
    pub fn told(&self, d: &sh::act::Done) -> Option<Told> {
        self.told.as_ref()?;
        let file = d.file.as_deref().filter(|_| d.ok)?;
        Some(Told::capture(&self.facts.game_name, &d.toast, file))
    }

    /// Where the captures are: the pictures and the videos folder.
    pub fn dirs(&self) -> (PathBuf, PathBuf) {
        (self.facts.pictures.clone(), self.facts.videos.clone())
    }

    /// The name of the game: its captures are saved under it.
    pub fn game(&self) -> &str {
        &self.facts.game_name
    }

    pub fn rows(&self) -> Vec<sh::Row> {
        sh::rows(&self.facts.state())
    }

    /// The same rows as the guide shows them: three, and the ones under "Save gameplay" (`dropdown` false: a theme
    /// older than 1.34, every row in the tab).
    pub fn menu(&self, dropdown: bool) -> sh::Menu {
        sh::menu_for(&self.facts.state(), dropdown)
    }

    fn up(&self) -> bool {
        matches!(self.facts.recorder, Recorder::Running(_))
    }

    /// A recorder that may answer: running, starting, gone silent, or failed (asked again now and then).
    fn polls(&self) -> bool {
        matches!(
            self.facts.recorder,
            Recorder::Running(_) | Recorder::Starting | Recorder::Silent | Recorder::Failed
        )
    }

    fn every(&self) -> Duration {
        if self.facts.recorder == Recorder::Failed {
            POLL_FAILED
        } else {
            POLL
        }
    }

    fn ctx(&self) -> sh::act::Ctx<'_> {
        sh::act::Ctx {
            socket: &self.facts.socket,
            game: &self.facts.game_name,
            pictures: &self.facts.pictures,
            videos: &self.facts.videos,
            program: &self.facts.program,
            output: &self.facts.output,
        }
    }

    /// A Share row was picked.
    pub fn invoke(&mut self, id: &str) -> Pick {
        if !id.starts_with("share.") || self.job.is_some() {
            return Pick::Nothing;
        }
        if !self.rows().iter().any(|r| r.id == id && r.enabled) {
            return Pick::Nothing;
        }
        if id == "share.shot" && !self.up() {
            return Pick::Shoot;
        }
        let (tx, rx) = mpsc::channel();
        let (id, f) = (id.to_string(), self.facts.clone());
        let pics = self.told.clone();
        std::thread::spawn(move || {
            let ctx = sh::act::Ctx {
                socket: &f.socket,
                game: &f.game_name,
                pictures: &f.pictures,
                videos: &f.videos,
                program: &f.program,
                output: &f.output,
            };
            let d = sh::act::run(&id, &ctx, None);
            make_picture(pics.as_ref(), &d);
            let _ = tx.send(d.clone());
            make_card(pics.as_ref(), &d);
        });
        self.job = Some(rx);
        Pick::Started
    }

    /// The one-shot screenshot (no recorder): `hidden` was called after the loop took its surface off the screen; this
    /// blocks for at most about 3 s and the loop shows the surface again afterwards.
    pub fn shoot(&mut self) -> sh::act::Done {
        let nop = || {};
        let hooks = sh::act::Hooks {
            hide: &nop,
            show: &nop,
        };
        let d = sh::act::run("share.shot", &self.ctx(), Some(&hooks));
        make_picture(self.told.as_ref(), &d);
        let (pics, done) = (self.told.clone(), d.clone());
        std::thread::spawn(move || make_card(pics.as_ref(), &done));
        d
    }

    /// The notice for an answer, to show now.
    pub fn notice(&mut self, d: &sh::act::Done, now: Instant) -> Notice {
        self.notice_until = Some(now + Duration::from_millis(u64::from(NOTICE_MS) + 600));
        self.serial += 1;
        let kind = if d.ok { "ok" } else { "error" };
        match self.told(d) {
            Some(t) => t.notice(NOTICE_MS),
            None => Notice::new(&d.toast, "", kind, NOTICE_MS),
        }
    }

    /// Collect what came back. Returns (the answer of a row, the rows changed).
    pub fn tick(&mut self, now: Instant) -> (Option<sh::act::Done>, bool) {
        let mut done = None;
        let mut changed = false;
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(d) => {
                    self.job = None;
                    done = Some(d);
                    // what the row did shows in the status
                    self.polled = now - POLL;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.job = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.poll {
            match rx.try_recv() {
                Ok(st) => {
                    self.poll = None;
                    let (new, misses) =
                        after_poll(&self.facts.recorder, self.misses, st, self.job.is_some());
                    self.misses = misses;
                    if new != self.facts.recorder {
                        self.facts.recorder = new;
                        changed = true;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.poll = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.poll.is_none()
            && self.job.is_none()
            && self.polls()
            && now.duration_since(self.polled) >= self.every()
        {
            self.polled = now;
            let socket = self.facts.socket.clone();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(sh::status(&socket, POLL_WAIT).ok());
            });
            self.poll = Some(rx);
        }
        (done, changed)
    }

    /// Another notice took the place of this one's: it is not this one's to take away.
    pub fn notice_replaced(&mut self) {
        self.notice_until = None;
    }

    /// The notice's time is over (its item goes).
    pub fn notice_over(&mut self, now: Instant) -> bool {
        if self.notice_until.is_some_and(|t| now >= t) {
            self.notice_until = None;
            return true;
        }
        false
    }

    /// When the loop must wake for this.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        let mut w: Vec<Instant> = self.notice_until.into_iter().collect();
        if self.job.is_some() || self.poll.is_some() {
            w.push(now + Duration::from_millis(50));
        } else if self.polls() {
            w.push(self.polled + self.every());
        }
        w.into_iter().min()
    }

    /// A row is being done (the loop ignores the pick meanwhile, and the process may not exit).
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(rec: Recorder, program: &str) -> sh::Facts {
        sh::Facts {
            recorder: rec,
            kept_seconds: 300,
            socket: "/nonexistent/gsr.sock".into(),
            game_name: "Game".into(),
            pictures: "/tmp/p".into(),
            videos: "/tmp/v".into(),
            output: "DP-1".into(),
            program: program.into(),
        }
    }

    fn share(rec: Recorder, program: &str) -> Share {
        Share {
            facts: facts(rec, program),
            job: None,
            poll: None,
            polled: Instant::now(),
            misses: 0,
            notice_until: None,
            serial: 0,
            told: None,
        }
    }

    #[test]
    fn a_screenshot_with_no_recorder_is_the_one_shot_and_a_clip_is_refused() {
        let mut s = share(Recorder::Off, "/usr/bin/true");
        assert_eq!(s.invoke("share.shot"), Pick::Shoot);
        assert_eq!(s.invoke("share.save.30"), Pick::Nothing);
        assert_eq!(s.invoke("share.save.900"), Pick::Nothing);
        assert_eq!(s.invoke("nav.captures"), Pick::Nothing);
    }

    #[test]
    fn without_the_program_nothing_works() {
        let mut s = share(Recorder::NotInstalled, "");
        assert_eq!(s.invoke("share.shot"), Pick::Nothing);
    }

    #[test]
    fn a_row_runs_on_a_thread_and_its_answer_comes_back_once() {
        let mut s = share(Recorder::Running(sh::Status::default()), "/usr/bin/true");
        // no socket there: the screenshot fails fast with the words of a failure
        assert_eq!(s.invoke("share.save.30"), Pick::Started);
        assert!(s.busy());
        assert_eq!(s.invoke("share.save.15"), Pick::Nothing);
        let t = Instant::now();
        let d = loop {
            let (d, _) = s.tick(Instant::now());
            if let Some(d) = d {
                break d;
            }
            assert!(t.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(!d.ok);
        assert!(!s.busy());
    }

    #[test]
    fn the_process_waits_for_a_working_row_but_not_forever() {
        assert!(may_exit(false, Duration::ZERO));
        assert!(!may_exit(true, Duration::from_secs(5)));
        assert!(may_exit(true, LEAVE_WAIT));
    }

    #[test]
    fn busy_is_not_test_only() {
        let src = include_str!("share.rs");
        let at = src.find("pub fn busy").unwrap();
        assert!(!src[at - 120..at].contains("cfg(test)"));
    }

    fn up_() -> Recorder {
        Recorder::Running(sh::Status::default())
    }

    #[test]
    fn one_missed_poll_changes_nothing_and_three_make_it_silent() {
        let (r, m) = after_poll(&up_(), 0, None, false);
        assert_eq!((&r, m), (&up_(), 1));
        let (r, m) = after_poll(&r, m, None, false);
        assert_eq!((&r, m), (&up_(), 2));
        let (r, m) = after_poll(&r, m, None, false);
        assert_eq!((&r, m), (&Recorder::Silent, 3));
        // it recovers on the first answer
        let (r, m) = after_poll(&r, m, Some(sh::Status::default()), false);
        assert_eq!((&r, m), (&up_(), 0));
    }

    #[test]
    fn a_miss_while_a_row_runs_does_not_count() {
        let (r, m) = after_poll(&up_(), 2, None, true);
        assert_eq!((&r, m), (&up_(), 2));
    }

    #[test]
    fn a_starting_recorder_is_polled_and_becomes_running_when_it_answers() {
        let mut s = share(Recorder::Starting, "/usr/bin/true");
        assert!(s.polls());
        assert!(s.wake(Instant::now()).is_some());
        let (r, _) = after_poll(&s.facts.recorder, 0, Some(sh::Status::default()), false);
        assert_eq!(r, up_());
        // a few misses do not turn it into a failure
        let (r, _) = after_poll(&Recorder::Starting, 3, None, false);
        assert_eq!(r, Recorder::Starting);
        s.facts.recorder = Recorder::Failed;
        assert!(s.polls());
        assert_eq!(s.every(), POLL_FAILED);
        s.facts.recorder = Recorder::Failed;
        let (r, _) = after_poll(&Recorder::Failed, 0, None, false);
        assert_eq!(r, Recorder::Failed);
        let (r, _) = after_poll(&Recorder::Failed, 0, Some(sh::Status::default()), false);
        assert_eq!(r, up_());
        s.facts.recorder = Recorder::Off;
        assert!(!s.polls());
    }

    #[test]
    fn the_notice_goes_after_its_time() {
        let mut s = share(Recorder::Off, "");
        let now = Instant::now();
        let n = s.notice(
            &sh::act::Done {
                toast: "x".into(),
                ok: true,
                file: None,
            },
            now,
        );
        assert_eq!((n.kind.as_str(), n.ms), ("ok", NOTICE_MS));
        assert!(!s.notice_over(now));
        assert!(s.notice_over(now + Duration::from_secs(4)));
        assert!(!s.notice_over(now + Duration::from_secs(5)));
    }
}

#[cfg(test)]
mod source_tests {
    /// The fallback screenshot takes the layer away for good (a new layer needs its own configure and a full first
    /// frame), and a failed `show` leaves the guide instead of leaving the loop with an error.
    #[test]
    fn the_shot_closes_the_surface_and_a_failed_show_leaves() {
        let src = include_str!("lib.rs");
        let at = src.find("share::Pick::Shoot =>").unwrap();
        let end = src[at..].find("route::Route::PowerTab =>").unwrap();
        let body = &src[at..at + end];
        let hide = body.find("surf.hide()").unwrap();
        let close = body.find("surf.close()").unwrap();
        let show = body.find("surf.show(output.as_deref())").unwrap();
        assert!(hide < close && close < show);
        assert!(!body[show..show + 60].contains('?'));
        assert!(body.contains("leave = Some(0)"));
    }
}
