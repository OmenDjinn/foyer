//! The real program with a bus of its own and a player on it that sounds nothing; and programs that are broken.
#[path = "../../lco-desktop/tests/common/mod.rs"]
mod common;
use lco_spotify::{Again, News, Player, Remote, Tell};
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use zbus::zvariant::{OwnedValue, Value};

const WAIT: Duration = Duration::from_secs(20);

type Told = Arc<Mutex<Vec<String>>>;

/// What a player says and does.
struct Play {
    told: Told,
    song: u32,
}
#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Play {
    fn next(&mut self) {
        self.song += 1;
        self.told.lock().unwrap().push("next".into());
    }
    #[zbus(property)]
    fn playback_status(&self) -> String {
        "Playing".into()
    }
    #[zbus(property)]
    fn position(&self) -> i64 {
        30_000_000
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let v = |v: Value| v.try_to_owned().unwrap();
        HashMap::from([
            (
                "mpris:trackid".into(),
                v(format!("/t/{}", self.song).into()),
            ),
            (
                "xesam:title".into(),
                v(format!("Song {}", self.song).into()),
            ),
            ("xesam:artist".into(), v(vec!["One", "Two"].into())),
            ("mpris:length".into(), v(200_000_000_u64.into())),
        ])
    }
    #[zbus(property)]
    fn shuffle(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn set_shuffle(&mut self, on: bool) {
        self.told.lock().unwrap().push(format!("shuffle {on}"));
    }
    #[zbus(property)]
    fn loop_status(&self) -> String {
        "Playlist".into()
    }
}
struct Bridge;
#[zbus::interface(name = "org.chorus.Soloist")]
impl Bridge {
    fn get_playlists(&self) -> String {
        r#"[{"uri":"spotify:playlist:1","name":"Mine","tracks":2}]"#.into()
    }
    fn get_tracks(&self, _list: &str) -> String {
        r#"[{"uri":"spotify:track:1","name":"One","artists":"A","duration_ms":61000}]"#.into()
    }
}

fn runtime() -> tokio::runtime::Runtime {
    let mut b = tokio::runtime::Builder::new_multi_thread();
    b.worker_threads(1).enable_all().build().unwrap()
}

/// The player, as long as this is kept.
fn player(rt: &tokio::runtime::Runtime, bus: &str) -> (zbus::Connection, Told) {
    let told = Told::default();
    let play = Play {
        told: told.clone(),
        song: 1,
    };
    let c = rt.block_on(async {
        let b = zbus::connection::Builder::address(bus).unwrap();
        let b = b.name("org.mpris.MediaPlayer2.soloist").unwrap();
        let b = b.serve_at("/org/mpris/MediaPlayer2", play).unwrap();
        let b = b.serve_at("/org/mpris/MediaPlayer2", Bridge).unwrap();
        b.build().await.unwrap()
    });
    (c, told)
}

struct Foyer {
    player: Remote,
    news: mpsc::Receiver<News>,
    health: mpsc::Receiver<Result<(), String>>,
    path: Arc<Mutex<Option<PathBuf>>>,
}
impl Foyer {
    fn new(path: Option<PathBuf>, bus: &str) -> Foyer {
        let (tx, news) = mpsc::channel();
        let (hx, health) = mpsc::channel();
        let (tx, hx) = (Mutex::new(tx), Mutex::new(hx));
        let path = Arc::new(Mutex::new(path));
        let (at, bus) = (path.clone(), bus.to_string());
        let player = Remote::new(
            move || at.lock().unwrap().clone(),
            move |c| {
                c.env_clear().env("LCO_MUSIC_BUS", &bus);
            },
            Arc::new(move |n| {
                let _ = tx.lock().unwrap().send(n);
            }),
            Arc::new(move |h| {
                let _ = hx.lock().unwrap().send(h);
            }),
        );
        Foyer {
            player,
            news,
            health,
            path,
        }
    }
    /// Waits until this is said.
    fn until<T>(&self, mut f: impl FnMut(&News) -> Option<T>) -> T {
        let end = Instant::now() + WAIT;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let n = self.news.recv_timeout(left).expect("it is said");
            if let Some(t) = f(&n) {
                return t;
            }
        }
    }
    fn song(&self, title: &str) {
        self.until(|n| matches!(n, News::Now(Some(n)) if n.title == title).then_some(()));
    }
    fn silence(&self) {
        self.until(|n| (*n == News::Now(None)).then_some(()));
    }
}

fn script(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// The programs this one started that are still there.
fn children() -> Vec<PathBuf> {
    let me = format!("PPid:\t{}\n", std::process::id());
    let l = std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .map(|e| e.path());
    l.filter(|p| {
        let t = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        t.starts_with("Name:\tfoyer-spotify\n") && t.contains(&me)
    })
    .collect()
}

#[test]
fn a_player_is_heard_and_told_things_and_the_extension_comes_and_goes() {
    let dir = tempfile::tempdir().unwrap();
    let (_daemon, bus) = common::start_bus(dir.path(), false).expect("a bus");
    let rt = runtime();
    let real = PathBuf::from(env!("CARGO_BIN_EXE_foyer-spotify"));
    // the extension is not installed: nothing runs, and nothing can be told
    let f = Foyer::new(None, &bus);
    f.player.tell(Tell::Next);
    f.until(|n| matches!(n, News::Failed(_)).then_some(()));
    assert!(children().is_empty());
    // it is installed while no player is there
    *f.path.lock().unwrap() = Some(real);
    f.player.again();
    f.silence();
    assert_eq!(f.health.recv_timeout(WAIT), Ok(Ok(())));
    let run = children();
    assert_eq!(run.len(), 1);
    // a player comes
    let (c, told) = player(&rt, &bus);
    let now = f.until(|n| match n {
        News::Now(Some(n)) => Some(n.clone()),
        _ => None,
    });
    assert_eq!(
        (now.title.as_str(), now.artist.as_str()),
        ("Song 1", "One, Two")
    );
    assert_eq!(
        (now.lists, now.again, now.playing),
        (true, Again::List, true)
    );
    // it goes on from what was said
    assert!(now.at() >= Duration::from_secs(30) && now.at() < Duration::from_secs(40));
    f.player.lists();
    let l = f.until(|n| match n {
        News::Lists(l) => Some(l.clone()),
        _ => None,
    });
    assert_eq!(l[0].name, "Mine");
    f.player.songs(&l[0].uri);
    let s = f.until(|n| match n {
        News::Songs(_, s) => s.clone(),
        _ => None,
    });
    assert_eq!(s[0].length, Duration::from_secs(61));
    f.player.tell(Tell::Next);
    f.song("Song 2");
    f.player.tell(Tell::Shuffle(true));
    f.song("Song 2");
    assert_eq!(*told.lock().unwrap(), ["next", "shuffle true"]);
    let m = std::fs::read_to_string(run[0].join("smaps_rollup")).unwrap_or_default();
    for l in m
        .lines()
        .filter(|l| l.starts_with("Pss:") || l.starts_with("Rss:"))
    {
        println!("the program's memory: {l}");
    }
    // the same version again: it goes on
    f.player.again();
    f.player.tell(Tell::Next);
    f.song("Song 3");
    assert_eq!(children(), run);
    // the player goes
    drop(c);
    f.silence();
    // the extension is removed
    *f.path.lock().unwrap() = None;
    f.player.again();
    f.silence();
    let end = Instant::now() + WAIT;
    while !children().is_empty() {
        assert!(Instant::now() < end, "it does not go");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(f.health.try_recv().is_err());
}

#[test]
fn a_program_that_falls_is_heard_and_started_again() {
    let t = tempfile::tempdir().unwrap();
    let hello = r#"echo '{"hello":{"interface":"1.0","version":"9"}}'"#;
    let bad = script(t.path(), "bad", "exit 1");
    let f = Foyer::new(Some(bad), "");
    let e = f.health.recv_timeout(WAIT).unwrap().unwrap_err();
    assert!(e.contains("ended at once"), "{e}");
    // it is tried again after a moment
    assert!(f.health.recv_timeout(WAIT).unwrap().is_err());
    // another version: it works, and falls after its first word
    let falls = script(
        t.path(),
        "falls",
        &format!("{hello}\necho '{{\"now\":{{\"title\":\"A song\"}}}}'\nexit 1"),
    );
    *f.path.lock().unwrap() = Some(falls);
    f.player.again();
    f.song("A song");
    assert_eq!(f.health.recv_timeout(WAIT), Ok(Ok(())));
    f.silence();
    let e = f.health.recv_timeout(WAIT).unwrap().unwrap_err();
    assert!(e.contains("ended by itself"), "{e}");
    f.song("A song");
    // one that speaks something newer is not used
    let new = script(
        t.path(),
        "new",
        "echo '{\"hello\":{\"interface\":\"2.0\",\"version\":\"9\"}}'; cat",
    );
    *f.path.lock().unwrap() = Some(new);
    f.player.again();
    f.until(|n| (*n == News::Now(None)).then_some(()));
    let end = Instant::now() + WAIT;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match f.health.recv_timeout(left).expect("it is heard") {
            Err(e) if e.contains("interface 2.0") => break,
            _ => {}
        }
    }
}
