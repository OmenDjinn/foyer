//! Hot settings (Theme API 1.35): the programs behind the rows of `lco_core::hot`. The PC's sound volume is PipeWire's
//! default output through `wpctl` (what the Guide chords use), the brightness is Plasma's own service on the session bus
//! (`org.kde.ScreenBrightness`: every screen it can set is moved together, as the brightness keys do), the volume of
//! the game that runs is the volume of its streams through `pactl` (found as the mute of `lco_core::game_halt` finds them;
//! of a game that stands still it is kept until it goes on, `lco_core::game_volume`).
//! Since 1.52 also the two overlays that can be in that game: MangoHud through its settings file (`lco_core::mangohud`) and
//! PresentMon through its own command.
//!
//! Everything sits behind [`Backend`]. [`select_backend`] gives the [`Fake`] in test mode and in the hidden sandbox: it
//! keeps the values in memory and runs no program and opens no bus. Every call of the real one blocks (a program runs,
//! the bus answers): call it off the UI thread.

use crate::bus;
use lco_core::guide::runtime_dir;
use lco_core::hot::{self, Change, GameSound, Hud, Level, Overlay, State};
use lco_core::{game_volume, limited, mangohud};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::mpsc::{Receiver, Sender, channel};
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
    /// What the game of the processes `pids` has of an overlay.
    fn overlay(&self, o: Overlay, pids: &[u32]) -> Hud;
    /// Show or hide it there.
    fn show_overlay(&self, o: Overlay, pids: &[u32], on: bool) -> Result<(), String>;
    /// True when a call never waits (the [`Fake`]): a host may then call it on its own thread, which keeps a test world
    /// in step.
    fn instant(&self) -> bool {
        false
    }
}

/// Everything that is known now. `game_pids`: the processes of the game that runs, `None` without one.
pub fn read(b: &dyn Backend, game_pids: Option<&[u32]>) -> State {
    let overlay = |o| game_pids.map_or(Hud::Absent, |p| b.overlay(o, p));
    State {
        volume: b.volume(),
        brightness: b.brightness(),
        game: game_pids.map_or(GameSound::NoGame, |p| b.game(p)),
        mangohud: overlay(Overlay::MangoHud),
        presentmon: overlay(Overlay::PresentMon),
    }
}

/// [`read`] for a game known by the pids of its windows (`RunningGame::window_pids`); `None`: no game runs.
pub fn read_roots(b: &dyn Backend, roots: Option<&[i32]>) -> State {
    read(b, roots.map(game_pids).as_deref())
}

/// [`apply`] for a game known by the pids of its windows.
pub fn apply_roots(b: &dyn Backend, c: Change, roots: &[i32]) -> Result<(), String> {
    let pids = match c {
        Change::Game(_) | Change::Overlay(..) => game_pids(roots),
        _ => Vec::new(),
    };
    apply(b, c, &pids)
}

/// One change with the window pids of the game that runs (read only by a change of the game itself).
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
            (Some(Change::Overlay(was, _)), Change::Overlay(now, _)) if was == now => Some(c),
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
    tx: Sender<Said>,
}

enum Said {
    Change(Job),
    /// Say when everything before this is done.
    Tell(Sender<()>),
}

impl Worker {
    /// `failed` is called on the worker's thread with what a change that did not work said.
    pub fn start(b: Arc<dyn Backend>, failed: impl Fn(String) + Send + 'static) -> Worker {
        let (tx, rx) = channel::<Said>();
        std::thread::Builder::new()
            .name("lco-hot".into())
            .spawn(move || {
                while let Some((batch, tell)) = batch(&rx) {
                    for (c, roots) in coalesce(batch) {
                        if let Err(e) = apply_roots(&*b, c, &roots) {
                            tracing::warn!("hot setting {c:?}: {e}");
                            failed(e);
                        }
                    }
                    for t in tell {
                        let _ = t.send(());
                    }
                }
            })
            .ok();
        Worker { tx }
    }

    /// Queue one change.
    pub fn send(&self, c: Change, roots: Vec<i32>) {
        let _ = self.tx.send(Said::Change((c, roots)));
    }

    /// Wait until every change is made, `limit` at most: whoever ends now would take the last ones with it.
    pub fn finish(&self, limit: Duration) {
        let (tx, rx) = channel();
        if self.tx.send(Said::Tell(tx)).is_ok() && rx.recv_timeout(limit).is_err() {
            tracing::warn!("hot settings: not every change was made in time");
        }
    }
}

/// What waits now, and who wants to know when it is done; `None`: there is nobody any more.
fn batch(rx: &Receiver<Said>) -> Option<(Vec<Job>, Vec<Sender<()>>)> {
    let (mut jobs, mut tell) = (vec![], vec![]);
    let mut next = rx.recv().ok();
    next.as_ref()?;
    while let Some(said) = next {
        match said {
            Said::Change(j) => jobs.push(j),
            Said::Tell(t) => tell.push(t),
        }
        next = rx.try_recv().ok();
    }
    Some((jobs, tell))
}

/// Tell the system one change of `lco_core::hot::nudge` or `press`.
pub fn apply(b: &dyn Backend, c: Change, game_pids: &[u32]) -> Result<(), String> {
    match c {
        Change::Volume { pct, wake } => b.set_volume(pct, wake),
        Change::Mute(on) => b.set_mute(on),
        Change::Brightness(pct) => b.set_brightness(pct),
        Change::Game(pct) => b.set_game(game_pids, pct),
        Change::Overlay(o, on) => b.show_overlay(o, game_pids, on),
    }
}

/// A game ended, or the console starts: what the switch of an overlay left in a settings file of the user is taken out
/// again ([`mangohud::tidy`]), on a thread of its own. A game that is still going down has a minute for it; one that runs on
/// keeps its line, and its own end calls this again. Nothing in test mode.
pub fn tidy_overlays() {
    if crate::fakes_required() {
        return;
    }
    let Some(state) = crate::pad_power::state_dir() else {
        return;
    };
    std::thread::spawn(move || {
        for wait in [2, 3, 5, 10, 20, 20, 0] {
            if mangohud::tidy(Path::new(PROC), &state) == 0 {
                return;
            }
            std::thread::sleep(Duration::from_secs(wait));
        }
    });
}

const PROC: &str = "/proc";

/// The processes of a game whose windows belong to `roots` (`RunningGame::window_pids`): those and everything below
/// them, as the halt of a game takes them (never the console, Steam or a helper).
pub fn game_pids(roots: &[i32]) -> Vec<u32> {
    let roots: Vec<u32> = roots
        .iter()
        .filter(|p| **p > 0)
        .map(|p| *p as u32)
        .collect();
    lco_core::game_halt::halt_targets(Path::new(PROC), &roots, std::process::id())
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
/// runs. The game has no overlay until one is switched. Says what it was told in the log.
pub struct Fake {
    state: Mutex<(Level, u32, u32)>,
    /// MangoHud, PresentMon
    overlays: Mutex<[Hud; 2]>,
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
            overlays: Mutex::default(),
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
    fn overlay(&self, o: Overlay, _pids: &[u32]) -> Hud {
        self.overlays.lock().unwrap_or_else(|e| e.into_inner())[o as usize]
    }
    fn show_overlay(&self, o: Overlay, _pids: &[u32], on: bool) -> Result<(), String> {
        tracing::info!("fake hot: {o:?} shown {on}");
        self.overlays.lock().unwrap_or_else(|e| e.into_inner())[o as usize] = Hud::Shown(on);
        Ok(())
    }
}

// ---- the real one

/// `wpctl`, `pactl`, Plasma's brightness service, MangoHud's settings file and `presentmon`.
#[derive(Debug, Clone, Copy, Default)]
pub struct System;

/// These programs answer in milliseconds. One that does not must not hold up every change after it.
const LIMIT: Duration = Duration::from_secs(3);

fn run(prog: &str, args: &[String]) -> Result<Output, String> {
    limited::output(Command::new(prog).args(args), LIMIT)
}

/// Run `prog` and give what it printed; `None` when it is not there or did not succeed.
fn printed(prog: &str, args: &[String]) -> Option<String> {
    let out = run(prog, args).ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Run `prog`; Err with its first line of complaint, or that it is missing.
fn done(prog: &str, args: &[String]) -> Result<(), String> {
    let out = run(prog, args)?;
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

/// Of a game that stands still the volume that was chosen meanwhile is the one that counts: the sound server says the
/// old one until it goes on.
fn with_chosen(dir: &Path, proc_root: &Path, s: &mut hot::GameStream) {
    if let Some(p) = s.native
        && let Some(pct) = game_volume::chosen(dir, proc_root, s.index, p)
    {
        s.pct = pct;
    }
}

/// The processes of `pids` that PresentMon's layer is in: each has a segment of shared memory with its own name.
fn measured(pids: &[u32]) -> Vec<u32> {
    pids.iter()
        .copied()
        .filter(|p| Path::new(&format!("/dev/shm/presentmon-linux.{p}")).exists())
        .collect()
}

fn presentmon() -> Result<String, String> {
    lco_core::programs::presentmon_bin()
        .map(|p| p.to_string_lossy().into_owned())
        .ok_or_else(|| "PresentMon's program was not found".into())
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
        let mut all = game_streams(pids);
        for s in &mut all {
            with_chosen(&runtime_dir(), Path::new(PROC), s);
        }
        hot::game_sound(&all)
    }
    fn set_game(&self, pids: &[u32], pct: u32) -> Result<(), String> {
        let streams = game_streams(pids);
        if streams.is_empty() {
            return Err("the game plays no sound".into());
        }
        let dir = runtime_dir();
        let mut set = false;
        for s in streams {
            let kept = |p| game_volume::keep(&dir, Path::new(PROC), s.index, p, pct);
            if !s.native.is_some_and(kept) {
                game_volume::set(s.index, pct)?;
                set = true;
            }
        }
        if set {
            lco_core::game_halt::keep_muted(&dir);
        }
        Ok(())
    }
    fn overlay(&self, o: Overlay, pids: &[u32]) -> Hud {
        match o {
            Overlay::MangoHud => mangohud::look(Path::new(PROC), pids),
            Overlay::PresentMon => {
                let found = measured(pids);
                let Some(prog) = (!found.is_empty()).then(presentmon).and_then(Result::ok) else {
                    return Hud::Absent;
                };
                // a launcher beside the game has a segment too: shown where one of them shows it
                found
                    .iter()
                    .filter_map(|p| printed(&prog, &hot::presentmon_args(*p, None)))
                    .map(|t| hot::parse_presentmon(&t))
                    .fold(Hud::Absent, |all, one| match (all, one) {
                        (Hud::Absent, x) | (x, Hud::Absent) => x,
                        (a, b) => Hud::Shown(a == Hud::Shown(true) || b == Hud::Shown(true)),
                    })
            }
        }
    }
    fn show_overlay(&self, o: Overlay, pids: &[u32], on: bool) -> Result<(), String> {
        match o {
            Overlay::MangoHud => {
                let state = crate::pad_power::state_dir().ok_or("no home folder")?;
                mangohud::show(Path::new(PROC), pids, on, &state)
            }
            Overlay::PresentMon => {
                let found = measured(pids);
                if found.is_empty() {
                    return Err("PresentMon is not in this game".into());
                }
                let prog = presentmon()?;
                for p in found {
                    done(&prog, &hot::presentmon_args(p, Some(on)))?;
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
#[path = "hot_tests.rs"]
mod tests;
