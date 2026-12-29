use super::*;
use std::process::{Child, Command};

#[test]
fn a_reused_pid_is_no_root() {
    let me = std::process::id();
    let st = procinfo::read_stat(Path::new("/proc"), me).unwrap().start;
    let p = Path::new("/proc");
    assert_eq!(same_roots(p, &[(me, st)]), vec![me]);
    assert_eq!(same_roots(p, &[(me, st + 1)]), Vec::<u32>::new());
    assert_eq!(same_roots(p, &[(me, 0)]), vec![me]);
}

fn state(pid: u32) -> char {
    procinfo::read_stat(Path::new("/proc"), pid).map_or('?', |s| s.state)
}

fn wait_state(pid: u32, want: char) -> bool {
    for _ in 0..100 {
        if state(pid) == want {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// `sh -c 'sleep 60 & sleep 60 & wait'`: a parent with two children, all ours.
fn tree() -> Child {
    Command::new("sh")
        .args(["-c", "sleep 60 & sleep 60 & wait"])
        .spawn()
        .unwrap()
}

fn kids(parent: u32) -> Vec<u32> {
    for _ in 0..100 {
        let k: Vec<u32> = procinfo::pids(Path::new("/proc"))
            .into_iter()
            .filter(|p| {
                procinfo::read_stat(Path::new("/proc"), *p).is_some_and(|s| s.ppid == parent)
            })
            .collect();
        if k.len() >= 2 {
            return k;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Vec::new()
}

fn end(mut c: Child) {
    let kids = kids_now(c.id());
    let _ = c.kill();
    let _ = c.wait();
    for k in kids {
        let _ = kill(Pid::from_raw(k as i32), Signal::SIGKILL);
    }
}

fn kids_now(parent: u32) -> Vec<u32> {
    procinfo::pids(Path::new("/proc"))
        .into_iter()
        .filter(|p| procinfo::read_stat(Path::new("/proc"), *p).is_some_and(|s| s.ppid == parent))
        .collect()
}

#[test]
fn the_modes_have_names_and_unknown_is_pause() {
    for m in [Mode::Pause, Mode::Mute, Mode::Keep] {
        assert_eq!(Mode::parse(m.name()), m);
    }
    assert_eq!(Mode::parse(""), Mode::Pause);
    assert_eq!(Mode::parse("Mute"), Mode::Mute);
    assert_eq!(Mode::parse("nonsense"), Mode::Pause);
}

#[test]
fn a_game_is_halted_only_after_it_was_in_front() {
    let t0 = Instant::now();
    let at = |s: f64| t0 + Duration::from_secs_f64(s);
    let mut g = Gate::default();
    // the console is focused while the launch is on its way: not halted
    assert!(!g.update(Some("a"), true, at(0.0)));
    assert!(!g.update(Some("a"), true, at(1.0)));
    // the game came to the front and was played
    assert!(!g.update(Some("a"), false, at(2.0)));
    // the overlay or the console now
    assert!(g.update(Some("a"), true, at(60.0)));
    assert!(g.update(Some("a"), true, at(61.0)));
    // back to the game
    assert!(!g.update(Some("a"), false, at(62.0)));
    // the game ended
    assert!(!g.update(None, true, at(70.0)));
    // another game starts: it has to be in front first
    assert!(!g.update(Some("b"), true, at(71.0)));
    assert!(!g.update(Some("b"), false, at(72.0)));
    assert!(g.update(Some("b"), true, at(80.0)));
    // a different game takes its place while away: not halted before it was in front
    assert!(!g.update(Some("c"), true, at(81.0)));
}

#[test]
fn a_blink_of_the_focus_is_not_the_game_in_front() {
    let t0 = Instant::now();
    let at = |s: f64| t0 + Duration::from_secs_f64(s);
    let mut g = Gate::default();
    // the launch (the journal of 2026-12-09: away and back within 0.9 ms)
    assert!(!g.update(Some("a"), true, at(0.0)));
    assert!(!g.update(Some("a"), false, at(3.0)));
    assert!(!g.update(Some("a"), true, at(3.0009)));
    // a second away of a second: still not in front
    assert!(!g.update(Some("a"), false, at(4.0)));
    assert!(!g.update(Some("a"), true, at(5.0)));
    assert!(!g.update(Some("a"), true, at(30.0)));
    // the game held the front for MIN_FRONT: from now on leaving it halts it
    assert!(!g.update(Some("a"), false, at(31.0)));
    assert!(!g.update(Some("a"), false, at(32.0)));
    assert!(g.update(Some("a"), true, at(31.0) + MIN_FRONT));
    // and it stays so after a short visit to the game
    assert!(!g.update(Some("a"), false, at(40.0)));
    assert!(g.update(Some("a"), true, at(40.1)));
}

#[test]
fn a_deliberate_leave_halts_at_once() {
    let t0 = Instant::now();
    let at = |s: f64| t0 + Duration::from_secs_f64(s);
    let mut g = Gate::default();
    assert!(!g.update(Some("a"), true, at(0.0)));
    // the guide opens over the game a moment after the focus left the console
    assert!(!g.update(Some("a"), false, at(1.0)));
    g.front(Some("a"), at(1.2));
    assert!(g.update(Some("a"), true, at(1.2)));
    // no game: nothing is halted
    let mut n = Gate::default();
    n.front(None, at(0.0));
    assert!(!n.update(None, true, at(0.1)));
    // a front of another game does not carry over to the next one
    g.front(Some("b"), at(2.0));
    assert!(!g.update(Some("c"), true, at(2.1)));
    // the time in front of one game does not count for the next
    let mut h = Gate::default();
    assert!(!h.update(Some("a"), false, at(0.0)));
    assert!(!h.update(Some("b"), false, at(10.0)));
    assert!(!h.update(Some("b"), true, at(11.0)));
}

#[test]
fn the_anti_cheats_are_known_by_their_command_line() {
    assert!(is_anti_cheat("Z:\\game\\EasyAntiCheat_EOS.exe --x"));
    assert!(is_anti_cheat("/x/start_protected_game.exe"));
    assert!(is_anti_cheat("BEService.exe"));
    assert!(is_anti_cheat("C:\\Windows\\system32\\drivers\\VGK.sys"));
    assert!(is_anti_cheat("mhyprot2"));
    assert!(!is_anti_cheat("/usr/bin/sleep 60"));
    assert_eq!(effective(Mode::Pause, true), Mode::Mute);
    assert_eq!(effective(Mode::Pause, false), Mode::Pause);
    assert_eq!(effective(Mode::Mute, true), Mode::Mute);
    assert_eq!(effective(Mode::Keep, true), Mode::Keep);
}

const CLIENTS: &str = r#"[
  {"index":57,"driver":"protocol-native.c","properties":{"application.process.id":"4242","application.name":"game"}},
  {"index":58,"driver":"protocol-native.c","properties":{"application.process.id":"999"}},
  {"index":59,"driver":"protocol-native.c","properties":{}}
]"#;
const INPUTS: &str = r#"[
  {"index":10,"client":"57","mute":false,"properties":{}},
  {"index":11,"client":"58","mute":false,"properties":{}},
  {"index":12,"client":"57","mute":true,"properties":{}},
  {"index":13,"client":"n/a","mute":false,"properties":{"application.process.id":"4243"}},
  {"index":14,"client":59,"mute":false}
]"#;

#[test]
fn the_streams_of_the_game_come_from_its_clients() {
    let s = parse_streams(CLIENTS, INPUTS, &[4242, 4243]);
    assert_eq!(
        s.iter().map(|s| (s.index, s.muted)).collect::<Vec<_>>(),
        vec![(10, false), (12, true), (13, false)]
    );
    assert!(parse_streams(CLIENTS, INPUTS, &[1]).is_empty());
    assert!(parse_streams("not json", INPUTS, &[4242]).is_empty());
    assert!(parse_streams(CLIENTS, "{}", &[4242]).is_empty());
}

#[test]
fn who_sets_the_volume_of_a_stream() {
    // a client of the Pulse side leaves it to the sound server, a native one does it itself
    let inputs = r#"[
      {"index":10,"client":"57","properties":{"client.api":"pipewire-pulse"}},
      {"index":11,"client":"57","properties":{"node.name":"game"}}
    ]"#;
    let s = parse_streams(CLIENTS, inputs, &[4242]);
    assert_eq!(
        s.iter().map(|s| s.native).collect::<Vec<_>>(),
        [None, Some(4242)]
    );
}

#[test]
fn the_record_round_trips_and_bad_lines_are_ignored() {
    let d = tempfile::tempdir().unwrap();
    let f = [Target { pid: 5, start: 77 }, Target { pid: 6, start: 88 }];
    write_record(d.path(), &f, &[3, 4], &[]);
    let (a, b) = read_record(d.path());
    assert_eq!(a, f);
    assert_eq!(b, vec![3, 4]);
    std::fs::write(record_path(d.path()), "S x y\nM\nQ 1\nS 1 2\n").unwrap();
    assert_eq!(read_record(d.path()).0, vec![Target { pid: 1, start: 2 }]);
    write_record(d.path(), &[], &[], &[]);
    assert!(!record_path(d.path()).exists());
}

#[test]
fn the_targets_are_the_tree_below_the_roots_without_the_console() {
    let c = tree();
    let k = kids(c.id());
    assert!(k.len() >= 2);
    let me = std::process::id();
    let t = halt_targets(Path::new("/proc"), &[c.id()], me);
    let pids: Vec<u32> = t.iter().map(|t| t.pid).collect();
    assert!(pids.contains(&c.id()));
    for p in &k {
        assert!(pids.contains(p));
    }
    // the test process itself is never one, even when it is named a root
    let own = halt_targets(Path::new("/proc"), &[me], me);
    assert!(own.is_empty());
    // pid 1 and nothing at all
    assert!(halt_targets(Path::new("/proc"), &[1, 0], me).is_empty());
    assert!(halt_targets(Path::new("/proc"), &[], me).is_empty());
    end(c);
}

#[test]
fn helpers_are_skipped_but_their_children_are_not() {
    assert!(helper("reaper"));
    assert!(helper("lutris-wrapper"));
    assert!(helper("steamwebhelper"));
    assert!(helper("srt-logger"));
    assert!(helper("pressure-vessel"));
    assert!(helper("pv-adverb"));
    assert!(!helper("sleep"));
    assert!(!helper("Game.exe"));
    // a fake tree: reaper (root) -> adverb -> game
    let d = tempfile::tempdir().unwrap();
    let me = std::process::id();
    let uid = nix::unistd::getuid().as_raw();
    let _ = uid;
    let mk = |pid: u32, comm: &str, ppid: u32| {
        let p = d.path().join(pid.to_string());
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(
            p.join("stat"),
            format!("{pid} ({comm}) S {ppid} 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 {pid}00 0 0\n"),
        )
        .unwrap();
    };
    mk(800_001, "reaper", 1);
    mk(800_002, "pv-adverb", 800_001);
    mk(800_003, "Game.exe", 800_002);
    let t = halt_targets(d.path(), &[800_001], me);
    assert_eq!(
        t,
        vec![Target {
            pid: 800_003,
            start: 80_000_300
        }]
    );
}

#[test]
fn pause_stops_the_tree_and_resume_lets_it_go() {
    let c = tree();
    let k = kids(c.id());
    let d = tempfile::tempdir().unwrap();
    let h = Halter::start(d.path().into(), "/proc".into(), std::process::id(), false).unwrap();
    h.halt(vec![c.id()], Mode::Pause);
    assert!(wait_state(c.id(), 'T'));
    for p in &k {
        assert!(wait_state(*p, 'T'));
    }
    // the record names them
    let (rec, _) = read_record(d.path());
    assert!(rec.iter().any(|t| t.pid == c.id()));
    h.resume();
    assert!(wait_state(c.id(), 'S'));
    for p in &k {
        assert!(wait_state(*p, 'S'));
    }
    assert!(!record_path(d.path()).exists());
    h.quit(Duration::from_secs(2));
    end(c);
}

#[test]
fn the_word_that_the_game_is_back_comes_after_it_goes_on() {
    let c = tree();
    kids(c.id());
    let d = tempfile::tempdir().unwrap();
    let h = Halter::start(d.path().into(), "/proc".into(), std::process::id(), false).unwrap();
    let ask = |h: &Halter, pid: u32| {
        let (tx, rx) = std::sync::mpsc::channel();
        h.resume_then(no_witness(), move |_| {
            let _ = tx.send(state(pid));
        });
        rx.recv_timeout(Duration::from_secs(2)).unwrap()
    };
    // nothing is halted: the word comes all the same
    ask(&h, c.id());
    h.halt(vec![c.id()], Mode::Pause);
    assert!(wait_state(c.id(), 'T'));
    assert_ne!(ask(&h, c.id()), 'T');
    h.quit(Duration::from_secs(2));
    end(c);
}

#[test]
fn mute_mode_and_keep_do_not_stop_anything() {
    for mode in [Mode::Mute, Mode::Keep] {
        let c = tree();
        kids(c.id());
        let d = tempfile::tempdir().unwrap();
        let h = Halter::start(d.path().into(), "/proc".into(), std::process::id(), false).unwrap();
        h.halt(vec![c.id()], mode);
        h.quit(Duration::from_secs(2));
        assert_eq!(state(c.id()), 'S', "{mode:?}");
        end(c);
    }
}

/// Notes in which state the game was when it was told.
struct Eyes {
    pids: Vec<u32>,
    seen: std::sync::mpsc::Sender<(&'static str, String)>,
}

impl Eyes {
    fn states(&self) -> String {
        self.pids.iter().map(|p| state(*p)).collect()
    }
}

impl Witness for Eyes {
    fn settle(&self) {
        // the stop is asked for, a process needs a moment to take it
        for p in &self.pids {
            wait_state(*p, 'T');
        }
        let _ = self.seen.send(("settle", self.states()));
    }
    fn join(&self) {
        let _ = self.seen.send(("join", self.states()));
    }
}

#[test]
fn what_records_the_game_is_told_after_the_stop_and_before_the_go() {
    let c = tree();
    let mut pids = kids(c.id());
    pids.insert(0, c.id());
    let d = tempfile::tempdir().unwrap();
    let h = Halter::start(d.path().into(), "/proc".into(), std::process::id(), false).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let eyes = || {
        Box::new(Eyes {
            pids: pids.clone(),
            seen: tx.clone(),
        })
    };
    let done = |word: &'static str| {
        let tx = tx.clone();
        move |m: Mode| {
            let _ = tx.send((word, m.name().to_string()));
        }
    };
    let next = || rx.recv_timeout(Duration::from_secs(3)).unwrap();
    for _ in 0..2 {
        h.halt_then(vec![c.id()], Mode::Pause, eyes(), done("halted"));
        assert_eq!(next(), ("settle", "TTT".into()));
        assert_eq!(next(), ("halted", "pause".into()));
        h.resume_then(eyes(), done("goes on"));
        assert_eq!(next(), ("join", "TTT".into()), "it still stands still");
        assert_eq!(next(), ("goes on", "pause".into()));
        for p in &pids {
            assert!(wait_state(*p, 'S'));
        }
    }
    // nothing is halted: nobody is told, the word comes all the same
    h.resume_then(eyes(), done("goes on"));
    assert_eq!(next(), ("goes on", "keep".into()));
    // muted or left alone, the game runs on: that is no pause for what records it
    for mode in [Mode::Mute, Mode::Keep] {
        h.halt_then(vec![c.id()], mode, eyes(), done("halted"));
        assert_eq!(next(), ("halted", mode.name().into()));
        h.resume_then(eyes(), done("goes on"));
        assert_eq!(next(), ("goes on", mode.name().into()));
    }
    h.quit(Duration::from_secs(2));
    assert!(rx.try_recv().is_err());
    end(c);
}

#[test]
fn a_game_that_is_stopped_again_with_another_process_never_moves_in_between() {
    let (a, b) = (tree(), tree());
    let (ka, kb) = (kids(a.id()), kids(b.id()));
    let d = tempfile::tempdir().unwrap();
    let h = Halter::start(d.path().into(), "/proc".into(), std::process::id(), false).unwrap();
    // how often a process was put on a processor: a stopped one is not
    let turns = |p: u32| -> u64 {
        std::fs::read_to_string(format!("/proc/{p}/status"))
            .unwrap()
            .lines()
            .filter(|l| l.contains("ctxt_switches"))
            .map(|l| l.split_whitespace().last().unwrap().parse::<u64>().unwrap())
            .sum()
    };
    let wait = |roots: Vec<u32>| {
        let (tx, rx) = std::sync::mpsc::channel();
        h.halt_then(roots, Mode::Pause, no_witness(), move |_| {
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
    };
    wait(vec![a.id()]);
    for p in ka.iter().chain([&a.id()]) {
        assert!(wait_state(*p, 'T'));
    }
    let before = turns(a.id());
    // the second window opened: both, and the first is not let go for a moment
    wait(vec![a.id(), b.id()]);
    for p in kb.iter().chain([&b.id()]) {
        assert!(wait_state(*p, 'T'));
    }
    assert_eq!(turns(a.id()), before);
    // the first is not part of it any more: it goes on, the second stays
    wait(vec![b.id()]);
    for p in ka.iter().chain([&a.id()]) {
        assert!(wait_state(*p, 'S'));
    }
    assert_eq!(state(b.id()), 'T');
    h.quit(Duration::from_secs(2));
    for p in kb.iter().chain([&b.id()]) {
        assert!(wait_state(*p, 'S'));
    }
    end(a);
    end(b);
}

#[test]
fn quit_lets_a_stopped_game_go() {
    let c = tree();
    kids(c.id());
    let d = tempfile::tempdir().unwrap();
    let h = Halter::start(d.path().into(), "/proc".into(), std::process::id(), false).unwrap();
    h.halt(vec![c.id()], Mode::Pause);
    assert!(wait_state(c.id(), 'T'));
    h.quit(Duration::from_secs(2));
    assert!(wait_state(c.id(), 'S'));
    end(c);
}

/// Something that records the game and does not answer.
struct Hangs(std::sync::mpsc::Sender<&'static str>);

impl Witness for Hangs {
    fn settle(&self) {
        let _ = self.0.send("settle");
        std::thread::sleep(Duration::from_millis(400));
    }
    fn join(&self) {
        let _ = self.0.send("join");
        std::thread::sleep(Duration::from_millis(400));
    }
}

#[test]
fn quit_waits_for_a_recorder_that_hangs_only_once() {
    let c = tree();
    kids(c.id());
    let d = tempfile::tempdir().unwrap();
    let h = Halter::start(d.path().into(), "/proc".into(), std::process::id(), false).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let slow = || Box::new(Hangs(tx.clone()));
    // the overlay opened, closed and opened again, and the console ends while the first of it is still on its way
    h.halt_then(vec![c.id()], Mode::Pause, slow(), |_| ());
    h.resume_then(slow(), |_| ());
    h.halt_then(vec![c.id()], Mode::Pause, slow(), |_| ());
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)), Ok("settle"));
    let t = Instant::now();
    h.quit(Duration::from_secs(5));
    let took = t.elapsed();
    assert!(took < Duration::from_millis(700), "{took:?}");
    assert!(rx.try_recv().is_err(), "nobody else was asked");
    assert!(wait_state(c.id(), 'S'));
    assert!(!record_path(d.path()).exists());
    end(c);
}

#[test]
fn recover_continues_what_a_crash_left_and_skips_a_reused_pid() {
    let c = tree();
    kids(c.id());
    let d = tempfile::tempdir().unwrap();
    let me = std::process::id();
    let mut t = halt_targets(Path::new("/proc"), &[c.id()], me);
    for x in &t {
        let _ = kill(Pid::from_raw(x.pid as i32), Signal::SIGSTOP);
    }
    assert!(t.iter().all(|x| wait_state(x.pid, 'T')));
    // one entry with a start time that is not the process's: it is left alone
    let wrong = t.iter().position(|x| x.pid != c.id()).unwrap();
    t[wrong].start += 1;
    let left = t[wrong].pid;
    write_record(d.path(), &t, &[], &[]);
    recover(d.path(), Path::new("/proc"), false);
    assert!(wait_state(c.id(), 'S'));
    assert_eq!(state(left), 'T');
    assert!(!record_path(d.path()).exists());
    let _ = kill(Pid::from_raw(left as i32), Signal::SIGCONT);
    end(c);
}

#[test]
fn a_stopped_game_is_stopped_for_good_by_stop_group() {
    // the console's own stop sends SIGCONT first; here only that the order is in the source
    let src = include_str!("stop.rs");
    let at = src.find("fn kill_all").unwrap();
    let body = &src[at..];
    assert!(body.find("Signal::SIGCONT").unwrap() < body.find("Signal::SIGKILL").unwrap());
}

#[test]
fn a_stream_brings_the_node_that_takes_the_soft_mute() {
    let inputs = r#"[{"index":60,"client":"57","mute":true,"properties":{"object.id":"47"}}]"#;
    let s = parse_streams(CLIENTS, inputs, &[4242]);
    assert_eq!(s[0].node, Some(47));
    assert_eq!(all_inputs(inputs), vec![(60, 47, true)]);
}

#[test]
fn soft_muted_streams_and_an_older_runs_muted_ones_are_told_apart() {
    let d = tempfile::tempdir().unwrap();
    write_record(d.path(), &[], &[7], &[6]);
    assert_eq!(
        std::fs::read_to_string(record_path(d.path())).unwrap(),
        "Q 7\nU 6\n"
    );
    assert!(read_tagged(d.path(), "M ").is_empty());
    std::fs::write(record_path(d.path()), "M 8\nQ 9\nU 10\n").unwrap();
    assert_eq!(read_record(d.path()).1, vec![9]);
    assert_eq!(read_tagged(d.path(), "M "), vec![8]);
    assert_eq!(read_tagged(d.path(), "U "), vec![10]);
}

/// The peak of the private null sink's monitor over a moment.
fn peak() -> u16 {
    use std::io::Read;
    let mut c = Command::new("parec")
        .args([
            "--device=private-null.monitor",
            "--raw",
            "--format=s16le",
            "--latency-msec=20",
        ])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let mut out = c.stdout.take().unwrap();
    let mut skip = vec![0u8; 19200];
    let mut b = vec![0u8; 76800];
    out.read_exact(&mut skip).unwrap();
    out.read_exact(&mut b).unwrap();
    end(c);
    b.as_chunks::<2>()
        .0
        .iter()
        .map(|x| i16::from_le_bytes(*x).unsigned_abs())
        .max()
        .unwrap()
}

fn stream_of(pid: u32) -> Stream {
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(s) = streams_of(&[pid]).and_then(|v| v.first().copied()) {
            std::thread::sleep(Duration::from_millis(500));
            return s;
        }
    }
    panic!("no stream");
}

/// Against a private sound server only (`PULSE_SERVER` and `PIPEWIRE_RUNTIME_DIR` point at it, its
/// sink is `private-null`): it plays a tone.
#[test]
#[ignore = "needs a private PipeWire: LCO_PRIVATE_AUDIO=1"]
fn a_game_quit_while_muted_is_not_muted_the_next_time() {
    assert_eq!(std::env::var("LCO_PRIVATE_AUDIO").as_deref(), Ok("1"));
    let play = || {
        Command::new("pacat")
            .args([
                "--playback",
                "--client-name=halt test",
                "--raw",
                "--format=s16le",
            ])
            .arg(std::env::var("LCO_TONE").unwrap())
            .spawn()
            .unwrap()
    };
    let d = tempfile::tempdir().unwrap();
    let me = std::process::id();
    for mode in [Mode::Mute, Mode::Pause] {
        let h = Halter::start(d.path().into(), "/proc".into(), me, true).unwrap();
        // muted and resumed: audible again, at the user's volume
        let c = play();
        let s = stream_of(c.id());
        let _ = pactl(&["set-sink-input-volume", &s.index.to_string(), "50%"]);
        std::thread::sleep(Duration::from_millis(300));
        let loud = peak();
        assert!(loud > 500, "{loud}");
        h.halt(vec![c.id()], mode);
        std::thread::sleep(Duration::from_secs(1));
        // a stopped game is not muted: it falls silent when its own buffer has run out
        if mode == Mode::Mute {
            assert_eq!(peak(), 0);
            // a new volume ends a soft mute: whoever set it says so, or the next look finds it
            let index = s.index.to_string();
            let set = |v: &str| pactl(&["set-sink-input-volume", &index, v]).unwrap();
            set("60%");
            keep_muted(d.path());
            assert_eq!(peak(), 0);
            set("50%");
            std::thread::sleep(RECHECK + Duration::from_millis(500));
            assert_eq!(peak(), 0);
            // writing the value it has ends it too, with nothing to see
            for (what, v) in [("volume", "50%"), ("mute", "0")] {
                let _ = pactl(&[&format!("set-sink-input-{what}"), &index, v]);
                std::thread::sleep(RECHECK + Duration::from_millis(500));
                assert_eq!(peak(), 0, "{what}");
            }
            // so does the user's mute taken off again
            for on in ["1", "0"] {
                let _ = pactl(&["set-sink-input-mute", &index, on]);
                std::thread::sleep(RECHECK + Duration::from_millis(500));
                assert_eq!(peak(), 0);
            }
        }
        h.resume();
        std::thread::sleep(Duration::from_secs(1));
        assert!(peak().abs_diff(loud) < 20, "{mode:?}");
        // a run that ended while it was unmuting: the next one finishes it
        soft_mute(s.node.unwrap(), true);
        write_record(d.path(), &[], &[], &[s.index]);
        keep_muted(d.path());
        recover(d.path(), Path::new("/proc"), true);
        std::thread::sleep(Duration::from_secs(1));
        assert!(peak().abs_diff(loud) < 20, "{mode:?}");
        // quit while halted: the next start is audible
        h.halt(vec![c.id()], mode);
        std::thread::sleep(Duration::from_secs(1));
        end(c);
        h.resume();
        std::thread::sleep(Duration::from_secs(3));
        let c = play();
        assert!(!stream_of(c.id()).muted, "{mode:?}");
        assert!(peak() > 500, "{mode:?}");
        // the user's own mute is left as it is
        let s = stream_of(c.id());
        let _ = pactl(&["set-sink-input-mute", &s.index.to_string(), "1"]);
        h.halt(vec![c.id()], mode);
        std::thread::sleep(Duration::from_secs(1));
        h.resume();
        std::thread::sleep(Duration::from_secs(1));
        assert!(stream_of(c.id()).muted && peak() == 0, "{mode:?}");
        let _ = pactl(&["set-sink-input-mute", &s.index.to_string(), "0"]);
        std::thread::sleep(Duration::from_secs(3));
        end(c);
        h.quit(Duration::from_secs(2));
    }
}
