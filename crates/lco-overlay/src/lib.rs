//! The in-game overlay: `lutris-console --overlay [--output NAME] [--game UUID] [--game-key KEY]
//! [--style PATH] [--lib PATH]`.
//!
//! A layer-shell menu over the game in front (any game, on Wayland, HDR on or off), drawn by a
//! theme's style (docs/overlay-api.md). The main page has Return to game, Controllers (when
//! InputPlumber is reachable) and Quit game; the Controllers page (the shared `lco_desktop::pad_page`)
//! puts the pads in order and turns them on or off (InputPlumber itself is switched in the console).
//! Controller settings is a request to the console. Y on a slot opens that slot's layout profiles
//! (pick one, make one from a template, rename, delete); the picks are saved to the layouts file
//! from a worker thread and the console applies them when the menu closes. Editing a profile is a
//! request that raises the console onto its editor. The overlay
//! reads the pads itself and grabs them while it is up, so the game does not see the menu presses.
//!
//! With `--standby` the process starts hidden (style compiled, surface connected, no pad read; the
//! compiler's trees and the free pages given back) and waits for SIGUSR1 to show the menu, so it
//! opens fast when the Home button comes; SIGTERM ends it.
//!
//! Exit codes: 0 closed (back to the game); [`EXIT_TO_CONSOLE`] the console should come to the front
//! (the overlay button was held, the pick needs the console, or the game is quit: the console ends it
//! where nobody sees it); 12 the console does what was asked and stays where it is; 1 an error.

mod batteries;
mod cards;
mod foot;
mod friends;
pub mod gallery;
mod globals;
mod hot;
mod menu;
mod name;
mod notices;
mod pad;
#[doc(hidden)]
pub mod preview;
/// The radial menu's picture without Wayland, for the render tests.
#[doc(hidden)]
pub use radial::view::Headless as RadialHeadless;
mod radial;
mod reopen;
mod route;
mod share;
mod signals;
mod sound;
mod style;
mod surface;
mod web;
mod words_cache;

pub use lco_core::pad_combo::EXIT_TO_CONSOLE;
pub use preview::{PreviewPage, preview_profile_pages};

use lco_core::guide::{FRIENDS, FriendsBrief, MESSAGES};
use lco_core::guide_params;
use lco_core::guide_sound::CAPTURE;
use lco_core::notices::Ask;
use lco_core::share_tab::{self, Effect, ShareTab};
use lco_core::tracker::RunningGame;
use lco_desktop::inputplumber::{self, State};
use menu::{Do, Job, Menu};
use pad::{Act, Pads};
use reopen::{Change, Step};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use style::Style;

#[derive(Default)]
struct Args {
    output: Option<String>,
    game: Option<String>,
    /// The stable id of the game in the console's library: layout edits are for this game.
    game_key: Option<String>,
    style: Option<PathBuf>,
    /// The folder of the library the style is written with (`@lco`), as the console has it.
    lib: Option<PathBuf>,
    /// Wait connected, with no surface and no pad, until SIGUSR1.
    standby: bool,
}

fn parse(args: &[String]) -> Args {
    let mut a = Args::default();
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--output" => a.output = it.next().cloned(),
            "--game" => a.game = it.next().cloned(),
            "--game-key" => a.game_key = it.next().cloned().filter(|k| !k.is_empty()),
            "--style" => a.style = it.next().map(PathBuf::from),
            "--lib" => a.lib = it.next().map(PathBuf::from),
            "--standby" => a.standby = true,
            _ => {}
        }
    }
    a
}

/// Test hook for headless runs: `LCO_OVERLAY_TEST_ACTS="1500:down,500:accept"` plays these presses
/// (delay in ms after the previous one, the first after the menu is shown) in place of a pad, and the
/// menu then opens with no pad. Names: up down left right accept back lb rb x y lt rt ls rs start
/// view tap hold.
struct TestActs {
    list: std::collections::VecDeque<(Duration, Act)>,
    next: Option<Instant>,
}

impl TestActs {
    fn from_env() -> Option<TestActs> {
        let v = std::env::var("LCO_OVERLAY_TEST_ACTS").ok()?;
        let list = v
            .split(',')
            .filter_map(|e| {
                let (ms, n) = e.trim().split_once(':')?;
                let act = match n {
                    "up" => Act::Up,
                    "down" => Act::Down,
                    "left" => Act::Left,
                    "right" => Act::Right,
                    "accept" => Act::Accept,
                    "back" => Act::Back,
                    "lb" => Act::Lb,
                    "rb" => Act::Rb,
                    "x" => Act::X,
                    "y" => Act::Y,
                    "lt" => Act::Lt,
                    "rt" => Act::Rt,
                    "ls" => Act::Ls,
                    "rs" => Act::Rs,
                    "start" => Act::Start,
                    "view" => Act::Select,
                    "tap" => Act::ComboTap,
                    "hold" => Act::ComboHold,
                    _ => return None,
                };
                Some((Duration::from_millis(ms.parse().ok()?), act))
            })
            .collect();
        Some(TestActs { list, next: None })
    }

    fn due(&mut self, now: Instant, out: &mut Vec<Act>) {
        let Some((d, _)) = self.list.front() else {
            return;
        };
        let at = *self.next.get_or_insert(now + *d);
        if now >= at {
            let (_, a) = self.list.pop_front().unwrap();
            out.push(a);
            self.next = self.list.front().map(|(d, _)| now + *d);
        }
    }
}

/// Entry point of `--overlay`; `args` are the arguments after the program name.
pub fn main(args: &[String]) -> i32 {
    // the radial menu is a process of its own (docs: crates/lco-overlay/src/radial)
    if args.iter().any(|a| a == "--radial") {
        return radial::main();
    }
    match run(parse(args)) {
        Ok(code) => code,
        Err(e) => {
            tracing::error!("overlay: {e:#}");
            1
        }
    }
}

/// One overlay at a time: a second start (a double press) leaves at once.
fn lock() -> Option<std::fs::File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lutris-console-overlay.lock"))
        .ok()?;
    use std::os::fd::AsRawFd;
    // a process that was just told to end (an out-of-date waiting one) may still hold the lock for
    // a moment: try for a while before taking this for a double start
    for i in 0..30 {
        // SAFETY: a valid fd; the lock goes with the file
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Some(f);
        }
        if i < 29 {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    None
}

/// The clock of the guide, as the console writes it: "12:53 AM".
fn clock12() -> String {
    // SAFETY: localtime_r into our own struct
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let h = tm.tm_hour;
        format!(
            "{}:{:02} {}",
            if h % 12 == 0 { 12 } else { h % 12 },
            tm.tm_min,
            if h < 12 { "AM" } else { "PM" }
        )
    }
}

fn clock() -> String {
    // SAFETY: localtime_r into our own struct
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
}

/// What the mouse asked for through the style's callbacks.
enum Click {
    Row(i32),
    /// A button of a row (`menu::CELL_*`).
    Cell(i32, i32),
    Outside,
}

type Answer = Result<State, String>;
/// What the worker sends back: the answer, and what a turned-off pad tells the player (the chord's text, or the
/// error of turning it off).
type Reply = (Answer, Option<String>);

/// What a job sent to the worker was, for its answer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    /// a state read, or a job that went through a change ([`Phase::Working`])
    Read,
    /// a rumble
    Rumble,
    /// a new player order sent while the menu stays up ([`Worker::orders_in_place`]), and how many presses
    /// ([`Pads::presses`]) there were then
    Order(u64),
}

/// A thread that owns the InputPlumber client: jobs in, the state read afterwards out.
struct Worker {
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<Reply>,
    /// jobs sent and not answered yet
    outstanding: usize,
    /// for each job not answered yet, in order (the thread answers one by one): what it was
    sent: std::collections::VecDeque<Sent>,
    /// the thread is gone: no job goes out and no answer will come
    gone: bool,
    /// InputPlumber swaps player slots in place ([`Plumber::orders_in_place`]): set by the thread
    /// once it has its client
    in_place: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// InputPlumber can give a game Xbox controllers only ([`Plumber::changes_types`]): set with `in_place`
    changes_types: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Worker {
    fn spawn() -> Worker {
        let (tx, jobs) = mpsc::channel::<Job>();
        let (out, rx) = mpsc::channel::<Reply>();
        let in_place = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = in_place.clone();
        let changes_types = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let types = changes_types.clone();
        let spawned = std::thread::Builder::new()
            .name("overlay-plumber".into())
            .spawn(move || {
                // before anything is read
                inputplumber::watch_players();
                let p = inputplumber::select();
                flag.store(p.orders_in_place(), std::sync::atomic::Ordering::Relaxed);
                types.store(p.changes_types(), std::sync::atomic::Ordering::Relaxed);
                for job in jobs {
                    let reply = lco_desktop::pad_page::run_noted(&*p, &job, &std::thread::sleep)
                        .into_answer();
                    if out.send(reply).is_err() {
                        break;
                    }
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("overlay: no controllers thread: {e}");
        }
        let mut w = Worker {
            tx,
            rx,
            outstanding: 0,
            sent: Default::default(),
            gone: false,
            in_place,
            changes_types,
        };
        w.send(Job::State);
        w
    }

    /// False when the job could not go out.
    fn send(&mut self, job: Job) -> bool {
        let kind = match job {
            Job::Identify(_) => Sent::Rumble,
            _ => Sent::Read,
        };
        self.send_as(job, kind)
    }

    fn send_as(&mut self, job: Job, kind: Sent) -> bool {
        let ok = self.tx.send(job).is_ok();
        if ok {
            self.outstanding += 1;
            self.sent.push_back(kind);
        } else {
            self.gone = true;
        }
        ok
    }

    /// An answer came: what its job was.
    fn answered(&mut self) -> Sent {
        self.outstanding = self.outstanding.saturating_sub(1);
        self.sent.pop_front().unwrap_or(Sent::Read)
    }

    /// A new order sent while the menu stays up is still unanswered: an answer read before it took
    /// effect would put the rows back for a moment.
    fn order_pending(&self) -> bool {
        self.sent.iter().any(|sent| matches!(sent, Sent::Order(_)))
    }

    /// InputPlumber moves its virtual pads between controllers to reorder them: nothing disconnects,
    /// so a new order needs neither the pads closed nor a wait for them to come back.
    fn orders_in_place(&self) -> bool {
        !self.gone && self.in_place.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Whether InputPlumber can give a game Xbox controllers only. Known once the first answer is here.
    fn changes_types(&self) -> bool {
        !self.gone
            && self
                .changes_types
                .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Waits for the orders that have no answer yet: the thread that gives them to InputPlumber and
    /// saves them ends with the process.
    fn finish_orders(&mut self, limit: Duration) {
        let end = Instant::now() + limit;
        while self.order_pending() {
            let left = end.saturating_duration_since(Instant::now());
            if self.rx.recv_timeout(left).is_err() {
                tracing::warn!("overlay: no answer to the last controller order");
                return;
            }
            self.answered();
        }
    }

    /// A rumble is still running: leaving now would kill the thread before its Stop, and the
    /// pad would rumble on for a minute.
    fn rumbling(&self) -> bool {
        !self.gone && self.sent.contains(&Sent::Rumble)
    }
}

/// What the loop puts among the answers of the confirm for B: the panel is left, nothing is answered.
const ASK_BACK: i32 = -2;
/// How long the close waits for a rumble to stop.
const RUMBLE_WAIT: Duration = Duration::from_millis(1500);
/// How long the way to the console waits for a button to come up: everything is black meanwhile (1.51).
const HELD_WAIT: Duration = Duration::from_millis(1200);

/// The overlay is hidden since `waited`: may it end? Not with a button down, so that no release reaches the game half-way
/// (behind the console the game stays paused, and that waits for so long only), nor while a pad rumbles or a clip is being
/// written (`saved`; the way to the console has waited for that before it began).
fn may_end(console: bool, held: bool, rumbling: bool, saved: bool, waited: Duration) -> bool {
    (!held || (console && waited >= HELD_WAIT))
        && (!rumbling || waited >= RUMBLE_WAIT)
        && (console || saved)
}
/// How long the end waits for the last controller order. It takes some milliseconds, unless InputPlumber hangs.
const ORDER_WAIT: Duration = Duration::from_secs(2);

/// A change in progress (or a look for vanished pads): see [`reopen`].
struct Work {
    ch: Change,
    /// the id of the row that keeps the focus
    focus: String,
    answer: Option<Answer>,
    /// what to tell the player when the job is done (a turned-off pad)
    said: Option<String>,
}

enum Phase {
    Open,
    Working(Work),
    Closing {
        at: Instant,
        code: i32,
        hidden: bool,
    },
}

/// Put the focus on the style: the row, and the part of it for the column the player chose.
fn focus(ui: &Style, m: &Menu, current: usize, want: usize) {
    ui.set_int("current", current as i32);
    ui.set_int("cell", m.cell_at(current, want) as i32);
    // the top level of the guide has its own prompts
    if !(ui.is_guide() && m.page == menu::Page::Main) {
        ui.set_legend(&m.legend(current));
    }
    ui.set_str("note", m.note());
    // the one-line legend of a simple style follows the row too
    ui.set_str("hint", &m.hint_at(current));
}

/// Take what InputPlumber answered to what was `sent`. The prompts and the battery sign stay with the pad used
/// last, also when a new player order gave it another gamepad.
fn take_state(menu: &mut Menu, pads: &mut Pads, answer: &Result<State, String>, sent: Sent) {
    // a press since the order was sent came from the new gamepad already
    let has_moved = matches!(sent, Sent::Order(presses) if presses != pads.presses());
    if let (false, Some(node), Some(before), Ok(now)) =
        (has_moved, pads.last_path(), &menu.state, answer)
        && let Some(node) = inputplumber::moved_node(node, &before.pads, &now.pads)
    {
        pads.set_last_path(node);
    }
    menu.take(answer);
}

/// Take an answer from before the order shown: the rows stay as they are, the gamepads are where it says.
fn take_older_state(menu: &mut Menu, pads: &mut Pads, answer: &State, sent: Sent) {
    let shown = menu.state.iter().flat_map(|s| &s.pads);
    let shown: Vec<String> = shown.map(|p| p.path.clone()).collect();
    let answer = lco_desktop::pad_page::with_order(answer, &shown);
    take_state(menu, pads, &Ok(answer), sent);
}

/// The guide's rows again when what the menu knows of InputPlumber changed since they were made.
/// The ids and their order stay, so the guide's cursor stays on its row.
fn refresh_rows(
    ui: &Style,
    m: &Menu,
    data: Option<&mut globals::Data>,
    snap: Option<&lco_core::guide::GuideSnapshot>,
    seen: &mut lco_core::guide::ControllerFact,
) {
    let now = m.controllers();
    let Some(d) = data else { return };
    if now == *seen {
        return;
    }
    *seen = now;
    d.set_controllers(snap, now);
    globals::seed_rows(&ui.ui, d);
}

/// Put the page on the style.
fn show(ui: &Style, m: &Menu, status: &str) {
    ui.set_items(&m.items);
    ui.set_str("page", m.page_name());
    ui.set_str("heading", &m.heading());
    ui.set_str("hint", &m.hint());
    ui.set_str("note", m.note());
    ui.set_str("status", status);
}

/// Writes the profile changes to the layouts file off the menu's thread: a burst of changes is one
/// locked read-modify-write, a quarter second after the last one.
struct Saver {
    tx: Option<mpsc::Sender<lco_desktop::profile_rows::ProfileOp>>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Saver {
    fn spawn() -> Saver {
        Saver::spawn_at(lco_desktop::layout::Layouts::default_path())
    }

    /// Saves to `path` (None: nowhere, changes are dropped with a warning).
    fn spawn_at(path: Option<PathBuf>) -> Saver {
        let (tx, rx) = mpsc::channel::<lco_desktop::profile_rows::ProfileOp>();
        let join = std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut batch = vec![first];
                // more changes within the debounce go in the same write
                while let Ok(e) = rx.recv_timeout(SAVE_DEBOUNCE) {
                    batch.push(e);
                }
                let Some(path) = &path else {
                    tracing::warn!("overlay: layouts not saved: no path");
                    continue;
                };
                let r = lco_desktop::layout::Layouts::save_locked_at(path, |l| {
                    for e in &batch {
                        if let Err(why) = e.apply(l) {
                            tracing::warn!("overlay: a layout change was refused: {why}");
                        }
                    }
                });
                match r {
                    Ok(_) => sound::layouts_saved(),
                    Err(e) => tracing::warn!("overlay: layouts not saved: {e}"),
                }
            }
        });
        Saver {
            tx: Some(tx),
            join: Some(join),
        }
    }

    fn send(&self, e: lco_desktop::profile_rows::ProfileOp) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(e);
        }
    }

    /// Wait until everything sent is on disk.
    fn finish(&mut self) {
        self.tx = None;
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for Saver {
    /// An early return or a panic of the menu loop still writes what was edited.
    fn drop(&mut self) {
        self.finish();
    }
}

const SAVE_DEBOUNCE: Duration = Duration::from_millis(250);

fn date() -> String {
    // SAFETY: localtime_r and strftime into our own buffers
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let mut buf = [0 as libc::c_char; 64];
        let n = libc::strftime(buf.as_mut_ptr(), buf.len(), c"%A, %B %-d".as_ptr(), &tm);
        let bytes: Vec<u8> = buf[..n].iter().map(|c| *c as u8).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// The theme's GuideView (API v4); when the theme has none or it does not compile, the v3 style.
fn load_style(path: Option<&Path>, lib: Option<&Path>) -> anyhow::Result<Style> {
    if let Some(p) = path {
        match Style::load_guide(p, lib) {
            Ok(s) => return Ok(s),
            Err(e) => tracing::warn!("overlay: no guide view ({e}); drawing the v3 style"),
        }
    }
    Style::load(path)
}

/// Write the request, and the code to leave with; when it cannot be written, back to the game.
/// What a step of the name keyboard asks for: nothing, back to the page (B), or a name to use. The
/// keyboard comes down, the change is made on the menu's copy and sent to the file, and the page of the
/// slot is shown again with what happened.
fn finish_naming(
    ui: &Style,
    menu: &mut Menu,
    saver: &Saver,
    naming: &mut Option<name::NameBar>,
    step: name::Step,
    current: &mut usize,
) {
    let profile = match naming.as_ref().map(|n| n.what()) {
        Some(name::For::Profile(w)) => Some(w.clone()),
        _ => None,
    };
    let status = match step {
        name::Step::Nothing => return,
        name::Step::Cancel => {
            sound::play("back");
            String::new()
        }
        name::Step::Done(text) => {
            sound::play("accept");
            let slot = match menu.page {
                menu::Page::Profiles(s) | menu::Page::Template(s) => s,
                _ => 0,
            };
            match profile {
                Some(w) => {
                    let (ops, text) = menu.name_done(w, slot, &text);
                    for o in ops {
                        saver.send(o);
                    }
                    text
                }
                None => String::new(),
            }
        }
    };
    if let Some(nb) = naming.take() {
        nb.close(ui);
    }
    // a made profile goes back to the slot's page; a rename or a cancel stays where it was
    if let menu::Page::Template(s) = menu.page {
        menu.go(menu::Page::Profiles(s), "");
    }
    *current = menu.rebuild(None, *current);
    show(ui, menu, &status);
}

/// A step of the keyboard while a message is written: what is typed is kept, "Send" sends it, and both end the keyboard.
fn message_step(
    ui: &Style,
    chat: &mut friends::Chat,
    naming: &mut Option<name::NameBar>,
    step: name::Step,
) {
    let Some((who, text)) = naming.as_ref().and_then(name::NameBar::message) else {
        return;
    };
    match step {
        name::Step::Nothing => return chat.typing(who, &text),
        name::Step::Cancel => {
            sound::play("back");
            chat.typing(who, &text);
        }
        name::Step::Done(t) => chat.send(who, &t),
    }
    if let Some(nb) = naming.take() {
        nb.close(ui);
    }
}

/// What a key or a click on the friends asks of the loop.
fn friends_out(
    ui: &Style,
    out: friends::Out,
    naming: &mut Option<name::NameBar>,
    leave: &mut Option<i32>,
) {
    match out {
        friends::Out::Nothing | friends::Out::Closed => {}
        friends::Out::Back => *leave = Some(0),
        friends::Out::Write { who, name, text } => {
            let what = name::For::Message { who, name };
            *naming = Some(name::NameBar::open(ui, what, &text));
        }
        friends::Out::Join { who, here } => {
            let code = if here {
                route::EXIT_QUIET
            } else {
                route::EXIT_RAISE
            };
            *leave = write_or_close(code, lco_core::guide::GuideRequest::JoinFriend { who });
        }
        friends::Out::Console => {
            *leave = write_or_close(
                route::EXIT_RAISE,
                lco_core::guide::GuideRequest::OpenPage {
                    page: lco_core::guide::FRIENDS.to_string(),
                },
            );
        }
    }
}

/// Home was held: the console comes, with the sound of that.
fn held_home() -> i32 {
    sound::play(lco_core::guide_sound::HOME);
    EXIT_TO_CONSOLE
}

fn write_or_close(code: i32, request: lco_core::guide::GuideRequest) -> Option<i32> {
    match route::write_request(&lco_core::guide::request_path(), request) {
        Ok(()) => Some(code),
        Err(e) => {
            tracing::error!("overlay: request not written: {e}");
            Some(0)
        }
    }
}

/// The game is quit: the console comes, and ends it behind the black it comes out of. (Ended from here, its window would
/// go before anybody knows that the game has ended.)
fn quit(game: Option<&RunningGame>) -> Option<i32> {
    let uuid = game.map(|g| g.uuid.clone()).unwrap_or_default();
    write_or_close(
        EXIT_TO_CONSOLE,
        lco_core::guide::GuideRequest::QuitGame { uuid },
    )
}

/// What the confirm over the guide asks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Asked {
    /// stop the game
    Quit,
    Power(lco_core::guide::PowerAction),
    /// delete the grown capture
    Delete,
}

fn key_name(a: Act) -> &'static str {
    match a {
        Act::Up => "up",
        Act::Down => "down",
        Act::Left => "left",
        Act::Right => "right",
        Act::Accept => "activate",
        Act::X => "secondary",
        Act::Y => "tertiary",
        Act::Lb => "lb",
        Act::Rb => "rb",
        Act::Select => "view",
        Act::Lt => "lt",
        Act::Rt => "rt",
        _ => "",
    }
}

/// How long the waiting overlay's surface stays after a notice's time, or after the tab strip went,
/// for the theme's fade.
const NOTICE_TAIL: Duration = Duration::from_millis(400);

/// What the waiting overlay shows over the app in front.
#[derive(Default)]
struct Over {
    /// The time of the last notice shown ([`lco_core::guide::Notice::at_ms`]): each is shown once.
    seen: u64,
}

impl Over {
    /// The console's files as they are now: the tab strip as it wants it, and a notice not shown yet
    /// that still stands, with how long it has left. The strip only where the theme draws it.
    fn read(
        &mut self,
        ui: &Style,
    ) -> (
        lco_core::guide::Strip,
        Option<(lco_core::guide::Notice, Duration)>,
    ) {
        use lco_core::guide::{Notice, Strip};
        let strip = if ui.draws_strip() {
            Strip::read(&lco_core::guide::strip_path()).unwrap_or_else(|_| Strip::off())
        } else {
            Strip::off()
        };
        let notice = if ui.draws_browser() {
            Notice::read(&lco_core::guide::notice_path())
                .map_err(|e| tracing::debug!("overlay: no notice: {e}"))
                .ok()
        } else {
            None
        };
        let now = lco_core::guide::unix_ms();
        let notice = notice
            .filter(|n| (n.at_ms == 0 || n.at_ms != self.seen) && n.stands(now))
            .map(|n| {
                self.seen = n.at_ms;
                let left = if n.at_ms == 0 {
                    u64::from(n.ms)
                } else {
                    n.at_ms + u64::from(n.ms) - now
                };
                (n, Duration::from_millis(left))
            });
        (strip, notice)
    }

    /// While the overlay waits: the web browser's tab strip (as long as the console wants it) and a
    /// notice (a download, the zoom, the hints; for its time), over the app in front without taking
    /// its input: the pointer goes through, the guide is closed. The surface comes up when there is
    /// something to show and goes when nothing is left (none: nothing happens). Show and Term end it
    /// at once and are given back; another SIGUSR2 reads the files again (a new notice takes the
    /// old one's place).
    fn view(
        &mut self,
        surf: &mut surface::Surface,
        ui: &Style,
        sigs: &signals::Signals,
        sig_fds: &[i32],
        output: Option<&str>,
    ) -> anyhow::Result<Option<signals::Sig>> {
        let (strip, notice) = self.read(ui);
        if !strip.on && notice.is_none() {
            return Ok(None);
        }
        surf.show(output)?;
        surf.pass_clicks();
        let (w, h) = surf.size();
        ui.seed(w as f32, h as f32);
        globals::seed_params(&ui.ui, &guide_params::read(&guide_params::path()));
        // (over another screen than before it may be another size)
        let pics = globals::Pictures::of(ui.theme(), (w, h), Some(Default::default()));
        let mut tabs = web::StripView::default();
        let mut end = None;
        let take = |tabs: &mut web::StripView,
                    end: &mut Option<Instant>,
                    (strip, notice): (
            lco_core::guide::Strip,
            Option<(lco_core::guide::Notice, Duration)>,
        )| {
            if tabs.on() && !strip.on {
                // the strip goes: the surface stays for its fade
                *end = Some(
                    end.map_or(Instant::now(), |e: Instant| e.max(Instant::now())) + NOTICE_TAIL,
                );
            }
            tabs.set(ui, strip);
            if let Some((n, left)) = notice {
                ui.set_notice(Some(&n), &pics);
                *end = Some(Instant::now() + left + NOTICE_TAIL);
            }
        };
        take(&mut tabs, &mut end, (strip, notice));
        ui.show()?;
        let out = loop {
            if surf.state.closed {
                break None;
            }
            slint::platform::update_timers_and_animations();
            surf.draw();
            let now = Instant::now();
            let toast = end.is_some_and(|e| now < e);
            if !toast {
                // the notice's time is over: its item goes (the theme already faded it)
                if end.take().is_some() {
                    ui.set_notice(None, &pics);
                }
                if !tabs.on() {
                    break None;
                }
            }
            let mut wake = vec![];
            wake.extend(end);
            if tabs.on() {
                wake.push(tabs.next_read());
            }
            if let Some(d) = slint::platform::duration_until_next_timer_update() {
                wake.push(now + d);
            }
            if surf.state.window.has_active_animations() {
                wake.push(if surf.frame_pending() {
                    surf.stall_at().unwrap_or(now)
                } else {
                    now
                });
            }
            if surf.needs_flush() {
                wake.push(now + Duration::from_millis(5));
            }
            let timeout = wake.iter().min().map(|w| w.saturating_duration_since(now));
            surf.wait(sig_fds, timeout)?;
            let got = sigs.drain();
            if got.contains(&signals::Sig::Term) {
                break Some(signals::Sig::Term);
            }
            if got.contains(&signals::Sig::Show) {
                break Some(signals::Sig::Show);
            }
            if got.contains(&signals::Sig::Notice) {
                let now = self.read(ui);
                take(&mut tabs, &mut end, now);
            }
            tabs.tick(ui);
        };
        ui.set_notice(None, &pics);
        tabs.set(ui, lco_core::guide::Strip::off());
        slint::platform::update_timers_and_animations();
        surf.close();
        Ok(out)
    }
}

fn run(a: Args) -> anyhow::Result<i32> {
    // the console says when a waiting overlay's memory may go and when it is wanted: before any other thread starts
    if a.standby {
        lco_core::own_memory::listen();
    }
    sound::enable();
    // the handlers first: a SIGUSR1 that comes while we connect must not kill us
    let sigs = signals::Signals::install();
    let Some(_lock) = lock() else {
        tracing::info!("overlay: already up");
        return Ok(0);
    };
    let cfg = lco_core::config::Config::load().unwrap_or_default();
    let combo = lco_core::pad_combo::parse_combo(&cfg.overlay_buttons);
    let combo_buttons = combo.clone();
    let output = a
        .output
        .clone()
        .or_else(|| (!cfg.output.is_empty()).then(|| cfg.output.clone()));

    // connect and compile now, so SIGUSR1 opens fast; no surface and no pad yet
    let mut surf = surface::Surface::connect()?;
    let ui = load_style(a.style.as_deref(), a.lib.as_deref())?;
    let guide = ui.is_guide();
    let sig_fds: Vec<i32> = sigs.iter().map(|s| s.fd()).collect();
    let mut over = Over::default();
    if a.standby
        && let Some(sigs) = &sigs
    {
        // a waiting overlay lives as long as the game: the compiler's trees of the build (read by nothing, kept until
        // asked for) and the free pages go before the wait, while nothing is shown
        let t = std::time::Instant::now();
        slint_interpreter::free_compiler_trees();
        lco_themes::heap::trim();
        lco_core::own_memory::free_holes();
        tracing::info!(
            "overlay: waiting (compiler trees and free pages given back in {:.1} ms)",
            t.elapsed().as_secs_f64() * 1000.0
        );
        // Term ends the overlay, Show opens it, Notice shows what the console wants over the app in
        // front (the tab strip, a notice) and waits on; a wake with none waits on. The tab strip
        // may stand already: an overlay that ends and starts again (after the guide) shows it on.
        let mut first = over.view(&mut surf, &ui, sigs, &sig_fds, output.as_deref())?;
        loop {
            let mut got: Vec<signals::Sig> = first.take().into_iter().collect();
            if got.is_empty() {
                surf.wait(&sig_fds, None)?;
                got = sigs.drain();
            }
            if got.contains(&signals::Sig::Notice) {
                got.extend(over.view(&mut surf, &ui, sigs, &sig_fds, output.as_deref())?);
            }
            if got.contains(&signals::Sig::Term) {
                return Ok(0);
            }
            if got.contains(&signals::Sig::Show) {
                break;
            }
        }
        // the console said so already, before all it does for the show; here for a show that came without it
        lco_core::own_memory::bring_back();
    }

    // SAFETY: getuid cannot fail
    let uid = unsafe { libc::getuid() };
    let running = lco_core::tracker::scan(Path::new("/proc"), uid, &[]);
    let game: Option<RunningGame> = a
        .game
        .as_ref()
        .and_then(|u| running.iter().find(|g| &g.uuid == u))
        .or(running.last())
        .cloned();

    // 1.35: the hot rows of the guide (the volume, the brightness, this game's own volume): the first read starts now
    let mut hot =
        guide.then(|| hot::Hot::new(game.as_ref().map(|g| g.window_pids.clone()), Instant::now()));

    let mut pads = Pads::open(combo);
    let mut test_acts = TestActs::from_env();
    if pads.is_empty() && test_acts.is_none() {
        // the menu is driven by the pad: without one it could not be left but with the mouse
        tracing::warn!("overlay: no pad found");
        return Ok(0);
    }
    let snap = if guide {
        lco_core::guide::GuideSnapshot::read(&lco_core::guide::snapshot_path())
            .map_err(|e| tracing::warn!("overlay: no snapshot: {e}"))
            .ok()
    } else {
        None
    };

    surf.show(output.as_deref())?;
    let cells = ui.has("cell");
    let mut worker = Worker::spawn();
    let mut menu = Menu::new(game.as_ref().is_some_and(|g| g.can_stop));
    // the game by the console's name when the scan knows only a placeholder
    let facts = globals::running_facts(game.as_ref(), a.game_key.as_deref(), snap.as_ref());
    let name = facts.as_ref().map_or("", |r| r.name.as_str());
    menu.set_layouts(
        a.game_key.clone().map(|k| (k, name.to_string())),
        combo_buttons,
        lco_desktop::layout::Layouts::load(),
    );
    let saved = lco_desktop::inputplumber::Saved::load();
    menu.is_playstation_off = saved.ps_global.as_deref() == Some(inputplumber::PS_OFF);
    // Guide plus a partner is the console's chord: the overlay's menu must not act on it as well
    if saved.chords_enabled.unwrap_or(true) {
        pads.set_chords(pad::chord_partners(
            &lco_core::guide_chord::table_from_pairs(&saved.chords),
        ));
    }
    let mut saver = Saver::spawn();
    menu.rebuild(None, 0);
    ui.set_str("game-title", name);
    show(&ui, &menu, &menu.status());
    ui.set_int("current", 0);
    ui.set_int("cell", 0);
    ui.set_int("pressed", -1);
    ui.set_str("clock", &clock());
    ui.set("open", slint_interpreter::Value::Bool(false));
    let clicks: Rc<RefCell<Vec<Click>>> = Rc::default();
    {
        let (c1, c2, c3) = (clicks.clone(), clicks.clone(), clicks.clone());
        ui.on(
            move |i| c1.borrow_mut().push(Click::Row(i)),
            move |i, c| c2.borrow_mut().push(Click::Cell(i, c)),
            move || c3.borrow_mut().push(Click::Outside),
        );
    }
    // the guide's data, kept to put its rows again when the controllers' state is read
    let mut guide_data: Option<globals::Data> = None;
    let mut node_watch = reopen::NodeWatch::default();
    let mut last_nodes = Instant::now();
    let mut ctl_fact = menu.controllers();
    // 1.43: the controllers and their batteries as the console's watcher leaves them, and the one shown beside the clock
    let mut batteries = batteries::Batteries::new();
    let mut pad_shown = None;
    // a notice the console sent while the guide is open stands until then
    let mut notice_end: Option<Instant> = None;
    // one is to be read. At first too: a notice that stands when the guide opens over it goes on in the guide
    let mut notice_waits = guide;
    over = Over::default();
    // 1.25: the Share tab (rows and their work) while the guide is over a game the console has Share facts for
    let mut share = if guide {
        share::Share::new(snap.as_ref())
    } else {
        None
    };
    let running_for = game.as_ref().and_then(RunningGame::running_for);
    // 1.49: how large the theme draws the pictures of the guide
    let pics = globals::Pictures::of(ui.theme(), surf.size(), Some(Default::default()));
    // 1.49: the cards, for a theme that draws them (a thread looks for the newest capture meanwhile)
    let mut cards = ui.theme().is_some_and(|t| t.cards).then(|| {
        cards::Cards::new(
            facts.clone(),
            running_for,
            share
                .as_ref()
                .map(|s| cards::Shelf::new(s.dirs(), s.game())),
            lco_core::guide_cards::path(),
            pics.clone(),
            Instant::now(),
        )
        .heard_by(lco_core::guide_sound::sound_path())
    });
    // 1.49: what came by itself, for a theme with a list for it
    let mut told = ui
        .keeps_notices()
        .then(|| notices::Notices::new(lco_core::notices::path(), pics.clone(), Instant::now()));
    if told.is_some()
        && let Some(s) = &mut share
    {
        s.keep_notices(&pics);
    }
    // 1.53: the card about the running game at the guide's foot, for a theme that names its picture's size
    let mut foot: Option<foot::Foot> = None;
    if guide {
        let (w, h) = surf.size();
        let mut data = globals::Data::new(
            // the overlay lives only while a game runs: when the process scan finds none (a game
            // under another user or a sandbox) the console's snapshot still says which one
            facts.clone(),
            pads.count(),
            snap.as_ref(),
            &pics,
            ui.theme().is_some_and(|t| t.cards),
        );
        data.running_for = running_for;
        data.params = guide_params::read(&guide_params::path());
        ui.seed_guide(
            w as f32,
            h as f32,
            &data,
            &clock12(),
            &date(),
            pads.family(),
        );
        batteries.tick(Instant::now());
        menu.set_batteries(batteries.seen());
        pad_shown = batteries.in_use(None, &[]).cloned();
        globals::set_pad(&ui.ui, pad_shown.as_ref());
        foot = foot::Foot::new(&data, pics.clone(), Instant::now());
        guide_data = Some(data);
        if let Some(h) = &mut hot {
            h.settle();
            globals::set_hot(&ui.ui, h.state());
        }
    }
    // 1.34: the captures of that tab, and its dropdown
    let mut gallery = share.as_ref().map(|s| {
        let (pictures, videos) = s.dirs();
        let mut tab = ShareTab::new(pictures, videos, share_tab::starter());
        tab.set_game(Some(s.game()));
        tab.set_trims(ui.draws_trim());
        tab.set_thumb_size(pics.sizes.capture);
        let mut g = gallery::Gallery::new(tab);
        g.set_size(gallery::frame_size(surf.size()));
        g
    });
    if let (Some(g), Some(s)) = (gallery.as_mut(), &share) {
        g.write(&ui.ui, Some(&s.menu(ui.draws_captures())));
    }
    fn art_of(d: &Option<globals::Data>) -> Option<&Path> {
        d.as_ref()?.running_file.as_deref()
    }
    if let Some(c) = &mut cards {
        c.settle();
        c.write(&ui.ui, art_of(&guide_data), Instant::now());
    }
    if let Some(f) = &mut foot {
        f.write(&ui.ui, Instant::now());
    }
    if let Some(t) = &mut told {
        t.write(&ui.ui);
    }
    ui.show()?;
    ui.prerender_words();
    // false then true after show, so the opening animation plays
    slint::platform::update_timers_and_animations();
    ui.set("open", slint_interpreter::Value::Bool(true));
    // pictures of the lists the console did not make in this window's size
    if let (true, Some(s)) = (guide, &snap) {
        pics.make_tiles(s);
    }

    let close_time = ui.close_time();
    // what leaves the guide for something else hides at once; the pause menu always takes its close time
    let hasty = if guide { Duration::ZERO } else { close_time };
    // 1.51: but for the console, which makes the screen dark first: until then the overlay stays as it is
    let dark_time = ui.dark_time();
    let mut console_told = false;
    let mut phase = Phase::Open;
    let mut acts = Vec::new();
    let mut current: usize = 0;
    // the column the player chose on a controller row (`menu::CELL_*`); kept from row to row
    let mut cell: usize = menu::CELL_ROW;
    // a refusal is on the footer's status line: the next cursor move takes it away again
    let mut refused = false;
    let mut glyphs = String::new();
    let mut last_clock = Instant::now();
    // 1.57: the computer's battery and network, read while the guide is up
    let mut machine = lco_desktop::machine::Watch::default();
    // the guide: the confirm of the quit (the selected button), the key repeat, the prompts shown
    let mut ask: Option<usize> = None;
    // what the confirm is for
    let mut asked = Asked::Quit;
    let mut rep: Option<(Act, Instant)> = None;
    let mut was_top = false;
    let mut was_ask = false;
    // the row the prompts were last written for (the id of `cur-id`)
    let mut hint_row = String::new();
    let (repeat_delay, repeat_every) = ui.theme().map_or(
        (Duration::from_millis(400), Duration::from_millis(200)),
        |t| (t.repeat_delay, t.repeat),
    );
    // Y over the web browser: the guide opens on the browser's bar instead, when the theme draws
    // one; a click on a field of the page: on its keyboard
    let mut naming: Option<name::NameBar> = None;
    let mut web = snap
        .as_ref()
        .map(|s| s.page.as_str())
        .filter(|p| {
            (*p == lco_core::guide::PAGE_BROWSER || *p == lco_core::guide::PAGE_BROWSER_KEYS)
                && ui.draws_browser()
        })
        .map(|p| {
            let keys = p == lco_core::guide::PAGE_BROWSER_KEYS;
            web::Bar::open(&ui, lco_core::browser::bar::state_path(), keys)
        });

    // 1.60: the user's friends on Steam, where the console has them (its rows say so) and the theme's guide draws them
    let mut chat = snap
        .as_ref()
        .filter(|s| s.user_rows.iter().any(|r| r.id == FRIENDS))
        .and_then(|s| {
            let hint = |id: &str| {
                let row = s.user_rows.iter().find(|r| r.id == id);
                row.map(|r| r.hint.as_str())
            };
            let c = friends::Chat::new(&ui, &pics.sizes)?;
            let brief = FriendsBrief::read(hint(FRIENDS).unwrap_or_default(), hint(MESSAGES));
            friends::say_brief(&ui, brief);
            Some(c)
        });
    // a notice about a friend stood when the guide was asked for: it opens on that
    if web.is_none()
        && let Some(c) = &mut chat
        && let Ok(n) = lco_core::guide::Notice::read(&lco_core::guide::notice_path())
        && n.stands(lco_core::guide::unix_ms())
        && let Some(what) = friends::leads(&n.action, &n.key)
    {
        c.open(&what, true);
        notice_waits = false;
    }

    let code = loop {
        if surf.state.closed {
            break 0;
        }
        let now = Instant::now();
        if let Some(c) = &mut chat {
            c.tick(now, false);
            let wrong = c.wrong().into_iter().map(|w| (w, "error"));
            let told = c.told().into_iter().map(|w| (w, "friend"));
            for (w, kind) in wrong.chain(told) {
                let n = lco_core::guide::Notice::new(&w, "", kind, 4000);
                ui.set_notice(Some(&n), &pics);
                notice_end = Some(now + Duration::from_millis(4000) + NOTICE_TAIL);
            }
        }
        if let Some(sh) = &mut share {
            let (mut done, _) = sh.tick(now);
            if done.is_some()
                && let Some(g) = gallery.as_mut()
            {
                // the capture it made is on the strip
                g.refresh();
            }
            if done.is_some()
                && let Some(c) = &mut cards
            {
                c.refresh();
            }
            // (always looked at: a capture's own result is the newer news and is said first)
            let said = gallery.as_mut().and_then(|g| g.tick(now));
            // (one was put away, or a part of it saved)
            if said.is_some()
                && let Some(c) = &mut cards
            {
                c.refresh();
            }
            if done.as_ref().is_some_and(|d| d.ok) {
                sound::play(CAPTURE);
            }
            done = done.or(said.map(|(toast, ok)| {
                let file = None;
                lco_core::share::act::Done { toast, ok, file }
            }));
            // the capture the question is about is gone (a chord's screenshot, a new capture pushed it off the list):
            // its Delete would do nothing
            if ask.is_some()
                && asked == Asked::Delete
                && gallery.as_ref().is_some_and(|g| !g.asking())
            {
                ui.ask(None);
                ask = None;
                asked = Asked::Quit;
                was_top = false;
            }
            if let Some(d) = done {
                ui.set_notice(Some(&sh.notice(&d, now)), &pics);
                notice_end = None;
                if let Some((t, d)) = told.as_mut().zip(sh.told(&d)) {
                    t.answer(&Ask::Tell(Box::new(d)));
                }
            }
            if sh.notice_over(now) {
                ui.set_notice(None, &pics);
            }
        }
        if let Some(t) = &mut told
            && matches!(phase, Phase::Open | Phase::Working(_))
        {
            t.tick(now);
            t.write(&ui.ui);
        }
        if let Some(c) = &mut cards
            && matches!(phase, Phase::Open | Phase::Working(_))
        {
            c.tick(now);
            c.write(&ui.ui, art_of(&guide_data), now);
        }
        if let Some(f) = &mut foot
            && matches!(phase, Phase::Open | Phase::Working(_))
        {
            f.write(&ui.ui, now);
        }
        // a controller came or went, or its battery is low; while the guide closes the next overlay shows it
        if notice_waits && matches!(phase, Phase::Open | Phase::Working(_)) {
            notice_waits = false;
            if let (_, Some((n, left))) = over.read(&ui) {
                ui.set_notice(Some(&n), &pics);
                notice_end = Some(now + left + NOTICE_TAIL);
                if let Some(sh) = &mut share {
                    sh.notice_replaced();
                }
            }
        }
        if notice_end.is_some_and(|t| now >= t) {
            notice_end = None;
            ui.set_notice(None, &pics);
        }
        if let Some(h) = &mut hot
            && h.tick(now)
        {
            globals::set_hot(&ui.ui, h.state());
            // a row that can be stepped now, or no longer: its prompts are written again with the next key
            hint_row.clear();
        }
        // done closing: leave once no button is held, so no release reaches the game half-way
        if let Phase::Closing { at, code, hidden } = &mut phase
            && now >= *at
        {
            let share_busy = share.as_ref().is_some_and(|s| s.busy());
            let gone = now.saturating_duration_since(*at);
            // (a message sent just before: Steam hears of it)
            let said = chat.as_ref().is_none_or(|c| !c.busy(gone));
            let saved = said && share::may_exit(share_busy, gone);
            if *code == EXIT_TO_CONSOLE && !console_told {
                // the console makes the screen dark at that word and comes when this process has ended: it is said once
                // nothing is worked on here any more
                if saved {
                    sound::console_next();
                    console_told = true;
                    *at = now + dark_time;
                }
            } else {
                if !*hidden {
                    surf.hide();
                    *hidden = true;
                }
                let console = *code == EXIT_TO_CONSOLE;
                let waited = now.saturating_duration_since(*at);
                if may_end(console, pads.any_held(), worker.rumbling(), saved, waited) {
                    break *code;
                }
            }
        }
        let mut wake: Vec<Instant> = Vec::new();
        wake.extend(pads.deadline());
        wake.extend(notice_end);
        if let Some(d) = slint::platform::duration_until_next_timer_update() {
            wake.push(now + d);
        }
        let soon = now + Duration::from_millis(50);
        match &phase {
            Phase::Closing { at, .. } if now < *at => wake.push(*at),
            Phase::Closing { .. } => wake.push(soon),
            // no pad fds to wait on while they are closed, and the answer has no fd
            Phase::Working(w) => wake.push(w.ch.next_scan().unwrap_or(soon)),
            Phase::Open => {
                wake.push(last_clock + Duration::from_secs(5));
                if machine.pending() {
                    wake.push(soon);
                }
                // the guide looks at /dev/input every second, with no fd to wake it
                if guide {
                    wake.push(last_nodes + reopen::NODES_EVERY);
                }
                if let Some(w) = &web {
                    wake.push(w.next_read());
                }
            }
        }
        if worker.outstanding > 0 && !matches!(phase, Phase::Working(_)) {
            wake.push(soon);
        }
        if matches!(phase, Phase::Open)
            && let Some(sh) = &share
        {
            wake.extend(sh.wake(now));
            wake.extend(gallery.as_ref().and_then(|g| g.wake(now)));
        }
        if matches!(phase, Phase::Open)
            && let Some(h) = &hot
        {
            wake.push(h.wake(now));
        }
        if matches!(phase, Phase::Open)
            && let Some(c) = &cards
        {
            wake.push(c.wake(now));
        }
        if matches!(phase, Phase::Open)
            && let Some(f) = &foot
        {
            wake.push(f.wake(now));
        }
        if matches!(phase, Phase::Open)
            && let Some(t) = &told
        {
            wake.push(t.wake(now));
        }
        wake.extend(chat.as_ref().and_then(|c| c.wake(now)));
        // (a hidden surface draws nothing: no wake for its animations)
        if surf.state.window.has_active_animations()
            && !matches!(phase, Phase::Closing { hidden: true, .. })
        {
            // the next frame, or when the compositor's callback is given up on
            wake.push(if surf.frame_pending() {
                surf.stall_at().unwrap_or(now)
            } else {
                now
            });
        }
        if surf.needs_flush() {
            wake.push(now + Duration::from_millis(5));
        }
        if let Some((_, at)) = rep {
            wake.push(at);
        }
        if let Some(t) = &test_acts {
            wake.push(t.next.unwrap_or(now + Duration::from_millis(50)));
        }
        let timeout = wake.iter().min().map(|w| w.saturating_duration_since(now));
        let mut fds = pads.fds();
        fds.extend(&sig_fds);
        let ready = surf.wait(&fds, timeout)?;
        if !ready.is_empty() {
            pads.read(&mut acts);
        }
        let got: Vec<signals::Sig> = sigs.iter().flat_map(|s| s.drain()).collect();
        if got.contains(&signals::Sig::Term) {
            break 0;
        }
        notice_waits |= got.contains(&signals::Sig::Notice);
        pads.tick(Instant::now(), &mut acts);
        if let Some(t) = test_acts.as_mut() {
            t.due(Instant::now(), &mut acts);
        }

        // what the worker answered
        loop {
            let (answer, said) = match worker.rx.try_recv() {
                Ok(a) => a,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    worker.gone = true;
                    worker.outstanding = 0;
                    worker.sent.clear();
                    break;
                }
            };
            let sent = worker.answered();
            menu.changes_types = worker.changes_types();
            let rumble = sent == Sent::Rumble;
            // a later order is still on its way: this answer is older than the rows shown
            let stale = worker.order_pending();
            match &mut phase {
                Phase::Working(w) if worker.outstanding == 0 && w.ch.awaiting() => {
                    w.answer = Some(answer);
                    if said.is_some() {
                        w.said = said;
                    }
                }
                _ => {
                    // a turn-off answered while the change is still busy (a state read queued behind it):
                    // its text waits for the end of the change
                    let said = match &mut phase {
                        Phase::Working(w) => {
                            if said.is_some() {
                                w.said = said;
                            }
                            None
                        }
                        _ => said,
                    };
                    if let (true, Ok(older), None) = (stale, &answer, &said) {
                        take_older_state(&mut menu, &mut pads, older, sent);
                        continue;
                    }
                    let is_order = matches!(sent, Sent::Order(_));
                    // the rows show the order that failed: read what InputPlumber has
                    if is_order && answer.is_err() {
                        worker.send(Job::State);
                    }
                    take_state(&mut menu, &mut pads, &answer, sent);
                    refresh_rows(
                        &ui,
                        &menu,
                        guide_data.as_mut(),
                        snap.as_ref(),
                        &mut ctl_fact,
                    );
                    if matches!(phase, Phase::Open) {
                        let id = menu.items.get(current).map(|i| i.id.clone());
                        current = menu.rebuild(id.as_deref(), current);
                        // a rumble or an order that failed says why; one that worked takes "Rumbling..." away
                        let status = match &answer {
                            Err(e) if rumble || is_order => {
                                let mut c = e.chars();
                                c.next()
                                    .map(|f| f.to_uppercase().chain(c).collect())
                                    .unwrap_or_default()
                            }
                            _ => said.unwrap_or_else(|| menu.status()),
                        };
                        show(&ui, &menu, &status);
                        focus(&ui, &menu, current, cell);
                    }
                }
            }
        }

        // the guide: look at /dev/input now and then, and rescan when a pad came or went
        if guide && matches!(phase, Phase::Open) {
            if last_nodes.elapsed() >= reopen::NODES_EVERY {
                last_nodes = Instant::now();
                // a controller that drops out of the game, or is back, changes nothing in /dev/input. An order
                // from this menu is no news: reading everything again would hold up the next press
                if worker.outstanding == 0 && inputplumber::is_outdated(menu.state.as_ref()) {
                    worker.send(Job::State);
                }
                if node_watch.changed(reopen::event_nodes()) {
                    let focus = menu
                        .items
                        .get(current)
                        .map(|i| i.id.clone())
                        .unwrap_or_default();
                    phase = Phase::Working(Work {
                        ch: Change::rescan(
                            Instant::now(),
                            reopen::VANISH_DELAY,
                            reopen::RESCAN_LIMIT,
                        ),
                        focus,
                        answer: None,
                        said: None,
                    });
                }
            }
        } else {
            node_watch.reset();
        }
        if matches!(phase, Phase::Open) {
            // a pad went away (InputPlumber recreated the virtual pads, or a hotplug): look again
            if let Some(left) = pads.take_lost() {
                // some left: first look after a moment (the recreated node); none found yet: keep looking up to the limit
                let first = if left == 0 {
                    reopen::RESCAN_EVERY
                } else {
                    reopen::VANISH_DELAY
                };
                let limit = reopen::RESCAN_LIMIT;
                let focus = menu
                    .items
                    .get(current)
                    .map(|i| i.id.clone())
                    .unwrap_or_default();
                phase = Phase::Working(Work {
                    ch: Change::rescan(Instant::now(), first, limit),
                    focus,
                    answer: None,
                    said: None,
                });
            }
        }
        if matches!(phase, Phase::Open) {
            if guide && let Some(m) = machine.tick(Instant::now()) {
                globals::set_machine(&ui.ui, &m);
            }
            if last_clock.elapsed() >= Duration::from_secs(5) {
                ui.set_str("clock", &clock());
                ui.set_time(&clock12());
                last_clock = Instant::now();
            }
            let mut leave: Option<i32> = None;
            let fam = globals::family_for(
                menu.state.as_ref().map_or(&[], |s| s.pads.as_slice()),
                &menu.layouts,
                &saved,
                pads.last_path(),
                pads.family(),
            );
            if fam != glyphs {
                ui.set_str("glyphs", &fam);
                glyphs = fam;
            }
            if guide {
                let changed = batteries.tick(Instant::now());
                if changed {
                    menu.set_batteries(batteries.seen());
                    if menu.page == menu::Page::Controllers {
                        current = menu.rebuild(None, current);
                        ui.set_items(&menu.items);
                    }
                }
                let p = batteries.in_use(
                    pads.last_path(),
                    menu.state.as_ref().map_or(&[], |s| s.pads.as_slice()),
                );
                if p != pad_shown.as_ref() {
                    pad_shown = p.cloned();
                    globals::set_pad(&ui.ui, pad_shown.as_ref());
                }
            }
            let top = guide && menu.page == menu::Page::Main;
            if !top && let Some(n) = ui.current() {
                current = (n.max(0) as usize).min(menu.items.len().saturating_sub(1));
            }
            // a held direction repeats while it stays held
            if let Some((held, at)) = rep {
                if !top || ask.is_some() {
                    rep = None;
                } else if Instant::now() >= at {
                    if pads.held_dir() == Some(held) {
                        match (web.as_mut(), chat.as_mut().filter(|c| c.on())) {
                            (Some(w), _) => leave = w.act(&ui, held, true),
                            (_, Some(c)) => {
                                c.key(key_name(held));
                            }
                            _ => ui.key(key_name(held), true),
                        }
                        rep = Some((held, Instant::now() + repeat_every));
                    } else {
                        rep = None;
                    }
                }
            }
            // a click is an A press on that row
            let mut todo: Vec<Act> = Vec::new();
            let mut ui_picks: Vec<i32> = ui.take_asks();
            for c in clicks.borrow_mut().drain(..) {
                match c {
                    Click::Row(i) if menu.items.get(i as usize).is_some_and(|it| it.enabled) => {
                        current = i as usize;
                        cell = menu::CELL_ROW;
                        focus(&ui, &menu, current, cell);
                        todo.push(Act::Accept);
                    }
                    Click::Cell(i, c) if i >= 0 && menu.live_cell(i as usize, c as usize) => {
                        current = i as usize;
                        cell = c as usize;
                        focus(&ui, &menu, current, cell);
                        todo.push(Act::Accept);
                    }
                    Click::Row(_) | Click::Cell(..) => {}
                    Click::Outside => leave = Some(0),
                }
            }
            todo.append(&mut acts);
            for act in todo {
                if leave.is_some() || !matches!(phase, Phase::Open) {
                    break;
                }
                if let Some(nb) = naming.as_mut() {
                    match act {
                        Act::ComboTap => leave = Some(0),
                        Act::ComboHold => leave = Some(held_home()),
                        _ if nb.message().is_some() => {
                            let step = nb.act(&ui, act, false);
                            if let Some(c) = &mut chat {
                                message_step(&ui, c, &mut naming, step);
                            }
                        }
                        _ => {
                            let step = nb.act(&ui, act, false);
                            finish_naming(&ui, &mut menu, &saver, &mut naming, step, &mut current);
                            cell = menu::CELL_ROW;
                            focus(&ui, &menu, current, cell);
                        }
                    }
                    continue;
                }
                if let Some(w) = web.as_mut() {
                    leave = w.act(&ui, act, false);
                    rep = matches!(act, Act::Up | Act::Down | Act::Left | Act::Right)
                        .then(|| (act, Instant::now() + repeat_delay));
                    continue;
                }
                if ask.is_none()
                    && let Some(c) = chat.as_mut().filter(|c| c.on())
                {
                    match act {
                        Act::ComboTap => leave = Some(0),
                        Act::ComboHold => leave = Some(held_home()),
                        _ => {
                            let k = match act {
                                Act::Back => "back",
                                _ => key_name(act),
                            };
                            friends_out(&ui, c.key(k), &mut naming, &mut leave);
                            rep = matches!(act, Act::Up | Act::Down | Act::Left | Act::Right)
                                .then(|| (act, Instant::now() + repeat_delay));
                        }
                    }
                    continue;
                }
                let top = guide && menu.page == menu::Page::Main;
                if guide && (ask.is_some() || top) {
                    if let Some(sel) = ask {
                        let pick = match act {
                            Act::Left | Act::Up => Some(0),
                            Act::Right | Act::Down => Some(1),
                            _ => None,
                        };
                        if let Some(p) = pick {
                            ask = Some(p);
                            ui.set_int("ask-sel", p as i32);
                        }
                        match act {
                            Act::Accept => {
                                sound::play("accept-layer");
                                ui_picks.push(sel as i32)
                            }
                            Act::Back => {
                                sound::play("back-layer");
                                // not an answer: the panel goes the short way
                                ui_picks.push(ASK_BACK)
                            }
                            Act::ComboTap => leave = Some(0),
                            Act::ComboHold => leave = Some(held_home()),
                            _ => {}
                        }
                    } else {
                        match act {
                            // a grown capture or an open dropdown: B and Start are the theme's
                            // (and in a small menu, 1.39, and whenever the view says so, 1.49)
                            Act::Back
                                if gallery.as_ref().is_some_and(|g| g.holds_back())
                                    || ui.small_menu()
                                    || ui.own_back() =>
                            {
                                ui.key("back", false)
                            }
                            Act::Start if gallery.as_ref().is_some_and(|g| g.grown()) => {
                                ui.key("start", false)
                            }
                            Act::ComboTap | Act::Back => leave = Some(0),
                            Act::ComboHold => leave = Some(held_home()),
                            _ => {
                                let k = key_name(act);
                                if !k.is_empty() {
                                    // A's sound comes from the guide (guide-view.slint take)
                                    ui.key(k, false);
                                }
                                rep = matches!(act, Act::Up | Act::Down | Act::Left | Act::Right)
                                    .then(|| (act, Instant::now() + repeat_delay));
                            }
                        }
                    }
                    continue;
                }
                match act {
                    Act::Up | Act::Down => {
                        let (at, changed) = menu.nav(current, if act == Act::Up { -1 } else { 1 });
                        current = at;
                        if changed {
                            let status = menu.status();
                            show(&ui, &menu, &status);
                            sound::play("move");
                        } else if refused {
                            ui.set_str("status", &menu.status());
                        }
                        refused = false;
                        focus(&ui, &menu, current, cell);
                    }
                    // a style older than v3 draws no buttons: the focus stays on the row
                    Act::Left | Act::Right if !cells => {}
                    Act::Left | Act::Right => {
                        let at = menu.cell_at(current, cell);
                        cell = menu.step_cell(current, at, act == Act::Right);
                        sound::play("move");
                        focus(&ui, &menu, current, cell);
                    }
                    Act::ComboTap => leave = Some(0),
                    Act::ComboHold => leave = Some(held_home()),
                    // Start on the Controller order page opens Controller settings (the console's page)
                    Act::Start if menu.page == menu::Page::Controllers => {
                        sound::play("accept");
                        leave = write_or_close(
                            route::EXIT_RAISE,
                            lco_core::guide::GuideRequest::OpenPage {
                                page: lco_core::guide::CONTROLLER_SETTINGS.to_string(),
                            },
                        );
                    }
                    // the menu has nothing on the triggers, L3, R3, Start or Select elsewhere (the browser's bar and the guide have)
                    Act::Lt | Act::Rt | Act::Ls | Act::Rs | Act::Start | Act::Select => {}
                    Act::Accept | Act::Back | Act::Lb | Act::Rb | Act::X | Act::Y => {
                        let done = menu.press(act, current, cell);
                        refused = matches!(done, Do::Refuse(_));
                        match &done {
                            Do::Nothing | Do::Leave => {}
                            Do::Refuse(_) => sound::play("error"),
                            _ => sound::play(if act == Act::Back { "back" } else { "accept" }),
                        }
                        match done {
                            Do::Nothing => {}
                            Do::Leave => leave = Some(0),
                            Do::Refuse(text) => ui.set_str("status", text),
                            Do::Show(page) => {
                                let from = menu
                                    .items
                                    .get(current)
                                    .map_or_else(String::new, |i| i.id.clone());
                                let id = menu.go(page, &from);
                                current = menu.rebuild(id.as_deref(), 0);
                                cell = menu::CELL_ROW;
                                let status = menu.status();
                                show(&ui, &menu, &status);
                                focus(&ui, &menu, current, cell);
                            }
                            Do::Arm(id, text) => {
                                menu.arm(id);
                                current = menu.rebuild(None, current);
                                let from = current;
                                show(&ui, &menu, &text);
                                current = from;
                                focus(&ui, &menu, current, cell);
                            }
                            Do::Op(op, then, ok) => {
                                let (ops, text) = menu.run(op, &ok);
                                for o in ops {
                                    saver.send(o);
                                }
                                let from = menu
                                    .items
                                    .get(current)
                                    .map_or_else(String::new, |i| i.id.clone());
                                let id = match then {
                                    Some(p) => menu.go(p, &from),
                                    None => None,
                                };
                                current = menu.rebuild(id.as_deref(), current);
                                cell = menu::CELL_ROW;
                                show(&ui, &menu, &text);
                                focus(&ui, &menu, current, cell);
                            }
                            Do::Name(what) => {
                                let start = match &what {
                                    menu::Named::Rename(used) => {
                                        let game = menu.game.as_ref().map(|(k, _)| k.as_str());
                                        lco_desktop::profile_rows::name_of(
                                            &menu.layouts,
                                            game,
                                            used,
                                        )
                                    }
                                    menu::Named::New(_) => String::new(),
                                };
                                let what = name::For::Profile(what);
                                naming = Some(name::NameBar::open(&ui, what, &start));
                            }
                            Do::EditProfile { scope, id, slot } => {
                                // the file must hold every change before the console's editor reads it
                                saver.finish();
                                leave = write_or_close(
                                    route::EXIT_RAISE,
                                    lco_core::guide::GuideRequest::EditProfile {
                                        game: menu.game.as_ref().map(|(k, _)| k.clone()),
                                        scope: scope.to_string(),
                                        id,
                                        slot,
                                    },
                                );
                            }
                            // a rumble changes nothing: the pads stay open and the menu stays up
                            Do::Run(Job::Identify(path), _) => {
                                if worker.send(Job::Identify(path)) {
                                    ui.set_str("status", "Rumbling...");
                                }
                            }
                            // InputPlumber swaps the slots in place: the pads stay open, the rows move
                            // at once and the answer confirms them
                            Do::Run(Job::Order(order), id) if worker.orders_in_place() => {
                                let sent = Sent::Order(pads.presses());
                                if worker.send_as(Job::Order(order.clone()), sent) {
                                    if let Some(s) = &menu.state {
                                        let now = lco_desktop::pad_page::with_order(s, &order);
                                        menu.take(&Ok(now));
                                    }
                                    current = menu.rebuild(Some(&id), current);
                                    let status = menu.status();
                                    show(&ui, &menu, &status);
                                    focus(&ui, &menu, current, cell);
                                }
                            }
                            Do::Run(job, focus) => {
                                ui.set_int("pressed", current as i32);
                                ui.set_str("status", "One moment...");
                                phase = Phase::Working(Work {
                                    ch: Change::new(job, Instant::now()),
                                    focus,
                                    answer: None,
                                    said: None,
                                });
                            }
                            Do::Quit => {
                                ui.set_int("pressed", current as i32);
                                ui.set_str("status", "Quitting...");
                                leave = quit(game.as_ref());
                            }
                        }
                    }
                }
            }
            if guide && matches!(phase, Phase::Open) && leave.is_none() {
                // the confirm: a pick of the pad or of the pointer
                for p in ui_picks.drain(..) {
                    if ask.is_none() {
                        break;
                    }
                    if p >= style::ASK_POINTED {
                        // the mouse is over a button: the bar is there, and A takes that one
                        let i = (p - style::ASK_POINTED) as usize;
                        if i < 2 {
                            ask = Some(i);
                            ui.set_int("ask-sel", i as i32);
                        }
                        continue;
                    }
                    ask = None;
                    // a button, by the pad or the pointer, was an answer; B and a click outside are not
                    ui.ask_close(p == 0 || p == 1);
                    let what = std::mem::replace(&mut asked, Asked::Quit);
                    if what == Asked::Delete {
                        // Keep, B and a click outside answer "cancel"
                        if let Some(g) = gallery.as_mut() {
                            g.act(if p == 0 { "confirm" } else { "cancel" });
                        }
                        was_top = false;
                        continue;
                    }
                    if p != 0 {
                        continue;
                    }
                    if let Asked::Power(action) = what {
                        leave = write_or_close(
                            route::EXIT_QUIET,
                            lco_core::guide::GuideRequest::Power { action },
                        );
                        break;
                    }
                    leave = quit(game.as_ref());
                    break;
                }
                // the name keyboard's own callbacks (mouse and typed keys)
                if let Some(nb) = naming.as_mut()
                    && leave.is_none()
                {
                    let step = nb.events(&ui);
                    match chat.as_mut().filter(|_| nb.message().is_some()) {
                        Some(c) => message_step(&ui, c, &mut naming, step),
                        None => {
                            finish_naming(&ui, &mut menu, &saver, &mut naming, step, &mut current)
                        }
                    }
                }
                // the browser's bar: its clicks and keyboard, and the browser's state read again
                if let Some(w) = web.as_mut()
                    && leave.is_none()
                {
                    leave = w.events(&ui);
                    w.tick(&ui);
                }
                // what the guide asked for
                let evs = ui.take_events();
                let on_rows = web.is_none()
                    && ask.is_none()
                    && matches!(phase, Phase::Open)
                    && leave.is_none()
                    && menu.page == menu::Page::Main;
                // 1.39: the small menus of the guide: the volume and the brightness, "Power", the card at the foot
                if on_rows {
                    for e in &evs {
                        match e {
                            globals::Ev::Invoke(id) => {
                                globals::menu_press(&ui.ui, id);
                            }
                            globals::Ev::MenuClose => {
                                globals::menu_close(&ui.ui);
                            }
                            _ => {}
                        }
                    }
                }
                // 1.60: the pointer on a friend, a tab or the chat
                if let Some(c) = chat.as_mut().filter(|c| c.on())
                    && ask.is_none()
                    && naming.is_none()
                    && leave.is_none()
                {
                    for e in &evs {
                        if let globals::Ev::Friends(a) = e {
                            friends_out(&ui, c.asked(a), &mut naming, &mut leave);
                        }
                    }
                }
                // 1.35: the hot rows are answered here, every step of them (a held key can make several in one turn);
                // the guide stays up
                if let Some(h) = &mut hot
                    && on_rows
                {
                    let mut changed = false;
                    for e in &evs {
                        match e {
                            globals::Ev::Nudge(id, dir) => changed |= h.nudge(id, *dir),
                            globals::Ev::Invoke(id) if lco_core::hot::is_hot(id) => {
                                changed |= h.press(id)
                            }
                            _ => {}
                        }
                    }
                    if changed {
                        globals::set_hot(&ui.ui, h.state());
                        // muted or not: A says the other word
                        hint_row.clear();
                    }
                }
                // 1.49: what the user does with the list of notices
                if let Some(t) = &mut told {
                    for e in &evs {
                        if let globals::Ev::Notices(a) = e {
                            t.answer(a);
                        }
                    }
                }
                // the captures' own callbacks: `route` does not look at them
                let mut effects = Vec::new();
                if ask.is_none()
                    && leave.is_none()
                    && let Some(g) = gallery.as_mut()
                {
                    for e in &evs {
                        match e {
                            globals::Ev::CaptureNudge(by) => g.nudge(*by),
                            globals::Ev::CaptureAct(what) => effects.push(g.act(what)),
                            globals::Ev::ShareDrop(what) => g.share_drop(what),
                            globals::Ev::MenuClose => g.share_drop("close"),
                            _ => {}
                        }
                    }
                }
                for effect in effects {
                    match effect {
                        Effect::None => {}
                        Effect::Folder(dir) => {
                            leave = write_or_close(
                                route::EXIT_RAISE,
                                lco_core::guide::GuideRequest::OpenFolder {
                                    path: dir.to_string_lossy().into_owned(),
                                },
                            );
                        }
                        Effect::AskDelete { title, line } => {
                            ui.ask(Some(style::Ask {
                                title: &title,
                                body: &line,
                                buttons: ["Delete", "Keep"],
                                subject: None,
                            }));
                            ask = Some(1);
                            asked = Asked::Delete;
                            was_top = false;
                            globals::set_hints(
                                &ui.ui,
                                &[
                                    ("a".to_string(), "Select".to_string()),
                                    ("b".to_string(), "Cancel".to_string()),
                                ],
                            );
                        }
                    }
                }
                if web.is_some()
                    || naming.is_some()
                    || ask.is_some()
                    || !matches!(phase, Phase::Open)
                    || leave.is_some()
                {
                    // a pick under the confirm is not acted on
                } else if menu.page != menu::Page::Main {
                    if route::route(&evs) == route::Route::Back {
                        leave = Some(0);
                    }
                } else {
                    match route::route(&evs) {
                        route::Route::Stay => {}
                        route::Route::Back => leave = Some(0),
                        route::Route::Request(req, code) => leave = write_or_close(code, req),
                        route::Route::Friends(what) => {
                            if let Some(c) = &mut chat {
                                if let Some(g) = gallery.as_mut() {
                                    g.row_runs();
                                }
                                c.open(what, false);
                                rep = None;
                            }
                        }
                        route::Route::ConfirmQuit => {
                            // no clip plays on under a question
                            if let Some(g) = gallery.as_mut() {
                                g.row_runs();
                            }
                            // an app of the Apps channel (YouTube) is closed, a game stopped
                            let kind = facts.as_ref().map_or_else(
                                || {
                                    lco_core::guide::subject_kind(
                                        a.game_key.as_deref().unwrap_or(""),
                                    )
                                },
                                |r| r.kind(),
                            );
                            let (title, body, buttons) = lco_core::guide::stop_confirm(kind);
                            ui.ask(Some(style::Ask {
                                title,
                                body,
                                buttons,
                                subject: Some(style::AskGame {
                                    name,
                                    picture: guide_data
                                        .as_ref()
                                        .and_then(|d| d.running_art.clone()),
                                    kind,
                                }),
                            }));
                            ask = Some(1);
                            asked = Asked::Quit;
                            was_top = false;
                            globals::set_hints(
                                &ui.ui,
                                &[
                                    ("a".to_string(), "Select".to_string()),
                                    ("b".to_string(), "Cancel".to_string()),
                                ],
                            );
                        }
                        route::Route::ConfirmPower(action) => {
                            // no clip plays on under a question
                            if let Some(g) = gallery.as_mut() {
                                g.row_runs();
                            }
                            if let Some((title, body, buttons)) =
                                lco_core::guide::power_confirm(action)
                            {
                                ui.ask(Some(style::Ask {
                                    title,
                                    body,
                                    buttons,
                                    subject: None,
                                }));
                                ask = Some(1);
                                asked = Asked::Power(action);
                                was_top = false;
                                globals::set_hints(
                                    &ui.ui,
                                    &[
                                        ("a".to_string(), "Select".to_string()),
                                        ("b".to_string(), "Cancel".to_string()),
                                    ],
                                );
                            }
                        }
                        // 1.49: the console has the music player; the card says what came of it. 1.53: it lets the computer
                        // sleep, too, under this guide
                        route::Route::Press(id) => {
                            sound::press(id);
                            globals::menu_close(&ui.ui);
                            if let Some(c) = &mut cards {
                                c.pressed(Instant::now());
                            }
                        }
                        route::Route::Share(id) if id == lco_core::share::SAVE_ROW => {
                            // (a theme older than 1.34 has no such row)
                            if let Some(g) = gallery.as_mut() {
                                g.share_drop("toggle");
                            }
                        }
                        route::Route::Share(id) => {
                            if let Some(sh) = &mut share {
                                if let Some(g) = gallery.as_mut() {
                                    g.row_runs();
                                }
                                match sh.invoke(&id) {
                                    share::Pick::Nothing | share::Pick::Started => {}
                                    share::Pick::Shoot => {
                                        // no recorder: the surface goes off the screen, the program takes the
                                        // picture of the frozen game, the surface comes back
                                        // the surface is closed, not only hidden: a new layer needs its own configure
                                        // and its first frame must hold the whole guide (`close` queues a full repaint)
                                        surf.hide();
                                        surf.close();
                                        let d = sh.shoot();
                                        if d.ok {
                                            sound::play(CAPTURE);
                                        }
                                        if let Some(g) = gallery.as_mut() {
                                            // no preview or dropdown in the guide that comes back, and the
                                            // new picture on its strip
                                            g.write(&ui.ui, Some(&sh.menu(ui.draws_captures())));
                                            g.refresh();
                                        }
                                        if let Some(c) = &mut cards {
                                            c.refresh();
                                        }
                                        match surf.show(output.as_deref()) {
                                            Ok(()) => {
                                                notice_end = None;
                                                let n = sh.notice(&d, Instant::now());
                                                ui.set_notice(Some(&n), &pics);
                                                if let Some((t, d)) = told.as_mut().zip(sh.told(&d))
                                                {
                                                    t.answer(&Ask::Tell(Box::new(d)));
                                                }
                                            }
                                            Err(e) => {
                                                tracing::error!(
                                                    "overlay: the guide did not come back after the screenshot: {e}"
                                                );
                                                leave = Some(0);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        route::Route::PowerTab => {
                            let share_shown = share.as_ref().is_some_and(|s| !s.rows().is_empty());
                            ui.call(
                                "open-on",
                                &[
                                    slint_interpreter::Value::Number(f64::from(
                                        lco_core::guide_menu::tab_index("system", share_shown)
                                            .unwrap_or(3)
                                            as u32,
                                    )),
                                    slint_interpreter::Value::Number(0.0),
                                ],
                            )
                        }
                        route::Route::ShareTab => {
                            let shown = share.as_ref().is_some_and(|s| !s.rows().is_empty());
                            if let Some(t) = lco_core::guide_menu::tab_index("share", shown) {
                                ui.call(
                                    "open-on",
                                    &[
                                        slint_interpreter::Value::Number(t as f64),
                                        slint_interpreter::Value::Number(0.0),
                                    ],
                                )
                            }
                        }
                        route::Route::Controllers => {
                            let id = menu.go(menu::Page::Controllers, "");
                            current = menu.rebuild(id.as_deref(), 0);
                            cell = menu::CELL_ROW;
                            rep = None;
                            let status = menu.status();
                            show(&ui, &menu, &status);
                            focus(&ui, &menu, current, cell);
                        }
                    }
                }
                let on_friends = chat.as_ref().is_some_and(|c| c.on());
                let top_now =
                    menu.page == menu::Page::Main && ask.is_none() && web.is_none() && !on_friends;
                // 1.35: a hot row has prompts of its own (left and right step it), so they follow the bar
                let row_now = if top_now { ui.cur_id() } else { String::new() };
                if top_now && (!was_top || row_now != hint_row) {
                    globals::set_hints(&ui.ui, &globals::row_hints(&row_now));
                }
                hint_row = row_now;
                was_top = top_now;
            }
            acts.clear();
            if let Some(code) = leave {
                if let Some(g) = gallery.as_mut() {
                    g.away();
                }
                if let Some(c) = chat.as_mut().filter(|c| c.on()) {
                    c.close();
                }
                if code == 0 {
                    sound::play("close");
                }
                let console = code == EXIT_TO_CONSOLE;
                if !(console && guide) {
                    ui.set("open", slint_interpreter::Value::Bool(false));
                }
                // a plain close (B, the guide button, outside) shrinks; the console's black comes over the open guide;
                // whatever leaves for another program hides at once
                let shrink = match code {
                    0 => close_time,
                    _ if console => Duration::ZERO,
                    _ => hasty,
                };
                phase = Phase::Closing {
                    at: Instant::now() + shrink,
                    code,
                    hidden: false,
                };
            }
        } else {
            // the hold still reaches the console while closing
            let hold = acts.drain(..).any(|a| a == Act::ComboHold);
            clicks.borrow_mut().clear();
            if let Phase::Working(w) = &mut phase {
                let now = Instant::now();
                if worker.gone {
                    w.ch.send_failed(now);
                }
                let mut step = w.ch.step(now, pads.any_held(), w.answer.take());
                if let Step::Send(job) = step {
                    // the job goes out with the pads closed
                    pads.close();
                    if !worker.send(job) {
                        w.ch.send_failed(now);
                    }
                    step = w.ch.step(now, false, None);
                }
                if step == Step::Rescan {
                    pads.reopen();
                    step = w.ch.found(now, pads.count());
                }
                match step {
                    Step::Done(answer) => {
                        let id = w.focus.clone();
                        let said = w.said.take();
                        let status = match answer {
                            Some(a) => {
                                take_state(&mut menu, &mut pads, &a, Sent::Read);
                                refresh_rows(
                                    &ui,
                                    &menu,
                                    guide_data.as_mut(),
                                    snap.as_ref(),
                                    &mut ctl_fact,
                                );
                                current = menu.rebuild(Some(&id), current);
                                said.or(a.err()).unwrap_or_else(|| menu.status())
                            }
                            None => {
                                // a rescan carries no answer: read the pads again so the rows follow
                                worker.send(Job::State);
                                current = menu.rebuild(Some(&id), current);
                                said.unwrap_or_else(|| menu.status())
                            }
                        };
                        show(&ui, &menu, &status);
                        focus(&ui, &menu, current, cell);
                        ui.set_int("pressed", -1);
                        // nodes made while it was busy are not news: take the baseline now
                        node_watch.changed(reopen::event_nodes());
                        phase = Phase::Open;
                    }
                    Step::Close => {
                        // nothing could drive the menu any more
                        tracing::warn!("overlay: no pad came back");
                        ui.set("open", slint_interpreter::Value::Bool(false));
                        phase = Phase::Closing {
                            at: now + hasty,
                            code: 0,
                            hidden: false,
                        };
                    }
                    _ => {}
                }
            }
            if hold {
                match &mut phase {
                    // the hold while it shrinks: it goes to the console, as soon as that has made it dark
                    Phase::Closing { at, code, .. } => {
                        if *code != EXIT_TO_CONSOLE {
                            *code = held_home();
                            *at = Instant::now();
                        }
                    }
                    _ => {
                        let code = match &phase {
                            Phase::Working(w) => w.ch.on_hold(),
                            _ => EXIT_TO_CONSOLE,
                        };
                        held_home();
                        if !guide {
                            ui.set("open", slint_interpreter::Value::Bool(false));
                        }
                        phase = Phase::Closing {
                            at: Instant::now(),
                            code,
                            hidden: false,
                        };
                    }
                }
            }
        }

        // 1.39: a small menu goes with the rows it stands on (closing, a question, a page, a pad lost)
        if (!matches!(phase, Phase::Open) || ask.is_some() || menu.page != menu::Page::Main)
            && globals::menu_close(&ui.ui)
        {
            hint_row.clear();
        }
        if let Some(g) = gallery.as_mut() {
            let open = matches!(phase, Phase::Open);
            if open {
                // the tab the theme shows now (a pad turned it, or the mouse)
                let shown = share.as_ref().is_some_and(|s| !s.rows().is_empty());
                let tab = match ui.ui.get_property("tab") {
                    Ok(slint_interpreter::Value::Number(n)) => Some(n as usize),
                    _ => None,
                };
                let share_tab = lco_core::guide_menu::tab_index("share", shown);
                // (an older theme draws no captures: nothing to read for it)
                g.set_front(
                    guide
                        && ui.draws_captures()
                        && menu.page == menu::Page::Main
                        && share_tab.is_some()
                        && tab == share_tab,
                );
            } else {
                // closing, a quit, a pad lost
                g.away();
                if ask.is_some() && asked == Asked::Delete {
                    ui.ask(None);
                    ask = None;
                    asked = Asked::Quit;
                    was_top = false;
                }
            }
            let rows = share.as_ref().map(|s| s.menu(ui.draws_captures()));
            g.write(&ui.ui, rows.as_ref());
        }
        if let Some(c) = &mut chat {
            // (a list that goes with the guide stays drawn until that is gone)
            if matches!(phase, Phase::Open) && menu.page == menu::Page::Main {
                let sub = if c.on() { friends::SUB } else { "" };
                if ui.sub() != sub {
                    ui.set_sub(sub);
                    ui.set_str("heading", &lco_core::ui_words::tr("Friends"));
                    was_top = false;
                }
            }
            let hints = c.write(&ui);
            if hints || (c.on() && ask.is_none() && was_ask) {
                globals::set_hints(&ui.ui, &c.hints());
            }
        }
        was_ask = ask.is_some();
        // the right stick steps too in a small menu
        pads.set_menu(guide && ui.small_menu());
        slint::platform::update_timers_and_animations();
        let before = Instant::now();
        if surf.draw()
            && let Some(g) = gallery.as_mut()
        {
            g.drew(before.elapsed(), Instant::now());
        }
    };
    // the pads go back to the game first; the save may wait on a lock or the disk
    pads.release();
    if let Some(h) = &hot {
        h.finish();
    }
    worker.finish_orders(ORDER_WAIT);
    saver.finish();
    tracing::info!("overlay: closed ({code})");
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_button_keeps_the_console_waiting_only_so_long() {
        let ms = Duration::from_millis;
        for console in [false, true] {
            assert!(may_end(console, false, false, true, ms(0)));
            assert!(!may_end(console, true, false, true, ms(1100)));
            // back to the game it waits for as long as it takes
            assert_eq!(may_end(console, true, false, true, ms(1200)), console);
            assert!(!may_end(console, false, true, true, ms(1400)));
            assert!(may_end(console, false, true, true, ms(1500)));
            // a clip that is still written: the way to the console waited for it before it became dark
            assert_eq!(may_end(console, false, false, false, ms(0)), console);
        }
    }

    /// A worker without its thread: what the main loop keeps about the jobs it sent.
    fn bare_worker() -> (Worker, mpsc::Receiver<Job>) {
        let (tx, jobs) = mpsc::channel();
        let (_out, rx) = mpsc::channel();
        let w = Worker {
            tx,
            rx,
            outstanding: 0,
            sent: Default::default(),
            gone: false,
            in_place: Default::default(),
            changes_types: Default::default(),
        };
        (w, jobs)
    }

    /// An order sent while the menu stays up makes the answers read before it stale, and only
    /// its own answer clears that; a rumble is still tracked for the close.
    #[test]
    fn an_order_in_place_marks_older_answers_stale() {
        let (mut w, _jobs) = bare_worker();
        assert!(
            !w.orders_in_place(),
            "not until the thread has asked InputPlumber"
        );
        w.in_place.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(w.orders_in_place());
        assert!(w.send(Job::State));
        assert!(w.send(Job::Identify("/p/a".into())));
        assert!(w.send_as(
            Job::Order(vec!["/p/b".into(), "/p/a".into()]),
            Sent::Order(3)
        ));
        assert!(w.rumbling());
        assert_eq!(w.answered(), Sent::Read);
        assert!(w.order_pending(), "the state read came before the order");
        assert_eq!(w.answered(), Sent::Rumble);
        assert!(!w.rumbling());
        assert_eq!(w.answered(), Sent::Order(3));
        assert!(!w.order_pending());
        assert_eq!(w.outstanding, 0);
        w.gone = true;
        assert!(!w.orders_in_place(), "a dead worker sends nothing");
    }

    /// The menu is closed right after a move: the end waits for that order (and for nothing asked after it), but not
    /// for ever.
    #[test]
    fn the_end_waits_for_the_last_order() {
        let (mut w, _jobs) = bare_worker();
        let (out, rx) = mpsc::channel();
        w.rx = rx;
        assert!(w.send(Job::State));
        assert!(w.send_as(Job::Order(vec!["/p/b".into()]), Sent::Order(1)));
        assert!(w.send_as(Job::Order(vec!["/p/a".into()]), Sent::Order(2)));
        assert!(w.send(Job::State));
        let thread = std::thread::spawn(move || {
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(10));
                out.send((Ok(State::default()), None)).unwrap();
            }
            out
        });
        w.finish_orders(Duration::from_secs(60));
        assert!(!w.order_pending());
        assert_eq!(w.outstanding, 1, "the look asked for after the orders");

        let _out = thread.join().unwrap();
        assert!(w.send_as(Job::Order(vec!["/p/b".into()]), Sent::Order(3)));
        w.finish_orders(Duration::from_millis(20));
        assert!(
            w.order_pending(),
            "nobody answers, and the end came all the same"
        );
    }

    /// Pads in this order, each with its evdev node.
    fn pads_at(nodes: [(&str, &str); 2]) -> State {
        let pads = nodes.map(|(path, node)| inputplumber::Pad {
            path: path.into(),
            dev_nodes: vec![node.into()],
            ..Default::default()
        });
        State {
            pads: pads.to_vec(),
            ..Default::default()
        }
    }

    /// Two controllers trade places in a game: whoever pressed last still has the prompts and the battery sign.
    #[test]
    fn the_pad_used_last_is_followed_to_its_new_gamepad() {
        let (mut menu, mut pads) = (Menu::new(false), Pads::none(Vec::new()));
        let before = Ok(pads_at([("/sony", "event1"), ("/xbox", "event2")]));
        take_state(&mut menu, &mut pads, &before, Sent::Read);
        assert_eq!(pads.last_path(), None);

        pads.press("event1");
        let failed = Err("no answer".into());
        take_state(&mut menu, &mut pads, &failed, Sent::Order(1));
        take_state(&mut menu, &mut pads, &before, Sent::Order(1));
        assert_eq!(pads.last_path(), Some("event1"));
        let after = Ok(pads_at([("/xbox", "event1"), ("/sony", "event2")]));
        take_state(&mut menu, &mut pads, &after, Sent::Order(1));
        assert_eq!(pads.last_path(), Some("event2"));
        assert_eq!(menu.state.as_ref().unwrap().pads[1].path, "/sony");

        // back again, and it is pressed once more before the answer is there
        pads.press("event1");
        take_state(&mut menu, &mut pads, &before, Sent::Order(1));
        assert_eq!(pads.last_path(), Some("event1"));
    }

    /// Two orders in a row: the rows show the second one, and the answer to the first one still says where the
    /// controllers are.
    #[test]
    fn the_pad_used_last_is_followed_through_two_orders() {
        let (mut menu, mut pads) = (Menu::new(false), Pads::none(Vec::new()));
        let at_first = pads_at([("/sony", "event1"), ("/xbox", "event2")]);
        let traded = pads_at([("/xbox", "event1"), ("/sony", "event2")]);
        pads.press("event1");
        let first = Sent::Order(pads.presses());
        // the second order comes from the same controller, which has the other gamepad by then
        pads.press("event2");
        let second = Sent::Order(pads.presses());
        menu.take(&Ok(at_first.clone()));

        take_older_state(&mut menu, &mut pads, &traded, first);
        assert_eq!(pads.last_path(), Some("event2"));
        let pads_shown = &menu.state.as_ref().unwrap().pads;
        assert_eq!(pads_shown[0].path, "/sony", "the rows stay as they are");
        assert_eq!(pads_shown[0].dev_nodes, ["event2"]);

        take_state(&mut menu, &mut pads, &Ok(at_first), second);
        assert_eq!(pads.last_path(), Some("event1"));
    }

    use lco_desktop::layout::{Layouts, Scope, SlotRef};
    use lco_desktop::profile_rows::ProfileOp;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lco-overlay-saver-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// An op that gives a slot a made-up game profile pin; any op that changes the file will do.
    fn make(name: &str, ms: u64) -> ProfileOp {
        ProfileOp::New {
            scope: Scope::Global,
            name: name.into(),
            template: None,
            ms,
        }
    }

    #[test]
    fn a_burst_of_ops_is_one_write_and_finish_waits_for_it() {
        let d = dir("burst");
        let path = d.join("layouts.json");
        let mut s = Saver::spawn_at(Some(path.clone()));
        s.send(make("One", 1000));
        s.send(make("Two", 2000));
        s.finish();
        let l = Layouts::load_from(&path);
        assert_eq!(l.global.profiles.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dropping_the_saver_still_saves() {
        let d = dir("drop");
        let path = d.join("layouts.json");
        {
            let s = Saver::spawn_at(Some(path.clone()));
            s.send(make("One", 1000));
        }
        assert_eq!(Layouts::load_from(&path).global.profiles.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_failed_save_does_not_stop_the_next_one() {
        let d = dir("fail");
        let path = d.join("layouts.json");
        // a file where the directory should be: the first write fails
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("sub"), "x").unwrap();
        let bad = d.join("sub").join("layouts.json");
        let mut s = Saver::spawn_at(Some(bad));
        s.send(make("One", 1000));
        s.finish();
        let mut s = Saver::spawn_at(Some(path.clone()));
        s.send(make("One", 1000));
        s.send(ProfileOp::SlotSet {
            scope: Scope::Global,
            slot: 0,
            to: SlotRef::Default,
        });
        s.finish();
        assert_eq!(Layouts::load_from(&path).global.profiles.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
