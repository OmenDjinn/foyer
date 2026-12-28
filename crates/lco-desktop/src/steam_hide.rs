//! Keeping the Steam client out of sight while a Steam game starts and runs.
//!
//! A persistent KWin script ([`hide_script`]) minimises every window of the Steam client and takes
//! it off the taskbar and the window switcher, including windows that open later (the ToS
//! dialog, "Processing Vulkan shaders", a login window). Windows of the games themselves
//! (`steam_app_<id>`) are never touched. [`SteamHide`] loads, replaces and unloads that script over
//! D-Bus the same way [`crate::activate`] loads its raise script.
//!
//! Two modes, depending on whether the Steam plugin of the console is alive (it answers prompts
//! itself, so every Steam window can stay hidden):
//! * plugin alive: hide every Steam window, dialogs included;
//! * plugin dead: hide only the windows whose caption is known to be harmless (the main window,
//!   the friends list, the special offers window and the launch splash) and raise any other one
//!   (a login, a license, an error) so the user can deal with it.
//!
//! All blocking. [`SteamHide::set`] and [`SteamHide::show_steam`] run on a worker thread, never on
//! the Slint thread.

use crate::activate::{JS_IS_STEAM, KwinScript, REPORT_IFACE, REPORT_PATH};
use std::time::{Duration, Instant};

/// Name KWin knows the persistent hide script by.
pub const HIDE_SCRIPT_NAME: &str = "lutris-console-steam-hide";
/// Name KWin knows the one-shot scripts (unhide, show) by.
pub const ONESHOT_SCRIPT_NAME: &str = "lutris-console-steam-oneshot";
/// Well-known name the console owns on the session bus for as long as the hide is wanted. The bus
/// releases it when the console dies (crash, SIGKILL), which is what the script's watchdog sees.
pub const HIDE_BUS_NAME: &str = "org.lutris_console.SteamHide";
/// Captions of Steam windows that are safe to hide without the plugin (the dialogs that need the
/// user have other captions), one on each line: in English, then in every other language of the client, as its own files
/// have them (WindowTitle_FriendsList, LibraryHome_MarketingMessages, GameAction_LaunchingDialog_Title).
const KNOWN_CAPTIONS: &str = include_str!("steam_hide/captions.txt");
/// JS shared by the hide and show scripts: whether a Steam window is something the user has to
/// deal with (a dialog, or a normal window with a caption that is neither a known harmless one nor
/// a toast or settings helper). Notifications, popups and other special windows never count.
const JS_IS_PROMPT: &str = "const TOAST = /toast|notification|^Steam Sett/i;\nfunction isPrompt(w) {\n  if (w.dialog || w.transientFor) return true;\n  if (!w.normalWindow) return false;\n  const cap = String(w.caption);\n  if (cap === \"\" || KNOWN.indexOf(cap) >= 0 || TOAST.test(cap)) return false;\n  return true;\n}\n";
/// Captions that may take the focus from a running game in dead mode (login, license, errors).
const JS_ALLOW_OVER_GAME: &str = "const URGENT = /sign in|log in|login|license|agreement|terms|eula|error|failed|update required/i;\n";
/// The watchdog at the end of the hide script. Every 2 s it asks the bus whether the
/// console still owns [`HIDE_BUS_NAME`]; after two "no" answers in a row (counted
/// only once the name was seen, or after five polls, so a slow start is not taken
/// for a death) it lets go: handlers disconnected, Steam's windows back on the taskbar and the
/// switcher (they stay minimised), and nothing more is done.
const JS_WATCHDOG: &str = "const POLL_MS = 2000, GRACE_POLLS = 5, MISSES = 2;\nlet seen = false, misses = 0, polls = 0, timer = null;\n\
function release() {\n  if (stopped) return;\n  stopped = true;\n  if (timer) { try { timer.stop(); } catch (e) {} }\n  if (typeof clearInterval !== \"undefined\" && typeof timer === \"number\") { try { clearInterval(timer); } catch (e) {} }\n  try { workspace.windowAdded.disconnect(onAdded); } catch (e) {}\n  if (workspace.windowRemoved) { try { workspace.windowRemoved.disconnect(onRemoved); } catch (e) {} }\n  for (const c of conns) { try { c[0][c[1]].disconnect(c[2]); } catch (e) {} }\n  for (const w of workspace.windowList()) {\n    if (!isSteam(w)) continue;\n    if (w.skipTaskbar) w.skipTaskbar = false;\n    if (w.skipSwitcher) w.skipSwitcher = false;\n  }\n}\n\
function poll() {\n  if (stopped) return;\n  polls++;\n  callDBus(\"org.freedesktop.DBus\", \"/org/freedesktop/DBus\", \"org.freedesktop.DBus\", \"NameHasOwner\", OWNER, (has) => {\n    if (stopped) return;\n    if (has) { seen = true; misses = 0; return; }\n    if (!seen && polls < GRACE_POLLS) return;\n    if (++misses >= MISSES) release();\n  });\n}\n\
if (typeof QTimer !== \"undefined\") { timer = new QTimer(); timer.interval = POLL_MS; timer.timeout.connect(poll); timer.start(); }\nelse if (typeof setInterval !== \"undefined\") { timer = setInterval(poll, POLL_MS); }\n";
/// After a failed load, the earliest the next one is tried.
const RETRY_AFTER: Duration = Duration::from_secs(2);

/// [`KNOWN_CAPTIONS`] as the inside of a JavaScript list, in plain ASCII: KWin may read the file in any encoding.
fn known_captions() -> String {
    let text = |c: &str| {
        let mut t = String::from("\"");
        for u in c.encode_utf16() {
            match u8::try_from(u) {
                Ok(b) if b.is_ascii() => t.push(char::from(b)),
                _ => t.push_str(&format!("\\u{u:04x}")),
            }
        }
        t + "\""
    };
    let all: Vec<String> = KNOWN_CAPTIONS.lines().map(text).collect();
    all.join(", ")
}

/// The persistent script. With `plugin_alive` every Steam window is hidden; without it only the
/// windows with a [`KNOWN_CAPTIONS`] caption are, and the others are raised. Windows are looked at
/// when the script starts, when they are added, and again when their caption, class or minimised
/// state changes (a window often gets its caption after it opened).
pub fn hide_script(plugin_alive: bool) -> String {
    let known = known_captions();
    format!(
        "const ALIVE = {plugin_alive};\nconst OWNER = \"{HIDE_BUS_NAME}\";\nconst KNOWN = [{known}];\n{JS_IS_STEAM}{JS_IS_PROMPT}{JS_ALLOW_OVER_GAME}\
const hooked = [];\nconst raised = [];\nconst conns = [];\nlet stopped = false;\nconst SIGNALS = ALIVE ? [\"captionChanged\", \"windowClassChanged\", \"minimizedChanged\"] : [\"captionChanged\", \"windowClassChanged\"];\n\
function hide(w) {{\n  if (!w.skipTaskbar) w.skipTaskbar = true;\n  if (!w.skipSwitcher) w.skipSwitcher = true;\n  if (!w.minimized) w.minimized = true;\n}}\n\
function gameActive() {{\n  const a = workspace.activeWindow;\n  return !!a && /^steam_app_/i.test(String(a.resourceClass));\n}}\n\
function raise(w) {{\n  if (raised.indexOf(w) >= 0) return;\n  if (gameActive() && !URGENT.test(String(w.caption))) return;\n  raised.push(w);\n  if (w.skipTaskbar) w.skipTaskbar = false;\n  if (w.skipSwitcher) w.skipSwitcher = false;\n  if (w.minimized) w.minimized = false;\n  if (workspace.activeWindow !== w) workspace.activeWindow = w;\n}}\n\
function handle(w) {{\n  if (stopped || !isSteam(w)) return;\n  if (ALIVE) {{ hide(w); return; }}\n  const cap = String(w.caption);\n  if (cap === \"\") return;\n  if (KNOWN.indexOf(cap) >= 0) hide(w); else if (isPrompt(w)) raise(w);\n}}\n\
function watch(w) {{\n  if (hooked.indexOf(w) >= 0) return;\n  hooked.push(w);\n  for (const sig of SIGNALS) {{\n    if (w[sig] && w[sig].connect) {{ const f = () => handle(w); w[sig].connect(f); conns.push([w, sig, f]); }}\n  }}\n}}\n\
for (const w of workspace.windowList()) {{ watch(w); handle(w); }}\n\
const onAdded = (w) => {{ if (stopped) return; watch(w); handle(w); }};\nworkspace.windowAdded.connect(onAdded);\n\
const onRemoved = (w) => {{ let i = hooked.indexOf(w); if (i >= 0) hooked.splice(i, 1); i = raised.indexOf(w); if (i >= 0) raised.splice(i, 1); i = conns.findIndex((c) => c[0] === w); while (i >= 0) {{ conns.splice(i, 1); i = conns.findIndex((c) => c[0] === w); }} }};\n\
if (workspace.windowRemoved) workspace.windowRemoved.connect(onRemoved);\n{JS_WATCHDOG}"
    )
}

/// The one-shot that puts the Steam windows back on the taskbar and the switcher. They stay
/// minimised. Touches no other window.
pub fn unhide_script(service: &str) -> String {
    oneshot(
        service,
        "for (const w of workspace.windowList()) {\n  if (!isSteam(w)) continue;\n  if (w.skipTaskbar) w.skipTaskbar = false;\n  if (w.skipSwitcher) w.skipSwitcher = false;\n}\n",
    )
}

/// The one-shot that shows Steam: every Steam window is un-minimised and back on the taskbar, the
/// main windows are activated first and the pending dialogs (a transient window, a dialog, or a
/// normal window with a caption that is neither a [`KNOWN_CAPTIONS`] one nor a toast) after them,
/// so a dialog ends up in front. Helper windows are un-minimised but never activated.
pub fn show_script(service: &str) -> String {
    let known = known_captions();
    oneshot(
        service,
        &format!(
            "const KNOWN = [{known}];\n{JS_IS_PROMPT}const mains = [];\nconst dialogs = [];\nfor (const w of workspace.windowList()) {{\n  if (!isSteam(w)) continue;\n  if (w.skipTaskbar) w.skipTaskbar = false;\n  if (w.skipSwitcher) w.skipSwitcher = false;\n  if (w.minimized) w.minimized = false;\n  if (isPrompt(w)) dialogs.push(w); else if (KNOWN.indexOf(String(w.caption)) >= 0) mains.push(w);\n}}\nfor (const w of mains.concat(dialogs)) {{\n  if (!w.onAllDesktops && w.desktops.length > 0) workspace.currentDesktop = w.desktops[0];\n  workspace.activeWindow = w;\n}}\n"
        ),
    )
}

fn oneshot(service: &str, body: &str) -> String {
    assert!(
        service
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c)),
        "unsafe service name"
    );
    format!(
        "{JS_IS_STEAM}{body}callDBus(\"{service}\", \"{REPORT_PATH}\", \"{REPORT_IFACE}\", \"Report\", 2);\n"
    )
}

/// What [`SteamHide`] does to KWin. The real one talks D-Bus; tests use a recording fake.
pub trait HideBackend: Send {
    /// Replace the persistent hide script with `text` (unloading an older one first).
    fn load_hide(&mut self, text: &str) -> Result<(), String>;
    /// Unload the persistent hide script.
    fn unload_hide(&mut self) -> Result<(), String>;
    /// Run a one-shot script made by `build(service)`.
    fn run_oneshot(&mut self, build: fn(&str) -> String) -> Result<(), String>;
}

/// The real backend. `owner` is the connection that holds [`HIDE_BUS_NAME`] while the hide script
/// is loaded; it lives exactly as long as the hide is wanted, and the bus drops the name when it
/// closes, however that happens (unload, drop, a dead process).
#[derive(Default)]
struct Real {
    owner: Option<zbus::Connection>,
}

/// A connection that owns [`HIDE_BUS_NAME`] (a taken name is only logged: another console holds it,
/// and the script's watchdog then follows that one).
async fn hold_name() -> Result<zbus::Connection, String> {
    use zbus::fdo::RequestNameFlags;
    let c = zbus::Connection::session()
        .await
        .map_err(crate::activate::es)?;
    match c
        .request_name_with_flags(
            HIDE_BUS_NAME,
            RequestNameFlags::ReplaceExisting | RequestNameFlags::DoNotQueue,
        )
        .await
    {
        Ok(_) => {}
        Err(zbus::Error::NameTaken) => tracing::warn!("{HIDE_BUS_NAME} is held by another process"),
        Err(e) => return Err(crate::activate::es(e)),
    }
    Ok(c)
}

impl HideBackend for Real {
    fn load_hide(&mut self, text: &str) -> Result<(), String> {
        let text = text.to_owned();
        let owner = self.owner.take();
        let owner = crate::bus::block(async move {
            // the name is held before the script can ask for it
            let owner = match owner {
                Some(c) => c,
                None => hold_name().await?,
            };
            let path = script_file("steam-hide.js")?;
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            let c = zbus::Connection::session()
                .await
                .map_err(crate::activate::es)?;
            let s = crate::activate::scripting(&c).await?;
            let _ = s.unload_script(HIDE_SCRIPT_NAME).await;
            let id = s
                .load_script(
                    path.to_str().ok_or("script path is not UTF-8")?,
                    HIDE_SCRIPT_NAME,
                )
                .await
                .map_err(crate::activate::es)?;
            if id < 0 {
                let _ = s.unload_script(HIDE_SCRIPT_NAME).await;
                return Err("KWin refused to load the script".to_owned());
            }
            if let Err(e) = crate::activate::run_script(&c, id).await {
                let _ = s.unload_script(HIDE_SCRIPT_NAME).await;
                return Err(e);
            }
            Ok(owner)
        })?;
        self.owner = Some(owner);
        Ok(())
    }

    fn unload_hide(&mut self) -> Result<(), String> {
        // The name goes first and in every case: if the unload below fails, the script's watchdog
        // sees the name vanish and unhides by itself within a few seconds.
        let owner = self.owner.take();
        crate::bus::block(async move {
            if let Some(o) = owner {
                let _ = o.graceful_shutdown().await;
            }
            let c = zbus::Connection::session()
                .await
                .map_err(crate::activate::es)?;
            crate::activate::scripting(&c)
                .await?
                .unload_script(HIDE_SCRIPT_NAME)
                .await
                .map(|_| ())
                .map_err(crate::activate::es)
        })
    }

    fn run_oneshot(&mut self, build: fn(&str) -> String) -> Result<(), String> {
        KwinScript::run_named(ONESHOT_SCRIPT_NAME, "steam-oneshot.js", move |me| build(me))
        // the report of a one-shot is always "2" (done); a 0 would read as "no window"
    }
}

/// The console's runtime directory (`$XDG_RUNTIME_DIR/lutris-console`), created when missing.
fn script_file(file: &str) -> Result<std::path::PathBuf, String> {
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

struct Fake;

impl HideBackend for Fake {
    fn load_hide(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn unload_hide(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn run_oneshot(&mut self, _: fn(&str) -> String) -> Result<(), String> {
        Ok(())
    }
}

/// The hide state of the Steam client's windows. One per console.
pub struct SteamHide {
    backend: Box<dyn HideBackend>,
    /// What is loaded: `None` nothing, `Some(alive)` the script of that mode.
    loaded: Option<bool>,
    /// An unload failed: the script may still sit in KWin without its name (it releases itself
    /// within seconds). Not hiding, but the unload and the unhide are still owed.
    stale: bool,
    /// No load is tried before this (set after a failure).
    not_before: Option<Instant>,
}

impl Default for SteamHide {
    fn default() -> Self {
        Self::new()
    }
}

impl SteamHide {
    /// The real one, or a no-op one when desktop side effects must be faked (test mode, sandbox).
    pub fn new() -> SteamHide {
        if crate::fakes_required() {
            return Self::with_backend(Box::new(Fake));
        }
        Self::with_backend(Box::new(Real::default()))
    }

    /// With the given backend (tests).
    pub fn with_backend(backend: Box<dyn HideBackend>) -> SteamHide {
        SteamHide {
            backend,
            loaded: None,
            stale: false,
            not_before: None,
        }
    }

    /// Unload a hide script left behind by a crash and give the Steam windows back their taskbar
    /// entries. Call once at startup on a worker thread. Best effort.
    pub fn cleanup_leak() {
        let mut real = Real::default();
        if crate::fakes_required() {
            return;
        }
        if real.unload_hide().is_ok() {
            let _ = real.run_oneshot(unhide_script);
        }
    }

    /// Whether the hide script is loaded now.
    pub fn is_hiding(&self) -> bool {
        self.loaded.is_some()
    }

    /// Hide Steam (`active`) or stop hiding it. Idempotent: the script is loaded when hiding
    /// starts, replaced when `plugin_alive` changes, and unloaded when hiding stops (followed by a
    /// one-shot that puts Steam's windows back on the taskbar; they stay minimised). A failed load
    /// is retried by the next call after two seconds.
    pub fn set(&mut self, active: bool, plugin_alive: bool) {
        if active {
            if self.loaded == Some(plugin_alive) {
                return;
            }
            if self.not_before.is_some_and(|t| Instant::now() < t) {
                return;
            }
            match self.backend.load_hide(&hide_script(plugin_alive)) {
                Ok(()) => {
                    self.loaded = Some(plugin_alive);
                    self.stale = false;
                    self.not_before = None;
                }
                Err(e) => {
                    tracing::warn!("steam hide script not loaded: {e}");
                    self.not_before = Some(Instant::now() + RETRY_AFTER);
                }
            }
        } else {
            if self.loaded.is_none() && !self.stale {
                self.not_before = None;
                return;
            }
            if self.not_before.is_some_and(|t| Instant::now() < t) {
                return;
            }
            self.stop();
        }
    }

    fn stop(&mut self) {
        if let Err(e) = self.backend.unload_hide() {
            // The name is already gone (unload_hide drops it first), so the script may release
            // itself: forget the load, so the next set(true, ..) loads and takes the name again,
            // and set(false, ..) still unhides through the one-shot.
            tracing::warn!("steam hide script not unloaded: {e}");
            self.loaded = None;
            self.stale = true;
            self.not_before = Some(Instant::now() + RETRY_AFTER);
            return;
        }
        self.loaded = None;
        self.stale = false;
        self.not_before = None;
        if let Err(e) = self.backend.run_oneshot(unhide_script) {
            tracing::warn!("steam windows not unhidden: {e}");
        }
    }

    /// Stop hiding and bring Steam's windows to the front, dialogs last so they end on top. Use it
    /// when the user has to deal with something in Steam itself.
    pub fn show_steam(&mut self) {
        if self.loaded.is_some() || self.stale {
            match self.backend.unload_hide() {
                Ok(()) => {
                    self.loaded = None;
                    self.stale = false;
                    self.not_before = None;
                }
                Err(e) => {
                    // the name is gone: forget the load so set(true, ..) loads afresh
                    tracing::warn!("steam hide script not unloaded: {e}");
                    self.loaded = None;
                    self.stale = true;
                    self.not_before = Some(Instant::now() + RETRY_AFTER);
                }
            }
        }
        if let Err(e) = self.backend.run_oneshot(show_script) {
            tracing::warn!("steam not shown: {e}");
        }
    }
}

#[cfg(test)]
pub(crate) mod testkit {
    //! Runs generated KWin scripts under node against a fake `workspace`.
    use serde_json::{Value, json};

    const HARNESS: &str = r#"
const spec = JSON.parse(process.env.WINS);
const dbus = [];
const pending = [];
function callDBus(...a) { dbus.push(a); if (typeof a[a.length - 1] === "function") pending.push(a[a.length - 1]); }
const timers = [];
class QTimer {
  constructor() { this.interval = 0; this.active = false; const hs = []; this.timeout = { connect: (f) => hs.push(f) }; this._hs = hs; timers.push(this); }
  start() { this.active = true; }
  stop() { this.active = false; }
}
// one poll of the watchdog: the timers fire, then the bus answers every pending NameHasOwner
function tick(has) { timers.filter((t) => t.active).forEach((t) => t._hs.forEach((f) => f())); pending.splice(0).forEach((f) => f(has)); }
const disconnected = [];
function mk(o) {
  const w = Object.assign({ minimized: false, skipTaskbar: false, skipSwitcher: false, normalWindow: true, dialog: false,
    transientFor: null, pid: 1, resourceName: "", resourceClass: "", caption: "", desktops: [1], onAllDesktops: true }, o);
  for (const n of ["captionChanged", "minimizedChanged", "windowClassChanged"]) {
    let hs = [];
    w[n] = { connect: (f) => hs.push(f), disconnect: (f) => { hs = hs.filter((g) => g !== f); disconnected.push(n); }, emit: () => hs.forEach((f) => f(w)) };
  }
  return w;
}
const wins = spec.map(mk);
const added = [];
const activations = [];
let active = wins.find((w) => w._active) || null;
const workspace = {
  windowList: () => wins.slice(),
  get activeWindow() { return active; },
  set activeWindow(w) { active = w; activations.push(wins.indexOf(w)); },
  currentDesktop: 1,
  windowAdded: { connect: (f) => added.push(f), disconnect: (f) => { const i = added.indexOf(f); if (i >= 0) added.splice(i, 1); } },
  windowRemoved: { connect: () => {}, disconnect: () => {} },
};
function addWindow(o) { const w = mk(o); wins.push(w); added.forEach((f) => f(w)); return w; }
"#;

    /// `None` when node is not installed (the caller skips).
    pub fn node_available() -> bool {
        std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    }

    /// Runs `script` then `after` (JS that may call `addWindow(..)` and use `wins`) against windows
    /// `wins` (objects with the fields of the harness). Returns
    /// `{wins: [{minimized, skipTaskbar, skipSwitcher}], active: index|-1, activations: [..], dbus: [..]}`.
    pub fn run(script: &str, wins: Value, after: &str) -> Value {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("t.js");
        let src = format!(
            "{HARNESS}\n{script}\n{after}\nconsole.log(JSON.stringify({{ wins: wins.map(w => ({{ minimized: w.minimized, skipTaskbar: w.skipTaskbar, skipSwitcher: w.skipSwitcher }})), active: wins.indexOf(active), activations, dbus }}));\n"
        );
        std::fs::write(&file, src).unwrap();
        let out = std::process::Command::new("node")
            .arg(&file)
            .env("WINS", wins.to_string())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "node failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("bad output {e}: {}", String::from_utf8_lossy(&out.stdout)))
    }

    /// Only the syntax of `script` (it must parse as a script with top-level `const`).
    pub fn syntax_ok(script: &str) -> bool {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("s.js");
        std::fs::write(&file, script).unwrap();
        std::process::Command::new("node")
            .arg("--check")
            .arg(&file)
            .output()
            .is_ok_and(|o| o.status.success())
    }

    /// A Steam client window.
    pub fn steam(caption: &str) -> Value {
        json!({"resourceClass": "steam", "resourceName": "steam", "caption": caption, "pid": 100})
    }
}

#[cfg(test)]
#[path = "steam_hide_tests.rs"]
mod tests;
