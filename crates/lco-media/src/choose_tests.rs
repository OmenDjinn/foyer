use super::*;
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc;
use std::time::Duration;

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("lco-choose-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    Dir(d)
}
fn game() -> Game {
    Game {
        id: 12,
        slug: "hades".into(),
        name: "Hades".into(),
        service: "steam".into(),
        appid: "1145360".into(),
        mark: "a1".into(),
    }
}
fn start(d: &Path, text: &str) -> (Chooser, mpsc::Receiver<(u64, String)>) {
    let path = d.join("program");
    std::fs::write(&path, text).expect("a script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("runnable");
    let (tx, rx) = mpsc::channel();
    let dirs = Dirs {
        thumbs: d.join("small"),
        heroes: d.join("heroes"),
        logos: d.join("logos"),
        squares: d.join("squares"),
        uprights: d.join("uprights"),
        covers: Covers::Lutris,
        originals: d.join("originals"),
    };
    let c = Chooser::new(
        dirs,
        Program {
            path,
            follow: false,
            cache: None,
            look: None,
        },
        move |no, s| {
            let t = match s {
                Said::Small(id, p) => format!("small {id} {}x{}", p.width(), p.height()),
                s => format!("{s:?}"),
            };
            let _ = tx.send((no, t));
        },
    );
    (c, rx)
}
fn next(rx: &mpsc::Receiver<(u64, String)>) -> (u64, String) {
    rx.recv_timeout(Duration::from_secs(20)).expect("an answer")
}
const LIST: Want = Want::List {
    kind: "hero",
    page: 0,
};

#[test]
fn a_list_and_its_small_pictures() {
    let d = dir("list");
    image::RgbImage::from_pixel(64, 21, image::Rgb([200, 10, 20]))
        .save(d.0.join("p.jpg"))
        .expect("a picture");
    let here = d.0.display();
    let (c, rx) = start(
        &d.0,
        &format!(
            r#"#!/bin/sh
echo "$@" > {here}/args
read line; echo "$line" > {here}/asked
cp {here}/p.jpg {here}/small/hero-7.jpg
echo '{{"n":1,"items":[{{"id":7,"by":"someone","style":"alternate","width":1920,"height":620}},{{"no":1}}],"now":7,"chosen":true,"more":true}}'
echo '{{"n":1,"pic":7,"file":"{here}/small/hero-7.jpg"}}'
echo '{{"n":1,"pic":8,"file":"{here}/p.jpg"}}'
echo not json
read line
echo '{{"n":2,"error":"key"}}'
read line
"#
        ),
    );
    assert_eq!(c.ask(&game(), &LIST), Some(1));
    let (no, t) = next(&rx);
    assert_eq!(no, 1);
    assert!(t.contains("now: Some(7), chosen: true, more: true"), "{t}");
    assert!(
        t.contains(r#"by: "someone""#) && t.contains("width: 1920"),
        "{t}"
    );
    assert_eq!(next(&rx), (1, "small 7 64x21".into()));
    // a file that is not in the folder is not read: the next answer is the next wish's
    assert_eq!(c.ask(&game(), &Want::Auto), Some(2));
    assert_eq!(next(&rx), (2, "NoKey".into()));
    let asked = std::fs::read_to_string(d.0.join("asked")).expect("asked");
    let v: serde_json::Value = serde_json::from_str(&asked).expect("json");
    let want = serde_json::json!({"n": 1, "do": "list", "kind": "hero", "page": 0, "game":
        {"id": "12", "slug": "hades", "name": "Hades", "service": "steam", "appid": "1145360"}});
    assert_eq!(v, want);
    let args = std::fs::read_to_string(d.0.join("args")).expect("args");
    assert!(args.starts_with("--kind choose --out "), "{args}");
    assert!(args.contains("--width 2560 --heroes ") && args.contains("--logo-width 1280"));
    assert!(!d.0.join("uprights").exists());
}
/// A theme that shows the games as squares has those to choose from and no cover it does not show; any other one has both covers, and
/// says which is which. 1.56: so does one that shows an upright cover beside its squares.
#[test]
fn a_theme_has_the_kinds_it_shows() {
    let of = |covers| {
        kinds(covers)
            .map(|(i, k)| (i, k.0, k.1))
            .collect::<Vec<_>>()
    };
    let all = [
        (0, "hero", "Hero"),
        (1, "wide", "Wide cover"),
        (2, "logo", "Icon"),
        (3, "cover", "Cover"),
        (4, "square", "Square cover"),
    ];
    assert_eq!(of(Covers::Lutris), all);
    assert_eq!(of(Covers::Square), [all[0], all[2], (4, "square", "Cover")]);
    assert_eq!(
        of(Covers::SquareAndUpright),
        [all[0], all[2], (3, "cover", "Portrait cover"), all[4]]
    );
}
/// The program learns where the square covers are when it needs them. It takes "squares" for the word of a theme that shows no other
/// covers, and an older one refuses the others then: where all kinds are meant it is another word.
#[test]
fn the_program_learns_where_the_squares_are() {
    let dirs = |covers| Dirs {
        thumbs: "/small".into(),
        heroes: "/heroes".into(),
        logos: "/logos".into(),
        squares: "/squares".into(),
        uprights: "/uprights".into(),
        covers,
        originals: "/originals".into(),
    };
    let (all, square, both) = (Covers::Lutris, Covers::Square, Covers::SquareAndUpright);
    let told = |want: &Want, covers| {
        let v = line(3, &game(), want, &dirs(covers));
        let own = covers == both;
        assert_eq!(v.get("uprights").is_some_and(|d| d == "/uprights"), own);
        assert_eq!(v["game"].get("mark").is_some_and(|m| m == "a1"), own);
        assert_eq!(v["game"].get("any").is_some(), own);
        ["squares", "also_squares"].map(|k| v.get(k).is_some_and(|d| d == "/squares"))
    };
    let list = |kind| Want::List { kind, page: 0 };
    let pick = |kind| Want::Use { kind, pick: 5 };
    for want in [list("square"), pick("square"), Want::Reset(Some("square"))] {
        assert_eq!(told(&want, all), [true, false], "{want:?}");
    }
    for want in [list("cover"), pick("hero"), Want::Reset(Some("wide"))] {
        assert_eq!(told(&want, all), [false, false], "{want:?}");
    }
    for want in [Want::Auto, Want::Reset(None)] {
        assert_eq!(told(&want, all), [false, true], "{want:?}");
    }
    for want in [list("hero"), pick("square"), Want::Auto, Want::Reset(None)] {
        assert_eq!(told(&want, square), [true, false], "{want:?}");
        assert_eq!(told(&want, both), [true, false], "{want:?}");
    }
    let v = line(3, &game(), &pick("square"), &dirs(all));
    assert_eq!((&v["kind"], &v["pick"]), (&"square".into(), &5.into()));
}
#[test]
fn an_older_mod_says_that_it_does_not_know_what_is_asked_for() {
    let said = |e: &str| format!("{:?}", read(&serde_json::json!({"n": 1, "error": e})));
    assert_eq!(said("What is asked for is not known"), "NotKnown");
    assert_eq!(said("no route"), r#"Failed("no route")"#);
}

#[test]
fn a_change_is_told_and_goes_on_without_us() {
    let d = dir("change");
    let here = d.0.display();
    let (c, rx) = start(
        &d.0,
        &format!(
            r#"#!/bin/sh
read line
echo '{{"n":1,"done":true,"none":["logo"]}}'
read line
echo '{{"n":2,"error":"game"}}'
read line
cat > /dev/null
sleep 0.3
echo "$line" > {here}/made.part; mv {here}/made.part {here}/made
"#
        ),
    );
    let pick = Want::Use {
        kind: "cover",
        pick: 5,
    };
    c.ask(&game(), &pick);
    assert_eq!(next(&rx), (1, r#"Done(["logo"])"#.into()));
    c.ask(&game(), &Want::Auto);
    assert_eq!(next(&rx), (2, "NoGame".into()));
    c.ask(&game(), &Want::Reset(Some("cover")));
    drop(c);
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while !d.0.join("made").exists() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let made = std::fs::read_to_string(d.0.join("made")).expect("it was made");
    assert!(made.contains(r#""do":"reset""#) && made.contains(r#""kind":"cover""#));
    // and nobody is told, who has left
    assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
}
#[test]
fn one_that_ends_is_started_again() {
    let d = dir("ends");
    let (c, rx) = start(&d.0, "#!/bin/sh\nread line\n");
    assert!(c.ask(&game(), &LIST).is_some());
    assert!(next(&rx).1.contains("has ended"));
    assert!(c.ask(&game(), &LIST).is_some());
    assert!(next(&rx).1.contains("has ended"));
}
#[test]
fn one_that_is_not_there() {
    let d = dir("none");
    let (c, _rx) = start(&d.0, "");
    std::fs::remove_file(d.0.join("program")).expect("gone");
    assert_eq!(c.ask(&game(), &LIST), None);
}
#[test]
fn every_section_has_its_name() {
    let shows = [Covers::Lutris, Covers::Square, Covers::SquareAndUpright];
    assert_eq!(shows.map(|c| label("logo", c)), ["Icon"; 3]);
    assert_eq!(
        shows.map(|c| label("square", c)),
        ["Square cover", "Cover", "Square cover"]
    );
    assert_eq!(
        KINDS.map(|k| k.0),
        ["hero", "wide", "logo", "cover", "square"]
    );
}
