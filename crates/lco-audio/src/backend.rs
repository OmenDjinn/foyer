//! The output behind the engine: the real one (rodio on cpal) and a fake that opens nothing.

use crate::clip::Clip;
use crate::engine::Cmd;
use crate::guard::guarded;
use crate::song::Song;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How an open output tells the engine that it is dead: PipeWire restarts, the device goes away. It is
/// used from the output's own thread, so it only sends a command; one open reports once.
#[derive(Debug, Clone)]
pub struct Lost {
    tx: Option<Sender<Cmd>>,
    open: u64,
    said: Arc<AtomicBool>,
}

impl Lost {
    /// For the engine's `open`th open; `tx` is its own command channel.
    pub fn new(tx: Option<Sender<Cmd>>, open: u64) -> Lost {
        Lost {
            tx,
            open,
            said: Default::default(),
        }
    }
    /// The output is dead.
    pub fn report(&self, why: &str) {
        if !self.said.swap(true, Ordering::SeqCst)
            && let Some(tx) = &self.tx
        {
            let _ = tx.send(Cmd::Lost {
                open: self.open,
                why: why.to_string(),
            });
        }
    }
}

/// What the engine asks of an output. Every call runs on the engine thread.
pub trait Backend: Send {
    /// Open the output stream (the device). An error means silence; the engine logs it once. An output
    /// that dies later says so through `lost`; the engine then closes it and opens it again.
    fn open(&mut self, lost: Lost) -> Result<(), String>;
    /// Close the stream and drop everything that plays.
    fn close(&mut self);
    /// Play a UI sound once, at `gain`, mixed over whatever plays; false when the output takes no more.
    fn play_ui(&mut self, clip: &Arc<Clip>, gain: f32) -> bool;
    /// Play a song from `at` (looped: it restarts at its end without a gap), replacing the last one.
    fn music_play(&mut self, song: &Path, looped: bool, at: Duration) -> Result<(), String>;
    /// The song's gain (volume x fade x duck).
    fn music_gain(&mut self, g: f32);
    /// Pause the song (it keeps its place).
    fn music_pause(&mut self);
    /// Go on from the pause.
    fn music_resume(&mut self);
    /// Stop and drop the song.
    fn music_stop(&mut self);
    /// The song and the one beside it change places (either may be none): it plays on there, beside the next one, until
    /// [`Backend::beside_stop`].
    fn music_aside(&mut self);
    /// The gain of the song beside.
    fn beside_gain(&mut self, g: f32);
    /// Stop and drop the song beside.
    fn beside_stop(&mut self);
    /// Keep a looped song going, and the one beside it (the next pass is decoded here, on the engine thread). The engine calls it
    /// at every update while a song plays, at least every [`crate::engine::SONG_CHECK`].
    fn music_tick(&mut self) {}
    /// Where the song is.
    fn music_pos(&self) -> Duration;
    /// The song reached its end (a looped one only when its file does not play any more).
    fn music_finished(&self) -> bool;
}

impl Backend for Box<dyn Backend> {
    fn open(&mut self, lost: Lost) -> Result<(), String> {
        (**self).open(lost)
    }
    fn close(&mut self) {
        (**self).close()
    }
    fn play_ui(&mut self, clip: &Arc<Clip>, gain: f32) -> bool {
        (**self).play_ui(clip, gain)
    }
    fn music_play(&mut self, song: &Path, looped: bool, at: Duration) -> Result<(), String> {
        (**self).music_play(song, looped, at)
    }
    fn music_gain(&mut self, g: f32) {
        (**self).music_gain(g)
    }
    fn music_pause(&mut self) {
        (**self).music_pause()
    }
    fn music_resume(&mut self) {
        (**self).music_resume()
    }
    fn music_stop(&mut self) {
        (**self).music_stop()
    }
    fn music_aside(&mut self) {
        (**self).music_aside()
    }
    fn beside_gain(&mut self, g: f32) {
        (**self).beside_gain(g)
    }
    fn beside_stop(&mut self) {
        (**self).beside_stop()
    }
    fn music_tick(&mut self) {
        (**self).music_tick()
    }
    fn music_pos(&self) -> Duration {
        (**self).music_pos()
    }
    fn music_finished(&self) -> bool {
        (**self).music_finished()
    }
}

// ---- clocks ----------------------------------------------------------------------------------

/// Time for the fake output (the real one has its own).
pub trait Clock: Send + Sync {
    /// Time since an arbitrary start.
    fn now(&self) -> Duration;
}

/// The real time.
pub struct WallClock(Instant);
impl WallClock {
    /// Starts now.
    pub fn new() -> WallClock {
        WallClock(Instant::now())
    }
}
impl Default for WallClock {
    fn default() -> Self {
        Self::new()
    }
}
impl Clock for WallClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

/// A clock that moves only when told (tests).
#[derive(Default)]
pub struct FakeClock(AtomicU64);
impl FakeClock {
    /// At 0.
    pub fn new() -> Arc<FakeClock> {
        Arc::new(FakeClock(AtomicU64::new(0)))
    }
    /// Move by `d`.
    pub fn advance(&self, d: Duration) {
        self.0.fetch_add(d.as_micros() as u64, Ordering::SeqCst);
    }
    /// Set to `t`.
    pub fn set(&self, t: Duration) {
        self.0.store(t.as_micros() as u64, Ordering::SeqCst);
    }
}
impl Clock for FakeClock {
    fn now(&self) -> Duration {
        Duration::from_micros(self.0.load(Ordering::SeqCst))
    }
}

// ---- the fake --------------------------------------------------------------------------------

/// Everything the fake output was asked, for tests.
#[derive(Debug, Clone, Default)]
pub struct FakeState {
    /// The stream is open now.
    pub open: bool,
    /// Open calls that succeeded.
    pub opens: u32,
    /// Open calls in all (also failed ones).
    pub open_calls: u32,
    /// Close calls.
    pub closes: u32,
    /// Each call, in order: `open`, `close`, `ui <len>`, `play <file> looped|once at <ms>`, `pause`,
    /// `resume`, `stop`, `aside`, `beside stop`.
    pub ops: Vec<String>,
    /// The gain of the song now.
    pub gain: f32,
    /// Every gain set, with the clock's time.
    pub gains: Vec<(Duration, f32)>,
    /// The song now.
    pub song: Option<PathBuf>,
    /// The song beside it, and every gain set for one there.
    pub beside: Option<PathBuf>,
    /// See [`FakeState::beside`].
    pub beside_gains: Vec<(Duration, f32)>,
    /// Paused now.
    pub paused: bool,
    /// UI sounds played (their length in ms).
    pub ui: Vec<u128>,
    /// `music_tick` calls.
    pub ticks: u32,
    /// `music_play` calls in all (also failed ones).
    pub play_calls: u32,
    /// Open calls fail with this from now on (a device that is not there).
    pub fail_open: Option<String>,
    /// What the last open call was given: a test reports a dead output through it.
    pub lost: Option<Lost>,
    /// UI sounds are refused from now on (an output that takes no more).
    pub full: bool,
}

/// A song of the fake output: its length (None: unknown), looped, time played before the last resume, last resume.
#[derive(Default)]
struct Track {
    len: Option<Duration>,
    looped: bool,
    played: Duration,
    since: Option<Duration>,
}

/// An output that opens no device: it records what it is asked and plays a song for its probed
/// length on the clock (so a folder advances and a file loops as with the real one).
pub struct FakeBackend {
    clock: Arc<dyn Clock>,
    state: Arc<Mutex<FakeState>>,
    song: Track,
    beside: Track,
    /// song lengths a test sets instead of probing
    lengths: Arc<Mutex<std::collections::HashMap<PathBuf, Duration>>>,
}

impl FakeBackend {
    /// A fake on `clock`.
    pub fn new(clock: Arc<dyn Clock>) -> FakeBackend {
        FakeBackend {
            clock,
            state: Default::default(),
            song: Track::default(),
            beside: Track::default(),
            lengths: Default::default(),
        }
    }
    /// A fake whose device never opens (what a missing device does).
    pub fn failing(clock: Arc<dyn Clock>, why: &str) -> FakeBackend {
        let f = FakeBackend::new(clock);
        f.state.lock().unwrap().fail_open = Some(why.to_string());
        f
    }
    /// What it was asked (shared: read it while the engine runs).
    pub fn state(&self) -> Arc<Mutex<FakeState>> {
        self.state.clone()
    }
    /// Song lengths to use instead of probing the files.
    pub fn lengths(&self) -> Arc<Mutex<std::collections::HashMap<PathBuf, Duration>>> {
        self.lengths.clone()
    }
}

impl Backend for FakeBackend {
    fn open(&mut self, lost: Lost) -> Result<(), String> {
        let mut s = self.state.lock().unwrap();
        s.open_calls += 1;
        s.lost = Some(lost);
        if let Some(e) = &s.fail_open {
            return Err(e.clone());
        }
        s.open = true;
        s.opens += 1;
        s.ops.push("open".into());
        Ok(())
    }
    fn close(&mut self) {
        let mut s = self.state.lock().unwrap();
        s.open = false;
        s.closes += 1;
        s.song = None;
        s.beside = None;
        s.paused = false;
        s.ops.push("close".into());
        self.song.since = None;
        self.beside = Track::default();
    }
    fn play_ui(&mut self, clip: &Arc<Clip>, _gain: f32) -> bool {
        let mut s = self.state.lock().unwrap();
        if s.full {
            return false;
        }
        s.ui.push(clip.duration().as_millis());
        s.ops.push(format!("ui {}", clip.duration().as_millis()));
        true
    }
    fn music_play(&mut self, song: &Path, looped: bool, at: Duration) -> Result<(), String> {
        self.state.lock().unwrap().play_calls += 1;
        let known = self.lengths.lock().unwrap().get(song).copied();
        let len = match known {
            Some(l) => Some(l),
            None => Some(
                crate::probe::probe(song)
                    .map_err(|e| e.to_string())?
                    .duration,
            ),
        };
        self.song = Track {
            len,
            looped,
            played: at,
            since: Some(self.clock.now()),
        };
        let mut s = self.state.lock().unwrap();
        s.song = Some(song.to_path_buf());
        s.paused = false;
        s.ops.push(format!(
            "play {} {} at {}",
            song.file_name().unwrap_or_default().to_string_lossy(),
            if looped { "looped" } else { "once" },
            at.as_millis()
        ));
        Ok(())
    }
    fn music_gain(&mut self, g: f32) {
        let now = self.clock.now();
        let mut s = self.state.lock().unwrap();
        s.gain = g;
        s.gains.push((now, g));
    }
    fn music_pause(&mut self) {
        if let Some(t) = self.song.since.take() {
            self.song.played += self.clock.now().saturating_sub(t);
        }
        let mut s = self.state.lock().unwrap();
        s.paused = true;
        s.ops.push("pause".into());
    }
    fn music_resume(&mut self) {
        self.song.since = Some(self.clock.now());
        let mut s = self.state.lock().unwrap();
        s.paused = false;
        s.ops.push("resume".into());
    }
    fn music_stop(&mut self) {
        self.song.since = None;
        self.song.len = None;
        let mut s = self.state.lock().unwrap();
        s.song = None;
        s.paused = false;
        s.ops.push("stop".into());
    }
    fn music_aside(&mut self) {
        std::mem::swap(&mut self.song, &mut self.beside);
        let mut s = self.state.lock().unwrap();
        let s = &mut *s;
        std::mem::swap(&mut s.song, &mut s.beside);
        s.ops.push("aside".into());
    }
    fn beside_gain(&mut self, g: f32) {
        let now = self.clock.now();
        self.state.lock().unwrap().beside_gains.push((now, g));
    }
    fn beside_stop(&mut self) {
        self.beside = Track::default();
        let mut s = self.state.lock().unwrap();
        s.beside = None;
        s.ops.push("beside stop".into());
    }
    fn music_tick(&mut self) {
        self.state.lock().unwrap().ticks += 1;
    }
    fn music_pos(&self) -> Duration {
        let t = &self.song;
        t.played
            + t.since
                .map_or(Duration::ZERO, |t| self.clock.now().saturating_sub(t))
    }
    fn music_finished(&self) -> bool {
        let playing = self.state.lock().unwrap().song.is_some();
        playing && !self.song.looped && self.song.len.is_some_and(|l| self.music_pos() >= l)
    }
}

// ---- the real output -------------------------------------------------------------------------

static REAL_DEVICE_REQUESTS: AtomicUsize = AtomicUsize::new(0);

/// How many times this process asked for a real output device (`audio_fixture_forces_fake`).
pub fn real_device_requests() -> usize {
    REAL_DEVICE_REQUESTS.load(Ordering::SeqCst)
}

/// rodio's mixer on the default cpal output (PipeWire when it runs, else ALSA).
#[derive(Default)]
pub struct RealBackend {
    out: Option<Output>,
    /// the default device opened in this session
    default_worked: bool,
    song: Option<Song>,
    /// the one that goes out beside it
    beside: Option<Song>,
    gain: f32,
}

/// An open output: its mixer, and the device stream that pulls from it (none in the unit tests).
struct Output {
    mixer: rodio::mixer::Mixer,
    /// the UI sounds in the mixer
    sounds: Arc<AtomicUsize>,
    _sink: Option<rodio::MixerDeviceSink>,
}

/// UI sounds the mixer holds at most. An output that stands still (it is dead and nothing says so) lets
/// none of them end, so they must not pile up.
const MAX_SOUNDS: usize = 32;

/// A UI sound in the mixer: the clip's own samples, not a copy.
struct ClipSource {
    clip: Arc<Clip>,
    channels: rodio::ChannelCount,
    rate: rodio::SampleRate,
    at: usize,
    gain: f32,
    sounds: Arc<AtomicUsize>,
}

impl ClipSource {
    fn new(clip: &Arc<Clip>, gain: f32, sounds: &Arc<AtomicUsize>) -> Option<ClipSource> {
        let (channels, rate) = (
            std::num::NonZero::new(clip.channels)?,
            std::num::NonZero::new(clip.rate)?,
        );
        sounds.fetch_add(1, Ordering::SeqCst);
        Some(ClipSource {
            clip: clip.clone(),
            channels,
            rate,
            at: 0,
            gain,
            sounds: sounds.clone(),
        })
    }
}

impl Drop for ClipSource {
    fn drop(&mut self) {
        self.sounds.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Iterator for ClipSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = *self.clip.samples.get(self.at)?;
        self.at += 1;
        Some(s * self.gain)
    }
}

impl rodio::Source for ClipSource {
    fn current_span_len(&self) -> Option<usize> {
        let n = self.clip.samples.len();
        Some(if self.at < n { n } else { 0 })
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(self.clip.duration())
    }
}

/// Errors that no kind names which a stream survives: cpal's ALSA loop reports one at every turn when
/// it can go on no more.
const MAX_ODD_ERRORS: u32 = 20;

/// Watches one stream for its end.
#[derive(Clone)]
struct Watch {
    lost: Lost,
    /// the stream is the open output: its end is reported
    armed: Arc<AtomicBool>,
    dead: Arc<AtomicBool>,
    odd: Arc<AtomicU32>,
}

impl Watch {
    fn new(lost: &Lost) -> Watch {
        Watch {
            lost: lost.clone(),
            armed: Default::default(),
            dead: Default::default(),
            odd: Default::default(),
        }
    }

    /// cpal reports an error, on the stream's own thread.
    fn error(&self, e: &cpal::Error) {
        use cpal::ErrorKind as K;
        let dead = match e.kind() {
            // the stream goes on by itself
            K::Xrun | K::RealtimeDenied | K::DeviceChanged => false,
            K::DeviceNotAvailable | K::StreamInvalidated | K::HostUnavailable => true,
            _ => self.odd.fetch_add(1, Ordering::SeqCst) + 1 >= MAX_ODD_ERRORS,
        };
        if !dead {
            tracing::debug!("audio: the output says: {e}");
            return;
        }
        self.dead.store(true, Ordering::SeqCst);
        if self.armed.load(Ordering::SeqCst) {
            self.lost.report(&e.to_string());
        }
    }

    fn callback(self) -> impl FnMut(cpal::Error) + Clone + Send + 'static {
        move |e| self.error(&e)
    }

    /// The stream is open: from here on its end is reported (an error when it ended already).
    fn arm(&self) -> Result<(), String> {
        self.armed.store(true, Ordering::SeqCst);
        if self.dead.load(Ordering::SeqCst) {
            return Err("the output ended while it opened".into());
        }
        Ok(())
    }
}

/// The default output, else another one. Once the default one has opened in this session, no other one is
/// taken: while PipeWire restarts, the others are the sound cards themselves, and holding one would keep
/// PipeWire, and every game with it, from the card.
fn pick<S>(
    default_worked: &mut bool,
    default: impl FnOnce() -> Result<S, String>,
    other: impl FnOnce() -> Option<S>,
) -> Result<S, String> {
    match default() {
        Ok(s) => {
            *default_worked = true;
            Ok(s)
        }
        Err(why) if *default_worked => Err(why),
        Err(why) => other().ok_or(why),
    }
}

/// What rodio's `DeviceSinkBuilder::open_default_sink` does, with our error callback: the default device,
/// else the first other one that opens (not ALSA's null device; see [`pick`]).
fn open_sink(lost: &Lost, default_worked: &mut bool) -> Result<rodio::MixerDeviceSink, String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    use rodio::DeviceSinkBuilder as Builder;
    use rodio::stream::DeviceSinkError as E;
    let watched = |open: &dyn Fn(Watch) -> Result<rodio::MixerDeviceSink, E>| {
        let w = Watch::new(lost);
        let s = open(w.clone()).map_err(|e| e.to_string())?;
        w.arm().map(|()| s)
    };
    let default = || {
        watched(&|w| {
            Builder::from_default_device()?
                .with_error_callback(w.callback())
                .open_stream()
        })
    };
    let other = || {
        cpal::default_host()
            .output_devices()
            .ok()?
            .filter(|d| {
                d.description()
                    .is_ok_and(|x| x.driver().is_some_and(|n| n != "null"))
            })
            .find_map(|d| {
                watched(&|w| {
                    Builder::from_device(d.clone())?
                        .with_error_callback(w.callback())
                        .open_sink_or_fallback()
                })
                .ok()
            })
    };
    pick(default_worked, default, other)
}

impl RealBackend {
    /// Nothing is opened here.
    pub fn new() -> RealBackend {
        RealBackend {
            out: None,
            default_worked: false,
            song: None,
            beside: None,
            gain: 1.0,
        }
    }
}

impl Backend for RealBackend {
    fn open(&mut self, lost: Lost) -> Result<(), String> {
        REAL_DEVICE_REQUESTS.fetch_add(1, Ordering::SeqCst);
        // cpal's host setup may panic on a broken system ("the default host should always be available")
        let worked = &mut self.default_worked;
        let mut s = guarded(|| open_sink(&lost, worked))??;
        s.log_on_drop(false);
        self.out = Some(Output {
            mixer: s.mixer().clone(),
            sounds: Default::default(),
            _sink: Some(s),
        });
        Ok(())
    }
    fn close(&mut self) {
        self.song = None;
        self.beside = None;
        self.out = None;
    }
    fn play_ui(&mut self, clip: &Arc<Clip>, gain: f32) -> bool {
        let Some(o) = &self.out else { return false };
        if o.sounds.load(Ordering::SeqCst) >= MAX_SOUNDS {
            return false;
        }
        let Some(s) = ClipSource::new(clip, gain, &o.sounds) else {
            return false;
        };
        o.mixer.add(s);
        true
    }
    fn music_play(&mut self, song: &Path, looped: bool, at: Duration) -> Result<(), String> {
        let Some(o) = &self.out else {
            return Err("no output".into());
        };
        // a new player per song: appending to a stopped one waits for its queue
        self.song = None;
        self.song = Some(Song::start(&o.mixer, song, looped, at, self.gain)?);
        Ok(())
    }
    fn music_gain(&mut self, g: f32) {
        self.gain = g;
        if let Some(s) = &self.song {
            s.volume(g);
        }
    }
    fn music_pause(&mut self) {
        if let Some(s) = &self.song {
            s.pause();
        }
    }
    fn music_resume(&mut self) {
        if let Some(s) = &self.song {
            s.resume();
        }
    }
    fn music_stop(&mut self) {
        self.song = None;
    }
    fn music_aside(&mut self) {
        std::mem::swap(&mut self.song, &mut self.beside);
    }
    fn beside_gain(&mut self, g: f32) {
        if let Some(s) = &self.beside {
            s.volume(g);
        }
    }
    fn beside_stop(&mut self) {
        self.beside = None;
    }
    fn music_tick(&mut self) {
        for s in [&mut self.song, &mut self.beside].into_iter().flatten() {
            s.tick();
        }
    }
    fn music_pos(&self) -> Duration {
        self.song.as_ref().map_or(Duration::ZERO, Song::pos)
    }
    fn music_finished(&self) -> bool {
        self.song.as_ref().is_some_and(Song::finished)
    }
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
