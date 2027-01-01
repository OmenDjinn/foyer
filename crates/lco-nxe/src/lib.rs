//! The NXE theme inside lutris-console, until the theme system itself can show it (phases nxe1 and nxe2): its own small host for
//! the theme's files, the library, the controller, the sounds and the avatars. The console starts it instead of its own window when
//! the chosen theme is `nxe` (crates/lco-ui/src/nxe.rs). Lutris' data is only read. SPDX-License-Identifier: GPL-3.0-only
pub mod apitheme;
pub mod avatar_host;
mod live;
mod manifest;
pub mod safe;
#[cfg(test)]
mod scene_names;

use lco_media::{choose, collage, data, facts, film, heroes, organize};
use lco_themes::loader::block_on;
use live::{Live, post};
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint_interpreter::{Compiler, ComponentHandle, DiagnosticLevel};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// A row of the Themes page that is not NXE itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThemeRow {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub license: String,
    pub user: bool,
    pub preview: Option<PathBuf>,
}

/// How Lutris' options of a game are read and written: Lutris' helper, what it may write, and the console's own name of a game.
pub struct LaunchSetup {
    pub cmd: lco_core::lutris_helper::HelperCmd,
    pub policy: lco_core::policy::WritePolicy,
    /// Lutris' data folder
    pub root: PathBuf,
    pub key_of: Box<dyn Fn(i64) -> String + Send + Sync>,
    /// the console's state.db (the organizing engine reads and writes it); `None`: the filter is not offered
    pub state_db: Option<PathBuf>,
    /// E3-5e.3b: the identity scan of the console (the keys of `state.db` for the games Lutris has now), run on a worker
    /// thread with the shared state; the number of games that got a new key, `None` when it was refused or failed.
    /// `None` here: a game with no key stays out of the filter.
    pub identity_scan: Option<IdentityScan>,
}

/// The scan of the games' identities (see [`LaunchSetup::identity_scan`]).
pub type IdentityScan = Arc<dyn Fn(lco_org::query::SharedState) -> Option<usize> + Send + Sync>;

pub struct Options {
    /// the theme's files: `scene.slint`, `lib/`, `nxe/`
    pub files: PathBuf,
    /// the folder of NXE itself when it was updated on its own; `None`: `nxe/` in `files`
    pub nxe: Option<PathBuf>,
    /// what is the user's: `settings.toml`, `avatars/`, `my-files/`
    pub home: PathBuf,
    /// the screen to fill; empty: where the desktop puts the window
    pub output: String,
    pub windowed: Option<(u32, u32)>,
    pub themes: Vec<ThemeRow>,
    pub app_version: String,
    /// said on the screen once the window is up
    pub notice: Option<String>,
    /// the console's settings: online details and trailers are the same for every theme
    pub config: PathBuf,
    /// a test: nothing is launched or opened
    pub trial: bool,
    /// writes favourites, categories and hidden games; `None`: these cannot be changed
    pub writer: Option<lco_core::categories::Writer>,
    /// the folder of the wide pictures, and where the program that fetches them may write a log
    pub heroes: PathBuf,
    /// the folders of the large covers, of the logos and of the wide covers
    pub covers: PathBuf,
    pub logos: PathBuf,
    pub wide: PathBuf,
    pub choose: PathBuf,
    pub helper_cache: PathBuf,
    /// what is known of the games: descriptions, news, screenshots, trailers
    pub facts: PathBuf,
    /// how Lutris' options of a game are read and written; `None`: they are not
    pub launch: Option<std::sync::Arc<LaunchSetup>>,
    /// 9b.1: a theme of the Theme API shown in place of NXE's own scene; `None`: NXE
    pub theme: Option<apitheme::ApiTheme>,
    /// called once, when the window has drawn for a while and the start counts as good
    pub good: Box<dyn FnOnce()>,
}

/// Why the window closed.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    Quit,
    /// another theme was chosen: the console starts again with it
    Switch(String),
    /// the safe-mode chord (keyboard or pad) was held: the console shows the safe screen (`safe`), this is why
    Safe(String),
    /// an update waits, and "Restart now" was pressed: the console starts again and it goes in
    Restart,
}

/// What the safe-mode chord says on the safe screen.
pub const SAFE_CHORD: &str = "Opened on request (the safe-mode chord).";

/// How long the window must draw before the start counts as good.
const GOOD_AFTER: Duration = Duration::from_secs(10);

/// The console ends: the pads go back to neutral and the gyro lets go.
pub fn release_pads() {
    live::release_pads();
}

/// Compile the theme, show it and stay until it is closed. The backend must be selected and the app id set.
pub fn run(o: Options) -> anyhow::Result<Ended> {
    let home = o.files.clone();
    let nxe = o.nxe.clone().unwrap_or_else(|| home.join("nxe"));
    let t = std::time::Instant::now();
    let (c, entry, root) = match &o.theme {
        None => {
            let mut c = Compiler::default();
            c.set_library_paths(HashMap::from([
                ("lco".to_string(), home.join("lib/lco")),
                ("nxe".to_string(), nxe.clone()),
            ]));
            (c, home.join("scene.slint"), "Scene")
        }
        Some(t) => (
            apitheme::compiler(&home, t),
            apitheme::entry(t).map_err(|e| anyhow::anyhow!(e))?,
            apitheme::ROOT,
        ),
    };
    let r = block_on(c.build_from_path(entry));
    let mut first: Option<String> = None;
    for d in r.diagnostics() {
        if d.level() == DiagnosticLevel::Error {
            tracing::error!("{d}");
            first.get_or_insert_with(|| safe::clean_line(&d.to_string()));
        }
    }
    // the safe screen shows why: the first error (file:line: message)
    anyhow::ensure!(
        !r.has_errors(),
        "the theme does not compile: {}",
        first.unwrap_or_default()
    );
    let def = r
        .component(root)
        .ok_or_else(|| anyhow::anyhow!("no component {root}"))?;
    tracing::info!("theme compiled in {} ms", t.elapsed().as_millis());
    let c = def.create()?;
    let globals: Vec<(String, Vec<String>)> = def
        .globals()
        .map(|g| {
            (
                g.clone(),
                def.global_callbacks(&g)
                    .map(|l| l.collect())
                    .unwrap_or_default(),
            )
        })
        .collect();
    let windowed = o.windowed;
    let (w, h) = windowed.unwrap_or((2560, 1440));
    let live = Live::attach(
        &c,
        &globals,
        &live::Start {
            home: o.home.clone(),
            files: home.clone(),
            nxe: Some(nxe),
            themes: o.themes.clone(),
            theme_id: o
                .theme
                .as_ref()
                .and_then(|t| t.dir.file_name().map(|n| n.to_string_lossy().into_owned())),
            theme_dir: o.theme.as_ref().map(|t| t.dir.clone()),
            version: o.app_version.clone(),
            trial: o.trial,
            writer: o.writer.clone(),
            heroes: o.heroes.clone(),
            covers: o.covers.clone(),
            logos: o.logos.clone(),
            wide: o.wide.clone(),
            choose: o.choose.clone(),
            helper_cache: o.helper_cache.clone(),
            facts: o.facts.clone(),
            config: o.config.clone(),
            launch: o.launch.clone(),
        },
        w as f64,
        h as f64,
    );
    if let Some(t) = &o.theme
        && !apitheme::api_at_least(t, 1, 34)
    {
        live.share_flat();
    }
    if let Some(t) = &o.theme
        && !apitheme::api_at_least(t, 1, 39)
    {
        live.hot_flat();
    }
    if let Some(t) = &o.theme
        && !apitheme::api_at_least(t, 1, 40)
    {
        live.mods_menu_flat();
    }
    if let Some(t) = &o.theme
        && !apitheme::api_at_least(t, 1, 46)
    {
        live.captures_uncut();
    }
    tracing::info!(
        "library and pictures ready at {} ms",
        t.elapsed().as_millis()
    );

    // ---- the avatars draw into the window before Slint does
    let avatars = live.avatars();
    let card = Rc::new(Cell::new(false));
    {
        let (a, card) = (avatars.clone(), card.clone());
        let (log, weak) = (Rc::downgrade(&live), c.as_weak());
        // tests: how long the frames take
        let frames = std::env::var_os("NXE_FRAMES").is_some();
        let (begun, since) = (
            Cell::new(None::<std::time::Instant>),
            Cell::new(std::time::Instant::now()),
        );
        let (gaps, costs) = (
            std::cell::RefCell::new(Vec::<f32>::new()),
            std::cell::RefCell::new(Vec::<f32>::new()),
        );
        let _ = c.window().set_rendering_notifier(move |state, api| {
            if !card.replace(true) {
                tracing::info!(
                    "window draws with {}",
                    match api {
                        slint::GraphicsAPI::WGPU30 { .. } => "wgpu",
                        slint::GraphicsAPI::NativeOpenGL { .. } => "OpenGL",
                        _ => "something else",
                    }
                );
            }
            let before = matches!(state, slint::RenderingState::BeforeRendering);
            if frames && before {
                let now = std::time::Instant::now();
                if let Some(last) = begun.replace(Some(now)) {
                    gaps.borrow_mut()
                        .push(now.duration_since(last).as_secs_f32() * 1000.0);
                }
            }
            let log = log.upgrade();
            // 1.51: behind the black it is drawn before that goes; 1.54: and so behind the entrance of this look
            if matches!(state, slint::RenderingState::AfterRendering)
                && let Some(l) = &log
            {
                l.arrival_drawn();
                l.entrance_drawn();
            }
            // the record of the memory counts the frames as well
            let log = log.filter(|l| l.frames_are_logged());
            if before && let Some(l) = &log {
                l.frame_begins();
            }
            a.drawn(&state, api);
            if matches!(state, slint::RenderingState::AfterRendering)
                && let Some(l) = &log
            {
                let moving =
                    |c: slint_interpreter::ComponentInstance| c.window().has_active_animations();
                l.frame_ends(weak.upgrade().is_some_and(moving));
            }
            if frames
                && matches!(state, slint::RenderingState::AfterRendering)
                && let Some(at) = begun.get()
            {
                costs.borrow_mut().push(at.elapsed().as_secs_f32() * 1000.0);
                let (cost, gap) = (
                    at.elapsed().as_secs_f32() * 1000.0,
                    gaps.borrow().last().copied().unwrap_or(0.0),
                );
                if cost > 20.0 || gap > 25.0 {
                    tracing::info!("slow frame: gap {gap:.1} ms before it, drawn in {cost:.1} ms");
                }
                if since.get().elapsed() >= Duration::from_millis(500) {
                    since.set(std::time::Instant::now());
                    let (g, c) = (gaps.take(), costs.take());
                    let top = |v: &[f32]| v.iter().copied().fold(0.0f32, f32::max);
                    tracing::info!(
                        "frames {} gap max {:.1} ms, over 25 ms {}, cost mean {:.2} max {:.1} ms",
                        c.len(),
                        top(&g),
                        g.iter().filter(|x| **x > 25.0).count(),
                        c.iter().sum::<f32>() / c.len().max(1) as f32,
                        top(&c)
                    );
                }
            }
        });
    }

    // ---- the window
    let output = Some(o.output.clone()).filter(|t| !t.is_empty());
    match windowed {
        Some((w, h)) => c.window().set_size(slint::PhysicalSize::new(w, h)),
        None => c.window().set_fullscreen(true),
    }
    // a console before this one covered the screen: this one comes when it is drawn. Else an intro of the user's own first: it
    // comes when that ends
    if !live.entrance_waits() && !live.intro_start() {
        live.start_clock(true);
    }
    // the way to the next one is covered where the window has a screen to itself
    if windowed.is_none() {
        live.entrance_with(lco_core::self_exe::path());
    }
    c.show()?;
    live.focus();
    // 1.35: what the hot rows of the guide show (the volume, the brightness) is read once now
    live.hot_refresh();
    // the safe-mode chord: set from the window hook and the pad thread, read when the loop has ended
    let safe: Arc<std::sync::Mutex<Option<String>>> = Arc::default();
    {
        let l = live.clone();
        let safe = safe.clone();
        let weak = c.as_weak();
        let mods = std::cell::Cell::new(winit::keyboard::ModifiersState::empty());
        c.window().on_winit_window_event(move |win, e| {
            use winit::event::{ElementState, WindowEvent};
            match e {
                WindowEvent::ModifiersChanged(m) => mods.set(m.state()),
                WindowEvent::Focused(on) => l.focus_changed(*on),
                WindowEvent::Resized(sz) => l.size(
                    sz.width as f64 / win.scale_factor() as f64,
                    sz.height as f64 / win.scale_factor() as f64,
                ),
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed =>
                {
                    use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
                    {
                        let m = mods.get();
                        if !event.repeat
                            && lco_themes::panic::keyboard_combo(
                                m.control_key(),
                                m.alt_key(),
                                m.shift_key(),
                                event.logical_key == Key::Named(NamedKey::F12),
                            )
                        {
                            *safe.lock().unwrap_or_else(|e| e.into_inner()) = Some(SAFE_CHORD.into());
                            let _ = slint::quit_event_loop();
                            return EventResult::PreventDefault;
                        }
                    }
                    if l.attract_key(&event.logical_key, event.repeat) {
                        return EventResult::PreventDefault;
                    }
                    l.used(false);
                    // paste: the key where V is, or the one that writes a v
                    let m = mods.get();
                    let v = event.physical_key == PhysicalKey::Code(KeyCode::KeyV)
                        || matches!(&event.logical_key, Key::Character(t) if t.eq_ignore_ascii_case("v"));
                    let insert = event.logical_key == Key::Named(NamedKey::Insert);
                    if ((m.control_key() && !m.alt_key() && v) || (m.shift_key() && insert))
                        && !event.repeat
                        && weak.upgrade().is_some_and(|c| l.paste(c.window()))
                    {
                        return EventResult::PreventDefault;
                    }
                    match &event.logical_key {
                        Key::Named(NamedKey::Enter | NamedKey::F2) => l.pressed(),
                        Key::Named(NamedKey::F11) if !event.repeat => {
                            if let Some(c) = weak.upgrade() {
                                let on = c.window().is_fullscreen();
                                c.window().set_fullscreen(!on);
                            }
                            return EventResult::PreventDefault;
                        }
                        Key::Named(NamedKey::F1) if !event.repeat => {
                            l.guide();
                            return EventResult::PreventDefault;
                        }
                        _ => {}
                    }
                }
                WindowEvent::CursorMoved { position, .. } => l.mouse_moved(position.x, position.y),
                // behind another window and still in sight: a click comes next
                WindowEvent::CursorEntered { .. } => l.memory_back_calmly(),
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                }
                | WindowEvent::MouseWheel { .. }
                    if l.attract_mouse() =>
                {
                    return EventResult::PreventDefault;
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }
    // on the same screen as the normal console, as soon as the window exists
    if windowed.is_none()
        && let Some(o) = output
    {
        let weak = c.as_weak();
        let tries = Cell::new(0);
        let timer = Rc::new(slint::Timer::default());
        let hold = timer.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(20),
            move || {
                let Some(c) = weak.upgrade() else { return };
                tries.set(tries.get() + 1);
                let found = c.window().with_winit_window(|w: &winit::window::Window| {
                    let m = w
                        .available_monitors()
                        .find(|m| m.name().as_deref() == Some(o.as_str()));
                    if let Some(m) = m {
                        if w.current_monitor().and_then(|m| m.name()).as_deref() != Some(o.as_str())
                        {
                            w.set_fullscreen(None);
                            w.set_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(m))));
                        }
                        true
                    } else {
                        false
                    }
                });
                if found.is_some() || tries.get() > 250 {
                    tracing::info!("screen {o}: {found:?}");
                    hold.stop();
                }
            },
        );
    }

    // ---- the controller
    let stick = Arc::new(AtomicBool::new(true));
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = if std::env::var_os("NXE_NO_PAD").is_some() {
        None
    } else {
        lco_input::reader::spawn_with(
            lco_input::reader::ReaderConfig {
                mapping_file: None,
                enumerate_only: false,
                right_stick: Some(stick),
                buttons: true,
            },
            tx,
        )
        .map_err(|e| tracing::warn!("no controller: {e:?}"))
        .ok()
    };
    // Select and Start held for 3 s: the safe screen. The hold counts only if it began with no game running or starting
    // and the console window focused (`Live::chord_ok`, told to this thread through `chord_ok` every 100 ms).
    let pad_safe = safe.clone();
    let chord_ok = Arc::new(AtomicBool::new(true));
    {
        let (l, ok) = (live.clone(), chord_ok.clone());
        let t = Rc::new(slint::Timer::default());
        let hold = t.clone();
        t.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(100),
            move || {
                let _ = &hold;
                ok.store(l.chord_ok(), std::sync::atomic::Ordering::Relaxed);
            },
        );
        std::mem::forget(t);
    }
    std::thread::spawn(move || {
        let mut chord = safe::Chord::default();
        loop {
            let ok = chord_ok.load(std::sync::atomic::Ordering::Relaxed);
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(e) => {
                    if matches!(e, lco_input::PadEvent::PadRemoved) {
                        // the pad that held the buttons is gone: nothing is held any more
                        chord.reset();
                    }
                    if let lco_input::PadEvent::Buttons { down, .. } = &e {
                        chord.buttons(
                            down.contains(&lco_input::source::Btn::Select),
                            down.contains(&lco_input::source::Btn::Start),
                            ok,
                        );
                    }
                    post(move |l| l.pad_event(e));
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => {
                    // the pad reader closed: nothing is held any more
                    chord.reset();
                    break;
                }
            }
            if chord.tick(
                chord_ok.load(std::sync::atomic::Ordering::Relaxed),
                std::time::Instant::now(),
            ) {
                let pad_safe = pad_safe.clone();
                post(move |l| {
                    if l.chord_ok() {
                        *pad_safe.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(SAFE_CHORD.into());
                        let _ = slint::quit_event_loop();
                    }
                });
            }
        }
    });
    // quiet until the start has begun; the first time the avatars run in
    {
        let l = live.clone();
        slint::Timer::single_shot(Duration::from_millis(400), move || l.loud());
        let l = live.clone();
        let n = Cell::new(0);
        let timer = Rc::new(slint::Timer::default());
        let hold = timer.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(500),
            move || {
                n.set(n.get() + 1);
                if n.get() >= 7 && (l.avatar_lives() || n.get() >= 16) {
                    hold.stop();
                    l.first_time();
                }
            },
        );
    }
    if let Some(f) = std::env::var_os("NXE_STEPS") {
        steps(&live, &c, PathBuf::from(f));
    }
    // the start counts as good when the window has drawn for a while
    let drawn = card.clone();
    let good = Cell::new(Some(o.good));
    let proved = live.clone();
    let good_timer = slint::Timer::default();
    good_timer.start(slint::TimerMode::Repeated, GOOD_AFTER, move || {
        if drawn.get()
            && let Some(f) = good.take()
        {
            f();
            proved.update_runs();
            proved.theme_worked();
        }
    });
    if let Some(n) = o.notice.clone() {
        let l = live.clone();
        slint::Timer::single_shot(Duration::from_millis(1500), move || l.say(&n));
    }
    let r = slint::run_event_loop();
    if r.is_ok() {
        live.memory_log_end();
    }
    r?;
    // closed on purpose before it could prove itself: a new version is not to blame, if there was a picture to close
    if card.get() {
        live.update_left();
    }
    live.captures_stop();
    live.gallery_stop();
    live.friends_stop();
    live.steam_stop();
    live.presentmon_stop_all();
    live.shaders_stop_all();
    live.downloads_stop();
    // pads back to neutral, the gyro let go, the waiting overlay stopped, the sockets removed: also
    // before a theme switch, which starts this program again without coming back here
    release_pads();
    c.window().set_rendering_notifier(|_, _| ()).ok();
    drop(reader);
    let _ = c.hide();
    let chord = safe.lock().unwrap_or_else(|e| e.into_inner()).take();
    Ok(match (chord, live.wanted()) {
        (Some(why), _) => Ended::Safe(why),
        (None, Some(id)) => Ended::Switch(id),
        (None, None) if live.update_restarts() => Ended::Restart,
        (None, None) => Ended::Quit,
    })
}

/// tests: a direction named in a step; the steps take anything else for Right
/// The stick a step names: "right" (R), anything else the left.
fn stick_of(s: Option<&str>) -> lco_services::calib::Stick {
    match s.map(|x| x.trim().to_ascii_lowercase()).as_deref() {
        Some("right" | "r") => lco_services::calib::Stick::Right,
        _ => lco_services::calib::Stick::Left,
    }
}

fn dir_of(d: &str) -> Option<lco_input::Dir> {
    use lco_input::Dir;
    match d {
        "Left" => Some(Dir::Left),
        "Up" => Some(Dir::Up),
        "Down" => Some(Dir::Down),
        "Right" => Some(Dir::Right),
        _ => None,
    }
}

/// tests: a file of lines "ms what": key names, pad names, "shot name", "type text", "quit"
fn steps(live: &Rc<Live>, c: &slint_interpreter::ComponentInstance, file: PathBuf) {
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let out = file.parent().map(PathBuf::from).unwrap_or_default();
    let mut at = 0u64;
    for line in text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
    {
        let (ms, what) = line.trim().split_once(' ').unwrap_or((line, ""));
        at += ms.parse::<u64>().unwrap_or(0);
        let (l, weak, out, what) = (live.clone(), c.as_weak(), out.clone(), what.to_string());
        slint::Timer::single_shot(Duration::from_millis(at), move || {
            use lco_input::{Dir, PadEvent as P};
            let Some(c) = weak.upgrade() else { return };
            let tap = |d| {
                l.pad_event(P::NavPress(d));
                l.pad_event(P::NavRelease(d));
            };
            match what.split_once(' ').unwrap_or((&what, "")) {
                ("Up", _) => tap(Dir::Up),
                ("Down", _) => tap(Dir::Down),
                ("Left", _) => tap(Dir::Left),
                ("Right", _) => tap(Dir::Right),
                ("Hold", d) => l.pad_event(P::NavPress(dir_of(d).unwrap_or(Dir::Right))),
                ("Let", d) => l.pad_event(P::NavRelease(dir_of(d).unwrap_or(Dir::Right))),
                ("A", _) => l.pad_event(P::Accept),
                ("B", _) => l.pad_event(P::Back),
                ("X", _) => l.pad_event(P::Secondary),
                ("Y", _) => l.pad_event(P::Search),
                ("LB", _) => l.pad_event(P::PageUp),
                ("RB", _) => l.pad_event(P::PageDown),
                ("LT", _) => l.pad_event(P::TriggerLeft),
                ("RT", _) => l.pad_event(P::TriggerRight),
                ("Start", _) => l.pad_event(P::Start),
                ("Select", _) => l.pad_event(P::Select),
                // as a pad sends it: the held set, the event, then the set let go (with the chords on,
                // Guide is judged when it is let go)
                ("Guide", _) => {
                    let held = |down: Vec<lco_input::source::Btn>| P::Buttons {
                        down,
                        lt: false,
                        rt: false,
                    };
                    l.pad_event(held(vec![lco_input::source::Btn::Guide]));
                    l.pad_event(P::Guide);
                    l.pad_event(held(vec![]));
                }
                // a button kept down as a pad sends it: its event, then the held set ("Press B"); with a
                // "+" the ones before stay down too ("Press Y+LB": Y held, then LB); "Release" lets every
                // button go
                ("Press", btns) => {
                    use lco_input::source::Btn;
                    let mut down = Vec::new();
                    let mut ev = None;
                    for b in btns.split('+') {
                        let (e, d) = match b.trim() {
                            "A" => (P::Accept, Btn::South),
                            "B" => (P::Back, Btn::East),
                            "X" => (P::Secondary, Btn::West),
                            "Y" => (P::Search, Btn::North),
                            "LB" => (P::PageUp, Btn::LeftShoulder),
                            "RB" => (P::PageDown, Btn::RightShoulder),
                            "Start" => (P::Start, Btn::Start),
                            // held for as long as a finger does, until "Release" (the step "Guide" has no length)
                            "Guide" => (P::Guide, Btn::Guide),
                            // the D-pad as a pad sends it: the direction, then the held set (1.26: the calibration
                            // wizard moves by the held set alone)
                            "Up" => (P::NavPress(Dir::Up), Btn::DPadUp),
                            "Down" => (P::NavPress(Dir::Down), Btn::DPadDown),
                            "Left" => (P::NavPress(Dir::Left), Btn::DPadLeft),
                            "Right" => (P::NavPress(Dir::Right), Btn::DPadRight),
                            other => {
                                tracing::error!("step Press {other}");
                                return;
                            }
                        };
                        down.push(d);
                        ev = Some(e);
                    }
                    if let Some(ev) = ev {
                        l.pad_event(ev);
                    }
                    l.pad_event(P::Buttons {
                        down,
                        lt: false,
                        rt: false,
                    });
                }
                ("Release", _) => l.pad_event(P::Buttons {
                    down: vec![],
                    lt: false,
                    rt: false,
                }),
                ("shot", name) => match c.window().take_snapshot() {
                    Ok(b) => {
                        let _ = image::save_buffer(
                            out.join(format!("{name}.png")),
                            b.as_bytes(),
                            b.width(),
                            b.height(),
                            image::ColorType::Rgba8,
                        );
                    }
                    Err(e) => tracing::error!("no picture: {e}"),
                },
                // a pad the test made up, for pictures of the signs: "pad 60" (its battery, "60+" charges, -1 = none),
                // "pad off" takes it away again; a second word says which controller it is ("pad 60 dualsense")
                ("pad", what) => {
                    // through Live's put, so the typed host holds them too (E3-5b.2b part 3)
                    let (t, model) = what.trim().split_once(' ').unwrap_or((what.trim(), ""));
                    l.put("Input", "pad-connected", (t != "off").into());
                    let known = t.trim_end_matches('+').parse::<u8>().ok();
                    let battery = known.map(|p| lco_desktop::pad_battery::Battery {
                        charging: t.ends_with('+'),
                        ..lco_desktop::pad_battery::Battery::at(p)
                    });
                    l.pad_show(battery, model.trim());
                }
                // made-up batteries for the demo pads' rows: "batteries 1209:0001@fake0=95,1209:0001@fake1=40+"
                ("batteries", list) => l.step_batteries(list),
                // the notices of the controllers: "pad-said Pad A connected", "pad-low Pad A battery low"
                ("pad-said", t) => l.step_pad_said(t, false),
                ("pad-low", t) => l.step_pad_said(t, true),
                // something that came by itself: "notice download|Download complete|Blue Harbor[|/a/picture.png]"
                ("notice", t) => l.step_notice(t),
                // the Updates page as it is while something happens: "updates fetching" (see `step_updates`)
                ("updates", what) => l.step_updates(what.trim()),
                // the parts and the official extensions the same way: "parts new" (see `step_parts`)
                ("parts", what) => l.step_parts(what.trim()),
                // the question about the regular Brave: "brave replace", "brave own" or "brave remove"
                ("brave", what) => l.step_brave(what.trim()),
                // the dashboard again behind a trial game (its splash never goes by itself)
                ("unsplash", _) => l.leave_splash("none"),
                ("paste", _) => {
                    l.paste(c.window());
                }
                ("type", t) => l.typed(t),
                // a global set by hand, for pictures the fake pads cannot give: "set PadTest.model=ds4"
                // (a number, true/false, else text)
                ("set", kv) => {
                    if let Some((g, rest)) = kv.split_once('.')
                        && let Some((k, v)) = rest.split_once('=')
                    {
                        // a value in double quotes is always text ("set PadTest.title=\"inf\"")
                        let v = match v {
                            "true" => true.into(),
                            "false" => false.into(),
                            _ if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') => {
                                slint_interpreter::Value::String(v[1..v.len() - 1].into())
                            }
                            _ => v.parse::<f64>().map_or_else(
                                |_| slint_interpreter::Value::String(v.into()),
                                slint_interpreter::Value::Number,
                            ),
                        };
                        if let Err(e) = c.set_global_property(g, k, v) {
                            tracing::error!("set {kv}: {e}");
                        }
                    } else {
                        tracing::warn!("set {kv}: not Global.prop=value");
                    }
                }
                ("say", p) => {
                    for q in p.split(',') {
                        if let Some((g, k)) = q.split_once('.') {
                            tracing::info!("{q} = {:?}", c.get_global_property(g, k));
                        }
                    }
                }
                // a callback of a public global, as a theme calls it; every argument is text, "." is an empty one, and a
                // call gives every argument of the signature (a theme can't send fewer; the typed answers drop a short
                // call): "call Modes.look 59", "call Modes.save 59 Fidelity", "call Actions.invoke game.controllers ."
                ("call", r) => {
                    let mut it = r.split_whitespace();
                    if let Some((g, k)) = it.next().and_then(|q| q.split_once('.')) {
                        let args: Vec<_> = it
                            .map(|x| {
                                slint_interpreter::Value::String(
                                    if x == "." { "" } else { x }.into(),
                                )
                            })
                            .collect();
                        if let Err(e) = c.invoke_global(g, k, &args) {
                            tracing::error!("call {r}: {e}");
                        }
                    }
                }
                // straight to a place: "go settings saves-home", "go home . intros", "go launch-global"
                ("go", r) => {
                    let mut it = r.split_whitespace().map(|x| if x == "." { "" } else { x });
                    let (route, params, page) = (
                        it.next().unwrap_or(""),
                        it.next().unwrap_or(""),
                        it.next().unwrap_or(""),
                    );
                    l.step_go(route, params, page);
                }
                // recorded PresentMon sessions brought in: "sessions DIR" copies DIR's capture files and its
                // sessions.json into the capture folder and the index (DIR is relative to the walk's own folder)
                ("sessions", d) => l.step_sessions(&out.join(d.trim())),
                // more captures brought in: "captures DIR" moves DIR's files to the same places beside DIR (DIR is
                // relative to HOME; the net's `captures ../more`) and reads the folders again (Theme API 1.42)
                ("captures", d) => {
                    let home = std::env::var_os("HOME").unwrap_or_default();
                    l.step_captures(&std::path::Path::new(&home).join(d.trim()));
                }
                // the guide as it is over a running game with a recorder: the Share tab (Theme API 1.25)
                ("share-game", _) => l.step_share_game(),
                // the overlays in that game (Theme API 1.52): "overlays" has MangoHud shown and PresentMon hidden
                ("overlays", _) => l.step_overlays(),
                // the page of a game's mods with made-up ones (Theme API 1.38): "mods-page KEY [notice|empty|slot]"
                ("mods-page", r) => {
                    let mut it = r.split_whitespace();
                    l.step_mods_page(it.next().unwrap_or(""), it.next().unwrap_or(""));
                }
                // a download put in the queue, as a source (Nexus, a release page) would: "download URL NAME" (Theme API
                // 1.30; the engine starts for it, so a walk with a real aria2c sees the page live)
                ("download", r) => {
                    let mut it = r.split_whitespace();
                    let url = it.next().unwrap_or("");
                    let name = it.collect::<Vec<_>>().join(" ");
                    l.step_download(url, &name);
                }
                // Nexus Mods' pages for a game without a library tile: "nexus cyberpunk2077 Cyberpunk 2077" (Theme API
                // 1.31; a trial run answers from the canned files LCO_NEXUS_CANNED names)
                ("nexus", r) => {
                    let mut it = r.split_whitespace();
                    let domain = it.next().unwrap_or("");
                    let name = it.collect::<Vec<_>>().join(" ");
                    l.step_nexus(domain, &name);
                }
                // a stick of the controller tester moved by hand: "stick left 0.03 0" (x and y, -1..1, y down), and
                // turned round: "spin left 6 0.97 0.03 0" (turns, radius, then the middle it turns round), one sample
                // every 33 ms, left at the middle after (Theme API 1.26, the calibration wizard)
                ("stick", r) => {
                    let mut it = r.split_whitespace();
                    let st = stick_of(it.next());
                    let mut f = || it.next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                    let (x, y) = (f(), f());
                    l.step_stick(st, x, y);
                }
                ("spin", r) => {
                    let mut it = r.split_whitespace();
                    let st = stick_of(it.next());
                    let turns = it.next().and_then(|x| x.parse::<u32>().ok()).unwrap_or(1);
                    let mut f = |d: f32| it.next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(d);
                    let (r, ox, oy) = (f(1.0), f(0.0), f(0.0));
                    l.step_spin(st, turns, r, ox, oy);
                }
                ("quit", _) => {
                    let _ = slint::quit_event_loop();
                }
                (other, _) => tracing::error!("step {other}"),
            }
        });
    }
}
