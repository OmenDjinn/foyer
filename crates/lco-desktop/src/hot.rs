//! Hot settings (Theme API 1.35): the programs behind the rows of `lco_core::hot`. The PC's sound volume is PipeWire's
//! default output through `wpctl` (what the Guide chords use), the brightness is Plasma's own service on the session bus
//! (`org.kde.ScreenBrightness`: every screen it can set is moved together, as the brightness keys do), the volume of
//! the game that runs is the volume of its streams through `pactl` (found as the mute of `lco_core::game_halt` finds them).
//!
//! Everything sits behind [`Backend`]. [`select_backend`] gives the [`Fake`] in test mode and in the hidden sandbox: it
//! keeps the values in memory and runs no program and opens no bus. Every call of the real one blocks (a program runs,
//! the bus answers): call it off the UI thread.

use crate::bus;
use lco_core::hot::{self, Change, GameSound, Level, State};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What reads and sets the hot settings.
pub trait Backend: Send + Sync {
    /// The PC's sound volume; `None` when nothing can read it.
    fn volume(&self) -> Option<Level>;
    /// Set it to `pct` percent; `wake`: and take the mute off.
    fn set_volume(&self, pct: u32, wake: bool) -> Result<(), String>;
    /// Mute it or let it sound again.
    fn set_mute(&self, on: bool) -> Result<(), String>;
    /// The screens' brightness in percent; `None` when nothing can set it.
    fn brightness(&self) -> Option<u32>;
    /// Set every screen that can be set to `pct` percent.
    fn set_brightness(&self, pct: u32) -> Result<(), String>;
    /// The sound of the game whose processes are `pids`.
    fn game(&self, pids: &[u32]) -> GameSound;
    /// Set every stream of those processes to `pct` percent.
    fn set_game(&self, pids: &[u32], pct: u32) -> Result<(), String>;
    /// True when a call never waits (the [`Fake`]): a host may then call it on its own thread, which keeps a test world
    /// in step.
    fn instant(&self) -> bool {
        false
    }
}

/// Everything that is known now. `game_pids`: the processes of the game that runs, `None` without one.
pub fn read(b: &dyn Backend, game_pids: Option<&[u32]>) -> State {
    State {
        volume: b.volume(),
        brightness: b.brightness(),
        game: game_pids.map_or(GameSound::NoGame, |p| b.game(p)),
    }
}

/// [`read`] for a game known by the pids of its windows (`RunningGame::window_pids`); `None`: no game runs.
pub fn read_roots(b: &dyn Backend, roots: Option<&[i32]>) -> State {
    read(b, roots.map(game_pids).as_deref())
}

/// [`apply`] for a game known by the pids of its windows.
pub fn apply_roots(b: &dyn Backend, c: Change, roots: &[i32]) -> Result<(), String> {
    let pids = match c {
        Change::Game(_) => game_pids(roots),
        _ => Vec::new(),
    };
    apply(b, c, &pids)
}

/// One change with the window pids of the game that runs (read only by a change of the game's volume).
pub type Job = (Change, Vec<i32>);

/// Of changes that wait, a later one of the same setting takes the place of the one before it (a held key makes many):
/// the order of the rest stays, and a volume that was to wake a muted sound still wakes it.
pub fn coalesce(batch: Vec<Job>) -> Vec<Job> {
    let mut out: Vec<Job> = Vec::new();
    for (c, roots) in batch {
        let merged = match (out.last().map(|l| l.0), c) {
            (Some(Change::Volume { wake: was, .. }), Change::Volume { pct, wake }) => {
                Some(Change::Volume {
                    pct,
                    wake: wake || was,
                })
            }
            (Some(Change::Brightness(_)), Change::Brightness(_))
            | (Some(Change::Game(_)), Change::Game(_)) => Some(c),
            _ => None,
        };
        match merged {
            Some(m) => {
                out.pop();
                out.push((m, roots));
            }
            None => out.push((c, roots)),
        }
    }
    out
}

/// Makes the changes one after another on a thread of its own, so that the keys never wait for a program. The thread
/// starts with the first change and ends when the worker is dropped.
pub struct Worker {
    tx: std::sync::mpsc::Sender<Job>,
}

impl Worker {
    /// `failed` is called on the worker's thread with what a change that did not work said.
    pub fn start(b: Arc<dyn Backend>, failed: impl Fn(String) + Send + 'static) -> Worker {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("lco-hot".into())
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let mut batch = vec![first];
                    while let Ok(more) = rx.try_recv() {
                        batch.push(more);
                    }
                    for (c, roots) in coalesce(batch) {
                        if let Err(e) = apply_roots(&*b, c, &roots) {
                            tracing::warn!("hot setting {c:?}: {e}");
                            failed(e);
                        }
                    }
                }
            })
            .ok();
        Worker { tx }
    }

    /// Queue one change.
    pub fn send(&self, c: Change, roots: Vec<i32>) {
        let _ = self.tx.send((c, roots));
    }
}

/// Tell the system one change of `lco_core::hot::nudge` or `press`.
pub fn apply(b: &dyn Backend, c: Change, game_pids: &[u32]) -> Result<(), String> {
    match c {
        Change::Volume { pct, wake } => b.set_volume(pct, wake),
        Change::Mute(on) => b.set_mute(on),
        Change::Brightness(pct) => b.set_brightness(pct),
        Change::Game(pct) => b.set_game(game_pids, pct),
    }
}

/// The processes of a game whose windows belong to `roots` (`RunningGame::window_pids`): those and everything below
/// them, as the halt of a game takes them (never the console, Steam or a helper).
pub fn game_pids(roots: &[i32]) -> Vec<u32> {
    let roots: Vec<u32> = roots
        .iter()
        .filter(|p| **p > 0)
        .map(|p| *p as u32)
        .collect();
    lco_core::game_halt::halt_targets(Path::new("/proc"), &roots, std::process::id())
        .iter()
        .map(|t| t.pid)
        .collect()
}

/// The real one in a real session, the [`Fake`] when side effects must be faked ([`crate::fakes_required`]).
pub fn select_backend() -> Arc<dyn Backend> {
    if crate::fakes_required() {
        Arc::new(Fake::default())
    } else {
        Arc::new(System)
    }
}

// ---- the fake

/// Keeps the values in memory: a volume of 65 %, a brightness of 80 %, and a game that plays at 100 % whenever one
/// runs. Says what it was told in the log.
pub struct Fake {
    state: Mutex<(Level, u32, u32)>,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            state: Mutex::new((
                Level {
                    pct: 65,
                    muted: false,
                },
                80,
                100,
            )),
        }
    }
}

impl Fake {
    fn with<T>(&self, f: impl FnOnce(&mut (Level, u32, u32)) -> T) -> T {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl Backend for Fake {
    fn instant(&self) -> bool {
        true
    }
    fn volume(&self) -> Option<Level> {
        Some(self.with(|s| s.0))
    }
    fn set_volume(&self, pct: u32, wake: bool) -> Result<(), String> {
        tracing::info!("fake hot: volume {pct} % (wake {wake})");
        self.with(|s| {
            s.0.pct = pct.min(100);
            s.0.muted &= !wake;
        });
        Ok(())
    }
    fn set_mute(&self, on: bool) -> Result<(), String> {
        tracing::info!("fake hot: mute {on}");
        self.with(|s| s.0.muted = on);
        Ok(())
    }
    fn brightness(&self) -> Option<u32> {
        Some(self.with(|s| s.1))
    }
    fn set_brightness(&self, pct: u32) -> Result<(), String> {
        tracing::info!("fake hot: brightness {pct} %");
        self.with(|s| s.1 = pct.min(100));
        Ok(())
    }
    fn game(&self, _pids: &[u32]) -> GameSound {
        GameSound::Level(self.with(|s| s.2))
    }
    fn set_game(&self, _pids: &[u32], pct: u32) -> Result<(), String> {
        tracing::info!("fake hot: game volume {pct} %");
        self.with(|s| s.2 = pct.min(100));
        Ok(())
    }
}

// ---- the real one

/// `wpctl`, `pactl` and Plasma's brightness service.
#[derive(Debug, Clone, Copy, Default)]
pub struct System;

/// Run `prog` and give what it printed; `None` when it is not there or did not succeed.
fn printed(prog: &str, args: &[String]) -> Option<String> {
    let out = std::process::Command::new(prog)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Run `prog`; Err with its first line of complaint, or that it is missing.
fn done(prog: &str, args: &[String]) -> Result<(), String> {
    let out = std::process::Command::new(prog)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output()
        .map_err(|e| format!("{prog}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!(
            "{prog}: {}",
            err.lines().next().unwrap_or("failed").trim()
        ))
    }
}

fn pactl_json(what: &str) -> Option<String> {
    printed(
        "pactl",
        &["-f".into(), "json".into(), "list".into(), what.into()],
    )
}

fn game_streams(pids: &[u32]) -> Vec<hot::GameStream> {
    if pids.is_empty() {
        return Vec::new();
    }
    match (pactl_json("clients"), pactl_json("sink-inputs")) {
        (Some(c), Some(s)) => hot::parse_game_streams(&c, &s, pids),
        _ => Vec::new(),
    }
}

const BRIGHT_DEST: &str = "org.kde.ScreenBrightness";
const BRIGHT_ROOT: &str = "/org/kde/ScreenBrightness";
const BRIGHT_DISPLAY: &str = "org.kde.ScreenBrightness.Display";
const PROPS: &str = "org.freedesktop.DBus.Properties";
/// `SetBrightness` flag: Plasma shows no indicator of its own (the row is the indicator).
const SUPPRESS_INDICATOR: u32 = 1;
/// The service answers in milliseconds; this bounds a bus that does not.
const BRIGHT_WAIT: Duration = Duration::from_secs(3);

fn es(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn prop<T>(c: &zbus::Connection, path: &str, iface: &str, name: &str) -> Result<T, String>
where
    T: TryFrom<zbus::zvariant::OwnedValue>,
    T::Error: std::fmt::Display,
{
    let reply = c
        .call_method(Some(BRIGHT_DEST), path, Some(PROPS), "Get", &(iface, name))
        .await
        .map_err(es)?;
    let v: zbus::zvariant::OwnedValue = reply.body().deserialize().map_err(es)?;
    T::try_from(v).map_err(es)
}

/// The screens Plasma can set: (object path, brightness now, its range).
async fn screens(c: &zbus::Connection) -> Result<Vec<(String, i32, i32)>, String> {
    let names: Vec<String> = prop(c, BRIGHT_ROOT, BRIGHT_DEST, "DisplaysDBusNames").await?;
    let mut v = Vec::new();
    for n in names {
        let path = format!("{BRIGHT_ROOT}/{n}");
        // a screen that went away between the two calls is left out
        let (Ok(now), Ok(max)) = (
            prop::<i32>(c, &path, BRIGHT_DISPLAY, "Brightness").await,
            prop::<i32>(c, &path, BRIGHT_DISPLAY, "MaxBrightness").await,
        ) else {
            continue;
        };
        v.push((path, now, max));
    }
    Ok(v)
}

impl Backend for System {
    fn volume(&self) -> Option<Level> {
        hot::parse_wpctl(&printed("wpctl", &hot::wpctl_get())?)
    }
    fn set_volume(&self, pct: u32, wake: bool) -> Result<(), String> {
        done("wpctl", &hot::wpctl_set(pct))?;
        if wake {
            done("wpctl", &hot::wpctl_mute(false))?;
        }
        Ok(())
    }
    fn set_mute(&self, on: bool) -> Result<(), String> {
        done("wpctl", &hot::wpctl_mute(on))
    }
    fn brightness(&self) -> Option<u32> {
        let s = bus::block_within(BRIGHT_WAIT, async {
            let c = zbus::Connection::session().await.map_err(es)?;
            screens(&c).await
        })
        .ok()?;
        let pairs: Vec<(i32, i32)> = s.iter().map(|x| (x.1, x.2)).collect();
        hot::brightness_percent(&pairs)
    }
    fn set_brightness(&self, pct: u32) -> Result<(), String> {
        bus::block_within(BRIGHT_WAIT, async {
            let c = zbus::Connection::session().await.map_err(es)?;
            let all = screens(&c).await?;
            let mut last = Err("no screen whose brightness can be set".to_string());
            for (path, _, max) in all.iter().filter(|s| s.2 > 0) {
                last = c
                    .call_method(
                        Some(BRIGHT_DEST),
                        path.as_str(),
                        Some(BRIGHT_DISPLAY),
                        "SetBrightness",
                        &(hot::brightness_value(pct, *max), SUPPRESS_INDICATOR),
                    )
                    .await
                    .map(drop)
                    .map_err(es);
            }
            last
        })
    }
    fn game(&self, pids: &[u32]) -> GameSound {
        hot::game_sound(&game_streams(pids))
    }
    fn set_game(&self, pids: &[u32], pct: u32) -> Result<(), String> {
        let streams = game_streams(pids);
        if streams.is_empty() {
            return Err("the game plays no sound".into());
        }
        for s in streams {
            done("pactl", &hot::pactl_set(s.index, pct))?;
        }
        lco_core::game_halt::keep_muted(&lco_core::guide::runtime_dir());
        Ok(())
    }
}

#[cfg(test)]
#[path = "hot_tests.rs"]
mod tests;
