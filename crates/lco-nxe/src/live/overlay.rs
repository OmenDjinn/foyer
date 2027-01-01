//! The overlay button: while a game is in front, a tap of the combo (`overlay_buttons` of
//! config.toml, "guide" by default) opens the in-game overlay (`lutris-console --overlay`, a
//! separate process), holding it [`pad_combo::HOLD`] brings the console to the front, and the
//! main menu has "Return to game" first. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide::{self, GuideRequest, GuideRequestFile, GuideSnapshot, SnapGame, SnapRow};
use lco_core::guide_params;
use lco_core::guide_pictures::{Shape, Store};
use lco_core::guide_sound;
use lco_core::own_memory::Word;
use lco_core::pad_combo::{self, PadButton};
use lco_desktop::{layout_apply, layout_sets};
use lco_input::source::Btn;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// A game that has just closed may still hold the focus: the console asks once more after this.
const BACK_RETRY: Duration = Duration::from_millis(650);

/// What a change of the held buttons means for the combo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    /// nothing
    None,
    /// every button of the combo is down: the hold timer starts
    Down,
    /// the combo was released before the hold counted: a tap
    Tap,
    /// the combo was released after the hold had been used (or it never counted)
    Up,
}

/// One press of the combo, pure so that it is tested without a window.
#[derive(Debug, Default)]
pub(super) struct Press {
    down: bool,
    used: bool,
}

impl Press {
    /// `all`: every button of the combo is held. `eligible`: the console is behind a game and no
    /// overlay is open, so a press that begins now counts.
    pub(super) fn step(&mut self, all: bool, eligible: bool) -> Edge {
        match (self.down, all) {
            (false, true) if eligible => {
                self.down = true;
                self.used = false;
                Edge::Down
            }
            (true, false) => {
                self.down = false;
                if std::mem::take(&mut self.used) {
                    Edge::Up
                } else {
                    Edge::Tap
                }
            }
            _ => Edge::None,
        }
    }
    /// The combo is down, and nothing has come of it yet: it may still become a tap or a hold.
    pub(super) fn open(&self) -> bool {
        self.down && !self.used
    }
    /// The hold ran out while the combo is still down: true once per press.
    pub(super) fn hold(&mut self) -> bool {
        let go = self.open();
        if go {
            self.used = true;
        }
        go
    }
    /// A chord partner fired in this press: the hold must not raise the console and the release is no tap.
    pub(super) fn swallow(&mut self) {
        if self.down {
            self.used = true;
        }
    }
    /// The press is over without an action (the console came to the front).
    pub(super) fn reset(&mut self) {
        *self = Press::default();
    }
}

#[derive(Default)]
pub(super) struct Overlay {
    press: RefCell<Press>,
    /// times a trial run asked for the console to come to the front
    #[cfg(test)]
    asked_front: Cell<u32>,
    timer: Timer,
    /// an overlay is open (or being opened): a second tap does not start another
    child: Cell<bool>,
    /// the process behind it: the waiting one, the open one, the one being ended
    life: RefCell<Life>,
    /// runs until the next waiting one may start ([`STANDBY_REST`])
    rest: Timer,
    /// the library's games, for the covers of the snapshot
    games: RefCell<Vec<lco_core::library::Game>>,
    /// the processes that are not reaped yet (to end one that does not listen)
    alive: RefCell<BTreeMap<u32, Arc<AtomicBool>>>,
    /// the cover job runs
    thumbing: Arc<AtomicBool>,
    /// the page the overlay opens on (the snapshot's `page`): `""` the guide, else
    /// [`lco_core::guide::PAGE_BROWSER`]
    page: Cell<&'static str>,
    /// Y was down at the last change of the held buttons (Y over the browser shows or hides its
    /// tab strip)
    y_down: Cell<bool>,
    /// L3 / R3 were down (over the browser they zoom out / in)
    l3_down: Cell<bool>,
    r3_down: Cell<bool>,
    /// LB / RB were down (over the browser: the tab before / after; with Y held: back / forward)
    lb_down: Cell<bool>,
    rb_down: Cell<bool>,
    /// Start was down (over the browser it opens the bar)
    start_down: Cell<bool>,
    /// the browser's tab strip stands (Y turned it on): shown while the browser is in front
    strip: Cell<bool>,
    /// Y is held over the browser: the strip as it was when Y went down (the strip shows while Y
    /// is held; let go, it turns over, unless LB / RB went back or forward meanwhile)
    y_was: Cell<Option<bool>>,
    /// LB / RB went back or forward while Y was held: the strip stays as it was
    y_turned: Cell<bool>,
    /// the strip last written for the waiting overlay ([`lco_core::guide::strip_path`])
    strip_put: Cell<Option<lco_core::guide::Strip>>,
}

/// The sound socket file this process made (only that file is removed at exit).
/// How long a console waits for the old one to let go of the sound socket.
const SOUND_WAIT_SECS: u64 = 60;

/// Bind the sound socket (waiting up to `wait` for another console to let go) and record which file
/// it is in `bound`, so that the exit unlinks that one and no other.
fn sound_bind(
    path: &std::path::Path,
    bound: &std::sync::Mutex<Option<guide_sound::SockId>>,
    wait: std::time::Duration,
    step: std::time::Duration,
) -> Option<std::os::unix::net::UnixDatagram> {
    match guide_sound::bind_waiting(path, wait, step) {
        Ok((s, id)) => {
            if let Ok(mut g) = bound.lock() {
                *g = Some(id);
            }
            Some(s)
        }
        Err(e) => {
            tracing::warn!("overlay sounds: {}: {e}", path.display());
            None
        }
    }
}

static SOUND_BOUND: std::sync::Mutex<Option<guide_sound::SockId>> = std::sync::Mutex::new(None);

/// The waiting overlay's pid, for the exit path of the console (any thread).
static STANDBY_PID: AtomicU32 = AtomicU32::new(0);

/// The console ends: the waiting overlay is told to go and the sockets it made (sounds, the browser
/// helper's) are removed. A crash of the console is covered by the child's own death signal.
pub(super) fn stop_standby_at_exit() {
    super::halt::thaw_at_exit();
    super::web::close_at_exit();
    let ours = SOUND_BOUND.lock().ok().and_then(|mut g| g.take());
    if let Some(id) = ours {
        guide_sound::unlink_if_ours(&guide_sound::sound_path(), id);
    }
    let pid = STANDBY_PID.swap(0, Ordering::SeqCst);
    if pid != 0 {
        send(pid, libc::SIGTERM);
    }
}

/// The running game a "back to the game" row means: the one `key` names (its console key, as
/// [`running_key`] makes it), else the newest one that runs.
fn pick_running<'a>(running: &'a [RunningGame], key: Option<&str>) -> Option<&'a RunningGame> {
    key.and_then(|k| {
        running
            .iter()
            .rev()
            .find(|g| g.is_running() && running_key(g).as_deref() == Some(k))
    })
    .or_else(|| running.iter().rev().find(|g| g.is_running()))
}

/// Leave a notice for the overlay `pid` and wake it. False: it has not got it.
fn notice_to(pid: Option<u32>, n: &lco_core::guide::Notice) -> bool {
    let Some(pid) = pid else {
        tracing::debug!("notice ({}): no overlay", n.kind);
        return false;
    };
    if let Err(e) = n.write(&lco_core::guide::notice_path()) {
        tracing::warn!("notice not written: {e}");
        return false;
    }
    let sent = send(pid, libc::SIGUSR2);
    if !sent {
        tracing::debug!("notice ({}): the overlay is gone", n.kind);
    }
    sent
}

fn send(pid: u32, sig: i32) -> bool {
    // SAFETY: kill(2) takes plain integers.
    unsafe { libc::kill(pid as i32, sig) == 0 }
}

/// How often a waiting overlay may die by itself before the console stops starting new ones.
const MAX_FAILS: u8 = 3;
/// A process that was told to end gets this long before it is killed.
const GRACE: Duration = Duration::from_secs(3);
/// How long the next waiting overlay is not started after the open one closed. The game goes on in that moment: a process
/// that starts its own graphics beside it makes the game's first pictures late, and the recorder's look at them (10 to
/// 14 ms instead of 1.5, measured 2026-12-24). A press of the button in this time starts an overlay the slow way.
const STANDBY_REST: Duration = Duration::from_millis(1500);
/// The most games of each list in the snapshot, and the width of a cover.
const SNAP_FAVOURITES: usize = 60;
const SNAP_RECENT: usize = 20;
const THUMB_W: u32 = 256;

// ---- the life of the overlay process (pure)

/// What the one overlay child is doing.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    /// no child
    #[default]
    None,
    /// compiled and waiting for SIGUSR1, started with these arguments
    Waiting { pid: u32, args: Vec<String> },
    /// told to end (SIGTERM sent), not gone yet
    Retiring(u32),
    /// open over the game; `None`: it is being started
    Shown(Option<u32>),
}

/// What the console does about the waiting child.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Nothing,
    /// start a waiting overlay
    Spawn,
    /// send SIGTERM to this one
    Kill(u32),
}

/// What a tap of the combo does.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Wake {
    /// send SIGUSR1 to this waiting child
    Signal(u32),
    /// start an overlay that opens at once; first end `kill`, a waiting one that is out of date
    Spawn { kill: Option<u32> },
    /// one is open already
    Busy,
}

/// What the end of a process means.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Gone {
    /// not the one we know (one that was told to end earlier)
    Stale,
    /// the waiting one died by itself
    StandbyDied,
    /// the one we ended
    Retired,
    /// the open overlay ended: its exit code counts
    Shown,
}

/// The standby lifecycle: one child at a time, waiting while a game runs, woken by the tap.
#[derive(Debug, Default)]
pub(super) struct Life {
    phase: Phase,
    /// waiting ones that died by themselves since the last wake
    fails: u8,
    /// a game was running at the last `want`; a new game gives the budget back
    had_game: bool,
    /// the cap was logged already
    capped: bool,
    /// when the open overlay ended
    closed: Option<Instant>,
}

impl Life {
    /// How long the next waiting overlay still has to stay away, see [`STANDBY_REST`]; `None`: it may start.
    pub(super) fn rest(&self, now: Instant) -> Option<Duration> {
        let over = self.closed? + STANDBY_REST;
        Some(over.saturating_duration_since(now)).filter(|d| !d.is_zero())
    }
    /// `args`: what a waiting overlay would be started with now, `None` when no game runs.
    pub(super) fn want(&mut self, args: Option<&[String]>) -> Step {
        let has = args.is_some();
        if has && !self.had_game {
            self.fails = 0;
            self.capped = false;
        }
        self.had_game = has;
        if has && self.fails >= MAX_FAILS && matches!(self.phase, Phase::None) && !self.capped {
            self.capped = true;
            tracing::warn!(
                "overlay: the waiting process keeps failing; every tap starts one the slow way"
            );
        }
        match (&self.phase, args) {
            (Phase::None, Some(_)) if self.fails < MAX_FAILS => Step::Spawn,
            (Phase::Waiting { pid, .. }, None) => {
                let pid = *pid;
                self.phase = Phase::Retiring(pid);
                Step::Kill(pid)
            }
            (Phase::Waiting { pid, args: have }, Some(a)) if have.as_slice() != a => {
                let pid = *pid;
                self.phase = Phase::Retiring(pid);
                Step::Kill(pid)
            }
            _ => Step::Nothing,
        }
    }
    /// The waiting overlay is there.
    pub(super) fn spawned(&mut self, pid: u32, args: Vec<String>) {
        self.phase = Phase::Waiting { pid, args };
    }
    /// The process could not be started.
    pub(super) fn spawn_failed(&mut self) {
        if matches!(self.phase, Phase::None) {
            self.fails = self.fails.saturating_add(1);
        } else if matches!(self.phase, Phase::Shown(None)) {
            self.phase = Phase::None;
        }
    }
    /// The tap of the combo: `args` are the arguments an overlay would get now.
    pub(super) fn wake(&mut self, args: &[String]) -> Wake {
        match &self.phase {
            Phase::Shown(_) => Wake::Busy,
            Phase::Waiting { pid, args: have } if have.as_slice() == args => {
                let pid = *pid;
                self.phase = Phase::Shown(Some(pid));
                self.fails = 0;
                Wake::Signal(pid)
            }
            Phase::Waiting { pid, .. } => {
                let pid = *pid;
                self.phase = Phase::Shown(None);
                Wake::Spawn { kill: Some(pid) }
            }
            Phase::None | Phase::Retiring(_) => {
                self.phase = Phase::Shown(None);
                Wake::Spawn { kill: None }
            }
        }
    }
    /// The signal did not reach the waiting child (it is dead): the overlay is started the slow way.
    pub(super) fn signal_failed(&mut self) {
        self.phase = Phase::Shown(None);
        self.fails = self.fails.saturating_add(1);
    }
    /// The slow start worked.
    pub(super) fn shown_spawned(&mut self, pid: u32) {
        if self.phase == Phase::Shown(None) {
            self.phase = Phase::Shown(Some(pid));
        }
    }
    /// The process `pid` ended.
    pub(super) fn gone(&mut self, pid: u32) -> Gone {
        match &self.phase {
            Phase::Waiting { pid: p, .. } if *p == pid => {
                self.phase = Phase::None;
                self.fails = self.fails.saturating_add(1);
                Gone::StandbyDied
            }
            Phase::Retiring(p) if *p == pid => {
                self.phase = Phase::None;
                Gone::Retired
            }
            Phase::Shown(Some(p)) if *p == pid => {
                self.phase = Phase::None;
                self.closed = Some(Instant::now());
                Gone::Shown
            }
            _ => Gone::Stale,
        }
    }
    /// The pid of the waiting child.
    pub(super) fn waiting(&self) -> Option<u32> {
        match self.phase {
            Phase::Waiting { pid, .. } => Some(pid),
            _ => None,
        }
    }
    /// The pid of the child that can show a notice: the waiting one, or the one that is open.
    pub(super) fn standing(&self) -> Option<u32> {
        match self.phase {
            Phase::Shown(pid) => pid,
            _ => self.waiting(),
        }
    }
}

// ---- what the overlay's end means (pure)

/// What the console does with something the overlay asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Do {
    /// the page of a row id (`nav.library`, ...)
    Page(String),
    /// the page of a game; never starts it
    Game {
        /// its library id or uuid
        key: String,
        /// with the menu of the game open on it
        menu: bool,
    },
    Home,
    Power(guide::PowerAction),
    /// stop the running game, no question
    /// The game (its uuid) that the guide was over; empty: the newest one
    QuitGame(String),
    /// the layout editor, bound to one profile the overlay's profile page chose
    EditProfile {
        /// the game's stable id (a game scope needs it)
        game: Option<String>,
        /// "global" or "game"
        scope: String,
        /// the profile's id; empty = the Default profile
        id: String,
    },
    /// open the folder of a capture in the file manager
    Folder(String),
    /// into the game of this friend on Steam
    Join(String),
}

/// The overlay's end, read: raise the console, and do something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Outcome {
    pub raise: bool,
    pub act: Option<Do>,
}

/// The rows of the guide the console opens a page for. The session rows and the in-game page
/// (Controller order) are the overlay's own. Controller layout is the console's (the profiles page):
/// the overlay only passes the row on, since 1.29 (it had layout pages of its own before).
fn page_ok(id: &str) -> bool {
    id.starts_with("nav.")
        && ![guide::RESUME, guide::QUIT_GAME, guide::CONTROLLER_ORDER].contains(&id)
}

/// What is done when the game that is to come forward has no window
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoWindow {
    /// The user asked for the game: they are told.
    Say,
    /// The guide was closed, and the game is closing too: the console is there for it, without a word.
    Console,
}

/// Exit code 0: back to the game, no request counts. 10: raise the console, and do what
/// `request.json` says. 12: do what it says, the console stays where it is. Anything else (a
/// crash, a signal, a code nobody knows) counts as 0, and is logged.
pub(super) fn dispatch(code: Option<i32>, request: Option<GuideRequest>) -> Outcome {
    let raise = match code {
        Some(0) => {
            if request.is_some() {
                tracing::info!("overlay: a request with exit 0 is ignored");
            }
            return Outcome {
                raise: false,
                act: None,
            };
        }
        Some(c) if c == pad_combo::EXIT_TO_CONSOLE => true,
        Some(c) if c == EXIT_ACT => false,
        other => {
            tracing::warn!("overlay: ended with {other:?}; treated as a return to the game");
            return Outcome {
                raise: false,
                act: None,
            };
        }
    };
    let act = request.and_then(|r| match r {
        GuideRequest::OpenPage { page } if page_ok(&page) => Some(Do::Page(page)),
        GuideRequest::OpenPage { page } => {
            tracing::info!("overlay: no page for {page:?}");
            None
        }
        GuideRequest::OpenGame { uuid, menu } => Some(Do::Game { key: uuid, menu }),
        GuideRequest::Home => Some(Do::Home),
        GuideRequest::Power { action } => Some(Do::Power(action)),
        GuideRequest::QuitGame { uuid } => Some(Do::QuitGame(uuid)),
        GuideRequest::EditProfile {
            game, scope, id, ..
        } => match (scope.as_str(), &game) {
            // the Default profile has no id; a game's profile always has one
            ("global", _) => Some(Do::EditProfile { game, scope, id }),
            ("game", Some(_)) if !id.is_empty() => Some(Do::EditProfile { game, scope, id }),
            _ => {
                tracing::info!("overlay: no profile to edit for {scope:?} {id:?}");
                None
            }
        },
        GuideRequest::OpenFolder { path } => Some(Do::Folder(path)),
        GuideRequest::JoinFriend { who } => Some(Do::Join(who)),
    });
    // the game goes, so the console comes
    let raise = raise || matches!(act, Some(Do::QuitGame(_)));
    if code == Some(EXIT_ACT) && act.is_none() {
        tracing::warn!(
            "overlay: exit 12 without a usable request; treated as a return to the game"
        );
    }
    Outcome { raise, act }
}

/// Exit code: do what request.json says, without raising the console.
pub(super) const EXIT_ACT: i32 = 12;

// ---- the snapshot (pure parts)

/// What the snapshot needs of a library game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GameRef {
    pub key: String,
    pub name: String,
    pub favourite: bool,
    pub hidden: bool,
    pub last: Option<i64>,
}

/// The games of the two lists, as indexes into `l`: favourites in the library's order, then the
/// last played, newest first. A hidden game is in neither.
pub(super) fn snap_picks(l: &[GameRef]) -> (Vec<usize>, Vec<usize>) {
    let fav = (0..l.len())
        .filter(|&i| l[i].favourite && !l[i].hidden)
        .take(SNAP_FAVOURITES)
        .collect();
    let mut recent: Vec<usize> = (0..l.len())
        .filter(|&i| l[i].last.is_some() && !l[i].hidden)
        .collect();
    recent.sort_by_key(|&i| std::cmp::Reverse(l[i].last));
    recent.truncate(SNAP_RECENT);
    (fav, recent)
}

/// For a theme of its own: the game that runs is the first of the recent ones, however long ago it was played before (Lutris writes
/// that down when a game ends): one changes from it to another. Not a hidden one: it is in no list, only what the guide says of the
/// running game names it.
pub(super) fn running_first(recent: &mut Vec<usize>, l: &[GameRef], running: &str) {
    if let Some(i) = l.iter().position(|g| g.key == running && !g.hidden) {
        recent.retain(|j| *j != i);
        recent.insert(0, i);
        recent.truncate(SNAP_RECENT);
    }
}

/// The rows of the Player tab and of the System tab's console row (Settings), from the console's own
/// rows: the session rows and Power are the guide's, and the overlay makes the Controllers row itself
/// (its own pages, gated by InputPlumber), so none of these is in the snapshot.
fn snap_rows(l: &[MainRow]) -> (Vec<SnapRow>, Vec<SnapRow>) {
    let row = |r: &MainRow| SnapRow {
        id: r.id.clone(),
        label: r.label.clone(),
        enabled: r.enabled,
        hint: r.hint.clone(),
    };
    let user = l
        .iter()
        .filter(|r| {
            ![
                guide::RESUME,
                guide::QUIT_GAME,
                guide::CONTROLLERS,
                guide::CONTROLLER_ORDER,
                guide::CONTROLLER_SETTINGS,
                guide::LAYOUT,
                "nav.settings",
                "nav.power",
            ]
            .contains(&r.id.as_str())
        })
        .map(row)
        .collect();
    let settings = l
        .iter()
        .filter(|r| r.id == "nav.settings")
        .map(row)
        .collect();
    (user, settings)
}

/// The cover file of a game in the thumbnail folder.
pub(super) fn thumb_file(dir: &Path, key: &str) -> PathBuf {
    // the key becomes a file name: nothing but its letters, digits and dashes
    let safe: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    dir.join(format!("{safe}.png"))
}

/// The file the small picture of a game is made of: its square cover, else Lutris' own. `large`: the folder of the large upright ones,
/// for a theme that shows the games as squares: without a square one it shows all of the upright one, and that is to be the large one.
fn thumb_source(
    own: Option<PathBuf>,
    g: &lco_core::library::Game,
    squares: &Path,
    large: Option<&Path>,
) -> Option<PathBuf> {
    crate::heroes::square_file(squares, g.id, &g.slug)
        .or_else(|| {
            let mark = data::mark(own.as_deref());
            crate::heroes::cover_file(large?, g.id, &g.slug, &mark)
        })
        .or(own)
}

/// The request the overlay left: read, and deleted so that nobody acts on it twice.
fn take_request() -> Option<GuideRequest> {
    let path = guide::request_path();
    if !path.exists() {
        return None;
    }
    let r = GuideRequestFile::read(&path);
    let _ = std::fs::remove_file(&path);
    match r {
        Ok(f) => Some(f.request),
        Err(e) => {
            tracing::warn!("overlay: the request could not be read: {e}");
            None
        }
    }
}

/// Make the small cover of `src` at `out` unless it is there and not older. True: written.
fn make_thumb(src: &Path, out: &Path) -> bool {
    make_thumb_in(src, out, THUMB_W, THUMB_W * 3 / 2)
}

/// [`make_thumb`] for Steam's own picture, which is wide (460 x 215): up to 460 wide, so the
/// confirm's square box has enough of it.
pub(super) fn make_wide_thumb(src: &Path, out: &Path) -> bool {
    make_thumb_in(src, out, 460, 460)
}

fn make_thumb_in(src: &Path, out: &Path, w: u32, h: u32) -> bool {
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if let (Some(o), Some(s)) = (time(out), time(src))
        && o >= s
        && std::fs::metadata(out).is_ok_and(|m| m.len() > 0)
    {
        return false;
    }
    let Ok(img) = image::open(src) else {
        return false;
    };
    let small = img.thumbnail(w, h);
    let tmp = out.with_extension(format!("{}.tmp", std::process::id()));
    let done = small
        .save_with_format(&tmp, image::ImageFormat::Png)
        .is_ok()
        && std::fs::rename(&tmp, out).is_ok();
    if !done {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// lco-input's button as the combo's.
fn pad_button(b: Btn) -> PadButton {
    match b {
        Btn::DPadUp => PadButton::Up,
        Btn::DPadDown => PadButton::Down,
        Btn::DPadLeft => PadButton::Left,
        Btn::DPadRight => PadButton::Right,
        Btn::South => PadButton::A,
        Btn::East => PadButton::B,
        Btn::West => PadButton::X,
        Btn::North => PadButton::Y,
        Btn::Start => PadButton::Start,
        Btn::Select => PadButton::Back,
        Btn::LeftShoulder => PadButton::Lb,
        Btn::RightShoulder => PadButton::Rb,
        Btn::Guide => PadButton::Guide,
        Btn::LeftStick => PadButton::Ls,
        Btn::RightStick => PadButton::Rs,
    }
}

/// The pad buttons held: the reader's buttons and the two triggers.
pub(super) fn held_set(down: &[Btn], lt: bool, rt: bool) -> BTreeSet<PadButton> {
    let mut held: BTreeSet<PadButton> = down.iter().map(|b| pad_button(*b)).collect();
    if lt {
        held.insert(PadButton::Lt);
    }
    if rt {
        held.insert(PadButton::Rt);
    }
    held
}

/// `--game-key <id>` for the overlay: the layouts file names the game by it.
fn game_key_args(game: Option<String>) -> Vec<String> {
    game.map(|k| vec!["--game-key".to_string(), k])
        .unwrap_or_default()
}

impl Live {
    /// The held buttons changed (from the pad reader, also while this window is not in front).
    pub(super) fn buttons_held(self: &Rc<Live>, down: &[Btn], lt: bool, rt: bool) {
        let held = held_set(down, lt, rt);
        // the reconcile waits while a button of the combo is down (a load releases held buttons)
        layout_apply::set_pad_down(&held.iter().copied().collect::<Vec<_>>());
        let all = self.shared.combo().iter().all(|b| held.contains(b));
        let o = &self.overlay;
        let eligible = !self.focused.get() && !self.running.borrow().is_empty() && !o.child.get();
        let edge = o.press.borrow_mut().step(all, eligible);
        match edge {
            Edge::Down => {
                self.halt_look_ahead();
                self.memory_ahead();
                let me = Rc::downgrade(self);
                o.timer
                    .start(TimerMode::SingleShot, pad_combo::HOLD, move || {
                        if let Some(h) = me.upgrade()
                            && h.overlay.press.borrow_mut().hold()
                        {
                            if h.shared.home_first() && h.shared.overlay_on() {
                                h.overlay_open();
                            } else {
                                h.home_sound();
                                h.to_console();
                            }
                        }
                    });
            }
            Edge::Tap => {
                o.timer.stop();
                // no overlay: a tap is a hold, the console comes to the front
                if self.shared.overlay_on() && !self.shared.home_first() {
                    self.overlay_open();
                } else {
                    self.home_sound();
                    self.to_console();
                }
            }
            Edge::Up => o.timer.stop(),
            Edge::None => {}
        }
        // the browser app in front owns these buttons (the guide's combo and its chords go first)
        let web = |me: &Live| {
            edge == Edge::None
                && !all
                && !held.contains(&PadButton::Guide)
                && eligible
                && me.browser_in_front()
        };
        let fresh = |b: PadButton, cell: &Cell<bool>| {
            let d = held.contains(&b);
            !cell.replace(d) && d
        };
        // Y over the browser: the tab strip shows while it is held, and turns over when it is let
        // go (on stays on, off stays off when LB / RB went back or forward meanwhile)
        let y = held.contains(&PadButton::Y);
        let y_was_down = o.y_down.replace(y);
        if y && !y_was_down && web(self) {
            o.y_was.set(Some(o.strip.get()));
            o.y_turned.set(false);
            self.browser_strip_sync();
        } else if !y && let Some(was) = o.y_was.take() {
            let now = if o.y_turned.get() { was } else { !was };
            o.strip.set(now);
            tracing::info!(
                "browser pad: Y let go, tab strip {}",
                if now { "on" } else { "off" }
            );
            self.browser_strip_sync();
        } else if y && !y_was_down {
            self.browser_skip_say("Y", edge, all, &held, eligible);
        }
        // L3 / R3 over the browser: zoom out / in (the notice comes with the browser's new state);
        // LB / RB: the tab before / after, with Y held back / forward; Start: the browser's bar
        let (l3, r3) = (
            fresh(PadButton::Ls, &o.l3_down),
            fresh(PadButton::Rs, &o.r3_down),
        );
        let (lb, rb) = (
            fresh(PadButton::Lb, &o.lb_down),
            fresh(PadButton::Rb, &o.rb_down),
        );
        let start = fresh(PadButton::Start, &o.start_down);
        if (l3 || r3 || lb || rb || start) && web(self) {
            use lco_core::browser::link::Cmd;
            if l3 || r3 {
                let step = if l3 { -1 } else { 1 };
                super::web::send(&Cmd::Zoom { step });
            }
            if (lb || rb) && o.y_was.get().is_some() {
                o.y_turned.set(true);
                let cmd = if lb { Cmd::Back } else { Cmd::Forward };
                let sent = super::web::send(&cmd);
                tracing::info!(
                    "browser pad: Y+{} → {cmd:?} (sent {sent})",
                    if lb { "LB" } else { "RB" }
                );
            } else if lb || rb {
                let by = if lb { -1 } else { 1 };
                let turned = super::web::turn_tab(by);
                tracing::info!(
                    "browser pad: {} → the tab {} ({})",
                    if lb { "LB" } else { "RB" },
                    if lb { "before" } else { "after" },
                    if turned { "turned" } else { "none that side" }
                );
            }
            if start {
                tracing::info!("browser pad: Start → the bar");
                self.overlay_open_on(lco_core::guide::PAGE_BROWSER);
            }
        } else if lb || rb || start {
            let name = if start {
                "Start"
            } else if lb {
                "LB"
            } else {
                "RB"
            };
            self.browser_skip_say(name, edge, all, &held, eligible);
        }
        // a chord partner fired while Guide is held: the hold and the tap are used up
        if self.chords_step(&held) {
            o.press.borrow_mut().swallow();
            o.timer.stop();
        }
    }

    /// The browser app has the pads: it is in front, and neither the console nor the overlay is.
    pub(super) fn browser_in_front(&self) -> bool {
        let a = layout_apply::active();
        !a.ui_front && !a.overlay_open && a.game.as_deref() == Some(&*super::web::browser_key())
    }

    /// A browser button was pressed while the browser owns the pads but did not take it: why, in
    /// the log (a press that did nothing can be told from one that never came).
    fn browser_skip_say(
        &self,
        name: &str,
        edge: Edge,
        all: bool,
        held: &BTreeSet<PadButton>,
        eligible: bool,
    ) {
        let a = layout_apply::active();
        if a.game.as_deref() != Some(&*super::web::browser_key()) {
            return;
        }
        tracing::info!(
            "browser pad: {name} not taken (edge {edge:?}, combo held {all}, guide held {}, \
             may act {eligible}: console focus {}, running {}, overlay up {}; console in front {}, \
             overlay open {})",
            held.contains(&PadButton::Guide),
            self.focused.get(),
            self.running.borrow().len(),
            self.overlay.child.get(),
            a.ui_front,
            a.overlay_open
        );
    }

    /// The browser's tab strip as it should be now (shown while the browser is in front and the strip
    /// stands or Y is held), for the waiting overlay: written and told when it changed. An overlay
    /// that starts reads the file, so none needs to wait for it. Called when Y changes, when who is
    /// in front changes (the layout's pass is done) and when the browser goes.
    pub(super) fn browser_strip_sync(&self) {
        let o = &self.overlay;
        let held = o.y_was.get().is_some();
        let on = self.browser_in_front() && (o.strip.get() || held);
        let want = lco_core::guide::Strip::new(on, on && held);
        if o.strip_put.get() == Some(want) {
            return;
        }
        if let Err(e) = want.write(&lco_core::guide::strip_path()) {
            tracing::warn!("browser: tab strip not written: {e}");
            return;
        }
        o.strip_put.set(Some(want));
        tracing::debug!("browser: tab strip {want:?}");
        if let Some(pid) = o.life.borrow().waiting() {
            send(pid, libc::SIGUSR2);
        }
    }

    /// The browser went (its helper is gone): its tab strip is off, the next one starts without.
    pub(super) fn browser_strip_off(&self) {
        self.overlay.strip.set(false);
        self.overlay.y_was.set(None);
        self.browser_strip_sync();
    }

    /// A short notice over the app in front (the browser's downloads and zoom), drawn by the waiting
    /// overlay without taking the input. Dropped when no overlay waits (one is open or starting).
    pub(super) fn notice(&self, n: &lco_core::guide::Notice) {
        if self.notice_waiting(&self.as_over(n)) {
            self.over_sound(&n.kind);
        }
    }

    /// 1.57: `n` with the time the theme gives a notice over a game.
    pub(super) fn as_over(&self, n: &lco_core::guide::Notice) -> lco_core::guide::Notice {
        lco_core::guide::Notice {
            ms: self.over_ms(u64::from(n.ms)) as u32,
            ..n.clone()
        }
    }

    /// [`Live::notice`] as it is: no time of the theme's and no sound.
    pub(super) fn notice_waiting(&self, n: &lco_core::guide::Notice) -> bool {
        let pid = self.overlay.life.borrow().waiting();
        notice_to(pid, n)
    }

    /// [`Live::notice_any`] as it is: no time of the theme's and no sound.
    pub(super) fn notice_standing(&self, n: &lco_core::guide::Notice) -> bool {
        let pid = self.overlay.life.borrow().standing();
        notice_to(pid, n)
    }

    /// [`Live::notice`] for one that is shown over the open overlay too (a controller came or went). False: there is
    /// no overlay to show it.
    pub(super) fn notice_any(&self, n: &lco_core::guide::Notice) -> bool {
        let sent = self.notice_standing(&self.as_over(n));
        if sent {
            self.over_sound(&n.kind);
        }
        sent
    }

    /// An overlay is there that can show a notice over the game.
    pub(super) fn overlay_tells(&self) -> bool {
        self.overlay.life.borrow().standing().is_some()
    }

    /// The combo is held, and no partner of a chord came so far.
    pub(super) fn overlay_pressed(&self) -> bool {
        self.overlay.press.borrow().open()
    }

    /// The window got or lost the focus: a press that was going on is over.
    pub(super) fn overlay_focus(&self) {
        self.overlay.timer.stop();
        self.overlay.press.borrow_mut().reset();
    }

    /// The console comes to the front, as when the user asks for it. The sounds and the music follow the
    /// window's focus, so once it was asked for, the focus the window really has is taken over if
    /// the event did not come, and one more ask is made if it is still behind.
    pub(super) fn to_console(self: &Rc<Live>) {
        self.overlay.press.borrow_mut().reset();
        if self.trial {
            #[cfg(test)]
            self.overlay
                .asked_front
                .set(self.overlay.asked_front.get() + 1);
            tracing::info!("the console was asked to come to the front");
            return;
        }
        self.memory_back();
        if !self.focused.get() {
            self.start_page_goes();
        }
        // leaving the game for the console: the game is halted from now on, not only once the
        // focus has come. The word first: noting the front syncs the halt as well, and one that still says
        // "in the game" throws away what KWin was asked ahead
        self.halt.asked.set(true);
        if self.focused.get() {
            self.halt_sync();
        } else {
            self.halt_note_front();
        }
        // it shows once the game stands still and its picture has gone dark
        self.leave_game();
        self.halt_then(|h| h.when_black(|h| h.console_front()));
    }

    /// The console's window is raised, and once more if it is still behind a little later.
    fn console_front(self: &Rc<Live>) {
        // back in the game meanwhile (its window was asked for)
        if !self.halt.asked.get() {
            self.arrival_over();
            return;
        }
        let bring = || {
            std::thread::spawn(|| {
                use lco_desktop::activate::{Activator, Chain};
                let r = Chain::standard(std::process::id(), None).bring_to_front();
                tracing::info!("console to the front: {r:?}");
            });
        };
        bring();
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(BACK_RETRY, move || {
            if let Some(h) = me.upgrade() {
                h.focus_resync();
                if !h.focused.get() && !h.overlay.child.get() {
                    bring();
                    let me = Rc::downgrade(&h);
                    slint::Timer::single_shot(BACK_RETRY, move || {
                        if let Some(h) = me.upgrade() {
                            h.focus_resync();
                            // it does not come: the game goes on, and is seen again
                            if !h.focused.get() {
                                h.arrival_over();
                            }
                            h.halt_asked_over();
                        }
                    });
                } else {
                    h.halt_asked_over();
                }
            }
        });
    }

    /// What the window really has for the focus is taken over when the console believes otherwise
    /// (never claims the focus the window does not have).
    fn focus_resync(self: &Rc<Live>) {
        use slint::winit_030::WinitWindowAccessor;
        let real = self.c().and_then(|c| {
            c.window()
                .with_winit_window(|w: &slint::winit_030::winit::window::Window| w.has_focus())
        });
        if let Some(real) = real
            && real != self.focused.get()
        {
            tracing::info!("console focus taken from the window: {real}");
            self.focus_changed(real);
        }
    }

    /// The last game ended: the console comes back to the front, unless the user is in another
    /// window by now ([`Mode::IfIdle`](lco_desktop::activate::Mode::IfIdle): a window of the ended
    /// game, a desktop or nothing counts as idle). Without this the console can stay unfocused, and
    /// its music waits for the focus. One retry, as a closing game may still hold the focus. Not
    /// when the user turned `take_focus` off.
    pub(super) fn back_after_game(self: &Rc<Live>, ended: Vec<u32>) {
        // (it is asked for already when the game was quit from the guide)
        if self.focused.get() || self.halt.asked.get() || !self.shared.take_focus() {
            return;
        }
        if self.trial {
            tracing::info!("the console would come back to the front");
            return;
        }
        let bring = |ended: Vec<u32>| {
            std::thread::spawn(move || {
                use lco_desktop::activate::{Activator, Chain, Mode};
                let r = Chain::standard(std::process::id(), None)
                    .bring_to_front_mode(&Mode::IfIdle(ended));
                tracing::info!("console back after the game: {r:?}");
            });
        };
        bring(ended.clone());
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(BACK_RETRY, move || {
            if let Some(h) = me.upgrade()
                && !h.focused.get()
                && h.running.borrow().is_empty()
            {
                bring(ended);
            }
        });
    }

    /// The command line of the overlay: the output, the newest game, the theme's style file (NXE's, where the theme has none: see
    /// `manifest.rs`) and the library it is written with.
    pub(super) fn overlay_args(&self) -> Vec<String> {
        let mut a = vec!["--overlay".to_string()];
        let out = self.shared.output();
        if !out.is_empty() {
            a.extend(["--output".into(), out]);
        }
        if let Some(g) = self.running.borrow().last() {
            a.extend(["--game".into(), g.uuid.clone()]);
        }
        // the layouts file names the game by this, not by Lutris's id
        a.extend(game_key_args(layout_apply::active().game));
        let file = str_of(&self.table("overlay"), "file");
        if !file.is_empty() {
            let p = self.look.join(&file);
            if p.is_file() {
                a.extend(["--style".into(), p.to_string_lossy().into_owned()]);
                let lib = self.files.join("lib/lco");
                a.extend(["--lib".into(), lib.to_string_lossy().into_owned()]);
            }
        }
        a
    }

    /// The arguments of the waiting overlay: the usual ones and `--standby`.
    fn standby_args(&self) -> Vec<String> {
        let mut a = self.overlay_args();
        a.insert(1, "--standby".to_string());
        a
    }

    /// Open the overlay over the game: the waiting one is woken, else a new one is started. One at
    /// a time.
    pub(super) fn overlay_open(self: &Rc<Live>) {
        self.overlay_open_on("");
    }

    /// Open the overlay on a page: `""` the guide, [`lco_core::guide::PAGE_BROWSER`] the browser's
    /// bar.
    pub(super) fn overlay_open_on(self: &Rc<Live>, page: &'static str) {
        if self.overlay.child.get() || self.running.borrow().is_empty() {
            return;
        }
        if !self.shared.overlay_on() {
            tracing::info!("overlay: off, nothing opens (page {page:?})");
            return;
        }
        self.overlay.page.set(page);
        // back over the game after all
        self.arrival_over();
        if self.running.borrow().is_empty() {
            // it was being quit
            return;
        }
        // said when the button went down; here for the ways without one
        self.overlay_word(Word::Wake);
        let args = self.overlay_args();
        if self.trial {
            tracing::info!("the overlay was asked for: {args:?}");
            return;
        }
        tracing::info!("overlay: asked for (page {page:?})");
        // the pads go to the console's neutral layout first, so that the overlay is moved with the menu
        // buttons; `child` is set now, so that a second press cannot start another
        self.overlay.child.set(true);
        // the game was in front: it is halted while the overlay is up, from now on. The overlay shows when the game
        // stands still and the pads are in place
        self.halt.asked.set(false);
        self.halt_note_front();
        self.layout_reconcile_then(
            |a| {
                a.ui_front = true;
                a.overlay_open = true;
            },
            move |h, _| h.halt_then(move |h| h.overlay_show(args)),
        );
    }

    /// Listen for the sounds of the overlay (it has no audio): each datagram names a slot, which is
    /// played as the console's own sound (the "sounds" setting, the volume and `quiet` count).
    pub(super) fn sound_listen(self: &Rc<Live>) {
        if self.trial {
            return;
        }
        let path = guide_sound::sound_path();
        // a console that is still shutting down may hold the socket: this one waits for it in its own
        // thread, then serves
        let spawned = std::thread::Builder::new()
            .name("lco-overlay-sound".into())
            .spawn(move || {
                let wait = std::time::Duration::from_secs(SOUND_WAIT_SECS);
                let step = std::time::Duration::from_millis(500);
                let Some(sock) = sound_bind(&path, &SOUND_BOUND, wait, step) else {
                    return;
                };
                // the longest datagram is a command for the browser's helper
                let mut buf = vec![0u8; lco_core::browser::bar::MAX_DATAGRAM];
                while let Ok(n) = sock.recv(&mut buf) {
                    if let Some((key, set)) = guide_sound::parse_set(&buf[..n]) {
                        let key = key.to_string();
                        post(move |h| h.overlay_set(&key, set));
                    } else if let Some(slot) = guide_sound::parse_slot(&buf[..n]) {
                        let slot = slot.to_string();
                        post(move |h| h.sound(&slot));
                    } else if let Some(slot) = guide_sound::parse_soft(&buf[..n]) {
                        let slot = slot.to_string();
                        post(move |h| h.sound_at(&slot, guide_sound::SOFT));
                    } else if let Some(ask) = lco_core::notices::Ask::parse(&buf[..n]) {
                        // 1.49: the list of what came by itself, in the guide over a game
                        post(move |h| h.notices_ask(ask));
                    } else if let Some(id) = guide_sound::parse_press(&buf[..n]) {
                        // 1.49: the card of the song in the guide over a game (its sound comes by itself); 1.53: Sleep
                        post(move |h| {
                            if !h.song_press(id) {
                                h.power_under_guide(id);
                            }
                        });
                    } else if guide_sound::is_console_next(&buf[..n]) {
                        // 1.51: the game goes dark behind the guide, which goes in a moment
                        post(|h| {
                            if h.overlay_child() {
                                h.leave_game();
                            }
                        });
                    } else if guide_sound::is_layouts_saved(&buf[..n]) {
                        // a game may want other controllers from now on
                        post(|h| h.playing_tick());
                    } else if let Some(cmd) = lco_core::browser::bar::parse_datagram(&buf[..n]) {
                        use lco_core::browser::link::{Cmd, Edit};
                        if cmd == (Cmd::Edit { op: Edit::Enter }) {
                            // Enter of the page keyboard: a real key, as a keyboard's (a page
                            // listens for the key, not for its effect)
                            super::web::enter_soon();
                        } else if !super::web::send(&cmd) {
                            // the browser bar of the overlay: straight on to the helper (its
                            // link is shared between threads)
                            tracing::info!("browser bar: no helper for {cmd:?}");
                        }
                    }
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("overlay sounds: no thread: {e}");
        }
    }

    /// The overlay asked for a pad to go on an action set: it is stored here (the console owns the sets), the
    /// overlay's file is brought up to date and the pads are matched (neutral while the overlay is up; the
    /// set loads when it closes).
    fn overlay_set(self: &Rc<Live>, key: &str, set: usize) {
        layout_sets::set_current(key, set);
        let _ = guide_sound::write_sets_to(&guide_sound::sets_path(), &layout_sets::all());
        self.layout_reconcile(|_| {});
    }

    /// The game stands still and the overlay's pads are in place: the snapshot is written, then the waiting
    /// process is woken (SIGUSR1) or, when there is none, a new one is started.
    fn overlay_show(self: &Rc<Live>, _asked: Vec<String>) {
        // switched off since it was asked for: the game gets its pads back
        if !self.shared.overlay_on() {
            tracing::info!("overlay: off, nothing opens");
            self.overlay.child.set(false);
            self.halt_sync();
            let front = self.focused.get();
            self.layout_reconcile(move |a| {
                a.overlay_open = false;
                a.ui_front = front;
            });
            return;
        }
        // what the overlay is given is read again now: the layout key may have come since the tap
        let args = self.overlay_args();
        self.guide_write();
        // an answer of an earlier overlay is not this one's
        let _ = std::fs::remove_file(guide::request_path());
        let step = self.overlay.life.borrow_mut().wake(&self.standby_args());
        self.life_static();
        // the console is silent while a game runs: the overlay's sounds pass from here on, and the one
        // for opening is played here, as the console plays it for its own guide
        self.audio.send(Cmd::Overlay(true));
        self.sound("open");
        match step {
            Wake::Busy => {}
            Wake::Signal(pid) => {
                if !send(pid, libc::SIGUSR1) {
                    tracing::warn!("overlay: the waiting process {pid} is gone; starting one");
                    self.overlay.life.borrow_mut().signal_failed();
                    self.life_static();
                    self.overlay_spawn(args);
                }
            }
            Wake::Spawn { kill } => {
                if let Some(pid) = kill {
                    tracing::info!("overlay: the waiting process {pid} is out of date");
                    self.terminate(pid);
                }
                self.overlay_spawn(args);
            }
        }
        self.memory_soon();
    }

    /// Start an overlay that opens at once.
    fn overlay_spawn(self: &Rc<Live>, args: Vec<String>) {
        match self.spawn_child(&args) {
            Ok(pid) => self.overlay.life.borrow_mut().shown_spawned(pid),
            Err(e) => {
                tracing::warn!("the overlay did not start: {e}");
                self.overlay.child.set(false);
                self.audio.send(Cmd::Overlay(false));
                self.overlay.life.borrow_mut().spawn_failed();
                self.halt_sync();
                let front = self.focused.get();
                self.layout_reconcile(move |a| {
                    a.overlay_open = false;
                    a.ui_front = front;
                });
                self.toast("The overlay could not be opened.");
            }
        }
    }

    /// Start the console's own binary with `args`; its end is posted back.
    fn spawn_child(self: &Rc<Live>, args: &[String]) -> std::io::Result<u32> {
        use std::os::unix::process::CommandExt;
        // the running console's own build, also after an install replaced its file
        let mut cmd = lco_core::self_exe::command()?;
        cmd.args(args).stdin(std::process::Stdio::null());
        let words = [Word::Rest.signal(), Word::Wake.signal()];
        // SAFETY: only prctl(2) and sigprocmask(2), which is safe between fork and exec. The overlay goes with the
        // console when the console is killed (the death signal follows the thread that started
        // it: this is the UI thread, which lives as long as the console).
        unsafe {
            cmd.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                // SIGUSR1 (the tap) stays pending until the overlay has its handler: the mask
                // survives exec, the overlay unblocks it once the handlers are in
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                libc::sigaddset(&mut set, libc::SIGUSR1);
                // SIGUSR2 (a notice) the same: its default would end the process
                libc::sigaddset(&mut set, libc::SIGUSR2);
                // and the words about its memory, which it waits for with them blocked
                for w in words {
                    libc::sigaddset(&mut set, w);
                }
                libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
                Ok(())
            });
        }
        let mut child = cmd.spawn()?;
        let pid = child.id();
        let alive = Arc::new(AtomicBool::new(true));
        self.overlay.alive.borrow_mut().insert(pid, alive.clone());
        std::thread::spawn(move || {
            let code = child.wait().ok().and_then(|s| s.code());
            alive.store(false, Ordering::SeqCst);
            post(move |h| h.overlay_exited(pid, code));
        });
        Ok(pid)
    }

    /// SIGTERM, and a SIGKILL if it is still there after a while.
    fn terminate(&self, pid: u32) {
        send(pid, libc::SIGTERM);
        if let Some(alive) = self.overlay.alive.borrow().get(&pid).cloned() {
            std::thread::spawn(move || {
                std::thread::sleep(GRACE);
                if alive.load(Ordering::SeqCst) {
                    send(pid, libc::SIGKILL);
                }
            });
        }
    }

    /// The static for the console's exit follows the waiting child.
    fn life_static(&self) {
        let pid = self.overlay.life.borrow().waiting().unwrap_or(0);
        STANDBY_PID.store(pid, Ordering::SeqCst);
    }

    /// What a waiting overlay would be started with now; `None`: none is wanted (no game, or the overlay
    /// is off).
    fn standby_wanted(&self) -> Option<Vec<String>> {
        (self.shared.overlay_on() && !self.running.borrow().is_empty()).then(|| self.standby_args())
    }

    /// The overlay was switched on or off, by the setting or by the desktop's word: the waiting process
    /// ends or starts, the radial menus and the pads' profiles follow, and themes are told.
    pub(super) fn overlay_changed(self: &Rc<Live>) {
        let on = self.shared.overlay_on();
        tracing::info!("overlay: {}", if on { "on" } else { "off" });
        // one word for the whole process: a try (and the tests) leave it alone
        if !self.trial {
            lco_desktop::layout_sets::set_overlay_on(on);
        }
        self.overlay_standby_sync();
        self.layout_reconcile(|_| {});
        self.put_features();
    }

    /// The desktop said whether it can draw the overlay. Only a clear no changes anything.
    pub(super) fn overlay_desktop(self: &Rc<Live>, answer: lco_desktop::layer_shell::Shell) {
        if let lco_desktop::layer_shell::Shell::No(why) = answer {
            tracing::info!("overlay: {why}");
            let was = self.shared.overlay_on();
            self.shared.set_overlay_cannot(why);
            if was {
                self.overlay_changed();
            }
        }
    }

    /// A game runs: one overlay waits for the tap (started, compiled, no surface); no game: none.
    /// Called when the games change and after every overlay process ends. Right after the open one closed it
    /// calls itself again later.
    pub(super) fn overlay_standby_sync(self: &Rc<Live>) {
        if self.trial {
            return;
        }
        let args = self.standby_wanted();
        let rest = self.overlay.life.borrow().rest(Instant::now());
        if let Some(rest) = rest.filter(|_| args.is_some()) {
            let me = Rc::downgrade(self);
            self.overlay
                .rest
                .start(TimerMode::SingleShot, rest, move || {
                    if let Some(h) = me.upgrade() {
                        h.overlay_standby_sync();
                    }
                });
            return;
        }
        let step = self.overlay.life.borrow_mut().want(args.as_deref());
        match (step, args) {
            (Step::Spawn, Some(args)) => {
                self.guide_prepare();
                match self.spawn_child(&args) {
                    Ok(pid) => {
                        tracing::info!("overlay: waiting as {pid}");
                        self.overlay.life.borrow_mut().spawned(pid, args);
                        // it goes to rest as the one before it did
                        self.memory_anew();
                    }
                    Err(e) => {
                        tracing::warn!("the waiting overlay did not start: {e}");
                        self.overlay.life.borrow_mut().spawn_failed();
                    }
                }
            }
            (Step::Kill(pid), _) => self.terminate(pid),
            _ => {}
        }
        self.life_static();
    }

    /// An overlay process ended.
    fn overlay_exited(self: &Rc<Live>, pid: u32, code: Option<i32>) {
        self.overlay.alive.borrow_mut().remove(&pid);
        let gone = self.overlay.life.borrow_mut().gone(pid);
        match gone {
            Gone::Shown => self.overlay_done(code),
            Gone::StandbyDied => {
                tracing::warn!("overlay: the waiting process ended by itself ({code:?})")
            }
            Gone::Retired | Gone::Stale => {}
        }
        if !self.overlay.child.get() {
            self.audio.send(Cmd::Overlay(false));
        }
        self.halt_sync();
        self.life_static();
        self.overlay_standby_sync();
    }

    /// Is the overlay process there?
    pub(super) fn overlay_child(&self) -> bool {
        self.overlay.child.get()
    }

    /// A word to the waiting overlay about its memory (nobody to say it to: nothing happens).
    pub(super) fn overlay_word(&self, w: Word) {
        if let Some(pid) = self.overlay.life.borrow().waiting() {
            send(pid, w.signal());
        }
    }

    /// The open overlay ended: 10 asks for the console, 12 for something done without it; a game it
    /// stopped must disappear.
    fn overlay_done(self: &Rc<Live>, code: Option<i32>) {
        self.overlay.child.set(false);
        self.audio.send(Cmd::Overlay(false));
        self.overlay.press.borrow_mut().reset();
        let request = take_request();
        let out = dispatch(code, request);
        // the console is next: the game stays halted in between (a game let go for a moment and
        // stopped again can hang); `to_console` below ends the wait
        if out.raise && !self.trial {
            self.halt.asked.set(true);
        }
        // the overlay is gone: the game gets its layout back, unless the console was asked for
        let asked = out.raise.then_some(pad_combo::EXIT_TO_CONSOLE);
        let front = layout::front_after_overlay(asked, self.focused.get());
        self.layout_reconcile(move |a| {
            a.overlay_open = false;
            a.ui_front = front;
        });
        self.layout_reload();
        let acted = out.act.is_some();
        if out.raise {
            // before a page is opened over it
            self.start_page_goes();
        }
        if let Some(act) = out.act {
            self.overlay_act(act, out.raise);
        }
        if !out.raise {
            // it said the console comes next, and ended otherwise
            self.arrival_over();
        }
        if out.raise {
            self.to_console();
        } else if !acted {
            if self.running.borrow().is_empty() {
                // the game ended while the overlay was up: the console, as after any game
                self.back_after_game(self.ended.borrow().clone());
            } else {
                // back to the game: KWin gives the focus to whatever was used last, which can be Steam
                self.raise_game();
            }
        }
        if let Some(t) = self.tracker.borrow().as_ref() {
            t.poke();
        }
        // back to the game: it goes on; to the console: it stays halted
        self.halt_sync();
    }

    /// What the overlay asked the console to do.
    fn overlay_act(self: &Rc<Live>, act: Do, raised: bool) {
        match act {
            Do::Page(id) => {
                self.close_layers();
                self.invoke(&id, "");
                // Search over the running game: B goes back to the in-game guide it came from
                if id == "nav.search" && !self.running.borrow().is_empty() {
                    self.search_back.set(true);
                }
            }
            Do::Home => {
                self.close_layers();
                self.invoke("nav.home", "");
            }
            Do::Game { key, menu } => {
                self.close_layers();
                match self.game_key(&key) {
                    // the page only: the game is not started
                    Some(k) => {
                        self.go("game", &k, "");
                        if menu {
                            self.open_layer("context-menu", &k);
                        }
                    }
                    None => {
                        tracing::warn!("overlay: no game {key:?}");
                        if raised {
                            self.toast("That game was not found.");
                        }
                    }
                }
            }
            Do::Join(who) => self.friends_join_who(&who),
            Do::Power(a) => {
                use guide::PowerAction as P;
                match a {
                    P::Restart => self.power_do(lco_desktop::power::PowerAction::Restart),
                    P::Shutdown => self.power_do(lco_desktop::power::PowerAction::ShutDown),
                    P::Quit => {
                        let _ = slint::quit_event_loop();
                    }
                }
            }
            Do::EditProfile { game, scope, id } => {
                self.close_layers();
                let id = (!id.is_empty()).then_some(id);
                let scope = match (scope.as_str(), game) {
                    ("game", Some(key)) => lco_desktop::layout::Scope::Game {
                        name: key.clone(),
                        key,
                    },
                    _ => lco_desktop::layout::Scope::Global,
                };
                self.layout_profile_open(super::layout::ProfileRef { scope, id });
            }
            Do::Folder(dir) => {
                let (pictures, videos) = lco_core::share::user_dirs();
                match lco_core::captures::folder(Path::new(&dir), &pictures, &videos) {
                    Some(d) => super::open(&d),
                    None => {
                        tracing::warn!("overlay: {dir:?} is no folder of the captures");
                        self.toast("The folder could not be opened.");
                    }
                }
            }
            // the overlay asked already
            Do::QuitGame(uuid) => self.quit_game(&uuid),
        }
    }

    /// The library key of what the overlay named: a key of the library, or the uuid of a running game.
    pub(super) fn game_key(&self, name: &str) -> Option<String> {
        if self.rows.borrow().iter().any(|r| r.key == name) {
            return Some(name.to_string());
        }
        let id = self
            .running
            .borrow()
            .iter()
            .find(|r| r.uuid == name)
            .and_then(|r| r.game_id)?;
        let k = id.to_string();
        self.rows.borrow().iter().any(|r| r.key == k).then_some(k)
    }

    // ---- the snapshot

    /// The library was read: the covers of the snapshot come from these games.
    pub(super) fn overlay_library(&self, games: &[lco_core::library::Game]) {
        *self.overlay.games.borrow_mut() = games.to_vec();
        self.overlay_covers();
    }
    /// The covers are other ones than a moment ago: the guide over a game that runs gets them, too.
    pub(super) fn overlay_covers(&self) {
        if !self.trial && !self.running.borrow().is_empty() {
            self.guide_prepare();
        }
    }

    /// Lutris' own cover of a game of the library, and the mark the names of its other covers have.
    pub(super) fn own_cover(&self, id: i64) -> Cover {
        let l = self.overlay.games.borrow();
        let g = l.iter().find(|g| g.id == id);
        let file = g.and_then(|g| lco_core::media::Media::new(self.paths.clone()).cover(g));
        Cover {
            mark: data::mark(file.as_deref()),
            file,
        }
    }

    /// The folder of the games' small pictures. Every theme has square covers of its own, so it has a folder of its own for these, too.
    fn thumbs_dir(&self) -> PathBuf {
        let id = self.theme_id.as_deref().unwrap_or("nxe");
        guide::thumbs_dir().join("themes").join(id)
    }

    /// The pictures of a game were changed: its small one is made anew, whatever its cover is now.
    pub(super) fn thumb_forget(&self, id: i64) {
        if !self.trial {
            let _ = std::fs::remove_file(thumb_file(&self.thumbs_dir(), &id.to_string()));
        }
    }

    /// The snapshot as the guide of the overlay needs it now.
    pub(super) fn guide_snapshot(&self) -> GuideSnapshot {
        let facts = self.guide_facts();
        let (user_rows, settings_rows) = snap_rows(&main_row_specs(&facts));
        let rows = self.rows.borrow();
        let refs: Vec<GameRef> = rows
            .iter()
            .map(|r| GameRef {
                key: r.key.clone(),
                name: r.name.clone(),
                favourite: r.favourite,
                hidden: r.hidden,
                last: r.last,
            })
            .collect();
        let (fav, mut recent) = snap_picks(&refs);
        if let (true, Some(r)) = (self.theme_id.is_some(), &facts.running) {
            running_first(&mut recent, &refs, &r.id);
        }
        let dir = self.thumbs_dir();
        let upright = self.guide_sizes().upright();
        let game = |i: usize| {
            let g = &refs[i];
            let t = thumb_file(&dir, &g.key);
            SnapGame {
                cover: upright.then(|| self.own_cover(rows[i].id).file).flatten(),
                id: g.key.clone(),
                // the library has no Lutris uuid for a game that does not run: the key stands in,
                // and the console reads either
                uuid: g.key.clone(),
                name: g.name.clone(),
                thumbnail: t.is_file().then_some(t),
            }
        };
        // the picture of the game that runs, for the confirm of its quit
        let running_thumbnail = facts
            .running
            .as_ref()
            .map(|r| thumb_file(&dir, &r.id))
            .filter(|t| t.is_file())
            .or_else(|| {
                // a Steam game on no shelf: its picture is named after its uuid
                let (uuid, _) = self.steam_only_running()?;
                Some(thumb_file(&dir, &uuid)).filter(|t| t.is_file())
            })
            // 1.49: an app has its program's icon, in a theme of its own
            .or_else(|| media_icons::own_file(&facts.running.as_ref()?.id));
        // 1.53: the guide's foot card has the running game's wide picture; made now, so that the overlay finds it made
        let running_wide = self.guide_sizes().foot.and_then(|size| {
            let wide = self.game_files(&facts.running.as_ref()?.id).1?;
            self.cards_make(vec![(wide.clone(), Shape::of(Some(size)))]);
            Some(wide)
        });
        GuideSnapshot {
            version: guide::FORMAT_VERSION,
            profile_name: text(&self.get("Profile", "name")),
            user_rows,
            settings_rows,
            favourites: fav.into_iter().map(game).collect(),
            recent: recent.into_iter().map(game).collect(),
            context: guide::GuideContext::of(facts.running.is_some(), false),
            running: facts.running,
            portrait: self.guide_portrait(),
            motion: self.guide_motion(),
            page: self.overlay.page.get().to_string(),
            running_thumbnail,
            running_wide,
            power_rows: Some(self.power_told()),
            share: self.share_facts(),
        }
    }

    /// The newest running Steam game that is not in the library: its uuid and appid.
    pub(super) fn steam_only_running(&self) -> Option<(String, u32)> {
        let l = self.running.borrow();
        let g = l
            .iter()
            .rev()
            .find(|g| g.game_id.is_none() && g.steam_appid.is_some())?;
        Some((g.uuid.clone(), g.steam_appid?))
    }

    /// The user's motion setting (what the console's own guide runs at).
    fn guide_motion(&self) -> guide::GuideMotion {
        let scale = match self.get("Motion", "scale") {
            Value::Number(n) => n as f32,
            _ => 1.0,
        };
        let reduced = match self.get("Motion", "reduced") {
            Value::Bool(b) => b,
            _ => scale <= 0.0,
        };
        guide::GuideMotion { scale, reduced }
    }

    /// The picture beside the user's name, as a PNG for the overlay; none when the console has none.
    fn guide_portrait(&self) -> Option<PathBuf> {
        if !matches!(self.get("Profile", "has-picture"), Value::Bool(true)) {
            return None;
        }
        let Value::Image(img) = self.get("Profile", "picture") else {
            return None;
        };
        use std::hash::{Hash, Hasher};
        thread_local!(static LAST: Cell<u64> = const { Cell::new(0) });
        let px = img.to_rgba8()?;
        let path = guide::runtime_dir().join("portrait.png");
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (px.width(), px.height(), px.as_bytes()).hash(&mut h);
        let key = h.finish() | 1;
        if LAST.with(|l| l.get()) == key && path.exists() {
            return Some(path);
        }
        let out = image::RgbaImage::from_raw(px.width(), px.height(), px.as_bytes().to_vec())?;
        // whole or not at all: the overlay may read it any time
        let tmp = path.with_extension("png.tmp");
        out.save_with_format(&tmp, image::ImageFormat::Png).ok()?;
        std::fs::rename(&tmp, &path).ok()?;
        LAST.with(|l| l.set(key));
        Some(path)
    }

    /// Read what a tap reads to write the snapshot, and write nothing: it is in RAM when the tap comes.
    pub(super) fn guide_rehearse(&self) {
        if !self.trial && self.shared.overlay_on() {
            std::hint::black_box((self.overlay_args(), self.guide_snapshot()));
        }
    }

    /// Write the snapshot now (the overlay reads it when it is shown).
    fn guide_write(&self) {
        if self.trial {
            return;
        }
        // the overlay reads the action set of each pad from here
        let _ = guide_sound::write_sets_to(&guide_sound::sets_path(), &layout_sets::all());
        let path = guide::snapshot_path();
        if let Err(e) = self.guide_snapshot().write(&path) {
            tracing::warn!("overlay: the snapshot was not written: {e}");
        }
        self.cards_write();
        if let Err(e) = guide_params::write(&guide_params::path(), &self.own_settings()) {
            tracing::warn!("overlay: the theme's settings were not written: {e}");
        }
    }

    /// What is set in a theme of its own, for its guide over the game. NXE's has none there, as ever.
    pub(super) fn own_settings(&self) -> guide_params::Set {
        let own = self.own_params.iter();
        let values = own.filter_map(|k| Some((k.clone(), self.value(k)?)));
        guide_params::Set::of(values.collect(), self.text_size())
    }

    /// The overlay is up, or on its way.
    pub(super) fn overlay_up(&self) -> bool {
        self.overlay.child.get()
    }

    /// Write the snapshot and make the covers it names, on a worker.
    fn guide_prepare(&self) {
        self.guide_write();
        if self.trial || self.overlay.thumbing.swap(true, Ordering::SeqCst) {
            return;
        }
        // the game that runs: its picture is needed whether or not it is on a shelf
        let running_id: Option<i64> = self.guide_facts().running.and_then(|r| r.id.parse().ok());
        // and so is the one of a Steam game on no shelf, from Steam's own cache
        let steam_only = self.steam_only_running();
        let rows = self.rows.borrow();
        let refs: Vec<GameRef> = rows
            .iter()
            .map(|r| GameRef {
                key: r.key.clone(),
                name: r.name.clone(),
                favourite: r.favourite,
                hidden: r.hidden,
                last: r.last,
            })
            .collect();
        let (fav, recent) = snap_picks(&refs);
        if self.square_covers() && self.cards_on() {
            // the cards of the guide are upright: they need the other covers of these few
            let cards = recent.iter().take(lco_core::guide_cards::GAMES_MOST);
            for id in cards.map(|i| rows[*i].id).chain(running_id) {
                self.upright_wanted(id, false);
            }
        }
        let games = self.overlay.games.borrow();
        let mut jobs: Vec<(String, lco_core::library::Game)> = vec![];
        if let Some(g) = running_id.and_then(|id| games.iter().find(|g| g.id == id)) {
            jobs.push((g.id.to_string(), g.clone()));
        }
        for i in fav.into_iter().chain(recent) {
            let id: Option<i64> = rows[i].id.into();
            if let Some(g) = games.iter().find(|g| Some(g.id) == id)
                && !jobs.iter().any(|j| j.0 == rows[i].key)
            {
                jobs.push((rows[i].key.clone(), g.clone()));
            }
        }
        drop(games);
        drop(rows);
        let paths = self.paths.clone();
        let busy = self.overlay.thumbing.clone();
        // 1.49: the news of the game that runs, for a guide with cards
        let news = self.cards_ask();
        // and the pictures as large as the theme's guide draws them
        let sizes = self.guide_sizes();
        let dir = self.thumbs_dir();
        let squares = self.squares_dir.clone();
        let large = self.square_covers().then(|| self.covers_dir.clone());
        let spawned = std::thread::Builder::new()
            .name("lco-guide-thumbs".into())
            .spawn(move || {
                let media = lco_core::media::Media::new(paths);
                let _ = std::fs::create_dir_all(&dir);
                let store = Store::default();
                let fit = |file: &Path, runs: bool| {
                    for size in [sizes.tile, sizes.ask.filter(|_| runs)]
                        .into_iter()
                        .flatten()
                    {
                        let _ = store.make(file, sizes.game(size));
                    }
                };
                let mut made = 0;
                if let Some((uuid, appid)) = steam_only
                    && let Some(src) = lco_core::steam_names::cover(appid)
                {
                    let file = thumb_file(&dir, &uuid);
                    made += usize::from(make_wide_thumb(&src, &file));
                    fit(&file, true);
                }
                if let Some((kept, game)) = news {
                    let l = guide_cards::kept_news(&kept, &game);
                    if !l.is_empty() {
                        post(move |h| h.cards_news(game.key, l));
                    }
                }
                for (key, g) in jobs {
                    let own = media.cover(&g);
                    let mut size = sizes.cover;
                    if sizes.upright()
                        && let (Some(size), Some(own)) = (size.take(), &own)
                    {
                        let _ = store.make(own, sizes.game(size));
                    }
                    if let Some(src) = thumb_source(own, &g, &squares, large.as_deref()) {
                        let file = thumb_file(&dir, &key);
                        made += usize::from(make_thumb(&src, &file));
                        fit(&file, running_id == Some(g.id));
                        // the large one is made of the cover itself: the small copy may be smaller than it
                        if let Some(size) = size {
                            let _ = store.make_from(&file, &src, sizes.game(size));
                        }
                    }
                }
                store.tidy();
                busy.store(false, Ordering::SeqCst);
                if made > 0 {
                    // the snapshot names the new covers
                    post(|h| {
                        if !h.running.borrow().is_empty() {
                            h.guide_write();
                        }
                    });
                }
            });
        if spawned.is_err() {
            self.overlay.thumbing.store(false, Ordering::SeqCst);
        }
    }

    /// "Return to game": the menu closes and the newest game's window comes to the front.
    pub(super) fn resume(self: &Rc<Live>) {
        self.return_to_game(None);
    }

    /// Back to a running game from the console: the menus close and that game's window (the newest
    /// one when `key` is none or names no running game) comes to the front. The one way every
    /// "go back to the game" row takes: Return to game, a game's Play, a launch of a game that
    /// already runs, the profile's Continue.
    pub(super) fn return_to_game(self: &Rc<Live>, key: Option<&str>) {
        self.accept();
        self.close_layers();
        self.raise_game_for(key, None, NoWindow::Say);
    }

    /// The window of the newest game comes to the front: a window of the game's own processes (a
    /// Steam game's reaper subtree, never the Steam client), or the one of class `steam_app_<id>`.
    /// Not the windows of every game, and not Steam's.
    pub(super) fn raise_game(self: &Rc<Live>) {
        self.raise_game_then(None);
    }

    /// [`Live::raise_game`], and `then` runs on the UI thread once KWin has answered (also when the
    /// window was not found or there is none to raise), so that what opens next is not put under
    /// the game by a late activation.
    pub(super) fn raise_game_then(self: &Rc<Live>, then: Option<fn(&Rc<Live>)>) {
        self.raise_game_for(None, then, NoWindow::Console);
    }

    /// [`Live::raise_game_then`] for the game `key` names (see [`pick_running`]).
    fn raise_game_for(
        self: &Rc<Live>,
        key: Option<&str>,
        then: Option<fn(&Rc<Live>)>,
        without: NoWindow,
    ) {
        self.halt.asked.set(false);
        self.arrival_over();
        self.halt_sync();
        let (pids, appid) = match pick_running(&self.running.borrow(), key) {
            Some(g) => (
                g.window_pids
                    .iter()
                    .filter(|p| **p > 0)
                    .map(|p| *p as u32)
                    .collect::<Vec<u32>>(),
                g.steam_appid,
            ),
            None => {
                if let Some(f) = then {
                    f(self);
                }
                return;
            }
        };
        if self.trial {
            tracing::info!("return to game: {pids:?} {appid:?}");
            if let Some(f) = then {
                f(self);
            }
            return;
        }
        if pids.is_empty() && appid.is_none() {
            if let Some(f) = then {
                f(self);
            }
            return;
        }
        std::thread::spawn(move || {
            use lco_desktop::activate::KwinScript;
            if let Err(e) = KwinScript::activate_game(&pids, appid) {
                tracing::warn!("the game's window was not brought forward: {e}");
                match without {
                    NoWindow::Say => post(|h| h.toast("The game's window was not found.")),
                    // (KWin can also have been late with its answer, and the game is there)
                    NoWindow::Console => {
                        if KwinScript::game_has_window(&pids, appid) == Ok(false) {
                            post(|h| h.back_after_game(pids));
                        }
                    }
                }
            }
            if let Some(f) = then {
                post(move |h| f(h));
            }
        });
    }

    /// The row of Settings: the choices of the overlay button, with a custom combo as one more.
    pub(super) fn overlay_choices(&self) -> (Vec<(String, String)>, usize) {
        let combo = self.shared.combo();
        let now = pad_combo::combo_value(&combo);
        let mut l: Vec<(String, String)> = pad_combo::PRESETS
            .iter()
            .map(|(k, t)| (k.to_string(), t.to_string()))
            .collect();
        let at = match l.iter().position(|x| x.0 == now) {
            Some(i) => i,
            None => {
                l.push((now, pad_combo::combo_label(&combo)));
                l.len() - 1
            }
        };
        (l, at)
    }

    /// What a tap and a hold of the overlay button do in a game (the row "Home button in a game").
    pub(super) fn home_choices(&self) -> (Vec<(String, String)>, usize) {
        let l = [
            ("menu", "Menu, hold for Home"),
            ("home", "Home, hold for the menu"),
        ]
        .map(|(k, t)| (k.to_string(), t.to_string()));
        (l.to_vec(), usize::from(self.shared.home_first()))
    }

    pub(super) fn home_choose(self: &Rc<Live>, i: usize) {
        if i < 2 {
            if !self.shared.set_home_first(i == 1) {
                self.toast("It could not be saved.");
            }
        }
    }

    /// The Overlay options page of Settings: the button that opens it, the game while you are away (with a row
    /// for the running game, which can differ), Steam's memory while a game runs (`reclaim_row`) and the lean start
    /// of Steam (`lean_row`).
    pub(super) fn overlay_page(&self) -> Vec<Value> {
        let (o, at) = self.overlay_choices();
        let (a, away) = self.away_choices();
        let button_help = match (self.shared.overlay_on(), self.shared.home_first()) {
            (true, false) => {
                "In a game: press it for the overlay, hold it to come back to the console."
            }
            (true, true) => {
                "In a game: press it to come back to the console, hold it for the overlay."
            }
            (false, _) => "In a game: press or hold it to come back to the console.",
        };
        let mut l = vec![
            self.in_game_row(),
            self.row(
                "overlay-button",
                "choice",
                "Overlay button",
                &[
                    ("choices", self.choices(&o)),
                    ("selected", n(at as f64)),
                    ("text", s(&o[at].1)),
                    ("help", s(button_help)),
                ],
            ),
            self.row(
                "game-while-away",
                "choice",
                "While you are away",
                &[
                    ("choices", self.choices(&a)),
                    ("selected", n(away as f64)),
                    ("text", s(&a[away].1)),
                    (
                        "help",
                        s("What the game does while the guide or the console is in front of it."),
                    ),
                ],
            ),
        ];
        // (with the overlay off there is nothing to choose: both go home)
        if self.shared.overlay_on() {
            let (h, at) = self.home_choices();
            l.insert(
                2,
                self.row(
                    "home-button",
                    "choice",
                    "Home button in a game",
                    &[
                        ("choices", self.choices(&h)),
                        ("selected", n(at as f64)),
                        ("text", s(&h[at].1)),
                        (
                            "help",
                            s("What a press and a hold of the overlay button do while a game is in front."),
                        ),
                    ],
                ),
            );
        }
        if let Some((name, g, at)) = self.away_game_choices() {
            l.push(self.row(
                "game-while-away-game",
                "choice",
                &format!("For {name}"),
                &[
                    ("choices", self.choices(&g)),
                    ("selected", n(at as f64)),
                    ("text", s(&g[at].1)),
                    (
                        "help",
                        s("Only this game. A game that stays frozen after a pause needs Mute or Keep playing."),
                    ),
                ],
            ));
        }
        l.push(self.reclaim_row());
        if self.trial || self.steam_here() {
            l.push(self.lean_row());
        }
        l
    }

    /// The overlay itself: off by the setting, or because the desktop cannot draw it.
    fn in_game_row(&self) -> Value {
        let help = match self.shared.overlay_cannot() {
            Some(why) => format!("{why}, so the overlay is off."),
            None => "The guide drawn over a game, opened with the overlay button. Off also stops radial menus, \
                     notices over games and the web browser's bar and pad keyboard."
                .to_string(),
        };
        self.row(
            "in-game-overlay",
            "toggle",
            "In-game overlay",
            &[("flag", b(self.shared.overlay_on())), ("help", s(&help))],
        )
    }

    pub(super) fn in_game_flag(self: &Rc<Live>, on: bool) {
        if let Some(why) = self.shared.overlay_cannot() {
            if on {
                self.toast(&format!("{why}, so the overlay is off."));
            }
            return;
        }
        let was = self.shared.overlay_on();
        if !self.shared.set_in_game_overlay(on) {
            self.toast("It could not be saved.");
        } else if self.shared.overlay_on() != was {
            self.overlay_changed();
        }
    }

    pub(super) fn overlay_choose(self: &Rc<Live>, i: usize) {
        let (l, _) = self.overlay_choices();
        if let Some(o) = l.get(i) {
            if !self.shared.set_combo(&o.0) {
                self.toast("It could not be saved.");
            }
            self.overlay.press.borrow_mut().reset();
        }
    }
}

#[cfg(test)]
#[path = "overlay_tests.rs"]
mod tests;
