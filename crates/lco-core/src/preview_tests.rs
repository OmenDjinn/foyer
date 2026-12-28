use super::*;

#[test]
fn event_lines() {
    assert_eq!(parse_event("frame 2"), Some(Event::Frame(2)));
    assert_eq!(parse_event("frame 3"), None); // no such slot
    assert_eq!(parse_event("frame x"), None);
    assert_eq!(
        parse_event("time 12.50 30.00"),
        Some(Event::Time {
            pos: 12.5,
            dur: 30.0
        })
    );
    assert_eq!(
        parse_event("time -1 3"),
        Some(Event::Time { pos: 0.0, dur: 3.0 })
    );
    assert_eq!(parse_event("time nan 3"), None);
    assert_eq!(parse_event("time 1"), None);
    assert_eq!(
        parse_event("state playing"),
        Some(Event::State(State::Playing))
    );
    assert_eq!(
        parse_event("state paused\n"),
        Some(Event::State(State::Paused))
    );
    assert_eq!(parse_event("state ended"), Some(Event::Ended));
    assert_eq!(
        parse_event("state failed no libmpv"),
        Some(Event::Failed("no libmpv".into()))
    );
    assert_eq!(
        parse_event("state failed"),
        Some(Event::Failed(String::new()))
    );
    assert_eq!(parse_event("state dancing"), None);
    assert_eq!(parse_event("hello"), None);
    assert_eq!(parse_event(""), None);
}

#[test]
fn lines_arrive_in_pieces() {
    let mut b = LineBuf::default();
    assert!(b.push(b"fra").is_empty());
    assert_eq!(b.push(b"me 1\ntime 1 2\nst"), ["frame 1", "time 1 2"]);
    assert_eq!(b.push(b"ate ended\r\n"), ["state ended"]);
    // a line that never ends does not grow without bound
    assert!(b.push(&vec![b'x'; 70_000]).is_empty());
    assert!(b.0.is_empty());
}

#[test]
fn stride_is_a_whole_number_of_pages() {
    assert_eq!(slot_stride(640, 360), 921_600);
    assert_eq!(slot_stride(16, 16) % 4096, 0);
    assert!(slot_stride(17, 17) >= 17 * 17 * 4);
    // the same formula as the helper's
    for (w, h) in [(640, 360), (960, 540), (17, 33)] {
        assert_eq!(slot_stride(w, h), lco_fpv_stride(w, h));
    }
}

fn lco_fpv_stride(w: u32, h: u32) -> usize {
    (w as usize * h as usize * 4).div_ceil(4096) * 4096
}

#[test]
fn state_follows_the_events() {
    let mut s = State::Poster;
    apply(&mut s, &Event::Time { pos: 1.0, dur: 2.0 }, false);
    assert_eq!(s, State::Poster);
    apply(&mut s, &Event::Frame(0), false);
    assert_eq!(s, State::Playing);
    apply(&mut s, &Event::State(State::Paused), false);
    assert_eq!(s, State::Paused);
    // a frame that arrives while paused does not un-pause
    apply(&mut s, &Event::Frame(1), false);
    assert_eq!(s, State::Paused);
    apply(&mut s, &Event::Ended, false);
    assert_eq!(s, State::Ended);
    apply(&mut s, &Event::Failed("x".into()), false);
    assert_eq!(s, State::Failed);
    // a clip that is trimmed stands on its first picture
    let mut s = State::Poster;
    apply(&mut s, &Event::Frame(0), true);
    assert_eq!(s, State::Paused);
}

#[test]
fn the_frozen_player_stays_on_the_poster() {
    let mut p = Player::poster((640, 360));
    assert_eq!(p.state(), State::Poster);
    assert!(p.poll().is_empty());
    assert!(p.frame(0).is_empty());
    p.pause();
    p.toggle();
    p.seek(3.0);
    assert_eq!(p.state(), State::Poster);
    assert_eq!(p.size(), (640, 360));
    p.stop();
    assert!(p.poll().is_empty());
}

#[test]
fn fake_player_scripts_events_and_records_commands() {
    let mut f = FakePlayer::new((32, 18));
    assert_eq!(f.frame(0).len(), 32 * 18 * 4);
    assert!(f.frame(7).is_empty());
    f.paint(1, [1, 2, 3, 255]);
    assert_eq!(&f.frame(1)[..4], &[1, 2, 3, 255]);
    f.push(Event::Frame(1));
    f.push(Event::Time { pos: 1.0, dur: 4.0 });
    assert_eq!(f.poll().len(), 2);
    assert_eq!(f.state(), State::Playing);
    f.toggle();
    assert_eq!(f.state(), State::Paused);
    f.toggle();
    assert_eq!(f.state(), State::Playing);
    f.seek(2.0);
    f.stop();
    assert_eq!(f.commands, ["pause", "resume", "seek 2.00", "quit"]);
    assert!(f.stopped);
}

#[test]
fn bad_sizes_are_refused() {
    let r = Player::spawn(Command::new("true"), Path::new("/x.mp4"), (4, 4), false);
    assert!(r.is_err());
    let r = Player::spawn(
        Command::new("true"),
        Path::new("/x.mp4"),
        (640, 99_999),
        false,
    );
    assert!(r.is_err());
}

/// A shell script stands in for the helper: it writes a red pixel into slot 0 of the ring (fd 3),
/// reports a frame, then answers the commands it is sent. No libmpv needed.
fn script_helper(script: &str) -> Command {
    let mut c = Command::new("sh");
    c.arg("-c").arg(script).arg("fake-helper");
    c
}

fn wait_for(p: &mut Player, want: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut all = Vec::new();
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        all.extend(p.poll());
        if all.iter().any(&want) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    all
}

#[test]
fn the_ring_and_the_pipes_work_with_a_stand_in_helper() {
    let script = r#"
        printf '\377\000\000\377' >&3
        echo "frame 0"
        echo "state playing"
        echo "time 1.00 3.00"
        while read cmd; do
          case "$cmd" in
            quit) exit 0;;
            *) echo "time 9.00 3.00"; echo "state paused";;
          esac
        done
    "#;
    let mut p = Player::spawn(script_helper(script), Path::new("/a.mp4"), (64, 36), false).unwrap();
    let ev = wait_for(&mut p, |e| matches!(e, Event::Time { .. }));
    assert!(ev.contains(&Event::Frame(0)), "{ev:?}");
    assert!(ev.contains(&Event::Time { pos: 1.0, dur: 3.0 }));
    assert_eq!(p.state(), State::Playing);
    // the pixel the helper wrote through fd 3 is in the host's mapping, and the slot has its size
    assert_eq!(p.frame(0).len(), 64 * 36 * 4);
    assert_eq!(&p.frame(0)[..4], &[255, 0, 0, 255]);
    assert_eq!(p.frame(1).len(), 64 * 36 * 4);
    assert_eq!(&p.frame(1)[..4], &[0, 0, 0, 0]);
    assert!(p.frame(3).is_empty());
    // a command reaches the helper and its answer comes back
    p.seek(5.0);
    let ev = wait_for(
        &mut p,
        |e| matches!(e, Event::Time { pos, .. } if *pos == 9.0),
    );
    assert!(ev.contains(&Event::State(State::Paused)), "{ev:?}");
    p.stop();
    assert!(p.poll().is_empty());
}

#[test]
fn arguments_reach_the_helper() {
    let script = r#"echo "state failed $*""#;
    let mut p = Player::spawn(
        script_helper(script),
        Path::new("/a b.mp4"),
        (640, 360),
        false,
    )
    .unwrap();
    let ev = wait_for(&mut p, |e| matches!(e, Event::Failed(_)));
    let Some(Event::Failed(t)) = ev.last() else {
        panic!("{ev:?}")
    };
    assert_eq!(t, "--fpv /a b.mp4 --size 640x360 --fd 3 --loop --mute");
    assert_eq!(p.state(), State::Failed);
}

#[test]
fn a_helper_that_dies_reports_failed_once() {
    let mut p =
        Player::spawn(script_helper("exit 3"), Path::new("/a.mp4"), (64, 36), true).unwrap();
    let ev = wait_for(&mut p, |e| matches!(e, Event::Failed(_)));
    assert_eq!(ev, [Event::Failed("the player stopped".into())]);
    assert!(p.poll().is_empty());
}

#[test]
fn a_missing_program_is_an_error() {
    let r = Player::spawn(
        Command::new("/nonexistent/lco"),
        Path::new("/a.mp4"),
        (64, 36),
        true,
    );
    assert!(r.is_err());
}

#[test]
fn drop_kills_a_helper_that_ignores_quit() {
    let mut p = Player::spawn(
        script_helper("echo \"frame 0\"; sleep 30"),
        Path::new("/a.mp4"),
        (64, 36),
        true,
    )
    .unwrap();
    let pid = p.child.as_ref().unwrap().id() as i32;
    wait_for(&mut p, |e| matches!(e, Event::Frame(_)));
    let t = Instant::now();
    drop(p);
    assert!(t.elapsed() < Duration::from_secs(2));
    // the process is gone (reaped by the drop)
    // SAFETY: signal 0 only tests that the pid exists.
    let alive = unsafe { libc::kill(pid, 0) } == 0;
    assert!(!alive);
}

fn have(tool: &str) -> bool {
    Command::new(tool)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Not a test: the entry the test below starts this very test binary at, as the helper program
/// (`lutris-console --fpv ...` is the main program, which a unit test binary is not). It does nothing
/// unless `LCO_FPV_ARGS` holds the helper's arguments.
#[test]
fn helper_entry() {
    if let Ok(a) = std::env::var("LCO_FPV_ARGS") {
        let args: Vec<String> = a.split(' ').skip(1).map(str::to_string).collect(); // after `--fpv`
        std::process::exit(lco_fpv::main(&args));
    }
}

/// A command that runs this test binary as the helper: the arguments `spawn` adds reach it in the
/// environment.
fn self_helper() -> Command {
    let mut c = Command::new("sh");
    c.arg("-c")
        .arg(r#"LCO_FPV_ARGS="$*${LCO_FPV_MORE:+ $LCO_FPV_MORE}" exec "$LCO_FPV_EXE" --exact preview::tests::helper_entry --nocapture --test-threads=1"#)
        .arg("sh")
        .env("LCO_FPV_EXE", std::env::current_exe().unwrap());
    c
}

fn mean_rgb(px: &[u8]) -> [f64; 3] {
    let mut s = [0u64; 3];
    for p in px.as_chunks::<4>().0 {
        (0..3).for_each(|i| s[i] += u64::from(p[i]));
    }
    let n = (px.len() / 4) as f64;
    [s[0] as f64 / n, s[1] as f64 / n, s[2] as f64 / n]
}

/// A real clip through the real helper: the frames the player publishes have the clip's colour.
/// Skipped (with a message) without ffmpeg or libmpv.
#[test]
fn a_solid_colour_clip_plays_through_the_helper() {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2");
        return;
    }
    if frozen() {
        eprintln!("skipped: LCO_FROZEN_NOW is set");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mean_of = |colour: &str| -> Option<[f64; 3]> {
        let clip = dir.path().join(format!("{colour}.mp4"));
        let made = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
            .arg(format!("color=c={colour}:s=640x360:r=30"))
            .args(["-t", "2", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
            .arg(&clip)
            .status()
            .is_ok_and(|s| s.success());
        if !made {
            return None;
        }
        let mut p = Player::spawn(self_helper(), &clip, (640, 360), false).unwrap();
        let (mut got, mut sum, mut n) = (Vec::new(), [0f64; 3], 0);
        let mut last = None;
        let until = Instant::now() + Duration::from_secs(20);
        while n < 10 && Instant::now() < until {
            // only the newest announced slot of a batch is safe to read
            let mut newest = None;
            for e in p.poll() {
                match e {
                    Event::Frame(slot) => newest = Some(slot),
                    Event::Failed(t) => panic!("the player failed: {t}"),
                    other => got.push(other),
                }
            }
            if let Some(slot) = newest {
                let m = mean_rgb(p.frame(slot));
                (0..3).for_each(|i| sum[i] += m[i]);
                n += 1;
                last = Some(slot);
                assert_eq!(p.frame(slot)[3], 255);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(n >= 10, "only {n} frames; other events {got:?}");
        assert_eq!(p.state(), State::Playing);
        // alpha is opaque
        assert!(last.is_some());
        p.stop();
        Some([sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64])
    };
    let Some(red) = mean_of("red") else {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    };
    assert!(red[0] > 243.0 && red[1] < 12.0 && red[2] < 12.0, "{red:?}");
    let blue = mean_of("blue").unwrap();
    assert!(
        blue[2] > 243.0 && blue[0] < 12.0 && blue[1] < 12.0,
        "{blue:?}"
    );
}

/// A clip that takes long to open (a slow disk): the trimming waits for it, and that keeps no core busy.
#[test]
fn a_clip_that_opens_slowly_is_waited_for_quietly() {
    if !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    // nobody ever writes into it
    let made = Command::new("mkfifo").arg(&clip).status();
    if !made.is_ok_and(|s| s.success()) {
        eprintln!("skipped: no mkfifo");
        return;
    }
    let mut p = Player::spawn(self_helper(), &clip, (320, 180), false).unwrap();
    p.trim(true);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(p.poll(), []);
    let stat = format!("/proc/{}/stat", p.child.as_ref().unwrap().id());
    let stat = std::fs::read_to_string(stat).unwrap();
    // utime and stime, in hundredths of a second
    let used = stat.rsplit(')').next().unwrap().split_whitespace();
    let used: u64 = used
        .skip(11)
        .take(2)
        .map(|t| t.parse::<u64>().unwrap())
        .sum();
    assert!(used < 70, "{used} of 150");
    p.stop();
}

/// The player of a clip that is being trimmed, looked at from outside.
struct Watch {
    p: Player,
    /// the number the last picture says, the last time told, and what else was told
    n: u32,
    pos: f64,
    states: Vec<State>,
}

/// The time picture `n` of a numbered clip has.
fn own(n: u32) -> f64 {
    f64::from(n) / 60.0 + f64::from(n % 4) / 1000.0
}

impl Watch {
    fn of(clip: &Path) -> Watch {
        Watch::with(clip, false)
    }

    /// With `old` it steps as with an mpv from before 0.40, which cannot do that by seeking.
    fn with(clip: &Path, old: bool) -> Watch {
        let mut cmd = self_helper();
        cmd.env("LCO_FPV_MORE", if old { "--old-steps" } else { "" });
        let p = Player::spawn(cmd, clip, crate::trim::tests::SIZE, false).unwrap();
        Watch {
            p,
            n: 9999,
            pos: -1.0,
            states: Vec::new(),
        }
    }

    /// Polls until `done`, then a little longer: nothing may move on after it.
    fn until(&mut self, what: &str, done: impl Fn(&Watch) -> bool) {
        self.until_for(what, 150, done);
    }

    /// The same, with as many milliseconds after it.
    fn until_for(&mut self, what: &str, longer: u64, done: impl Fn(&Watch) -> bool) {
        let end = Instant::now() + Duration::from_secs(15);
        let mut still = None;
        while still.is_none_or(|s: Instant| s.elapsed() < Duration::from_millis(longer)) {
            let mut newest = None;
            for e in self.p.poll() {
                match e {
                    Event::Frame(slot) => newest = Some(slot),
                    Event::Time { pos, .. } => self.pos = pos,
                    Event::State(s) => self.states.push(s),
                    other => panic!("{what}: {other:?}"),
                }
            }
            if let Some(slot) = newest {
                self.n = crate::trim::tests::number_of(self.p.frame(slot), 4);
            }
            if still.is_none() && done(self) {
                still = Some(Instant::now());
            }
            assert!(
                Instant::now() < end,
                "{what}: picture {}, {}",
                self.n,
                self.pos
            );
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    /// It was told at `said` to play from picture `n` on: it begins there, and after that no picture is further on than the
    /// time that has passed.
    fn plays_from(&mut self, what: &str, n: u32, said: Instant) {
        let (mut seen, mut began) = (Vec::new(), None);
        while began.is_none_or(|b: Instant| b.elapsed() < Duration::from_millis(250)) {
            let mut newest = None;
            for e in self.p.poll() {
                match e {
                    Event::Frame(slot) => newest = Some(slot),
                    Event::State(s) => self.states.push(s),
                    _ => {}
                }
            }
            if let Some(slot) = newest {
                self.n = crate::trim::tests::number_of(self.p.frame(slot), 4);
                seen.push(self.n);
                let most = f64::from(n) + 60.0 * (said.elapsed().as_secs_f64() + 0.1);
                if self.n >= n && f64::from(self.n) <= most {
                    began.get_or_insert_with(Instant::now);
                } else {
                    // (the place before is still shown for a moment)
                    assert!(began.is_none(), "{what}, from {n}: {seen:?}");
                }
            }
            seen.truncate(20);
            assert!(
                said.elapsed() < Duration::from_secs(5),
                "{what}, not from {n}: {seen:?}"
            );
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    /// The picture that is shown has this number, and the time told is its own.
    fn at(&mut self, what: &str, n: u32) {
        self.until(what, |w| w.n == n && (w.pos - own(n)).abs() < 0.0015);
        assert_eq!(self.n, n, "{what}");
        assert!((self.pos - own(n)).abs() < 0.0015, "{what}: {}", self.pos);
        assert_eq!(self.p.state(), State::Paused, "{what}");
    }

    /// Waits until it stands. The first time that is told then is taken for the place it stands at (where a cut is made):
    /// it has to be that of the picture which is shown, and both have to stay. The number of the picture.
    fn stands(&mut self, what: &str) -> u32 {
        let end = Instant::now() + Duration::from_secs(15);
        self.states.clear();
        loop {
            let (mut newest, mut told) = (None, None);
            for e in self.p.poll() {
                match e {
                    Event::Frame(slot) => newest = Some(slot),
                    Event::State(s) => self.states.push(s),
                    Event::Time { pos, .. } if self.states.last() == Some(&State::Paused) => {
                        told.get_or_insert(pos);
                    }
                    Event::Time { .. } => {}
                    other => panic!("{what}: {other:?}"),
                }
            }
            if let Some(slot) = newest {
                self.n = crate::trim::tests::number_of(self.p.frame(slot), 4);
            }
            let n = self.n;
            if let Some(pos) = told {
                assert!(
                    (pos - own(n)).abs() < 0.0015,
                    "{what}: {pos}, not of picture {n}"
                );
                self.pos = pos;
                self.at(what, n);
                return n;
            }
            assert!(
                Instant::now() < end,
                "{what}: {:?}, picture {n}",
                self.states
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// The bar under a clip goes with its pictures: while it plays, after a pause, and over its end.
#[test]
fn how_far_a_clip_is_goes_with_its_pictures() {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    if crate::trim::tests::numbered(&clip, 120, "libx264").is_none() {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    }
    let mut w = Watch::of(&clip);
    w.until("it plays", |w| w.n < 120);
    for go in 0..6 {
        // the time goes on (it is told four times a second; the clip has two of them)
        for place in [0.5, 1.0, 1.5] {
            w.pos = -1.0;
            let with = move |w: &Watch| w.pos > place && (w.pos - own(w.n)).abs() < 0.4;
            w.until("how far it is", with);
        }
        w.until_for("its end", 0, |w| w.n >= 116);
        if go % 3 > 0 {
            // (its first picture is up; the sound of its end is not over yet)
            w.until_for("it begins again", 0, |w| w.n < 20);
        }
        match go {
            5 => {
                w.p.seek(1.0);
                w.p.pause();
            }
            _ => w.p.pause(),
        }
        if go == 2 {
            w.p.seek(1.0);
        }
        w.pos = -1.0;
        w.until("where it is held", |w| {
            (w.pos - own(w.n)).abs() < 0.1 && (go % 3 != 2 || w.n == 60)
        });
        w.p.resume();
        w.n = 0;
    }
    w.p.stop();
}

/// Trimming that is opened just as the clip begins again: mpv would wait for the sound of its end for ever.
#[test]
fn trimming_begins_where_the_clip_begins_again() {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    if crate::trim::tests::numbered(&clip, 120, "libx264").is_none() {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    }
    let mut w = Watch::of(&clip);
    for go in 0..5 {
        w.until_for("its end", 0, |w| (100..120).contains(&w.n));
        // its first picture is up; the sound of its end is not over yet
        w.until_for("it begins again", 0, |w| w.n < 20);
        if go == 4 {
            w.p.seek(1.5);
        }
        w.p.trim(true);
        match go {
            0 => assert!(w.stands("where it began again") < 60),
            1 => {
                w.p.step(1);
                w.p.step(1);
                assert!((2..60).contains(&w.stands("two steps on from there")));
            }
            2 => {
                w.p.seek(1.0);
                assert_eq!(w.stands("somewhere else at once"), 60);
            }
            3 => {
                w.p.play_part(0.2, 0.5);
                assert_eq!(w.stands("a part at once"), 30);
            }
            _ => {
                assert_eq!(w.stands("a skip right before it"), 90);
                // (said twice, it stays where it is)
                w.p.step(1);
                w.at("a step", 91);
                w.p.trim(true);
                assert_eq!(w.stands("said again"), 91);
            }
        }
        w.p.trim(false);
        w.p.resume();
    }
    w.p.stop();
}

/// While a clip is trimmed the time that is told is that of the picture that is shown: it decides what is kept.
#[test]
fn trimming_stands_on_single_pictures() {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    if crate::trim::tests::numbered(&clip, 480, "hevc_vulkan")
        .or_else(|| crate::trim::tests::numbered(&clip, 480, "libx264"))
        .is_none()
    {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    }
    let mut w = Watch::of(&clip);
    w.until("it plays", |w| w.n > 5 && w.n < 480);
    w.p.trim(true);
    w.until("it stands", |w| w.p.state() == State::Paused && w.pos > 0.0);
    for n in [150, 90, 333, 120, 119] {
        w.p.seek(own(n));
        w.at("a seek", n);
    }
    w.p.step(1);
    w.at("a step on", 120);
    w.p.step(1);
    w.at("another", 121);
    for n in [120, 119, 118] {
        w.p.step(-1);
        w.at("a step back", n);
    }
    // a part, from its own end as well
    for from in [60, 200] {
        w.states.clear();
        w.p.play_part(own(from), own(260));
        w.until("a part", |w| w.states.last() == Some(&State::Paused));
        w.at("the end of a part", 260);
        assert_eq!(w.states, [State::Playing, State::Paused]);
    }
    // held in the middle of it
    w.p.play_part(own(60), own(400));
    w.until("on its way", |w| w.n > 70 && w.n < 260);
    w.p.pause();
    w.until("held", |w| w.states.last() == Some(&State::Paused));
    let held = w.n;
    w.at("where it was held", held);
    // the last picture of the clip, by the time of its end, and by playing
    w.p.seek(8.0);
    w.at("the end", 479);
    w.p.step(1);
    // (its time is told again: a step back that came before that would only take this one back)
    w.pos = -1.0;
    w.at("nothing after it", 479);
    w.p.step(-1);
    w.at("back from it", 478);
    w.p.play_part(own(420), 8.0);
    w.until("to the end", |w| w.states.last() == Some(&State::Paused));
    w.at("it stands there", 479);
    w.p.seek(0.0);
    w.at("the first", 0);
    // keys that come faster than the pictures: the first time that is told is that of the last one
    for (n, wait) in [0u64, 2, 5, 9, 14, 20, 28, 37, 47, 60]
        .into_iter()
        .enumerate()
    {
        let (a, b) = (40 + 31 * n as u32, 440 - 37 * n as u32);
        w.p.seek(own(a));
        std::thread::sleep(Duration::from_millis(wait));
        w.p.seek(own(b));
        std::thread::sleep(Duration::from_millis(wait / 2));
        w.p.step(-1);
        assert_eq!(w.stands(&format!("after {wait} ms")), b - 1);
    }
    // and on as before: it loops again
    w.p.trim(false);
    w.p.resume();
    w.until("it plays on", |w| w.n > 10);
    w.p.seek(7.8);
    w.until("over the end", |w| w.n < 100);
    w.p.stop();
}

/// The sound of the place before must not stay in the way of the new one: mpv would go on where that ends, up to two seconds
/// too late, more often than not.
#[test]
fn what_plays_begins_where_it_should() {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    if crate::trim::tests::numbered(&clip, 480, "libx264").is_none() {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    }
    let mut w = Watch::of(&clip);
    w.until("it plays", |w| w.n < 480);
    for (stands, from) in [(260, 60), (240, 119), (420, 315), (366, 30)] {
        w.p.trim(true);
        w.p.seek(own(stands));
        w.at("where it stands", stands);
        w.p.play_part(own(from), own(470));
        w.plays_from("a part", from, Instant::now());
        // while it plays, to another one
        w.p.play_part(own(from - 25), own(470));
        w.plays_from("a part after a part", from - 25, Instant::now());
        w.p.seek(own(from));
        w.at("where it is left", from);
        w.p.trim(false);
        w.p.resume();
        w.plays_from("on after the trimming", from, Instant::now());
        assert_eq!(w.p.state(), State::Playing);
    }
    w.p.stop();
}

/// Steps right behind each other: every one of them counts, and at the end of the clip there is nothing to step to.
fn every_step_counts(old: bool) {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    if crate::trim::tests::numbered(&clip, 240, "libx264").is_none() {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    }
    let mut w = Watch::with(&clip, old);
    w.until("it plays", |w| w.n < 240);
    w.p.trim(true);
    w.stands("the trimming begins");
    for wait in [0, 2, 5, 9, 20, 45] {
        for (from, steps, to) in [
            (100, &[1, 1, 1][..], 103),
            (60, &[-1, -1, -1], 57),
            (150, &[1, 1, -1, 1, -1], 151),
            (236, &[1, 1, 1, 1, 1], 239),
            (239, &[-1, -1], 237),
        ] {
            w.p.seek(own(from));
            assert_eq!(w.stands("where it begins"), from);
            for by in steps {
                w.p.step(*by);
                std::thread::sleep(Duration::from_millis(wait));
            }
            let what = format!("{steps:?} from {from}, {wait} ms each");
            assert_eq!(w.stands(&what), to, "{what}");
        }
    }
    w.p.stop();
}

#[test]
fn steps_right_behind_each_other_count() {
    every_step_counts(false);
}

#[test]
fn steps_right_behind_each_other_count_with_an_older_mpv() {
    every_step_counts(true);
}

/// Buttons that come faster than the player gets on: it ends up where the last of them leads to, wherever it was then.
#[test]
fn what_is_said_in_one_breath_is_done_in_its_order() {
    in_one_breath(false);
}

#[test]
fn what_is_said_in_one_breath_is_done_in_its_order_with_an_older_mpv() {
    in_one_breath(true);
}

fn in_one_breath(old: bool) {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    if crate::trim::tests::numbered(&clip, 480, "libx264").is_none() {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    }
    let mut w = Watch::with(&clip, old);
    w.until("it plays", |w| w.n < 480);
    w.p.trim(true);
    w.stands("the trimming begins");
    for (i, wait) in [0u64, 3, 9, 20, 40, 90].into_iter().enumerate() {
        let i = i as u32;
        // far from each other: what is left from before is seen
        let (before, from, other) = (440 - 9 * i, 60 + 21 * i, 250 + 13 * i);
        // (`said`: how long it could play until it was told to stop. It can go on for a moment, but not for a third of a
        // second, and not to the end of the part.)
        let near = |from: u32, said: Duration| {
            from..(from + (said.as_millis() * 60 / 1000) as u32 + 20).min(470)
        };
        let ms = Duration::from_millis(wait);
        let look = |w: &mut Watch| {
            w.p.seek(own(before));
            assert_eq!(w.stands("a look"), before);
        };
        look(&mut w);
        let since = Instant::now();
        w.p.play_part(own(from), own(470));
        std::thread::sleep(ms);
        w.p.pause();
        let said = since.elapsed();
        let n = w.stands("a part that is stopped");
        assert!(near(from, said).contains(&n), "{wait} ms: {n}, from {from}");
        for by in [1, -1] {
            look(&mut w);
            let since = Instant::now();
            w.p.play_part(own(from), own(470));
            std::thread::sleep(ms);
            w.p.step(by);
            let said = since.elapsed();
            let n = w.stands("a step in a part");
            assert!(
                near(from - 1, said).contains(&n),
                "{wait} ms, {by}: {n}, from {from}"
            );
        }
        w.p.play_part(own(from), own(470));
        std::thread::sleep(ms);
        w.p.seek(own(other));
        assert_eq!(w.stands("a look while a part plays"), other, "{wait} ms");
        // no longer trimmed, and trimmed again
        let since = Instant::now();
        w.p.trim(false);
        w.p.resume();
        std::thread::sleep(ms);
        w.p.trim(true);
        let said = since.elapsed();
        let n = w.stands("trimmed again");
        assert!(
            near(other - 1, said).contains(&n),
            "{wait} ms: {n}, from {other}"
        );
        // parts of one picture and of two
        for to in [from, from + 1] {
            look(&mut w);
            w.p.play_part(own(from), own(to));
            assert_eq!(w.stands("a very short part"), to);
            assert_eq!(w.states, [State::Playing, State::Paused], "{to}");
        }
        // a part that is left before it has begun: it plays all the same, and past its end
        if wait < 5 {
            look(&mut w);
            w.p.play_part(own(from), own(from + 30));
            std::thread::sleep(ms);
            w.p.trim(false);
            w.until("it plays on", |w| (from + 35..from + 200).contains(&w.n));
            assert_eq!(w.p.state(), State::Playing);
            w.p.trim(true);
            w.stands("trimmed once more");
        }
    }
    w.p.stop();
}

/// The end of a clip is that of its pictures, whatever its sound does: two seconds of pictures with so many of sound.
fn ends_with_its_pictures(sound: f64, old: bool) {
    if !have("ffmpeg") || !std::path::Path::new("/usr/lib/libmpv.so.2").exists() || frozen() {
        eprintln!("skipped: needs ffmpeg and libmpv.so.2, and a running clock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join(format!("{sound}.mp4"));
    if crate::trim::tests::numbered_with(&clip, 120, "libx264", sound).is_none() {
        eprintln!("skipped: ffmpeg cannot make a clip");
        return;
    }
    let mut w = Watch::with(&clip, old);
    w.until("it plays", |w| w.n < 120);
    w.p.trim(true);
    w.until("it stands", |w| w.p.state() == State::Paused && w.pos > 0.0);
    let len = sound.max(2.0);
    w.p.seek(len);
    assert_eq!(w.stands(&format!("the end with {sound} s of sound")), 119);
    for (by, n) in [
        (1, 119),
        (-1, 118),
        (1, 119),
        (1, 119),
        (-1, 118),
        (-1, 117),
    ] {
        w.p.step(by);
        let what = format!("a step of {by} at the end with {sound} s of sound");
        assert_eq!(w.stands(&what), n, "{what}");
    }
    // from before it, from the last picture, and from the end itself
    for from in [1.0, own(119), len] {
        w.p.play_part(from, len);
        let what = format!("played from {from} with {sound} s of sound");
        assert_eq!(w.stands(&what), 119, "{what}");
        assert_eq!(w.states, [State::Playing, State::Paused], "{what}");
    }
    w.p.stop();
    // everything said before the player has opened the clip
    let mut w = Watch::with(&clip, old);
    w.p.trim(true);
    w.p.seek(len);
    assert_eq!(
        w.stands(&format!("at once to the end with {sound} s of sound")),
        119
    );
    w.p.stop();
    let mut w = Watch::with(&clip, old);
    w.p.trim(true);
    w.p.play_part(1.0, len);
    assert_eq!(
        w.stands(&format!("played at once with {sound} s of sound")),
        119
    );
    assert_eq!(w.states, [State::Playing, State::Paused], "{sound}");
    w.p.stop();
}

#[test]
fn a_clip_without_sound_ends_with_its_pictures() {
    ends_with_its_pictures(0.0, false);
}

#[test]
fn a_clip_whose_sound_ends_sooner_ends_with_its_pictures() {
    ends_with_its_pictures(1.9, false);
}

/// The recorder leaves 3 to 34 ms of sound after the beginning of the last picture.
#[test]
fn a_clip_of_the_recorder_ends_with_its_pictures() {
    ends_with_its_pictures(1.99, false);
    ends_with_its_pictures(2.02, false);
}

#[test]
fn a_clip_ends_with_its_pictures_with_an_older_mpv() {
    for sound in [0.0, 2.02, 2.3] {
        ends_with_its_pictures(sound, true);
    }
}

#[test]
fn a_clip_whose_sound_goes_on_ends_with_its_pictures() {
    ends_with_its_pictures(2.3, false);
}

#[test]
fn what_was_said_before_the_last_command_is_old() {
    for l in ["time 1.0000 2.0000 3", "state paused 3", "state playing 3"] {
        assert!(!is_old(l, 3, true), "{l}");
        assert!(is_old(l, 4, true) && is_old(l, 4, false), "{l}");
    }
    // without a number (nothing is trimmed) all of it counts
    for l in [
        "time 1.00 2.00",
        "state paused",
        "state failed 3",
        "frame 1 3",
    ] {
        assert!(!is_old(l, 9, false), "{l}");
    }
    // and is from before the trimming began when that is on
    for l in ["time 1.00 2.00", "state paused", "state playing"] {
        assert!(is_old(l, 9, true), "{l}");
    }
    for l in ["state failed 3", "state ended", "frame 1 3"] {
        assert!(!is_old(l, 9, true), "{l}");
    }
    assert_eq!(
        parse_event("state paused 3"),
        Some(Event::State(State::Paused))
    );
}
