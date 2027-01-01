//! Share (Theme API 1.25): the recorder that keeps the last minutes of the running game, the pause that follows the
//! game's "away" state, the rows of the Share tab and what they do. The words, the arguments and the work behind a row
//! are in [`lco_core::share`]; this file owns the process and tells it when. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::game_halt::Witness;
use lco_core::share::{self as sh, Recorder};
use lco_core::ui_words::tr;
use lco_parts::parts::RECORDER;
use std::os::unix::process::CommandExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A recorder that ends this soon after it started with the Vulkan encoder is started again with the plain one.
const EARLY: Duration = Duration::from_secs(5);
/// The pause is asked for and waited for this long.
const PAUSE_WAIT: Duration = Duration::from_millis(200);
/// The resume waits longer: a game that comes back must not be recorded as paused.
const RESUME_WAIT: Duration = Duration::from_millis(1000);
/// Until the first answer the recorder is asked this often.
const FAST: Duration = Duration::from_millis(150);
/// Afterwards, while the guide or the overlay is up.
const SLOW: Duration = Duration::from_secs(1);
/// A recorder that does not answer for this long after its start is asked at the slow pace only.
const START_KEEN: Duration = Duration::from_secs(30);
/// After a lost pause or resume the polls go on this long, so that the next answer repairs it.
const RETRY_KEEN: Duration = Duration::from_secs(5);
/// A recorder that was told to stop gets this long before it is killed.
const STOP_WAIT: Duration = Duration::from_secs(3);
/// The recorder of the Foyer before this one gets this long to write its last clip.
const LEFT_WAIT: Duration = Duration::from_secs(10);
/// The recorder's own messages, kept in one file of at most this size (the old one is kept once).
const LOG_MAX: u64 = 64 * 1024;
/// A recorder that ran this long before it ended ran well: the next start counts its restarts from nought.
const STABLE: Duration = Duration::from_secs(300);
/// The waits before a recorder that ended in the middle of a game is started again; after the last one it is given up
/// until the game or the settings change.
const BACKOFF: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
];
/// After a pause or resume that was answered the recorder is asked this long more, so that its own word confirms it.
const VERIFY_KEEN: Duration = Duration::from_secs(10);
/// A recorder younger than this is started again when the game's sound is found (its wine program, its stream's
/// name): little is lost. An older one keeps its ring, and its sound as it was.
const RESOUND: Duration = Duration::from_secs(60);
/// The game's sound streams are looked for this many times, these many seconds after the recorder's start.
const APP_LOOKS: [u64; 6] = [1, 3, 6, 12, 25, 50];
/// A start takes its time (the capture, the encoder): a poll without an answer is no miss before this.
const STARTING_GRACE: Duration = Duration::from_secs(15);
/// How long the notice of a quick save stands over the game.
const QUICK_NOTICE_MS: u32 = 2600;

/// The name PipeWire gives the sound of the processes `pids`, asked now (two `pactl` runs); `None`: no stream yet or no
/// `pactl`.
fn app_name_now(pids: &[u32]) -> Option<String> {
    let run = |args: &[&str]| {
        let out = std::process::Command::new("pactl")
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let c = run(&["-f", "json", "list", "clients"])?;
    let s = run(&["-f", "json", "list", "sink-inputs"])?;
    sh::app_name_from_pactl(&c, &s, pids)
}

/// Tells the recorder `pid` when the game was stopped and when it is about to go on, from the thread that does both.
struct Teller {
    socket: PathBuf,
    pid: u32,
}

impl Teller {
    fn step(&self, out: bool) {
        let at = Instant::now();
        let r = sh::pause_step(&self.socket, out);
        let (pid, took) = (self.pid, at.elapsed());
        post(move |h| h.share_told(pid, out, r, took));
    }
}

impl Witness for Teller {
    fn settle(&self) {
        self.step(true);
    }
    fn join(&self) {
        self.step(false);
    }
}

/// What the recorder runs for: the game, its settings, its sound and the screen.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Want {
    pub uuid: String,
    pub name: String,
    pub settings: sh::Settings,
    pub exe: Option<String>,
    /// the name PipeWire gives the game's sound; only with the game's sound, like `exe`
    pub app: Option<String>,
    pub output: String,
}

struct Run {
    pid: u32,
    alive: Arc<AtomicBool>,
    want: Want,
    at: Instant,
    vulkan: bool,
    /// where its own messages begin in the file it shares with the recorders before it
    log_from: u64,
    /// the `.incoming` hold, while this recorder runs (none: another console's recorder had it)
    hold: Option<sh::IncomingHold>,
}

#[derive(Default)]
pub(super) struct Share {
    /// what an earlier Foyer left hanging was looked for
    looked_back: Cell<bool>,
    run: RefCell<Option<Run>>,
    /// the recorder's last known state (no run: Off)
    recorder: RefCell<Option<Recorder>>,
    /// the pause state the recorder was last told
    sent_pause: Cell<bool>,
    /// the game is away (the halt gate's word, whatever "While away" says)
    away: Cell<bool>,
    /// what failed to start: not tried again until the want changes
    failed: RefCell<Option<Want>>,
    /// the plain encoder is in use (the Vulkan one did not start)
    plain: Cell<bool>,
    /// the game `plain` was found for
    plain_for: RefCell<String>,
    /// the polls go on until then even with no guide or overlay up (the start, a lost pause)
    keen_until: Cell<Option<Instant>>,
    /// recorders that were told to stop and are not gone yet
    stopping: Cell<u32>,
    tick: Timer,
    polling: Cell<bool>,
    busy: Cell<bool>,
    /// polls in a row that got no answer (the recorder is told silent after a few)
    misses: Cell<u32>,
    /// starts after an end in the middle of a game, since the last run that lasted
    restarts: Cell<u32>,
    /// the recorder ended and is started again at this time (nothing starts before it)
    restart_due: Cell<Option<Instant>>,
    restart: Timer,
    /// the game (uuid) the due restart and the count belong to: another game starts afresh
    restart_for: RefCell<Option<String>>,
    /// the game (uuid) whose sound streams were looked for, and the name found
    app_for: RefCell<Option<(String, Option<String>)>>,
    /// the game (uuid) whose sound streams are being looked for on a thread
    app_looking: RefCell<Option<String>>,
    /// the game (uuid) recorded from another monitor than the one asked for, which was not connected, and that one
    output_for: RefCell<Option<(String, String)>>,
    /// no monitor is set: the game (uuid) that is recorded, and the monitor taken for it
    screen_for: RefCell<Option<(String, String)>>,
    /// the picture walk (`NXE_STEPS`) shows a running game with a running recorder (step `share-game`); never set otherwise
    pub(super) fake: Cell<bool>,
    /// the theme is older than 1.34 and has no dropdown: every row is in the tab itself
    flat: Cell<bool>,
}

/// A chord in a game: a clip of the quick-save length, or a screenshot, from the live recorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Quick {
    Clip,
    Shot,
}

/// The monitor the console is on, else the recorder's own word for the first one it finds.
fn own_or_first(own: Option<String>) -> String {
    own.filter(|o| !o.is_empty())
        .unwrap_or_else(|| "screen".into())
}

/// What a change of the want does to the process.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Act {
    Keep,
    Start,
    Stop,
    Restart,
}

/// The process that runs, the one that should run, and the one that failed to start.
pub(super) fn act_for(have: Option<&Want>, want: Option<&Want>, failed: Option<&Want>) -> Act {
    match (have, want) {
        (None, None) => Act::Keep,
        (Some(_), None) => Act::Stop,
        (None, Some(w)) => {
            if failed == Some(w) {
                Act::Keep
            } else {
                Act::Start
            }
        }
        (Some(h), Some(w)) if h == w => Act::Keep,
        (Some(_), Some(_)) => Act::Restart,
    }
}

/// What the running process, the one wanted and the one that failed say, with what [`act_for`] does not know: a
/// start waits while a restart is due, and a recorder older than [`RESOUND`] is kept when the only change is that the
/// game's sound was found (its ring is worth more than the sound of the rest).
pub(super) fn act_now(
    have: Option<(&Want, Duration)>,
    want: Option<&Want>,
    failed: Option<&Want>,
    waiting: bool,
) -> Act {
    match (have, want) {
        (None, Some(_)) if waiting => Act::Keep,
        (Some((h, lived)), Some(w)) if sound_found(h, w) && lived >= RESOUND => Act::Keep,
        _ => act_for(have.map(|h| h.0), want, failed),
    }
}

/// `want` is `have` with the game's sound found: the same in everything but an exe or a stream name that was unknown.
pub(super) fn sound_found(have: &Want, want: &Want) -> bool {
    let grew = |a: &Option<String>, b: &Option<String>| a.is_none() || a == b;
    (have.exe != want.exe || have.app != want.app)
        && grew(&have.exe, &want.exe)
        && grew(&have.app, &want.app)
        && Want {
            exe: have.exe.clone(),
            app: have.app.clone(),
            ..want.clone()
        } == *have
}

/// A recorder that ended in the middle of a game: the next count of restarts and the wait before it, or none when
/// it is given up. A run of [`STABLE`] or more starts the count over.
pub(super) fn restart_plan(restarts: u32, lived: Duration) -> Option<(u32, Duration)> {
    let n = if lived >= STABLE { 0 } else { restarts };
    BACKOFF.get(n as usize).map(|d| (n + 1, *d))
}

/// The recorder's state once nothing is wanted and nothing runs: a failed start, a start that waits or a silence is
/// forgotten (the rows say "off"), every other state is kept.
pub(super) fn recorder_idle(now: Option<Recorder>, want: bool, running: bool) -> Option<Recorder> {
    match now {
        Some(Recorder::Failed | Recorder::Starting | Recorder::Silent) if !want && !running => {
            Some(Recorder::Off)
        }
        r => r,
    }
}

/// A due restart (and its count) belongs to one game: kept while that game is the one wanted.
pub(super) fn restart_kept(restart_for: Option<&str>, want_uuid: Option<&str>) -> bool {
    match restart_for {
        None => true,
        Some(u) => want_uuid == Some(u),
    }
}

/// The pause to send: only on a change, and only to a recorder that answers.
pub(super) fn pause_to_send(sent: bool, away: bool, ready: bool) -> Option<bool> {
    (ready && sent != away).then_some(away)
}

/// The game's .exe name: looked up, and part of the want, only when the sound is the game's.
pub(super) fn game_exe(sound: sh::Sound, find: impl FnOnce() -> Option<String>) -> Option<String> {
    (sound == sh::Sound::Game).then(find).flatten()
}

/// What the recorder is taken to have been told after a pause or resume call: only an answer counts.
pub(super) fn after_send(sent: bool, p: bool, answered: bool) -> bool {
    if answered { p } else { sent }
}

/// A start that ended on its own this soon, with the Vulkan encoder: once more with the plain one.
pub(super) fn retry_plain(vulkan: bool, lived: Duration) -> bool {
    vulkan && lived < EARLY
}

/// The plain-encoder flag and the game it was found for, after the game now wanted (none: no game runs). Another game,
/// or the same game after a pause with no game, tries the Vulkan encoder again.
pub(super) fn plain_for_game(plain: bool, found_for: &str, game: Option<&str>) -> (bool, String) {
    match game {
        None => (false, String::new()),
        Some(g) if g != found_for => (false, g.to_string()),
        Some(g) => (plain, g.to_string()),
    }
}

/// Whether the 1 s ticker should run: only while the recorder is asked keenly (a start, a lost pause) or the guide or
/// the overlay shows its time.
pub(super) fn ticker_wanted(keen: bool, shown: bool) -> bool {
    keen || shown
}

/// `keen_until` is still in the future.
pub(super) fn keen_active(until: Option<Instant>, now: Instant) -> bool {
    until.is_some_and(|t| now < t)
}

/// A neutral toast for a row whose work panicked.
const TOAST_ACTION_PANIC: &str = "That did not work.";

/// Run a row's work; a panic becomes a failed answer, so the caller always has something to post and free the row with.
pub(super) fn run_guarded(f: impl FnOnce() -> sh::act::Done) -> sh::act::Done {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| sh::act::Done {
        toast: TOAST_ACTION_PANIC.to_string(),
        ..Default::default()
    })
}

/// The recorder program: `LCO_GSR`, else the one that was updated on its own (docs/components.md), else the system package's, else the
/// one `scripts/install.sh` put in the home.
pub(super) fn program() -> Option<PathBuf> {
    let env = std::env::var_os("LCO_GSR").map(PathBuf::from);
    let part = lco_base::parts::file(RECORDER, "bin/gpu-screen-recorder");
    let home = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/lib/lutris-console/gsr/gpu-screen-recorder"));
    let package = lco_base::installed::lib("gsr/gpu-screen-recorder");
    env.into_iter()
        .chain(part)
        .chain(package)
        .chain(home)
        .find(|p| p.is_file())
}

/// The folder of the socket and the recorder's messages.
fn share_dir() -> PathBuf {
    let g = lco_core::guide::runtime_dir();
    let d = g
        .parent()
        .map(|p| p.join("share"))
        .unwrap_or_else(|| g.join("share"));
    {
        use std::os::unix::fs::DirBuilderExt;
        let _ = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&d);
    }
    d
}

/// The last lines of the recorder's message file from byte `from` on; its list of monitors must fit in whole.
fn log_tail(p: &Path, from: u64) -> String {
    let all = std::fs::read(p).unwrap_or_default();
    let t = String::from_utf8_lossy(&all[all.len().min(from as usize)..]);
    let lines: Vec<&str> = t.lines().collect();
    lines[lines.len().saturating_sub(20)..].join(" | ")
}

fn kind(r: &Recorder) -> u8 {
    match r {
        Recorder::NotInstalled => 0,
        Recorder::Off => 1,
        Recorder::Starting => 2,
        Recorder::Running(_) => 3,
        Recorder::Failed => 4,
        Recorder::Silent => 5,
    }
}

impl Live {
    /// The newest running game that is not an app and has a window.
    pub(super) fn share_game(&self) -> Option<(String, String, Vec<u32>)> {
        self.running
            .borrow()
            .iter()
            .rev()
            .find(|g| g.is_running())
            .filter(|g| !g.is_app() && !g.window_pids.is_empty())
            .map(|g| {
                (
                    g.uuid.clone(),
                    g.name.clone(),
                    g.window_pids
                        .iter()
                        .filter(|p| **p > 0)
                        .map(|p| *p as u32)
                        .collect(),
                )
            })
    }

    /// The monitor to record for this game: the one that is set, else the one the console is on. It stays the same while
    /// the game runs, because another name starts the recorder anew.
    fn share_screen(&self, uuid: &str) -> String {
        let set = self.shared.share_output();
        if !set.is_empty() {
            return set;
        }
        let mut taken = self.share.screen_for.borrow_mut();
        if taken.as_ref().is_none_or(|(u, _)| u != uuid) {
            *taken = Some((uuid.to_string(), own_or_first(self.own_monitor())));
        }
        taken.as_ref().map(|(_, o)| o.clone()).unwrap_or_default()
    }

    /// The name of the monitor the console's window is on, as the desktop gives it.
    fn own_monitor(&self) -> Option<String> {
        use slint::winit_030::{WinitWindowAccessor, winit::window::Window};
        self.c()?
            .window()
            .with_winit_window(|w: &Window| w.current_monitor().and_then(|m| m.name()))
            .flatten()
    }

    /// Once, with the first tick: the recorders that an earlier Foyer left hanging are ended. They kept files and memory of the
    /// graphics card, and the page of the parts saw an old version that runs for ever.
    pub(super) fn share_leftovers(&self) {
        if self.trial || self.share.looked_back.replace(true) {
            return;
        }
        std::thread::spawn(|| {
            let n = sh::end_left_behind(&share_dir().join("gsr.sock"), LEFT_WAIT);
            if n > 0 {
                tracing::info!("share: {n} recorder(s) of an earlier Foyer hung and were ended");
            }
        });
    }

    /// What should be recording now.
    fn share_want(&self) -> Option<Want> {
        if self.trial {
            return None;
        }
        let (uuid, name, pids) = self.share_game()?;
        let cfg = self.shared.share_config();
        let settings = sh::settings(&cfg, Some(&name));
        if !settings.enabled || program().is_none() {
            return None;
        }
        // the monitor asked for was not connected for this game: the one taken instead
        let output = match self.share.output_for.borrow().as_ref() {
            Some((u, o)) if *u == uuid => o.clone(),
            _ => self.share_screen(&uuid),
        };
        // the .exe and the stream name are only part of the want (and of its comparison) when the sound is the game's
        let exe = game_exe(settings.sound, || {
            pids.iter().find_map(|p| {
                sh::exe_from_cmdline(&std::fs::read(format!("/proc/{p}/cmdline")).ok()?)
            })
        });
        let app = game_exe(settings.sound, || self.share_app(&uuid, &pids));
        if settings.sound == sh::Sound::Game && exe.is_none() && app.is_none() {
            tracing::info!("share: no name for the game's sound yet, all sound is recorded");
        }
        Some(Want {
            uuid,
            name,
            settings,
            exe,
            app,
            output,
        })
    }

    /// The name PipeWire gives the sound of the game `uuid` (processes `pids`), as last found; unknown, a look starts
    /// on a thread (a few tries over the first minute: a game plays nothing while it loads) and `share_app_found`
    /// brings the answer.
    fn share_app(&self, uuid: &str, pids: &[u32]) -> Option<String> {
        let known = self
            .share
            .app_for
            .borrow()
            .as_ref()
            .filter(|(u, _)| u == uuid)
            .map(|(_, n)| n.clone());
        if let Some(n) = known {
            return n;
        }
        if self.share.app_looking.borrow().as_deref() == Some(uuid) {
            return None;
        }
        *self.share.app_looking.borrow_mut() = Some(uuid.to_string());
        *self.share.app_for.borrow_mut() = Some((uuid.to_string(), None));
        let (uuid, pids) = (uuid.to_string(), pids.to_vec());
        std::thread::spawn(move || {
            let mut at = 0;
            let mut found = None;
            for wait in APP_LOOKS {
                std::thread::sleep(Duration::from_secs(wait - at));
                at = wait;
                // a panic in the look must not leave the game without an answer
                found = std::panic::catch_unwind(|| app_name_now(&pids)).unwrap_or(None);
                if found.is_some() {
                    break;
                }
            }
            post(move |h| h.share_app_found(&uuid, found));
        });
        None
    }

    fn share_app_found(self: &Rc<Live>, uuid: &str, name: Option<String>) {
        if self.share.app_looking.borrow().as_deref() == Some(uuid) {
            *self.share.app_looking.borrow_mut() = None;
        }
        let current = self
            .share
            .app_for
            .borrow()
            .as_ref()
            .is_some_and(|(u, _)| u == uuid);
        if !current {
            // the answer for a game that is gone (the look for the one now, if any, is its own)
            return;
        }
        tracing::info!("share: the game's sound stream is {name:?}");
        *self.share.app_for.borrow_mut() = Some((uuid.to_string(), name));
        let away = self.share.away.get();
        self.share_sync(away);
    }

    /// Bring the recorder in step with the game, the settings and `away`. Called wherever the halt is synced.
    pub(super) fn share_sync(self: &Rc<Live>, away: bool) {
        self.share.away.set(away);
        if self.trial {
            return;
        }
        let want = self.share_want();
        // the plain encoder was found for one game: another game tries the Vulkan one again
        let (plain, plain_for) = plain_for_game(
            self.share.plain.get(),
            &self.share.plain_for.borrow(),
            want.as_ref().map(|w| w.uuid.as_str()),
        );
        self.share.plain.set(plain);
        *self.share.plain_for.borrow_mut() = plain_for;
        if self.share.failed.borrow().as_ref() != want.as_ref() {
            *self.share.failed.borrow_mut() = None;
        }
        let kept = restart_kept(
            self.share.restart_for.borrow().as_deref(),
            want.as_ref().map(|w| w.uuid.as_str()),
        );
        if want.is_none() || !kept {
            // no game, or another one: a restart that was due and the counts of the last one are over
            self.share.restart.stop();
            self.share.restart_due.set(None);
            self.share.restarts.set(0);
            *self.share.restart_for.borrow_mut() = None;
        }
        if want.is_none() {
            if self
                .share
                .app_for
                .borrow()
                .as_ref()
                .is_some_and(|(_, n)| n.is_none())
            {
                *self.share.app_for.borrow_mut() = None;
            }
            // the monitor taken instead of the one asked for was for one game: the next tries the asked one again
            *self.share.output_for.borrow_mut() = None;
        }
        let act = {
            let run = self.share.run.borrow();
            act_now(
                run.as_ref().map(|r| (&r.want, r.at.elapsed())),
                want.as_ref(),
                self.share.failed.borrow().as_ref(),
                self.share.restart_due.get().is_some(),
            )
        };
        {
            let mut rec = self.share.recorder.borrow_mut();
            let next = recorder_idle(
                rec.take(),
                want.is_some(),
                self.share.run.borrow().is_some(),
            );
            *rec = next;
        }
        if self.share.stopping.get() == 0 {
            match act {
                Act::Keep => {}
                Act::Start => self.share_start(want.expect("a start has a want")),
                Act::Stop | Act::Restart => {
                    self.share_stop();
                    // the start follows when the old one is gone (`share_stopped`)
                }
            }
        }
        self.share_pause_sync();
        self.share_wake();
        self.share_menu();
    }

    /// Pause or resume the recorder to match `away`, once per change, waiting for the answer. A call that got no answer
    /// is not counted as sent: the next status reply (`share_status`) sets it right again.
    pub(super) fn share_pause_sync(self: &Rc<Live>) {
        // the worker that stops the game or lets it go is telling the recorder ([`Teller`])
        if self.halt.seam.busy() {
            return;
        }
        let ready = matches!(*self.share.recorder.borrow(), Some(Recorder::Running(_)));
        let Some(p) = pause_to_send(self.share.sent_pause.get(), self.share.away.get(), ready)
        else {
            return;
        };
        let wait = if p { PAUSE_WAIT } else { RESUME_WAIT };
        let r = sh::call(
            &share_dir().join("gsr.sock"),
            "set-paused",
            Some(serde_json::json!(p)),
            wait,
        );
        self.share
            .sent_pause
            .set(after_send(self.share.sent_pause.get(), p, r.is_ok()));
        match r {
            // asked for a while more: the recorder's own word must confirm it (a lost reply shows there)
            Ok(_) => self.share_keen(VERIFY_KEEN),
            Err(e) => {
                tracing::warn!("share: set-paused {p}: {e}");
                self.share_keen(RETRY_KEEN);
            }
        }
    }

    /// Who tells the recorder of a stop or a resume of the game while it happens: nobody when none answers.
    pub(super) fn share_witness(&self) -> Box<dyn Witness> {
        let ready = matches!(*self.share.recorder.borrow(), Some(Recorder::Running(_)));
        match self.share.run.borrow().as_ref() {
            Some(r) if ready => Box::new(Teller {
                socket: share_dir().join("gsr.sock"),
                pid: r.pid,
            }),
            _ => lco_core::game_halt::no_witness(),
        }
    }

    /// What the recorder `pid` said to a step of [`Teller`], after `took`. Without an answer the end of the step says it
    /// once more, plainly.
    fn share_told(self: &Rc<Live>, pid: u32, out: bool, r: Result<String, String>, took: Duration) {
        if self.share.run.borrow().as_ref().map(|r| r.pid) != Some(pid) {
            return;
        }
        self.share
            .sent_pause
            .set(after_send(self.share.sent_pause.get(), out, r.is_ok()));
        let ms = took.as_millis();
        match r {
            Ok(note) => {
                tracing::info!(
                    "share: {} after {ms} ms: {note}",
                    if out { "paused" } else { "goes on" }
                );
                self.share_keen(VERIFY_KEEN);
            }
            Err(e) => {
                tracing::warn!("share: no pause step ({out}) after {ms} ms: {e}");
                self.share_keen(RETRY_KEEN);
            }
        }
    }

    /// Keep asking the recorder for a while, at the slow pace if the ticker is not running.
    fn share_keen(self: &Rc<Live>, how_long: Duration) {
        let until = Instant::now() + how_long;
        if self.share.keen_until.get().is_none_or(|t| t < until) {
            self.share.keen_until.set(Some(until));
        }
        if self.share.run.borrow().is_some() && !self.share.tick.running() {
            self.share_ticker(SLOW);
        }
    }

    fn share_start(self: &Rc<Live>, want: Want) {
        let vulkan = !self.share.plain.get();
        self.share_spawn(want, vulkan);
    }

    fn share_spawn(self: &Rc<Live>, want: Want, vulkan: bool) {
        let Some(prog) = program() else {
            return;
        };
        let (_, videos) = sh::user_dirs();
        let dir = share_dir();
        let socket = dir.join("gsr.sock");
        let _ = std::fs::remove_file(&socket);
        let _ = std::fs::create_dir_all(sh::incoming_dir(&videos));
        // the one owner of .incoming while this recorder runs; another console's recorder may hold it (a test run):
        // then its files are left alone and nothing is swept
        let hold = sh::hold_incoming(&videos);
        if hold.is_some() {
            // what an earlier recorder left half-way (a crash, a kill, a console that ended during a save): a clip is
            // kept in Foyer/Recovered, an empty file and the ring of a disk recording go. On a thread (a ring is
            // hundreds of MB); only what is older than now is touched, so the new recorder's files are safe
            let before = std::time::SystemTime::now();
            let v = videos.clone();
            std::thread::spawn(move || {
                let swept = sh::sweep_incoming(&v, before);
                if swept.any() {
                    tracing::info!(
                        "share: .incoming swept: {} clip(s) recovered, {} empty file(s) and {} ring folder(s) removed",
                        swept.recovered,
                        swept.removed,
                        swept.rings
                    );
                }
            });
        } else {
            tracing::warn!("share: another console's recorder owns .incoming: nothing is swept");
        }
        let log = dir.join("gsr.log");
        if std::fs::metadata(&log)
            .map(|m| m.len() > LOG_MAX)
            .unwrap_or(false)
        {
            let _ = std::fs::rename(&log, dir.join("gsr.log.1"));
        }
        let log_from = std::fs::metadata(&log).map_or(0, |m| m.len());
        let args = sh::args(&sh::Plan {
            output: want.output.clone(),
            settings: want.settings.clone(),
            game_exe: want.exe.clone(),
            app_name: want.app.clone(),
            videos,
            socket,
            vulkan,
        });
        let err = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log);
        let mut cmd = std::process::Command::new(&prog);
        cmd.args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null());
        match err {
            Ok(f) => cmd.stderr(f),
            Err(_) => cmd.stderr(std::process::Stdio::null()),
        };
        // SAFETY: only prctl(2), which is safe between fork and exec. The recorder goes with the console.
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("share: {} did not start: {e}", prog.display());
                self.share_failed(want, sh::TOAST_FAILED);
                self.parts_failed(RECORDER, "it did not start");
                return;
            }
        };
        tracing::info!(
            "share: recorder started for {} ({}), vulkan {vulkan}, sound {:?}",
            want.name,
            child.id(),
            sh::audio_source(
                want.settings.sound,
                want.settings.mic,
                want.exe.as_deref(),
                want.app.as_deref()
            )
        );
        let pid = child.id();
        let alive = Arc::new(AtomicBool::new(true));
        let a = alive.clone();
        std::thread::spawn(move || {
            let code = child.wait().ok().and_then(|s| s.code());
            a.store(false, Ordering::SeqCst);
            post(move |h| h.share_exited(pid, code));
        });
        *self.share.run.borrow_mut() = Some(Run {
            pid,
            alive,
            want,
            at: Instant::now(),
            vulkan,
            log_from,
            hold,
        });
        *self.share.recorder.borrow_mut() = Some(Recorder::Starting);
        self.share.sent_pause.set(false);
        self.share.misses.set(0);
        self.share.keen_until.set(Some(Instant::now() + START_KEEN));
        self.share_ticker(FAST);
    }

    fn share_failed(self: &Rc<Live>, want: Want, toast: &str) {
        *self.share.run.borrow_mut() = None;
        *self.share.recorder.borrow_mut() = Some(Recorder::Failed);
        *self.share.failed.borrow_mut() = Some(want);
        self.share.restarts.set(0);
        self.share.tick.stop();
        self.share.keen_until.set(None);
        self.toast(toast);
        self.share_menu();
    }

    /// Another recorder is used now: what the one before could not do is tried again. One that runs goes on as it is.
    pub(super) fn share_try_again(self: &Rc<Live>) {
        if self.share.failed.borrow_mut().take().is_some() {
            self.share.restarts.set(0);
            self.share.plain.set(false);
            self.share_sync(self.share.away.get());
        }
    }

    /// The recorder ended on its own (or was ended by `share_stop`: then it is no longer the run). A monitor that is
    /// not connected is swapped for the one other, when there is one; a screen helper of the system that it can't talk to
    /// ends it for this game; an early end with the Vulkan encoder tries the
    /// plain one; a later one is started again after a wait, a few times, and the ring starts over; after that it is
    /// given up until the game or the settings change.
    fn share_exited(self: &Rc<Live>, pid: u32, code: Option<i32>) {
        let mut run = {
            let mut r = self.share.run.borrow_mut();
            if r.as_ref().map(|x| x.pid) != Some(pid) {
                return;
            }
            r.take().expect("checked above")
        };
        // the dead recorder writes nothing more: its .incoming hold goes now, before any start below takes its own
        drop(run.hold.take());
        let tail = log_tail(&share_dir().join("gsr.log"), run.log_from);
        let lived = run.at.elapsed();
        tracing::warn!(
            "share: the recorder ended by itself after {:.0} s, exit {code:?}: {tail}",
            lived.as_secs_f64()
        );
        if sh::monitor_missing(&tail) {
            // the monitor asked for is not connected: the one other, when there is one and it was not tried for this
            // game yet; else nothing (another start would fail the same way)
            let tried = self
                .share
                .output_for
                .borrow()
                .as_ref()
                .is_some_and(|(u, _)| *u == run.want.uuid);
            match sh::other_monitor(&tail, &run.want.output) {
                Some(o) if !tried => {
                    tracing::warn!(
                        "share: monitor {} is not connected: {o} is recorded instead",
                        run.want.output
                    );
                    *self.share.output_for.borrow_mut() = Some((run.want.uuid.clone(), o));
                    let away = self.share.away.get();
                    self.share_sync(away);
                }
                _ => self.share_failed(run.want, sh::TOAST_NO_MONITOR),
            }
        } else if sh::helper_unknown(&tail) {
            self.share_failed(run.want, sh::TOAST_HELPER);
            self.parts_failed(
                RECORDER,
                "it does not fit the gpu-screen-recorder of this system",
            );
        } else if retry_plain(run.vulkan, lived) {
            self.share.plain.set(true);
            self.share_spawn(run.want, false);
        } else if let Some((n, wait)) = restart_plan(self.share.restarts.get(), lived) {
            tracing::warn!(
                "share: the recorder is started again in {} s ({n} of {})",
                wait.as_secs(),
                BACKOFF.len()
            );
            self.share.restarts.set(n);
            *self.share.recorder.borrow_mut() = Some(Recorder::Starting);
            self.share.tick.stop();
            self.share.keen_until.set(None);
            self.share.restart_due.set(Some(Instant::now() + wait));
            *self.share.restart_for.borrow_mut() = Some(run.want.uuid.clone());
            let weak = Rc::downgrade(self);
            self.share
                .restart
                .start(slint::TimerMode::SingleShot, wait, move || {
                    if let Some(h) = weak.upgrade() {
                        h.share.restart_due.set(None);
                        *h.share.restart_for.borrow_mut() = None;
                        let away = h.share.away.get();
                        h.share_sync(away);
                    }
                });
            self.share_menu();
        } else {
            self.share_failed(run.want, sh::TOAST_DIED);
            self.parts_failed(RECORDER, "it ended by itself, again and again");
        }
    }

    /// Stop the recorder: a manual recording is saved first. The work is on a thread; `share_stopped` follows.
    fn share_stop(self: &Rc<Live>) {
        let Some(run) = self.share.run.borrow_mut().take() else {
            return;
        };
        *self.share.recorder.borrow_mut() = Some(Recorder::Off);
        self.share.tick.stop();
        self.share.keen_until.set(None);
        self.share.restart.stop();
        self.share.restart_due.set(None);
        self.share.restarts.set(0);
        *self.share.restart_for.borrow_mut() = None;
        self.share.stopping.set(self.share.stopping.get() + 1);
        let (_, videos) = sh::user_dirs();
        let (pictures, _) = sh::user_dirs();
        let socket = share_dir().join("gsr.sock");
        let name = run.want.name.clone();
        let (pid, alive) = (run.pid, run.alive.clone());
        // the .incoming hold goes with the stop: the last save is written there first
        let hold = run.hold;
        std::thread::spawn(move || {
            // a panic here must not leave `stopping` counted
            let toast = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut toast = None;
                if sh::status(&socket, Duration::from_secs(1)).is_ok_and(|s| s.recording) {
                    let ctx = sh::act::Ctx {
                        socket: &socket,
                        game: &name,
                        pictures: &pictures,
                        videos: &videos,
                        program: Path::new(""),
                        output: "",
                    };
                    toast = Some(sh::act::run("share.record", &ctx, None).toast);
                }
                let _ = sh::call(&socket, "stop", None, Duration::from_secs(1));
                let t = Instant::now();
                while alive.load(Ordering::SeqCst) && t.elapsed() < STOP_WAIT {
                    std::thread::sleep(Duration::from_millis(50));
                }
                if alive.load(Ordering::SeqCst) {
                    tracing::warn!("share: the recorder did not stop, killed");
                    // SAFETY: kill(2) takes plain integers.
                    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
                }
                toast
            }))
            .unwrap_or_else(|_| {
                tracing::error!("share: the stop thread panicked");
                None
            });
            drop(hold);
            post(move |h| {
                h.share_stopped();
                if let Some(t) = toast {
                    h.toast(&t);
                }
            });
        });
    }

    fn share_stopped(self: &Rc<Live>) {
        self.share
            .stopping
            .set(self.share.stopping.get().saturating_sub(1));
        let away = self.share.away.get();
        self.share_sync(away);
    }

    /// The console's guide or the overlay is up: the recorder's time is shown.
    fn share_shown(&self) -> bool {
        search::guide_is_top(&self.layers.borrow()) || self.overlay_child()
    }

    /// The guide or the overlay came up: ask now and keep asking while it is up.
    pub(super) fn share_wake(self: &Rc<Live>) {
        if self.share.run.borrow().is_none() || !self.share_shown() {
            return;
        }
        if !self.share.tick.running() {
            self.share_ticker(SLOW);
        }
        self.share_poll();
    }

    fn share_ticker(self: &Rc<Live>, every: Duration) {
        let weak = Rc::downgrade(self);
        self.share
            .tick
            .start(slint::TimerMode::Repeated, every, move || {
                if let Some(h) = weak.upgrade() {
                    h.share_tick();
                }
            });
    }

    /// The ticker's beat. With nobody looking and nothing to repair the timer is stopped (the wait thread already
    /// sees the recorder die).
    fn share_tick(self: &Rc<Live>) {
        let keen = keen_active(self.share.keen_until.get(), Instant::now());
        if !ticker_wanted(keen, self.share_shown()) {
            self.share.keen_until.set(None);
            self.share.tick.stop();
            return;
        }
        self.share_poll();
    }

    /// Ask the recorder how it is (on a thread; the answer is `share_status`).
    pub(super) fn share_poll(self: &Rc<Live>) {
        let pid = self.share.run.borrow().as_ref().map(|r| r.pid);
        let Some(pid) = pid else {
            return;
        };
        if self.share.polling.get() {
            return;
        }
        self.share.polling.set(true);
        let socket = share_dir().join("gsr.sock");
        let seam = self.halt.seam.count();
        std::thread::spawn(move || {
            let r =
                std::panic::catch_unwind(|| sh::status(&socket, Duration::from_millis(500)).ok())
                    .unwrap_or(None);
            post(move |h| h.share_status(pid, seam, r));
        });
    }

    /// The answer to a poll of the recorder `pid` (an answer about an earlier recorder is dropped), asked when there had
    /// been `seam` stops and resumes.
    fn share_status(self: &Rc<Live>, pid: u32, seam: u64, st: Option<sh::Status>) {
        self.share.polling.set(false);
        if self.share.run.borrow().as_ref().map(|r| r.pid) != Some(pid) {
            return;
        }
        let before = self.share.recorder.borrow().as_ref().map(kind);
        let first = st.is_some() && before != Some(3);
        match st {
            Some(st) => {
                // what the recorder says it is, is what it is: a lost pause or resume shows here and is sent again.
                // But not in the middle of a stop or resume of the game, nor what it said before one
                if !self.halt.seam.busy() && self.halt.seam.count() == seam {
                    self.share.sent_pause.set(st.paused);
                }
                self.share.misses.set(0);
                *self.share.recorder.borrow_mut() = Some(Recorder::Running(st));
                self.parts_worked(RECORDER);
            }
            None => {
                // no answer: after a few in a row the rows say so (a clip being written is not a miss, nor is the
                // first while of a start: the capture and the encoder take their time)
                let now = self
                    .share
                    .recorder
                    .borrow()
                    .clone()
                    .unwrap_or(Recorder::Starting);
                let young = now == Recorder::Starting
                    && self
                        .share
                        .run
                        .borrow()
                        .as_ref()
                        .is_some_and(|r| r.at.elapsed() < STARTING_GRACE);
                let (next, misses) = if young {
                    (now.clone(), 0)
                } else {
                    sh::after_poll(&now, self.share.misses.get(), None, self.share.busy.get())
                };
                self.share.misses.set(misses);
                if next != now {
                    tracing::warn!("share: the recorder does not answer ({misses} polls)");
                    *self.share.recorder.borrow_mut() = Some(next);
                    // kept asking a while, so that an answer takes the word back
                    self.share_keen(RETRY_KEEN);
                }
            }
        }
        let now = self.share.recorder.borrow().as_ref().map(kind);
        if first {
            // the start is over: the fast asking ends
            self.share.keen_until.set(None);
        }
        // after the reset above: a pause or resume that fails here asks for keen polls again
        self.share_pause_sync();
        if first {
            // later only while the guide or the overlay is up, or a lost pause is being repaired
            let keen = keen_active(self.share.keen_until.get(), Instant::now());
            if ticker_wanted(keen, self.share_shown()) {
                self.share_ticker(SLOW);
            } else {
                self.share.tick.stop();
            }
        }
        // the running time ticks only while the guide is up
        if before != now || self.share_shown() {
            self.share_menu();
        }
    }

    /// The recorder as the guide's rows and the overlay see it.
    fn share_recorder(&self) -> Recorder {
        if program().is_none() {
            return Recorder::NotInstalled;
        }
        self.share
            .recorder
            .borrow()
            .clone()
            .unwrap_or(Recorder::Off)
    }

    pub(super) fn share_state(&self, overlay: bool) -> sh::State {
        let cfg = self.shared.share_config();
        let fake = self.share.fake.get();
        let name = self.share_game().map(|g| g.1);
        sh::State {
            game: fake || name.is_some(),
            recorder: if fake {
                Recorder::Running(sh::Status {
                    recorded_seconds: 120.0,
                    replay_seconds: 305.0,
                    ..Default::default()
                })
            } else if self.trial {
                Recorder::Off
            } else {
                self.share_recorder()
            },
            kept_seconds: sh::settings(&cfg, name.as_deref()).keep_seconds(),
            overlay,
            fallback_shot: false,
        }
    }

    /// What the overlay is told (none: no game).
    pub(super) fn share_facts(&self) -> Option<sh::Facts> {
        let (uuid, name, _) = self.share_game()?;
        let st = self.share_state(true);
        let (pictures, videos) = sh::user_dirs();
        Some(sh::Facts {
            recorder: st.recorder,
            kept_seconds: st.kept_seconds,
            socket: share_dir().join("gsr.sock"),
            game_name: name,
            pictures,
            videos,
            output: self.share_screen(&uuid),
            program: program().unwrap_or_default(),
        })
    }

    /// The picture walk's step `share-game`: the guide shows the Share tab as it does over a running game.
    pub fn step_share_game(&self) {
        self.share.fake.set(true);
        self.share_menu();
    }

    /// The theme shown is older than 1.34: it cannot draw the dropdown, so the tab keeps every row as 1.25 had them.
    pub(crate) fn share_flat(&self) {
        self.share.flat.set(true);
        self.share_menu();
    }

    /// The picture walk said a game runs (step `share-game`).
    pub(super) fn share_faked(&self) -> bool {
        self.share.fake.get()
    }

    /// Write `GuideMenu.share`, `share-name`, `all-tabs` and the tab lists of 1.27.
    pub(super) fn share_menu(&self) {
        let menu = sh::menu_for(&self.share_state(false), !self.share.flat.get());
        let item = |r: &sh::Row| {
            self.made(
                "action",
                &[
                    ("id", s(&r.id)),
                    ("label", s(&tr(&r.label))),
                    ("group", s("share")),
                    ("hint", s(&tr(&r.hint))),
                    ("enabled", b(r.enabled)),
                    ("has-submenu", b(r.id == sh::SAVE_ROW)),
                    ("sign", s(lco_core::guide_menu::sign(&r.id))),
                ],
            )
        };
        let items: Vec<Value> = menu.top.iter().map(item).collect();
        // asked first: the options close by themselves when none can be chosen
        let (options, open) = self.captures_options(&menu);
        let options: Vec<Value> = options.iter().map(item).collect();
        let rows_ = menu.top;
        let tabs = lco_core::guide_menu::tabs(&text(&self.get("Profile", "name")));
        let all = sh::all_tabs(&tabs, !rows_.is_empty());
        self.guide_menu_put("share", rows(items));
        self.guide_menu_put(
            "share-name",
            s(if rows_.is_empty() { "" } else { sh::TAB_NAME }),
        );
        self.guide_menu_put("all-tabs", rows(all.iter().map(|t| s(t)).collect()));
        self.tab_members(!rows_.is_empty());
        self.guide_menu_put("share-options", rows(options.clone()));
        self.guide_menu_put("share-open", b(open));
        self.small_menu(open.then_some(options));
        self.captures_gate();
    }

    /// A row of the Share tab, or the row that opens its settings. False: not one of these.
    pub(super) fn share_invoke(self: &Rc<Live>, id: &str) -> bool {
        if id == "nav.captures" {
            self.accept();
            self.go("settings", "captures", "");
            return true;
        }
        if !id.starts_with("share.") {
            return false;
        }
        if id == sh::SAVE_ROW {
            self.captures_drop("toggle");
            return true;
        }
        self.captures_row_runs();
        let rows_ = sh::rows(&self.share_state(false));
        if !rows_.iter().any(|r| r.id == id && r.enabled) || self.share.busy.get() {
            return true;
        }
        let Some(f) = self.share_facts() else {
            return true;
        };
        self.share.busy.set(true);
        let id = id.to_string();
        let game = f.game_name.clone();
        std::thread::spawn(move || {
            let ctx = sh::act::Ctx {
                socket: &f.socket,
                game: &f.game_name,
                pictures: &f.pictures,
                videos: &f.videos,
                program: &f.program,
                output: &f.output,
            };
            // a panic must still free the row: the answer is posted whatever happens
            let d = run_guarded(|| sh::act::run(&id, &ctx, None));
            post(move |h| {
                h.share.busy.set(false);
                if d.ok {
                    h.capture_sound();
                    h.friends.captured.set(Some(Instant::now()));
                }
                match d.file.as_deref().filter(|_| d.ok && h.notices_on()) {
                    Some(file) => h.capture_told(&game, &d.toast, file),
                    None => h.toast(&d.toast),
                }
                h.captures_refresh();
                h.share_poll();
            });
        });
        true
    }

    /// The recorder runs and answers (a quick screenshot can come from it).
    pub(super) fn share_up(&self) -> bool {
        !self.trial && matches!(*self.share.recorder.borrow(), Some(Recorder::Running(_)))
    }

    /// Guide + its chord button in a game: a clip of the quick-save length, or a screenshot, from the live recorder,
    /// without opening the guide (the recorder never pauses). True: taken on. False: no running recorder for a
    /// screenshot (the caller takes one its own way); a clip with no recorder says so and is taken on.
    pub(super) fn share_quick(self: &Rc<Live>, what: Quick) -> bool {
        // over an open guide too: its preview is not part of the picture
        self.captures_row_runs();
        let Some(f) = self.share_facts() else {
            if what == Quick::Clip {
                self.share_quick_say(sh::TOAST_NO_RECORDER, false);
                return true;
            }
            return false;
        };
        if !self.share_up() {
            if what == Quick::Shot {
                return false;
            }
            let why = match &f.recorder {
                Recorder::NotInstalled => "The recorder is not installed.",
                Recorder::Off => "Recording is off.",
                Recorder::Starting if self.share.restart_due.get().is_some() => {
                    "The recorder stopped and starts again in a moment."
                }
                Recorder::Starting => "The recorder is still starting.",
                _ => sh::TOAST_NO_RECORDER,
            };
            self.share_quick_say(why, false);
            return true;
        }
        if self.share.busy.get() {
            // the last one is still being written: said, so that the press is not lost in silence
            self.share_quick_say("Still saving the last one.", false);
            return true;
        }
        let cfg = self.shared.share_config();
        let id = match what {
            Quick::Clip => format!(
                "share.save.{}",
                sh::settings(&cfg, Some(&f.game_name)).quick_seconds
            ),
            Quick::Shot => "share.shot".to_string(),
        };
        tracing::info!("share: quick {what:?} ({id})");
        self.share.busy.set(true);
        let game = f.game_name.clone();
        std::thread::spawn(move || {
            let ctx = sh::act::Ctx {
                socket: &f.socket,
                game: &f.game_name,
                pictures: &f.pictures,
                videos: &f.videos,
                program: &f.program,
                output: &f.output,
            };
            let d = run_guarded(|| sh::act::run(&id, &ctx, None));
            post(move |h| {
                h.share.busy.set(false);
                if d.ok {
                    h.friends.captured.set(Some(Instant::now()));
                }
                h.share_quick_told(&game, &d);
                h.captures_refresh();
                h.share_poll();
            });
        });
        true
    }

    /// What a quick chord did: a sound, the console's notice, and the same notice over the game (drawn by the waiting
    /// overlay, when there is one).
    fn share_quick_say(self: &Rc<Live>, text: &str, ok: bool) {
        self.share_quick_sound(ok);
        self.toast(text);
        // (heard above, so not once more)
        self.notice_waiting(&self.as_over(&lco_core::guide::Notice::new(
            text,
            "",
            if ok { "ok" } else { "error" },
            QUICK_NOTICE_MS,
        )));
    }

    /// Over the game in front it is heard, too, in a theme with a list of notices (1.49), and a capture in every theme
    /// that has a sound for one: the console is silent behind a game, and the chord is pressed there.
    fn share_quick_sound(&self, ok: bool) {
        match self.quick_sound(ok) {
            (slot, true) => self.sound_over(slot),
            (slot, false) => self.sound(slot),
        }
    }

    /// The sound of a quick chord, and whether the game in front hears it.
    pub(super) fn quick_sound(&self, ok: bool) -> (&'static str, bool) {
        let slot = match ok {
            true if self.has_sound(CAPTURE) => CAPTURE,
            true => "accept",
            false => "error",
        };
        (slot, self.notices_on() || slot == CAPTURE)
    }

    /// What a quick chord did. A capture that was saved is one of the notices of a theme with a list of them (1.49).
    fn share_quick_told(self: &Rc<Live>, game: &str, d: &sh::act::Done) {
        match d.file.as_deref().filter(|_| d.ok && self.notices_on()) {
            Some(file) => {
                self.share_quick_sound(true);
                self.capture_told(game, &d.toast, file);
            }
            None => self.share_quick_say(&d.toast, d.ok),
        }
    }

    /// The Captures page of Settings.
    pub(super) fn captures_page(&self) -> Vec<Value> {
        let cfg = self.shared.share_config();
        let pick = |l: &[(&str, &str)], now: &str| -> (Vec<(String, String)>, usize) {
            let v: Vec<(String, String)> = l
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
            let at = v.iter().position(|x| x.0 == now).unwrap_or(0);
            (v, at)
        };
        let mut out = Vec::new();
        let mut add =
            |me: &Live, id: &str, label: &str, l: (Vec<(String, String)>, usize), help: &str| {
                // the sizes say beside each what it costs
                let choices = if id == "share-size" {
                    me.choices_d(&SIZES)
                } else {
                    me.choices(&l.0)
                };
                out.push(me.row(
                    id,
                    "choice",
                    label,
                    &[
                        ("choices", choices),
                        ("selected", n(l.1 as f64)),
                        ("text", s(&l.0[l.1].1)),
                        ("help", s(help)),
                    ],
                ));
            };
        if let Some((_, name, _)) = self.share_game() {
            let own = cfg.share_for.get(&name).map(String::as_str).unwrap_or("");
            add(
                self,
                "share-game",
                &format!("For {name}"),
                pick(
                    &[("", "As for every game"), ("on", "On"), ("off", "Off")],
                    own,
                ),
                "Background recording of this game only.",
            );
        }
        let keep: Vec<(String, String)> = sh::KEEP_CHOICES
            .iter()
            .map(|m| {
                (
                    m.to_string(),
                    if *m == 1 {
                        "1 minute".into()
                    } else {
                        format!("{m} minutes")
                    },
                )
            })
            .collect();
        let at = keep
            .iter()
            .position(|k| k.0 == sh::keep_minutes(cfg.share_keep_minutes).to_string())
            .unwrap_or(2);
        add(
            self,
            "share-keep",
            "Keep the last",
            (keep, at),
            "Up to 5 minutes can be kept in memory. 15 and 30 minutes are kept on disk while the game runs.",
        );
        let ring_help = format!(
            "Memory takes about 1 GB for 5 minutes at High. Disk leaves the memory to the game and writes about 9 GB \
             an hour while you play (a clip is cut from the disk in well under a second).{}",
            if sh::settings(&cfg, None).keep_seconds() > sh::RAM_LIMIT_S {
                " More than 5 minutes is kept on disk whatever this says."
            } else {
                ""
            }
        );
        add(
            self,
            "share-ring",
            "Keep it in",
            pick(
                &[("memory", "Memory"), ("disk", "Disk")],
                if cfg.share_ring == "disk" {
                    "disk"
                } else {
                    "memory"
                },
            ),
            &ring_help,
        );
        add(
            self,
            "share-quality",
            "Quality",
            pick(
                &[
                    ("high", "High (20 Mbit/s)"),
                    ("standard", "Standard (12 Mbit/s)"),
                ],
                &cfg.share_quality,
            ),
            "A clip of one minute is about 150 MB on High and 90 MB on Standard.",
        );
        let sizes = SIZES.map(|x| (x.0, x.1));
        let size = pick(&sizes, sh::Size::of(&cfg.share_size).word());
        let help = SIZES[size.1].2;
        add(self, "share-size", "Picture size", size, help);
        let kept = sh::settings(&cfg, None).keep_seconds();
        let quick: Vec<(String, String)> = sh::lengths_for(kept)
            .iter()
            .map(|(secs, words)| (secs.to_string(), format!("The last {words}")))
            .collect();
        let quick_now = sh::quick_seconds(cfg.share_quick_seconds, kept).to_string();
        let at = quick.iter().position(|q| q.0 == quick_now).unwrap_or(0);
        add(
            self,
            "share-quick",
            "Quick save",
            (quick, at),
            &self.share_quick_help(),
        );
        add(
            self,
            "share-sound",
            "Sound",
            pick(
                &[
                    ("all", "All sound"),
                    ("game", "Game only"),
                    ("none", "No sound"),
                ],
                &cfg.share_sound,
            ),
            &self.share_sound_help(&cfg),
        );
        for (id, label, on, help) in [
            (
                "share-recording",
                "Background recording",
                cfg.share_recording,
                "Keeps the last minutes of the game you are playing, so you can save a clip after the moment has passed.",
            ),
            (
                "share-mic",
                "Microphone",
                cfg.share_mic,
                "Adds your voice to the sound of the clip.",
            ),
        ] {
            out.push(self.row(id, "toggle", label, &[("flag", b(on)), ("help", s(help))]));
        }
        let (p, v) = sh::user_dirs();
        out.push(self.row(
            "share-where",
            "info",
            "Where the files go",
            &[(
                "text",
                s(&format!(
                    "Screenshots: {}/Foyer. Clips: {}/Foyer.",
                    p.display(),
                    v.display()
                )),
            )],
        ));
        out
    }

    /// The help of the Quick save row: the chord that saves, as the chords page has it.
    fn share_quick_help(&self) -> String {
        use lco_core::guide_chord::ChordAction;
        let (table, on) = self.pads.chords_view();
        let with = |a: ChordAction| table.iter().find(|(_, x)| *x == a).map(|(b, _)| b.label());
        match (with(ChordAction::SaveClip), on) {
            (Some(b), true) => {
                let mut t = format!(
                    "Hold Guide and press {b} while you play: this much is saved at once, without opening the guide."
                );
                if let Some(s) = with(ChordAction::Screenshot) {
                    t.push_str(&format!(" Guide and {s} takes a screenshot the same way."));
                }
                t
            }
            (Some(_), false) => "Guide button chords are off: turn them on under Controllers, Guide button chords, \
                                 and this much is saved at once while you play, without opening the guide."
                .to_string(),
            (None, _) => "Give a button \"Save what just happened\" under Controllers, Guide button chords, and hold \
                          Guide and press it while you play: this much is saved at once, without opening the guide."
                .to_string(),
        }
    }

    /// The help of the Sound row: which sound is recorded right now, and the microphone.
    fn share_sound_help(&self, cfg: &lco_core::config::Config) -> String {
        let mut t = match cfg.share_sound.as_str() {
            "none" => "No sound goes into the clips.".to_string(),
            "game" => {
                let run = self.share.run.borrow();
                let names: Vec<&str> = run
                    .as_ref()
                    .map(|r| {
                        [r.want.exe.as_deref(), r.want.app.as_deref()]
                            .into_iter()
                            .flatten()
                            .collect()
                    })
                    .unwrap_or_default();
                let looking = self.share.app_looking.borrow().is_some();
                match (run.is_some(), names.is_empty(), looking) {
                    (true, false, _) => format!(
                        "Only the game's sound ({}). The sound of other programs stays out.",
                        names.join(", ")
                    ),
                    (true, true, true) => {
                        "Looking for the game's sound: all sound is recorded until it is found.".to_string()
                    }
                    (true, true, false) => "The game's sound was not found: all sound is recorded for this game. \
                                            The next game is tried again."
                        .to_string(),
                    _ => "Only the game's sound, once a game plays some. Until it does, all sound is recorded."
                        .to_string(),
                }
            }
            _ => "Everything that plays, music and notices too.".to_string(),
        };
        if cfg.share_mic {
            t.push_str(" The microphone is on.");
        }
        t
    }

    pub(super) fn captures_choose(self: &Rc<Live>, id: &str, i: usize) {
        let name = self.share_game().map(|g| g.1);
        let ok = match id {
            "share-game" => match (name, ["", "on", "off"].get(i)) {
                (Some(g), Some(v)) => self.shared.share_edit(|c| {
                    if v.is_empty() {
                        c.share_for.remove(&g);
                    } else {
                        c.share_for.insert(g.clone(), v.to_string());
                    }
                }),
                _ => return,
            },
            "share-keep" => match sh::KEEP_CHOICES.get(i) {
                Some(m) => self.shared.share_edit(|c| c.share_keep_minutes = *m),
                None => return,
            },
            "share-ring" => self
                .shared
                .share_edit(|c| c.share_ring = if i == 1 { "disk" } else { "memory" }.into()),
            "share-quick" => {
                let kept = sh::settings(&self.shared.share_config(), None).keep_seconds();
                match sh::lengths_for(kept).get(i) {
                    Some((secs, _)) => {
                        let secs = *secs;
                        self.shared.share_edit(|c| c.share_quick_seconds = secs)
                    }
                    None => return,
                }
            }
            "share-quality" => self
                .shared
                .share_edit(|c| c.share_quality = if i == 0 { "high" } else { "standard" }.into()),
            "share-size" => match SIZES.get(i) {
                Some(x) => self.shared.share_edit(|c| c.share_size = x.0.into()),
                None => return,
            },
            "share-sound" => self
                .shared
                .share_edit(|c| c.share_sound = ["all", "game", "none"][i.min(2)].into()),
            _ => return,
        };
        self.captures_set(ok);
    }

    /// A switch of the page: Background recording or Microphone.
    pub(super) fn captures_flag(self: &Rc<Live>, id: &str, on: bool) {
        let ok = self.shared.share_edit(|c| match id {
            "share-recording" => c.share_recording = on,
            _ => c.share_mic = on,
        });
        self.captures_set(ok);
    }

    fn captures_set(self: &Rc<Live>, ok: bool) {
        if !ok {
            self.toast("It could not be saved.");
        }
        // a change applies at once, but only a change of what the recorder runs for restarts it (a manual recording
        // is saved first); the same want again leaves it alone
        let away = self.share.away.get();
        self.share_sync(away);
    }
}

/// The picture sizes of a clip: the word of `share_size`, the name and what it does. The two larger ones warn.
const SIZES: [(&str, &str, &str); 3] = [
    (
        "1080",
        "1080p",
        "Recommended: the least work for the graphics card. Screenshots keep the full size of the screen.",
    ),
    (
        "1440",
        "1440p",
        "Warning: this can slow the game down a little. Cyberpunk lost about 3 frames in 74.",
    ),
    (
        "4k",
        "4K",
        "Warning: this slows the game down the most. On a screen smaller than 4K the clip only gets larger, not sharper.",
    ),
];

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
