//! The web browser app's helper (`lco_core::browser`): the console's end of its socket, what it
//! reports, and the right stick scrolling the page while the browser is in front.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::browser::{self, bar, link};
use std::sync::Mutex;

/// The socket the native host connects to: one per console, closed at exit
/// ([`close_at_exit`]).
static LINK: Mutex<Option<link::Link>> = Mutex::new(None);

/// The state last written for the in-game overlay's browser bar ([`bar::state_path`]): an unchanged
/// one is not written again.
static SHARED: Mutex<Option<link::State>> = Mutex::new(None);

/// The active tab and its zoom at the last state: a new zoom of the same tab is shown in a notice.
static ZOOM: Mutex<(i64, f32)> = Mutex::new((0, 0.0));

/// How long the page's Enter waits after the keys before it, so that they are in the field first.
const ENTER_AFTER_MS: u64 = 120;
/// How long a notice of the browser stands.
const NOTICE_MS: u32 = 2500;
/// How long the button hints stand, once a browser started.
const HINTS_MS: u32 = 7000;
/// How long after the helper connected the hints wait for the browser to be in front.
const HINTS_AFTER_MS: u64 = 2500;

thread_local! {
    /// The scroll speed last sent (the UI thread's): a held stick sends nothing new.
    static SCROLL: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
}

/// Listens for the helper, once (a second call does nothing). A console that is still shutting
/// down may hold the socket: the helper then talks to nobody until the next start of the browser.
pub(super) fn ensure() {
    let mut g = LINK.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_some() {
        return;
    }
    let path = browser::sock_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // a strip a console before this one left on does not show
    if let Err(e) = lco_core::guide::Strip::off().write(&lco_core::guide::strip_path()) {
        tracing::debug!("browser: tab strip not reset: {e}");
    }
    match link::Link::start(&path, Box::new(link::from_browser_app), Box::new(told)) {
        Ok(l) => *g = Some(l),
        Err(e) => tracing::warn!("browser helper: no socket at {}: {e}", path.display()),
    }
}

/// How long the helper of a browser that has a window may take to say its first word.
const HELPER_COMES: std::time::Duration = std::time::Duration::from_secs(45);

/// The version of the helper that the browser was started with (the version of its files, [`browser::ext_version`]).
static EXPECTED: Mutex<Option<String>> = Mutex::new(None);

/// The browser was asked to start with these files. When it runs and their helper says nothing, they did not do their work
/// (docs/components.md).
pub(super) fn expect(set: &lco_web::Set) {
    let v = browser::ext_version(set);
    *EXPECTED.lock().unwrap_or_else(|e| e.into_inner()) = Some(v.clone());
    slint::Timer::single_shot(HELPER_COMES, move || {
        let waits = EXPECTED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_deref()
            == Some(&*v);
        if waits {
            post(|h| h.browser_helper_missing());
        }
    });
}

/// The helper of these files is there.
fn came(v: &str) {
    let mut g = EXPECTED.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_deref() == Some(v) {
        *g = None;
        post(|h| h.parts_worked(lco_parts::parts::BROWSER));
    }
}

/// What the helper said: in the log, and the state in a file for the overlay's browser bar (the
/// theme gets it with theme API 1.16).
fn told(ev: &link::Event, st: &link::State) {
    if matches!(
        ev,
        link::Event::Connected | link::Event::Gone | link::Event::State(_)
    ) {
        share(st);
    }
    if let link::Event::State(_) = ev
        && let Some(z) = zoom_changed(st)
    {
        post(move |h| h.browser_notice(format!("Zoom {z}%"), "zoom"));
    }
    match ev {
        link::Event::Connected => {
            tracing::info!("browser helper: connected");
            *ZOOM.lock().unwrap_or_else(|e| e.into_inner()) = (0, 0.0);
            // the browser has just started: once it is in front, what the buttons do
            post(|h| {
                let me = Rc::downgrade(h);
                slint::Timer::single_shot(
                    std::time::Duration::from_millis(HINTS_AFTER_MS),
                    move || {
                        if let Some(h) = me.upgrade() {
                            h.browser_hints();
                        }
                    },
                );
            });
        }
        link::Event::Gone => {
            tracing::info!("browser helper: gone");
            post(|h| h.browser_strip_off());
        }
        link::Event::Hello(v) => {
            tracing::info!("browser helper: version {v}");
            came(v);
        }
        link::Event::State(_) => {
            let title = st.active_tab().map(|t| t.title.as_str()).unwrap_or("");
            tracing::debug!("browser helper: {} tabs, front: {title:?}", st.tabs.len());
        }
        link::Event::Reply { re, ok, err } => {
            if !ok {
                tracing::warn!("browser helper: command {re} failed: {err}");
            }
        }
        // the user clicked a field of the page (the state with it came first): the keyboard
        link::Event::Field => {
            tracing::info!("browser helper: a page field was clicked");
            post(|h| {
                if h.browser_in_front() {
                    h.overlay_open_on(lco_core::guide::PAGE_BROWSER_KEYS);
                }
            });
        }
        link::Event::Download(how, name) => {
            tracing::info!("browser helper: download {how:?}: {name:?}");
            let (how, name) = (*how, name.clone());
            post(move |h| h.browser_download(how, &name));
        }
        // 1.32: Nexus Mods' "mod manager download": the link carries the site's key, so it is not logged
        link::Event::Nxm(url) => {
            tracing::info!("browser helper: an nxm link from the page");
            let url = url.clone();
            post(move |h| h.nexus_nxm(url));
        }
    }
}

/// The zoom in percent when the active tab is the same as at the last state and its zoom changed.
fn zoom_changed(st: &link::State) -> Option<u32> {
    let mut g = ZOOM.lock().unwrap_or_else(|e| e.into_inner());
    let was = std::mem::replace(&mut *g, (st.active, st.zoom));
    (was.0 == st.active && was.1 > 0.0 && st.zoom > 0.0 && (was.1 - st.zoom).abs() > 0.001)
        .then(|| (st.zoom * 100.0).round() as u32)
}

/// The page keyboard's Enter, soon (after the keys before it): a real key press through the pad's
/// keyboard (InputPlumber), else the helper's own Enter in the page.
pub(super) fn enter_soon() {
    let spawned = std::thread::Builder::new()
        .name("lco-web-enter".into())
        .spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(ENTER_AFTER_MS));
            if let Err(e) = lco_desktop::inputplumber::tap_key("KeyEnter") {
                tracing::info!("browser: Enter through the page ({e})");
                send(&link::Cmd::Edit {
                    op: link::Edit::Enter,
                });
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("browser: no thread for Enter: {e}");
    }
}

/// Writes the state for the overlay, when it changed.
fn share(st: &link::State) {
    let mut g = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref() == Some(st) {
        return;
    }
    match bar::write_state(&bar::state_path(), st) {
        Ok(()) => *g = Some(st.clone()),
        Err(e) => tracing::debug!("browser helper: state not written: {e}"),
    }
}

/// The tab before (`-1`) or after (`1`) the active one, as the browser's state last said, to the
/// front (LB / RB); false when there is none that side (past the first or the last) or no helper.
pub(super) fn turn_tab(by: i64) -> bool {
    let st = SHARED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(tab) = st.and_then(|s| s.tab_beside(by)) else {
        return false;
    };
    if !send(&link::Cmd::TabSelect { tab }) {
        tracing::info!("browser: tab {tab} not selected (no helper)");
        return false;
    }
    true
}

/// Sends a command to the helper (false: none connected).
pub(super) fn send(cmd: &link::Cmd) -> bool {
    LINK.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|l| l.send(cmd))
}

/// At exit: the socket file goes when it is still ours, and the state file when this console wrote
/// one.
pub(super) fn close_at_exit() {
    let l = LINK.lock().ok().and_then(|mut g| g.take());
    if let Some(l) = l {
        l.close();
    }
    if SHARED.lock().ok().and_then(|mut g| g.take()).is_some() {
        let _ = std::fs::remove_file(bar::state_path());
    }
    let _ = std::fs::remove_file(lco_core::guide::strip_path());
}

/// The key of the browser app's tile.
pub(super) fn browser_key() -> String {
    format!("{}{}", lco_core::apps::KEY_PREFIX, link::APP_ID)
}

impl Live {
    /// The browser is there for a while and its helper is not: tabs, the keyboard and scrolling do not work.
    fn browser_helper_missing(self: &Rc<Live>) {
        *EXPECTED.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if self.running_keys().contains(&browser_key()) {
            tracing::warn!("browser helper: it did not come");
            let why = "its helper did not answer from inside the browser";
            self.parts_failed(lco_parts::parts::BROWSER, why);
        }
    }

    /// A notice over the browser, when it is in front.
    pub(super) fn browser_notice(&self, text: String, icon: &str) {
        if self.browser_in_front() {
            self.notice(&lco_core::guide::Notice::new(text, icon, "info", NOTICE_MS));
        }
    }

    /// A download of the browser started, finished or failed (a kiosk browser shows nothing).
    pub(super) fn browser_download(&self, how: link::Download, name: &str) {
        let name = if name.is_empty() { "a file" } else { name };
        let (text, kind) = match how {
            link::Download::Started => (format!("Downloading {name}"), "busy"),
            link::Download::Done => (format!("{name} is in Downloads"), "ok"),
            link::Download::Failed => (format!("{name} did not download"), "error"),
        };
        if self.browser_in_front() {
            self.notice(&lco_core::guide::Notice::new(
                text, "download", kind, NOTICE_MS,
            ));
        }
    }

    /// What the buttons do in the browser, once after it started (when it is in front).
    pub(super) fn browser_hints(&self) {
        if self.browser_in_front() {
            // (its own long time, and no sound: nothing happened)
            let n = lco_core::guide::Notice::new(bar::HINTS, "pad", "info", HINTS_MS);
            self.notice_waiting(&n);
        }
    }

    /// The right stick moved while the console is not in front: when the browser app owns the
    /// pads, it scrolls the page (the helper eases it). Anything else stops a scroll under way.
    pub(super) fn web_stick(&self, x: f32, y: f32) {
        if (x, y) == (0.0, 0.0) && SCROLL.get() == (0.0, 0.0) {
            return;
        }
        let a = layout_apply::active();
        let ours = !a.ui_front && !a.overlay_open && a.game.as_deref() == Some(&*browser_key());
        let speed = if ours {
            link::scroll_speed(x, y)
        } else {
            (0.0, 0.0)
        };
        if SCROLL.get() == speed {
            return;
        }
        // a speed that did not reach the helper is sent again with the next move
        if send(&link::Cmd::Scroll {
            vx: speed.0,
            vy: speed.1,
        }) || speed == (0.0, 0.0)
        {
            SCROLL.set(speed);
        }
    }
}
