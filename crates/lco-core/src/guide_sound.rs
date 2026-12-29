//! The sounds of the in-game overlay. The overlay has no audio of its own: it sends the name of a
//! sound slot as one datagram to a socket of the console, which plays it like its own.
//! SPDX-License-Identifier: GPL-3.0-only
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

/// The sound of a theme for a picture or a clip that was saved (1.49, a `[[slot]]` of that name). The overlay asks for it whatever the
/// theme: the console has no sound of that name where the theme has none, and then nothing is heard.
pub const CAPTURE: &str = "capture";

/// The sound of a theme for the way from a game to the console by a button (1.51, a `[[slot]]` of that name; "back" stands in for it).
pub const HOME: &str = "home";

/// The longest slot name that is taken.
const MAX_SLOT: usize = 40;

/// The socket the console reads (in [`crate::guide::runtime_dir`]).
pub fn sound_path() -> PathBuf {
    crate::guide::runtime_dir().join("sound.sock")
}

/// The slot a datagram names: a short name of letters, digits, `-` and `_`; anything else is
/// not a sound.
pub fn parse_slot(data: &[u8]) -> Option<&str> {
    let s = std::str::from_utf8(data).ok()?.trim_end_matches('\n');
    let ok = !s.is_empty()
        && s.len() <= MAX_SLOT
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    ok.then_some(s)
}

/// A request to put a pad on an action set, as the overlay sends it: `set`, the set number and the pad
/// key, split by tabs. Slot names never hold a tab, so the two kinds of datagram cannot be mixed up.
pub fn parse_set(data: &[u8]) -> Option<(&str, usize)> {
    let s = std::str::from_utf8(data).ok()?;
    let mut it = s.splitn(3, '\t');
    if it.next()? != "set" {
        return None;
    }
    let n = it.next()?.parse::<usize>().ok()?;
    let key = it.next()?;
    (!key.is_empty() && !key.contains(['\n', '\t'])).then_some((key, n))
}

/// How loud a sound asked for softly is played, as a part of its own loudness.
pub const SOFT: f32 = 0.3;

/// A sound asked for softly (a clip with sound plays in the Share tab): `soft` and the slot name, split by a
/// tab. A console from before this never plays it, as [`parse_slot`] refuses the tab.
pub fn parse_soft(data: &[u8]) -> Option<&str> {
    parse_slot(data.strip_prefix(b"soft\t")?)
}

const LAYOUTS_SAVED: &[u8] = b"layouts\tsaved";

/// The overlay saved the controller layouts: the console looks at the file now, not just at its next turn. The tab
/// keeps it apart from a slot name, so a console from before this drops it.
pub fn is_layouts_saved(data: &[u8]) -> bool {
    data == LAYOUTS_SAVED
}

/// How long the picture of a game takes to go dark when the console comes next, as designed (1.51): the overlay stays in front
/// of it for as long.
pub const GOES_DARK: std::time::Duration = std::time::Duration::from_millis(150);

const CONSOLE_NEXT: &[u8] = b"console\tnext";

/// The overlay goes and the console comes next (1.51): said when that is chosen, so that the game's picture goes dark while
/// the overlay is still in front of it. The tab keeps it apart from a slot name, so a console from before this drops it.
pub fn is_console_next(data: &[u8]) -> bool {
    data == CONSOLE_NEXT
}

/// A press in the guide over a game that the console carries out while the guide stays (1.49: the card of the song,
/// [`crate::guide_cards::music_id`]; 1.53: [`crate::guide_menu::SLEEP`]): `press` and the id of the action, split by a tab. A
/// console from before this drops it.
pub fn parse_press(data: &[u8]) -> Option<&'static str> {
    use crate::guide_menu::SLEEP;
    let id = std::str::from_utf8(data.strip_prefix(b"press\t")?).ok()?;
    crate::guide_cards::music_id(id).or((id == SLEEP).then_some(SLEEP))
}

/// The file the console keeps the action set of each pad in, for the overlay to read (in
/// [`crate::guide::runtime_dir`]).
pub fn sets_path() -> PathBuf {
    crate::guide::runtime_dir().join("sets.txt")
}

/// Writes the sets (`n<TAB>pad key` per line) to `path`, through a private name so a reader never sees a
/// half file.
pub fn write_sets_to(path: &Path, sets: &[(String, usize)]) -> std::io::Result<()> {
    let text: String = sets
        .iter()
        .filter(|(k, _)| !k.contains(['\n', '\t']))
        .map(|(k, n)| format!("{n}\t{k}\n"))
        .collect();
    let tmp = path.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The set of a pad in the file at `path` (0, the base, when it is not named or there is no file).
pub fn read_set_from(path: &Path, key: &str) -> usize {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(_, k)| *k == key)
        .and_then(|(n, _)| n.parse().ok())
        .unwrap_or(0)
}

/// Which file a socket is (device and inode), to tell our own socket from a later one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SockId {
    dev: u64,
    ino: u64,
}

impl SockId {
    /// The file at `path` now (None when there is none).
    pub fn of(path: &Path) -> Option<SockId> {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::symlink_metadata(path).ok()?;
        Some(SockId {
            dev: m.dev(),
            ino: m.ino(),
        })
    }
}

/// A console is listening at `path`: a datagram socket connects only when it is bound there; a
/// stale file or a plain file is refused.
pub fn is_live(path: &Path) -> bool {
    match UnixDatagram::unbound() {
        Ok(s) => s.connect(path).is_ok(),
        Err(_) => false,
    }
}

/// The console's side: a stale socket file is removed, the new one is private (0600). A socket
/// that another console still listens on is not taken (`AddrInUse`). The socket is bound under a
/// private name and linked to `path`, which fails when a file is already there, so two consoles
/// started together cannot both take it. Gives the socket and the identity of the file it made,
/// for [`unlink_if_ours`].
pub fn bind(path: &Path) -> std::io::Result<(UnixDatagram, SockId)> {
    let in_use = || {
        std::io::Error::new(
            std::io::ErrorKind::AddrInUse,
            "another console owns the sound socket",
        )
    };
    if is_live(path) {
        return Err(in_use());
    }
    let tmp = path.with_extension(format!("{}.new", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let s = UnixDatagram::bind(&tmp)?;
    let made = (|| {
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        match std::fs::hard_link(&tmp, path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // a stale file (nobody listened a moment ago) or a console that just came: only a
                // dead one is removed, and the link is tried once more
                if is_live(path) {
                    return Err(in_use());
                }
                std::fs::remove_file(path)?;
                std::fs::hard_link(&tmp, path)?;
            }
            Err(e) => return Err(e),
        }
        SockId::of(path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "socket vanished"))
    })();
    let _ = std::fs::remove_file(&tmp);
    made.map(|id| (s, id))
}

/// [`bind`], tried again every `step` while another console owns the socket, for at most `wait`
/// (the old console of a restart lets go of it as it exits).
pub fn bind_waiting(
    path: &Path,
    wait: std::time::Duration,
    step: std::time::Duration,
) -> std::io::Result<(UnixDatagram, SockId)> {
    let end = std::time::Instant::now() + wait;
    loop {
        match bind(path) {
            Err(e)
                if e.kind() == std::io::ErrorKind::AddrInUse && std::time::Instant::now() < end =>
            {
                std::thread::sleep(step);
            }
            r => return r,
        }
    }
}

/// At exit: the path is removed only when it is still the file we made.
pub fn unlink_if_ours(path: &Path, ours: SockId) -> bool {
    if SockId::of(path) == Some(ours) {
        std::fs::remove_file(path).is_ok()
    } else {
        false
    }
}

/// The overlay's side: sends slot names and never blocks.
pub struct SoundSender {
    sock: UnixDatagram,
    path: PathBuf,
}

impl SoundSender {
    /// A sender to the console's socket at `path` (None when the socket cannot be made).
    pub fn to(path: PathBuf) -> Option<SoundSender> {
        let sock = UnixDatagram::unbound().ok()?;
        sock.set_nonblocking(true).ok()?;
        Some(SoundSender { sock, path })
    }

    /// One sound. A full buffer, a missing console or a bad name drops it.
    pub fn send(&self, slot: &str) -> bool {
        if parse_slot(slot.as_bytes()).is_none() {
            return false;
        }
        self.sock.send_to(slot.as_bytes(), &self.path).is_ok()
    }

    /// [`Self::send`], played softly ([`SOFT`]).
    pub fn send_soft(&self, slot: &str) -> bool {
        if parse_slot(slot.as_bytes()).is_none() {
            return false;
        }
        let msg = format!("soft\t{slot}");
        self.sock.send_to(msg.as_bytes(), &self.path).is_ok()
    }

    /// Asks the console to put the pad `key` on action set `n`. False when it could not be sent.
    pub fn send_set(&self, key: &str, n: usize) -> bool {
        if key.is_empty() || key.contains(['\n', '\t']) {
            return false;
        }
        let msg = format!("set\t{n}\t{key}");
        self.sock.send_to(msg.as_bytes(), &self.path).is_ok()
    }

    /// Tells the console that the controller layouts were saved. False when it could not be sent.
    pub fn send_layouts_saved(&self) -> bool {
        self.sock.send_to(LAYOUTS_SAVED, &self.path).is_ok()
    }

    /// Tells the console that it comes next ([`is_console_next`]). False when it could not be sent.
    pub fn send_console_next(&self) -> bool {
        self.sock.send_to(CONSOLE_NEXT, &self.path).is_ok()
    }

    /// Hands a press on to the console ([`parse_press`]). False for an id it would not take, or when it could not be sent.
    pub fn send_press(&self, id: &str) -> bool {
        let msg = format!("press\t{id}");
        parse_press(msg.as_bytes()).is_some()
            && self.sock.send_to(msg.as_bytes(), &self.path).is_ok()
    }

    /// Tells the console what the user did with the list of notices, or what there is for it (1.49).
    pub fn send_ask(&self, a: &crate::notices::Ask) -> bool {
        self.sock.send_to(&a.datagram(), &self.path).is_ok()
    }

    /// A command for the web browser's helper, which the console passes on
    /// ([`crate::browser::bar::datagram`]). False when it is too long or could not be sent.
    pub fn send_web(&self, cmd: &crate::browser::link::Cmd) -> bool {
        crate::browser::bar::datagram(cmd)
            .is_some_and(|d| self.sock.send_to(&d, &self.path).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_requests_parse_and_slots_stay_apart() {
        assert_eq!(parse_set(b"set\t2\tpad:1234"), Some(("pad:1234", 2)));
        assert_eq!(parse_set(b"set\t0\tk"), Some(("k", 0)));
        assert_eq!(parse_set(b"set\tx\tk"), None);
        assert_eq!(parse_set(b"set\t1\t"), None);
        assert_eq!(parse_set(b"set\t1\ta\tb"), None);
        assert_eq!(parse_set(b"tab"), None);
        assert_eq!(parse_slot(b"set\t2\tk"), None);
    }

    #[test]
    fn sets_file_round_trips_and_a_sender_reaches_a_socket() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("sets.txt");
        assert_eq!(read_set_from(&f, "a"), 0);
        write_sets_to(&f, &[("a".into(), 2), ("b b".into(), 1)]).unwrap();
        assert_eq!(read_set_from(&f, "a"), 2);
        assert_eq!(read_set_from(&f, "b b"), 1);
        assert_eq!(read_set_from(&f, "c"), 0);
        let p = d.path().join("s.sock");
        let (rx, _) = bind(&p).unwrap();
        let tx = SoundSender::to(p).unwrap();
        assert!(tx.send_set("pad k", 3));
        assert!(!tx.send_set("", 3));
        let mut buf = [0u8; 128];
        let n = rx.recv(&mut buf).unwrap();
        assert_eq!(parse_set(&buf[..n]), Some(("pad k", 3)));
    }

    #[test]
    fn the_word_that_the_console_is_next_is_no_other_datagram() {
        assert!(is_console_next(CONSOLE_NEXT));
        assert_eq!(parse_slot(CONSOLE_NEXT), None);
        assert_eq!(parse_soft(CONSOLE_NEXT), None);
        assert_eq!(parse_set(CONSOLE_NEXT), None);
        assert_eq!(parse_press(CONSOLE_NEXT), None);
        assert!(!is_layouts_saved(CONSOLE_NEXT));
        assert!(!is_console_next(b"console") && !is_console_next(b"home"));
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.sock");
        let (rx, _) = bind(&p).unwrap();
        assert!(SoundSender::to(p).unwrap().send_console_next());
        let mut buf = [0u8; 128];
        let n = rx.recv(&mut buf).unwrap();
        assert!(is_console_next(&buf[..n]));
    }

    #[test]
    fn a_soft_sound_is_no_other_datagram() {
        assert_eq!(parse_soft(b"soft\ttab"), Some("tab"));
        for bad in [&b"soft"[..], b"soft\t", b"soft\ta b", b"soft\ta\tb", b"tab"] {
            assert_eq!(parse_soft(bad), None, "{bad:?}");
        }
        // a console from before it drops it
        assert_eq!(parse_slot(b"soft\ttab"), None);
        assert_eq!(parse_set(b"soft\ttab"), None);
        assert!(crate::browser::bar::parse_datagram(b"soft\ttab").is_none());
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.sock");
        let (rx, _) = bind(&p).unwrap();
        let tx = SoundSender::to(p).unwrap();
        assert!(tx.send_soft("list-click"));
        assert!(!tx.send_soft("bad name"));
        let mut buf = [0u8; 64];
        let n = rx.recv(&mut buf).unwrap();
        assert_eq!(parse_soft(&buf[..n]), Some("list-click"));
    }

    #[test]
    fn a_press_is_no_other_datagram_and_only_what_keeps_the_guide_up_is_pressed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.sock");
        let (console, _) = bind(&path).unwrap();
        let overlay = SoundSender::to(path).unwrap();
        for id in [
            "music.toggle",
            "music.next",
            "music.previous",
            "power.sleep",
        ] {
            assert!(overlay.send_press(id));
            let mut buf = [0u8; 64];
            let n = console.recv(&mut buf).unwrap();
            let word = &buf[..n];
            assert_eq!(parse_press(word), Some(id));
            assert!(parse_slot(word).is_none() && parse_soft(word).is_none());
            assert!(parse_set(word).is_none() && !is_layouts_saved(word));
            assert!(crate::notices::Ask::parse(word).is_none());
            assert!(crate::browser::bar::parse_datagram(word).is_none());
        }
        // what would leave the game, end it or start something is none of it
        for id in [
            "",
            "music",
            "nav.home",
            "power.shutdown",
            "power.restart",
            "game.play",
        ] {
            assert!(!overlay.send_press(id), "{id}");
        }
        for bad in [&b"press"[..], b"press\t", b"tab", b"set\t2\tk"] {
            assert_eq!(parse_press(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_word_that_layouts_were_saved_is_no_other_datagram() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.sock");
        let (console, _) = bind(&path).unwrap();
        let overlay = SoundSender::to(path).unwrap();
        assert!(overlay.send_layouts_saved());
        let mut buf = [0u8; 64];
        let n = console.recv(&mut buf).unwrap();
        let word = &buf[..n];
        assert!(is_layouts_saved(word));
        assert_eq!(parse_slot(word), None);
        assert_eq!(parse_soft(word), None);
        assert_eq!(parse_set(word), None);
        assert!(crate::browser::bar::parse_datagram(word).is_none());
        for other in [&b"tab"[..], b"soft\ttab", b"set\t2\tk", b"layouts"] {
            assert!(!is_layouts_saved(other), "{other:?}");
        }
    }

    #[test]
    fn slots_are_plain_names() {
        assert_eq!(parse_slot(b"list-click"), Some("list-click"));
        assert_eq!(parse_slot(b"tab\n"), Some("tab"));
        assert_eq!(parse_slot(b""), None);
        assert_eq!(parse_slot(b"a b"), None);
        assert_eq!(parse_slot(b"../x"), None);
        assert_eq!(parse_slot(&[b'a'; 41]), None);
        assert_eq!(parse_slot(&[0xff, 0xfe]), None);
    }

    #[test]
    fn a_sound_arrives_and_a_stale_socket_is_replaced() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sound.sock");
        std::fs::write(&p, b"stale").unwrap();
        let (rx, id) = bind(&p).unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let tx = SoundSender::to(p.clone()).unwrap();
        assert!(tx.send("list-click"));
        assert!(!tx.send("bad name"));
        let mut buf = [0u8; 64];
        let n = rx.recv(&mut buf).unwrap();
        assert_eq!(parse_slot(&buf[..n]), Some("list-click"));
        assert!(is_live(&p));
        assert_eq!(SockId::of(&p), Some(id));
        // a second bind (a restarted console) replaces the file
        drop(rx);
        let (rx2, _) = bind(&p).unwrap();
        assert!(tx.send("tab"));
        let n = rx2.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"tab");
    }

    #[test]
    fn no_console_never_blocks() {
        let d = tempfile::tempdir().unwrap();
        let tx = SoundSender::to(d.path().join("none.sock")).unwrap();
        assert!(!tx.send("tab"));
        // a full buffer drops
        let p = d.path().join("s.sock");
        let (_rx, _) = bind(&p).unwrap();
        let tx = SoundSender::to(p).unwrap();
        let mut sent = 0;
        while tx.send("tab") && sent < 100_000 {
            sent += 1;
        }
        assert!(sent < 100_000);
    }

    #[test]
    fn a_live_socket_is_not_stolen_and_not_unlinked() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sound.sock");
        let (first, id1) = bind(&p).unwrap();
        assert!(is_live(&p));
        let e = bind(&p).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AddrInUse);
        // the first one still receives
        let tx = SoundSender::to(p.clone()).unwrap();
        assert!(tx.send("tab"));
        let mut buf = [0u8; 16];
        let n = first.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"tab");
        assert_eq!(SockId::of(&p), Some(id1));
    }

    #[test]
    fn a_console_that_found_it_live_gets_it_when_the_old_one_lets_go() {
        use std::time::Duration;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sound.sock");
        let (old, old_id) = bind(&p).unwrap();
        // no wait: refused at once
        let e = bind_waiting(&p, Duration::ZERO, Duration::from_millis(10)).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AddrInUse);
        let p2 = p.clone();
        let t = std::thread::spawn(move || {
            bind_waiting(&p2, Duration::from_secs(10), Duration::from_millis(20))
        });
        std::thread::sleep(Duration::from_millis(150));
        // the old console exits: its socket closes and it unlinks its own file
        drop(old);
        assert!(unlink_if_ours(&p, old_id));
        let (new, id) = t.join().unwrap().unwrap();
        assert_ne!(id, old_id);
        let tx = SoundSender::to(p.clone()).unwrap();
        assert!(tx.send("tab"));
        let mut buf = [0u8; 16];
        let n = new.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"tab");
        // no private name is left behind
        let left: Vec<_> = std::fs::read_dir(d.path()).unwrap().collect();
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn exit_unlinks_only_our_own_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sound.sock");
        let (a, ida) = bind(&p).unwrap();
        // a later console took the path over after ours died
        drop(a);
        std::fs::remove_file(&p).unwrap();
        let (_b, idb) = bind(&p).unwrap();
        assert_ne!(ida, idb);
        assert!(!unlink_if_ours(&p, ida));
        assert!(p.exists());
        assert!(unlink_if_ours(&p, idb));
        assert!(!p.exists());
        // nothing there: nothing removed
        assert!(!unlink_if_ours(&p, idb));
    }
}
