//! The console's side of the radial menu overlay: line JSON on a stream socket
//! (`$XDG_RUNTIME_DIR/lutris-console/radial.sock`), console to overlay only. The overlay process (the
//! console's own binary, `--overlay --radial`) listens there; the console starts it on the first arm of a
//! menu and connects when a menu is shown. Socket loss is reported by [`Client::send`] returning false, and
//! the overlay closes and unmaps by itself when the stream ends. SPDX-License-Identifier: GPL-3.0-only
//!
//! Lines (design section 6):
//! `{"op":"open","menu":{"name","entries":[{"label"}],"center_cancel","size","opacity"},"output":"DP-1"}`,
//! `{"op":"sel","i":3|null}`, `{"op":"fire","i":3}`, `{"op":"close"}`.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

/// What the overlay needs to draw one menu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MenuSpec {
    /// The menu's name (shown in the centre while nothing is selected).
    pub name: String,
    /// One per slice, slice 0 on top, clockwise.
    pub entries: Vec<EntrySpec>,
    /// Stick near the centre selects nothing: the centre is drawn as the cancel zone.
    pub center_cancel: bool,
    /// Fraction of the output's shorter side.
    pub size: f32,
    /// 0.3 to 1.0.
    pub opacity: f32,
}

/// One slice.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EntrySpec {
    /// The text of the slice.
    pub label: String,
}

/// One message to the overlay.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// Show a menu (on `output`, a connector name such as `DP-1`, when known).
    Open {
        /// The menu.
        menu: MenuSpec,
        /// The connector of the game's window, if known.
        output: Option<String>,
    },
    /// The selected slice changed (None: nothing, the cancel zone).
    Sel(Option<u8>),
    /// Slice `i` was chosen: the overlay flashes it for 120 ms, then closes.
    Fire(u8),
    /// Close without choosing.
    Close,
}

#[derive(Serialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Wire<'a> {
    Open {
        menu: &'a MenuSpec,
        #[serde(skip_serializing_if = "Option::is_none")]
        output: &'a Option<String>,
    },
    Sel {
        i: Option<u8>,
    },
    Fire {
        i: u8,
    },
    Close,
}

impl Msg {
    /// The line (without the newline).
    pub fn to_line(&self) -> String {
        let w = match self {
            Msg::Open { menu, output } => Wire::Open { menu, output },
            Msg::Sel(i) => Wire::Sel { i: *i },
            Msg::Fire(i) => Wire::Fire { i: *i },
            Msg::Close => Wire::Close,
        };
        serde_json::to_string(&w).unwrap_or_default()
    }
}

/// The socket the overlay listens on.
pub fn socket_path() -> PathBuf {
    let d = lco_core::guide::runtime_dir();
    d.parent()
        .map_or_else(|| d.clone(), PathBuf::from)
        .join("radial.sock")
}

/// How long [`Client::send`] keeps trying to connect to a process that was just started.
const CONNECT_WAIT: Duration = Duration::from_millis(400);

/// The connection and the child it started.
pub struct Client {
    path: PathBuf,
    inner: Mutex<Inner>,
}

impl Default for Client {
    fn default() -> Self {
        Client::new()
    }
}

#[derive(Default)]
struct Inner {
    stream: Option<UnixStream>,
    child: Option<std::process::Child>,
}

impl Client {
    /// A client of the overlay's socket that has not started anything.
    pub fn new() -> Client {
        Client::at(socket_path())
    }

    /// A client of the socket at `path` (tests).
    pub fn at(path: PathBuf) -> Client {
        Client {
            path,
            inner: Mutex::default(),
        }
    }

    /// Starts the radial overlay process unless one is running (the first arm of a menu calls this, so the
    /// process has compiled its menu view by the time the menu is shown). Does not wait for it.
    pub fn ensure_started(&self) {
        if crate::fakes_required() {
            return;
        }
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let alive = match g.child.as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        };
        if alive || connect(&self.path).is_some() {
            return;
        }
        g.child = spawn_overlay();
    }

    /// Sends one message; false when the overlay cannot be reached (not started yet, or gone: the next call
    /// connects again, and starts the process again when it ended).
    pub fn send(&self, m: &Msg) -> bool {
        let line = m.to_line() + "\n";
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = g.stream.as_mut() {
            if s.write_all(line.as_bytes()).is_ok() {
                return true;
            }
            g.stream = None;
        }
        // Only an open needs the overlay; a sel or close for a menu it never saw has no one to hear it.
        let path = self.path.clone();
        let until = Instant::now() + CONNECT_WAIT;
        loop {
            if let Some(mut s) = connect(&path)
                && s.write_all(line.as_bytes()).is_ok()
            {
                g.stream = Some(s);
                return true;
            }
            if !matches!(m, Msg::Open { .. }) || Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// Ends the connection and the process (the console is exiting).
    pub fn stop(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.stream = None;
        if let Some(mut c) = g.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn connect(path: &std::path::Path) -> Option<UnixStream> {
    let s = UnixStream::connect(path).ok()?;
    // a stuck overlay must not stop the console's worker
    let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
    Some(s)
}

/// The console's own binary as the radial overlay; it goes with the console when the console is killed.
fn spawn_overlay() -> Option<std::process::Child> {
    use std::os::unix::process::CommandExt;
    // the running console's own build, also after an install replaced its file
    let mut cmd = lco_core::self_exe::command().ok()?;
    cmd.args(["--overlay", "--radial"])
        .stdin(std::process::Stdio::null());
    // SAFETY: only prctl(2), which is safe between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    match cmd.spawn() {
        Ok(c) => Some(c),
        Err(e) => {
            tracing::warn!("radial: the overlay did not start: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> MenuSpec {
        MenuSpec {
            name: "Tools".into(),
            entries: vec![
                EntrySpec { label: "A".into() },
                EntrySpec { label: "B".into() },
            ],
            center_cancel: true,
            size: 0.4,
            opacity: 0.9,
        }
    }

    #[test]
    fn the_lines_are_the_protocol() {
        let open = Msg::Open {
            menu: spec(),
            output: Some("DP-1".into()),
        };
        let v: serde_json::Value = serde_json::from_str(&open.to_line()).unwrap();
        assert_eq!(v["op"], "open");
        assert_eq!(v["output"], "DP-1");
        assert_eq!(v["menu"]["name"], "Tools");
        assert_eq!(v["menu"]["entries"][1]["label"], "B");
        assert_eq!(v["menu"]["center_cancel"], true);
        let no_out = Msg::Open {
            menu: spec(),
            output: None,
        };
        let v: serde_json::Value = serde_json::from_str(&no_out.to_line()).unwrap();
        assert!(v.get("output").is_none());
        assert_eq!(Msg::Sel(Some(3)).to_line(), r#"{"op":"sel","i":3}"#);
        assert_eq!(Msg::Sel(None).to_line(), r#"{"op":"sel","i":null}"#);
        assert_eq!(Msg::Fire(3).to_line(), r#"{"op":"fire","i":3}"#);
        assert_eq!(Msg::Close.to_line(), r#"{"op":"close"}"#);
    }

    #[test]
    fn a_missing_overlay_is_reported_not_waited_for_ever() {
        // nothing listens at this path: a sel answers at once, an open gives up after the wait
        let c = Client::at(std::env::temp_dir().join("lco-radial-test-nobody-listens.sock"));
        let t = Instant::now();
        assert!(!c.send(&Msg::Sel(None)));
        assert!(t.elapsed() < Duration::from_millis(300));
    }
}
