//! `lutris-console --fpv`: the picture-in-picture clip player of the Share tab.
//!
//! The console and the overlay must not link libmpv (its memory is only wanted while a clip plays),
//! so the clip is played by this helper process, which opens `libmpv.so.2` by name at run time
//! ([`mpv`]) and draws with mpv's software renderer into a memfd ring that the host mapped and passed
//! as a file descriptor.
//!
//! ```text
//! --fpv <clip> [--size WxH] [--fd N] [--fps N] [--mute] [--loop] [--old-steps]
//! --fpv --selftest <clip>      decode 30 frames, print `mean <r> <g> <b> <frames>`
//! ```
//!
//! `--fps` (1..=60, 60 when it is not given) is the most frames a second: a clip with fewer keeps its own rate, so the
//! host repaints nothing twice. `--old-steps` is for the tests: single steps as with an mpv from before 0.40.
//!
//! Ring: 3 slots at `slot * stride`, `stride = ` [`slot_stride`] (W*H*4 rounded up to a page). A slot
//! holds W*H pixels of 4 bytes each in memory order R, G, B, A with A forced to 255 (mpv's "rgb0"
//! leaves it undefined). The helper never writes the slot it announced last, so a host that reads a
//! slot right after its `frame` line sees a finished picture for at least one more frame.
//!
//! Protocol, one line each. Host to helper (stdin): `pause`, `resume`, `seek <secs>`, `quit`; EOF
//! on stdin also quits. Helper to host (stdout): `frame <slot>`, `time <pos> <dur>` (every 250 ms),
//! `state playing|paused|ended|failed <text>`. Exit codes: 0 quit, 1 failed, 2 no libmpv.
//!
//! While a clip is trimmed (`trim on`, `trim off`) single pictures count. The clip stands and does not loop, every
//! picture has the time it has in the file (the frame rate filter would put it on a grid of its own), and `time` comes as
//! soon as another picture is shown (after its `frame`), with four decimals. `step 1` and `step -1` go to the picture after and before;
//! `play <from> <to>` plays from one second to another, stands there on that picture and says `state paused`.

mod mpv;

use std::io::Write;
use std::time::{Duration, Instant};

use mpv::Told;

pub const SLOTS: usize = 3;

/// The distance between two slots of the ring: a slot's bytes rounded up to a whole page.
pub fn slot_stride(w: u32, h: u32) -> usize {
    (w as usize * h as usize * 4).div_ceil(4096) * 4096
}

#[derive(Debug, PartialEq)]
struct Args {
    path: String,
    size: (u32, u32),
    fd: Option<i32>,
    fps: u32,
    mute: bool,
    looping: bool,
    selftest: bool,
    /// for the tests: steps the way an mpv does that cannot step by seeking
    old_steps: bool,
}

fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    (16..=4096).contains(&w).then_some(())?;
    (16..=4096).contains(&h).then_some((w, h))
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        path: String::new(),
        size: (640, 360),
        fd: None,
        fps: 60,
        mute: false,
        looping: false,
        selftest: false,
        old_steps: false,
    };
    let mut it = args.iter();
    let mut first = true;
    while let Some(x) = it.next() {
        let was_first = std::mem::replace(&mut first, false);
        let mut value = |what: &str| it.next().ok_or(format!("{what} needs a value"));
        match x.as_str() {
            "--size" => a.size = parse_size(value("--size")?).ok_or("bad --size")?,
            "--fd" => a.fd = Some(value("--fd")?.parse().map_err(|_| "bad --fd")?),
            "--fps" => {
                a.fps = value("--fps")?
                    .parse()
                    .ok()
                    .filter(|f| (1..=60).contains(f))
                    .ok_or("bad --fps")?
            }
            "--mute" => a.mute = true,
            "--loop" => a.looping = true,
            "--old-steps" => a.old_steps = true,
            "--" => {
                a.path = value("--")?.clone();
            }
            "--selftest" => {
                a.selftest = true;
                a.mute = true;
                a.path = value("--selftest")?.clone();
            }
            // the host passes the clip first, whatever it is called (even `--x.mp4`)
            p if was_first && a.path.is_empty() => a.path = p.to_string(),
            p if !p.starts_with("--") && a.path.is_empty() => a.path = p.to_string(),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if a.path.is_empty() {
        return Err("no clip".into());
    }
    if a.fd.is_none() && !a.selftest {
        return Err("no --fd".into());
    }
    Ok(a)
}

/// The ring the frames go into: the host's memfd, or an anonymous map for the self-test.
struct Ring {
    map: memmap2::MmapMut,
    w: u32,
    h: u32,
    stride: usize,
}

impl Ring {
    fn new(fd: Option<i32>, (w, h): (u32, u32)) -> Result<Ring, String> {
        let stride = slot_stride(w, h);
        let len = stride * SLOTS;
        let map = match fd {
            Some(fd) => {
                use std::os::fd::FromRawFd;
                // SAFETY: the host passed this descriptor to us and nothing else here owns it.
                let file = unsafe { std::fs::File::from_raw_fd(fd) };
                // SAFETY: a shared mapping of the host's memfd; both sides only exchange pixels.
                unsafe { memmap2::MmapOptions::new().len(len).map_mut(&file) }
            }
            None => memmap2::MmapMut::map_anon(len),
        }
        .map_err(|e| format!("no frame ring: {e}"))?;
        Ok(Ring { map, w, h, stride })
    }

    fn slot(&mut self, i: usize) -> &mut [u8] {
        let n = self.w as usize * self.h as usize * 4;
        &mut self.map[i * self.stride..i * self.stride + n]
    }
}

/// Make every pixel opaque (mpv's "rgb0" leaves the fourth byte undefined).
fn opaque(px: &mut [u8]) {
    for p in px.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
}

enum Out {
    Frame(usize),
    Ended,
    Failed(String),
}

/// How far mpv is with going to another place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Way {
    /// it was told, and has not heard it yet
    Told,
    /// it has heard it
    Heard,
    /// it goes there
    Goes,
    /// it stands or plays there, and the first picture was shown (or given up, when nobody fetched it)
    #[default]
    There,
}

/// What mpv was told, and how far it is with that. It tells of every step, and nothing else is to be trusted: until the
/// last of them all that it says of itself (its time, whether it is on its way) can be from before.
#[derive(Default)]
struct Trail {
    /// the number of the last command, of the last one it has taken in, and of the last one that sends it somewhere
    sent: u64,
    heard: u64,
    gone: u64,
    /// whether that was a jump; else mpv only goes once more where it is, or is on its way to
    jump: bool,
    way: Way,
    /// it begins the clip again, by itself, and is not there yet
    begins: bool,
}

impl Trail {
    fn hears(&mut self, told: Told) {
        match told {
            Told::Did(n, done) => {
                self.heard = n;
                if n == self.gone {
                    // (it cannot: it stays where it is)
                    self.way = if done { Way::Heard } else { Way::There };
                    self.begins &= !(done && self.jump);
                }
            }
            Told::Goes => match self.way {
                // (before it has heard of the last place, it goes to the one before that)
                Way::Told => self.begins = true,
                Way::There => (self.way, self.begins) = (Way::Goes, true),
                Way::Heard | Way::Goes => self.way = Way::Goes,
            },
            Told::There => {
                self.begins = false;
                if self.way == Way::Goes {
                    self.way = Way::There;
                }
            }
            Told::End(..) => (self.way, self.begins) = (Way::There, false),
            Told::Shutdown => {}
        }
    }

    /// How far it is with everything.
    fn way(&self) -> Way {
        match self.way {
            Way::Heard | Way::There if self.heard < self.sent => Way::Told,
            way => way,
        }
    }
}

/// The player: mpv plus the hardware-decode fallback and the ring rotation.
struct Pump<'a> {
    s: mpv::Session<'a>,
    trail: Trail,
    /// the turns since it was there last
    arrived: u32,
    path: String,
    started: Instant,
    hw: bool,
    got_frame: bool,
    /// the length of the clip, in seconds, and the time of its last picture, once that was shown
    dur: Option<f64>,
    last: Option<f64>,
    scratch: Vec<u8>,
    next: usize,
    looping: bool,
    old_steps: bool,
}

impl<'a> Pump<'a> {
    fn new(lib: &'a mpv::Lib, a: &Args) -> Result<Pump<'a>, String> {
        let fps = fps_filter(a.fps);
        let mut o = vec![
            ("vo", "libmpv"),
            ("hwdec", "nvdec-copy"),
            ("vf", fps.as_str()),
            ("ao", if a.mute { "null" } else { "pipewire,pulse" }),
            ("audio-display", "no"),
            ("terminal", "no"),
            ("msg-level", "all=warn"),
            ("idle", "yes"),
            ("osc", "no"),
            ("input-default-bindings", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("sid", "no"),
        ];
        if a.looping {
            o.push(("loop-file", "inf"));
        }
        let s = mpv::Session::new(lib, &o)?;
        let p = Pump {
            s,
            trail: Trail::default(),
            arrived: 0,
            path: a.path.clone(),
            started: Instant::now(),
            hw: true,
            got_frame: false,
            dur: None,
            last: None,
            scratch: Vec::new(),
            next: 0,
            looping: a.looping,
            old_steps: a.old_steps,
        };
        if !p.s.command(&["loadfile", &p.path]) {
            return Err("could not load the clip".into());
        }
        Ok(p)
    }

    /// Tells mpv to do something, after all that it was told before. Nobody waits for it, and nobody may ask it anything
    /// while it is on its way: it waits for its picture to be fetched then, 0.2 seconds, and gives it up. False: it does not
    /// know the command.
    fn tell(&mut self, words: &[&str]) -> bool {
        let known = self.s.send(self.trail.sent + 1, words);
        self.trail.sent += u64::from(known);
        known
    }

    fn set(&mut self, name: &str, value: &str) {
        self.tell(&["set", name, value]);
    }

    /// The same with a command that sends it to another place.
    fn go(&mut self, words: &[&str]) -> bool {
        let known = self.tell(words);
        if known {
            (self.trail.gone, self.trail.way) = (self.trail.sent, Way::Told);
            self.trail.jump = words[0] != "set";
        }
        known
    }

    /// Hardware decoding gave nothing: the same clip again in software.
    fn fall_back(&mut self) {
        self.hw = false;
        self.s.set("hwdec", "no");
        self.s.command(&["loadfile", &self.path]);
    }

    /// One turn: the events (waiting up to `wait` seconds), the hardware check, the next frame.
    fn step(&mut self, ring: &mut Ring, wait: f64) -> Vec<Out> {
        let mut out = Vec::new();
        let mut there = false;
        self.arrived = self.arrived.saturating_add(1);
        for told in self.s.events(wait) {
            self.trail.hears(told);
            match told {
                Told::There => (there, self.arrived) = (true, 0),
                Told::Shutdown => out.push(Out::Failed("mpv shut down".into())),
                Told::End(mpv::END_FILE_ERROR, _) if self.hw && !self.got_frame => self.fall_back(),
                Told::End(mpv::END_FILE_ERROR, error) => {
                    out.push(Out::Failed(format!("could not play this clip ({error})")));
                }
                Told::End(mpv::END_FILE_EOF, _) if !self.looping => out.push(Out::Ended),
                _ => {}
            }
        }
        if self.hw && !self.got_frame && self.started.elapsed() > Duration::from_secs(2) {
            self.fall_back();
        }
        // (its first picture can be one that mpv gave up on: there would never be another when it stands)
        let missed = there && !self.got_frame && self.dropped() > 0.0;
        out.extend(self.draw(ring, missed).map(Out::Frame));
        out
    }

    /// The new picture of mpv goes into the next slot, if there is one; with `again` the one it shows, new or not. The
    /// slot.
    fn draw(&mut self, ring: &mut Ring, again: bool) -> Option<usize> {
        let (w, h, slot) = (ring.w, ring.h, self.next);
        // Render into a private scratch buffer, make it opaque, and only then copy it into the
        // slot: the host never sees a half-made picture (undefined alpha) in any slot.
        let n = w as usize * h as usize * 4;
        self.scratch.resize(n, 0);
        // SAFETY: `scratch` is w*h*4 bytes: one picture of w*h pixels at a stride of w*4.
        let drew = unsafe {
            self.s
                .render_frame(self.scratch.as_mut_ptr(), w, h, w as usize * 4, again)
        };
        if !drew {
            return None;
        }
        opaque(&mut self.scratch);
        ring.slot(slot).copy_from_slice(&self.scratch);
        if !self.got_frame {
            self.got_frame = true;
            self.dur = self.s.f64_prop("duration");
        }
        self.next = (slot + 1) % SLOTS;
        Some(slot)
    }

    /// How many pictures mpv gave up on (since the last seek).
    fn dropped(&self) -> f64 {
        self.s.f64_prop("frame-drop-count").unwrap_or(0.0)
    }
}

/// At most `fps` frames a second. mpv's own `fps=60` would show each frame of a 30 fps clip twice.
fn fps_filter(fps: u32) -> String {
    format!("lavfi=[fps=min(source_fps\\,{fps})]")
}

fn say(line: &str) -> bool {
    let mut o = std::io::stdout().lock();
    writeln!(o, "{line}").and_then(|()| o.flush()).is_ok()
}

fn failed(why: &str) {
    say(&format!("state failed {}", why.replace('\n', " ")));
}

/// The mean colour of the first 30 frames of a clip, through the same path the player uses
/// (`--selftest`): `[r, g, b]` in 0..=255 and the number of frames.
pub fn selftest(clip: &str) -> Result<([f64; 3], usize), String> {
    let lib = mpv::Lib::open().map_err(|e| format!("no libmpv: {e}"))?;
    let a = Args {
        path: clip.into(),
        size: (640, 360),
        fd: None,
        fps: 30,
        mute: true,
        looping: false,
        selftest: true,
        old_steps: false,
    };
    let mut ring = Ring::new(None, a.size)?;
    let mut pump = Pump::new(&lib, &a)?;
    let (mut sum, mut n) = ([0f64; 3], 0usize);
    let until = Instant::now() + Duration::from_secs(20);
    'outer: while n < 30 && Instant::now() < until {
        for o in pump.step(&mut ring, 0.005) {
            match o {
                Out::Frame(slot) => {
                    let m = mean(ring.slot(slot));
                    (0..3).for_each(|i| sum[i] += m[i]);
                    n += 1;
                }
                Out::Ended => break 'outer,
                Out::Failed(e) => return Err(e),
            }
        }
    }
    if n == 0 {
        return Err("no frame".into());
    }
    Ok(([sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64], n))
}

/// The mean R, G, B of RGBA pixels.
fn mean(px: &[u8]) -> [f64; 3] {
    let mut s = [0u64; 3];
    for p in px.as_chunks::<4>().0 {
        (0..3).for_each(|i| s[i] += u64::from(p[i]));
    }
    let n = (px.len() / 4).max(1) as f64;
    [s[0] as f64 / n, s[1] as f64 / n, s[2] as f64 / n]
}

/// What the host said on stdin.
#[derive(Debug, PartialEq)]
enum Cmd {
    Pause,
    Resume,
    Seek(f64),
    Trim(bool),
    Step(i32),
    Play(f64, f64),
    Quit,
}

fn parse_cmd(line: &str) -> Option<Cmd> {
    let mut w = line.split_whitespace();
    match w.next()? {
        "pause" => Some(Cmd::Pause),
        "resume" => Some(Cmd::Resume),
        "quit" => Some(Cmd::Quit),
        "seek" => w.next()?.parse().ok().map(Cmd::Seek),
        "trim" => match w.next()? {
            "on" => Some(Cmd::Trim(true)),
            "off" => Some(Cmd::Trim(false)),
            _ => None,
        },
        "step" => w.next()?.parse().ok().map(Cmd::Step),
        "play" => {
            let mut t = || w.next()?.parse().ok().filter(|t: &f64| t.is_finite());
            Some(Cmd::Play(t()?, t()?))
        }
        _ => None,
    }
}

/// Read what is waiting on stdin without blocking; `None` when the host closed it.
fn read_stdin(buf: &mut Vec<u8>) -> Option<()> {
    let mut p = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd, zero timeout.
    if unsafe { libc::poll(&mut p, 1, 0) } <= 0 {
        return Some(());
    }
    let mut tmp = [0u8; 256];
    // SAFETY: reading into a local buffer of the length given.
    let n = unsafe { libc::read(0, tmp.as_mut_ptr().cast(), tmp.len()) };
    match n {
        0 => None,
        n if n > 0 => {
            buf.extend_from_slice(&tmp[..n as usize]);
            Some(())
        }
        _ => Some(()),
    }
}

/// How often `time` is said: normally, and at most while a part of a clip that is trimmed plays.
const TIMES: Duration = Duration::from_millis(250);
const TOLD: Duration = Duration::from_millis(40);
/// Two times nearer than this are the same picture (the fastest clip has one every 16.7 ms).
const SAME_S: f64 = 0.002;
/// An exact seek shows the first picture from here before the place on (mpv: 5 ms).
const EARLY_S: f64 = 0.006;
/// Nearer to the end of a clip than this it can be over: what is left of its sound, and what the sound output holds back,
/// is less.
const NEAR_S: f64 = 0.5;

/// One turn of the loop waits this long for mpv, in seconds.
///
/// How long to wait for something is counted in turns, not in time: a PC that is far too busy, or asleep, makes none, and
/// mpv does not get on either.
const TURN_S: f64 = 0.008;
/// Stopped where it played, a clip stands when nothing new came for so many turns (40 ms): what mpv had ready may still
/// come. Near its end mpv has seen by then whether it is over.
const CALM: u32 = 6;
/// What has not come by then (0.4 s) does not come: the picture of a step that an older mpv plays at the end of a clip, or
/// mpv itself, when it hangs on its way (see `Trimming::again` and `hangs`). A clip that is not trimmed is told of by then,
/// wherever mpv is on its way to.
const NO_FRAME: u32 = 50;
/// mpv has heard it and does not set out by then (1 s): it stays where it is.
const NO_WAY: u32 = 125;

/// Where a clip stands that is trimmed.
#[derive(Debug, PartialEq)]
enum Stands {
    /// at the picture with the time that mpv tells
    Picture,
    /// at the last picture or behind it: the time is that of the sound which is left, less what the sound output holds back,
    /// and no step leads back from there
    End,
    /// still where it was
    NotYet,
}

/// Where the player stands while a clip is trimmed.
///
/// The sound is never switched off for it, though only a part that plays is heard: mpv goes back to the place it stands at
/// when a sound track comes or goes, and that gets in the way of what it is told next (a part began up to two seconds too
/// late, or somewhere else, and one that began behind its end never ended).
struct Trimming {
    on: bool,
    /// the lines read so far: what is said tells which of them it knew, so that the host never takes a time from before
    /// its last command for the answer to it
    read: u32,
    /// the pictures to step on from the one it stands at, or is on its way to
    steps: i32,
    /// it plays as soon as mpv has left the place it stood at: nothing of that is to be heard
    starts: bool,
    /// a part plays, up to and with the picture at this second
    until: Option<f64>,
    /// the pictures from the place on it was sent to have no earlier time than this
    least: f64,
    /// it was asked for from behind the end of the clip, and shows the last picture
    beyond: bool,
    /// it was stopped where it played: another picture may still come
    stopped: bool,
    /// it plays to the next picture, for an mpv that has no other way: that is none it tells of
    plays_on: bool,
    /// the time that was said last
    said: Option<f64>,
    /// the turns since mpv heard where it is to go, or set out by itself, without being there
    waits: u32,
    /// the second it was sent to, as long as mpv has not set out
    to: Option<f64>,
    /// whether anything was drawn since it was told, and the turns since then
    drawn: bool,
    calm: u32,
    /// the pictures mpv gave up on since then, as far as it was asked for them
    dropped: f64,
}

impl Trimming {
    fn new() -> Trimming {
        Trimming {
            on: false,
            read: 0,
            steps: 0,
            starts: false,
            until: None,
            least: 0.0,
            beyond: false,
            stopped: false,
            plays_on: false,
            said: None,
            waits: 0,
            to: None,
            drawn: false,
            calm: 0,
            dropped: 0.0,
        }
    }

    /// The player was sent somewhere: whatever played is over, and its time is told when it is there, even if it is the
    /// same one.
    fn sent(&mut self) {
        *self = Trimming {
            on: self.on,
            read: self.read,
            to: self.to,
            ..Trimming::new()
        };
    }

    /// It is to stand where it is, or where it is on its way to.
    fn stop(&mut self) {
        let (beyond, least) = (self.beyond, self.least);
        self.sent();
        (self.stopped, self.beyond, self.least) = (true, beyond, least);
    }

    fn drew(&mut self) {
        (self.drawn, self.calm) = (true, 0);
        if self.until.is_none() {
            // a new picture that stands: its time follows, whatever was said before
            self.said = None;
        }
    }

    /// A picture that nobody fetches within 0.2 seconds (a busy PC) is given up by mpv: it shows it, but never says that it
    /// is new, and the one before it would stay on the screen. True when `dropped` tells of one that is not fetched yet.
    fn missed(&mut self, dropped: f64) -> bool {
        std::mem::replace(&mut self.dropped, dropped) != dropped && dropped > 0.0
    }

    /// Says a line; while trimming with the number of lines read before it.
    fn say(&self, line: &str) -> bool {
        if self.on {
            say(&format!("{line} {}", self.read))
        } else {
            say(line)
        }
    }

    /// Another turn. True when the player is where it was sent, and its time is that of the picture that is shown.
    fn there(&mut self, way: Way) -> bool {
        self.calm = self.calm.saturating_add(1);
        self.waits = match way {
            Way::Heard | Way::Goes => self.waits.saturating_add(1),
            _ => 0,
        };
        let calm = self.calm >= CALM;
        match way {
            Way::Told => false,
            // (paused at the moment a clip begins again, mpv is there only when it plays on)
            Way::Goes => !self.on && self.waits >= NO_FRAME,
            Way::Heard if self.plays_on => self.drawn && calm || self.waits >= NO_FRAME,
            Way::Heard => self.waits >= NO_WAY,
            Way::There => calm || !self.stopped,
        }
    }

    /// What it means that mpv tells the time `pos`, or that the clip is over, now that the player is there. `last`: the time
    /// of the last picture, if that is known.
    fn stands(&mut self, pos: f64, over: bool, last: Option<f64>) -> Stands {
        let early = pos < self.least;
        if self.beyond {
            Stands::Picture
        } else if early && self.plays_on && !over {
            // what was drawn is the picture before it, once more (at the end of a clip no other comes: it is over then)
            self.drawn = false;
            match self.waits < NO_WAY {
                true => Stands::NotYet,
                false => Stands::Picture,
            }
        } else if over || early || last.is_some_and(|l| pos > l + SAME_S) {
            Stands::End
        } else {
            Stands::Picture
        }
    }

    /// Where it has to be sent once more: sent off while it hangs (see below), mpv puts that off, and then sleeps over it
    /// until it is spoken to.
    fn again(&mut self, way: Way) -> Option<f64> {
        if matches!(way, Way::Goes | Way::There) {
            // it has set out
            self.to = None;
        }
        self.to
            .take_if(|_| way == Way::Heard && self.waits >= NO_FRAME)
    }

    /// Whether mpv hangs on its way. It begins a clip again without a break, and is there when the sound of the end is
    /// over; stopped in between, nobody plays that sound anymore. Any other way may take as long as it takes: on a slow PC
    /// that is seconds.
    fn hangs(&self, trail: &Trail) -> bool {
        self.on
            && self.until.is_none()
            && trail.begins
            && trail.way == Way::Goes
            && self.waits >= NO_FRAME
    }
}

/// The player goes to this second.
fn jump(pump: &mut Pump, trim: &mut Trimming, to: f64) {
    trim.to = Some(to);
    pump.go(&["seek", &to.to_string(), "absolute+exact"]);
}

/// The player is to stand at the picture of this second, or without one at the last picture of the clip.
fn look(pump: &mut Pump, trim: &mut Trimming, at: Option<f64>) {
    trim.sent();
    let at = at.filter(|t| pump.dur.is_none_or(|d| *t < d - SAME_S));
    trim.beyond = at.is_none();
    trim.least = at.map_or(0.0, |t| t - EARLY_S);
    // (from behind the end: at the end some sound can be left, and the time would be that of the sound)
    jump(pump, trim, at.unwrap_or(pump.dur.unwrap_or(1e6) + 1.0));
}

/// The steps that were asked for, from the picture it stands at, which has the time `pos`.
fn step(pump: &mut Pump, trim: &mut Trimming, pos: f64) {
    let n = trim.steps;
    trim.sent();
    trim.least = if n > 0 { pos + SAME_S } else { 0.0 };
    // by seeking: played, the picture would come with a crack of sound
    if !pump.old_steps && pump.go(&["frame-step", &n.to_string(), "seek"]) {
        return;
    }
    // an older mpv takes one at a time, and one forward it only plays
    trim.steps = n - n.signum();
    if n < 0 {
        pump.go(&["frame-back-step"]);
    } else {
        trim.plays_on = true;
        pump.set("mute", "yes");
        pump.go(&["frame-step"]);
    }
}

/// The end of a turn, after what was drawn in it: a line, when there is something to say.
fn told(
    pump: &mut Pump,
    ring: &mut Ring,
    trim: &mut Trimming,
    last_time: &mut Instant,
) -> Option<String> {
    let there = trim.there(pump.trail.way());
    if trim.starts && (there || matches!(pump.trail.way, Way::Goes | Way::There)) {
        trim.starts = false;
        pump.set("mute", "no");
        pump.set("pause", "no");
    }
    if let Some(to) = trim.again(pump.trail.way) {
        pump.go(&["seek", &to.to_string(), "absolute+exact"]);
        return None;
    }
    if trim.hangs(&pump.trail) {
        // (a jump of ours leaves the old sound behind)
        let (steps, pos) = (trim.steps, pump.s.f64_prop("time-pos"));
        look(pump, trim, Some(pos.unwrap_or(0.0)));
        trim.steps = steps;
        return None;
    }
    if !there || !trim.on && last_time.elapsed() < TIMES {
        return None;
    }
    if !trim.on {
        *last_time = Instant::now();
    }
    // (whether it is over before the time: that is right then)
    let over = trim.on && pump.s.is("eof-reached");
    let pos = pump.s.f64_prop("time-pos")?;
    pump.dur = pump.s.f64_prop("duration").or(pump.dur);
    let dur = pump.dur.unwrap_or(0.0);
    if let Some(until) = trim.until {
        // (the end of a clip can be that of its sound, where no picture is)
        if pos >= until - SAME_S || over {
            pump.set("pause", "yes");
            // (the picture after it may be up already)
            look(pump, trim, Some(until));
            return Some(format!("state paused {}", trim.read));
        }
        if last_time.elapsed() < TOLD {
            // not every picture is worth a line
            return None;
        }
    } else if trim.on {
        match trim.stands(pos, over, pump.last) {
            Stands::Picture => {}
            Stands::NotYet => return None,
            Stands::End => {
                let steps = trim.steps;
                look(pump, trim, None);
                trim.steps = steps;
                return None;
            }
        }
        // mpv needs a moment to see that a clip is over, and the time is not that of the picture before
        let (near, wait) = match trim.beyond {
            true => (dur - 1e-4, NO_FRAME),
            false => (dur - NEAR_S, CALM),
        };
        if pos >= near && pump.arrived < wait {
            return None;
        }
        if trim.beyond {
            pump.last = Some(pos);
        }
        if trim.steps > 0 && pump.last.is_some_and(|l| pos >= l - SAME_S) {
            // no picture comes after it
            trim.steps = 0;
        }
        if trim.steps != 0 {
            step(pump, trim, pos);
            return None;
        }
    }
    // (while it plays the next picture comes soon enough)
    if trim.until.is_none()
        && trim.missed(pump.dropped())
        && pump.s.is("pause")
        && let Some(slot) = pump.draw(ring, true)
    {
        trim.drew();
        return Some(format!("frame {slot}"));
    }
    if !trim.on {
        return Some(format!("time {pos:.2} {dur:.2}"));
    }
    if trim.said.is_some_and(|t| (t - pos).abs() <= 1e-6) {
        return None;
    }
    *last_time = Instant::now();
    trim.said = Some(pos);
    Some(format!("time {pos:.4} {dur:.4} {}", trim.read))
}

fn run(lib: &mpv::Lib, a: &Args) -> Result<(), String> {
    let mut ring = Ring::new(a.fd, a.size)?;
    let mut pump = Pump::new(lib, a)?;
    let (mut inbuf, mut last_time) = (Vec::new(), Instant::now());
    let (mut announced, mut held) = (false, false);
    let mut trim = Trimming::new();
    loop {
        let open = read_stdin(&mut inbuf).is_some();
        let mut quit = !open;
        while let Some(i) = inbuf.iter().position(|b| *b == b'\n') {
            let cmd = parse_cmd(&String::from_utf8_lossy(&inbuf[..i]));
            if !announced && matches!(cmd, Some(Cmd::Trim(true))) {
                // before its first picture the clip is not open, and mpv forgets where it is sent. This and what comes
                // behind it waits, only not the end
                if !std::mem::replace(&mut held, true) {
                    pump.set("pause", "yes");
                }
                quit |= inbuf.split(|b| *b == b'\n').any(|l| l == b"quit");
                break;
            }
            inbuf.drain(..=i);
            trim.read = trim.read.wrapping_add(1);
            match cmd {
                Some(Cmd::Pause) => {
                    pump.set("pause", "yes");
                    trim.stop();
                    trim.say("state paused");
                }
                Some(Cmd::Resume) => {
                    (trim.starts, trim.stopped) = (true, false);
                    say("state playing");
                }
                Some(Cmd::Seek(t)) if trim.on => {
                    // a place is looked at, not played from
                    pump.set("pause", "yes");
                    look(&mut pump, &mut trim, Some(t));
                    trim.say("state paused");
                }
                Some(Cmd::Seek(t)) => {
                    let starts = trim.starts;
                    trim.sent();
                    trim.starts = starts;
                    jump(&mut pump, &mut trim, t);
                }
                Some(Cmd::Trim(on)) => {
                    // (what was told to play plays on without the trimming, also when it has not begun yet)
                    let starts = trim.starts && !on;
                    trim.on = on;
                    trim.sent();
                    trim.starts = starts;
                    if on {
                        pump.set("pause", "yes");
                    }
                    pump.set("keep-open", if on { "yes" } else { "no" });
                    let looping = a.looping && !on;
                    pump.set("loop-file", if looping { "inf" } else { "no" });
                    // (mpv goes to the same place again for this: the picture has the time of the file then)
                    let fps = fps_filter(a.fps);
                    pump.go(&["set", "vf", if on { "" } else { &fps }]);
                    if on {
                        trim.say("state paused");
                    }
                }
                Some(Cmd::Step(n)) => {
                    // (paused on its way to the next picture, an older mpv forgets that it was to go there)
                    if !trim.plays_on {
                        pump.set("pause", "yes");
                    }
                    if trim.until.is_some() {
                        trim.stop();
                    }
                    if trim.on {
                        // (from the picture it is on its way to: mpv forgets a step that comes before that is there)
                        trim.steps = trim.steps.saturating_add(n.signum());
                        trim.said = None;
                    }
                    trim.say("state paused");
                }
                Some(Cmd::Play(from, to)) => {
                    // (what plays now is over)
                    pump.set("pause", "yes");
                    trim.sent();
                    jump(&mut pump, &mut trim, from);
                    (trim.until, trim.starts) = (Some(to), true);
                    trim.least = from - EARLY_S;
                    trim.say("state playing");
                }
                Some(Cmd::Quit) => quit = true,
                None => {}
            }
        }
        if quit {
            return Ok(());
        }
        for o in pump.step(&mut ring, TURN_S) {
            let alive = match o {
                Out::Frame(slot) => {
                    let first = !announced;
                    announced = true;
                    trim.drew();
                    // (never while trimming: that begins behind the first picture)
                    say(&format!("frame {slot}")) && (!first || say("state playing"))
                }
                Out::Ended => say("state ended"),
                Out::Failed(e) => return Err(e),
            };
            if !alive {
                return Ok(());
            }
        }
        let line = told(&mut pump, &mut ring, &mut trim, &mut last_time);
        if line.is_some_and(|l| !say(&l)) {
            return Ok(());
        }
    }
}

/// The entry of `lutris-console --fpv`: `args` are the arguments after `--fpv`. The exit code.
pub fn main(args: &[String]) -> i32 {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            failed(&e);
            return 1;
        }
    };
    if a.selftest {
        return match selftest(&a.path) {
            Ok(([r, g, b], n)) => {
                say(&format!("mean {r:.1} {g:.1} {b:.1} {n}"));
                0
            }
            Err(e) if e.starts_with("no libmpv") => {
                failed("no libmpv");
                2
            }
            Err(e) => {
                failed(&e);
                1
            }
        };
    }
    let lib = match mpv::Lib::open() {
        Ok(l) => l,
        Err(_) => {
            failed("no libmpv");
            return 2;
        }
    };
    match run(&lib, &a) {
        Ok(()) => 0,
        Err(e) => {
            failed(&e);
            1
        }
    }
}

#[cfg(test)]
mod tests;
