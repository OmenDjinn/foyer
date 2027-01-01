use super::*;
use std::os::unix::net::UnixListener;

fn plan() -> Plan {
    Plan {
        output: "DP-1".into(),
        settings: Settings {
            enabled: true,
            keep_minutes: 5,
            high: true,
            size: Size::P1080,
            sound: Sound::All,
            mic: false,
            disk: false,
            quick_seconds: 30,
        },
        game_exe: None,
        app_name: None,
        videos: PathBuf::from("/v"),
        socket: PathBuf::from("/r/share/gsr.sock"),
        vulkan: true,
    }
}

#[test]
fn keep_is_one_of_the_five() {
    for m in [1, 3, 5, 15, 30] {
        assert_eq!(keep_minutes(m), m);
    }
    assert_eq!(keep_minutes(0), 5);
    assert_eq!(keep_minutes(7), 5);
}

#[test]
fn lengths_stop_at_the_kept_time() {
    assert_eq!(lengths_for(60).len(), 3);
    assert_eq!(lengths_for(300).last().unwrap().0, 300);
    assert_eq!(lengths_for(1800).len(), 7);
}

#[test]
fn args_for_the_default() {
    let a = args(&plan());
    let t = a.join(" ");
    assert_eq!(
        t,
        "-w DP-1 -f 60 -c mp4 -k hevc_vulkan -bm cbr -q 20000 -s 1920x1080 -r 300 -replay-storage ram -a default_output \
         -o /v/Foyer/.incoming -ro /v/Foyer/.incoming -ipc /r/share/gsr.sock"
    );
}

#[test]
fn args_disk_standard_retry_and_no_sound() {
    let mut p = plan();
    p.settings.keep_minutes = 15;
    p.settings.high = false;
    p.settings.sound = Sound::None;
    p.vulkan = false;
    let t = args(&p).join(" ");
    assert!(t.contains("-k hevc -bm"));
    assert!(t.contains("-q 12000 -s 1920x1080 -r 900 -replay-storage disk"));
    assert!(!t.contains("-a "));
}

#[test]
fn the_picture_size_is_1080p_until_another_is_chosen() {
    let mut c = Config::default();
    assert_eq!(settings(&c, None).size, Size::P1080);
    for (word, size, limit) in [
        ("1080", Size::P1080, "1920x1080"),
        ("1440", Size::P1440, "2560x1440"),
        ("4k", Size::P4k, "3840x2160"),
    ] {
        c.share_size = word.into();
        let mut p = plan();
        p.settings = settings(&c, None);
        assert_eq!(p.settings.size, size);
        assert_eq!(size.word(), word);
        let a = args(&p);
        let at = a.iter().position(|x| x == "-s").unwrap();
        assert_eq!(a[at + 1], limit);
    }
    c.share_size = "8k".into();
    assert_eq!(settings(&c, None).size, Size::P1080, "an unknown word");
}

#[test]
fn the_ring_goes_to_disk_when_asked_whatever_the_length() {
    let mut p = plan();
    p.settings.disk = true;
    assert!(args(&p).join(" ").contains("-r 300 -replay-storage disk"));
    p.settings.disk = false;
    p.settings.keep_minutes = 1;
    assert!(args(&p).join(" ").contains("-r 60 -replay-storage ram"));
    assert!(!p.settings.on_disk());
    p.settings.keep_minutes = 15;
    assert!(p.settings.on_disk());
    let mut c = Config::default();
    assert!(!settings(&c, None).disk);
    c.share_ring = "disk".into();
    assert!(settings(&c, None).disk);
    c.share_ring = "memory".into();
    assert!(!settings(&c, None).disk);
}

#[test]
fn the_quick_save_length_is_one_of_the_rows_within_what_is_kept() {
    assert_eq!(quick_seconds(30, 300), 30);
    assert_eq!(quick_seconds(0, 300), 30);
    assert_eq!(quick_seconds(45, 300), 30);
    assert_eq!(quick_seconds(600, 300), 300);
    assert_eq!(quick_seconds(300, 60), 60);
    assert_eq!(quick_seconds(5, 60), 15);
    let mut c = Config::default();
    assert_eq!(settings(&c, None).quick_seconds, 30);
    c.share_quick_seconds = 60;
    assert_eq!(settings(&c, None).quick_seconds, 60);
    c.share_keep_minutes = 1;
    c.share_quick_seconds = 180;
    assert_eq!(settings(&c, None).quick_seconds, 60);
}

#[test]
fn audio_choices() {
    assert_eq!(
        audio_source(Sound::All, false, None, None).as_deref(),
        Some("default_output")
    );
    assert_eq!(
        audio_source(Sound::Game, false, Some("a.exe"), None).as_deref(),
        Some("app:a.exe")
    );
    assert_eq!(
        audio_source(Sound::Game, false, None, None).as_deref(),
        Some("default_output")
    );
    assert_eq!(
        audio_source(Sound::All, true, None, None).as_deref(),
        Some("default_output|default_input")
    );
    assert_eq!(
        audio_source(Sound::None, true, None, None).as_deref(),
        Some("default_input")
    );
    assert_eq!(audio_source(Sound::None, false, None, None), None);
    // the stream's own name joins the .exe in one track; the same name twice (as Wine names it) once
    assert_eq!(
        audio_source(Sound::Game, false, Some("a.exe"), Some("Some Game")).as_deref(),
        Some("app:a.exe|app:Some Game")
    );
    assert_eq!(
        audio_source(Sound::Game, true, None, Some("Some Game")).as_deref(),
        Some("app:Some Game|default_input")
    );
    assert_eq!(
        audio_source(Sound::Game, false, Some("a.exe"), Some("A.EXE")).as_deref(),
        Some("app:a.exe")
    );
    assert_eq!(
        audio_source(Sound::All, false, Some("a.exe"), Some("x")).as_deref(),
        Some("default_output")
    );
    // the bar parts the sources: a name with one is made plain
    assert_eq!(
        audio_source(Sound::Game, false, None, Some("A|B")).as_deref(),
        Some("app:A B")
    );
}

#[test]
fn the_app_name_comes_from_the_games_streams() {
    let clients = r#"[
        {"index": 40, "properties": {"application.process.id": "100", "application.name": "Wine Game"}},
        {"index": 41, "properties": {"application.process.id": "7", "application.name": "Spotify"}}
    ]"#;
    let sinks = r#"[
        {"index": 9, "client": 41, "properties": {"application.name": "Spotify"}},
        {"index": 10, "client": 40, "properties": {"application.process.id": "100"}}
    ]"#;
    assert_eq!(
        app_name_from_pactl(clients, sinks, &[100, 101]).as_deref(),
        Some("Wine Game")
    );
    assert_eq!(
        app_name_from_pactl(clients, sinks, &[7]).as_deref(),
        Some("Spotify")
    );
    assert_eq!(app_name_from_pactl(clients, sinks, &[5]), None);
    // a stream that names its own process and name
    let sinks2 = r#"[{"index": 3, "client": 99, "properties": {"application.process.id": 100, "application.name": "Own Name"}}]"#;
    assert_eq!(
        app_name_from_pactl("[]", sinks2, &[100]).as_deref(),
        Some("Own Name")
    );
    assert_eq!(app_name_from_pactl("nope", sinks, &[100]), None);
    assert_eq!(app_name_from_pactl(clients, "[]", &[100]), None);
}

#[test]
fn a_silent_recorder_is_told_after_three_misses_and_recovers() {
    let up = Recorder::Running(Status::default());
    let (r, m) = after_poll(&up, 0, None, false);
    assert_eq!((&r, m), (&up, 1));
    let (r, m) = after_poll(&r, m, None, false);
    let (r, m) = after_poll(&r, m, None, false);
    assert_eq!((&r, m), (&Recorder::Silent, 3));
    let (r, m) = after_poll(&r, m, Some(Status::default()), false);
    assert_eq!((&r, m), (&up, 0));
    // a miss while a clip is being written does not count; a starting recorder gets longer
    assert_eq!(after_poll(&up, 2, None, true), (up.clone(), 2));
    assert_eq!(
        after_poll(&Recorder::Starting, MISSES_STARTING - 2, None, false),
        (Recorder::Starting, MISSES_STARTING - 1)
    );
    assert_eq!(
        after_poll(&Recorder::Starting, MISSES_STARTING - 1, None, false),
        (Recorder::Silent, MISSES_STARTING)
    );
}

#[test]
fn exe_names() {
    assert_eq!(
        exe_from_cmdline(b"Z:\\games\\Foo\\Foo.EXE\0-x").as_deref(),
        Some("Foo.EXE")
    );
    assert_eq!(exe_from_cmdline(b"/usr/bin/bash\0a.exe").as_deref(), None);
    assert_eq!(exe_from_cmdline(b"").as_deref(), None);
    assert_eq!(exe_from_cmdline(b".exe\0").as_deref(), None);
}

#[test]
fn settings_per_game() {
    let mut c = Config::default();
    assert!(
        !settings(&c, Some("g")).enabled,
        "nothing is recorded unasked"
    );
    c.share_recording = true;
    assert!(settings(&c, Some("g")).enabled);
    c.share_for.insert("g".into(), "off".into());
    assert!(!settings(&c, Some("g")).enabled);
    assert!(settings(&c, Some("h")).enabled);
    c.share_recording = false;
    assert!(!settings(&c, None).enabled);
    c.share_for.insert("h".into(), "on".into());
    assert!(settings(&c, Some("h")).enabled);
    c.share_keep_minutes = 9;
    c.share_quality = "standard".into();
    c.share_sound = "game".into();
    let s = settings(&c, None);
    assert_eq!((s.keep_minutes, s.high, s.sound), (5, false, Sound::Game));
}

#[test]
fn names_are_made_safe() {
    assert_eq!(sanitize("A/B: C"), "A B: C");
    assert_eq!(sanitize("  \u{7}\n "), "Game");
    assert_eq!(sanitize(""), "Game");
    assert_eq!(sanitize("..hidden"), "hidden");
    assert_eq!(sanitize(&"x".repeat(150)).chars().count(), 100);
    assert_eq!(sanitize("a\tb"), "a b");
    // a long name in a wide script is cut on a character so the file name fits the file system
    let wide = sanitize(&"\u{9f8d}".repeat(90));
    assert!(
        wide.len() <= NAME_BYTES && wide.len() >= NAME_BYTES - 3,
        "{}",
        wide.len()
    );
    assert_eq!(wide.chars().count(), 40);
    assert_eq!(sanitize("Trailing dots..."), "Trailing dots");
    assert_eq!(sanitize(". .x"), "x");
    assert_eq!(sanitize("A. ."), "A");
    assert_eq!(sanitize("Half: Life"), "Half: Life");
}

#[test]
fn stamp_has_the_shape() {
    let s = stamp_now();
    assert_eq!(s.len(), 19);
    assert_eq!(&s[4..5], "-");
    assert_eq!(&s[10..11], " ");
    assert_eq!(&s[13..14], "-");
}

#[test]
fn collisions_get_numbers() {
    let d = std::env::temp_dir().join(format!("lco-share-t-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p1 = target_path(&d, "My Game", "2026-12-21 10-00-00", "png");
    assert_eq!(p1, d.join("Foyer/My Game/My Game 2026-12-21 10-00-00.png"));
    std::fs::create_dir_all(p1.parent().unwrap()).unwrap();
    std::fs::write(&p1, b"x").unwrap();
    let p2 = target_path(&d, "My Game", "2026-12-21 10-00-00", "png");
    assert!(p2.to_string_lossy().ends_with("10-00-00 (2).png"));
    std::fs::write(&p2, b"x").unwrap();
    let p3 = target_path(&d, "My Game", "2026-12-21 10-00-00", "png");
    assert!(p3.to_string_lossy().ends_with("10-00-00 (3).png"));
    // the move
    let src = d.join("in.mp4");
    std::fs::write(&src, b"clip").unwrap();
    let to = d.join("Foyer/New/clip.mp4");
    move_file(&src, &to).unwrap();
    assert!(!src.exists());
    assert_eq!(std::fs::read(&to).unwrap(), b"clip");
    // a move that fails leaves nothing under the new name, no half file either
    let to2 = d.join("Foyer/New/none.mp4");
    assert!(move_file(&d.join("missing.mp4"), &to2).is_err());
    assert!(!to2.exists() && !to2.with_extension("part").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn user_dirs_read() {
    let home = Path::new("/home/u");
    let conf = "XDG_PICTURES_DIR=\"$HOME/Bilder\"\nXDG_VIDEOS_DIR=\"/mnt/v\"\n";
    assert_eq!(
        user_dirs_from(conf, home),
        (PathBuf::from("/home/u/Bilder"), PathBuf::from("/mnt/v"))
    );
    assert_eq!(
        user_dirs_from("", home),
        (
            PathBuf::from("/home/u/Pictures"),
            PathBuf::from("/home/u/Videos")
        )
    );
}

#[test]
fn status_text() {
    let s = parse_status(r#"{"paused":true,"recording":false,"recording_seconds":0,"recorded_seconds":12.5,"replay_seconds":302}"#)
        .unwrap();
    assert!(s.paused && !s.recording);
    assert_eq!(s.recorded_seconds, 12.5);
    assert_eq!(s.replay_seconds, 302.0);
    assert!(parse_status("nope").is_none());
    assert!(parse_status("3").is_none());
}

fn running(rec: bool) -> Recorder {
    Recorder::Running(Status {
        recording: rec,
        recording_seconds: 133.4,
        recorded_seconds: 100.0,
        replay_seconds: 302.0,
        ..Default::default()
    })
}

fn state(r: Recorder) -> State {
    State {
        game: true,
        recorder: r,
        kept_seconds: 300,
        overlay: true,
        fallback_shot: true,
    }
}

#[test]
fn menu_is_three_rows_and_the_options() {
    let ids = |v: &[Row]| v.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    let m = menu(&state(running(false)));
    assert_eq!(ids(&m.top), ["share.shot", "share.save", "nav.captures"]);
    assert_eq!(
        ids(&m.options),
        [
            "share.save.15",
            "share.save.30",
            "share.save.60",
            "share.save.180",
            "share.save.300",
            "share.save.900"
        ]
    );
    assert_eq!(m.top[1].label, "Save gameplay");
    assert_eq!(m.top[1].hint, "");
    assert!(m.top.iter().chain(&m.options[..5]).all(|r| r.enabled));
    // a running recording is told on the row
    let m = menu(&state(running(true)));
    assert_eq!(m.top[1].hint, "Recording \u{b7} 2:13");
}

#[test]
fn fifteen_minutes_are_always_in_the_list_and_work_once_they_are_kept() {
    let of = |kept: u32| {
        let mut s = state(running(false));
        s.kept_seconds = kept;
        menu(&s).options
    };
    for (kept, why) in [(60, "Only 1 min"), (180, "Only 3 min"), (300, "Only 5 min")] {
        let o = of(kept);
        let last = o.last().unwrap();
        assert_eq!(
            (last.id.as_str(), last.label.as_str(), last.hint.as_str()),
            ("share.save.900", "Save the last 15 minutes", why)
        );
        assert!(!last.enabled);
    }
    for kept in [900, 1800] {
        let o = of(kept);
        let m15: Vec<_> = o.iter().filter(|r| r.id == "share.save.900").collect();
        assert_eq!(m15.len(), 1);
        assert!(m15[0].enabled && m15[0].hint.is_empty());
        assert_eq!(m15[0].label, "Save the last 15 minutes");
        assert_eq!(o.iter().any(|r| r.id == "share.save.1800"), kept == 1800);
    }
    // with no recorder the reason is the same for every length, and the row that opens them is off
    let o = menu(&state(Recorder::Off));
    assert_eq!(o.options.last().unwrap().hint, "Recording is off");
    assert!(!o.top[1].enabled);
}

#[test]
fn a_theme_without_the_dropdown_keeps_every_row_in_the_tab() {
    let st = state(running(false));
    assert_eq!(menu_for(&st, true), menu(&st));
    let old = menu_for(&st, false);
    assert_eq!(old.top, rows(&st));
    assert!(old.options.is_empty());
    assert!(old.top.iter().all(|r| r.id != SAVE_ROW));
    let mut none = st;
    none.game = false;
    assert_eq!(menu_for(&none, false), Menu::default(), "no game, no tab");
}

#[test]
fn menu_without_a_recorder_or_a_game() {
    let m = menu(&state(Recorder::Off));
    assert_eq!(m.top[1].hint, "Recording is off");
    assert!(!m.top[1].enabled, "nothing in it can be chosen");
    assert!(m.top[0].enabled && m.top[2].enabled);
    let mut s = state(Recorder::Off);
    s.game = false;
    assert_eq!(menu(&s), Menu::default());
    // the words stand beside the row's name: none longer than "Recording is off", or they are cut
    for (r, words) in [
        (Recorder::NotInstalled, "Not installed"),
        (Recorder::Starting, "Starting ..."),
        (Recorder::Failed, "Could not start"),
        (Recorder::Silent, "Not answering"),
    ] {
        let m = menu(&state(r));
        assert_eq!(m.top[1].hint, words);
        assert!(m.top[0].enabled || m.top[0].hint == words);
    }
    for (secs, words) in [
        (5999.0, "Recording \u{b7} 99:59"),
        (6000.0, "Rec \u{b7} 100:00"),
    ] {
        let mut r = running(true);
        if let Recorder::Running(s) = &mut r {
            s.recording_seconds = secs;
        }
        assert_eq!(menu(&state(r)).top[1].hint, words);
    }
}

#[test]
fn rows_when_running() {
    let r = rows(&state(running(false)));
    let ids: Vec<_> = r.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "share.shot",
            "share.save.15",
            "share.save.30",
            "share.save.60",
            "share.save.180",
            "share.save.300",
            "share.save.900",
            "nav.captures"
        ]
    );
    assert!(r.iter().all(|x| x.enabled == (x.id != "share.save.900")));
    assert_eq!(r[3].label, "Save the last minute");
}

#[test]
fn rows_when_not_running() {
    let r = rows(&state(Recorder::Off));
    assert!(r[0].enabled, "the screenshot falls back");
    assert!(!r[1].enabled);
    assert_eq!(r[1].hint, "Recording is off");
    assert!(r.last().unwrap().enabled);
    let mut s = state(Recorder::Off);
    s.fallback_shot = false;
    assert!(!rows(&s)[0].enabled);
    let r = rows(&state(Recorder::NotInstalled));
    assert!(!r[0].enabled);
    assert_eq!(r[0].hint, "The recorder is not installed");
    assert_eq!(rows(&state(Recorder::Starting))[2].hint, "Starting ...");
    assert_eq!(
        rows(&state(Recorder::Failed))[2].hint,
        "Recording could not start"
    );
    assert_eq!(
        rows(&state(Recorder::Silent))[2].hint,
        "The recorder is not answering"
    );
    let mut s = state(Recorder::Off);
    s.game = false;
    assert!(rows(&s).is_empty());
    let mut s = state(running(false));
    s.kept_seconds = 60;
    assert_eq!(rows(&s).len(), 1 + 3 + 2);
}

#[test]
fn clip_words() {
    assert_eq!(toast_clip(30, 100.0), "Saved the last 30 seconds");
    assert_eq!(toast_clip(300, 70.0), "Saved the last minute");
    assert_eq!(toast_clip(30, 8.0), "Clip saved");
    assert_eq!(toast_clip(900, 2000.0), "Saved the last 15 minutes");
    assert_eq!(toast_recording(133.0), "Recording saved (2:13)");
    assert_eq!(save_seconds("share.save.180"), Some(180));
    assert_eq!(save_seconds("share.shot"), None);
}

#[test]
fn the_client_talks_to_a_fake_recorder() {
    let d = std::env::temp_dir().join(format!("lco-share-sock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let sock = d.join("gsr.sock");
    let l = UnixListener::bind(&sock).unwrap();
    let h = std::thread::spawn(move || {
        for _ in 0..3 {
            let (s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            let v: serde_json::Value = serde_json::from_str(&line).unwrap();
            let mut s = s;
            let reply = match v["name"].as_str().unwrap() {
                "status" => {
                    r#"{"id":1,"result":"ok","data":"{\"paused\":false,\"recording\":true,\"recording_seconds\":3,\"recorded_seconds\":40,\"replay_seconds\":302}"}"#
                }
                "save-replay" => {
                    assert_eq!(v["data"]["seconds"], 30);
                    r#"{"id":1,"result":"ok","data":"/x/Replay_1.mp4"}"#
                }
                _ => r#"{"id":1,"result":"error","data":"no frame held"}"#,
            };
            s.write_all(format!("{reply}\n").as_bytes()).unwrap();
        }
    });
    let t = Duration::from_secs(2);
    let st = status(&sock, t).unwrap();
    assert!(st.recording && st.recorded_seconds == 40.0);
    assert_eq!(
        call(
            &sock,
            "save-replay",
            Some(serde_json::json!({"seconds": 30})),
            t
        )
        .unwrap(),
        "/x/Replay_1.mp4"
    );
    assert_eq!(
        call(&sock, "screenshot", Some(serde_json::json!("/x.png")), t).unwrap_err(),
        "no frame held"
    );
    h.join().unwrap();
    assert!(call(&d.join("none.sock"), "status", None, t).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

/// A recorder at `sock` that answers `set-paused` with `answer(data)` (what it returns is the reply's result and data),
/// for `n` requests; the data it was sent.
fn pausing(
    sock: &std::path::Path,
    n: usize,
    answer: fn(&serde_json::Value) -> (&'static str, &'static str),
) -> std::thread::JoinHandle<Vec<serde_json::Value>> {
    let l = UnixListener::bind(sock).unwrap();
    std::thread::spawn(move || {
        (0..n)
            .map(|_| {
                let (mut s, _) = l.accept().unwrap();
                let mut line = String::new();
                BufReader::new(s.try_clone().unwrap())
                    .read_line(&mut line)
                    .unwrap();
                let v: serde_json::Value = serde_json::from_str(&line).unwrap();
                assert_eq!(v["name"], "set-paused");
                let (result, data) = answer(&v["data"]);
                let r = serde_json::json!({"id": 1, "result": result, "data": data});
                s.write_all(format!("{r}\n").as_bytes()).unwrap();
                v["data"].clone()
            })
            .collect()
    })
}

#[test]
fn a_pause_without_a_trace_is_asked_for_and_an_older_recorder_is_paused_plainly() {
    let d = tempfile::tempdir().unwrap();
    // one that knows the two steps
    let sock = d.path().join("new.sock");
    let h = pausing(&sock, 3, |data| match data.as_str() {
        Some("settle") => ("ok", "settled in 68 ms"),
        Some("join") => ("ok", "ready in 23 ms"),
        _ => ("error", "not that"),
    });
    assert_eq!(pause_step(&sock, true).unwrap(), "settled in 68 ms");
    assert_eq!(pause_step(&sock, false).unwrap(), "ready in 23 ms");
    assert_eq!(
        call(&sock, "set-paused", Some(true.into()), STEP_WAIT),
        Err("not that".into())
    );
    assert_eq!(
        h.join().unwrap(),
        ["settle".into(), "join".into(), serde_json::json!(true)]
    );
    // one from before: it says what it wants to hear, and hears that
    let sock = d.path().join("old.sock");
    let h = pausing(&sock, 4, |data| match data.as_bool() {
        Some(_) => ("ok", ""),
        None => (
            "error",
            "expected 'data' to be true to pause or false to unpause",
        ),
    });
    assert_eq!(pause_step(&sock, true).unwrap(), "plainly");
    assert_eq!(pause_step(&sock, false).unwrap(), "plainly");
    let sent: Vec<serde_json::Value> =
        vec!["settle".into(), true.into(), "join".into(), false.into()];
    assert_eq!(h.join().unwrap(), sent);
    // no other error is taken for an old recorder, and none at all is an error
    let sock = d.path().join("odd.sock");
    let h = pausing(&sock, 1, |_| ("error", "nothing is recorded"));
    assert_eq!(pause_step(&sock, true), Err("nothing is recorded".into()));
    h.join().unwrap();
    assert!(pause_step(&d.path().join("none.sock"), true).is_err());
}

#[test]
fn a_silent_recorder_times_out() {
    let d = std::env::temp_dir().join(format!("lco-share-silent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let sock = d.join("s.sock");
    let l = UnixListener::bind(&sock).unwrap();
    let h = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        std::thread::sleep(Duration::from_millis(400));
        drop(s);
    });
    let e = call(&sock, "status", None, Duration::from_millis(100)).unwrap_err();
    assert!(e.starts_with("read"), "{e}");
    h.join().unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_sweep_recovers_clips_removes_empties_and_old_rings_inside_incoming_only() {
    use std::time::{Duration, SystemTime};
    let v = std::env::temp_dir().join(format!("lco-share-sweep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&v);
    let inc = incoming_dir(&v);
    std::fs::create_dir_all(&inc).unwrap();
    for f in ["Replay_1.mp4", "Video_2.mp4", "keep.mp4", "Replay_3.txt"] {
        std::fs::write(inc.join(f), b"x").unwrap();
    }
    std::fs::write(inc.join("Replay_0.mp4"), b"").unwrap();
    let ring = inc.join("gsr-replay-2026-12-22_04-00-00.gsr");
    std::fs::create_dir_all(&ring).unwrap();
    std::fs::write(ring.join("Replay_1.gsr"), b"chunk").unwrap();
    std::fs::create_dir_all(inc.join("other.dir")).unwrap();
    // look-alikes that are no clip and no ring: a folder with a clip's name, a plain file with a ring's name, a link
    std::fs::create_dir_all(inc.join("Replay_7.mp4")).unwrap();
    std::fs::write(inc.join("gsr-replay-x.gsr"), b"not a folder").unwrap();
    std::os::unix::fs::symlink(inc.join("keep.mp4"), inc.join("Replay_8.mp4")).unwrap();
    // clips outside .incoming are never touched
    std::fs::create_dir_all(v.join("Foyer/Game")).unwrap();
    std::fs::write(v.join("Foyer/Game/Replay_9.mp4"), b"mine").unwrap();
    std::fs::write(v.join("Replay_9.mp4"), b"mine").unwrap();
    // the recovered folder already holds a clip of the same name
    let rec = recovered_dir(&v);
    std::fs::create_dir_all(&rec).unwrap();
    std::fs::write(rec.join("Replay_1.mp4"), b"old").unwrap();
    // nothing is older than the epoch
    assert_eq!(sweep_incoming(&v, SystemTime::UNIX_EPOCH), Swept::default());
    let later = SystemTime::now() + Duration::from_secs(60);
    let done = sweep_incoming(&v, later);
    assert_eq!(
        done,
        Swept {
            recovered: 2,
            removed: 1,
            rings: 1
        }
    );
    assert!(done.any());
    assert!(inc.join("keep.mp4").exists() && inc.join("Replay_3.txt").exists());
    assert!(inc.join("other.dir").is_dir());
    assert!(inc.join("Replay_7.mp4").is_dir() && inc.join("gsr-replay-x.gsr").is_file());
    assert!(
        inc.join("Replay_8.mp4")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(v.join("Foyer/Game/Replay_9.mp4").exists() && v.join("Replay_9.mp4").exists());
    assert!(!inc.join("Replay_1.mp4").exists() && !inc.join("Replay_0.mp4").exists());
    assert!(!ring.exists());
    assert_eq!(std::fs::read(rec.join("Replay_1.mp4")).unwrap(), b"old");
    assert_eq!(std::fs::read(rec.join("Replay_1 (2).mp4")).unwrap(), b"x");
    assert_eq!(std::fs::read(rec.join("Video_2.mp4")).unwrap(), b"x");
    // a second sweep finds nothing
    assert_eq!(sweep_incoming(&v, later), Swept::default());
    let _ = std::fs::remove_dir_all(&v);
}

#[test]
fn the_incoming_hold_is_one_at_a_time_and_let_go_on_drop() {
    use std::time::{Duration, SystemTime};
    let v = std::env::temp_dir().join(format!("lco-share-hold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&v);
    let first = hold_incoming(&v).expect("free");
    assert!(incoming_dir(&v).join(".lock").exists());
    assert!(hold_incoming(&v).is_none(), "held by the first");
    drop(first);
    let again = hold_incoming(&v);
    assert!(again.is_some());
    // the lock file is no clip and no ring: a sweep leaves it
    assert_eq!(
        sweep_incoming(&v, SystemTime::now() + Duration::from_secs(60)),
        Swept::default()
    );
    assert!(incoming_dir(&v).join(".lock").exists());
    drop(again);
    let _ = std::fs::remove_dir_all(&v);
}

#[test]
fn the_other_monitor_is_taken_from_the_recorders_complaint() {
    let tail = "gsr warning: failed to find the gpu that the monitor \"DP-2\" is connected to | gsr error: display \
                \"DP-2\" not found, expected one of: |   \"screen\" |   \"DP-1\"    (1440x2560+0+0)";
    assert!(monitor_missing(tail));
    assert_eq!(other_monitor(tail, "DP-2").as_deref(), Some("DP-1"));
    // the last complaint counts: the log holds the earlier starts too
    let twice = format!("{tail} | {tail}");
    assert_eq!(other_monitor(&twice, "DP-2").as_deref(), Some("DP-1"));
    // where it doesn't go through the kernel it offers one more way of its own
    let direct = "display \"DP-2\" not found, expected one of: |   \"screen\" |   \"screen-direct\" |   \
                  \"DP-1\"    (1440x2560+0+0)";
    assert_eq!(other_monitor(direct, "DP-2").as_deref(), Some("DP-1"));
    // two others: no guess
    let two = "display \"DP-3\" not found, expected one of: |   \"screen\" |   \"DP-1\"    (1440x2560+0+0) |   \
               \"DP-2\"    (2560x1440+1440+0)";
    assert_eq!(other_monitor(two, "DP-3"), None);
    // only the one asked for: no other
    let same = "display \"DP-2\" not found, expected one of: |   \"screen\" |   \"DP-2\"    (2560x1440+0+0)";
    assert_eq!(other_monitor(same, "DP-2"), None);
    assert!(!monitor_missing("gsr error: something else"));
    assert_eq!(other_monitor("gsr error: something else", "DP-2"), None);
}

#[test]
fn the_clip_wait_grows_with_the_length_and_stops_at_three_minutes() {
    use std::time::Duration;
    assert_eq!(act::save_wait(30), Duration::from_secs(23));
    assert_eq!(act::save_wait(300), Duration::from_secs(50));
    assert_eq!(act::save_wait(1800), Duration::from_secs(180));
}

#[test]
fn a_helper_of_another_version_is_told_from_other_failures() {
    let tail = "gsr info: replacing file-backed unix domain socket with socketpair | gsr error: \
                gsr_kms_client_replace_connection: gsr-kms-server speaks no protocol version that is known here (6 to 8), \
                it is from another version of gpu screen recorder";
    assert!(helper_unknown(tail));
    assert!(!helper_unknown(
        "gsr info: using socketpair, gsr-kms-server speaks protocol version 7"
    ));
}

/// 2026-12-31: a recorder that hung in its start took no calls. Its queue was full after a few polls, and the thread that
/// was to end it waited in `connect` for ever, so Foyer never recorded again.
#[test]
fn a_call_to_a_recorder_that_hangs_comes_back() {
    let sock = std::env::temp_dir().join(format!("lco-share-hang-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&sock);
    let l = UnixListener::bind(&sock).unwrap();
    // the recorder's own queue is this short; nobody ever accepts
    // SAFETY: listen(2) again on an open socket only changes the length of its queue.
    assert_eq!(
        unsafe { libc::listen(std::os::fd::AsRawFd::as_raw_fd(&l), 2) },
        0
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let s = sock.clone();
    std::thread::spawn(move || {
        let wait = Duration::from_millis(60);
        let mut full = 0;
        let mut waiting = Vec::new();
        for _ in 0..8 {
            // what waits in the queue stays there, as with the polls of a recorder that never looks
            match connect(&s, wait) {
                Ok(c) => waiting.push(c),
                Err(_) => full += 1,
            }
        }
        let _ = tx.send((full, call(&s, "stop", None, wait), status(&s, wait)));
    });
    let (full, stop, status) = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("a call to a hung recorder never came back");
    assert!(full > 0, "the queue never filled, so this proves nothing");
    assert!(stop.is_err() && status.is_err());
    drop(l);
    let _ = std::fs::remove_file(&sock);
}

/// Recorders that hung on 2026-12-31 were still there a day later: no start of Foyer ended them.
#[test]
fn a_recorder_whose_foyer_is_gone_is_ended_and_one_of_a_living_foyer_is_not() {
    use std::process::{Command, Stdio};
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("gsr.sock");
    // named as the recorder, and as deaf as one that hangs
    let line = format!(
        "exec -a /x/gpu-screen-recorder sh -c 'trap \"\" TERM; read x' gsr -w DP-2 -ipc {}",
        sock.display()
    );
    let start = |sh: &Path, line: &str| loop {
        let c = Command::new(sh)
            .args(["-c", line])
            .stdin(Stdio::piped())
            .spawn();
        match c {
            // (another test that starts a program at this moment may still hold the file)
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(10))
            }
            c => break c.unwrap(),
        }
    };
    let seen = |n: usize| {
        for _ in 0..200 {
            if left_behind(&sock).len() == n {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    };
    let bash = Path::new("/bin/bash");
    let foyer = t.path().join("lutris-console");
    std::fs::copy(bash, &foyer).unwrap();
    let mut living = start(&foyer, &format!("({line}) <&0 & wait"));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(left_behind(&sock), []);
    let mut hangs = start(bash, &line);
    assert!(seen(1));
    assert_eq!(left_behind(&sock)[0].0, hangs.id());
    // another Foyer's (another socket) is not looked at
    assert_eq!(
        end_left_behind(&t.path().join("other.sock"), Duration::ZERO),
        0
    );
    assert_eq!(end_left_behind(&sock, Duration::from_millis(20)), 1);
    assert!(!hangs.wait().unwrap().success());
    // the other one goes on, until its Foyer is gone too
    assert_eq!(left_behind(&sock), []);
    // (what it reads from stays open: it is not to end by itself)
    let _open = living.stdin.take();
    living.kill().unwrap();
    living.wait().unwrap();
    assert!(seen(1), "it was there all the time");
    assert_eq!(end_left_behind(&sock, Duration::ZERO), 1);
    assert!(seen(0));
}
