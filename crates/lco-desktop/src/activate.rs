//! Bringing the console window to the front.
//!
//! Why not xdg-activation: winit 0.30's `focus_window()` is empty on Wayland, and a token
//! requested while another window is active is refused by KWin (`not-granted-666`) once any user
//! input happened; pad presses carry no Wayland serial. See docs/phase2-spec.md section 2.
//!
//! The chain, in order:
//! 1. [`Strategy::KwinScript`]: load a tiny script into KWin over D-Bus
//!    (`org.kde.KWin /Scripting loadScript`, `Script<id> run`, `unloadScript`). About 3 ms.
//! 2. [`Strategy::WindowsRunner`]: `org.kde.KWin /WindowsRunner Match(title)` then `Run(id, "")`.
//! 3. [`Strategy::XdgAttention`]: winit `request_user_attention`. Lives in lco-ui because it needs
//!    the window; lco-ui passes it in as an [`ActivationStrategy`] closure wrapper.
//!
//! All blocking. The caller (lco-ui) runs [`Activator::bring_to_front`] on a worker thread.

use crate::bus;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Name KWin knows our loaded script by. Unloaded before every load and once at startup.
pub const SCRIPT_NAME: &str = "lutris-console-activate";
/// The KWin plugin name of the script that only looks for a game's window
/// ([`KwinScript::game_has_window`]): its own, so it never replaces an activation on its way.
const LOOK_SCRIPT_NAME: &str = "lutris-console-look";
/// The same for [`KwinScript::game_shows`], which asks once a second while a game starts.
const SHOWS_SCRIPT_NAME: &str = "lutris-console-shows";
/// Window title used by the WindowsRunner fallback (the app sets it; must be unique).
pub const WINDOW_TITLE: &str = "Foyer";
/// Minimum time between two real activation attempts (Guide presses are debounced).
pub const DEBOUNCE: Duration = Duration::from_millis(500);

/// How eagerly to take the focus.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Mode {
    /// Always activate (the user asked: the Guide button).
    #[default]
    Always,
    /// A game ended: activate only if nothing else has the focus. "Nothing" is no active window,
    /// a desktop or dock window, our own window, or a window of one of these (dead) pids. Anything
    /// else just gets the attention flag on our window, so a browser the user is typing in is never
    /// interrupted.
    IfIdle(Vec<u32>),
}

/// Which method ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    /// KWin scripting over D-Bus (verified in nested KWin 6.8.2).
    KwinScript,
    /// KRunner WindowsRunner on the KWin bus.
    WindowsRunner,
    /// winit request_user_attention (may only flash the taskbar).
    XdgAttention,
}

/// Outcome of one [`Activator::bring_to_front`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationResult {
    /// The compositor accepted the request with this strategy. Confirmation still comes from
    /// `WindowEvent::Focused(true)`; the UI opens its pad gate optimistically.
    Requested(Strategy),
    /// Skipped: called again within [`DEBOUNCE`].
    Debounced,
    /// Every strategy failed; the strings are one reason per strategy.
    Failed(Vec<String>),
}

/// Something that can ask the compositor to focus and raise our window. Blocking.
pub trait Activator: Send + Sync {
    /// Try to bring the window to the front, as `mode` says.
    fn bring_to_front_mode(&self, mode: &Mode) -> ActivationResult;
    /// Unconditional [`Mode::Always`].
    fn bring_to_front(&self) -> ActivationResult {
        self.bring_to_front_mode(&Mode::Always)
    }
}

/// One step of the chain.
pub trait ActivationStrategy: Send + Sync {
    /// Which strategy this is.
    fn strategy(&self) -> Strategy;
    /// Try it as `mode` says. `Err` = move on to the next one.
    fn activate(&self, mode: &Mode) -> Result<(), String>;
    /// Unconditional [`Mode::Always`].
    fn try_activate(&self) -> Result<(), String> {
        self.activate(&Mode::Always)
    }
}

/// Ordered fallback chain with a debounce. This is the production [`Activator`].
pub struct Chain {
    steps: Vec<Box<dyn ActivationStrategy>>,
    last: Mutex<Option<Instant>>,
    debounce: Duration,
}

impl Chain {
    /// A chain over `steps`, tried in order, debounced by [`DEBOUNCE`].
    pub fn new(steps: Vec<Box<dyn ActivationStrategy>>) -> Chain {
        Chain {
            steps,
            last: Mutex::new(None),
            debounce: DEBOUNCE,
        }
    }

    /// Override the debounce (tests).
    pub fn with_debounce(mut self, d: Duration) -> Chain {
        self.debounce = d;
        self
    }

    /// The standard chain for the real session: KwinScript then WindowsRunner, plus the optional
    /// last-resort strategy supplied by lco-ui. Also unloads a script leaked by a crashed run.
    pub fn standard(pid: u32, last_resort: Option<Box<dyn ActivationStrategy>>) -> Chain {
        let mut steps: Vec<Box<dyn ActivationStrategy>> = vec![
            Box::new(KwinScript::new(pid)),
            Box::new(WindowsRunner::new(WINDOW_TITLE)),
        ];
        steps.extend(last_resort);
        Chain::new(steps)
    }
}

impl Activator for Chain {
    fn bring_to_front_mode(&self, mode: &Mode) -> ActivationResult {
        {
            let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            if last.is_some_and(|t| now.duration_since(t) < self.debounce) {
                return ActivationResult::Debounced;
            }
            *last = Some(now);
        }
        let mut reasons = Vec::new();
        for s in &self.steps {
            match s.activate(mode) {
                Ok(()) => return ActivationResult::Requested(s.strategy()),
                Err(e) => reasons.push(format!("{:?}: {e}", s.strategy())),
            }
        }
        ActivationResult::Failed(reasons)
    }
}

/// The KWin script text for [`Mode::Always`], without the report (tests only). Fixed apart from the
/// pid (a number, nothing to escape). Matches our window by pid and sets it active; unminimizes and
/// moves to its desktop first.
#[cfg(test)]
pub fn kwin_script_source(pid: u32) -> String {
    kwin_script_source_mode(pid, &Mode::Always)
}

/// The KWin script text for `mode`, without the report (tests only). All interpolated values are
/// numbers.
#[cfg(test)]
pub fn kwin_script_source_mode(pid: u32, mode: &Mode) -> String {
    script_text(pid, mode, None)
}

/// D-Bus object and interface the script reports to (served by [`KwinScript`] for one call).
pub const REPORT_PATH: &str = "/org/lutris_console/Activate";
/// See [`REPORT_PATH`].
pub const REPORT_IFACE: &str = "org.lutris_console.Activate";

/// What the script found: no window of ours, a window that a gate kept from taking the focus
/// (it only asked for attention), or a window that was raised and activated.
pub const FOUND_NONE: i32 = 0;
/// See [`FOUND_NONE`].
pub const FOUND_GATED: i32 = 1;
/// See [`FOUND_NONE`].
pub const FOUND_RAISED: i32 = 2;

/// The script with a final `callDBus` that tells `service` (a D-Bus unique name or well-known
/// name made of letters, digits, `.`, `_`, `-` and `:`) what happened.
pub fn kwin_script_source_report(pid: u32, mode: &Mode, service: &str) -> String {
    assert!(
        service
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c)),
        "unsafe service name"
    );
    script_text(pid, mode, Some(service))
}

fn script_text(pid: u32, mode: &Mode, report: Option<&str>) -> String {
    let (head, gate) = match mode {
        Mode::Always => (String::new(), "true".to_owned()),
        Mode::IfIdle(ended) => {
            let list = ended
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            (
                format!("const ended = [{list}];\nconst a = workspace.activeWindow;\n"),
                format!(
                    "!a || a.desktopWindow || a.dock || a.pid == {pid} || ended.indexOf(a.pid) >= 0"
                ),
            )
        }
    };
    let (init, tail) = match report {
        Some(svc) => (
            "let state = 0;\n".to_owned(),
            format!(
                "callDBus(\"{svc}\", \"{REPORT_PATH}\", \"{REPORT_IFACE}\", \"Report\", state);\n"
            ),
        ),
        None => (String::new(), String::new()),
    };
    let (gated, raised) = if report.is_some() {
        (
            format!("if (state < {FOUND_GATED}) state = {FOUND_GATED};"),
            format!("state = {FOUND_RAISED};"),
        )
    } else {
        (String::new(), String::new())
    };
    format!(
        "{head}{init}for (const w of workspace.windowList()) {{\n  if (w.pid == {pid}) {{\n    if (!({gate})) {{ w.demandsAttention = true; {gated} continue; }}\n    if (w.minimized) w.minimized = false;\n    if (!w.onAllDesktops && w.desktops.length > 0) workspace.currentDesktop = w.desktops[0];\n    workspace.activeWindow = w;\n    {raised}\n  }}\n}}\n{tail}"
    )
}

/// How long to wait for the script's report after `run` returned.
pub const REPORT_WAIT: Duration = Duration::from_secs(2);

struct Reporter(std::sync::Arc<std::sync::atomic::AtomicI32>);

#[zbus::interface(name = "org.lutris_console.Activate")]
impl Reporter {
    #[zbus(name = "Report")]
    fn report(&self, state: i32) {
        self.0.store(state, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Strategy 1: KWin scripting over the session bus. Sequence (all on `org.kde.KWin`):
/// `/Scripting unloadScript(SCRIPT_NAME)`, write [`kwin_script_source_report`] to
/// `$XDG_RUNTIME_DIR/lutris-console/activate.js`, `loadScript(path, SCRIPT_NAME)` (-1 = failure),
/// `Script<id> run` (path `/Scripting/Script<id>` on KWin 6.x, `/<id>` tried as a fallback), then
/// `unloadScript`. The script matches our window by pid and reports back with `callDBus` to a small
/// object this call serves ([`REPORT_IFACE`]): a window was raised (`Ok`), a window was found but a
/// gate kept it from taking the focus (`Ok`, it asked for attention), or no window matched
/// (`Err`, so the chain goes on to the WindowsRunner). No report within [`REPORT_WAIT`] is an `Err`.
pub struct KwinScript {
    /// Our process id.
    pub pid: u32,
}

impl KwinScript {
    /// For the console process with this pid.
    pub fn new(pid: u32) -> KwinScript {
        KwinScript { pid }
    }

    /// Unload a script left behind by a crash. Call once at startup, on a worker thread. Best effort:
    /// errors (no session bus, no KWin) are ignored.
    pub fn cleanup_leak() {
        let _turn = Turn::wait();
        let r = bus::block(async {
            let c = zbus::Connection::session().await.map_err(es)?;
            let s = scripting(&c).await?;
            let _ = s.unload_script(SCRIPT_NAME).await;
            let _ = s.unload_script(LOOK_SCRIPT_NAME).await;
            let _ = s.unload_script(SHOWS_SCRIPT_NAME).await;
            Ok(())
        });
        if let Err(e) = r {
            tracing::debug!("kwin script cleanup skipped: {e}");
        }
    }
}

/// `file` in the console's runtime directory (`$XDG_RUNTIME_DIR/lutris-console`), which is created when it is missing.
pub(crate) fn script_file(file: &str) -> Result<std::path::PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let rt = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("XDG_RUNTIME_DIR is not set")?;
    let dir = rt.join("lutris-console");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir.join(file))
}

/// Whoever holds it changes KWin's list of scripts, nobody else, in all processes of Foyer. KWin numbers a script by how
/// many there are when it comes: of two that come and go at the same time the second can get the number of one that is
/// still there, and then it is never run.
#[must_use]
pub(crate) struct Turn {
    _lock: Option<std::fs::File>,
}

impl Turn {
    /// Waits for the others, a few milliseconds each. One that hangs is not waited for longer than it may take itself: the
    /// window has to come to the front in any case.
    pub(crate) fn wait() -> Turn {
        Turn::on(script_file("kwin-scripts.lock"), REPORT_WAIT)
    }

    fn on(path: Result<std::path::PathBuf, String>, limit: Duration) -> Turn {
        let open = |p| std::fs::File::options().create(true).append(true).open(p);
        let lock = path.and_then(|p| open(p).map_err(es));
        if let Ok(file) = &lock {
            let until = Instant::now() + limit;
            while let Err(std::fs::TryLockError::WouldBlock) = file.try_lock() {
                if Instant::now() >= until {
                    tracing::warn!("another script is still in KWin after {limit:?}");
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        Turn { _lock: lock.ok() }
    }
}

pub(crate) fn es(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[zbus::proxy(
    interface = "org.kde.kwin.Scripting",
    default_service = "org.kde.KWin",
    default_path = "/Scripting"
)]
pub(crate) trait KwinScripting {
    #[zbus(name = "loadScript")]
    fn load_script(&self, path: &str, name: &str) -> zbus::Result<i32>;
    #[zbus(name = "unloadScript")]
    fn unload_script(&self, name: &str) -> zbus::Result<bool>;
}

#[zbus::proxy(interface = "org.kde.kwin.Script", default_service = "org.kde.KWin")]
pub(crate) trait KwinScriptObj {
    #[zbus(name = "run")]
    fn run(&self) -> zbus::Result<()>;
}

type Props = std::collections::HashMap<String, zbus::zvariant::OwnedValue>;

/// One `Match` result as KWin 6 really sends it on the wire: `(sssida{sv})`, id, text, icon, type,
/// relevance, properties. Checked inside a nested KWin: its introspection XML claims `a(sssuda{sv})`
/// but the reply message carries `a(sssida{sv})` (zbus reported "got a(sssida{sv}), expected
/// a(sssuda{sv})" when the type was changed to u32 on the strength of the XML). The `u` form is
/// accepted too, so a KWin that fixes the mismatch keeps working.
pub type RunnerMatch = (String, String, String, i32, f64, Props);
/// The `u` variant of [`RunnerMatch`].
pub type RunnerMatchU = (String, String, String, u32, f64, Props);

/// Ids and texts out of a `Match` reply, whichever integer type the type field has.
pub fn decode_matches(msg: &zbus::Message) -> Result<Vec<(String, String)>, String> {
    let body = msg.body();
    if let Ok(v) = body.deserialize::<Vec<RunnerMatch>>() {
        return Ok(v.into_iter().map(|m| (m.0, m.1)).collect());
    }
    body.deserialize::<Vec<RunnerMatchU>>()
        .map(|v| v.into_iter().map(|m| (m.0, m.1)).collect())
        .map_err(es)
}

#[zbus::proxy(
    interface = "org.kde.krunner1",
    default_service = "org.kde.KWin",
    default_path = "/WindowsRunner"
)]
trait WindowsRunnerBus {
    #[zbus(name = "Run")]
    fn run(&self, id: &str, action: &str) -> zbus::Result<()>;
}

pub(crate) async fn scripting(c: &zbus::Connection) -> Result<KwinScriptingProxy<'_>, String> {
    KwinScriptingProxy::new(c).await.map_err(es)
}

async fn wait_for_report(state: &std::sync::atomic::AtomicI32) -> Result<i32, String> {
    use std::sync::atomic::Ordering::SeqCst;
    let deadline = tokio::time::Instant::now() + REPORT_WAIT;
    loop {
        match state.load(SeqCst) {
            found @ (FOUND_NONE | FOUND_GATED | FOUND_RAISED) => return Ok(found),
            _ if tokio::time::Instant::now() >= deadline => {
                return Err("the script did not report back".to_owned());
            }
            _ => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    }
}

pub(crate) async fn run_script(c: &zbus::Connection, id: i32) -> Result<(), String> {
    let mut last = String::new();
    for path in [format!("/Scripting/Script{id}"), format!("/{id}")] {
        let p = KwinScriptObjProxy::builder(c)
            .path(path)
            .map_err(es)?
            .build()
            .await
            .map_err(es)?;
        match p.run().await {
            Ok(()) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("running the script failed: {last}"))
}

impl KwinScript {
    /// Load, run and unload one script made by `build(service)` (the D-Bus name that wants the
    /// report), and wait for its report.
    fn run_built(build: impl FnOnce(&str) -> String + Send + 'static) -> Result<(), String> {
        Self::run_named(SCRIPT_NAME, "activate.js", build)
    }

    /// [`Self::run_built`] for a script with its own KWin name and file (`file` in the console's
    /// runtime directory), so scripts of different jobs never replace each other.
    pub(crate) fn run_named(
        name: &'static str,
        file: &'static str,
        build: impl FnOnce(&str) -> String + Send + 'static,
    ) -> Result<(), String> {
        match Self::report_named(name, file, build)? {
            FOUND_NONE => Err("the script found no window of this process".to_owned()),
            _ => Ok(()),
        }
    }

    /// [`Self::run_named`], giving back what the script reported ([`FOUND_NONE`] is an answer here,
    /// `Err` means that there is none).
    fn report_named(
        name: &'static str,
        file: &'static str,
        build: impl FnOnce(&str) -> String + Send + 'static,
    ) -> Result<i32, String> {
        let path = script_file(file)?;
        let _turn = Turn::wait();
        bus::block(async move {
            let c = zbus::Connection::session().await.map_err(es)?;
            let state = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(-1));
            c.object_server()
                .at(REPORT_PATH, Reporter(state.clone()))
                .await
                .map_err(es)?;
            let me = c
                .unique_name()
                .ok_or("the session bus gave no unique name")?
                .to_string();
            std::fs::write(&path, build(&me)).map_err(|e| format!("{}: {e}", path.display()))?;
            let path_str = path.to_str().ok_or("script path is not UTF-8")?.to_owned();
            let s = scripting(&c).await?;
            // a leftover with our name would make loadScript fail
            let _ = s.unload_script(name).await;
            let id = s.load_script(&path_str, name).await.map_err(es)?;
            if id < 0 {
                // nothing was loaded, but a failed load can still leave the name taken
                let _ = s.unload_script(name).await;
                return Err("KWin refused to load the script".to_owned());
            }
            let ran = run_script(&c, id).await;
            let verdict = match ran {
                Ok(()) => wait_for_report(&state).await,
                Err(e) => Err(e),
            };
            // always unload, whatever happened above
            let _ = s.unload_script(name).await;
            verdict
        })
    }

    /// Bring the window of a game to the front: a normal window of one of `pids`, or (when the
    /// Steam app id is known) the window with the class `steam_app_<appid>`, which wins over the
    /// others. Windows of the Steam client are never chosen. `Err` when no such window exists.
    pub fn activate_game(pids: &[u32], steam_appid: Option<u32>) -> Result<(), String> {
        let pids = pids.to_vec();
        Self::run_built(move |me| kwin_script_game_report(&pids, steam_appid, me))
    }

    /// Does a game still have a window (also a minimized one, or one behind others)? The same match
    /// as [`Self::activate_game`], but of any type of window and without touching it. `Err` when KWin
    /// gave no answer. Blocking.
    pub fn game_has_window(pids: &[u32], steam_appid: Option<u32>) -> Result<bool, String> {
        let pids = pids.to_vec();
        Self::report_named(LOOK_SCRIPT_NAME, "look.js", move |me| {
            kwin_script_look_report(&pids, steam_appid, me)
        })
        .map(|found| found != FOUND_NONE)
    }

    /// How much of the screen a game has taken by now. The same match as [`Self::game_has_window`], without
    /// touching anything. `Err` when KWin gave no answer. Blocking.
    pub fn game_shows(pids: &[u32], steam_appid: Option<u32>) -> Result<Shows, String> {
        let pids = pids.to_vec();
        Self::report_named(SHOWS_SCRIPT_NAME, "shows.js", move |me| {
            kwin_script_shows_report(&pids, steam_appid, me)
        })
        .map(|found| match found {
            FOUND_NONE => Shows::Nothing,
            FOUND_GATED => Shows::Part,
            _ => Shows::Full,
        })
    }
}

/// What is seen of a game ([`KwinScript::game_shows`])
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// No window, or none that can be seen: a minimized, a hidden or a tiny one
    Nothing,
    /// A window that leaves much of its screen free: a launcher, a picture while the game loads, a game in a window
    Part,
    /// A window that fills its screen
    Full,
}

/// The JS test that is true for a window of the Steam client (not for `steam_app_<id>`, the class
/// of a Steam game's own window). Shared with the hide script so both agree on what Steam is.
pub(crate) const JS_IS_STEAM: &str = "const isSteam = (w) => {\n  const c = String(w.resourceClass).toLowerCase();\n  return c === \"steam\" || c === \"steamwebhelper\" || String(w.resourceName).toLowerCase() === \"steamwebhelper\";\n};\n";

/// The KWin script that activates the best normal window of any of `pids` (numbers, nothing to
/// escape), reporting like [`kwin_script_source_report`]. See [`kwin_script_game_report`]. Tests only.
#[cfg(test)]
pub fn kwin_script_pids_report(pids: &[u32], service: &str) -> String {
    kwin_script_game_report(pids, None, service)
}

/// The KWin script that activates the window of a game, reporting like
/// [`kwin_script_source_report`]. A window counts when it is a normal window, is not one of
/// Steam's (class `steam` or `steamwebhelper`), and either has its class `steam_app_<appid>` or a
/// pid in `pids`. The class match wins; among equals the newest window (last in KWin's list) wins,
/// since a splash screen comes before the real window. All interpolated values are numbers.
pub fn kwin_script_game_report(pids: &[u32], steam_appid: Option<u32>, service: &str) -> String {
    let (list, app) = game_match(pids, steam_appid, service);
    format!(
        "const pids = [{list}];\nconst appClass = \"{app}\";\n{JS_IS_STEAM}let state = 0;\nlet best = null;\nlet bestScore = 0;\nfor (const w of workspace.windowList()) {{\n  if (!w.normalWindow || isSteam(w)) continue;\n  let score = 0;\n  if (appClass !== \"\" && String(w.resourceClass).toLowerCase() === appClass) score = 2;\n  else if (pids.indexOf(w.pid) >= 0) score = 1;\n  if (score > 0 && score >= bestScore) {{ best = w; bestScore = score; }}\n}}\nif (best) {{\n  const w = best;\n  if (w.minimized) w.minimized = false;\n  if (!w.onAllDesktops && w.desktops.length > 0) workspace.currentDesktop = w.desktops[0];\n  workspace.activeWindow = w;\n  state = {FOUND_RAISED};\n}}\ncallDBus(\"{service}\", \"{REPORT_PATH}\", \"{REPORT_IFACE}\", \"Report\", state);\n"
    )
}

/// The KWin script that only says whether a game has a window ([`FOUND_RAISED`]) or none
/// ([`FOUND_NONE`]), and changes nothing. A window that is closing (KWin keeps it for its closing
/// animation) is none. Any type counts, not only a normal window: "none" makes the console leave
/// the game alone, so a doubtful window has to be a window. All interpolated values are numbers.
pub fn kwin_script_look_report(pids: &[u32], steam_appid: Option<u32>, service: &str) -> String {
    let (list, app) = game_match(pids, steam_appid, service);
    format!(
        "const pids = [{list}];\nconst appClass = \"{app}\";\n{JS_IS_STEAM}let state = 0;\nfor (const w of workspace.windowList()) {{\n  if (w.deleted || isSteam(w)) continue;\n  if ((appClass !== \"\" && String(w.resourceClass).toLowerCase() === appClass) || pids.indexOf(w.pid) >= 0) state = {FOUND_RAISED};\n}}\ncallDBus(\"{service}\", \"{REPORT_PATH}\", \"{REPORT_IFACE}\", \"Report\", state);\n"
    )
}

/// The KWin script that says how much of the screen a game has taken: [`FOUND_NONE`], [`FOUND_GATED`] for a window that
/// leaves much of its screen free, [`FOUND_RAISED`] for one that fills it (a panel may still be beside it). It changes
/// nothing. A window nobody can see (minimized, hidden, closing, or one of the tiny ones Wine makes for itself) is none.
/// All interpolated values are numbers.
pub fn kwin_script_shows_report(pids: &[u32], steam_appid: Option<u32>, service: &str) -> String {
    let (list, app) = game_match(pids, steam_appid, service);
    format!(
        "const pids = [{list}];\nconst appClass = \"{app}\";\n{JS_IS_STEAM}let state = 0;\nfor (const w of workspace.windowList()) {{\n  if (w.deleted || w.minimized || w.hidden || isSteam(w)) continue;\n  if (!((appClass !== \"\" && String(w.resourceClass).toLowerCase() === appClass) || pids.indexOf(w.pid) >= 0)) continue;\n  const g = w.frameGeometry;\n  const o = w.output ? w.output.geometry : null;\n  if (w.fullScreen || (o && g.width >= 0.9 * o.width && g.height >= 0.9 * o.height)) state = {FOUND_RAISED};\n  else if (state < {FOUND_GATED} && g.width >= 200 && g.height >= 100) state = {FOUND_GATED};\n}}\ncallDBus(\"{service}\", \"{REPORT_PATH}\", \"{REPORT_IFACE}\", \"Report\", state);\n"
    )
}

/// What the scripts about a game look for: the pids as a list and the window class of the Steam
/// app ("" without one). Panics on a service name that is not safe to put into a script.
fn game_match(pids: &[u32], steam_appid: Option<u32>, service: &str) -> (String, String) {
    assert!(
        service
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c)),
        "unsafe service name"
    );
    let list = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    (
        list,
        steam_appid.map_or(String::new(), |a| format!("steam_app_{a}")),
    )
}

impl ActivationStrategy for KwinScript {
    fn strategy(&self) -> Strategy {
        Strategy::KwinScript
    }
    fn activate(&self, mode: &Mode) -> Result<(), String> {
        let (pid, mode) = (self.pid, mode.clone());
        Self::run_built(move |me| kwin_script_source_report(pid, &mode, me))
    }
}

/// Strategy 2: `org.kde.KWin /WindowsRunner org.kde.krunner1`: `Match(title)`, pick the match whose
/// caption is exactly the title, `Run(match_id, "")`.
pub struct WindowsRunner {
    /// Exact window caption to match.
    pub title: String,
}

impl WindowsRunner {
    /// Match windows titled `title`.
    pub fn new(title: &str) -> WindowsRunner {
        WindowsRunner {
            title: title.to_owned(),
        }
    }
}

impl ActivationStrategy for WindowsRunner {
    fn strategy(&self) -> Strategy {
        Strategy::WindowsRunner
    }
    fn activate(&self, mode: &Mode) -> Result<(), String> {
        if *mode != Mode::Always {
            // the runner cannot look at the active window first, so it never runs conditionally
            return Err("cannot activate conditionally".into());
        }
        let title = self.title.clone();
        bus::block(async move {
            let c = zbus::Connection::session().await.map_err(es)?;
            let p = WindowsRunnerBusProxy::new(&c).await.map_err(es)?;
            let reply = c
                .call_method(
                    Some("org.kde.KWin"),
                    "/WindowsRunner",
                    Some("org.kde.krunner1"),
                    "Match",
                    &(title.as_str(),),
                )
                .await
                .map_err(es)?;
            let matches = decode_matches(&reply)?;
            let id = matches
                .iter()
                .find(|m| m.1 == title)
                .map(|m| m.0.clone())
                .ok_or_else(|| format!("no window titled {title:?}"))?;
            p.run(&id, "").await.map_err(es)
        })
    }
}

/// Test fake: counts calls and can be told to fail. Also usable as a strategy.
#[derive(Default)]
pub struct FakeActivator {
    /// Number of `bring_to_front` / `try_activate` calls.
    pub calls: Mutex<u32>,
    /// When set, every call fails with this reason.
    pub fail_with: Option<String>,
    /// Strategy reported on success (default KwinScript).
    pub reports: Option<Strategy>,
    /// The mode of every call, in order.
    pub modes: Mutex<Vec<Mode>>,
}

impl FakeActivator {
    /// Calls so far.
    pub fn count(&self) -> u32 {
        *self.calls.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Activator for FakeActivator {
    fn bring_to_front_mode(&self, mode: &Mode) -> ActivationResult {
        *self.calls.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.modes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(mode.clone());
        match &self.fail_with {
            Some(r) => ActivationResult::Failed(vec![r.clone()]),
            None => ActivationResult::Requested(self.reports.unwrap_or(Strategy::KwinScript)),
        }
    }
}

impl ActivationStrategy for FakeActivator {
    fn strategy(&self) -> Strategy {
        self.reports.unwrap_or(Strategy::KwinScript)
    }
    fn activate(&self, mode: &Mode) -> Result<(), String> {
        *self.calls.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.modes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(mode.clone());
        self.fail_with.clone().map_or(Ok(()), Err)
    }
}

#[cfg(test)]
#[path = "activate_tests.rs"]
mod tests;
