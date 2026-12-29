//! The Share tab of the guide over a game (Theme API 1.34): five names in the line, three rows, the options under Save
//! gameplay, a disabled row that does nothing, an enabled one that reaches the host as `Actions.invoke`, no tab
//! without facts; and the captures of the strip with a scripted player: what grows, stops, is asked and is deleted.

use lco_core::guide::{GuideContext, GuideSnapshot, RunningFacts};
use lco_core::preview::{Event, State};
use lco_core::share::{self as sh, Facts, Recorder, Status};
use lco_core::share_tab::script::{Script, scripted};
use lco_core::share_tab::{Effect, ShareTab, pip_size};
use lco_overlay::gallery::Gallery;
use lco_overlay::preview::{Preview, PreviewData};
use slint_interpreter::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

mod common;
use common::rows;

fn data(share: Option<Facts>) -> PreviewData {
    let snap = GuideSnapshot {
        version: lco_core::guide::FORMAT_VERSION,
        profile_name: "Sam".into(),
        user_rows: rows(&[("nav.profile", "Profile"), ("nav.home", "Home")]),
        settings_rows: rows(&[("nav.settings", "Settings")]),
        favourites: vec![],
        recent: vec![],
        running: Some(RunningFacts {
            uuid: Default::default(),
            id: "1".into(),
            name: "Halo Infinite".into(),
            can_stop: true,
        }),
        context: GuideContext::InGame,
        portrait: None,
        running_thumbnail: None,
        running_wide: None,
        power_rows: None,
        motion: Default::default(),
        page: String::new(),
        share,
    };
    PreviewData {
        game: Some(("Halo Infinite".into(), true)),
        snapshot: Some(snap),
        pads: 1,
        family: "xbox".into(),
    }
}

fn facts(rec: Recorder) -> Facts {
    Facts {
        recorder: rec,
        kept_seconds: 300,
        socket: "/nonexistent/gsr.sock".into(),
        game_name: "Halo Infinite".into(),
        pictures: "/tmp/p".into(),
        videos: "/tmp/v".into(),
        output: "DP-1".into(),
        program: "/usr/bin/true".into(),
    }
}

fn names(p: &Preview) -> Vec<String> {
    match p.global_value("GuideMenu", "tab-list") {
        Some(Value::Model(m)) => (0..slint::Model::row_count(&m))
            .filter_map(|i| match slint::Model::row_data(&m, i) {
                Some(Value::String(s)) => Some(s.to_string()),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

fn walk(p: &mut Preview, tab: i32) -> Vec<String> {
    p.open_on(tab, 0);
    p.settle();
    let mut ids = vec![p.cursor().1];
    for _ in 0..40 {
        p.key("down");
        p.settle();
        let id = p.cursor().1;
        if ids.contains(&id) {
            break;
        }
        ids.push(id);
    }
    ids
}

fn menu_of(rec: Recorder) -> sh::Menu {
    sh::menu(&facts(rec).state())
}

/// The ids of a row model of `GuideMenu`.
fn ids_of(p: &Preview, member: &str) -> Vec<String> {
    models(p.global_value("GuideMenu", member), "id")
}

/// One text member of every entry of a model.
fn models(v: Option<Value>, key: &str) -> Vec<String> {
    let Some(Value::Model(m)) = v else {
        panic!("not a model: {v:?}");
    };
    (0..slint::Model::row_count(&m))
        .map(|i| match slint::Model::row_data(&m, i) {
            Some(Value::Struct(s)) => match s.get_field(key) {
                Some(Value::String(t)) => t.to_string(),
                other => panic!("{key}: {other:?}"),
            },
            other => panic!("row: {other:?}"),
        })
        .collect()
}

#[test]
fn the_share_tab_is_the_fourth_and_its_rows_work() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
    let out = std::env::temp_dir().join("lco-overlay-png");
    let mut p = Preview::new(
        &style,
        1920,
        1080,
        data(Some(facts(Recorder::Running(Status::default())))),
    )
    .expect("the guide compiles");
    p.settle();
    let n = names(&p);
    assert_eq!(n.len(), 5, "five names: {n:?}");
    assert_eq!(n[3], "Share");

    let ids = walk(&mut p, 3);
    assert_eq!(
        ids,
        ["share.shot", "share.save", "nav.captures"],
        "three rows: the lengths are under Save gameplay"
    );
    p.save_png(&out.join("share-tab.png")).unwrap();

    // a row of the tab reaches the host as an invoke
    p.open_on(3, 0);
    p.settle();
    let _ = p.take_events();
    p.key("activate");
    p.settle();
    let ev = p.take_events().join(" ");
    assert!(
        ev.contains("share.shot"),
        "the screenshot row is invoked: {ev}"
    );

    // "Save gameplay" reaches the host, which opens its options
    p.open_on(3, 1);
    p.settle();
    let _ = p.take_events();
    p.key("activate");
    p.settle();
    let ev = p.take_events().join(" ");
    assert!(
        ev.contains("share.save"),
        "the dropdown row is invoked: {ev}"
    );
    let menu = menu_of(Recorder::Running(Status::default()));
    let mut g = Gallery::new(ShareTab::new(PathBuf::new(), PathBuf::new(), scripted().0));
    g.write(p.component(), Some(&menu));
    assert_eq!(ids_of(&p, "share-options"), [""; 0], "closed");
    g.share_drop("toggle");
    g.write(p.component(), Some(&menu));
    assert_eq!(
        ids_of(&p, "share-options"),
        [
            "share.save.15",
            "share.save.30",
            "share.save.60",
            "share.save.180",
            "share.save.300",
            "share.save.900"
        ],
        "as long as the recorder keeps, and 15 minutes always"
    );
    assert!(g.holds_back(), "B closes the options, not the guide");
    g.share_drop("toggle");
    g.write(p.component(), Some(&menu));
    assert_eq!(ids_of(&p, "share-options"), [""; 0], "closed again");
    assert!(!g.holds_back());
    // a row that runs closes them
    g.share_drop("open");
    g.row_runs();
    g.write(p.component(), Some(&menu));
    assert_eq!(ids_of(&p, "share-options"), [""; 0]);

    // the recorder is not there: the clips are off and do nothing, the screenshot has its fallback
    p.reload(data(Some(facts(Recorder::Off))));
    p.resize(1920, 1080);
    p.settle();
    p.open_on(3, 1);
    p.settle();
    let _ = p.take_events();
    p.key("activate");
    p.settle();
    assert!(
        !p.take_events().join(" ").contains("share.save"),
        "a clip row of an idle recorder does nothing"
    );
    g.share_drop("open");
    g.write(p.component(), Some(&menu_of(Recorder::Off)));
    assert_eq!(ids_of(&p, "share-options"), [""; 0], "nothing to choose");
    assert!(!g.holds_back(), "and B is not held by them");

    // no facts (no game, or no console that knows): four names and no Share
    p.reload(data(None));
    p.resize(1920, 1080);
    p.settle();
    assert_eq!(names(&p).len(), 4, "{:?}", names(&p));
    assert!(!names(&p).contains(&"Share".to_string()));
}

/// A folder of one screenshot and a newer clip, the gallery over it with a scripted player, and the guide it writes to.
struct Strip {
    dir: PathBuf,
    p: Preview,
    g: Gallery,
    script: Script,
    said: Vec<(String, bool)>,
}

impl Drop for Strip {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Strip {
    fn new(name: &str) -> Strip {
        Strip::sized(name, 1920, 1080)
    }

    fn sized(name: &str, w: u32, h: u32) -> Strip {
        let dir = std::env::temp_dir().join(format!("lco-gallery-{}-{name}", std::process::id()));
        for (file, secs) in [
            ("Pictures/Foyer/Halo/shot.png", 1_700_000_000),
            ("Videos/Foyer/Halo/clip.mp4", 1_700_000_100),
        ] {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"not a real capture").unwrap();
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(UNIX_EPOCH + Duration::from_secs(secs))
                .unwrap();
        }
        let (start, script) = scripted();
        let tab = ShareTab::new(dir.join("Pictures"), dir.join("Videos"), start)
            .with_dirs(dir.join("cache"), dir.join("trash"));
        let style =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
        let mut p = Preview::new(
            &style,
            w,
            h,
            data(Some(facts(Recorder::Running(Status::default())))),
        )
        .expect("the guide compiles");
        p.settle();
        let mut s = Strip {
            dir,
            p,
            g: Gallery::new(tab),
            script,
            said: Vec::new(),
        };
        s.g.set_size(pip_size(h));
        s.g.set_front(true);
        // the cards, and their thumbnails tried: nothing left on a thread
        s.until("the two cards", |s| {
            s.cards().len() == 2 && s.g.wake(Instant::now()).is_none()
        });
        s
    }

    /// One turn of the loop.
    fn turn(&mut self, now: Instant) {
        self.said.extend(self.g.tick(now));
        self.g.write(self.p.component(), None);
    }

    /// Turns until the threads got there.
    fn until(&mut self, what: &str, done: impl Fn(&Strip) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.turn(Instant::now());
            if done(self) {
                return;
            }
            assert!(Instant::now() < end, "waited too long for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn cards(&self) -> Vec<String> {
        match self.p.global_value("Captures", "items") {
            Some(v @ Value::Model(_)) => models(Some(v), "kind"),
            _ => vec![],
        }
    }

    fn text(&self, member: &str) -> String {
        match self.p.global_value("Captures", member) {
            Some(Value::String(s)) => s.to_string(),
            other => panic!("{member}: {other:?}"),
        }
    }

    /// Grows the card the strip is on and, for a clip, waits for its player.
    fn grow_clip(&mut self) {
        let before = self.script.started().len();
        assert_eq!(self.g.act("open"), Effect::None);
        self.until("the player", |s| {
            s.script.started().len() > before && s.script.alive() == 1
        });
    }

    /// The clip is over: nothing grown, no player, the sounds as loud as ever.
    fn assert_stopped(&mut self, how: &str) {
        self.until(how, |s| s.script.alive() == 0);
        assert!(!self.g.grown(), "{how}");
        assert!(!self.g.soft(), "{how}");
        assert_eq!(self.text("preview-id"), "", "{how}");
    }
}

#[test]
fn a_clip_grows_and_every_way_out_stops_it() {
    let mut s = Strip::new("ways");
    assert_eq!(s.cards(), ["clip", "shot"], "newest first");
    assert!(!s.g.holds_back() && !s.g.soft());

    s.grow_clip();
    assert!(
        s.g.holds_back() && s.g.soft(),
        "B is the theme's, the sounds are down"
    );
    let (_, size, sound) = s.script.started()[0].clone();
    assert_eq!((size, sound), ((1440, 810), true));
    s.script.picture(0, [200, 0, 0, 255]);
    s.until("the picture", |s| s.text("preview-state") == "playing");
    assert!(
        s.g.wake(Instant::now()).is_some(),
        "a playing clip wakes the loop"
    );

    // the next card is a screenshot: the clip stops, the sounds come back
    s.g.nudge(1);
    s.until("the clip's end", |s| s.script.alive() == 0);
    assert!(s.g.grown() && !s.g.soft(), "a screenshot has no sound");
    s.g.nudge(-1);
    s.until("the clip again", |s| s.script.alive() == 1);
    assert!(s.g.soft());

    assert_eq!(s.g.act("close"), Effect::None);
    s.assert_stopped("B");

    s.grow_clip();
    s.g.set_front(false);
    s.assert_stopped("another tab");

    s.g.set_front(true);
    s.grow_clip();
    s.g.row_runs();
    s.assert_stopped("a Share row");

    s.grow_clip();
    s.g.share_drop("open");
    s.assert_stopped("the dropdown");
    s.g.share_drop("close");

    s.grow_clip();
    s.g.away();
    s.assert_stopped("the guide closes or loses the pads");

    s.g.set_front(true);
    s.grow_clip();
    s.script.push(Event::Failed("broken".into()));
    s.until("the failure", |s| s.text("preview-state") == "failed");
    assert!(!s.g.soft(), "a failed clip is silent");
    s.g.act("close");

    // the game's folder, for the console to open
    s.grow_clip();
    s.g.act("menu");
    assert_eq!(
        s.g.act("menu:folder"),
        Effect::Folder(s.dir.join("Videos/Foyer/Halo"))
    );
    s.assert_stopped("Open folder");

    // the overlay goes away with a clip running
    s.grow_clip();
    s.g = Gallery::new(ShareTab::new(PathBuf::new(), PathBuf::new(), scripted().0));
    let end = Instant::now() + Duration::from_secs(20);
    while s.script.alive() != 0 {
        assert!(Instant::now() < end, "the player outlived the overlay");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The rows of the preview's menu: id and `danger`.
fn dangerous(s: &Strip) -> Vec<(String, bool)> {
    let Some(Value::Model(m)) = s.p.global_value("Captures", "menu") else {
        panic!("no menu model");
    };
    (0..slint::Model::row_count(&m))
        .map(|i| match slint::Model::row_data(&m, i) {
            Some(Value::Struct(r)) => match (r.get_field("id"), r.get_field("danger")) {
                (Some(Value::String(id)), Some(Value::Bool(d))) => (id.to_string(), *d),
                other => panic!("row: {other:?}"),
            },
            other => panic!("row: {other:?}"),
        })
        .collect()
}

#[test]
fn delete_is_asked_first_and_only_confirm_deletes() {
    let mut s = Strip::new("delete");
    let clip = s.dir.join("Videos/Foyer/Halo/clip.mp4");
    let ask = |s: &mut Strip| {
        s.grow_clip();
        s.g.act("menu");
        // the Delete row says it is the dangerous one, as in the console
        s.turn(Instant::now());
        assert_eq!(
            dangerous(s),
            [("folder".into(), false), ("delete".into(), true)]
        );
        let effect = s.g.act("menu:delete");
        assert!(
            matches!(&effect, Effect::AskDelete { title, line } if title.contains("clip") && line.starts_with("Halo")),
            "{effect:?}"
        );
    };

    ask(&mut s);
    s.g.act("cancel");
    assert!(
        s.g.grown() && clip.exists(),
        "Keep leaves the clip where it was"
    );
    s.g.act("close");

    ask(&mut s);
    s.g.away();
    s.assert_stopped("focus lost under the question");
    // a late "confirm" deletes nothing
    s.g.act("confirm");
    s.g.set_front(true);
    s.turn(Instant::now());
    assert!(clip.exists());

    ask(&mut s);
    s.g.act("confirm");
    s.until("the trash", |s| !s.said.is_empty() && s.cards() == ["shot"]);
    assert_eq!(s.said, [("Moved to the trash".to_string(), true)]);
    assert!(!clip.exists());
    assert!(!s.g.soft() && !s.g.grown());

    // a capture that a row made shows up
    std::fs::write(s.dir.join("Pictures/Foyer/Halo/new.png"), b"x").unwrap();
    s.g.refresh();
    s.until("the new card", |s| s.cards() == ["shot", "shot"]);
}

/// The loop takes its "Delete this?" away when `asking` says no: left up, its Delete would do nothing.
#[test]
fn a_delete_question_ends_when_its_capture_is_gone() {
    let mut s = Strip::new("question");
    s.grow_clip();
    s.g.act("menu");
    assert!(!s.g.asking(), "the menu alone asks nothing");
    assert!(matches!(s.g.act("menu:delete"), Effect::AskDelete { .. }));
    assert!(s.g.asking());
    // a new screenshot, and the capture is not on the list any more
    std::fs::remove_file(s.dir.join("Videos/Foyer/Halo/clip.mp4")).unwrap();
    s.g.refresh();
    s.until("the card to go", |s| s.cards() == ["shot"]);
    assert!(!s.g.asking());
    s.assert_stopped("the capture is gone");
    assert!(
        s.dir.join("Pictures/Foyer/Halo/shot.png").exists(),
        "and its neighbour stays"
    );
}

#[test]
fn a_dear_repaint_slows_the_clip_to_thirty_frames() {
    let mut s = Strip::new("pace");
    s.grow_clip();
    s.script.picture(0, [0, 200, 0, 255]);
    s.until("the picture", |s| s.text("preview-state") == "playing");

    let t = Instant::now();
    let ms = Duration::from_millis;
    for k in 0..100 {
        s.g.drew(ms(8), t + ms(16 * k));
    }
    assert!(!s.g.slow(), "8 ms a frame keeps 60 fps");
    // the next look is counted from the last one, whatever the repaint in between took
    s.turn(t + ms(1600));
    assert_eq!(s.g.wake(t + ms(1601)), Some(t + ms(1604)));
    assert_eq!(s.g.wake(t + ms(1609)), Some(t + ms(1609)));
    for k in 100..200 {
        s.g.drew(ms(18), t + ms(16 * k));
    }
    assert!(s.g.slow(), "18 ms a frame does not");

    // the loop is woken 33 ms after the last look, and looking sooner takes nothing in
    let t = t + ms(4000);
    s.turn(t);
    assert_eq!(s.g.wake(t), Some(t + ms(33)));
    let before = s.text("preview-time-text");
    s.script.push(Event::Time {
        pos: 7.0,
        dur: 30.0,
    });
    s.turn(t + ms(20));
    assert_eq!(s.text("preview-time-text"), before, "too soon");
    s.turn(t + ms(33));
    assert_ne!(s.text("preview-time-text"), before);

    // paused: nothing to redraw, and the loop is not kept up at the frame rate
    s.g.act("toggle");
    s.script.push(Event::State(State::Paused));
    let t = t + ms(200);
    s.turn(t);
    s.turn(t + ms(50));
    assert!(s.g.wake(t + ms(50)).is_some_and(|w| w >= t + ms(250)));

    // a closed preview forgets the measure
    s.g.act("close");
    s.turn(t + ms(400));
    assert!(!s.g.slow());
}

#[test]
fn the_growing_of_the_preview_is_not_measured() {
    let mut s = Strip::new("grow");
    s.grow_clip();
    s.script.picture(0, [0, 200, 0, 255]);
    s.until("the picture", |s| s.text("preview-state") == "playing");

    // 200 ms in which the whole window is repainted (the box grows, the guide dims), then the box alone
    let t = Instant::now();
    let ms = Duration::from_millis;
    for k in 0..13 {
        s.g.drew(ms(18), t + ms(16 * k));
    }
    for k in 0..30 {
        s.g.drew(ms(6), t + ms(208 + 33 * k));
    }
    assert!(!s.g.slow(), "6 ms a video frame keeps 60 fps");
}

#[test]
fn a_guide_with_nothing_playing_wakes_for_nothing() {
    let mut s = Strip::new("idle");
    assert_eq!(
        s.g.wake(Instant::now()),
        None,
        "the strip is in front and still"
    );
    s.g.set_front(false);
    s.turn(Instant::now());
    assert_eq!(s.g.wake(Instant::now()), None);
}

/// What a repaint costs while a clip runs, for the two sizes of the preview. It prints and asserts nothing about
/// time. A theme that does not draw `Captures` yet repaints nothing here: the printed pixel count shows that.
/// `cargo test --release -p lco-overlay --test guide_share -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
fn repaint_cost_of_a_running_clip() {
    // one Slint platform per thread: each size has its own
    for (w, h) in [(1920, 1080), (2560, 1440)] {
        std::thread::spawn(move || measure(w, h)).join().unwrap();
    }
}

fn measure(w: u32, h: u32) {
    let mut s = Strip::sized(&format!("cost-{h}"), w, h);
    // the Share tab, and the clip grown on it
    s.p.open_on(3, 0);
    s.p.settle();
    s.grow_clip();
    s.script.picture(0, [10, 20, 30, 255]);
    s.until("the picture", |s| s.text("preview-state") == "playing");
    s.p.settle();
    let (mut times, mut pixels) = (Vec::new(), 0);
    for k in 0..60u32 {
        let c = (k * 4) as u8;
        s.script.picture(k as usize % 2, [c, 255 - c, 128, 255]);
        s.script.push(Event::Time {
            pos: f64::from(k) / 60.0,
            dur: 30.0,
        });
        s.turn(Instant::now());
        if let Some(d) = s.p.render() {
            times.push(d.time);
            pixels = pixels.max(d.pixels);
        }
    }
    times.sort();
    let (pw, ph) = pip_size(h);
    let sum: Duration = times.iter().sum();
    println!(
        "{w}x{h}, picture {pw}x{ph}: {} repaints, mean {:?}, median {:?}, max {:?}, at most {pixels} pixels",
        times.len(),
        sum.checked_div(times.len() as u32),
        times.get(times.len() / 2),
        times.last(),
    );
}
