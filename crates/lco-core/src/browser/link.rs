//! The console's side of the browser helper: a socket the native host connects to
//! ([`super::sock_path`]), what the helper last reported ([`State`]) and the commands the console
//! sends it ([`Cmd`]).
//!
//! One host at a time is served: a newer connection replaces the older one. Only a process of this
//! user whose parent chain holds the browser app's main process may connect ([`from_browser_app`]),
//! on top of the socket's own 0600 mode in the private runtime folder.
//! SPDX-License-Identifier: GPL-3.0-only

use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::guide_sound::SockId;

/// The app id the helper belongs to.
pub const APP_ID: &str = "browser";

/// The most tabs kept from one report.
pub const MAX_TABS: usize = 200;

/// The longest title and address kept (in characters).
pub const MAX_TEXT: usize = 2048;

/// The longest line taken from the host.
const MAX_LINE: usize = super::MAX_FROM_BROWSER;

/// One tab, as the helper reports it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tab {
    /// The browser's tab id.
    pub id: i64,
    /// The page's title.
    pub title: String,
    /// The page's web address.
    pub url: String,
    /// The page is loading.
    pub loading: bool,
    /// 0 to 1: how far the page's load has come.
    pub progress: f32,
    /// The page failed to load.
    pub error: bool,
    /// The page can go back.
    pub back: bool,
    /// The page can go forward.
    pub forward: bool,
    /// It plays sound.
    pub audible: bool,
    /// An element of the page is fullscreen (a video).
    pub fullscreen: bool,
    /// Its icon's web address (`""`: none).
    pub icon: String,
}

/// What the console knows of the browser through its helper (also what the in-game overlay reads of it,
/// [`super::bar::state_path`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// A helper is connected.
    pub connected: bool,
    /// The tabs, in the browser's order.
    pub tabs: Vec<Tab>,
    /// The active tab's id (-1: none).
    pub active: i64,
    /// A text field has focus in the active tab.
    pub text: bool,
    /// That field is a password field (its text is shown as dots).
    pub secret: bool,
    /// The field that was clicked last, while it has focus (the keyboard opens on it).
    pub field: Option<Field>,
    /// The active tab's zoom (1: 100 %; 0: not known).
    pub zoom: f32,
}

/// A text field of the page that was clicked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    /// A password field: its text is never sent.
    pub secret: bool,
    /// It takes more than one line (a text area, an editable box): Enter adds a line.
    pub multiline: bool,
    /// Its text when the click came (`""` for a password field and an editable box).
    pub value: String,
    /// Where its cursor was, in chars.
    pub caret: usize,
}

/// What became of a download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Download {
    /// It started (it has its file name).
    Started,
    /// It is saved.
    Done,
    /// It stopped with an error.
    Failed,
}

/// An edit of the focused field of the page, done there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edit {
    /// Erase the char before the cursor (or the selection).
    Backspace,
    /// Erase the char after the cursor.
    Delete,
    /// The cursor one char back.
    Left,
    /// The cursor one char on.
    Right,
    /// Erase the whole text.
    Clear,
    /// What Enter does there (only when no real Enter key could be pressed).
    Enter,
}

impl State {
    /// The active tab.
    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active)
    }
    /// The id of the tab `by` places from the active one (-1: the one before, 1: the one after);
    /// none past the first or the last tab, or with no active tab.
    pub fn tab_beside(&self, by: i64) -> Option<i64> {
        let at = self.tabs.iter().position(|t| t.id == self.active)? as i64;
        let to = usize::try_from(at + by).ok()?;
        self.tabs.get(to).map(|t| t.id)
    }
}

/// What a line from the helper says.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A host connected (the state starts empty until the helper reports).
    Connected,
    /// The host went (the state is empty again).
    Gone,
    /// The helper started (its version).
    Hello(String),
    /// A whole new state (`connected` is left to the link).
    State(State),
    /// A text field of the active tab was clicked; the state before this event describes it.
    Field,
    /// A download started, ended or failed: what became of it and its file's name.
    Download(Download, String),
    /// 1.32: the page fired an `nxm://` link (Nexus Mods' "mod manager download" button): the link as the page wrote
    /// it, cut to [`MAX_TEXT`]. It carries the site's download key: never log it.
    Nxm(String),
    /// The answer to a command that carried an id.
    Reply {
        /// The command's id.
        re: u64,
        /// It was carried out.
        ok: bool,
        /// Why not (`""` when it was).
        err: String,
    },
}

#[derive(Deserialize)]
struct Raw {
    ev: Option<String>,
    re: Option<u64>,
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    err: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    tabs: Vec<Tab>,
    #[serde(default = "no_tab")]
    active: i64,
    #[serde(default)]
    text: bool,
    #[serde(default)]
    secret: bool,
    #[serde(default)]
    field: Option<Field>,
    #[serde(default)]
    zoom: f32,
    #[serde(default)]
    state: Option<Download>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    url: String,
}

fn no_tab() -> i64 {
    -1
}

fn clip(s: &mut String, n: usize) {
    if let Some((i, _)) = s.char_indices().nth(n) {
        s.truncate(i);
    }
}

/// Reads one line from the helper (`None`: not a message the console knows). What the page wrote
/// (titles, addresses) is cut to [`MAX_TEXT`] and the tabs to [`MAX_TABS`].
pub fn parse_event(line: &str) -> Option<Event> {
    let raw: Raw = serde_json::from_str(line).ok()?;
    if let Some(re) = raw.re {
        return Some(Event::Reply {
            re,
            ok: raw.ok,
            err: raw.err,
        });
    }
    match raw.ev.as_deref()? {
        "hello" => Some(Event::Hello(raw.version)),
        "state" => {
            let mut tabs = raw.tabs;
            tabs.truncate(MAX_TABS);
            for t in &mut tabs {
                clip(&mut t.title, MAX_TEXT);
                clip(&mut t.url, MAX_TEXT);
                clip(&mut t.icon, MAX_TEXT);
                t.progress = if t.progress.is_finite() {
                    t.progress.clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
            let field = raw.field.filter(|_| raw.text).map(|mut f| {
                if f.secret {
                    f.value.clear();
                }
                clip(&mut f.value, MAX_TEXT);
                f.caret = f.caret.min(f.value.chars().count());
                f
            });
            Some(Event::State(State {
                connected: true,
                tabs,
                active: raw.active,
                text: raw.text,
                secret: raw.text && raw.secret,
                field,
                zoom: if raw.zoom.is_finite() {
                    raw.zoom.clamp(0.0, 10.0)
                } else {
                    0.0
                },
            }))
        }
        "field" => Some(Event::Field),
        "download" => {
            let mut name = raw.name;
            clip(&mut name, MAX_TEXT);
            Some(Event::Download(raw.state?, name))
        }
        "nxm" => {
            let mut url = raw.url;
            clip(&mut url, MAX_TEXT);
            (!url.is_empty()).then_some(Event::Nxm(url))
        }
        _ => None,
    }
}

/// A command for the helper (the in-game overlay sends them through the console, [`super::bar::datagram`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Cmd {
    /// Send the whole state again.
    State,
    /// Open a web address in the active tab (http and https only).
    Go {
        /// The address.
        url: String,
    },
    /// The active tab goes back a page.
    Back,
    /// The active tab goes forward a page.
    Forward,
    /// The active tab loads its page again.
    Reload,
    /// The active tab stops loading.
    Stop,
    /// A new tab (its page, else the browser's new tab page).
    TabNew {
        /// The page to open.
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    /// Make a tab the active one.
    TabSelect {
        /// The tab's id.
        tab: i64,
    },
    /// Close a tab (`None`: the active one). The last tab goes to `home` instead, when given.
    TabClose {
        /// The tab's id.
        #[serde(skip_serializing_if = "Option::is_none")]
        tab: Option<i64>,
        /// Where the last tab goes instead of closing.
        #[serde(skip_serializing_if = "Option::is_none")]
        home: Option<String>,
    },
    /// Type text into the focused field.
    InsertText {
        /// The text.
        text: String,
    },
    /// Edit the focused field there (erase, move the cursor, clear, enter).
    Edit {
        /// What to do.
        op: Edit,
    },
    /// Scroll the page at this speed (pixels a second; 0, 0 stops).
    Scroll {
        /// Across (right is positive).
        vx: f32,
        /// Down (down is positive).
        vy: f32,
    },
    /// Zoom in (1), out (-1) or back to 100 % (0).
    Zoom {
        /// 1, -1 or 0.
        step: i32,
    },
}

/// The fastest the right stick scrolls, in pixels a second.
pub const SCROLL_MAX: f32 = 3200.0;

/// The right stick's position (each -1 to 1, dead zone already taken out; y down is positive) as a
/// scroll speed: the square of the push, in 16 steps, so a small change of a held stick sends
/// nothing new.
pub fn scroll_speed(x: f32, y: f32) -> (f32, f32) {
    let f = |v: f32| {
        if !v.is_finite() {
            return 0.0;
        }
        let q = (v.clamp(-1.0, 1.0) * 16.0).round() / 16.0;
        q * q.abs() * SCROLL_MAX
    };
    (f(x), f(y))
}

/// Reads the `/proc/<pid>/cmdline` of a process as its arguments.
fn cmdline(pid: u32) -> Option<Vec<String>> {
    let b = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    Some(
        b.split(|c| *c == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect(),
    )
}

/// The parent of a process (`None` for 0, 1 and processes that are gone).
fn parent(pid: u32) -> Option<u32> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // the name in brackets may hold spaces and brackets: the fields come after its last ')'
    let rest = &s[s.rfind(')')? + 1..];
    let ppid: u32 = rest.split_whitespace().nth(1)?.parse().ok()?;
    (ppid > 1).then_some(ppid)
}

/// A process started by the browser app: one of its first four ancestors is the app's main browser
/// process (Brave starts native hosts itself).
pub fn from_browser_app(pid: u32) -> bool {
    let mut p = parent(pid);
    for _ in 0..4 {
        let Some(q) = p else {
            return false;
        };
        if cmdline(q).is_some_and(|a| crate::apps::main_of(&a) == Some(APP_ID)) {
            return true;
        }
        p = parent(q);
    }
    false
}

/// The pid and uid of the process at the other end of `s`.
fn peer(s: &UnixStream) -> Option<(u32, u32)> {
    let c = nix::sys::socket::getsockopt(s, nix::sys::socket::sockopt::PeerCredentials).ok()?;
    Some((u32::try_from(c.pid()).ok()?, c.uid()))
}

/// Who may connect: a check of the peer's pid (tests give their own).
pub type PeerCheck = Box<dyn Fn(u32) -> bool + Send + Sync>;

/// What the link tells its owner: the state after every change, and answers.
pub type OnEvent = Box<dyn Fn(&Event, &State) + Send + Sync>;

struct Inner {
    /// The connection to the current host, with its number.
    conn: Mutex<Option<(u64, UnixStream)>>,
    state: Mutex<State>,
    serial: AtomicU64,
    on: OnEvent,
    check: PeerCheck,
}

/// The console's link to the helper. Dropping it leaves the threads running; [`Link::close`] unlinks
/// the socket file.
pub struct Link {
    inner: Arc<Inner>,
    path: PathBuf,
    id: SockId,
}

/// A host is listening at `path` already (another console).
fn is_live(path: &Path) -> bool {
    UnixStream::connect(path).is_ok()
}

/// Binds the listening socket at `path` like [`crate::guide_sound::bind`]: private (0600), a stale
/// file replaced, a live one (another console) left alone (`AddrInUse`).
pub fn bind(path: &Path) -> io::Result<(UnixListener, SockId)> {
    let in_use = || {
        io::Error::new(
            io::ErrorKind::AddrInUse,
            "another console owns the browser socket",
        )
    };
    if is_live(path) {
        return Err(in_use());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.new", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let l = UnixListener::bind(&tmp)?;
    let made = (|| {
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        match std::fs::hard_link(&tmp, path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if is_live(path) {
                    return Err(in_use());
                }
                std::fs::remove_file(path)?;
                std::fs::hard_link(&tmp, path)?;
            }
            Err(e) => return Err(e),
        }
        SockId::of(path).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "socket vanished"))
    })();
    let _ = std::fs::remove_file(&tmp);
    made.map(|id| (l, id))
}

impl Link {
    /// Listens at `path` (see [`bind`]) and serves hosts that pass `check` in a thread of its own.
    /// `on` runs on that thread (or the host's) after each change.
    pub fn start(path: &Path, check: PeerCheck, on: OnEvent) -> io::Result<Link> {
        let (listener, id) = bind(path)?;
        let inner = Arc::new(Inner {
            conn: Mutex::new(None),
            state: Mutex::new(State::default()),
            serial: AtomicU64::new(0),
            on,
            check,
        });
        let i = inner.clone();
        std::thread::Builder::new()
            .name("lco-browser-link".into())
            .spawn(move || {
                for s in listener.incoming() {
                    match s {
                        Ok(s) => accept(&i, s),
                        Err(e) => tracing::warn!("browser link: accept: {e}"),
                    }
                }
            })?;
        Ok(Link {
            inner,
            path: path.to_path_buf(),
            id,
        })
    }

    /// What the helper last reported.
    pub fn state(&self) -> State {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Sends a command to the helper (false: no helper connected, or it could not be written).
    pub fn send(&self, cmd: &Cmd) -> bool {
        send(&self.inner, cmd, None)
    }

    /// Sends a command that the helper answers with an [`Event::Reply`] carrying `id`.
    pub fn send_with_id(&self, cmd: &Cmd, id: u64) -> bool {
        send(&self.inner, cmd, Some(id))
    }

    /// Removes the socket file when it is still the one this link made (at exit).
    pub fn close(&self) {
        crate::guide_sound::unlink_if_ours(&self.path, self.id);
    }
}

fn send(inner: &Inner, cmd: &Cmd, id: Option<u64>) -> bool {
    let Ok(mut v) = serde_json::to_value(cmd) else {
        return false;
    };
    if let Some(id) = id {
        v["id"] = id.into();
    }
    let mut line = v.to_string();
    line.push('\n');
    let mut g = inner.conn.lock().unwrap_or_else(|e| e.into_inner());
    let Some((_, s)) = g.as_mut() else {
        return false;
    };
    if s.write_all(line.as_bytes()).is_ok() {
        return true;
    }
    let _ = s.shutdown(std::net::Shutdown::Both);
    *g = None;
    false
}

fn set_state(inner: &Inner, ev: &Event, f: impl FnOnce(&mut State)) {
    let st = {
        let mut g = inner.state.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut g);
        g.clone()
    };
    (inner.on)(ev, &st);
}

fn accept(inner: &Arc<Inner>, s: UnixStream) {
    let me = nix::unistd::getuid().as_raw();
    match peer(&s) {
        Some((pid, uid)) if uid == me && (inner.check)(pid) => {}
        who => {
            tracing::warn!("browser link: refused a connection from {who:?}");
            let _ = s.shutdown(std::net::Shutdown::Both);
            return;
        }
    }
    let Ok(r) = s.try_clone() else {
        return;
    };
    let n = inner.serial.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some((_, old)) = inner
        .conn
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace((n, s))
    {
        let _ = old.shutdown(std::net::Shutdown::Both);
    }
    set_state(inner, &Event::Connected, |st| {
        *st = State {
            connected: true,
            active: -1,
            ..State::default()
        };
    });
    send(inner, &Cmd::State, None);
    let i = inner.clone();
    let spawned = std::thread::Builder::new()
        .name("lco-browser-host".into())
        .spawn(move || serve(&i, n, r));
    if let Err(e) = spawned {
        tracing::warn!("browser link: no thread: {e}");
    }
}

/// Reads the host's lines until it goes; then, when it is still the current host, the state is
/// emptied.
fn serve(inner: &Inner, n: u64, s: UnixStream) {
    let mut r = io::BufReader::new(s);
    while let Ok(Some(line)) = super::read_line(&mut r, MAX_LINE) {
        let Some(ev) = std::str::from_utf8(&line).ok().and_then(parse_event) else {
            continue;
        };
        match &ev {
            Event::State(new) => set_state(inner, &ev, |st| *st = new.clone()),
            _ => set_state(inner, &ev, |_| {}),
        }
    }
    let mut g = inner.conn.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_some_and(|(m, _)| *m == n) {
        *g = None;
        drop(g);
        set_state(inner, &Event::Gone, |st| *st = State::default());
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
