//! The manager against the real engine: the patched aria2 of the Varia fork (`$LCO_ARIA2C`, else the fork's build),
//! on a free port, fetching from a file server in this process. Skipped with a note when none is there. Foyer works with
//! aria2-next and with aria2 1.37: run them with both.
use super::*;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{Receiver, channel};

pub(super) fn aria2c() -> Option<PathBuf> {
    let env = std::env::var("LCO_ARIA2C").ok();
    if let Some(p) = env.map(PathBuf::from).filter(|p| p.exists()) {
        return Some(p);
    }
    let fork = PathBuf::from("~/Dev/third-party/varia/bin/aria2-next");
    if fork.exists() {
        return Some(fork);
    }
    engine::find_binary()
}

/// The engine before aria2-next (`$LCO_ARIA2C_OLD`, else the fork's build of it).
pub(super) fn old_aria2c() -> Option<PathBuf> {
    let env = std::env::var_os("LCO_ARIA2C_OLD").map(PathBuf::from);
    let fork = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../varia/bin/aria2c");
    env.or(Some(fork)).filter(|p| p.exists())
}

/// Is this engine an aria2-next?
pub(super) fn is_next(bin: &Path) -> bool {
    let said = std::process::Command::new(bin).arg("--version").output();
    let said = String::from_utf8_lossy(&said.unwrap().stdout).into_owned();
    let version = said.lines().next().unwrap().split(' ').next_back().unwrap();
    left::keeps_state(version)
}

/// What the engine `bin` leaves beside or in the place of an unfinished `p`, so that it is known for one.
pub(super) fn mark_of(bin: &Path, p: &Path) -> PathBuf {
    match is_next(bin) {
        true => left::part_of(p),
        false => left::notes_of(p),
    }
}

/// A port nobody listens on, given out once: below the range the system picks from, so that no other test's server
/// comes to it either.
pub(super) fn free_port() -> u16 {
    static NEXT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let first = 20_000 + (std::process::id() % 100) as u16 * 100;
    loop {
        let port = first + NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

/// An engine a test started itself, stopped when the test ends, failed or not.
pub(super) struct Stopped(pub std::process::Child);

impl Drop for Stopped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A file server: `/big.bin` is `size` bytes of a pattern, with ranges (aria2 splits a file into pieces); anything
/// else is 404. It answers until the process ends.
fn file_server(size: usize) -> u16 {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || serve(s, size));
        }
    });
    port
}

pub(super) fn body_at(i: usize) -> u8 {
    (i % 251) as u8
}

fn serve(mut s: std::net::TcpStream, size: usize) {
    let mut buf = Vec::new();
    let mut b = [0u8; 2048];
    loop {
        let Ok(n) = s.read(&mut b) else { return };
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&b[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buf).into_owned();
    let mut lines = text.lines();
    let req = lines.next().unwrap_or("");
    let mut parts = req.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    if path != "/big.bin" {
        let _ = s
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let range = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("range"))
        .and_then(|(_, v)| v.trim().strip_prefix("bytes=").map(str::to_string));
    let (start, end) = match &range {
        Some(r) => {
            let (a, b) = r.split_once('-').unwrap_or((r.as_str(), ""));
            let a: usize = a.parse().unwrap_or(0);
            let b: usize = b.parse().unwrap_or(size - 1);
            (a, b.min(size - 1))
        }
        None => (0, size - 1),
    };
    let len = end + 1 - start;
    let head = if range.is_some() {
        format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Length: {len}\r\nContent-Range: bytes {start}-{end}/{size}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
        )
    } else {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {len}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
        )
    };
    if s.write_all(head.as_bytes()).is_err() || method == "HEAD" {
        return;
    }
    let mut i = start;
    let mut chunk = vec![0u8; 16 << 10];
    while i <= end {
        let n = chunk.len().min(end + 1 - i);
        for (k, c) in chunk[..n].iter_mut().enumerate() {
            *c = body_at(i + k);
        }
        if s.write_all(&chunk[..n]).is_err() {
            return;
        }
        i += n;
    }
}

/// An engine that asks for no secret, on `port`: Varia's, or the console's own as it was before 0.2.0.
pub(super) fn open_engine(bin: &Path, port: u16, dir: &Path, more: &[&str]) -> Stopped {
    let mut child = std::process::Command::new(bin);
    if is_next(bin) {
        child.arg(format!("--state-dir={}-state", dir.display()));
    }
    let child = child
        .args(["--no-conf", "--enable-rpc", "--quiet=true"])
        .args(["--allow-overwrite=false", "--auto-file-renaming=true"])
        .args(more)
        .arg(format!("--rpc-listen-port={port}"))
        .arg(format!("--dir={}", dir.display()))
        .spawn()
        .unwrap();
    let child = Stopped(child);
    assert!(engine::wait_ready(&Rpc::new(port), Duration::from_secs(8)).is_some());
    child
}

pub(super) struct Lab {
    _tmp: Option<tempfile::TempDir>,
    pub folder: PathBuf,
    pub registry: PathBuf,
    /// where another program's engine is looked for
    pub rpc: Rpc,
    pub rx: Receiver<Snapshot>,
    pub manager: Option<Manager>,
    pub bin: PathBuf,
}

fn lab(settings_speed: u32) -> Option<Lab> {
    let Some(bin) = aria2c() else {
        eprintln!("SKIPPED: no aria2c (set LCO_ARIA2C)");
        return None;
    };
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("dl");
    let registry = tmp.path().join("state/downloads.json");
    let rpc = Rpc::new(free_port());
    let (tx, rx) = channel();
    let manager = Manager::start_on(
        Settings {
            simultaneous: 2,
            speed_kbps: settings_speed,
            folder: folder.clone(),
        },
        registry.clone(),
        rpc.clone(),
        Some(bin.clone()),
        Box::new(move |s| {
            let _ = tx.send(s);
        }),
    );
    Some(Lab {
        _tmp: Some(tmp),
        folder,
        registry,
        rpc,
        rx,
        manager: Some(manager),
        bin,
    })
}

/// The console goes, and an engine it left at work goes too.
impl Drop for Lab {
    fn drop(&mut self) {
        drop(self.manager.take());
        super::again_tests::kill_engine(&self.registry);
    }
}

impl Lab {
    /// On a folder the test keeps itself.
    pub fn of(
        folder: PathBuf,
        registry: PathBuf,
        rpc: Rpc,
        rx: Receiver<Snapshot>,
        manager: Manager,
        bin: PathBuf,
    ) -> Lab {
        Lab {
            _tmp: None,
            folder,
            registry,
            rpc,
            rx,
            manager: Some(manager),
            bin,
        }
    }
    pub fn m(&self) -> &Manager {
        self.manager.as_ref().unwrap()
    }
    /// The console's own engine.
    pub fn engine(&self) -> Rpc {
        let key = engine::Key::read(&key_beside(&self.registry, true));
        key.expect("the console has an engine of its own").rpc()
    }
    /// The first snapshot within `secs` that `f` takes, or a panic with the last one seen.
    pub fn until(&self, secs: u64, what: &str, f: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let end = Instant::now() + Duration::from_secs(secs);
        let mut last = None;
        while Instant::now() < end {
            match self.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(s) => {
                    if f(&s) {
                        return s;
                    }
                    last = Some(s);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        panic!("{what}: not within {secs} s; last: {last:#?}");
    }
}

#[test]
fn a_file_is_fetched_paused_resumed_and_the_engine_stops_with_the_console() {
    let Some(mut lab) = lab(1024) else { return };
    let size = 3 << 20;
    let port = file_server(size);
    // the engine is not started before there is something to do
    let first = lab.until(5, "the first snapshot", |_| true);
    assert_eq!(first.engine.state, EngineState::Idle);
    assert!(first.records.is_empty());

    lab.m().send(Cmd::Add(AddRequest {
        url: format!("http://127.0.0.1:{port}/big.bin"),
        name: "Big Mod 1.2".into(),
        detail: "Test Game · Nexus Mods".into(),
        sub_dir: "Test Game".into(),
        file_name: "big-mod.bin".into(),
        ..Default::default()
    }));
    let started = lab.until(15, "the engine starts and the download moves", |s| {
        s.engine.state == EngineState::Ok
            && s.records
                .first()
                .is_some_and(|r| r.state == State::Active && r.done > 0)
    });
    assert!(
        started.engine.ours && !started.engine.shared,
        "{:?}",
        started.engine
    );
    assert!(
        left::keeps_state(&started.engine.version) == is_next(&lab.bin),
        "{:?}",
        started.engine
    );
    let r = &started.records[0];
    assert_eq!(r.name, "Big Mod 1.2");
    assert_eq!(r.detail, "Test Game · Nexus Mods");
    assert_eq!(r.total as usize, size);
    assert!(r.path.ends_with("dl/Test Game/big-mod.bin"), "{}", r.path);
    let gid = r.id.clone();
    assert!(!gid.is_empty());

    // 1 MB/s on 3 MB: there is time to pause it
    lab.m().send(Cmd::Pause(gid.clone()));
    let paused = lab.until(10, "paused", |s| {
        s.records
            .iter()
            .any(|r| r.id == gid && r.state == State::Paused)
    });
    assert_eq!(paused.records[0].speed, 0);
    assert!(
        paused.records[0].done < size as u64,
        "it stopped before the end"
    );
    lab.m().send(Cmd::Resume(gid.clone()));
    let done = lab.until(30, "done", |s| {
        s.records
            .iter()
            .any(|r| r.id == gid && r.state == State::Done)
    });
    let r = &done.records[0];
    assert_eq!(r.done as usize, size);
    assert!(r.finished_at > 0);
    assert_eq!(r.progress(), 1.0);
    let path = lab.folder.join("Test Game/big-mod.bin");
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes.len(), size);
    assert!(
        bytes.iter().enumerate().all(|(i, &b)| b == body_at(i)),
        "the bytes are the server's"
    );
    // the speed limit the engine was started with
    let own = lab.engine();
    let opts = own.call("aria2.getGlobalOption", vec![]).unwrap();
    assert_eq!(opts["max-overall-download-limit"], "1048576");
    assert_eq!(opts["max-concurrent-downloads"], "2");
    // the record is in the file between runs
    let (saved, reqs) = load(&lab.registry);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].state, State::Done);
    assert_eq!(reqs[0].1.file_name, "big-mod.bin");

    // the settings change reaches the running engine
    lab.m().send(Cmd::Settings(Settings {
        simultaneous: 5,
        speed_kbps: 0,
        folder: lab.folder.clone(),
    }));
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let opts = own.call("aria2.getGlobalOption", vec![]).unwrap();
        if opts["max-concurrent-downloads"] == "5" && opts["max-overall-download-limit"] == "0" {
            break;
        }
        assert!(
            Instant::now() < end,
            "the settings did not reach the engine: {opts}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    // a missing file fails with words; retry fails again; remove forgets it
    lab.m().send(Cmd::Add(AddRequest {
        url: format!("http://127.0.0.1:{port}/missing.bin"),
        name: "Missing".into(),
        ..Default::default()
    }));
    let failed = lab.until(15, "failed", |s| {
        s.records
            .iter()
            .any(|r| r.name == "Missing" && r.state == State::Failed)
    });
    let f = failed.records.iter().find(|r| r.name == "Missing").unwrap();
    assert_eq!(f.error, "the file was not found on the server", "{f:?}");
    let fid = f.id.clone();
    lab.m().send(Cmd::Retry(fid.clone()));
    let is = |s: &Snapshot, failed: bool| {
        s.records
            .iter()
            .any(|r| r.id == fid && (r.state == State::Failed) == failed)
    };
    lab.until(15, "tried again in its row", |s| is(s, false));
    let again = lab.until(15, "failed again", |s| is(s, true));
    assert_eq!(again.records.len(), 2);
    lab.m().send(Cmd::Remove(fid));
    lab.until(5, "removed", |s| s.records.len() == 1);
    lab.m().send(Cmd::ClearDone);
    lab.until(5, "cleared", |s| s.records.is_empty());
    assert!(path.exists(), "clearing the list keeps the file");
    assert!(load(&lab.registry).0.is_empty());

    // the console closes: its own idle engine goes with it, and so does its key. Not a moment later: the program ends
    // right behind the manager.
    drop(lab.manager.take());
    assert_eq!(engine::probe(&own), Probe::Gone);
    assert!(!key_beside(&lab.registry, true).exists());
    let _ = &lab.bin;
}

#[test]
fn a_cancelled_download_leaves_no_file_and_a_shared_engine_is_left_running() {
    let Some(bin) = aria2c() else {
        eprintln!("SKIPPED: no aria2c (set LCO_ARIA2C)");
        return;
    };
    // an engine "of someone else's" (Varia's): started here, on its own port
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    // its own limit makes the download slow enough to be cancelled half way: the console's limit is not for a shared
    // engine
    let slow = ["--max-overall-download-limit=512K"];
    let mut other = open_engine(&bin, port, &tmp.path().join("other"), &slow);
    let rpc = Rpc::new(port);

    let folder = tmp.path().join("dl");
    let (tx, rx) = channel();
    let manager = Manager::start_on(
        Settings {
            simultaneous: 1,
            speed_kbps: 8192,
            folder: folder.clone(),
        },
        tmp.path().join("downloads.json"),
        rpc.clone(),
        Some(bin.clone()),
        Box::new(move |s| {
            let _ = tx.send(s);
        }),
    );
    let mut lab = Lab {
        _tmp: Some(tmp),
        folder: folder.clone(),
        registry: PathBuf::new(),
        rpc: rpc.clone(),
        rx,
        manager: Some(manager),
        bin,
    };
    let first = lab.until(5, "attached", |s| s.engine.state == EngineState::Ok);
    assert!(
        first.engine.shared && !first.engine.ours,
        "{:?}",
        first.engine
    );
    let opts = rpc.call("aria2.getGlobalOption", vec![]).unwrap();
    assert_eq!(
        opts["max-overall-download-limit"], "524288",
        "a shared engine keeps its own limit"
    );

    let size = 4 << 20;
    let fport = file_server(size);
    lab.m().send(Cmd::Add(AddRequest {
        url: format!("http://127.0.0.1:{fport}/big.bin"),
        name: "Slow".into(),
        ..Default::default()
    }));
    let moving = lab.until(15, "moving", |s| {
        s.records
            .first()
            .is_some_and(|r| r.state == State::Active && r.done > 0)
    });
    let gid = moving.records[0].id.clone();
    let path = PathBuf::from(&moving.records[0].path);
    assert!(path.starts_with(&folder), "{}", path.display());
    lab.m().send(Cmd::Cancel(gid.clone()));
    lab.until(10, "gone from the list", |s| s.records.is_empty());
    std::thread::sleep(Duration::from_millis(300));
    assert!(!path.exists(), "the part file is deleted");
    assert!(!left::is_begun(&path), "and what the engine had beside it");
    // the engine no longer knows it
    let e = rpc.call("aria2.tellStatus", vec![json!(gid)]).unwrap_err();
    assert!(e.is_not_found(), "{e:?}");

    // the console closes: the shared engine is not its to stop
    drop(lab.manager.take());
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        engine::version(&rpc).is_some(),
        "a shared engine is left running"
    );
    let _ = rpc.call("aria2.shutdown", vec![]);
    let _ = other.0.wait();
}

#[test]
fn an_unfinished_record_from_the_last_run_is_failed_when_there_is_no_engine_to_be_had() {
    let tmp = tempfile::tempdir().unwrap();
    let registry = tmp.path().join("downloads.json");
    let old = Record {
        id: "abc".into(),
        name: "Left over".into(),
        state: State::Active,
        done: 5,
        total: 10,
        added_at: 1,
        ..Default::default()
    };
    let done = Record {
        id: "def".into(),
        name: "Was done".into(),
        state: State::Done,
        finished_at: 2,
        ..Default::default()
    };
    save(
        &registry,
        &[old, done],
        &[(
            "abc".into(),
            AddRequest {
                url: "http://x/y".into(),
                ..Default::default()
            },
        )],
    );
    let (tx, rx) = channel();
    let m = Manager::start_on(
        Settings {
            simultaneous: 1,
            speed_kbps: 0,
            folder: tmp.path().join("dl"),
        },
        registry.clone(),
        Rpc::new(free_port()),
        Some(PathBuf::from("/nonexistent/aria2c")),
        Box::new(move |s| {
            let _ = tx.send(s);
        }),
    );
    let s = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(s.records.len(), 2);
    let left = |s: &Snapshot| {
        s.records
            .iter()
            .find(|r| r.name == "Left over")
            .unwrap()
            .clone()
    };
    assert_eq!(left(&s).state, State::Active, "first as it was");
    let end = Instant::now() + Duration::from_secs(5);
    let s = loop {
        let s = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        if left(&s).state == State::Failed {
            break s;
        }
        assert!(Instant::now() < end);
    };
    assert_eq!(left(&s).error, "the download engine is not running");
    assert!(left(&s).finished_at > 0);
    assert_eq!(
        s.records.iter().find(|r| r.id == "def").unwrap().state,
        State::Done
    );
    assert_eq!(s.engine.state, EngineState::NotFound);
    // a new download with no engine binary: kept as failed with the reason
    m.send(Cmd::Add(AddRequest {
        url: "http://127.0.0.1:1/x".into(),
        name: "No engine".into(),
        ..Default::default()
    }));
    let end = Instant::now() + Duration::from_secs(5);
    let s = loop {
        let s = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        if s.records
            .iter()
            .any(|r| r.name == "No engine" && r.state.finished())
        {
            break s;
        }
        assert!(Instant::now() < end);
    };
    assert_eq!(s.engine.state, EngineState::NotFound);
    assert_eq!(s.engine.note, engine::NOT_FOUND);
    let r = s.records.iter().find(|r| r.name == "No engine").unwrap();
    assert_eq!(r.state, State::Failed);
    assert_eq!(r.error, "the download engine is not running");
    drop(m);
    let (saved, _) = load(&registry);
    assert_eq!(saved.len(), 3);
}

#[test]
fn a_status_answer_fills_a_record() {
    let mut r = Record {
        id: "g".into(),
        ..Default::default()
    };
    let st = json!({
        "gid": "g", "status": "active", "totalLength": "1000", "completedLength": "250", "downloadSpeed": "50",
        "files": [{"path": "/tmp/dl/some file.zip"}]
    });
    assert!(apply_status(&mut r, &st));
    assert_eq!(r.state, State::Active);
    assert_eq!((r.total, r.done, r.speed), (1000, 250, 50));
    assert_eq!(
        r.name, "some file.zip",
        "the file's name when the source gave none"
    );
    assert_eq!(r.path, "/tmp/dl/some file.zip");
    assert!(!apply_status(&mut r, &st), "nothing changed");
    let st = json!({"gid": "g", "status": "paused", "totalLength": "1000", "completedLength": "250", "downloadSpeed": "50"});
    apply_status(&mut r, &st);
    assert_eq!(r.state, State::Paused);
    assert_eq!(r.speed, 0, "a paused one has no speed");
    let st = json!({"gid": "g", "status": "error", "totalLength": "1000", "completedLength": "250", "errorCode": "9", "errorMessage": "x"});
    apply_status(&mut r, &st);
    assert_eq!(r.state, State::Failed);
    assert_eq!(r.error, "not enough room on the disk");
    assert!(r.finished_at > 0);
    let st =
        json!({"gid": "g", "status": "complete", "totalLength": "1000", "completedLength": "1000"});
    apply_status(&mut r, &st);
    assert_eq!(r.state, State::Done);
    assert_eq!(r.error, "");
    let st =
        json!({"gid": "g", "status": "removed", "totalLength": "1000", "completedLength": "1000"});
    apply_status(&mut r, &st);
    assert_eq!(r.state, State::Failed);
    assert_eq!(r.error, "it was removed from the engine");
    let mut named = Record {
        name: "Given".into(),
        ..Default::default()
    };
    apply_status(
        &mut named,
        &json!({"status": "waiting", "files": [{"path": "/x/y.bin"}]}),
    );
    assert_eq!(named.name, "Given", "a given name is kept");
}

#[test]
fn the_options_of_an_add() {
    let folder = Path::new("/home/me/Downloads/Foyer");
    let (dir, o) = add_options(
        &AddRequest {
            url: "http://x/y".into(),
            sub_dir: "Cyberpunk 2077".into(),
            file_name: "../a/b.zip".into(),
            headers: vec!["apikey: k".into()],
            ..Default::default()
        },
        folder,
    );
    assert_eq!(
        dir,
        PathBuf::from("/home/me/Downloads/Foyer/Cyberpunk 2077")
    );
    assert_eq!(o["dir"], "/home/me/Downloads/Foyer/Cyberpunk 2077");
    assert_eq!(o["out"], "_a_b.zip");
    assert_eq!(o["header"], json!(["apikey: k"]));
    let (dir, o) = add_options(&AddRequest::default(), folder);
    assert_eq!(dir, folder);
    assert!(o.get("out").is_none());
    assert!(o.get("header").is_none());
    // a folder of its own (a game's Mods folder) wins; a relative one is no folder
    let mut own = AddRequest {
        sub_dir: "G".into(),
        dir: "/games/The Game Mods/Downloads".into(),
        ..Default::default()
    };
    let (dir, o) = add_options(&own, folder);
    assert_eq!(dir, own.dir);
    assert_eq!(o["dir"], "/games/The Game Mods/Downloads");
    own.dir = "Downloads".into();
    assert_eq!(add_options(&own, folder).0, folder.join("G"));
}

#[test]
fn the_file_between_runs_round_trips() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("deep/er/downloads.json");
    let r = Record {
        id: "1".into(),
        name: "N".into(),
        state: State::Paused,
        total: 7,
        ..Default::default()
    };
    let req = AddRequest {
        url: "http://a/b".into(),
        headers: vec!["X: y".into()],
        sub_dir: "G".into(),
        dir: "/games/Mods".into(),
        ..Default::default()
    };
    save(&p, &[r.clone()], &[("1".into(), req.clone())]);
    let (rs, reqs) = load(&p);
    assert_eq!(rs, vec![r]);
    assert_eq!(reqs, vec![("1".to_string(), req)]);
    assert_eq!(load(Path::new("/nonexistent/x.json")), (vec![], vec![]));
    std::fs::write(&p, "garbage").unwrap();
    assert_eq!(load(&p), (vec![], vec![]), "a broken file is an empty one");
}

/// The console's own of a version before 0.2.0, on Varia's port and with no secret.
#[test]
fn a_left_over_engine_of_an_older_console_is_adopted_and_stopped_once_idle() {
    let Some(bin) = aria2c() else {
        eprintln!("SKIPPED: no aria2c (set LCO_ARIA2C)");
        return;
    };
    // an engine a run of the console left behind: its folder is the console's download folder
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("dl");
    let port = free_port();
    let mut left = open_engine(&bin, port, &folder, &["--max-concurrent-downloads=3"]);
    let rpc = Rpc::new(port);
    let (tx, rx) = channel();
    let manager = Manager::start_on(
        Settings {
            simultaneous: 2,
            speed_kbps: 0,
            folder: folder.clone(),
        },
        tmp.path().join("downloads.json"),
        rpc.clone(),
        Some(bin.clone()),
        Box::new(move |s| {
            let _ = tx.send(s);
        }),
    );
    let s = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(s.engine.state, EngineState::Ok);
    assert!(
        s.engine.ours && !s.engine.shared,
        "its folder is ours: {:?}",
        s.engine
    );
    // the console's settings reached it
    let opts = rpc.call("aria2.getGlobalOption", vec![]).unwrap();
    assert_eq!(opts["max-concurrent-downloads"], "2");
    // the console closes with nothing running: the adopted engine is stopped
    drop(manager);
    let end = Instant::now() + Duration::from_secs(20);
    while engine::version(&rpc.clone().with_timeout(Duration::from_millis(300))).is_some() {
        assert!(Instant::now() < end, "the adopted engine was not stopped");
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = left.0.wait();
}

/// What a page in a browser can do is ask for an address, or send a form to one: neither gets a download into the
/// console's engine. (Without a secret both did.)
#[test]
fn a_web_page_cannot_give_the_consoles_engine_a_download() {
    let Some(lab) = lab(0) else { return };
    let web = file_server(1 << 20);
    lab.m().send(Cmd::Add(AddRequest {
        url: format!("http://127.0.0.1:{web}/big.bin"),
        ..Default::default()
    }));
    lab.until(30, "done", |s| {
        s.records.first().is_some_and(|r| r.state == State::Done)
    });
    let own = lab.engine();
    let there = lab.folder.join("theirs");
    let ask = json!([
        [format!("http://127.0.0.1:{web}/big.bin")],
        {"dir": there.to_string_lossy(), "out": "x.bin"}
    ]);
    let body = json!({"jsonrpc": "2.0", "id": "1", "method": "aria2.addUri", "params": ask});
    let body = body.to_string();
    let hex: String = ask
        .to_string()
        .bytes()
        .map(|b| format!("%{b:02x}"))
        .collect();
    let asked = [
        // `params` in an address is base64 or, as here, what aria2 takes for it: refused either way before it is read
        format!(
            "GET /jsonrpc?method=aria2.addUri&id=1&params={hex}&jsoncallback=f HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
        ),
        format!(
            "POST /jsonrpc HTTP/1.1\r\nHost: x\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
    ];
    for a in asked {
        let mut s = std::net::TcpStream::connect((Ipv4Addr::LOCALHOST, own.port())).unwrap();
        s.write_all(a.as_bytes()).unwrap();
        let mut told = String::new();
        let _ = s.read_to_string(&mut told);
        assert!(!told.contains("\"result\""), "{told}");
    }
    assert!(matches!(
        Rpc::new(own.port()).call("aria2.getVersion", vec![]),
        Err(RpcError::Aria2 { .. })
    ));
    let stat = own.call("aria2.getGlobalStat", vec![]).unwrap();
    assert_eq!((num(&stat, "numActive"), num(&stat, "numWaiting")), (0, 0));
    std::thread::sleep(Duration::from_millis(300));
    assert!(!there.exists());
}

/// Somebody else's engine that wants a secret listens on Varia's port: the console starts its own, at once.
#[test]
fn an_engine_that_is_not_open_to_the_console_is_not_waited_for() {
    let Some(bin) = aria2c() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let mut closed = std::process::Command::new(&bin);
    closed.args([
        "--no-conf",
        "--enable-rpc",
        "--quiet=true",
        "--rpc-secret=other",
    ]);
    closed.arg(format!("--rpc-listen-port={port}"));
    closed.arg(format!("--dir={}", tmp.path().join("other").display()));
    let _closed = Stopped(closed.spawn().unwrap());
    let theirs = Rpc::new(port).with_secret("other");
    assert!(engine::wait_ready(&theirs, Duration::from_secs(8)).is_some());
    let registry = tmp.path().join("state/downloads.json");
    let (tx, rx) = channel();
    let manager = Manager::start_on(
        Settings {
            simultaneous: 1,
            speed_kbps: 0,
            folder: tmp.path().join("dl"),
        },
        registry.clone(),
        Rpc::new(port),
        Some(bin.clone()),
        Box::new(move |s| {
            let _ = tx.send(s);
        }),
    );
    let folder = tmp.path().join("dl");
    let lab = Lab::of(folder, registry, Rpc::new(port), rx, manager, bin);
    let web = file_server(1 << 20);
    lab.m().send(Cmd::Add(AddRequest {
        url: format!("http://127.0.0.1:{web}/big.bin"),
        ..Default::default()
    }));
    // (a refusal comes a second late, and it is asked twice: once at the start and once for the download)
    let s = lab.until(8, "an engine of its own", |s| {
        s.engine.state == EngineState::Ok
    });
    assert!(s.engine.ours && !s.engine.shared, "{:?}", s.engine);
    lab.until(20, "done", |s| {
        s.records.first().is_some_and(|r| r.state == State::Done)
    });
    let stat = theirs.call("aria2.getGlobalStat", vec![]).unwrap();
    assert_eq!(
        num(&stat, "numStoppedTotal"),
        0,
        "the other had no part in it"
    );
}

#[test]
fn an_engine_of_ours_that_serves_someone_else_is_left_running_when_the_console_quits() {
    let Some(mut lab) = lab(1024) else { return };
    let size = 4 << 20;
    let port = file_server(size);
    lab.m().send(Cmd::Add(AddRequest {
        url: format!("http://127.0.0.1:{port}/big.bin"),
        name: "Ours".into(),
        file_name: "ours.bin".into(),
        ..Default::default()
    }));
    let done = lab.until(30, "ours done", |s| {
        s.records.first().is_some_and(|r| r.state == State::Done)
    });
    assert!(done.engine.ours);
    // a download that is not in the console's list: at 1 MB/s it runs for about 4 s
    let other_dir = lab.folder.parent().unwrap().join("varia");
    let own = lab.engine();
    let gid = own
        .call(
            "aria2.addUri",
            vec![
                json!([format!("http://127.0.0.1:{port}/big.bin")]),
                json!({"dir": other_dir.to_string_lossy()}),
            ],
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    // the console closes: its engine is busy with someone else's download, so it stays
    drop(lab.manager.take());
    std::thread::sleep(Duration::from_millis(800));
    let st = own
        .call("aria2.tellStatus", vec![gid.clone(), json!(["status"])])
        .expect("the engine still answers");
    assert_eq!(st["status"], "active", "the other's download goes on");
    let _ = own.call("aria2.forceShutdown", vec![]);
}

/// An update of the engine that does not start is taken back beside the manager, which then goes on with what failed for it.
#[test]
fn what_failed_for_want_of_an_engine_goes_on_with_another_one() {
    use std::os::unix::fs::PermissionsExt;
    let Some(real) = aria2c() else {
        eprintln!("SKIPPED: no aria2c (set LCO_ARIA2C)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let at = |p: &str| tmp.path().join(p);
    // `current` leads to the version in use, as with the parts of Foyer
    for v in ["1", "2"] {
        std::fs::create_dir_all(at(v)).unwrap();
        std::fs::copy(&real, at(v).join("aria2c")).unwrap();
    }
    let run = |v: &str, mode| {
        let f = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(at(v).join("aria2c"), f).unwrap();
    };
    run("2", 0o644);
    std::os::unix::fs::symlink("2", at("current")).unwrap();
    let port = file_server(100_000);
    let (tx, rx) = channel();
    let (registry, rpc) = (at("state/downloads.json"), Rpc::new(free_port()));
    let bin = at("current/aria2c");
    let manager = Manager::start_on(
        Settings {
            simultaneous: 2,
            speed_kbps: 0,
            folder: at("dl"),
        },
        registry.clone(),
        rpc.clone(),
        Some(bin.clone()),
        Box::new(move |s| {
            let _ = tx.send(s);
        }),
    );
    let lab = Lab::of(at("dl"), registry, rpc, rx, manager, bin);
    for name in ["big.bin", "not-there"] {
        lab.m().send(Cmd::Add(AddRequest {
            url: format!("http://127.0.0.1:{port}/{name}"),
            ..Default::default()
        }));
    }
    let s = lab.until(10, "it does not start", |s| {
        s.records.len() == 2 && s.records.iter().all(|r| r.state == State::Failed)
    });
    assert_eq!(s.engine.state, EngineState::Failed);
    let file = |v: &str| at(v).join("aria2c").canonicalize().ok();
    assert_eq!(s.engine.program, file("2"), "which one it was is said");

    std::fs::remove_file(at("current")).unwrap();
    std::os::unix::fs::symlink("1", at("current")).unwrap();
    lab.m().send(Cmd::OtherEngine);
    let s = lab.until(20, "the other one did it", |s| {
        s.records[0].state == State::Done && s.records[1].state == State::Failed
    });
    assert_eq!(
        (s.engine.state, s.engine.program),
        (EngineState::Ok, file("1"))
    );
    // the file is not on the server: that is no fault of the engine, and it is not tried again for another one
    let why = s.records[1].error.clone();
    assert_ne!(why, again::NO_ENGINE);
    lab.m().send(Cmd::OtherEngine);
    std::thread::sleep(Duration::from_millis(500));
    assert!(lab.rx.try_iter().all(|s| s.records[1].error == why));
}
