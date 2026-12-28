//! lco-audio: UI sounds and theme music for lutris-console (phase 6a, spec 3.5 and 4).
//!
//! * [`Audio`]: the handle the UI thread holds. Every call sends one command over a channel to one
//!   engine thread that owns the output and looks for the sound files; nothing here blocks the caller.
//! * [`engine::Engine`]: the logic (music per source with fades and the 40 % no-repeat shuffle ported
//!   from batocera-emulationstation, the gates, the lazy output and its 45 s close, the 50 ms throttle
//!   per UI slot, ducking). It takes the time as an argument, so tests drive it with a fake clock.
//! * [`backend`]: the output. [`backend::RealBackend`] is rodio on cpal (PipeWire, else ALSA);
//!   [`backend::FakeBackend`] opens no device and only records. The fake is used whenever `LCO_AUDIO=fake`
//!   or the console's data folder lies under a `.lco-fixture` marker ([`choose`]).
//! * [`chain`]: where a route's music and a slot's sound come from (user files first at each level).
//! * [`guard`]: a decoder that panics is a file that does not play. `song` plays a song behind it.
//! * [`synth`]: four presets (pop, soft, tick, chime) that render every slot in our own code.
//! * [`probe()`]: format and length of a file, for `lco-theme check`.
//!
//! The event log (`LCO_AUDIO_LOG=<file>`): one line per event, `ui <slot>`, `music start|change|pause|
//! resume|stop <source>`, and `error <text>`: once when no output device could be opened, when the open
//! one was lost, once for each song or UI sound that does not play, and when something in the engine
//! panicked (`started over`).
#![warn(missing_docs)]

pub mod backend;
pub mod chain;
pub mod clip;
pub mod engine;
pub mod guard;
pub mod probe;
mod song;
pub mod synth;

pub use chain::{MusicChain, SoundChain, SoundSrc, Source, ThemeAudio};
pub use engine::{Cmd, Engine, MusicReq};
pub use probe::{Format, Probe, ProbeError, probe};
pub use synth::Preset;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// Env var: `fake` uses the fake sink (no device is opened), anything else the real output.
pub const ENV_AUDIO: &str = "LCO_AUDIO";
/// Env var: append the event log lines to this file.
pub const ENV_AUDIO_LOG: &str = "LCO_AUDIO_LOG";
/// The fixture marker (`tests/fixture/build_fixture.py`, `lco_core::policy::MARKER`).
pub const MARKER: &str = ".lco-fixture";

/// The UI sound slots of the theme API (`Lco.sound`, `[sounds]`).
pub const SLOTS: [&str; 10] = [
    "move",
    "scroll",
    "accept",
    "back",
    "open",
    "close",
    "error",
    "toast",
    "launch",
    "favourite",
];

/// The volume curve of the settings (batocera `AudioManager::getMaxMusicVolume`, MIT; see
/// [`engine`]): `10^((v - 100) / 40)` for a setting `v` of 0 to 100, and 0 is silent. 85 gives 0.42,
/// 80 gives 0.32.
pub fn gain(v: f32) -> f32 {
    if v <= 0.0 || v.is_nan() {
        return 0.0;
    }
    10f32.powf((v.min(100.0) - 100.0) / 40.0)
}

/// Which output a process uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// No device: commands are recorded and logged only.
    Fake,
    /// rodio on cpal.
    Real,
}

/// Does `dir` or a folder above it hold the `.lco-fixture` marker (a regular file, not a link)?
pub fn under_fixture(dir: &Path) -> bool {
    let Ok(dir) = dir.canonicalize().or_else(|_| {
        // a data folder that does not exist yet: look from its nearest existing parent
        dir.ancestors()
            .skip(1)
            .find_map(|p| p.canonicalize().ok())
            .ok_or(())
    }) else {
        return false;
    };
    dir.ancestors()
        .take_while(|p| p.parent().is_some())
        .any(|p| std::fs::symlink_metadata(p.join(MARKER)).is_ok_and(|m| m.file_type().is_file()))
}

/// The fixture rule of spec 4: the fake sink whenever the data folder lies under the fixture marker,
/// whatever `LCO_AUDIO` says; else the fake for `LCO_AUDIO=fake` and the real output otherwise.
pub fn choose(env_audio: Option<&str>, data_dir: Option<&Path>) -> Kind {
    if data_dir.is_some_and(under_fixture) {
        return Kind::Fake;
    }
    match env_audio {
        Some(v) if v.trim().eq_ignore_ascii_case("fake") => Kind::Fake,
        _ => Kind::Real,
    }
}

/// What [`Audio::start`] needs.
pub struct AudioConfig {
    /// Fake or real output (see [`choose`]).
    pub kind: Kind,
    /// The event log file (`LCO_AUDIO_LOG`), if any.
    pub log: Option<PathBuf>,
}

impl AudioConfig {
    /// From the environment and the console's data folder.
    pub fn from_env(data_dir: Option<&Path>) -> AudioConfig {
        let env = std::env::var(ENV_AUDIO).ok();
        AudioConfig {
            kind: choose(env.as_deref(), data_dir),
            log: std::env::var_os(ENV_AUDIO_LOG)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
        }
    }
}

/// The UI thread's handle: each call sends one command to the engine thread and returns at once.
/// Dropping it stops the thread (it is not joined: a device call that hangs never holds the app).
pub struct Audio {
    tx: Sender<Cmd>,
    kind: Kind,
    /// the sound thread is gone, and the log says so
    gone: AtomicBool,
}

impl Audio {
    /// Start the engine thread. Nothing is opened until the first sound.
    pub fn start(cfg: AudioConfig) -> Audio {
        let kind = cfg.kind;
        let log = cfg.log.clone();
        let make: Box<dyn FnOnce() -> Box<dyn backend::Backend> + Send> = match kind {
            Kind::Fake => Box::new(|| {
                Box::new(backend::FakeBackend::new(std::sync::Arc::new(
                    backend::WallClock::new(),
                ))) as Box<dyn backend::Backend>
            }),
            Kind::Real => {
                Box::new(|| Box::new(backend::RealBackend::new()) as Box<dyn backend::Backend>)
            }
        };
        Self::start_with(kind, log, make)
    }

    /// [`Audio::start`] with the backend given (tests: a backend whose device fails).
    pub fn start_with(
        kind: Kind,
        log: Option<PathBuf>,
        make: Box<dyn FnOnce() -> Box<dyn backend::Backend> + Send>,
    ) -> Audio {
        let (tx, rx) = channel();
        let own = tx.clone();
        let spawned = std::thread::Builder::new()
            .name("lco-audio".into())
            .spawn(move || {
                let log = engine::EventLog::open(log.as_deref());
                let mut e = Engine::new(make(), log);
                e.report_lost_to(own);
                run(&mut e, &rx);
            });
        if let Err(e) = spawned {
            tracing::warn!("audio: cannot start the audio thread ({e}): no sound this session");
        }
        Audio {
            tx,
            kind,
            gone: AtomicBool::new(false),
        }
    }

    /// Fake or real.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Send a command. A thread that is not there (it could not be started) takes none; the log says so
    /// once.
    pub fn send(&self, c: Cmd) {
        if self.tx.send(c).is_err() && !self.gone.swap(true, Ordering::Relaxed) {
            tracing::warn!("audio: the sound thread is gone: no sound this session");
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
    }
}

/// The engine thread: wait for a command or the engine's next deadline, whichever comes first; with
/// nothing to do it blocks without a timeout (no wake-ups while silent and closed). It ends only with
/// [`Cmd::Quit`] or its [`Audio`]: a panic inside is caught ([`Engine::turn`]).
fn run(e: &mut Engine<Box<dyn backend::Backend>>, rx: &Receiver<Cmd>) {
    let t0 = Instant::now();
    let now = || t0.elapsed();
    loop {
        let got = match e.next_wake(now()) {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(d) => rx.recv_timeout(d.max(Duration::from_millis(1))),
        };
        match got {
            Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(c) => e.turn(Some(c), now()),
            Err(RecvTimeoutError::Timeout) => e.turn(None, now()),
        }
    }
    let _ = guard::guarded(|| e.shutdown());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_folder_markers() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data/lutris-console");
        std::fs::create_dir_all(&data).unwrap();
        assert!(!under_fixture(&data));
        std::fs::write(d.path().join(MARKER), "x").unwrap();
        assert!(under_fixture(&data));
        assert!(under_fixture(&d.path().join("data/not-yet")));
    }
}
