use super::*;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-core-caps-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(path: &Path, bytes: &[u8], secs: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

/// A local-clock moment, so the tests do not depend on the time zone of the machine.
fn local(y: i32, mo: i32, d: i32, h: i32, mi: i32) -> SystemTime {
    // SAFETY: mktime reads and normalises the zeroed tm owned here
    let t = unsafe {
        let mut tm: nix::libc::tm = std::mem::zeroed();
        tm.tm_year = y - 1900;
        tm.tm_mon = mo - 1;
        tm.tm_mday = d;
        tm.tm_hour = h;
        tm.tm_min = mi;
        tm.tm_isdst = -1;
        nix::libc::mktime(&mut tm)
    };
    UNIX_EPOCH + Duration::from_secs(t as u64)
}

fn have(tool: &str) -> bool {
    Command::new(tool)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn cap(path: &str, kind: Kind, when: SystemTime) -> Capture {
    Capture {
        path: PathBuf::from(path),
        kind,
        game: "G".into(),
        when,
        len: None,
        size: 10,
    }
}

#[test]
fn scan_orders_newest_first_and_skips_dot_folders() {
    let d = tmp("scan");
    let (pic, vid, cache) = (d.join("Pictures"), d.join("Videos"), d.join("cache"));
    put(&pic.join("Foyer/Alpha/a1.png"), b"x", 1000);
    put(&pic.join("Foyer/Alpha/a2.JPG"), b"x", 3000);
    put(&pic.join("Foyer/Alpha/notes.txt"), b"x", 9000);
    put(&pic.join("Foyer/Alpha/.hidden.png"), b"x", 9000);
    put(&pic.join("Foyer/.incoming/i.png"), b"x", 9000);
    put(&vid.join("Foyer/Beta/b1.mp4"), b"xyz", 2000);
    put(&vid.join("Foyer/Beta/b2.mkv"), b"xyz", 4000);
    put(&vid.join("Foyer/Beta/pic.png"), b"x", 9000); // a picture in the videos root is not a capture
    put(&vid.join("Foyer/.recovered/r.mp4"), b"x", 9000);
    put(&vid.join("Foyer/Beta/b3.mp4.part"), b"x", 9000); // a clip still being written
    put(&vid.join("Foyer/Recovered/r1.mp4"), b"x", 500); // a rescued clip is one like any other
    put(&vid.join("Foyer/Beta/.incoming/x.mp4"), b"x", 9000);
    put(&vid.join("Stray/c.mp4"), b"x", 9000);
    std::os::unix::fs::symlink(
        pic.join("Foyer/Alpha/a1.png"),
        pic.join("Foyer/Alpha/link.png"),
    )
    .unwrap();
    let all = scan_with(&pic, &vid, None, 30, &cache);
    let names: Vec<_> = all
        .iter()
        .map(|c| c.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["b2.mkv", "a2.JPG", "b1.mp4", "a1.png", "r1.mp4"]);
    assert_eq!(all[0].game, "Beta");
    assert_eq!(all[0].kind, Kind::Clip);
    assert_eq!(all[0].size, 3);
    assert_eq!(all[1].kind, Kind::Shot);
    assert_eq!(scan_with(&pic, &vid, None, 2, &cache).len(), 2);
    // one game: its pictures and its clips, by the whole name of the folder
    let of = |g: &str| scan_with(&pic, &vid, Some(g), 30, &cache);
    assert!(of("Beta").iter().all(|c| c.game == "Beta") && of("Beta").len() == 2);
    assert_eq!(of("Alpha").len(), 2);
    assert!(of("Alph").is_empty() && of("").is_empty() && of("..").is_empty());
    assert!(scan_with(&d.join("none"), &d.join("none2"), None, 5, &cache).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ids_are_stable_and_change_with_the_file() {
    let t = UNIX_EPOCH + Duration::from_secs(5);
    let a = cap("/x/a.png", Kind::Shot, t);
    assert_eq!(id(&a), id(&a.clone()));
    assert_eq!(id(&a).len(), 32);
    assert!(id(&a).bytes().all(|b| b.is_ascii_hexdigit()));
    let mut b = a.clone();
    b.size = 11;
    assert_ne!(id(&a), id(&b));
    let mut c = a.clone();
    c.when = t + Duration::from_secs(1);
    assert_ne!(id(&a), id(&c));
    assert_ne!(id(&a), id(&cap("/x/b.png", Kind::Shot, t)));
    let list = vec![a.clone(), b.clone()];
    assert_eq!(find(&list, &id(&b)), Some(&b));
    assert_eq!(find(&list, "nope"), None);
}

#[test]
fn words_with_a_frozen_now() {
    let now = local(2026, 12, 22, 23, 57);
    assert_eq!(when_text(local(2026, 12, 22, 23, 57), now), "Today 23:57");
    assert_eq!(when_text(local(2026, 12, 22, 0, 5), now), "Today 00:05");
    assert_eq!(
        when_text(local(2026, 12, 21, 18, 2), now),
        "Yesterday 18:02"
    );
    assert_eq!(when_text(local(2026, 12, 20, 23, 57), now), "20 Dec 23:57");
    assert_eq!(when_text(local(2025, 12, 21, 23, 57), now), "21 Dec 2025");
    // yesterday across a month and a year end
    assert_eq!(
        when_text(local(2026, 11, 30, 9, 0), local(2026, 12, 1, 8, 0)),
        "Yesterday 09:00"
    );
    assert_eq!(
        when_text(local(2025, 12, 31, 9, 0), local(2026, 1, 1, 8, 0)),
        "Yesterday 09:00"
    );
    assert_eq!(length_text(Duration::from_secs(30)), "0:30");
    assert_eq!(length_text(Duration::from_millis(29_600)), "0:30");
    assert_eq!(length_text(Duration::from_secs(724)), "12:04");
    assert_eq!(length_text(Duration::from_secs(3730)), "1:02:10");
    assert_eq!(length_text(Duration::ZERO), "0:00");
    let mut clip = cap("/x/a.mp4", Kind::Clip, local(2026, 12, 22, 23, 57));
    assert_eq!(line(&clip, now), "Today 23:57");
    clip.len = Some(Duration::from_secs(30));
    assert_eq!(line(&clip, now), "Today 23:57 \u{b7} 0:30");
    let mut shot = clip.clone();
    shot.kind = Kind::Shot;
    assert_eq!(line(&shot, now), "Today 23:57");
    assert_eq!(
        empty_text(0, false),
        "Your clips and screenshots show up here."
    );
    assert_eq!(
        empty_text(0, true),
        "This game's clips and screenshots show up here."
    );
    assert_eq!(empty_text(3, true), "");
}

#[test]
fn hints_follow_the_state() {
    assert_eq!(hints(Kind::Clip, "playing")[0], ("a", "Pause"));
    assert_eq!(hints(Kind::Clip, "paused")[0], ("a", "Play"));
    assert_eq!(hints(Kind::Clip, "ended")[0], ("a", "Play"));
    let glyphs = |k, st| -> Vec<&str> { hints(k, st).iter().map(|h| h.0).collect() };
    for st in ["poster", "playing", "paused", "ended"] {
        assert_eq!(
            glyphs(Kind::Clip, st),
            ["a", "dpad-h", "lb+rb", "start", "b"]
        );
        assert_eq!(
            hints(Kind::Clip, st)[1..3],
            [("dpad-h", "Skip 5 s"), ("lb+rb", "Previous / next")]
        );
    }
    // nothing to skip in
    assert_eq!(glyphs(Kind::Clip, "failed"), ["dpad-h", "start", "b"]);
    assert_eq!(
        hints(Kind::Clip, "failed")[0],
        ("dpad-h", "Previous / next")
    );
    let s = hints(Kind::Shot, "poster");
    assert_eq!(s[0], ("dpad-h", "Previous / next"));
    assert_eq!(s.last(), Some(&("b", "Back")));
    assert!(s.iter().any(|h| h.0 == "start"));
}

#[test]
fn hints_while_the_menu_is_open() {
    assert_eq!(menu_hints(), [("a", "Select"), ("b", "Back")]);
}

#[test]
fn thumb_paths_and_seconds() {
    let a = cap("/x/a.png", Kind::Shot, UNIX_EPOCH + Duration::from_secs(5));
    let p = thumb_path(&a);
    assert_eq!(p.parent().unwrap(), thumb_dir());
    assert_eq!(
        p.file_name().unwrap().to_string_lossy(),
        format!("{}.jpg", id(&a))
    );
    assert!(thumb_dir().ends_with("lutris-console/captures"));
    assert_eq!(thumb_second(Duration::from_secs(30)), 28.0);
    assert_eq!(thumb_second(Duration::from_secs(1)), 0.0);
    assert_eq!(thumb_second(Duration::from_secs(300)), 298.0);
    assert!((thumb_second(Duration::from_secs(1000)) - 150.0).abs() < 1e-9);
}

#[test]
fn len_sidecar_is_read_back_by_scan() {
    let d = tmp("len");
    let (pic, vid, cache) = (d.join("P"), d.join("V"), d.join("cache"));
    put(&vid.join("Foyer/G/c.mp4"), b"abc", 100);
    let first = scan_with(&pic, &vid, None, 5, &cache);
    assert_eq!(first[0].len, None);
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join(format!("{}.len", id(&first[0]))), "30.500\n").unwrap();
    let again = scan_with(&pic, &vid, None, 5, &cache);
    assert_eq!(again[0].len, Some(Duration::from_millis(30_500)));
    assert_eq!(read_len(&cache, "missing"), None);
    std::fs::write(cache.join("bad.len"), "x").unwrap();
    assert_eq!(read_len(&cache, "bad"), None);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn make_thumb_of_a_png() {
    let d = tmp("png");
    let png = d.join("shot.png");
    image::RgbImage::from_pixel(1280, 720, image::Rgb([200, 30, 30]))
        .save(&png)
        .unwrap();
    let c = Capture {
        path: png.clone(),
        kind: Kind::Shot,
        game: "G".into(),
        when: SystemTime::now(),
        len: None,
        size: std::fs::metadata(&png).unwrap().len(),
    };
    let out = d.join("cache/t.jpg");
    make_thumb(&c, &out).unwrap();
    let t = image::open(&out).unwrap();
    assert_eq!((t.width(), t.height()), (320, 180));
    assert!(!d.join("cache/t.jpg.part").exists());
    // a young .part means another maker is at work; nothing is touched
    let busy = d.join("cache/b.jpg");
    std::fs::write(d.join("cache/b.jpg.part"), b"").unwrap();
    assert_eq!(make_thumb(&c, &busy), Err("busy".to_string()));
    assert!(!busy.exists());
    // an old .part is a dead maker's: taken over
    let f = std::fs::File::options()
        .write(true)
        .open(d.join("cache/b.jpg.part"))
        .unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(120))
        .unwrap();
    drop(f);
    make_thumb(&c, &busy).unwrap();
    assert!(busy.is_file());
    // a file that is no picture: an error, no .part left
    let bad = d.join("bad.png");
    std::fs::write(&bad, b"not a png").unwrap();
    let cb = Capture {
        path: bad,
        ..c.clone()
    };
    let o2 = d.join("cache/bad.jpg");
    assert!(make_thumb(&cb, &o2).is_err());
    assert!(!o2.exists() && !d.join("cache/bad.jpg.part").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn make_thumb_of_a_clip_needs_ffmpeg() {
    if !have("ffmpeg") || !have("ffprobe") {
        eprintln!("note: ffmpeg or ffprobe not on PATH: the clip thumbnail test is skipped");
        return;
    }
    let d = tmp("clip");
    let clip = d.join("Foyer/G/c.mp4");
    std::fs::create_dir_all(clip.parent().unwrap()).unwrap();
    let made = Command::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=640x360:rate=30",
            "-t",
            "3",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(made.success());
    let len = duration(&clip).unwrap();
    assert!((len.as_secs_f64() - 3.0).abs() < 0.2, "{len:?}");
    let list = scan_with(&d.join("P"), &d, None, 5, &d.join("cache"));
    assert_eq!(list.len(), 1);
    let out = d.join("cache").join(format!("{}.jpg", id(&list[0])));
    make_thumb(&list[0], &out).unwrap();
    let t = image::open(&out).unwrap();
    assert_eq!((t.width(), t.height()), (320, 180));
    // the length sidecar was written and the next scan reads it
    let again = scan_with(&d.join("P"), &d, None, 5, &d.join("cache"));
    let l = again[0].len.unwrap();
    assert!((l.as_secs_f64() - len.as_secs_f64()).abs() < 0.01);
    assert_eq!(
        line(&again[0], SystemTime::now())
            .rsplit_once(" \u{b7} ")
            .unwrap()
            .1,
        "0:03"
    );
    // a file that is no video: an error, no .part
    let junk = d.join("Foyer/G/junk.mp4");
    std::fs::write(&junk, b"nope").unwrap();
    let cj = Capture {
        path: junk,
        size: 4,
        ..list[0].clone()
    };
    let o2 = d.join("cache/junk.jpg");
    assert!(make_thumb(&cj, &o2).is_err());
    assert!(!o2.exists() && !d.join("cache/junk.jpg.part").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn only_a_folder_of_the_captures_may_be_opened() {
    let d = tmp("folder");
    let (pics, vids) = (d.join("Pictures"), d.join("Videos"));
    let game = vids.join("Foyer/A Game");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::create_dir_all(vids.join("Other")).unwrap();
    std::fs::create_dir_all(vids.join("Foyer2")).unwrap();
    put(&game.join("a.mp4"), b"x", 1);
    let real = std::fs::canonicalize(&game).unwrap();
    // the pictures folder does not exist: that is fine
    assert_eq!(folder(&game, &pics, &vids), Some(real));
    assert!(folder(&vids.join("Foyer"), &pics, &vids).is_some());
    assert_eq!(folder(&vids, &pics, &vids), None);
    assert_eq!(folder(&vids.join("Foyer2"), &pics, &vids), None);
    assert_eq!(folder(&vids.join("Foyer/../Other"), &pics, &vids), None);
    assert_eq!(folder(&game.join("a.mp4"), &pics, &vids), None);
    assert_eq!(folder(&vids.join("Foyer/gone"), &pics, &vids), None);
    std::os::unix::fs::symlink(vids.join("Other"), vids.join("Foyer/link")).unwrap();
    assert_eq!(folder(&vids.join("Foyer/link"), &pics, &vids), None);
    let _ = std::fs::remove_dir_all(&d);
}
