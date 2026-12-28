//! The radial overlay process (`--overlay --radial`): listens on the console's socket, shows and hides its own
//! surface as menus come and go. One thread, one poll loop over the socket, the console's stream and the
//! Wayland connection. SPDX-License-Identifier: GPL-3.0-only

use super::model::{Effect, Model};
use super::proto::{Lines, Msg, parse_line};
use super::surface::Surface;
use super::view::View;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Instant;

/// Run until the console's process group goes (SIGTERM) or the Wayland connection breaks. Exit code.
pub fn run() -> anyhow::Result<i32> {
    let path = lco_desktop::radial_client::socket_path();
    let Some(claim) = bind(&path)? else {
        tracing::info!("radial: already up");
        return Ok(0);
    };
    let window = crate::surface::install_platform()?;
    let view = View::new().map_err(anyhow::Error::msg)?;
    let mut surface = Surface::connect(window)?;
    let r = serve(&claim.listener, &mut surface, &view);
    // only the holder of the lock gets here, so the socket is ours to remove
    let _ = std::fs::remove_file(&path);
    drop(claim);
    r.map(|()| 0)
}

/// The right to be the radial overlay: the lock on `radial.sock.lock` (held while the process lives) and the
/// socket bound under it.
struct Claim {
    listener: UnixListener,
    _lock: File,
}

/// Claim the socket; None when another radial overlay holds the lock. The lock is taken before anything is
/// unlinked, so two overlays starting together cannot unlink each other's socket, and nothing connects to a
/// live overlay just to ask. A leftover socket file of a dead one is removed.
fn bind(path: &Path) -> anyhow::Result<Option<Claim>> {
    use std::os::unix::fs::DirBuilderExt;
    if let Some(dir) = path.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
    }
    let mut lock_path = path.as_os_str().to_owned();
    lock_path.push(".lock");
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
        Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    listener.set_nonblocking(true)?;
    Ok(Some(Claim {
        listener,
        _lock: lock,
    }))
}

struct Conn {
    stream: UnixStream,
    lines: Lines,
}

/// What one read of a connection found.
struct Got {
    msgs: Vec<Msg>,
    /// any byte came
    data: bool,
    /// the stream ended or broke
    gone: bool,
}

impl Conn {
    fn new(stream: UnixStream) -> Self {
        let _ = stream.set_nonblocking(true);
        Conn {
            stream,
            lines: Lines::default(),
        }
    }

    /// Read what is there.
    fn read(&mut self, buf: &mut [u8]) -> Got {
        let mut r = Got {
            msgs: Vec::new(),
            data: false,
            gone: false,
        };
        loop {
            match self.stream.read(buf) {
                Ok(0) => r.gone = true,
                Ok(n) => {
                    r.data = true;
                    let lines = self.lines.push(&buf[..n]);
                    r.msgs.extend(lines.iter().filter_map(|l| parse_line(l)));
                    continue;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => r.gone = true,
            }
            return r;
        }
    }
}

/// The console's connection, and the ones that were just accepted. A new connection takes over (newest wins)
/// only when it says something: one that closes without a word (a liveness probe) changes nothing.
#[derive(Default)]
struct Link {
    live: Option<Conn>,
    fresh: Vec<Conn>,
}

impl Link {
    fn accept(&mut self, listener: &UnixListener) {
        while let Ok((s, _)) = listener.accept() {
            self.fresh.push(Conn::new(s));
        }
    }

    /// The descriptors to poll.
    fn fds(&self) -> Vec<RawFd> {
        self.live
            .iter()
            .chain(&self.fresh)
            .map(|c| c.stream.as_raw_fd())
            .collect()
    }

    /// Read the ready connections: the messages in order, and whether the console's connection ended (closed,
    /// broke or was replaced).
    fn pump(&mut self, ready: &[RawFd], buf: &mut [u8]) -> (Vec<Msg>, bool) {
        let mut msgs = Vec::new();
        let mut eof = false;
        if let Some(c) = self.live.as_mut()
            && ready.contains(&c.stream.as_raw_fd())
        {
            let r = c.read(buf);
            msgs.extend(r.msgs);
            if r.gone {
                eof = true;
                self.live = None;
            }
        }
        let mut keep = Vec::new();
        for mut c in std::mem::take(&mut self.fresh) {
            if !ready.contains(&c.stream.as_raw_fd()) {
                keep.push(c);
                continue;
            }
            let r = c.read(buf);
            if r.data {
                // a console that speaks replaces the old one
                if self.live.is_some() {
                    eof = true;
                }
                msgs.extend(r.msgs);
                if r.gone {
                    // spoke and left: its words count, then the end
                    eof = true;
                    self.live = None;
                } else {
                    self.live = Some(c);
                }
            } else if !r.gone {
                keep.push(c);
            }
        }
        self.fresh = keep;
        (msgs, eof)
    }
}

fn apply_look(model: &Model, view: &View, now: Instant) {
    view.set_selected(model.selected());
    view.set_fired(model.fired());
    view.set_appear(model.appear(now));
}

fn serve(listener: &UnixListener, surface: &mut Surface, view: &View) -> anyhow::Result<()> {
    let mut model = Model::new();
    let mut link = Link::default();
    let mut buf = [0u8; 4096];
    loop {
        let now = Instant::now();
        // how long may the poll sleep
        let mut wake = model.wake_at(now);
        if surface.needs_flush() {
            wake = Some(now + super::model::STEP);
        }
        if let Some(s) = surface.stall_at() {
            wake = Some(wake.map_or(s, |w| w.min(s)));
        }
        let timeout = wake.map(|w| w.saturating_duration_since(now));
        let mut fds = vec![listener.as_raw_fd()];
        fds.extend(link.fds());
        let ready = surface.wait(&fds, timeout)?;
        let now = Instant::now();
        if ready.contains(&listener.as_raw_fd()) {
            link.accept(listener);
        }
        let (msgs, eof) = link.pump(&ready, &mut buf);
        // what was read first (a close that came with its EOF), then the end of the stream
        let mut effects: Vec<Effect> = msgs.into_iter().map(|m| model.apply(m, now)).collect();
        if eof {
            effects.push(model.eof());
        }
        if surface.was_closed() && model.is_shown() {
            effects.push(model.eof());
        }
        effects.push(model.tick(now));
        for e in effects {
            match e {
                Effect::Show => {
                    if let Some(menu) = model.menu() {
                        view.set_menu(menu);
                        let (frac, out) = (menu.size, model.output().map(str::to_string));
                        if let Err(e) = surface.show(out.as_deref(), frac) {
                            tracing::warn!("radial: {e:#}");
                            model.eof();
                        }
                    }
                    view.set_appear(0.0);
                    apply_look(&model, view, now);
                    surface.draw();
                    model.first_frame(Instant::now());
                }
                Effect::Redraw => {
                    apply_look(&model, view, now);
                    surface.draw();
                }
                Effect::Hide => surface.hide(),
                Effect::None => {}
            }
        }
        if model.is_shown() {
            // a frame callback or a free buffer may have come
            apply_look(&model, view, now);
            surface.draw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn pair() -> (UnixStream, Conn) {
        let (a, b) = UnixStream::pair().unwrap();
        (a, Conn::new(b))
    }

    const OPEN: &[u8] = b"{\"op\":\"close\"}\n";

    #[test]
    fn a_silent_probe_changes_nothing() {
        let mut link = Link::default();
        let (mut console, live) = pair();
        link.live = Some(live);
        let (probe, c) = pair();
        link.fresh.push(c);
        drop(probe);
        let ready = link.fds();
        let (msgs, eof) = link.pump(&ready, &mut [0; 256]);
        assert!(msgs.is_empty() && !eof);
        assert!(link.live.is_some() && link.fresh.is_empty());
        // the console is still heard
        console.write_all(OPEN).unwrap();
        let ready = link.fds();
        let (msgs, eof) = link.pump(&ready, &mut [0; 256]);
        assert_eq!((msgs.len(), eof), (1, false));
    }

    #[test]
    fn a_connection_that_speaks_replaces_the_old_one() {
        let mut link = Link::default();
        let (_old, live) = pair();
        link.live = Some(live);
        let (mut new, c) = pair();
        link.fresh.push(c);
        // silent so far: kept waiting
        let ready = link.fds();
        assert_eq!(link.pump(&ready, &mut [0; 256]).1, false);
        assert_eq!(link.fresh.len(), 1);
        new.write_all(OPEN).unwrap();
        let ready = link.fds();
        let (msgs, eof) = link.pump(&ready, &mut [0; 256]);
        assert_eq!((msgs.len(), eof), (1, true));
        assert!(link.live.is_some() && link.fresh.is_empty());
    }

    #[test]
    fn the_end_of_the_console_stream_is_an_eof_and_garbage_is_ignored() {
        let mut link = Link::default();
        let (mut console, live) = pair();
        link.live = Some(live);
        console.write_all(b"garbage\nnot json\n").unwrap();
        let ready = link.fds();
        let (msgs, eof) = link.pump(&ready, &mut [0; 256]);
        assert!(msgs.is_empty() && !eof);
        drop(console);
        let ready = link.fds();
        let (_, eof) = link.pump(&ready, &mut [0; 256]);
        assert!(eof && link.live.is_none());
    }

    #[test]
    fn a_real_socket_is_claimed_once_and_taken_over_after_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("radial.sock");
        let first = bind(&path).unwrap().expect("first claims");
        // a second start exits and leaves the first's socket alone
        assert!(bind(&path).unwrap().is_none());
        let mut link = Link::default();
        let mut c = UnixStream::connect(&path).unwrap();
        // the accept happens once the listener is readable
        let mut tries = 0;
        while link.fresh.is_empty() && tries < 100 {
            link.accept(&first.listener);
            tries += 1;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        c.write_all(OPEN).unwrap();
        let mut got = (Vec::new(), false);
        for _ in 0..100 {
            let ready = link.fds();
            got = link.pump(&ready, &mut [0; 256]);
            if !got.0.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(got.0.len(), 1);
        // the first dies without cleaning up: its stale socket file does not stop the next one
        drop(link);
        drop(first);
        assert!(path.exists());
        assert!(bind(&path).unwrap().is_some());
    }
}
