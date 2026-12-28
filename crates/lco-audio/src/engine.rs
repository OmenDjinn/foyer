//! The audio engine: music per source, the gates, UI sounds, the lazy output. It owns a [`Backend`] and
//! takes the time as an argument (`now`, since any start), so tests run it on a fake clock.
//!
//! Music selection, the shuffle history, the fades and the volume curve are ported from
//! batocera-emulationstation, `es-core/src/AudioManager.cpp`:
//!
//! > Copyright (c) 2014 Alec Lofquist (and the batocera-emulationstation authors)
//! >
//! > Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
//! > associated documentation files (the "Software"), to deal in the Software without restriction,
//! > including without limitation the rights to use, copy, modify, merge, publish, distribute,
//! > sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
//! > furnished to do so, subject to the following conditions:
//! >
//! > The above copyright notice and this permission notice shall be included in all copies or
//! > substantial portions of the Software.
//! >
//! > THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
//! > NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
//! > NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
//! > DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
//! > OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
//!
//! What was ported, and what changed:
//! * `changePlaylist` (653-695): a source per view, a file or a folder; a route change with the same
//!   source keeps playing. Here the view is our route and the chain of [`crate::chain`] picks the source.
//! * `addLastPlayed` and `songWasPlayedRecently` (198-228) with `LAST_PLAYED_SIZE 0.4` (line 30): the
//!   history keeps floor(n x 0.4) songs. batocera retries a random pick up to n-1 times and may still
//!   repeat; [`Shuffle::pick`] picks among the songs not in the history, so it never does.
//! * `playMusic` and `stopMusic` (418-476): fade in 1 s, fade out 0.5 s (or the manifest's
//!   `fade_in_ms` and `fade_out_ms`); a theme song repeats (`musicEnd_callback` 447-456); a folder's
//!   next song is a new random pick that fades in.
//! * `getMaxMusicVolume` (711-723): the curve 10^((v-100)/40), 0 silent ([`crate::gain`]).
//! * `setVideoPlaying` and `update` (697-763): ducking. batocera steps the volume per frame down to
//!   max/20; here a 300 ms linear ramp to `duck_to` (0.25 by default, the plan's value).
//!
//! From Playnite's design (no code): pause with a fade when the window is not active
//! (`FullscreenApplication.cs` 142-163) and close the output after 45 s with nothing playing
//! (`Audio.cs` 49, 330-335). From ES-DE and lutris-gamepad-ui (design): one slot plays at most once per
//! 50 ms.

use crate::backend::{Backend, Lost};
use crate::chain::{SoundSrc, Source, ThemeAudio, songs_in};
use crate::clip::Clip;
use crate::guard::guarded;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One slot plays at most once in this time.
pub const UI_THROTTLE: Duration = Duration::from_millis(50);
/// The output closes after this long with nothing audible.
pub const CLOSE_AFTER: Duration = Duration::from_secs(45);
/// The duck ramp.
pub const DUCK_RAMP: Duration = Duration::from_millis(300);
/// The control step while a fade or a ramp runs.
pub const TICK: Duration = Duration::from_millis(16);
/// How often a playing song is checked for its end.
pub const SONG_CHECK: Duration = Duration::from_millis(250);
/// After a device error, the next try comes this much later (silently). A source that does not play is
/// tried again after the same time.
pub const RETRY_OPEN: Duration = Duration::from_secs(60);
/// A music start that crashed is tried again by itself at most this many times in a row; a song that
/// crashes every time then waits for a command.
pub const CRASH_RETRIES: u8 = 3;
/// Crashes further apart than this are not in a row.
const CRASH_ROW: Duration = Duration::from_secs(600);
/// An output that died while it was open (PipeWire restarts) is opened again after this long, so the
/// server has come back by then; when it dies again within [`RETRY_OPEN`], after that time.
pub const REOPEN_LOST: Duration = Duration::from_secs(3);
/// How long the engine keeps where a slot's sound or a route's music is before it looks on the disk again.
pub const KEEP_LOOKUP: Duration = Duration::from_secs(5);
/// Default fades and duck level (spec 3.5, schema defaults).
pub const FADE_IN: Duration = Duration::from_millis(1000);
/// See [`FADE_IN`].
pub const FADE_OUT: Duration = Duration::from_millis(500);
/// See [`FADE_IN`].
pub const DUCK_TO: f32 = 0.25;
/// batocera `LAST_PLAYED_SIZE`: the history is this share of the folder.
pub const LAST_PLAYED_SIZE: f64 = 0.4;

/// What music the UI wants now.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicReq {
    /// The file or folder.
    pub source: Source,
    /// `[audio] fade_in_ms`.
    pub fade_in: Duration,
    /// `[audio] fade_out_ms`.
    pub fade_out: Duration,
    /// `[audio] duck_to`.
    pub duck_to: f32,
    /// A looped file goes on where it was left when it comes back (until the app ends).
    pub keep: bool,
    /// `[audio] crossfade`: it comes in while the piece before it goes out, both over `fade_in`, as long as that piece says so too.
    pub crossfade: bool,
}

impl MusicReq {
    /// With the default fades and duck level.
    pub fn new(source: Source) -> MusicReq {
        MusicReq {
            source,
            fade_in: FADE_IN,
            fade_out: FADE_OUT,
            duck_to: DUCK_TO,
            keep: false,
            crossfade: false,
        }
    }
}

/// A command from the UI thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    /// The theme in use: where its sounds and its music are.
    Theme(Box<ThemeAudio>),
    /// Play a UI slot of the theme at a gain (the caller applied its settings). The engine finds its sound.
    Ui {
        /// The slot.
        slot: String,
        /// 0 to 1.
        gain: f32,
    },
    /// [`Cmd::Ui`] for a notice over the game in front: it is heard there too, where the console is silent otherwise.
    Over {
        /// The slot.
        slot: String,
        /// 0 to 1.
        gain: f32,
    },
    /// Play the theme's music of this route (`None`: silence). The engine finds its source; the same route
    /// sent again makes it look for changes on the disk (see [`KEEP_LOOKUP`]).
    Route(Option<String>),
    /// Play this music, whatever the route says (tools and tests).
    Music(Option<MusicReq>),
    /// The music volume as a gain (see [`crate::gain`]).
    MusicGain(f32),
    /// The console window is (not) the active one.
    Active(bool),
    /// A game runs (or not). It halts the sounds only while the console is not the active window and
    /// the overlay is not open.
    Game(bool),
    /// The in-game overlay is open (or not): UI sounds pass while a game runs; the music stays halted.
    Overlay(bool),
    /// Duck the music (a video with sound plays) or bring it back.
    Duck(bool),
    /// The output died while it was open ([`Lost`] sends this, not the UI).
    Lost {
        /// Which open it was: a report about an output that is closed already counts for nothing.
        open: u64,
        /// What the output said.
        why: String,
    },
    /// End the engine thread.
    Quit,
}

/// Where the event lines go.
pub struct EventLog(Sink);
enum Sink {
    None,
    File(std::fs::File),
    Memory(Arc<Mutex<Vec<String>>>),
}

impl EventLog {
    /// Append to `path` (created if missing); no log without a path or when it cannot be opened.
    pub fn open(path: Option<&Path>) -> EventLog {
        let Some(p) = path else {
            return EventLog(Sink::None);
        };
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
        {
            Ok(f) => EventLog(Sink::File(f)),
            Err(e) => {
                tracing::warn!("audio: cannot open the event log {}: {e}", p.display());
                EventLog(Sink::None)
            }
        }
    }
    /// Lines kept in memory (tests).
    pub fn memory() -> (EventLog, Arc<Mutex<Vec<String>>>) {
        let v = Arc::new(Mutex::new(Vec::new()));
        (EventLog(Sink::Memory(v.clone())), v)
    }
    fn line(&mut self, s: String) {
        tracing::debug!("audio: {s}");
        match &mut self.0 {
            Sink::None => {}
            Sink::File(f) => {
                let _ = f.write_all(format!("{s}\n").as_bytes());
                let _ = f.flush();
            }
            Sink::Memory(v) => v.lock().unwrap().push(s),
        }
    }
}

/// A ramp of a factor between two times.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ramp {
    t0: Duration,
    dur: Duration,
    from: f32,
    to: f32,
    /// the power changes evenly, not the factor: two pieces that change places are as loud together as one of them
    even: bool,
}

impl Ramp {
    fn fixed(v: f32) -> Ramp {
        Ramp {
            t0: Duration::ZERO,
            dur: Duration::ZERO,
            from: v,
            to: v,
            even: false,
        }
    }
    fn new(now: Duration, dur: Duration, from: f32, to: f32) -> Ramp {
        Ramp {
            t0: now,
            dur,
            from,
            to,
            even: false,
        }
    }
    /// One half of a crossfade.
    fn even(now: Duration, dur: Duration, from: f32, to: f32) -> Ramp {
        Ramp {
            even: true,
            ..Ramp::new(now, dur, from, to)
        }
    }
    fn value(&self, now: Duration) -> f32 {
        if self.dur.is_zero() || now >= self.t0 + self.dur {
            return self.to;
        }
        let k = now.saturating_sub(self.t0).as_secs_f32() / self.dur.as_secs_f32();
        if self.even {
            let (a, b) = (self.from * self.from, self.to * self.to);
            return (a + (b - a) * k).max(0.0).sqrt();
        }
        self.from + (self.to - self.from) * k
    }
    fn done(&self, now: Duration) -> bool {
        now >= self.t0 + self.dur
    }
}

/// The shuffle with batocera's no-repeat history.
#[derive(Debug, Default)]
pub struct Shuffle {
    last: VecDeque<PathBuf>,
    rng: u64,
}

impl Shuffle {
    /// A shuffle with its own seed.
    pub fn new(seed: u64) -> Shuffle {
        Shuffle {
            last: VecDeque::new(),
            rng: seed | 1,
        }
    }
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    /// batocera `addLastPlayed`: keep floor(total x 0.4) songs, newest first.
    fn add_last_played(&mut self, song: &Path, total: usize) {
        let size = (total as f64 * LAST_PLAYED_SIZE).floor() as usize;
        if size < 1 {
            return;
        }
        while self.last.len() > size {
            self.last.pop_back();
        }
        self.last.push_front(song.to_path_buf());
    }
    /// A random song of `songs` that is not in the history (any song when all are).
    pub fn pick(&mut self, songs: &[PathBuf]) -> Option<PathBuf> {
        if songs.is_empty() {
            return None;
        }
        let fresh: Vec<&PathBuf> = songs.iter().filter(|s| !self.last.contains(s)).collect();
        let pool: Vec<&PathBuf> = if fresh.is_empty() {
            songs.iter().collect()
        } else {
            fresh
        };
        let i = (self.next() % pool.len() as u64) as usize;
        let song = pool[i].clone();
        self.add_last_played(&song, songs.len());
        Some(song)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Playing,
    ToPause,
    ToStop,
    ToSwitch,
    Paused,
}

struct Cur {
    req: MusicReq,
    song: PathBuf,
    phase: Phase,
    fade: Ramp,
    /// the song is loaded in the backend (false after the output closed while paused)
    in_backend: bool,
    /// where to go on from when it is loaded again
    resume_at: Duration,
}

enum Target {
    /// a game runs: stop now
    Halt,
    /// the window is not active: fade out and pause
    Pause,
    /// no music for this route (or music off): fade out and stop
    Quiet,
    Play(MusicReq),
}

/// See the module docs.
pub struct Engine<B: Backend> {
    b: B,
    log: EventLog,
    /// the thread's own channel: how an open output reports its end
    lost_tx: Option<Sender<Cmd>>,
    open: bool,
    /// how often the output was opened (the number its [`Lost`] carries)
    opens: u64,
    /// the output is not opened before this time
    open_after: Option<Duration>,
    /// when the output last went away under us
    set_back: Option<Duration>,
    /// the time of the last update
    updated: Duration,
    reported: bool,
    last_audible: Duration,
    ui_until: Duration,
    last_ui: HashMap<String, Duration>,
    theme: ThemeAudio,
    /// where the theme's slots and routes have their sound, and when that was looked up
    sounds: Looked<SoundSrc>,
    music: Looked<Source>,
    clips: HashMap<SoundSrc, Arc<Clip>>,
    bad_clips: HashSet<SoundSrc>,
    active: bool,
    game: bool,
    /// the in-game overlay is open: its sounds are played here
    ui_pass: bool,
    want: Option<MusicReq>,
    /// a source that has nothing to play, and when that was found
    failed_source: Option<(Source, Duration)>,
    /// `failed_source` came from a crash ([`Engine::turn`] started over): its start is tried again
    /// after [`RETRY_OPEN`] without a command. A source with no songs or a broken file waits for one.
    retry_failed: bool,
    /// the last music crash: its source, when, and how many came in a row for it (each within
    /// [`CRASH_ROW`] of the last), for [`CRASH_RETRIES`]. Kept apart from `failed_source`, which a
    /// good start clears, so a song that crashes while it plays is counted too.
    crashes: Option<(Source, Duration, u8)>,
    /// songs the log already named as not playing
    bad_songs: HashSet<PathBuf>,
    /// the last start was cut by a source change (its next start logs `change`)
    switching: bool,
    cur: Option<Cur>,
    /// the piece before `cur`, which goes out while `cur` comes in, and the gain it was sent last
    beside: Option<Cur>,
    beside_sent: f32,
    /// where files that keep their place were left
    left: HashMap<PathBuf, Duration>,
    volume: f32,
    sent: f32,
    duck: Ramp,
    ducked: bool,
    shuffle: Shuffle,
}

/// What was found on the disk for a name, and when.
type Looked<T> = HashMap<String, (Duration, Option<T>)>;

/// The kept answer, or a new look.
fn looked<T: Clone>(
    kept: &mut Looked<T>,
    name: &str,
    now: Duration,
    look: impl FnOnce() -> Option<T>,
) -> Option<T> {
    if let Some((at, found)) = kept.get(name)
        && now < *at + KEEP_LOOKUP
    {
        return found.clone();
    }
    let found = look();
    kept.insert(name.to_string(), (now, found.clone()));
    found
}

fn src_text(s: &Source) -> String {
    s.path().display().to_string()
}

impl<B: Backend> Engine<B> {
    /// An engine on `b`; nothing is opened until the first sound.
    pub fn new(b: B, log: EventLog) -> Engine<B> {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Engine {
            b,
            log,
            lost_tx: None,
            open: false,
            opens: 0,
            open_after: None,
            set_back: None,
            updated: Duration::ZERO,
            reported: false,
            last_audible: Duration::ZERO,
            ui_until: Duration::ZERO,
            last_ui: HashMap::new(),
            theme: ThemeAudio::default(),
            sounds: HashMap::new(),
            music: HashMap::new(),
            clips: HashMap::new(),
            bad_clips: HashSet::new(),
            active: true,
            game: false,
            ui_pass: false,
            want: None,
            failed_source: None,
            retry_failed: false,
            crashes: None,
            bad_songs: HashSet::new(),
            switching: false,
            cur: None,
            beside: None,
            beside_sent: -1.0,
            left: HashMap::new(),
            volume: 1.0,
            sent: -1.0,
            duck: Ramp::fixed(1.0),
            ducked: false,
            shuffle: Shuffle::new(seed),
        }
    }

    /// Where an open output reports its end: the channel this engine's commands come from.
    pub fn report_lost_to(&mut self, tx: Sender<Cmd>) {
        self.lost_tx = Some(tx);
    }

    /// The backend (tests read the fake's state through it).
    pub fn backend(&self) -> &B {
        &self.b
    }

    /// Is the output open?
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The music gain sent to the backend last (volume x fade x duck), or `None` with no song.
    pub fn music_gain(&self) -> Option<f32> {
        self.cur
            .as_ref()
            .filter(|c| c.in_backend)
            .map(|_| self.sent)
    }

    /// The duck factor now (1 when not ducked).
    pub fn duck_factor(&self, now: Duration) -> f32 {
        self.duck.value(now)
    }

    /// One turn of the engine thread: a command, or the time for an update. A panic inside (a backend, a
    /// decoder) is caught and said once in the log; the output and the song are dropped and sound goes on
    /// from a clean start: at once the first time, after [`RETRY_OPEN`] when it happens again within it.
    pub fn turn(&mut self, c: Option<Cmd>, now: Duration) {
        let r = guarded(|| match c {
            Some(c) => self.handle(c, now),
            None => self.update(now),
        });
        if let Err(why) = r {
            self.start_over(&why, now);
        }
    }

    fn start_over(&mut self, why: &str, now: Duration) {
        tracing::warn!("audio: the sound engine starts over ({why})");
        self.log.line(format!("error started over: {why}"));
        // the song that played or was to play is the likely cause: leave it alone for a while
        let source = match (self.cur.take(), &self.want) {
            (Some(c), _) => Some(c.req.source),
            (None, Some(r)) => Some(r.source.clone()),
            (None, None) => None,
        };
        // a crash with no music (a UI sound) leaves the music's count alone
        self.retry_failed = false;
        if let Some(s) = &source {
            let n = match &self.crashes {
                Some((f, at, n)) if f == s && now < *at + CRASH_ROW => n.saturating_add(1),
                _ => 1,
            };
            self.crashes = Some((s.clone(), now, n));
            self.retry_failed = n <= CRASH_RETRIES;
        }
        self.failed_source = source.map(|s| (s, now));
        self.switching = false;
        self.beside = None;
        self.sent = -1.0;
        let _ = guarded(|| self.b.close());
        self.open = false;
        self.set_back(now, Duration::ZERO);
    }

    /// The output went away under us: it is not opened again for `first`, and for [`RETRY_OPEN`] when that
    /// happened within the last [`RETRY_OPEN`] too.
    fn set_back(&mut self, now: Duration, first: Duration) {
        let again = self.set_back.is_some_and(|t| now < t + RETRY_OPEN);
        self.set_back = Some(now);
        self.open_after = Some(now + if again { RETRY_OPEN } else { first });
    }

    /// Apply a command, then [`Engine::update`].
    pub fn handle(&mut self, c: Cmd, now: Duration) {
        match c {
            Cmd::Theme(t) => {
                self.theme = *t;
                self.sounds.clear();
                self.music.clear();
            }
            Cmd::Ui { slot, gain } if self.halted() && !self.ui_pass => {
                tracing::trace!("audio: no {slot} ({gain}) while a game is in front");
            }
            Cmd::Ui { slot, gain } | Cmd::Over { slot, gain } => self.ui(slot, gain, now),
            Cmd::Route(r) => {
                let req = r.and_then(|r| self.music_of(&r, now));
                self.want_music(req);
            }
            Cmd::Music(r) => self.want_music(r),
            Cmd::MusicGain(g) => self.volume = g.clamp(0.0, 1.0),
            Cmd::Active(a) => self.active = a,
            Cmd::Game(g) => self.game = g,
            Cmd::Overlay(o) => self.ui_pass = o,
            Cmd::Duck(on) => {
                if on != self.ducked {
                    self.ducked = on;
                    let to = if on {
                        self.cur
                            .as_ref()
                            .map(|c| c.req.duck_to)
                            .or(self.want.as_ref().map(|r| r.duck_to))
                            .unwrap_or(DUCK_TO)
                            .clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    self.duck = Ramp::new(now, DUCK_RAMP, self.duck.value(now), to);
                }
            }
            Cmd::Lost { open, why } => self.lost(open, &why, now),
            Cmd::Quit => {}
        }
        self.update(now);
    }

    /// The output died while it was open: nothing it was given is heard any more. It is closed, the song
    /// keeps its place, and the output is opened again a little later: by the music, or at a sound.
    fn lost(&mut self, open: u64, why: &str, now: Duration) {
        if !self.open || open != self.opens {
            return;
        }
        tracing::warn!("audio: the sound output is gone ({why}); it is opened again");
        self.log.line(format!("error output lost: {why}"));
        self.close_output();
        self.set_back(now, REOPEN_LOST);
    }

    /// Close the output; a song in it keeps its place.
    fn close_output(&mut self) {
        if let Some(c) = &mut self.cur
            && c.in_backend
        {
            c.resume_at = self.b.music_pos();
            c.in_backend = false;
        }
        self.beside = None;
        self.open = false;
        self.b.close();
    }

    fn ensure_open(&mut self, now: Duration) -> bool {
        if self.open {
            return true;
        }
        if self.open_after.is_some_and(|t| now < t) {
            return false;
        }
        self.opens += 1;
        let lost = Lost::new(self.lost_tx.clone(), self.opens);
        match guarded(|| self.b.open(lost)).and_then(|r| r) {
            Ok(()) => {
                self.open = true;
                self.open_after = None;
                self.reported = false; // a later failure is said again
                self.last_audible = now;
                true
            }
            Err(e) => {
                self.open_after = Some(now + RETRY_OPEN);
                if !self.reported {
                    self.reported = true;
                    tracing::warn!("audio: no output device ({e}): UI sounds and music are silent");
                    self.log.line(format!("error no output device: {e}"));
                }
                false
            }
        }
    }

    fn want_music(&mut self, r: Option<MusicReq>) {
        if r.as_ref().map(|r| &r.source) != self.want.as_ref().map(|r| &r.source) {
            self.failed_source = None;
        }
        self.want = r;
    }

    /// The theme's music of a route.
    fn music_of(&mut self, route: &str, now: Duration) -> Option<MusicReq> {
        let t = &self.theme;
        let source = looked(&mut self.music, route, now, || t.music.resolve(route))?;
        Some(MusicReq {
            source,
            fade_in: t.fade_in.unwrap_or(FADE_IN),
            fade_out: t.fade_out.unwrap_or(FADE_OUT),
            duck_to: t.duck_to.unwrap_or(DUCK_TO),
            keep: false,
            crossfade: t.crossfade,
        })
    }

    fn ui(&mut self, slot: String, gain: f32, now: Duration) {
        if gain <= 0.0 {
            return;
        }
        if let Some(t) = self.last_ui.get(&slot)
            && now.saturating_sub(*t) < UI_THROTTLE
        {
            return;
        }
        self.last_ui.insert(slot.clone(), now);
        let t = &self.theme;
        let Some(src) = looked(&mut self.sounds, &slot, now, || t.sounds.resolve(&slot)) else {
            return;
        };
        if !self.ensure_open(now) {
            return;
        }
        let clip = match self.clips.get(&src) {
            Some(c) => c.clone(),
            None => match Clip::load(&src) {
                Ok(c) => {
                    let c = Arc::new(c);
                    self.clips.insert(src.clone(), c.clone());
                    c
                }
                Err(e) => {
                    if self.bad_clips.insert(src.clone()) {
                        tracing::warn!("audio: the sound for {slot} does not play: {e}");
                        self.log
                            .line(format!("error the sound for {slot} does not play: {e}"));
                    }
                    return;
                }
            },
        };
        if self.b.play_ui(&clip, gain.min(1.0)) {
            self.log.line(format!("ui {slot}"));
            self.ui_until = self.ui_until.max(now + clip.duration());
        }
    }

    /// A game runs and the console is not in front: nothing of the console is heard.
    fn halted(&self) -> bool {
        self.game && !self.active
    }

    fn target(&self) -> Target {
        if self.halted() {
            Target::Halt
        } else if !self.active {
            Target::Pause
        } else {
            match &self.want {
                Some(r) => Target::Play(r.clone()),
                None => Target::Quiet,
            }
        }
    }

    /// Run fades, gates, song ends and the output's close up to `now`.
    pub fn update(&mut self, now: Duration) {
        self.updated = now;
        let playing = |c: &Cur| c.in_backend && c.phase != Phase::Paused;
        if self.beside.is_some() || self.cur.as_ref().is_some_and(playing) {
            self.b.music_tick();
        }
        for _ in 0..6 {
            if !self.step(now) {
                break;
            }
        }
        self.apply_gain(now);
        self.check_close(now);
    }

    /// A file that keeps its place is about to end.
    fn leave(&mut self) {
        if let Some(c) = &self.cur
            && c.req.keep
            && matches!(c.req.source, Source::File(_))
        {
            let at = if c.in_backend {
                self.b.music_pos()
            } else {
                c.resume_at
            };
            self.left.insert(c.song.clone(), at);
        }
    }

    fn stop_now(&mut self) {
        self.leave();
        if let Some(c) = self.cur.take() {
            if c.in_backend {
                self.b.music_stop();
            }
            self.log
                .line(format!("music stop {}", src_text(&c.req.source)));
        }
    }

    /// One transition; true when something changed.
    fn step(&mut self, now: Duration) -> bool {
        // 1. a fade that ended, a song that ended
        if let Some(c) = &mut self.cur {
            let done = c.fade.done(now);
            match c.phase {
                Phase::ToPause if done => {
                    if c.in_backend {
                        // the fade's last step: pause at silence, not at the step before it
                        self.b.music_gain(0.0);
                        self.sent = 0.0;
                        self.b.music_pause();
                    }
                    c.phase = Phase::Paused;
                    let s = src_text(&c.req.source);
                    self.log.line(format!("music pause {s}"));
                    return true;
                }
                Phase::ToStop if done => {
                    self.stop_now();
                    return true;
                }
                Phase::ToSwitch if done => {
                    self.leave();
                    let c = self.cur.take().unwrap();
                    if c.in_backend {
                        self.b.music_stop();
                    }
                    self.switching = true;
                    return true;
                }
                Phase::Playing if c.in_backend && self.b.music_finished() => {
                    self.next_song(now);
                    return true;
                }
                _ => {}
            }
        }
        // 2. what the gates and the route want
        let target = self.target();
        if matches!(target, Target::Halt) {
            self.drop_beside();
            if self.cur.is_some() {
                self.stop_now();
                return true;
            }
            self.switching = false;
            return false;
        }
        if let Target::Play(r) = &target
            && self.may_cross(r)
        {
            let r = r.clone();
            return self.cross(r, now);
        }
        let Some(c) = &mut self.cur else {
            return match target {
                Target::Play(r) => self.start(r, now),
                _ => {
                    self.switching = false;
                    false
                }
            };
        };
        let v = c.fade.value(now);
        match target {
            Target::Halt => unreachable!(),
            Target::Play(r) => {
                let same = c.req.source == r.source;
                match c.phase {
                    Phase::Paused if same => {
                        c.req = r;
                        self.resume(now)
                    }
                    Phase::Paused => {
                        self.leave();
                        let c = self.cur.take().unwrap();
                        if c.in_backend {
                            self.b.music_stop();
                        }
                        self.switching = true;
                        true
                    }
                    Phase::Playing if same => {
                        c.req = r;
                        false
                    }
                    Phase::Playing => {
                        c.fade = Ramp::new(now, c.req.fade_out, v, 0.0);
                        c.phase = Phase::ToSwitch;
                        true
                    }
                    Phase::ToPause | Phase::ToStop | Phase::ToSwitch if same => {
                        c.fade = Ramp::new(now, r.fade_in, v, 1.0);
                        c.req = r;
                        c.phase = Phase::Playing;
                        true
                    }
                    Phase::ToPause | Phase::ToStop => {
                        c.phase = Phase::ToSwitch;
                        true
                    }
                    Phase::ToSwitch => false,
                }
            }
            Target::Pause => match c.phase {
                Phase::Playing => {
                    c.fade = Ramp::new(now, c.req.fade_out, v, 0.0);
                    c.phase = Phase::ToPause;
                    true
                }
                Phase::ToSwitch => {
                    c.phase = Phase::ToPause;
                    true
                }
                Phase::ToStop | Phase::ToPause | Phase::Paused => false,
            },
            Target::Quiet => match c.phase {
                Phase::Paused => {
                    self.stop_now();
                    true
                }
                Phase::Playing => {
                    c.fade = Ramp::new(now, c.req.fade_out, v, 0.0);
                    c.phase = Phase::ToStop;
                    true
                }
                Phase::ToPause | Phase::ToSwitch => {
                    c.phase = Phase::ToStop;
                    true
                }
                Phase::ToStop => false,
            },
        }
    }

    /// `r` may come in while the piece that plays goes out: both say so, and nothing else goes out beside them, or `r` itself does.
    /// Else they come one after the other, so that no piece is ever cut off.
    fn may_cross(&self, r: &MusicReq) -> bool {
        let Some(c) = &self.cur else { return false };
        r.crossfade
            && c.req.crossfade
            && c.in_backend
            && c.phase == Phase::Playing
            && c.req.source != r.source
            && (self.beside.as_ref()).is_none_or(|b| b.req.source == r.source)
    }

    /// The piece that plays goes out beside the next one, which [`Engine::start`] brings, or which was on its own way out and comes
    /// back.
    fn cross(&mut self, r: MusicReq, now: Duration) -> bool {
        self.leave();
        let Some(mut c) = self.cur.take() else {
            return false;
        };
        c.fade = Ramp::even(now, r.fade_in, c.fade.value(now), 0.0);
        let back = self.beside.replace(c);
        self.b.music_aside();
        std::mem::swap(&mut self.sent, &mut self.beside_sent);
        match back {
            Some(c) => self.come_back(c, r, now),
            None => self.switching = true,
        }
        true
    }

    /// `c` was on its way out, and it is what is wanted again: it is in front in the output.
    fn come_back(&mut self, mut c: Cur, r: MusicReq, now: Duration) {
        c.fade = Ramp::even(now, r.fade_in, c.fade.value(now), 1.0);
        c.req = r;
        self.switching = false;
        self.say_music("change", &c.req.source);
        self.cur = Some(c);
    }

    /// `music start|change <source>`, and over which other piece it comes in.
    fn say_music(&mut self, verb: &str, source: &Source) {
        let over = match &self.beside {
            Some(b) => format!(" over {}", src_text(&b.req.source)),
            None => String::new(),
        };
        let line = format!("music {verb} {}{over}", src_text(source));
        self.log.line(line);
    }

    /// The piece beside the present one is not heard any more.
    fn drop_beside(&mut self) {
        if self.beside.take().is_some() {
            self.b.beside_stop();
        }
    }

    fn songs_of(src: &Source) -> Vec<PathBuf> {
        match src {
            Source::File(p) => vec![p.clone()],
            Source::Folder(d) => songs_in(d),
        }
    }

    /// Load `pool`'s next song into the backend (a file: itself, looped; a folder: a shuffled pick),
    /// dropping songs that do not play. The song, or `None` when none plays.
    fn play_one(&mut self, src: &Source, mut pool: Vec<PathBuf>, at: Duration) -> Option<PathBuf> {
        let looped = matches!(src, Source::File(_));
        while !pool.is_empty() {
            let song = if looped {
                pool[0].clone()
            } else {
                self.shuffle.pick(&pool)?
            };
            self.b.music_gain(0.0);
            self.sent = 0.0;
            match self.b.music_play(&song, looped, at) {
                Ok(()) => return Some(song),
                Err(e) => {
                    if self.bad_songs.insert(song.clone()) {
                        let what = format!("{} does not play: {e}", song.display());
                        tracing::warn!("audio: {what}");
                        self.log.line(format!("error {what}"));
                    }
                    pool.retain(|s| s != &song);
                }
            }
        }
        None
    }

    fn start(&mut self, r: MusicReq, now: Duration) -> bool {
        if let Some(c) = (self.beside).take_if(|b| b.req.source == r.source) {
            self.b.music_aside();
            std::mem::swap(&mut self.sent, &mut self.beside_sent);
            self.come_back(c, r, now);
            return true;
        }
        if let Some((s, at)) = &self.failed_source
            && *s == r.source
            && now < *at + RETRY_OPEN
        {
            return false;
        }
        self.retry_failed = false;
        let songs = Self::songs_of(&r.source);
        if songs.is_empty() {
            self.failed_source = Some((r.source.clone(), now));
            return false;
        }
        if !self.ensure_open(now) {
            return false;
        }
        let at = match (&r.source, r.keep) {
            (Source::File(p), true) => self.left.get(p).copied().unwrap_or_default(),
            _ => Duration::ZERO,
        };
        let Some(song) = self.play_one(&r.source, songs, at) else {
            self.failed_source = Some((r.source.clone(), now));
            return false;
        };
        self.failed_source = None;
        let verb = if std::mem::take(&mut self.switching) {
            "change"
        } else {
            "start"
        };
        self.say_music(verb, &r.source);
        let fade = Ramp::new(now, r.fade_in, 0.0, 1.0);
        self.cur = Some(Cur {
            fade: Ramp {
                even: self.beside.is_some(),
                ..fade
            },
            req: r,
            song,
            phase: Phase::Playing,
            in_backend: true,
            resume_at: Duration::ZERO,
        });
        true
    }

    fn resume(&mut self, now: Duration) -> bool {
        let Some(c) = &self.cur else { return false };
        let (in_backend, song, at, src) = (
            c.in_backend,
            c.song.clone(),
            c.resume_at,
            c.req.source.clone(),
        );
        if in_backend {
            self.b.music_resume();
        } else {
            if !self.ensure_open(now) {
                return false;
            }
            if self.play_one(&src, vec![song], at).is_none() {
                self.stop_now();
                return true;
            }
        }
        let c = self.cur.as_mut().unwrap();
        c.in_backend = true;
        c.fade = Ramp::new(now, c.req.fade_in, 0.0, 1.0);
        c.phase = Phase::Playing;
        self.log.line(format!("music resume {}", src_text(&src)));
        true
    }

    fn next_song(&mut self, now: Duration) {
        let Some(c) = &self.cur else { return };
        let src = c.req.source.clone();
        let songs = Self::songs_of(&src);
        match self.play_one(&src, songs, Duration::ZERO) {
            Some(song) => {
                let c = self.cur.as_mut().unwrap();
                c.song = song;
                if matches!(src, Source::Folder(_)) {
                    // batocera fades every song in (Mix_FadeInMusic, 1 s)
                    c.fade = Ramp::new(now, c.req.fade_in, 0.0, 1.0);
                }
            }
            None => {
                self.failed_source = Some((src, now));
                self.stop_now();
            }
        }
    }

    fn apply_gain(&mut self, now: Duration) {
        if let Some(c) = &self.beside {
            let g = self.volume * c.fade.value(now) * self.duck.value(now);
            if c.fade.done(now) {
                self.drop_beside();
            } else if (g - self.beside_sent).abs() > 1e-5 {
                self.b.beside_gain(g);
                self.beside_sent = g;
            }
        }
        let Some(c) = &self.cur else { return };
        let g = self.volume * c.fade.value(now) * self.duck.value(now);
        if !c.in_backend && c.phase == Phase::Playing && g > 0.0 {
            // the output closed while the song played unheard (ducked to 0, a volume of 0): it can
            // be heard again, so load it again from where it was
            if !self.reload(now) {
                return;
            }
        }
        let Some(c) = &self.cur else { return };
        if !c.in_backend || c.phase == Phase::Paused {
            return;
        }
        if (g - self.sent).abs() > 1e-5 {
            self.b.music_gain(g);
            self.sent = g;
        }
    }

    /// Load the current song again after the output closed under it; false when it cannot play now.
    fn reload(&mut self, now: Duration) -> bool {
        let Some(c) = &self.cur else { return false };
        let (song, at, src) = (c.song.clone(), c.resume_at, c.req.source.clone());
        if !self.ensure_open(now) {
            return false;
        }
        if self.play_one(&src, vec![song], at).is_none() {
            self.stop_now();
            return false;
        }
        if let Some(c) = &mut self.cur {
            c.in_backend = true;
        }
        true
    }

    fn audible(&self) -> bool {
        let front = |c: &Cur| c.in_backend && c.phase != Phase::Paused && self.sent > 0.0;
        self.beside.is_some() || self.cur.as_ref().is_some_and(front)
    }

    fn check_close(&mut self, now: Duration) {
        if self.audible() {
            self.last_audible = now;
            return;
        }
        let quiet_from = self.last_audible.max(self.ui_until);
        if self.open && now >= quiet_from + CLOSE_AFTER {
            self.close_output();
            tracing::debug!(
                "audio: output closed after {} s of silence",
                CLOSE_AFTER.as_secs()
            );
        }
    }

    /// When the engine needs to run again without a command (`None`: only on a command).
    pub fn next_wake(&self, now: Duration) -> Option<Duration> {
        let mut w: Option<Duration> = None;
        let mut at = |d: Duration| w = Some(w.map_or(d, |x: Duration| x.min(d)));
        if let Some(c) = &self.cur {
            if c.phase != Phase::Paused && (!c.fade.done(now) || c.phase != Phase::Playing) {
                at(TICK);
            } else if c.phase == Phase::Playing && c.in_backend {
                at(SONG_CHECK);
            }
        }
        if !self.duck.done(now) || self.beside.is_some() {
            at(TICK);
        }
        if self.open {
            if self.audible() {
                // the close deadline is counted from the end of the sound
            } else {
                let quiet_from = self.last_audible.max(self.ui_until);
                at((quiet_from + CLOSE_AFTER).saturating_sub(now));
            }
        }
        // music waits for the time the output may be opened again (once that time was there, the last
        // update has tried it or had a reason not to)
        if !self.open
            && self.want.is_some()
            && self.active
            && let Some(t) = self.open_after
            && t > self.updated
        {
            at(t.saturating_sub(now));
        }
        // a start that crashed is tried again after RETRY_OPEN, without waiting for a command
        if self.retry_failed
            && self.cur.is_none()
            && self.active
            && let (Some(r), Some((s, failed))) = (&self.want, &self.failed_source)
            && *s == r.source
            && *failed + RETRY_OPEN > self.updated
        {
            at((*failed + RETRY_OPEN).saturating_sub(now));
        }
        w
    }

    /// Stop the music and close the output (the thread ends).
    pub fn shutdown(&mut self) {
        self.drop_beside();
        if let Some(c) = self.cur.take()
            && c.in_backend
        {
            self.b.music_stop();
        }
        if self.open {
            self.b.close();
            self.open = false;
        }
    }
}
