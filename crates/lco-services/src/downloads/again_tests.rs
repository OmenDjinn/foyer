//! Downloads that go on by themselves: after a cut, a dead engine, a closed or crashed console; and never into a file
//! that was there before. Against the real engine and a file server of our own that can be taken away.
use super::tests::{Lab, aria2c, body_at, free_port, is_next, mark_of, old_aria2c, open_engine};
use super::*;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

/// A file server that can go away and come back. Every path is a file of `size` bytes; `slow` bytes a second for one
/// connection. `gate`: only an address that ends in it is served, all others get `refuse`.
pub(super) struct Served {
    pub port: u16,
    size: usize,
    slow: usize,
    down: AtomicBool,
    pub refuse: AtomicU16,
    pub gate: Mutex<String>,
    /// says how long the file is and sends nothing of it
    pub mute: AtomicBool,
    /// does not say how long the file is, and always sends it from the start
    pub vague: AtomicBool,
    /// bytes sent, requests answered with a piece of the file
    pub sent: AtomicU32,
}

impl Served {
    pub fn start(size: usize, slow: usize) -> Arc<Served> {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let me = Arc::new(Served {
            port: l.local_addr().unwrap().port(),
            size,
            slow,
            down: AtomicBool::new(false),
            refuse: AtomicU16::new(0),
            gate: Mutex::new(String::new()),
            mute: AtomicBool::new(false),
            vague: AtomicBool::new(false),
            sent: AtomicU32::new(0),
        });
        me.clone().listen(l);
        me
    }
    fn listen(self: Arc<Served>, l: TcpListener) {
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                if self.down.load(SeqCst) {
                    return;
                }
                let me = self.clone();
                std::thread::spawn(move || me.serve(s));
            }
        });
    }
    /// Every connection is cut and new ones are refused.
    pub fn stop(&self) {
        self.down.store(true, SeqCst);
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
    pub fn back(self: &Arc<Served>) {
        let end = Instant::now() + Duration::from_secs(5);
        let l = loop {
            match TcpListener::bind((Ipv4Addr::LOCALHOST, self.port)) {
                Ok(l) => break l,
                Err(e) => assert!(Instant::now() < end, "{e}"),
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        self.down.store(false, SeqCst);
        self.clone().listen(l);
    }
    pub fn url(&self, name: &str) -> String {
        format!("http://127.0.0.1:{}/{name}", self.port)
    }
    fn serve(&self, mut s: TcpStream) {
        let (mut buf, mut b) = (Vec::new(), [0u8; 2048]);
        while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
            match s.read(&mut b) {
                Ok(n) if n > 0 => buf.extend_from_slice(&b[..n]),
                _ => return,
            }
        }
        let text = String::from_utf8_lossy(&buf).into_owned();
        let path = text.split_whitespace().nth(1).unwrap_or("").to_string();
        let refuse = self.refuse.load(SeqCst);
        if refuse != 0 && !path.ends_with(&*self.gate.lock().unwrap()) {
            let _ = write!(
                s,
                "HTTP/1.1 {refuse} No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            return;
        }
        let range = text
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case("range"))
            .and_then(|(_, v)| v.trim().strip_prefix("bytes=").map(str::to_string));
        let (a, z) = range
            .as_deref()
            .and_then(|r| r.split_once('-'))
            .map(|(a, z)| (a.parse().unwrap_or(0), z.parse().unwrap_or(self.size - 1)))
            .unwrap_or((0, self.size - 1));
        let vague = self.vague.load(SeqCst);
        let (a, z) = if vague { (0, self.size - 1) } else { (a, z) };
        let z = z.min(self.size - 1);
        let head = match range {
            Some(_) => format!(
                "206 Partial Content\r\nContent-Range: bytes {a}-{z}/{}",
                self.size
            ),
            None => "200 OK".into(),
        };
        let head = match vague {
            true => "200 OK\r\nTransfer-Encoding: chunked".into(),
            false => format!(
                "{head}\r\nContent-Length: {}\r\nAccept-Ranges: bytes",
                z + 1 - a
            ),
        };
        let _ = write!(s, "HTTP/1.1 {head}\r\nConnection: close\r\n\r\n");
        while self.mute.load(SeqCst) && !self.down.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let (t, mut i) = (Instant::now(), a);
        while i <= z {
            let n = (16 << 10).min(z + 1 - i);
            let mut chunk: Vec<u8> = (i..i + n).map(body_at).collect();
            if vague {
                chunk = [format!("{n:x}\r\n").into_bytes(), chunk, b"\r\n".to_vec()].concat();
            }
            if self.down.load(SeqCst) || s.write_all(&chunk).is_err() {
                return;
            }
            self.sent.fetch_add(n as u32, SeqCst);
            i += n;
            let due = Duration::from_secs_f64((i - a) as f64 / self.slow as f64);
            std::thread::sleep(due.saturating_sub(t.elapsed()));
        }
        if vague {
            let _ = s.write_all(b"0\r\n\r\n");
        }
    }
}

pub(super) fn whole(p: impl AsRef<Path>, size: usize) -> bool {
    let b = std::fs::read(p).unwrap_or_default();
    b.len() == size && b.iter().enumerate().all(|(i, &b)| b == body_at(i))
}

/// A console on `tmp`: started again with the same folder and port it finds what the last one left.
fn console(tmp: &Path, port: u16) -> Option<Lab> {
    console_with(tmp, port, true, Patience::default())
}

fn console_with(tmp: &Path, port: u16, goes_on: bool, patience: Patience) -> Option<Lab> {
    let Some(bin) = aria2c() else {
        eprintln!("SKIPPED: no aria2c (set LCO_ARIA2C)");
        return None;
    };
    Some(console_of(bin, tmp, port, goes_on, patience))
}

/// With this engine.
fn console_of(bin: PathBuf, tmp: &Path, port: u16, goes_on: bool, patience: Patience) -> Lab {
    let (folder, registry) = (tmp.join("dl"), tmp.join("state/downloads.json"));
    let rpc = Rpc::new(port);
    let (tx, rx) = channel();
    let manager = Manager::start_with(
        Settings {
            simultaneous: 3,
            speed_kbps: 0,
            folder: folder.clone(),
        },
        registry.clone(),
        rpc.clone(),
        Some(bin.clone()),
        goes_on,
        patience,
        Box::new(move |s| {
            let _ = tx.send(s);
        }),
    );
    Lab::of(folder, registry, rpc, rx, manager, bin)
}

fn ask(url: String, name: &str) -> Cmd {
    Cmd::Add(AddRequest {
        url,
        name: name.into(),
        ..Default::default()
    })
}

fn only(s: &Snapshot) -> &Record {
    assert_eq!(s.records.len(), 1, "{:#?}", s.records);
    &s.records[0]
}

fn done(s: &Snapshot) -> bool {
    only(s).state == State::Done
}

const MB: usize = 1 << 20;

#[test]
fn a_cut_is_waited_for_and_the_download_goes_on() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console(tmp.path(), free_port()) else {
        return;
    };
    let web = Served::start(12 * MB, MB / 2);
    lab.m().send(ask(web.url("cut.bin"), "Cut"));
    let moving = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > MB as u64
    });
    let id = only(&moving).id.clone();
    web.stop();
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        if let Ok(s) = lab.rx.recv_timeout(Duration::from_millis(100)) {
            assert!(!only(&s).state.finished(), "{:?}", only(&s));
        }
    }
    let before = web.sent.load(SeqCst) as usize;
    web.back();
    let end = lab.until(40, "done after the cut", done);
    assert_eq!(only(&end).id, id, "the same row");
    assert!(whole(&only(&end).path, 12 * MB));
    let again = web.sent.load(SeqCst) as usize - before;
    assert!(
        before + again < 14 * MB,
        "what was there is not fetched again: {before} + {again}"
    );
}

#[test]
fn an_older_file_of_the_same_name_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console(tmp.path(), free_port()) else {
        return;
    };
    let web = Served::start(2 * MB, 8 * MB);
    std::fs::create_dir_all(&lab.folder).unwrap();
    for (name, len) in [
        ("short.bin", MB),
        ("same.bin", 2 * MB),
        ("long.bin", 3 * MB),
    ] {
        let old = lab.folder.join(name);
        std::fs::write(&old, vec![7u8; len]).unwrap();
        lab.m().send(ask(web.url(name), name));
        let s = lab.until(15, name, |s| {
            s.records
                .iter()
                .any(|r| r.name == name && r.state == State::Done)
        });
        let r = s.records.iter().find(|r| r.name == name).unwrap();
        assert!(whole(&r.path, 2 * MB), "{name}: {r:?}");
        assert_eq!(std::fs::read(&old).unwrap(), vec![7u8; len], "{name}");
    }
}

/// What somebody else (or a download long forgotten) left half way under the same name: neither a base for this one
/// nor in its way.
#[test]
fn an_unfinished_file_of_the_same_name_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console(tmp.path(), free_port()) else {
        return;
    };
    // one of the same size with other bytes, one of another size
    for (n, other) in [Served::start(4 * MB, MB / 8), Served::start(6 * MB, MB / 8)]
        .iter()
        .enumerate()
    {
        let name = format!("left-{n}.bin");
        lab.m().send(ask(web_of(other, &name), "first"));
        let s = lab.until(15, "half way", |s| {
            s.records
                .iter()
                .any(|r| r.name == "first" && r.done > 200_000)
        });
        let first = s.records.iter().find(|r| r.name == "first").unwrap();
        // the engine forgets it, its two files stay
        let _ = lab
            .engine()
            .call("aria2.forceRemove", vec![json!(first.id)]);
        let old = PathBuf::from(&first.path);
        lab.until(10, "over", |s| {
            s.records
                .iter()
                .any(|r| r.name == "first" && r.state.finished())
        });
        let (bytes, ctl) = match is_next(&lab.bin) {
            true => (left::part_of(&old), None),
            false => (old.clone(), Some(left::notes_of(&old))),
        };
        assert!(bytes.exists());
        std::fs::write(&bytes, vec![7u8; 4 * MB]).unwrap();
        let kept = ctl.map(|c| {
            (
                std::fs::read(&c).expect("the engine's own file is there"),
                c,
            )
        });
        lab.m().send(Cmd::Remove(first.id.clone()));
        if let Some((kept, ctl)) = &kept {
            std::fs::write(ctl, kept).unwrap();
        }

        let web = Served::start(4 * MB, 8 * MB);
        let now = format!("second-{n}");
        lab.m().send(ask(web_of(&web, &name), &now));
        let s = lab.until(20, "the second one", |s| {
            s.records
                .iter()
                .any(|r| r.name == now && r.state.finished())
        });
        let r = s.records.iter().find(|r| r.name == now).unwrap();
        assert_eq!(r.state, State::Done, "{r:?}");
        assert!(whole(&r.path, 4 * MB), "{r:?}");
        assert_ne!(PathBuf::from(&r.path), old);
        assert!(std::fs::read(&bytes).is_ok_and(|b| b == vec![7u8; 4 * MB]));
    }
}

fn web_of(w: &Arc<Served>, name: &str) -> String {
    w.url(name)
}

#[test]
fn the_engine_dies_and_the_download_goes_on() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(12 * MB, MB / 2);
    lab.m().send(ask(web.url("a.bin"), "Engine"));
    lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > MB as u64
    });
    kill_engine(&lab.registry);
    let end = lab.until(40, "done after the engine died", |s| {
        assert_ne!(only(s).state, State::Failed, "{:?}", only(s));
        done(s)
    });
    assert!(whole(&only(&end).path, 12 * MB));
}

/// The engines of the console whose records are `registry`, a trial run's too.
fn engines(registry: &Path) -> Vec<i32> {
    let flag = |goes_on| {
        format!(
            "--conf-path={}",
            super::key_beside(registry, goes_on).display()
        )
    };
    let flags = [flag(true), flag(false)];
    let its_own = |p: &std::fs::DirEntry| {
        let line = std::fs::read(p.path().join("cmdline")).unwrap_or_default();
        line.split(|b| *b == 0)
            .any(|a| flags.iter().any(|f| a == f.as_bytes()))
    };
    let all = std::fs::read_dir("/proc").unwrap().flatten();
    all.filter(its_own)
        .map(|p| p.file_name().to_string_lossy().parse().unwrap())
        .collect()
}

/// Kill the engine of the console whose records are `registry`, as a crash would.
pub(super) fn kill_engine(registry: &Path) {
    for pid in engines(registry) {
        // SAFETY: a plain signal to the engine this test started
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

/// What it used of the processor so far, in hundredths of a second.
fn engine_time(registry: &Path) -> u64 {
    let of = |pid: &i32| {
        let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let rest = s.rsplit(')').next().unwrap_or("").to_string();
        let w: Vec<u64> = (rest.split_whitespace().skip(11).take(2))
            .filter_map(|w| w.parse().ok())
            .collect();
        w.iter().sum::<u64>()
    };
    engines(registry).iter().map(of).sum()
}

#[test]
fn what_was_unfinished_goes_on_with_the_next_console_and_a_paused_one_stays_paused() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(mut lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(12 * MB, MB / 4);
    lab.m().send(ask(web.url("runs.bin"), "Runs"));
    lab.m().send(ask(web.url("rests.bin"), "Rests"));
    let s = lab.until(15, "both moving", |s| {
        s.records.len() == 2 && s.records.iter().all(|r| r.done > 200_000)
    });
    let rests = s.records.iter().find(|r| r.name == "Rests").unwrap();
    lab.m().send(Cmd::Pause(rests.id.clone()));
    lab.until(10, "paused", |s| {
        s.records.iter().any(|r| r.state == State::Paused)
    });
    // the computer goes off: the engine dies with the console
    drop(lab.manager.take());
    kill_engine(&lab.registry);
    std::thread::sleep(Duration::from_millis(300));

    let lab = console(tmp.path(), port).unwrap();
    let of = |s: &Snapshot, n: &str| s.records.iter().find(|r| r.name == n).unwrap().clone();
    let s = lab.until(40, "the running one is done", |s| {
        s.records.len() == 2 && of(s, "Runs").state == State::Done
    });
    assert!(whole(of(&s, "Runs").path, 12 * MB));
    let r = of(&s, "Rests");
    assert_eq!(r.state, State::Paused, "{r:?}");
    let had = r.done;
    assert!(had > 200_000);
    lab.m().send(Cmd::Resume(r.id));
    let s = lab.until(40, "the paused one, resumed", |s| {
        s.records.len() == 2 && of(s, "Rests").state == State::Done
    });
    assert!(whole(of(&s, "Rests").path, 12 * MB));
}

/// Nobody needs an engine for one that is paused: it goes with the console, and the next one has the download as it was.
#[test]
fn a_paused_one_keeps_no_engine_there_when_the_console_closes() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(mut lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(6 * MB, MB / 2);
    lab.m().send(ask(web.url("rests.bin"), "Rests"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > 200_000
    });
    lab.m().send(Cmd::Pause(only(&s).id.clone()));
    lab.until(10, "paused", |s| only(s).state == State::Paused);
    assert_eq!(engines(&lab.registry).len(), 1);
    drop(lab.manager.take());
    assert!(engines(&lab.registry).is_empty());

    let lab = console(tmp.path(), port).unwrap();
    let s = lab.until(10, "there again", |s| s.records.len() == 1);
    let r = only(&s).clone();
    assert_eq!(r.state, State::Paused, "{r:?}");
    assert!(r.done > 200_000);
    lab.m().send(Cmd::Resume(r.id));
    let s = lab.until(40, "resumed", done);
    assert!(whole(&only(&s).path, 6 * MB));
}

/// It ended well while no console looked, and the engine is gone since: not fetched a second time.
#[test]
fn one_that_was_finished_without_a_console_is_done() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(mut lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(6 * MB, MB / 2);
    lab.m().send(ask(web.url("alone.bin"), "Alone"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > 200_000
    });
    let path = only(&s).path.clone();
    drop(lab.manager.take());
    let end = Instant::now() + Duration::from_secs(20);
    while !whole(&path, 6 * MB) || left::is_begun(Path::new(&path)) {
        assert!(Instant::now() < end, "the engine goes on without a console");
        std::thread::sleep(Duration::from_millis(100));
    }
    kill_engine(&lab.registry);
    let sent = web.sent.load(SeqCst);
    let lab = console(tmp.path(), port).unwrap();
    let s = lab.until(10, "done", |s| only(s).state.finished());
    assert_eq!(only(&s).state, State::Done, "{:?}", only(&s));
    assert_eq!(only(&s).path, path);
    assert_eq!(web.sent.load(SeqCst), sent, "nothing was fetched again");
}

/// It ends after the console asked about it for the last time: the engine, which alone knows, is there for the next one.
#[test]
fn one_that_ends_while_the_console_closes_is_not_fetched_again() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(mut lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(MB, 64 * MB);
    web.mute.store(true, SeqCst);
    lab.m().send(ask(web.url("small.bin"), "Small"));
    let s = lab.until(15, "begun", |s| {
        s.records.len() == 1 && only(s).state == State::Active && only(s).total > 0
    });
    assert_eq!(only(&s).done, 0);
    let engine = Key::read(&key_beside(&lab.registry, true)).unwrap().rpc();
    // asked now, and not again for a second
    lab.m().send(Cmd::Refresh);
    std::thread::sleep(Duration::from_millis(150));
    web.mute.store(false, SeqCst);
    let end = Instant::now() + Duration::from_secs(10);
    let how = |id: &str| engine.call("aria2.tellStatus", vec![json!(id), json!(["status"])]);
    while how(&only(&s).id).is_ok_and(|st| text(&st, "status") != "complete") {
        assert!(Instant::now() < end, "it does not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(lab.manager.take());

    let lab = console(tmp.path(), port).unwrap();
    let s = lab.until(20, "done", done);
    assert!(whole(&only(&s).path, MB), "{:?}", only(&s));
    let files: Vec<_> = std::fs::read_dir(&lab.folder).unwrap().flatten().collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(web.sent.load(SeqCst) as usize, MB);
}

fn short(f: impl Fn(&mut Patience)) -> Patience {
    let s = Duration::from_millis;
    let mut p = Patience {
        steps: vec![s(300)],
        first: s(2500),
        after: s(4000),
        quiet: s(1500),
        link: s(2000),
        online: || true,
    };
    f(&mut p);
    p
}

/// Patience ends: soon for an address that never gave anything, later for one that was under way. A retry starts over.
#[test]
fn it_is_not_waited_for_ever_and_a_retry_goes_on_from_there() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console_with(tmp.path(), free_port(), true, short(|_| ())) else {
        return;
    };
    let nobody = free_port();
    lab.m()
        .send(ask(format!("http://127.0.0.1:{nobody}/never.bin"), "Never"));
    let s = lab.until(5, "it waits", |s| {
        s.records.len() == 1 && only(s).hold == "waiting for the server"
    });
    assert_eq!(only(&s).state, State::Waiting);
    let s = lab.until(15, "patience is over", |s| only(s).state == State::Failed);
    assert_eq!(only(&s).error, "the server could not be reached");
    assert_eq!(only(&s).hold, "");
    lab.m().send(Cmd::Remove(only(&s).id.clone()));
    lab.until(5, "gone", |s| s.records.is_empty());

    let web = Served::start(8 * MB, MB / 4);
    lab.m().send(ask(web.url("way.bin"), "Under way"));
    lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > MB as u64
    });
    web.stop();
    let s = lab.until(20, "patience is over", |s| only(s).state == State::Failed);
    let had = only(&s).done;
    assert!(had > MB as u64, "what it has is still told: {had}");
    web.back();
    let sent = web.sent.load(SeqCst) as usize;
    lab.m().send(Cmd::Retry(only(&s).id.clone()));
    let s = lab.until(40, "done", done);
    assert!(whole(&only(&s).path, 8 * MB));
    let more = web.sent.load(SeqCst) as usize - sent;
    assert!(more < 8 * MB - had as usize + MB, "{more} after {had}");
}

/// No way out of this computer: it says so, and the time does not count.
#[test]
fn without_a_network_it_waits_as_long_as_it_takes() {
    static NET: AtomicBool = AtomicBool::new(false);
    let tmp = tempfile::tempdir().unwrap();
    let patience = short(|p| p.online = || NET.load(SeqCst));
    let Some(lab) = console_with(tmp.path(), free_port(), true, patience) else {
        return;
    };
    let web = Served::start(2 * MB, 8 * MB);
    web.stop();
    lab.m().send(ask(web.url("net.bin"), "Net"));
    lab.until(5, "there", |s| !s.records.is_empty());
    let end = Instant::now() + Duration::from_secs(6);
    let mut said = false;
    while Instant::now() < end {
        if let Ok(s) = lab.rx.recv_timeout(Duration::from_millis(100)) {
            assert!(!only(&s).state.finished(), "{:?}", only(&s));
            said |= only(&s).hold == "waiting for the internet";
        }
    }
    assert!(said);
    NET.store(true, SeqCst);
    web.back();
    lab.until(10, "done", done);
}

fn mod_file(url: String, works: i64) -> Cmd {
    Cmd::Add(AddRequest {
        url,
        name: "A mod".into(),
        nexus: Some(dl::NexusFile {
            domain: "game".into(),
            mod_id: "7".into(),
            file_id: "70".into(),
            expires: now_s() as i64 + works,
        }),
        ..Default::default()
    })
}

/// The address runs out half way: the host is asked for a new one and it goes on in the same file. The address the
/// record is known by stays the first one.
#[test]
fn a_mod_goes_on_under_a_new_address() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console_with(
        tmp.path(),
        free_port(),
        true,
        short(|p| (p.link, p.after) = (p.link * 5, p.after * 4)),
    ) else {
        return;
    };
    let web = Served::start(8 * MB, MB / 4);
    let first = web.url("mod.bin?key=one");
    lab.m().send(mod_file(first.clone(), 14_000));
    lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > MB as u64
    });
    // the server lets nobody in under the old address, and every connection is cut
    *web.gate.lock().unwrap() = "key=two".into();
    web.refuse.store(403, SeqCst);
    web.stop();
    std::thread::sleep(Duration::from_millis(300));
    web.back();
    let s = lab.until(15, "a new address is wanted", |s| only(s).wants_link);
    let r = only(&s);
    assert_eq!(
        (r.state, r.hold.as_str()),
        (State::Waiting, "getting a new link")
    );
    let id = r.id.clone();
    // the site is busy for a moment
    lab.m().send(Cmd::NoLink {
        id: id.clone(),
        words: "busy".into(),
        later: true,
    });
    lab.until(5, "not wanted for a moment", |s| !only(s).wants_link);
    lab.until(5, "wanted again", |s| only(s).wants_link);
    let sent = web.sent.load(SeqCst) as usize;
    lab.m().send(Cmd::Link {
        id: id.clone(),
        url: web.url("mod.bin?key=two"),
        expires: now_s() as i64 + 14_000,
    });
    let s = lab.until(40, "done", done);
    assert_eq!(only(&s).id, id);
    assert_eq!(only(&s).url, first);
    assert!(whole(&only(&s).path, 8 * MB));
    assert!(
        web.sent.load(SeqCst) as usize - sent < 7 * MB + MB / 2,
        "not from the beginning"
    );
}

/// An address that was refused or ran out before the retry is not tried again; with no new one to be had it fails and
/// says why, and a new address alone gets it going again.
#[test]
fn a_mod_without_a_new_address_fails_until_there_is_one() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console_with(tmp.path(), free_port(), true, short(|p| p.link *= 5)) else {
        return;
    };
    let web = Served::start(MB, 8 * MB);
    lab.m().send(mod_file(web.url("mod.bin?key=old"), -5));
    let s = lab.until(5, "wanted at once", |s| {
        s.records.len() == 1 && only(s).wants_link
    });
    assert_eq!(web.sent.load(SeqCst), 0);
    let id = only(&s).id.clone();
    lab.m().send(Cmd::NoLink {
        id: id.clone(),
        words: "its link has expired".into(),
        later: false,
    });
    let s = lab.until(5, "failed", |s| only(s).state == State::Failed);
    assert_eq!(only(&s).error, "its link has expired");
    lab.m().send(Cmd::Link {
        id,
        url: web.url("mod.bin?key=new"),
        expires: now_s() as i64 + 14_000,
    });
    lab.until(10, "done", done);
    // a server that refuses every address is not asked for ever
    web.refuse.store(403, SeqCst);
    *web.gate.lock().unwrap() = "never".into();
    lab.m().send(mod_file(web.url("other.bin?key=1"), 14_000));
    let links = AtomicU32::new(0);
    let s = lab.until(20, "refused for good", |s| {
        let r = s.records.last().unwrap();
        if r.wants_link {
            links.fetch_add(1, SeqCst);
            lab.m().send(Cmd::Link {
                id: r.id.clone(),
                url: web.url("other.bin?key=2"),
                expires: now_s() as i64 + 14_000,
            });
        }
        r.name == "A mod" && r.state == State::Failed
    });
    assert_eq!(
        s.records.last().unwrap().error,
        "the server refused the download"
    );
    assert_eq!(links.load(SeqCst), 2);
}

/// Cancelled or paused while it waits for a server that is away: gone with its file, or still until it is resumed.
#[test]
fn one_that_waits_can_be_paused_and_cancelled() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(lab) = console_with(tmp.path(), port, true, short(|p| p.after *= 10)) else {
        return;
    };
    let web = Served::start(12 * MB, MB / 2);
    lab.m().send(ask(web.url("w.bin"), "Waits"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > MB as u64
    });
    let (id, path) = (only(&s).id.clone(), only(&s).path.clone());
    web.stop();
    lab.until(15, "it waits", |s| !only(s).hold.is_empty());
    // waiting costs nothing (an engine that is told to try for ever asks without any pause)
    let before = engine_time(&lab.registry);
    std::thread::sleep(Duration::from_secs(3));
    let took = engine_time(&lab.registry) - before;
    assert!(took < 30, "{took} hundredths of a second of the processor");
    for engine_dies in [false, true] {
        lab.m().send(Cmd::Pause(id.clone()));
        lab.until(5, "paused", |s| only(s).state == State::Paused);
        if engine_dies {
            kill_engine(&lab.registry);
        }
        std::thread::sleep(Duration::from_millis(1500));
        lab.m().send(Cmd::Refresh);
        while let Ok(s) = lab.rx.recv_timeout(Duration::from_millis(500)) {
            assert_eq!(only(&s).state, State::Paused, "{:?}", only(&s));
        }
        lab.m().send(Cmd::Resume(id.clone()));
        lab.until(15, "it waits again", |s| !only(s).hold.is_empty());
    }
    lab.m().send(Cmd::Cancel(id));
    lab.until(10, "gone", |s| s.records.is_empty());
    assert!(!Path::new(&path).exists());
    assert!(!left::is_begun(Path::new(&path)));
    web.back();
    std::thread::sleep(Duration::from_secs(2));
    assert!(!Path::new(&path).exists(), "it does not come back");
}

/// A trial run shows what is there and starts nothing.
#[test]
fn a_trial_run_leaves_what_is_unfinished_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let left = Record {
        id: "00000000000000aa".into(),
        name: "The user's".into(),
        state: State::Active,
        done: 5,
        total: 10,
        added_at: 1,
        ..Default::default()
    };
    let registry = tmp.path().join("state/downloads.json");
    let req = AddRequest {
        url: "http://127.0.0.1:1/x".into(),
        ..Default::default()
    };
    save(&registry, &[left.clone()], &[(left.id.clone(), req)]);
    let Some(lab) = console_with(tmp.path(), free_port(), false, short(|_| ())) else {
        return;
    };
    let s = lab.until(5, "waits", |s| only(s).state == State::Waiting);
    assert_eq!(only(&s).hold, "");
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(engine::probe(&lab.rpc), Probe::Gone);
    while let Ok(s) = lab.rx.try_recv() {
        assert_eq!(only(&s).state, State::Waiting);
    }
}

/// Varia's engine has other flags (its own unfinished files, a longer start), and closes with Varia: the console goes on
/// with one of its own.
#[test]
fn varia_closes_and_the_download_goes_on() {
    let Some(bin) = aria2c() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let more = [
        "--split=32",
        "--max-connection-per-server=16",
        "--disk-cache=128M",
    ];
    let _varia = open_engine(&bin, port, &tmp.path().join("varia"), &more);
    let rpc = Rpc::new(port);
    let lab = console(tmp.path(), port).unwrap();
    let web = Served::start(12 * MB, MB / 2);
    std::fs::create_dir_all(&lab.folder).unwrap();
    let old = lab.folder.join("v.bin");
    std::fs::write(&old, vec![7u8; MB]).unwrap();
    lab.m().send(ask(web.url("v.bin"), "V"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > MB as u64
    });
    assert!(s.engine.shared);
    let sent = web.sent.load(SeqCst) as usize;
    let _ = rpc.call("aria2.forceShutdown", vec![]);
    let s = lab.until(40, "done", |s| {
        assert_ne!(only(s).state, State::Failed, "{:?}", only(s));
        done(s)
    });
    assert!(s.engine.ours, "{:?}", s.engine);
    assert!(whole(&only(&s).path, 12 * MB));
    assert_eq!(std::fs::read(&old).unwrap(), vec![7u8; MB]);
    let more = web.sent.load(SeqCst) as usize - sent;
    assert!(
        more < 12 * MB,
        "not from the beginning: {more} after {sent}"
    );
}

/// One begun with the engine `first` and left half way, then a console with the engine `then`: how many bytes the second
/// one fetched.
fn from_one_to_the_other(first: &Path, then: &Path) -> usize {
    let (tmp, port) = (tempfile::tempdir().unwrap(), free_port());
    let on = |bin: &Path| console_of(bin.into(), tmp.path(), port, true, Patience::default());
    let mut lab = on(first);
    let web = Served::start(12 * MB, MB / 2);
    lab.m().send(ask(web.url("u.bin"), "U"));
    let s = lab.until(20, "half way", |s| {
        s.records.len() == 1 && only(s).done > 5 * MB as u64
    });
    lab.m().send(Cmd::Pause(only(&s).id.clone()));
    let s = lab.until(10, "paused", |s| only(s).state == State::Paused);
    let (id, path) = (only(&s).id.clone(), PathBuf::from(&only(&s).path));
    assert!(mark_of(first, &path).exists());
    drop(lab.manager.take());
    assert!(engines(&lab.registry).is_empty());

    let sent = web.sent.load(SeqCst) as usize;
    let lab = on(then);
    lab.until(5, "there", |s| s.records.len() == 1);
    lab.m().send(Cmd::Resume(id));
    let s = lab.until(40, "done", done);
    assert_eq!(PathBuf::from(&only(&s).path), path, "in its own place");
    assert!(whole(&path, 12 * MB));
    let names: Vec<_> = std::fs::read_dir(&lab.folder).unwrap().flatten().collect();
    assert_eq!(names.len(), 1, "{names:?}");
    web.sent.load(SeqCst) as usize - sent
}

/// Foyer gets another engine while a download is half way. From aria2 1.37 to aria2-next it goes on; the way back begins
/// it again, and never takes the file with its holes for a whole one.
#[test]
fn an_update_of_the_engine_keeps_what_is_there() {
    let (Some(old), Some(new)) = (old_aria2c(), aria2c().filter(|b| is_next(b))) else {
        eprintln!("SKIPPED: it takes an aria2c and an aria2-next");
        return;
    };
    let more = from_one_to_the_other(&old, &new);
    assert!(more < 8 * MB, "not from the beginning: {more}");
    let more = from_one_to_the_other(&new, &old);
    assert!(more >= 12 * MB, "{more}");
}

/// Varia was opened in the meantime: its engine knows nothing of what ours has, so ours goes on with it.
#[test]
fn what_ours_began_is_not_given_to_varia() {
    let Some(new) = aria2c().filter(|b| is_next(b)) else {
        return;
    };
    let (tmp, port) = (tempfile::tempdir().unwrap(), free_port());
    let mut lab = console(tmp.path(), port).unwrap();
    let web = Served::start(6 * MB, MB / 2);
    lab.m().send(ask(web.url("o.bin"), "O"));
    let s = lab.until(20, "half way", |s| {
        s.records.len() == 1 && only(s).done > 2 * MB as u64
    });
    lab.m().send(Cmd::Pause(only(&s).id.clone()));
    lab.until(10, "paused", |s| only(s).state == State::Paused);
    drop(lab.manager.take());
    let _varia = open_engine(&new, port, &tmp.path().join("varia"), &[]);
    let sent = web.sent.load(SeqCst) as usize;
    let lab = console(tmp.path(), port).unwrap();
    lab.until(5, "there", |s| s.records.len() == 1);
    lab.m().send(Cmd::Resume(only(&s).id.clone()));
    let s = lab.until(30, "done", done);
    assert!(s.engine.ours, "{:?}", s.engine);
    assert!(whole(&only(&s).path, 6 * MB));
    let more = web.sent.load(SeqCst) as usize - sent;
    assert!(more < 5 * MB, "not from the beginning: {more}");
}

#[test]
fn a_way_out_is_a_default_route_that_is_up() {
    use super::again::has_way_out as out;
    let head = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n";
    let lan = "eth0\t0000A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\n";
    let way = "eth0\t00000000\t0100A8C0\t0003\t0\t0\t100\t00000000\n";
    assert!(!out(&format!("{head}{lan}"), ""));
    assert!(out(&format!("{head}{lan}{way}"), ""));
    assert!(!out(&way.replace("0003", "0002"), ""));
    let zero = "0".repeat(32);
    let six = |dev: &str| {
        format!("{zero} 00 {zero} 00 {zero} 00000400 00000001 00000000 00000003 {dev}\n")
    };
    assert!(out("", &six("wlan0")));
    assert!(!out("", &six("lo")));
}

/// While ours was paused and no console ran, its two files were deleted and somebody else began a file of that name.
#[test]
fn a_strangers_unfinished_file_in_the_place_of_ours_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(mut lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(6 * MB, MB / 6);
    lab.m().send(ask(web.url("p.bin"), "Ours"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > 200_000
    });
    let (id, path) = (only(&s).id.clone(), PathBuf::from(&only(&s).path));
    lab.m().send(Cmd::Pause(id.clone()));
    lab.until(10, "paused", |s| only(s).state == State::Paused);
    drop(lab.manager.take());
    kill_engine(&lab.registry);
    std::thread::sleep(Duration::from_millis(300));
    let theirs = vec![7u8; 5 * MB];
    let mark = mark_of(&lab.bin, &path);
    assert!(mark.exists());
    let (bytes, mark) = match is_next(&lab.bin) {
        true => (mark, None),
        false => {
            let mut notes = std::fs::read(&mark).unwrap();
            notes[14..22].copy_from_slice(&(5 * MB as u64).to_be_bytes());
            std::fs::write(&mark, &notes).unwrap();
            (path, Some((mark, notes)))
        }
    };
    std::fs::write(&bytes, &theirs).unwrap();

    let lab = console(tmp.path(), port).unwrap();
    lab.until(5, "there", |s| s.records.len() == 1);
    lab.m().send(Cmd::Resume(id));
    let s = lab.until(30, "done", |s| only(s).state.finished());
    assert!(whole(&only(&s).path, 6 * MB), "{:?}", only(&s));
    assert!(std::fs::read(&bytes).is_ok_and(|b| b == theirs));
    if let Some((mark, notes)) = mark {
        assert!(std::fs::read(mark).is_ok_and(|b| b == notes));
    }
}

/// Taken out by hand (in Varia, say) from the engine that took over from a dead one.
#[test]
fn one_that_was_taken_out_of_the_engine_does_not_come_back() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(20 * MB, MB / 2);
    lab.m().send(ask(web.url("out.bin"), "Out"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > MB as u64
    });
    let (id, had) = (only(&s).id.clone(), only(&s).done);
    kill_engine(&lab.registry);
    lab.until(20, "moving again", |s| only(s).done > had + MB as u64);
    let _ = lab.engine().call("aria2.forceRemove", vec![json!(id)]);
    let end = Instant::now() + Duration::from_secs(3);
    while lab
        .engine()
        .call("aria2.removeDownloadResult", vec![json!(id)])
        .is_err()
    {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    lab.until(5, "over", |s| only(s).state == State::Failed);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        lab.engine()
            .call("aria2.tellStatus", vec![json!(id)])
            .is_err()
    );
}

/// The site's button was pressed for one the engine holds under the old address.
#[test]
fn a_new_address_reaches_one_that_is_paused_or_under_way() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console_with(tmp.path(), free_port(), true, short(|p| p.link *= 5)) else {
        return;
    };
    for paused in [true, false] {
        let web = Served::start(4 * MB, MB / 6);
        lab.m()
            .send(mod_file(web.url("pressed.bin?key=old"), 14_000));
        let s = lab.until(10, "moving", |s| {
            let r = s.records.last();
            r.is_some_and(|r| r.state == State::Active && r.done > 200_000)
        });
        let id = s.records.last().unwrap().id.clone();
        if paused {
            lab.m().send(Cmd::Pause(id.clone()));
            lab.until(5, "paused", |s| {
                s.records.last().unwrap().state == State::Paused
            });
        }
        // the old address is dead from now on
        *web.gate.lock().unwrap() = "new".into();
        web.refuse.store(403, SeqCst);
        lab.m().send(Cmd::Link {
            id: id.clone(),
            url: web.url("pressed.bin?key=new"),
            expires: now_s() as i64 + 14_000,
        });
        if paused {
            std::thread::sleep(Duration::from_millis(1500));
            while let Ok(s) = lab.rx.try_recv() {
                assert_eq!(
                    s.records.last().unwrap().state,
                    State::Paused,
                    "it stays paused"
                );
            }
            lab.m().send(Cmd::Resume(id));
        }
        let s = lab.until(20, "done", |s| {
            assert!(
                !s.records.last().unwrap().wants_link,
                "it has one that works"
            );
            s.records.last().unwrap().state.finished()
        });
        assert!(
            whole(&s.records.last().unwrap().path, 4 * MB),
            "{:?}",
            s.records.last().unwrap()
        );
    }
}

/// An engine that runs has one of the user's downloads, ended in trouble: a trial run neither tries it again nor
/// writes the list.
#[test]
fn a_trial_run_beside_an_engine_leaves_it_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(mut lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(20 * MB, MB / 4);
    lab.m().send(ask(web.url("theirs.bin"), "The user's"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > 200_000
    });
    let id = only(&s).id.clone();
    drop(lab.manager.take());
    // the engine goes on by itself; its next request is answered with a passing trouble
    let _ = lab.engine().call("aria2.forcePause", vec![json!(id)]);
    web.refuse.store(500, SeqCst);
    *web.gate.lock().unwrap() = "never".into();
    std::thread::sleep(Duration::from_millis(500));
    let _ = lab.engine().call("aria2.unpause", vec![json!(id)]);
    let status = |l: &Lab| {
        let st = l.engine().call("aria2.tellStatus", vec![json!(id)]);
        st.map(|s| text(&s, "status")).unwrap_or_default()
    };
    let end = Instant::now() + Duration::from_secs(30);
    while status(&lab) != "error" {
        assert!(Instant::now() < end, "{}", status(&lab));
        std::thread::sleep(Duration::from_millis(50));
    }
    let list = std::fs::read(&lab.registry).unwrap();
    let trial = console_with(tmp.path(), port, false, short(|_| ())).unwrap();
    std::thread::sleep(Duration::from_secs(3));
    while let Ok(s) = trial.rx.try_recv() {
        assert!(!only(&s).state.finished());
        assert_eq!(only(&s).hold, "");
    }
    assert_eq!(status(&lab), "error", "still what it was");
    assert_eq!(std::fs::read(&lab.registry).unwrap(), list);
}

/// The server said how long the file is and sent nothing yet: the empty file is this download's own too.
#[test]
fn one_without_a_byte_keeps_its_file() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(2 * MB, 8 * MB);
    web.mute.store(true, SeqCst);
    let begun = |s: &Snapshot| s.records.first().is_some_and(|r| r.total > 0);
    let files = || {
        let mut v: Vec<String> = (std::fs::read_dir(&lab.folder).unwrap().flatten())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    lab.m().send(ask(web.url("zero.bin"), "Zero"));
    lab.until(15, "begun", begun);
    for _ in 0..2 {
        kill_engine(&lab.registry);
        lab.until(10, "loose", |s| only(s).hold == "starting again");
        let end = Instant::now() + Duration::from_secs(15);
        while !lab
            .engine()
            .call("aria2.tellActive", vec![])
            .is_ok_and(|v| v[0]["totalLength"].as_str().is_some_and(|t| t != "0"))
        {
            assert!(Instant::now() < end, "the next engine has it");
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
    match is_next(&lab.bin) {
        true => assert_eq!(files(), ["zero.bin.part"]),
        false => assert_eq!(files(), ["zero.bin", "zero.bin.aria2"]),
    }
    let v = lab.engine().call("aria2.tellActive", vec![]).unwrap();
    lab.m().send(Cmd::Cancel(text(&v[0], "gid")));
    lab.until(10, "gone", |s| s.records.is_empty());
    assert_eq!(files(), [""; 0]);
}

/// The name is taken by a whole file, and the next one by somebody's unfinished one, which the engine would go on with.
#[test]
fn the_numbered_names_beside_it_are_left_alone_too() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console(tmp.path(), free_port()) else {
        return;
    };
    std::fs::create_dir_all(&lab.folder).unwrap();
    let mut notes = vec![0u8, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10, 0, 0];
    notes.extend((3 * MB as u64).to_be_bytes());
    notes.extend([0u8; 8]);
    let mine = [
        ("n.zip", vec![7u8; MB]),
        ("n.1.zip", vec![8u8; 3 * MB]),
        ("n.1.zip.aria2", notes),
    ];
    for (name, bytes) in &mine {
        std::fs::write(lab.folder.join(name), bytes).unwrap();
    }
    let web = Served::start(3 * MB, 8 * MB);
    lab.m().send(ask(web.url("n.zip"), "N"));
    let s = lab.until(15, "done", |s| !s.records.is_empty() && done(s));
    assert!(whole(&only(&s).path, 3 * MB), "{:?}", only(&s));
    for (name, bytes) in &mine {
        assert!(std::fs::read(lab.folder.join(name)).is_ok_and(|b| b == *bytes));
    }
}

#[test]
fn a_list_that_cannot_be_read_is_kept_aside() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("downloads.json");
    for broken in [
        &b"{\"records\": [{\"id\": \"x\", "[..],
        b"{\"records\": \xff\xfe",
    ] {
        std::fs::write(&p, broken).unwrap();
        assert!(load(&p).0.is_empty());
        save(&p, &[], &[]);
        let kept = std::fs::read(tmp.path().join("downloads.json.broken")).unwrap();
        assert_eq!(kept, broken);
    }
}

/// "Pause" comes in just when a new try failed and the console does not know it yet.
#[test]
fn a_pause_is_never_lost_between_two_tries() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console_with(tmp.path(), free_port(), true, short(|p| p.first *= 20)) else {
        return;
    };
    lab.m()
        .send(ask("http://127.0.0.1:1/never.bin".into(), "Never"));
    let s = lab.until(5, "it waits", |s| {
        s.records.len() == 1 && !only(s).hold.is_empty()
    });
    let id = only(&s).id.clone();
    for k in 0..12u64 {
        std::thread::sleep(Duration::from_millis(400 + 90 * k));
        while lab.rx.try_recv().is_ok() {}
        let (stop, go) = match k % 2 {
            0 => (Cmd::Pause(id.clone()), Cmd::Resume(id.clone())),
            _ => (Cmd::PauseAll, Cmd::ResumeAll),
        };
        lab.m().send(stop);
        lab.until(2, "paused", |s| only(s).state == State::Paused);
        lab.m().send(go);
        // (aria2-next asks a few times itself before it says so)
        lab.until(2, "on again", |s| only(s).state != State::Paused);
    }
}

/// Without a length there is nothing to go on from: it is begun again in the same file, and a file somebody else put
/// there is not touched when it is cancelled.
#[test]
fn a_server_that_says_no_length_is_begun_again_in_the_same_file() {
    let tmp = tempfile::tempdir().unwrap();
    let Some(lab) = console(tmp.path(), free_port()) else {
        return;
    };
    let web = Served::start(3 * MB, MB);
    web.vague.store(true, SeqCst);
    lab.m().send(ask(web.url("vague.bin"), "Vague"));
    let moving = |s: &Snapshot| s.records.last().is_some_and(|r| r.done > 500_000);
    lab.until(15, "moving", moving);
    web.stop();
    lab.until(20, "it waits", |s| !only(s).hold.is_empty());
    web.back();
    let s = lab.until(40, "done", done);
    assert!(whole(&only(&s).path, 3 * MB), "{:?}", only(&s));
    let names: Vec<_> = std::fs::read_dir(&lab.folder).unwrap().flatten().collect();
    assert_eq!(names.len(), 1, "{names:?}");

    lab.m().send(Cmd::Remove(only(&s).id.clone()));
    lab.m().send(ask(web.url("other.bin"), "Other"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).name == "Other" && only(s).done > 500_000
    });
    let (id, path) = (only(&s).id.clone(), only(&s).path.clone());
    web.stop();
    lab.until(20, "it waits", |s| !only(s).hold.is_empty());
    lab.m().send(Cmd::Pause(id.clone()));
    lab.until(5, "paused", |s| only(s).state == State::Paused);
    std::fs::write(&path, vec![7u8; 3 * MB]).unwrap();
    lab.m().send(Cmd::Cancel(id));
    lab.until(5, "gone", |s| s.records.is_empty());
    assert!(std::fs::read(&path).is_ok_and(|b| b == vec![7u8; 3 * MB]));
}

/// A trial run may take the user's download off its own list only.
#[test]
fn a_trial_run_deletes_nothing_of_the_users() {
    let tmp = tempfile::tempdir().unwrap();
    let port = free_port();
    let Some(mut lab) = console(tmp.path(), port) else {
        return;
    };
    let web = Served::start(6 * MB, MB / 6);
    lab.m().send(ask(web.url("u.bin"), "The user's"));
    let s = lab.until(15, "moving", |s| {
        s.records.len() == 1 && only(s).done > 200_000
    });
    let (id, path) = (only(&s).id.clone(), only(&s).path.clone());
    drop(lab.manager.take());
    kill_engine(&lab.registry);
    let trial = console_with(tmp.path(), port, false, short(|_| ())).unwrap();
    trial.m().send(Cmd::Cancel(id.clone()));
    trial.until(5, "off its list", |s| s.records.is_empty());
    assert!(left::bytes_of(Path::new(&path)).exists());
    assert!(mark_of(&lab.bin, Path::new(&path)).exists());
    assert_eq!(load(&lab.registry).0[0].id, id);
}
