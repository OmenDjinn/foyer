use super::*;
use std::sync::mpsc;

fn ask(id: i64, slug: &str) -> Ask {
    Ask {
        id,
        slug: slug.into(),
        name: slug.into(),
        service: String::new(),
        appid: String::new(),
        cover: None,
    }
}
struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("lco-heroes-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    Dir(d)
}
fn script(d: &Path, text: &str) -> Program {
    let p = d.join(PROGRAM);
    std::fs::write(&p, text).expect("a script");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("runnable");
    Program {
        path: p,
        follow: false,
        cache: None,
        look: None,
    }
}
fn picture(p: &Path, w: u32, h: u32) {
    image::RgbImage::from_pixel(w, h, image::Rgb([200, 10, 20]))
        .save(p)
        .expect("a picture");
}
fn start(d: &Path, p: Option<Program>) -> (Heroes, mpsc::Receiver<(i64, String)>) {
    start_as(Kind::Hero, d, p)
}
fn start_as(kind: Kind, d: &Path, p: Option<Program>) -> (Heroes, mpsc::Receiver<(i64, String)>) {
    let (tx, rx) = mpsc::channel();
    let h = Heroes::new(kind, d.join("out"), p, move |id, s| {
        let _ = tx.send((
            id,
            match s {
                Said::Picture(p) => format!("{}x{}", p.width(), p.height()),
                Said::Cover(a) => a.cover.map_or("none".into(), |c| {
                    format!("cover {}x{}, tile {}", c.w, c.h, a.tile.w)
                }),
                Said::Nothing => "nothing".into(),
                Said::NoKey => "no key".into(),
            },
        ));
    });
    (h, rx)
}
fn next(rx: &mpsc::Receiver<(i64, String)>) -> (i64, String) {
    rx.recv_timeout(Duration::from_secs(20)).expect("an answer")
}

#[test]
fn heroes_names_stay_in_the_folder() {
    assert_eq!(stem(&ask(1, "../../etc/passwd")), "1--etc-passwd");
    assert_eq!(stem(&ask(12, "blood-borne")), "12-blood-borne");
    assert_eq!(stem(&ask(3, &"a".repeat(300))).len(), 82);
}

#[test]
fn heroes_finds_the_program() {
    let d = dir("find");
    let (bin, home) = (d.0.join("bin"), d.0.join("mod/bin"));
    std::fs::create_dir_all(&bin).expect("a folder");
    std::fs::create_dir_all(&home).expect("a folder");
    let path = format!("relative:{}", bin.display());
    assert_eq!(find_program(&path), None);
    // the mod's `lutris` names its launcher; the program stands beside it
    let l = bin.join("lutris");
    let text = format!(
        "#!/bin/sh\nMOD_LAUNCHER='{}/lutris-steamgrid'\n",
        home.display()
    );
    std::fs::write(&l, &text).expect("a file");
    std::fs::set_permissions(&l, std::fs::Permissions::from_mode(0o755)).expect("runnable");
    assert_eq!(find_program(&path), None, "a mod without it");
    let p = script(&home, "#!/bin/sh\n").path;
    assert_eq!(find_program(&path), Some(p));
    // a plain Lutris has none
    std::fs::write(&l, "#!/usr/bin/python3\nprint()\n").expect("a file");
    assert_eq!(find_program(&path), None);
    let p = script(&bin, "#!/bin/sh\n").path;
    assert_eq!(find_program(&path), Some(p));
}

#[test]
fn heroes_unpacks_what_is_there_without_the_program() {
    let d = dir("there");
    let (h, rx) = start(&d.0, None);
    std::fs::create_dir_all(d.0.join("out")).expect("a folder");
    picture(&d.0.join("out/5-x.jpg"), 400, 130);
    picture(&d.0.join("out/6-y.jpg"), 3000, 1000);
    h.ask(ask(5, "x"), true);
    assert_eq!(next(&rx), (5, "400x130".into()));
    h.ask(ask(6, "y"), true);
    assert_eq!(next(&rx), (6, "2560x853".into()), "never wider than WIDTH");
    h.ask(ask(7, "z"), true);
    assert_eq!(next(&rx), (7, "nothing".into()));
    std::fs::write(d.0.join("out/8-w.jpg"), b"no picture").expect("a file");
    h.ask(ask(8, "w"), true);
    assert_eq!(next(&rx), (8, "nothing".into()));
}

#[test]
fn heroes_asks_the_program_once_for_what_is_missing() {
    let d = dir("asks");
    let src = d.0.join("src.jpg");
    picture(&src, 300, 100);
    // 1 and 2: a picture; 3: none; the rest: an error
    let p = script(
        &d.0,
        &format!(
            "#!/bin/sh\nwhile read -r l; do echo \"$l\" >> '{0}/lines'; case $l in\n\
             *'\"id\":\"1\"'*) cp '{1}' \"$2/t\"; mv \"$2/t\" \"$2/1-a.jpg\"; echo '{{\"id\": \"1\", \"file\": \"/somewhere/else.jpg\"}}';;\n\
             *'\"id\":\"2\"'*) cp '{1}' \"$2/t\"; mv \"$2/t\" \"$2/2-b.jpg\"; echo '{{\"id\": \"2\", \"file\": \"x\"}}';;\n\
             *'\"id\":\"3\"'*) : > \"$2/3-c.none\"; echo '{{\"id\": \"3\", \"none\": true}}';;\n\
             *) echo rubbish; echo '{{\"id\": \"4\", \"error\": \"busy\"}}';; esac; done\n",
            d.0.display(),
            src.display()
        ),
    );
    let (h, rx) = start(&d.0, Some(p));
    h.ask(ask(1, "a"), true);
    assert_eq!(next(&rx), (1, "300x100".into()));
    h.ask(ask(1, "a"), true);
    assert_eq!(next(&rx), (1, "300x100".into()));
    h.ask(ask(3, "c"), true);
    assert_eq!(next(&rx), (3, "nothing".into()));
    h.ask(ask(3, "c"), true);
    assert_eq!(next(&rx), (3, "nothing".into()));
    // only fetched: nothing is unpacked and nothing said
    h.ask(ask(2, "b"), false);
    let t = Instant::now();
    while !d.0.join("out/2-b.jpg").is_file() && t.elapsed() < Duration::from_secs(20) {
        std::thread::yield_now();
    }
    h.ask(ask(2, "b"), true);
    assert_eq!(next(&rx), (2, "300x100".into()));
    h.ask(ask(4, "d"), true);
    assert_eq!(next(&rx), (4, "nothing".into()));
    // after an error nobody is asked for a while
    h.ask(ask(9, "e"), true);
    assert_eq!(next(&rx), (9, "nothing".into()));
    let lines = std::fs::read_to_string(d.0.join("lines")).expect("what was asked");
    assert_eq!(lines.lines().count(), 4, "{lines}");
    assert!(lines.contains("\"name\":\"a\""), "{lines}");
}

#[test]
fn heroes_says_that_the_key_is_missing_and_asks_no_more() {
    let d = dir("key");
    let p = script(
        &d.0,
        "#!/bin/sh\nwhile read -r l; do echo '{\"id\": \"1\", \"error\": \"key\"}'; done\n",
    );
    let (h, rx) = start(&d.0, Some(p));
    h.ask(ask(1, "a"), true);
    assert_eq!(next(&rx), (1, "no key".into()));
    h.ask(ask(2, "b"), true);
    assert_eq!(next(&rx), (2, "nothing".into()));
}

#[test]
fn heroes_lives_with_a_program_that_ends() {
    let d = dir("ends");
    let p = script(&d.0, "#!/bin/sh\nread -r l\nexit 1\n");
    let (h, rx) = start(&d.0, Some(p));
    h.ask(ask(1, "a"), true);
    assert_eq!(next(&rx), (1, "nothing".into()));
    h.ask(ask(2, "b"), true);
    assert_eq!(next(&rx), (2, "nothing".into()));
}

fn cover(id: i64, mark: &str) -> Ask {
    Ask {
        cover: Some(Cover {
            file: Some("/covers/x.jpg".into()),
            mark: mark.into(),
        }),
        ..ask(id, "x")
    }
}
#[test]
fn covers_are_asked_for_all_at_once_and_the_program_ends() {
    let d = dir("covers");
    let src = d.0.join("src.jpg");
    picture(&src, 600, 900);
    let p = script(
        &d.0,
        &format!(
            "#!/bin/sh\necho \"$@\" > '{0}/args'\nwhile read -r l; do echo \"$l\" >> '{0}/lines'\n\
             i=${{l#*'\"id\":\"'}}; i=${{i%%'\"'*}}\n\
             if [ $i = 7 ]; then : > \"$2/7-x-m1.none\"; echo '{{\"id\": \"7\", \"none\": true}}'\n\
             else cp '{1}' \"$2/$i-x-m1.jpg\"; echo \"{{\\\"id\\\": \\\"$i\\\", \\\"file\\\": \\\"x\\\"}}\"; fi; done; : > '{0}/ended'\n",
            d.0.display(),
            src.display()
        ),
    );
    let kind = Kind::Cover {
        originals: "/kept".into(),
        squares: false,
        any: false,
    };
    let (h, rx) = start_as(kind, &d.0, Some(p));
    // more than are asked for at once
    let all = COVERS_ASKED as i64 + 30;
    for i in 1..=all {
        h.ask(cover(i, "m1"), true);
    }
    let mut got: Vec<_> = (0..all).map(|_| next(&rx)).collect();
    got.sort();
    for (i, (id, said)) in got.iter().enumerate() {
        let want = if i == 6 {
            "nothing"
        } else {
            "cover 480x720, tile 192"
        };
        assert_eq!((*id, said.as_str()), (i as i64 + 1, want));
    }
    let t = Instant::now();
    while !d.0.join("ended").is_file() && t.elapsed() < Duration::from_secs(20) {
        std::thread::yield_now();
    }
    assert!(d.0.join("ended").is_file(), "the program still runs");
    let read = |f: &str| std::fs::read_to_string(d.0.join(f)).expect("a file");
    assert!(read("args").ends_with("--width 660 --kind cover --originals /kept\n"));
    assert!(read("lines").contains("\"cover\":\"/covers/x.jpg\""));
    assert!(read("lines").contains("\"mark\":\"m1\""));
    assert!(!read("lines").contains("any"));
    // it is started anew for a later one; what is known is not asked for
    let n = read("lines").lines().count();
    std::fs::remove_file(d.0.join("out/3-x-m1.jpg")).expect("removed");
    for i in [7, 2, 3] {
        h.ask(cover(i, "m1"), true);
        let want = if i == 7 {
            "nothing"
        } else {
            "cover 480x720, tile 192"
        };
        assert_eq!(next(&rx), (i, want.into()));
    }
    assert_eq!(read("lines").lines().count(), n + 1);
    assert!(cover_file(&d.0.join("out"), 2, "x", "m1").is_some());
    assert!(cover_file(&d.0.join("out"), 2, "x", "m2").is_none());
}

#[test]
fn square_covers_are_asked_for_and_an_older_mod_has_none() {
    let d = dir("squares");
    let src = d.0.join("src.jpg");
    picture(&src, 512, 512);
    let p = script(
        &d.0,
        &format!(
            "#!/bin/sh\necho \"$@\" > '{0}/args'\nwhile read -r l; do echo \"$l\" >> '{0}/lines'\n\
             cp '{1}' \"$2/5-x.jpg\"; echo '{{\"id\": \"5\", \"file\": \"x\"}}'; done\n",
            d.0.display(),
            src.display()
        ),
    );
    let (h, rx) = start_as(Kind::Square, &d.0, Some(p));
    h.ask(ask(5, "x"), true);
    assert_eq!(next(&rx), (5, "cover 512x512, tile 192".into()));
    let read = |f: &str| std::fs::read_to_string(d.0.join(f)).expect("a file");
    assert!(read("args").ends_with("--width 512 --kind square\n"));
    let lines = read("lines");
    assert!(
        !lines.contains("cover") && !lines.contains("mark"),
        "{lines}"
    );
    drop(h);

    // the upright ones of the games without a square: whole
    let d = dir("squares-upright");
    std::fs::create_dir_all(d.0.join("out")).expect("a folder");
    picture(&d.0.join("out/6-x-m1.jpg"), 660, 930);
    let kind = Kind::Cover {
        originals: "/kept".into(),
        squares: true,
        any: true,
    };
    let (h, rx) = start_as(kind, &d.0, None);
    h.ask(cover(6, "m1"), true);
    assert_eq!(next(&rx), (6, "cover 512x512, tile 192".into()));

    // a mod that does not know the word ends at once
    let d = dir("squares-old");
    let p = script(&d.0, "#!/bin/sh\nexit 2\n");
    let (h, rx) = start_as(Kind::Square, &d.0, Some(p));
    for id in 1..=3 {
        h.ask(ask(id, "x"), true);
    }
    let mut got: Vec<_> = (0..3).map(|_| next(&rx)).collect();
    got.sort();
    let nothing = |id| (id, "nothing".to_string());
    assert_eq!(got, [nothing(1), nothing(2), nothing(3)]);
}

#[test]
fn logos_are_asked_for_as_such_and_the_program_stays() {
    let d = dir("logos");
    let src = d.0.join("src.png");
    image::RgbaImage::from_pixel(400, 100, image::Rgba([255, 255, 255, 255]))
        .save(&src)
        .expect("a picture");
    let p = script(
        &d.0,
        &format!(
            "#!/bin/sh\necho \"$@\" >> '{0}/args'\nwhile read -r l; do i=${{l#*'\"id\":\"'}}; i=${{i%%'\"'*}}\n\
             cp '{1}' \"$2/$i-x.png\"; echo \"{{\\\"id\\\": \\\"$i\\\", \\\"file\\\": \\\"x\\\"}}\"; done\n",
            d.0.display(),
            src.display()
        ),
    );
    let (h, rx) = start_as(Kind::Logo, &d.0, Some(p));
    for id in [1, 2] {
        h.ask(ask(id, "x"), true);
        assert_eq!(next(&rx), (id, "1020x345".into()));
    }
    let args = std::fs::read_to_string(d.0.join("args")).expect("a file");
    assert_eq!(args.lines().count(), 1, "started twice: {args}");
    assert!(args.ends_with("--width 1280 --kind logo\n"), "{args}");
}

#[test]
fn wide_covers_are_asked_for_with_the_banner() {
    let d = dir("wide");
    let src = d.0.join("src.jpg");
    picture(&src, 920, 430);
    let p = script(
        &d.0,
        &format!(
            "#!/bin/sh\necho \"$@\" >> '{0}/args'\nwhile read -r l; do echo \"$l\" >> '{0}/lines'\n\
             cp '{1}' \"$2/5-x-m1.jpg\"; echo '{{\"id\": \"5\", \"file\": \"x\"}}'; done\n",
            d.0.display(),
            src.display()
        ),
    );
    let kind = Kind::Wide {
        originals: "/kept".into(),
    };
    let (h, rx) = start_as(kind, &d.0, Some(p));
    for _ in 0..2 {
        h.ask(cover(5, "m1"), true);
        assert_eq!(next(&rx), (5, "920x430".into()));
    }
    let read = |f: &str| std::fs::read_to_string(d.0.join(f)).expect("a file");
    assert!(read("args").ends_with("--width 920 --kind wide --originals /kept\n"));
    assert_eq!(read("lines").lines().count(), 1);
    assert!(read("lines").contains("\"cover\":\"/covers/x.jpg\""));
}

/// 1.56: the upright cover of the game in front is as high as the theme draws it, and whole.
#[test]
fn upright_covers_come_as_high_as_they_are_drawn() {
    let d = dir("upright");
    let src = d.0.join("src.jpg");
    picture(&src, 600, 900);
    // 5 has one; there is none for the others
    let p = script(
        &d.0,
        &format!(
            "#!/bin/sh\necho \"$@\" >> '{0}/args'\nwhile read -r l; do echo \"$l\" >> '{0}/lines'\n\
             i=${{l#*'\"id\":\"'}}; i=${{i%%'\"'*}}\n\
             if [ $i = 5 ]; then cp '{1}' \"$2/5-x-m1.jpg\"; echo '{{\"id\": \"5\", \"file\": \"x\"}}'\n\
             else echo \"{{\\\"id\\\": \\\"$i\\\", \\\"none\\\": true}}\"; fi; done; : > '{0}/ended'\n",
            d.0.display(),
            src.display()
        ),
    );
    let kind = || Kind::Upright {
        originals: "/kept".into(),
    };
    let (h, rx) = start_as(kind(), &d.0, Some(p));
    h.ask(cover(5, "m1"), true);
    assert_eq!(next(&rx), (5, "600x900".into()));
    for (high, want) in [(363, "242x363"), (726, "484x726"), (2000, "600x900")] {
        h.set_high(high);
        h.ask(cover(5, "m1"), true);
        assert_eq!(next(&rx), (5, want.into()), "{high}");
    }
    let read = |f: &str| std::fs::read_to_string(d.0.join(f)).expect("a file");
    assert!(read("args").ends_with("--width 660 --kind cover --originals /kept\n"));
    assert_eq!(read("lines").lines().count(), 1);
    assert!(read("lines").contains("\"any\":true") && read("lines").contains("\"mark\":\"m1\""));

    // where there is none it is the cover Lutris has, if that is an upright one; one that is only to be fetched says nothing
    h.set_high(363);
    let of = |id, w, h: u32| {
        let own = d.0.join(format!("own-{id}.jpg"));
        picture(&own, w, h);
        Ask {
            cover: Some(Cover {
                file: Some(own),
                mark: "m1".into(),
            }),
            ..ask(id, "x")
        }
    };
    let (small, wide, square) = (of(6, 264, 352), of(7, 460, 215), of(8, 512, 512));
    h.ask(small.clone(), false);
    h.ask(small.clone(), true);
    h.ask(wide, true);
    h.ask(square, true);
    let mut got: Vec<_> = (0..3).map(|_| next(&rx)).collect();
    got.sort();
    let want = [(6, "264x352"), (7, "nothing"), (8, "nothing")];
    assert_eq!(got, want.map(|(id, t)| (id, t.to_string())));
    // the program is not kept for the next one
    let t = Instant::now();
    while !d.0.join("ended").is_file() && t.elapsed() < Duration::from_secs(20) {
        std::thread::yield_now();
    }
    assert!(d.0.join("ended").is_file(), "the program still runs");
    // nor needed for that
    let (h, rx) = start_as(kind(), &d.0, None);
    h.set_high(176);
    h.ask(small, true);
    assert_eq!(next(&rx), (6, "132x176".into()));
    // one that cannot be read
    std::fs::write(d.0.join("out/9-x-m1.jpg"), "no picture").expect("a file");
    h.ask(of(9, 264, 352), true);
    assert_eq!(next(&rx), (9, "132x176".into()));
}

#[test]
fn logos_stand_on_a_shadow_or_a_light() {
    let d = dir("logo");
    let p = d.0.join("l.png");
    let made = |w, h, c: [u8; 4]| {
        image::RgbaImage::from_pixel(w, h, image::Rgba(c))
            .save(&p)
            .expect("a picture");
        logo(&p)
    };
    let at = |b: &SharedPixelBuffer<Rgba8Pixel>, x: u32, y: u32| {
        let o = b.as_slice()[(y * b.width() + x) as usize];
        [o.r, o.g, o.b, o.a]
    };
    // wider than the box: 1140x285 of it are filled
    let b = made(1520, 380, [255, 255, 255, 255]).expect("a logo");
    assert_eq!((b.width(), b.height()), (1260, 405));
    for (x, y) in [(62, 342), (1197, 342), (62, 62), (1197, 62)] {
        assert_eq!(at(&b, x, y), [255; 4], "{x} {y}");
    }
    for (x, y) in [(54, 200), (1205, 200), (600, 54), (600, 350)] {
        let [r, g, b, a] = at(&b, x, y);
        assert_eq!((r, g, b), (0, 0, 0), "{x} {y}");
        assert!(a > 40, "the shadow at {x} {y}: {a}");
    }
    for (x, y) in [
        (0, 0),
        (1259, 0),
        (0, 404),
        (1259, 404),
        (600, 404),
        (600, 0),
        (0, 200),
    ] {
        let a = at(&b, x, y)[3];
        assert!(a < 4, "the shadow is cut off at {x} {y}: {a}");
    }
    // a small one grows by so much at the most, a dark one gets a light
    let b = made(100, 40, [10, 10, 20, 255]).expect("a logo");
    assert_eq!((b.width(), b.height()), (345, 210));
    assert_eq!(at(&b, 62, 147), [10, 10, 20, 255]);
    assert_eq!(at(&b, 282, 147), [10, 10, 20, 255]);
    let [r, _, _, a] = at(&b, 290, 105);
    assert!(r == a && a > 20, "{r} {a}");
    // what is half seen stays so
    let b = made(760, 310, [255, 255, 255, 128]).expect("a logo");
    let [r, _, _, a] = at(&b, 600, 290);
    assert!(r == 128 && a > 128, "{r} {a}");
    assert!(made(50, 50, [255, 0, 0, 0]).is_err());
}

/// The mod is told for whom it chooses; what this process was told of itself is not passed on.
#[test]
fn the_program_knows_the_theme_it_is_started_for() {
    let d = dir("look");
    let p = script(
        &d.0,
        &format!(
            "#!/bin/sh\necho \"[$STEAMGRID_LOOK] $*\" >> '{0}/said'\ncat >> '{0}/said'\n",
            d.0.display()
        ),
    );
    p.begin(Path::new("/out"));
    let of = Program {
        look: Some("lumen".into()),
        ..p.clone()
    };
    of.begin(Path::new("/out"));
    let said = std::fs::read_to_string(d.0.join("said")).expect("a file");
    assert_eq!(said, "[] --out /out\n[lumen] --out /out\n");
    let c = p.command();
    let vars: Vec<_> = c.get_envs().collect();
    assert_eq!(vars, [(std::ffi::OsStr::new("STEAMGRID_LOOK"), None)]);
}
