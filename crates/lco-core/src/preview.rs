//! The host side of the picture-in-picture player of the Share tab.
//!
//! A clip is played by a helper process (`lutris-console --fpv`, crates/lco-fpv) so that the console
//! and the overlay never link libmpv. This module starts it, owns the shared memory the pictures come
//! back in, and reads its events. No GUI type is here: a host copies [`Frames::frame`] into its own
//! pixel buffer.
//!
//! The wire, as the helper documents it: a memfd of [`SLOTS`] slots, `slot * slot_stride` apart, passed
//! as file descriptor 3. A slot is `w * h` pixels of 4 bytes in memory order R, G, B, A (A is always
//! 255: the helper makes every pixel opaque), so it is `Rgba8Pixel` data as it stands. The helper's
//! stdin takes one command per line (`pause`, `resume`, `seek <secs>`, `quit`, and for trimming `trim on|off`,
//! `step 1|-1`, `play <from> <to>`); its stdout gives one
//! event per line (`frame <slot>`, `time <pos> <dur>`, `state playing|paused|ended|failed
//! <text>`). The clip loops.
//!
//! Under `LCO_FROZEN_NOW` (the picture net and the tests that stop the clock) nothing is started:
//! [`start`] returns a player that stays on [`State::Poster`] and has no pictures.

use std::collections::VecDeque;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

type Heard = Box<dyn Fn(Result<(), String>) + Send + Sync>;
static HEARD: std::sync::OnceLock<Heard> = std::sync::OnceLock::new();

/// Who hears whether clips can be played here: with each that shows a picture, and when there is no mpv that can be used.
pub fn listen(f: impl Fn(Result<(), String>) + Send + Sync + 'static) {
    let _ = HEARD.set(Box::new(f));
}

/// What the helper says when it finds no libmpv it can load (`lco_fpv::main`).
const NO_MPV: &str = "no libmpv";

/// What an event says of mpv itself. `None`: nothing; a clip that cannot be read is no fault of it.
fn says(e: &Event, was: State) -> Option<Result<(), String>> {
    match e {
        Event::Frame(_) if was == State::Poster => Some(Ok(())),
        Event::Failed(why) if why == NO_MPV => Some(Err(why.clone())),
        _ => None,
    }
}

/// Slots in the ring.
pub const SLOTS: usize = 3;

/// The distance between two slots: a slot's bytes rounded up to a whole page (the same formula as the
/// helper's).
pub fn slot_stride(w: u32, h: u32) -> usize {
    (w as usize * h as usize * 4).div_ceil(4096) * 4096
}

/// Where the player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Nothing has been drawn yet (or nothing is played at all): show the poster.
    Poster,
    /// Pictures are coming.
    Playing,
    /// Held by [`Frames::pause`].
    Paused,
    /// The clip ran out (a looping clip never does).
    Ended,
    /// The helper could not play the clip, or died.
    Failed,
}

/// What [`Frames::poll`] reports.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A new picture is in this slot.
    Frame(usize),
    /// The position and the length of the clip, in seconds (the length is 0 when unknown).
    Time {
        /// Where the clip is.
        pos: f64,
        /// How long it is (0 when unknown).
        dur: f64,
    },
    /// The player went to this state.
    State(State),
    /// The clip ran out.
    Ended,
    /// The player could not play the clip (or died); the text is for a log, the host words its own note.
    Failed(String),
}

/// What a host needs from a player; [`Player`] is the real one, [`FakePlayer`] the scripted one.
pub trait Frames {
    /// The events that came in since the last call; never blocks.
    fn poll(&mut self) -> Vec<Event>;
    /// The pixels of a slot (`w * h * 4` bytes, RGBA); empty when this player has no pictures.
    fn frame(&self, slot: usize) -> &[u8];
    /// Hold the picture (while playing).
    fn pause(&mut self);
    /// Play on (while paused).
    fn resume(&mut self);
    /// Pause when playing, resume when paused.
    fn toggle(&mut self) {
        match self.state() {
            State::Playing => self.pause(),
            State::Paused => self.resume(),
            _ => {}
        }
    }
    /// Jump to this second of the clip.
    fn seek(&mut self, secs: f64);
    /// Trimming begins or ends: the clip stands and does not loop. From then on [`Event::Time`] is the time of the very
    /// picture that is shown, and the first one after a command says that the player is where it sent it: times and
    /// states from before the last command are not reported.
    fn trim(&mut self, on: bool);
    /// While trimming: the picture after (1) or before (-1) the one that is shown.
    fn step(&mut self, by: i32);
    /// While trimming: play from one second to another and stand there ([`State::Paused`] is reported then).
    fn play_part(&mut self, from: f64, to: f64);
    /// End the playing for good (a stopped player reports nothing more).
    fn stop(&mut self);
    /// The size of a picture.
    fn size(&self) -> (u32, u32);
    /// Where the player is.
    fn state(&self) -> State;
}

/// One line of the helper's stdout as an event.
pub fn parse_event(line: &str) -> Option<Event> {
    let line = line.trim();
    let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
    match head {
        "frame" => {
            let slot: usize = rest.split_whitespace().next()?.parse().ok()?;
            (slot < SLOTS).then_some(Event::Frame(slot))
        }
        "time" => {
            let mut w = rest.split_whitespace();
            let pos: f64 = w.next()?.parse().ok()?;
            let dur: f64 = w.next()?.parse().ok()?;
            (pos.is_finite() && dur.is_finite()).then_some(Event::Time {
                pos: pos.max(0.0),
                dur: dur.max(0.0),
            })
        }
        "state" => {
            let (what, text) = rest.split_once(' ').unwrap_or((rest, ""));
            match what {
                "playing" => Some(Event::State(State::Playing)),
                "paused" => Some(Event::State(State::Paused)),
                "ended" => Some(Event::Ended),
                "failed" => Some(Event::Failed(text.to_string())),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether a line tells of a time before the last of `sent` commands. While trimming (`trims`) the helper says how many
/// it has read: `time <pos> <dur> <n>`, `state paused <n>`, `state playing <n>`. Without a number it is from before that.
fn is_old(line: &str, sent: u32, trims: bool) -> bool {
    let w: Vec<&str> = line.split_whitespace().collect();
    match w[..] {
        ["time", _, _, n] | ["state", "paused" | "playing", n] => n.parse() != Ok(sent),
        ["time", _, _] | ["state", "paused" | "playing"] => trims,
        _ => false,
    }
}

/// What an event does to the state a player reports.
fn apply(state: &mut State, e: &Event, trims: bool) {
    match e {
        // (a clip that is trimmed stands on its first picture)
        Event::Frame(_) if *state == State::Poster && trims => *state = State::Paused,
        Event::Frame(_) if *state == State::Poster => *state = State::Playing,
        Event::State(s) => *state = *s,
        Event::Ended => *state = State::Ended,
        Event::Failed(_) => *state = State::Failed,
        _ => {}
    }
}

/// Bytes in, whole lines out.
#[derive(Default)]
struct LineBuf(Vec<u8>);

impl LineBuf {
    fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.0.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(i) = self.0.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.0.drain(..=i).collect();
            out.push(String::from_utf8_lossy(&line).trim_end().to_string());
        }
        // a helper that never ends a line must not grow this without bound
        if self.0.len() > 64 * 1024 {
            self.0.clear();
        }
        out
    }
}

/// The helper process and its ring.
pub struct Player {
    size: (u32, u32),
    state: State,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    /// how many commands it was given
    sent: u32,
    /// the last it heard of trimming was that it is on
    trims: bool,
    stdout: Option<ChildStdout>,
    map: Option<memmap2::MmapMut>,
    // the memfd, open until the player is gone
    _file: Option<std::fs::File>,
    buf: LineBuf,
    eof: bool,
    stopped: bool,
}

fn frozen() -> bool {
    std::env::var_os("LCO_FROZEN_NOW").is_some()
}

/// Start playing `path` at `size` (16..=4096 each way); `sound` false starts the helper muted.
/// Under `LCO_FROZEN_NOW` nothing is started and the player stays on the poster.
pub fn start(path: &Path, size: (u32, u32), sound: bool) -> Result<Player, String> {
    if frozen() {
        return Ok(Player::poster(size));
    }
    let cmd = crate::self_exe::command().map_err(|e| format!("cannot start the player: {e}"))?;
    Player::spawn(cmd, path, size, sound)
}

impl Player {
    /// A player that plays nothing and stays on the poster.
    pub fn poster(size: (u32, u32)) -> Player {
        Player {
            size,
            state: State::Poster,
            child: None,
            stdin: None,
            sent: 0,
            trims: false,
            stdout: None,
            map: None,
            _file: None,
            buf: LineBuf::default(),
            eof: false,
            stopped: false,
        }
    }

    /// Start the helper through `cmd` (the program that handles `--fpv`; the arguments are added here).
    pub fn spawn(
        mut cmd: Command,
        path: &Path,
        size: (u32, u32),
        sound: bool,
    ) -> Result<Player, String> {
        use std::os::unix::process::CommandExt;
        let ok = |n: u32| (16..=4096).contains(&n);
        if !ok(size.0) || !ok(size.1) {
            return Err("bad picture size".into());
        }
        let len = slot_stride(size.0, size.1) * SLOTS;
        // SAFETY: a plain syscall with a NUL-terminated name.
        let raw = unsafe {
            libc::memfd_create(
                c"lco-fpv".as_ptr(),
                libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
            )
        };
        if raw < 0 {
            return Err(format!(
                "no shared memory: {}",
                std::io::Error::last_os_error()
            ));
        }
        // SAFETY: the descriptor was just made and nothing else owns it.
        let file = unsafe { std::fs::File::from_raw_fd(raw) };
        file.set_len(len as u64)
            .map_err(|e| format!("no shared memory: {e}"))?;
        // Seal the size: a helper that misbehaves cannot truncate the file under our mapping (SIGBUS).
        // SAFETY: a plain fcntl on our own descriptor.
        if unsafe {
            libc::fcntl(
                raw,
                libc::F_ADD_SEALS,
                libc::F_SEAL_SHRINK | libc::F_SEAL_GROW,
            )
        } < 0
        {
            return Err(format!(
                "no shared memory: {}",
                std::io::Error::last_os_error()
            ));
        }
        // SAFETY: a shared mapping of our own memfd; the helper only writes pixels into it.
        let map = unsafe { memmap2::MmapOptions::new().len(len).map_mut(&file) }
            .map_err(|e| format!("no shared memory: {e}"))?;
        cmd.arg("--fpv")
            .arg(path)
            .arg("--size")
            .arg(format!("{}x{}", size.0, size.1))
            .arg("--fd")
            .arg("3")
            .arg("--loop");
        if !sound {
            cmd.arg("--mute");
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // SAFETY: only async-signal-safe calls (dup2, fcntl) between fork and exec.
        unsafe {
            cmd.pre_exec(move || {
                if raw == 3 {
                    let flags = libc::fcntl(3, libc::F_GETFD);
                    if flags < 0 || libc::fcntl(3, libc::F_SETFD, flags & !libc::FD_CLOEXEC) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                } else if libc::dup2(raw, 3) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("cannot start the player: {e}"))?;
        let stdout = child.stdout.take();
        if let Some(o) = &stdout {
            // SAFETY: fcntl on a descriptor we own.
            unsafe {
                let fd = o.as_raw_fd();
                let fl = libc::fcntl(fd, libc::F_GETFL);
                libc::fcntl(fd, libc::F_SETFL, fl | libc::O_NONBLOCK);
            }
        }
        Ok(Player {
            size,
            state: State::Poster,
            stdin: child.stdin.take(),
            sent: 0,
            trims: false,
            stdout,
            child: Some(child),
            map: Some(map),
            _file: Some(file),
            buf: LineBuf::default(),
            eof: false,
            stopped: false,
        })
    }

    fn send(&mut self, line: &str) {
        self.sent = self.sent.wrapping_add(1);
        if let Some(i) = &mut self.stdin {
            // a helper that is gone is noticed by poll; a failed write needs no answer
            let _ = i
                .write_all(line.as_bytes())
                .and_then(|()| i.write_all(b"\n"))
                .and_then(|()| i.flush());
        }
    }

    /// Read what the helper said. Whole lines become events.
    fn read_lines(&mut self) -> Vec<String> {
        let (Some(o), false) = (&self.stdout, self.eof) else {
            return Vec::new();
        };
        let fd = o.as_raw_fd();
        let (mut lines, mut tmp) = (Vec::new(), [0u8; 4096]);
        loop {
            // SAFETY: reading into a local buffer of the length given.
            let n = unsafe { libc::read(fd, tmp.as_mut_ptr().cast(), tmp.len()) };
            if n > 0 {
                lines.extend(self.buf.push(&tmp[..n as usize]));
            } else {
                if n == 0 {
                    self.eof = true;
                }
                break;
            }
        }
        lines
    }

    /// SIGTERM, a moment to leave, then SIGKILL; the child is reaped.
    fn reap(&mut self) {
        self.stdin = None;
        let Some(mut c) = self.child.take() else {
            return;
        };
        // SAFETY: signalling our own child, which is not reaped yet.
        unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
        let until = Instant::now() + Duration::from_millis(300);
        while Instant::now() < until {
            if matches!(c.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        let _ = c.kill();
        let _ = c.wait();
    }
}

impl Frames for Player {
    fn poll(&mut self) -> Vec<Event> {
        if self.stopped {
            return Vec::new();
        }
        if self.child.is_none() && self.map.is_none() {
            // the poster player: nothing ever comes, its state is Poster for good
            return Vec::new();
        }
        let mut out: Vec<Event> = self
            .read_lines()
            .iter()
            .filter(|l| !is_old(l, self.sent, self.trims))
            .filter_map(|l| parse_event(l))
            .collect();
        if self.eof
            && !matches!(self.state, State::Ended | State::Failed)
            && !out
                .iter()
                .any(|e| matches!(e, Event::Ended | Event::Failed(_)))
        {
            out.push(Event::Failed("the player stopped".into()));
        }
        for e in &out {
            if let (Some(f), Some(r)) = (HEARD.get(), says(e, self.state)) {
                f(r);
            }
            apply(&mut self.state, e, self.trims);
        }
        out
    }

    fn frame(&self, slot: usize) -> &[u8] {
        let n = self.size.0 as usize * self.size.1 as usize * 4;
        let at = slot_stride(self.size.0, self.size.1) * slot;
        match &self.map {
            Some(m) if slot < SLOTS => &m[at..at + n],
            _ => &[],
        }
    }

    fn pause(&mut self) {
        if self.state == State::Playing {
            self.send("pause");
            self.state = State::Paused;
        }
    }

    fn resume(&mut self) {
        if self.state == State::Paused {
            self.send("resume");
            self.state = State::Playing;
        }
    }

    fn seek(&mut self, secs: f64) {
        if secs.is_finite() {
            self.send(&format!("seek {:.3}", secs.max(0.0)));
        }
    }

    fn trim(&mut self, on: bool) {
        self.send(if on { "trim on" } else { "trim off" });
        self.trims = on;
        if on && self.state == State::Playing {
            self.state = State::Paused;
        }
    }

    fn step(&mut self, by: i32) {
        self.send(&format!("step {}", by.signum()));
    }

    fn play_part(&mut self, from: f64, to: f64) {
        if from.is_finite() && to.is_finite() {
            self.send(&format!("play {:.4} {to:.4}", from.max(0.0)));
            self.state = State::Playing;
        }
    }

    fn stop(&mut self) {
        self.stopped = true;
        self.send("quit");
        self.reap();
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn state(&self) -> State {
        self.state
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.reap();
    }
}

/// A scripted player for the tests of a host: events are queued with [`FakePlayer::push`] and come
/// out of the next [`Frames::poll`]; the commands it was given are kept in [`FakePlayer::commands`].
pub struct FakePlayer {
    size: (u32, u32),
    state: State,
    queue: VecDeque<Event>,
    slots: Vec<Vec<u8>>,
    /// What the host asked of it, in order (`pause`, `resume`, `seek <secs>`, `quit`).
    pub commands: Vec<String>,
    /// Whether [`Frames::stop`] was called.
    pub stopped: bool,
}

impl FakePlayer {
    /// A player with three blank slots of this size.
    pub fn new(size: (u32, u32)) -> FakePlayer {
        let n = size.0 as usize * size.1 as usize * 4;
        FakePlayer {
            size,
            state: State::Poster,
            queue: VecDeque::new(),
            slots: vec![vec![0; n]; SLOTS],
            commands: Vec::new(),
            stopped: false,
        }
    }

    /// Queue an event for the next poll.
    pub fn push(&mut self, e: Event) {
        self.queue.push_back(e);
    }

    /// Fill a slot with one colour (RGBA).
    pub fn paint(&mut self, slot: usize, rgba: [u8; 4]) {
        for p in self.slots[slot].as_chunks_mut::<4>().0 {
            *p = rgba;
        }
    }
}

impl Frames for FakePlayer {
    fn poll(&mut self) -> Vec<Event> {
        let out: Vec<Event> = self.queue.drain(..).collect();
        for e in &out {
            apply(&mut self.state, e, false);
        }
        out
    }

    fn frame(&self, slot: usize) -> &[u8] {
        self.slots.get(slot).map_or(&[], |s| s)
    }

    fn pause(&mut self) {
        self.commands.push("pause".into());
        if self.state == State::Playing {
            self.state = State::Paused;
        }
    }

    fn resume(&mut self) {
        self.commands.push("resume".into());
        if self.state == State::Paused {
            self.state = State::Playing;
        }
    }

    fn seek(&mut self, secs: f64) {
        self.commands.push(format!("seek {secs:.2}"));
    }

    fn trim(&mut self, on: bool) {
        self.commands.push(format!("trim {on}"));
        if on {
            self.state = State::Paused;
        }
    }

    fn step(&mut self, by: i32) {
        self.commands.push(format!("step {by}"));
    }

    fn play_part(&mut self, from: f64, to: f64) {
        self.commands.push(format!("play {from:.2} {to:.2}"));
        self.state = State::Playing;
    }

    fn stop(&mut self) {
        self.commands.push("quit".into());
        self.stopped = true;
        self.queue.clear();
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn state(&self) -> State {
        self.state
    }
}

#[cfg(test)]
#[path = "preview_tests.rs"]
mod tests;
