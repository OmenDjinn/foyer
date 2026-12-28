use super::*;

fn v(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn size_parses_and_is_bounded() {
    assert_eq!(parse_size("640x360"), Some((640, 360)));
    assert_eq!(parse_size("960x540"), Some((960, 540)));
    assert_eq!(parse_size("0x360"), None);
    assert_eq!(parse_size("640"), None);
    assert_eq!(parse_size("99999x10"), None);
    assert_eq!(parse_size("axb"), None);
}

#[test]
fn args_of_the_host() {
    let a = parse(&v(&[
        "/c/a.mp4", "--size", "640x360", "--fd", "3", "--mute", "--loop",
    ]))
    .unwrap();
    assert_eq!(a.path, "/c/a.mp4");
    assert_eq!((a.size, a.fd, a.fps), ((640, 360), Some(3), 60));
    assert!(a.mute && a.looping && !a.selftest && !a.old_steps);
    assert!(
        parse(&v(&["a.mp4", "--fd", "3", "--old-steps"]))
            .unwrap()
            .old_steps
    );
    let a = parse(&v(&["--fps", "20", "--fd", "3", "x.mp4"])).unwrap();
    assert_eq!(a.fps, 20);
}

#[test]
fn the_frame_rate_is_a_cap() {
    // a clip with fewer frames keeps its own rate
    assert_eq!(fps_filter(60), r"lavfi=[fps=min(source_fps\,60)]");
}

#[test]
fn args_selftest_needs_no_fd_and_is_muted() {
    let a = parse(&v(&["--selftest", "a.mp4"])).unwrap();
    assert!(a.selftest && a.mute && a.fd.is_none());
    assert_eq!(a.path, "a.mp4");
}

#[test]
fn bad_args_are_refused() {
    assert!(parse(&v(&[])).is_err());
    assert!(parse(&v(&["a.mp4"])).is_err()); // no --fd
    assert!(parse(&v(&["a.mp4", "--fd"])).is_err());
    assert!(parse(&v(&["a.mp4", "--fd", "x"])).is_err());
    assert!(parse(&v(&["a.mp4", "--fd", "3", "--fps", "0"])).is_err());
    assert!(parse(&v(&["a.mp4", "--fd", "3", "--size", "1x1"])).is_err());
    assert!(parse(&v(&["a.mp4", "--fd", "3", "--wat"])).is_err());
}

#[test]
fn commands_of_the_host() {
    assert_eq!(parse_cmd("pause"), Some(Cmd::Pause));
    assert_eq!(parse_cmd("resume\n"), Some(Cmd::Resume));
    assert_eq!(parse_cmd("seek 12.5"), Some(Cmd::Seek(12.5)));
    assert_eq!(parse_cmd("quit"), Some(Cmd::Quit));
    assert_eq!(parse_cmd("seek"), None);
    assert_eq!(parse_cmd("seek x"), None);
    assert_eq!(parse_cmd("trim on"), Some(Cmd::Trim(true)));
    assert_eq!(parse_cmd("trim off"), Some(Cmd::Trim(false)));
    assert_eq!(parse_cmd("step -1"), Some(Cmd::Step(-1)));
    assert_eq!(parse_cmd("play 1.5 2.25"), Some(Cmd::Play(1.5, 2.25)));
    for bad in ["trim", "trim x", "step", "step x", "play 1", "play 1 nan"] {
        assert_eq!(parse_cmd(bad), None, "{bad}");
    }
    assert_eq!(parse_cmd("dance"), None);
    assert_eq!(parse_cmd(""), None);
}

/// What mpv tells after a command can still be about the one before.
#[test]
fn it_is_there_when_mpv_has_said_so_since_the_last_command() {
    let sent = |t: &mut Trail| {
        t.sent += 1;
        (t.gone, t.way) = (t.sent, Way::Told);
        t.sent
    };
    let mut t = Trail::default();
    assert_eq!(t.way(), Way::There);
    // the clip was opened: nobody sent it there
    t.hears(Told::There);
    assert_eq!(t.way(), Way::There);
    let first = sent(&mut t);
    for (told, way) in [
        (Told::Did(first, true), Way::Heard),
        (Told::Goes, Way::Goes),
        (Told::There, Way::There),
    ] {
        t.hears(told);
        assert_eq!(t.way(), way);
    }
    // sent on twice, and it does the first before it hears of the second
    let (a, b) = (sent(&mut t), sent(&mut t));
    for told in [Told::Did(a, true), Told::Goes, Told::There] {
        t.hears(told);
        assert_eq!(t.way(), Way::Told);
    }
    t.hears(Told::Did(b, true));
    // it was there in the meantime
    t.hears(Told::There);
    assert_eq!(t.way(), Way::Heard);
    t.hears(Told::Goes);
    assert_eq!(t.way(), Way::Goes);
    // something else on the way: it is still under way, and there only when it has heard that too
    t.sent += 1;
    assert_eq!(t.way(), Way::Goes);
    t.hears(Told::There);
    assert_eq!(t.way(), Way::Told);
    t.hears(Told::Did(t.sent, true));
    assert_eq!(t.way(), Way::There);
    // it could not: it stays where it is
    let n = sent(&mut t);
    t.hears(Told::Did(n, false));
    assert_eq!(t.way(), Way::There);
}

/// A clip that begins again goes there by itself, and what it is told meanwhile ends that or not.
#[test]
fn it_knows_when_the_clip_begins_again() {
    let sent = |t: &mut Trail, jump| {
        t.sent += 1;
        (t.gone, t.way, t.jump) = (t.sent, Way::Told, jump);
        t.sent
    };
    // from one of our jumps it is never "beginning again", however late it is there
    let mut t = Trail::default();
    let n = sent(&mut t, true);
    for told in [Told::Did(n, true), Told::Goes] {
        t.hears(told);
        assert!(!t.begins);
    }
    t.hears(Told::There);
    // it begins again, and is there
    t.hears(Told::Goes);
    assert!(t.begins && t.way() == Way::Goes);
    t.hears(Told::There);
    assert!(!t.begins && t.way() == Way::There);
    // sent there once more on its way: that is still the same one
    t.hears(Told::Goes);
    let n = sent(&mut t, false);
    for told in [Told::Did(n, true), Told::Goes] {
        t.hears(told);
        assert!(t.begins);
    }
    // a jump ends it, as soon as mpv has heard that, and if it can do it
    let n = sent(&mut t, true);
    assert!(t.begins);
    t.hears(Told::Did(n, false));
    assert!(t.begins);
    let n = sent(&mut t, true);
    // (it began again before it heard of the jump)
    t.begins = false;
    t.hears(Told::Goes);
    assert!(t.begins);
    t.hears(Told::Did(n, true));
    assert!(!t.begins);
    t.hears(Told::Goes);
    assert!(!t.begins && t.way() == Way::Goes);
}

#[test]
fn a_time_is_told_when_the_player_is_there() {
    // for how many turns it is not told
    let turns = |t: &mut Trimming, way| (0..1000).find(|_| t.there(way));
    let mut t = Trimming::new();
    t.sent();
    assert_eq!(turns(&mut t, Way::There), Some(0));
    t.on = true;
    assert_eq!(turns(&mut t, Way::Goes), None);
    // nothing is cut there: it is told how far it is, and not only when mpv says that it is there
    (t.on, t.waits) = (false, 0);
    assert_eq!(turns(&mut t, Way::Goes), Some(NO_FRAME - 1));
    // mpv heard where it is to go, and does not go: that is said once more
    let again = |t: &mut Trimming, way| {
        t.waits = 0;
        let i = (0..400).find_map(|i| {
            t.there(way);
            t.again(way).map(|to| (i, to))
        });
        (i, t.to)
    };
    t.to = Some(1.5);
    assert_eq!(again(&mut t, Way::Told), (None, Some(1.5)));
    // (a pause does not change where it goes to)
    t.stop();
    assert_eq!(again(&mut t, Way::Heard), (Some((NO_FRAME - 1, 1.5)), None));
    assert_eq!(again(&mut t, Way::Heard), (None, None));
    // it has set out: what comes later has nothing to do with it
    for way in [Way::Goes, Way::There] {
        t.to = Some(1.5);
        assert_eq!(again(&mut t, way), (None, None));
    }
    // stopped as the clip begins again, it hangs
    let hangs = |t: &mut Trimming, way, begins| {
        let trail = Trail {
            way,
            begins,
            ..Trail::default()
        };
        t.waits = 0;
        (0..1000).find(|_| {
            t.there(way);
            t.hangs(&trail)
        })
    };
    t.on = true;
    assert_eq!(hangs(&mut t, Way::Goes, true), Some(NO_FRAME - 1));
    // a slow PC takes its time for a jump, and the picture before it may be drawn once more
    t.drew();
    assert_eq!(hangs(&mut t, Way::Goes, false), None);
    // nothing hangs before mpv has heard it, where a part plays, or where nothing is trimmed
    assert_eq!(hangs(&mut t, Way::Told, true), None);
    t.until = Some(1.0);
    assert_eq!(hangs(&mut t, Way::Goes, true), None);
    (t.on, t.until) = (false, None);
    assert_eq!(hangs(&mut t, Way::Goes, true), None);
    t.on = true;
    // mpv has not even heard it (a PC that is far too busy): nothing it says is the answer
    assert_eq!(turns(&mut t, Way::Told), None);
    // it does not set out, for whatever reason
    assert_eq!(turns(&mut t, Way::Heard), Some(NO_WAY - 1));
    // stopped where it played: another picture may still come
    (t.beyond, t.least) = (true, 1.5);
    t.stop();
    assert!(t.beyond && t.least == 1.5);
    assert_eq!(turns(&mut t, Way::There), Some(CALM - 1));
    t.drew();
    assert_eq!(turns(&mut t, Way::There), Some(CALM - 1));
    // played to the next picture: mpv does not tell of that
    t.sent();
    t.plays_on = true;
    for _ in 0..CALM {
        assert!(!t.there(Way::Heard), "nothing was drawn yet");
    }
    t.drew();
    assert_eq!(turns(&mut t, Way::Heard), Some(CALM - 1));
    // there is none
    t.sent();
    t.plays_on = true;
    assert_eq!(turns(&mut t, Way::Heard), Some(NO_FRAME - 1));
}

#[test]
fn a_picture_mpv_gave_up_on_is_fetched_once() {
    let mut t = Trimming::new();
    t.sent();
    assert!(!t.missed(0.0));
    assert!(t.missed(1.0) && !t.missed(1.0));
    assert!(t.missed(2.0) && !t.missed(2.0));
    // sent on: mpv counts from the beginning again
    t.sent();
    assert!(!t.missed(0.0));
    assert!(t.missed(1.0) && !t.missed(1.0));
}

#[test]
fn stride_is_whole_pages_and_holds_a_slot() {
    assert_eq!(slot_stride(640, 360), 921_600); // 225 pages exactly
    assert_eq!(slot_stride(640, 360) % 4096, 0);
    assert_eq!(slot_stride(17, 17) % 4096, 0);
    assert!(slot_stride(17, 17) >= 17 * 17 * 4);
}

#[test]
fn opaque_and_mean() {
    let mut px = vec![10u8, 20, 30, 0, 50, 60, 70, 5];
    opaque(&mut px);
    assert_eq!(px, [10, 20, 30, 255, 50, 60, 70, 255]);
    let m = mean(&px);
    assert_eq!(m, [30.0, 40.0, 50.0]);
}

#[test]
fn the_anonymous_ring_has_three_slots_that_do_not_overlap() {
    let mut r = Ring::new(None, (32, 16)).unwrap();
    r.slot(0).fill(1);
    r.slot(1).fill(2);
    r.slot(2).fill(3);
    assert!(r.slot(0).iter().all(|b| *b == 1));
    assert!(r.slot(1).iter().all(|b| *b == 2));
    assert!(r.slot(2).iter().all(|b| *b == 3));
    assert_eq!(r.slot(0).len(), 32 * 16 * 4);
}

fn ffmpeg_clip(dir: &std::path::Path, colour: &str) -> Option<std::path::PathBuf> {
    let out = dir.join(format!("{colour}.mp4"));
    let ok = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg(format!("color=c={colour}:s=640x360:r=30"))
        .args(["-t", "2", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
        .arg(&out)
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(out)
}

#[test]
fn selftest_sees_the_colour_of_a_solid_clip() {
    let dir = tempfile::tempdir().unwrap();
    let Some(red) = ffmpeg_clip(dir.path(), "red") else {
        eprintln!("skipped: no ffmpeg that can make a clip");
        return;
    };
    let Some(blue) = ffmpeg_clip(dir.path(), "blue") else {
        return;
    };
    for (clip, want) in [(red, [255.0, 0.0, 0.0]), (blue, [0.0, 0.0, 255.0])] {
        match selftest(clip.to_str().unwrap()) {
            Ok((m, n)) => {
                assert!(n >= 20, "only {n} frames");
                for i in 0..3 {
                    assert!((m[i] - want[i]).abs() < 12.0, "mean {m:?} for {want:?}");
                }
            }
            Err(e) if e.starts_with("no libmpv") => {
                eprintln!("skipped: {e}");
                return;
            }
            Err(e) => panic!("{e}"),
        }
    }
    // and through the entry point the host's `--fpv --selftest` uses
    let code = main(&v(&[
        "--selftest",
        dir.path().join("red.mp4").to_str().unwrap(),
    ]));
    assert!(code == 0 || code == 2, "exit {code}");
}

/// A busy PC: the player does not come round to fetch the picture in the time mpv gives it. A clip that is sent somewhere
/// while it stands shows that place all the same; while it is trimmed, by the time that is told.
#[test]
fn a_player_that_was_held_up_shows_the_picture_it_stands_at() {
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("two.mp4");
    // a second of red and a second of blue
    let two = "color=c=red:s=320x180:r=30:d=1[a];color=c=blue:s=320x180:r=30:d=1[b];[a][b]concat";
    let made = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i", two])
        .args(["-pix_fmt", "yuv420p", "-c:v", "libx264"])
        .arg(&clip)
        .status();
    if !made.is_ok_and(|s| s.success()) {
        eprintln!("skipped: no ffmpeg that can make a clip");
        return;
    }
    let Ok(lib) = mpv::Lib::open() else {
        eprintln!("skipped: no libmpv");
        return;
    };
    let mut a = parse(&v(&["--selftest", clip.to_str().unwrap()])).unwrap();
    a.size = (320, 180);
    let mut ring = Ring::new(None, a.size).unwrap();
    let mut pump = Pump::new(&lib, &a).unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    while !pump.got_frame {
        assert!(Instant::now() < end, "it does not play");
        pump.step(&mut ring, 0.005);
    }
    pump.s.set("pause", "yes");
    pump.s.set("keep-open", "yes");
    for on in [false, true] {
        let mut trim = Trimming {
            on,
            ..Trimming::new()
        };
        let (mut last_time, mut gave_up) = (Instant::now(), 0);
        for (at, want) in [("0.5", 0), ("1.5", 2)].repeat(3) {
            look(&mut pump, &mut trim, at.parse().ok());
            std::thread::sleep(Duration::from_millis(450));
            gave_up += i32::from(pump.dropped() > 0.0);
            let shown = Instant::now() + Duration::from_secs(10);
            loop {
                if !pump.step(&mut ring, 0.005).is_empty() {
                    trim.drew();
                }
                let line = told(&mut pump, &mut ring, &mut trim, &mut last_time);
                if !line.is_some_and(|l| l.starts_with(&format!("time {at}0"))) {
                    assert!(Instant::now() < end, "its time is not told");
                    continue;
                }
                let m = mean(ring.slot((pump.next + SLOTS - 1) % SLOTS));
                if m[want] > 240.0 && m[2 - want] < 15.0 {
                    break;
                }
                // (only while it is trimmed the time waits for the picture)
                assert!(!on && Instant::now() < shown, "{on}, at {at}: {m:?}");
            }
        }
        assert!(gave_up > 0, "mpv waited for every picture");
    }
    // it plays, and hardly any picture is fetched in time: how far it is, is told all the same
    pump.s.set("loop-file", "inf");
    pump.s.set("pause", "no");
    let (mut trim, mut last_time) = (Trimming::new(), Instant::now());
    let (mut gave_up, mut times) = (0, 0);
    for _ in 0..10 {
        std::thread::sleep(TIMES);
        pump.step(&mut ring, 0.005);
        gave_up += i32::from(pump.dropped() > 0.0);
        let line = told(&mut pump, &mut ring, &mut trim, &mut last_time);
        times += i32::from(line.is_some_and(|l| l.starts_with("time ")));
    }
    assert!(gave_up > 5, "mpv waited for every picture");
    // (twice it goes back to its beginning)
    assert!(times > 5, "{times} of 10");
}

/// By hand: `LCO_FPV_CLIP=/path/clip.mp4 cargo test -p lco-fpv real_clip -- --ignored --nocapture`.
#[test]
#[ignore = "needs a real clip in LCO_FPV_CLIP"]
fn real_clip_plays() {
    let clip = std::env::var("LCO_FPV_CLIP").expect("LCO_FPV_CLIP");
    let t = std::time::Instant::now();
    let (m, n) = selftest(&clip).unwrap();
    eprintln!("mean {m:?} over {n} frames in {:?}", t.elapsed());
    assert!(n >= 25);
}

#[test]
fn a_clip_named_like_an_option_is_still_the_clip() {
    let a = parse(&v(&["--x.mp4", "--size", "320x180", "--fd", "3"])).unwrap();
    assert_eq!(a.path, "--x.mp4");
    let b = parse(&v(&["--size", "320x180", "--fd", "3", "--", "--y.mp4"])).unwrap();
    assert_eq!(b.path, "--y.mp4");
    assert!(parse(&v(&["a.mp4", "--bogus", "--fd", "3"])).is_err());
}

/// The time that mpv tells is not always that of the picture which is shown.
#[test]
fn it_knows_which_picture_it_stands_at() {
    let stands = |t: &mut Trimming, pos| t.stands(pos, false, None);
    let mut t = Trimming::new();
    t.on = true;
    // sent to 5 s: that is there or right behind it, else the time is not that of a picture
    t.least = 5.0 - EARLY_S;
    assert_eq!(stands(&mut t, 4.995), Stands::Picture);
    assert_eq!(stands(&mut t, 5.0), Stands::Picture);
    assert_eq!(stands(&mut t, 4.8), Stands::End);
    // the clip is over, or it is behind the last picture
    assert_eq!(t.stands(5.0, true, None), Stands::End);
    assert_eq!(t.stands(7.99, false, Some(7.98)), Stands::End);
    assert_eq!(t.stands(7.98, false, Some(7.98)), Stands::Picture);
    // it was asked for from behind the end: that is the last picture, whatever mpv says
    t.beyond = true;
    assert_eq!(t.stands(7.98, true, None), Stands::Picture);
    t.beyond = false;
    // an older mpv plays to the next picture: as long as the time is that of the one before, that is not there
    (t.plays_on, t.least) = (true, 5.3 + SAME_S);
    for waits in 0..NO_WAY {
        (t.waits, t.drawn) = (waits, true);
        assert_eq!(stands(&mut t, 5.3), Stands::NotYet, "{waits}");
        assert!(!t.drawn, "what was drawn does not count");
    }
    // it does not come: that does not lead to the end of the clip
    t.waits = NO_WAY;
    assert_eq!(stands(&mut t, 5.3), Stands::Picture);
    // it came; or there is none
    t.waits = 3;
    assert_eq!(stands(&mut t, 5.3167), Stands::Picture);
    assert_eq!(t.stands(5.3, true, None), Stands::End);
}
