//! Tests of the Share tab state machine. No child process: the players are scripted and the thumbnails are ready.

use std::time::UNIX_EPOCH;

use super::script::{Script, scripted};
use super::*;
use crate::share::{Menu, Row};

const RED: [u8; 4] = [200, 30, 30, 255];

struct Rig {
    dir: PathBuf,
    tab: ShareTab,
    script: Script,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

fn date(path: &Path, secs: u64) {
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("lco-share-tab-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cache")).unwrap();
        let (start, script) = scripted();
        let tab = ShareTab::new(dir.join("Pictures"), dir.join("Videos"), start)
            .with_dirs(dir.join("cache"), dir.join("Trash"));
        Rig { dir, tab, script }
    }

    /// A real little picture, made at `secs`.
    fn shot(&self, name: &str, secs: u64) -> PathBuf {
        let p = self.dir.join(format!("Pictures/Foyer/Alpha/{name}.png"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(8, 4, image::Rgb([9, 99, 199]))
            .save(&p)
            .unwrap();
        date(&p, secs);
        p
    }

    /// A clip nobody can decode, with its thumbnail and its length ready in the cache.
    fn clip(&self, name: &str, secs: u64) -> PathBuf {
        let p = self.dir.join(format!("Videos/Foyer/Beta/{name}.mp4"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"not a clip").unwrap();
        date(&p, secs);
        let id = captures::id(&self.cap(&p));
        image::RgbImage::from_pixel(32, 18, image::Rgb([1, 2, 3]))
            .save(self.cache(&id, "jpg"))
            .unwrap();
        std::fs::write(self.cache(&id, "len"), "30.0").unwrap();
        p
    }

    fn cache(&self, id: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("cache/{id}.{ext}"))
    }

    fn cap(&self, p: &Path) -> Capture {
        captures::scan_with(
            &self.dir.join("Pictures"),
            &self.dir.join("Videos"),
            None,
            MAX,
            &self.dir.join("cache"),
        )
        .into_iter()
        .find(|c| c.path == p)
        .unwrap()
    }

    /// Ticks as a host does, until `done` says so.
    fn until(&mut self, what: &str, done: impl Fn(&mut ShareTab) -> bool) -> Vec<Tick> {
        let end = Instant::now() + Duration::from_secs(20);
        let mut all = Vec::new();
        while !done(&mut self.tab) {
            assert!(Instant::now() < end, "waited too long for {what}");
            std::thread::sleep(Duration::from_millis(2));
            all.push(self.tab.tick(Instant::now()));
        }
        all
    }

    /// Shows the tab and waits until every thread is done.
    fn show(&mut self) {
        self.tab.show();
        self.quiet();
    }

    /// Nothing runs on a thread and no card wants its picture.
    fn quiet(&mut self) -> Vec<Tick> {
        self.until("the threads", |t| t.jobs == 0 && t.wanted().is_none())
    }

    fn act(&mut self, what: &str) -> Effect {
        self.tab.act(what, now())
    }

    fn view(&self) -> View {
        self.tab.view(now())
    }

    fn titles(&self) -> Vec<String> {
        self.tab
            .list
            .iter()
            .map(|(_, c)| c.path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    fn here(&self) -> String {
        self.titles()[self.tab.cursor].clone()
    }

    /// Grows the card at the cursor and gives its player the first picture.
    fn play(&mut self) {
        self.act("open");
        // the player is docked before its thread's answer arrives: `every` reads 50 ms until it has
        self.until("the player", |t| {
            t.jobs == 0 && t.grown.as_ref().is_some_and(|g| g.player.is_some())
        });
        self.script.picture(0, RED);
        let t = self.tab.tick(Instant::now());
        assert!(t.frame && t.changed);
        assert_eq!(self.view().preview_state, "playing");
    }

    /// Waits until the players are ended: it happens on a thread.
    fn ended(&mut self) {
        let s = self.script.clone();
        self.until("the end of the player", move |_| s.alive() == 0);
    }
}

fn row(id: &str, enabled: bool) -> Row {
    Row {
        id: id.into(),
        label: id.into(),
        hint: String::new(),
        enabled,
    }
}

fn menu(enabled: bool) -> Menu {
    Menu {
        top: Vec::new(),
        options: vec![row("share.save.15", enabled), row("share.save.30", enabled)],
    }
}

#[test]
fn the_strip_is_clips_and_screenshots_newest_first() {
    let mut r = Rig::new("order");
    assert_eq!(r.view(), View::default(), "nothing is said before the scan");
    r.shot("a", 1000);
    r.clip("b", 3000);
    r.shot("c", 2000);
    r.show();
    assert_eq!(r.titles(), ["b", "c", "a"]);
    let v = r.view();
    let kinds: Vec<_> = v.items.iter().map(|i| i.kind).collect();
    assert_eq!(kinds, ["clip", "shot", "shot"]);
    assert_eq!(v.items[0].title, "Beta");
    assert_eq!(v.items[0].length_text, "0:30");
    assert_eq!(v.items[1].length_text, "");
    assert!(v.items.iter().all(|i| i.thumb.is_some()));
    assert_eq!(
        (v.cursor, v.preview_state, v.empty_text.as_str()),
        (0, "", "")
    );
    assert_eq!(r.tab.every(), None, "nothing moves");
}

#[test]
fn an_empty_strip_says_so_and_takes_no_words() {
    let mut r = Rig::new("empty");
    r.show();
    assert_eq!(
        r.view().empty_text,
        "Your clips and screenshots show up here."
    );
    assert!(!r.tab.nudge(1));
    for w in [
        "open",
        "toggle",
        "menu",
        "menu:folder",
        "menu:delete",
        "confirm",
        "cancel",
        "close",
        "x",
    ] {
        assert_eq!(r.act(w), Effect::None, "{w}");
    }
    assert_eq!(r.view().preview_state, "");
    assert_eq!(r.tab.every(), None);
}

#[test]
fn over_a_game_only_its_captures_are_there() {
    let mut r = Rig::new("one-game");
    r.shot("a", 1000);
    r.shot("b", 2000);
    r.clip("c", 3000);
    r.tab.set_game(Some("Alpha"));
    r.show();
    assert_eq!(r.titles(), ["b", "a"]);
    r.tab.nudge(1);
    r.act("open");
    assert_eq!(r.view().preview_state, "poster");
    // the same game again changes nothing
    r.tab.set_game(Some("Alpha"));
    assert_eq!((r.here().as_str(), r.tab.grown.is_some()), ("a", true));
    // another game: nothing of the one before stays, also not from a scan that is under way
    r.tab.refresh();
    r.tab.set_game(Some("Beta"));
    assert!(r.tab.grown.is_none() && r.titles().is_empty());
    assert_eq!(r.view().empty_text, "", "not read yet");
    r.quiet();
    assert_eq!(r.titles(), ["c"]);
    // the folder is the name as it is saved: `target_path` cleans it the same way
    r.tab.set_game(Some(" Be/ta. "));
    r.quiet();
    assert_eq!(
        r.view().empty_text,
        "This game's clips and screenshots show up here."
    );
    r.tab.set_game(Some(" Beta. "));
    r.quiet();
    assert_eq!(r.titles(), ["c"]);
    // while the tab is away the old scan does not come in late
    r.tab.leave();
    r.tab.set_game(None);
    r.show();
    assert_eq!(r.titles(), ["c", "b", "a"]);
}

#[test]
fn the_cursor_stays_on_its_capture_when_new_ones_come() {
    let mut r = Rig::new("cursor");
    for (i, n) in ["a", "b", "c"].iter().enumerate() {
        r.shot(n, 1000 + i as u64);
    }
    r.show();
    // at the newest it stays at the newest
    r.shot("d", 2000);
    r.tab.refresh();
    r.quiet();
    assert_eq!(r.here(), "d");
    // elsewhere it stays on its capture
    assert!(r.tab.nudge(2));
    assert_eq!(r.here(), "b");
    let e = r.shot("e", 3000);
    r.tab.refresh();
    r.quiet();
    assert_eq!((r.here().as_str(), r.tab.cursor), ("b", 3));
    // and when that is gone, at its place
    std::fs::remove_file(r.dir.join("Pictures/Foyer/Alpha/b.png")).unwrap();
    std::fs::remove_file(e).unwrap();
    r.tab.refresh();
    r.quiet();
    assert_eq!(r.titles(), ["d", "c", "a"]);
    assert_eq!(r.tab.cursor, 2);
}

#[test]
fn a_nudge_stops_at_both_ends() {
    let mut r = Rig::new("ends");
    for i in 0..3 {
        r.shot(&format!("s{i}"), 1000 + i);
    }
    r.show();
    assert!(!r.tab.nudge(-1));
    assert!(r.tab.nudge(1));
    assert!(r.tab.nudge(i32::MAX));
    assert_eq!(r.tab.cursor, 2);
    assert!(!r.tab.nudge(1));
    assert!(r.tab.nudge(i32::MIN));
    assert_eq!(r.tab.cursor, 0);
}

#[test]
fn a_nudge_wakes_the_host_for_the_new_thumbnails() {
    let mut r = Rig::new("wake");
    for i in 0..12 {
        r.shot(&format!("s{i:02}"), 1000 + i);
    }
    r.show();
    assert_eq!(r.tab.every(), None);
    let with = |r: &Rig| {
        let v = r.view();
        (0..12)
            .filter(|i| v.items[*i].thumb.is_some())
            .collect::<Vec<_>>()
    };
    assert_eq!(with(&r), [0, 1, 2, 3]);
    let first = r.view().items[3].thumb.clone().unwrap();
    r.tab.nudge(3);
    assert!(r.tab.every().is_some(), "cards without a picture");
    r.quiet();
    assert_eq!(with(&r), [0, 1, 2, 3, 4, 5, 6]);
    let again = r.view().items[3].thumb.clone().unwrap();
    assert!(
        Arc::ptr_eq(&first, &again),
        "the same picture is not made twice"
    );
    // far away the old ones are given back
    r.tab.nudge(7);
    r.quiet();
    // near the end the strip shows the last three cards: two before the cursor need a picture too
    assert_eq!(with(&r), [6, 8, 9, 10, 11]);
}

#[test]
fn a_thumbnail_that_cannot_be_made_is_tried_once() {
    let mut r = Rig::new("nothumb");
    let p = r.shot("a", 1000);
    std::fs::write(&p, b"broken").unwrap();
    date(&p, 1000);
    r.show();
    assert_eq!(r.tab.no_thumb.len(), 1);
    assert!(r.view().items[0].thumb.is_none());
    assert_eq!(r.tab.every(), None);
}

#[test]
fn a_thumbnail_another_program_makes_is_waited_for() {
    let mut r = Rig::new("busy");
    let p = r.shot("a", 1000);
    let id = captures::id(&r.cap(&p));
    let t0 = Instant::now();
    r.tab.show();
    r.until("the scan", |t| t.scanned);
    r.quiet();
    // as if the thread had said "busy"
    r.tab.thumbs.clear();
    let mut t = Tick::default();
    r.tab.take(Msg::Thumb(id, Thumb::Busy), t0, &mut t);
    assert_eq!(r.tab.every(), Some(BUSY));
    r.tab.tick(t0);
    assert!(r.tab.thumb_job.is_none(), "it waits");
    r.tab.tick(t0 + BUSY);
    assert!(r.tab.thumb_job.is_some(), "it tries again");
    r.quiet();
    assert!(r.view().items[0].thumb.is_some());
}

#[test]
fn a_scan_that_broke_keeps_the_list() {
    let mut r = Rig::new("lost");
    r.shot("a", 1000);
    r.show();
    r.tab.work(Msg::Started, || panic!("on purpose"));
    r.quiet();
    assert_eq!(r.titles(), ["a"]);
    // and an older scan does not win over a newer one
    let old = r.tab.scan_seq;
    r.shot("b", 2000);
    r.tab.refresh();
    r.quiet();
    r.tab.take(
        Msg::Scanned(old, Vec::new()),
        Instant::now(),
        &mut Tick::default(),
    );
    assert_eq!(r.titles(), ["b", "a"]);
}

#[test]
fn a_clip_plays_pauses_and_shrinks_back() {
    let mut r = Rig::new("play");
    let p = r.clip("c", 1000);
    r.show();
    r.tab.set_size((64, 36));
    assert!(!r.tab.holds_music());
    r.act("open");
    let v = r.view();
    assert_eq!((v.preview_state, v.preview_has_image), ("poster", false));
    assert_eq!(v.preview_id, v.items[0].id);
    assert!(r.tab.holds_music(), "from the press on");
    assert!(r.tab.picture().is_none());
    r.until("the player", |t| {
        t.jobs == 0 && t.grown.as_ref().unwrap().player.is_some()
    });
    assert_eq!(r.script.started(), [(p, (64, 36), true)]);
    r.script.picture(1, RED);
    r.script.push(Event::Time {
        pos: 12.4,
        dur: 30.0,
    });
    let t = r.tab.tick(Instant::now());
    assert!(t.frame && t.changed);
    let (px, size) = r.tab.picture().unwrap();
    assert_eq!(
        (size, px.len(), &px[..4]),
        ((64, 36), 64 * 36 * 4, &RED[..])
    );
    let v = r.view();
    assert_eq!((v.preview_state, v.preview_has_image), ("playing", true));
    assert_eq!(v.preview_time_text, "0:12 / 0:30");
    assert!((v.preview_progress - 12.4 / 30.0).abs() < 1e-5);
    assert_eq!(v.preview_hints[0], ("a", "Pause".to_string()));
    assert_eq!(r.tab.every(), Some(Duration::from_millis(4)));

    r.act("toggle");
    let v = r.view();
    assert_eq!(
        (v.preview_state, &v.preview_hints[0].1[..]),
        ("paused", "Play")
    );
    assert!(r.tab.holds_music(), "a pause does not start the music");
    assert_eq!(r.tab.every(), Some(Duration::from_millis(250)));
    r.act("toggle");
    assert_eq!(r.view().preview_state, "playing");
    assert_eq!(r.script.commands(), ["pause", "resume"]);

    r.act("close");
    assert_eq!(
        (r.view().preview_state, r.view().preview_id.as_str()),
        ("", "")
    );
    assert!(!r.tab.holds_music());
    r.ended();
    assert_eq!(r.tab.every(), None);
}

/// The seeks asked of the players so far.
fn seeks(r: &Rig) -> Vec<String> {
    let mut c = r.script.commands();
    c.retain(|c| c.starts_with("seek"));
    c
}

#[test]
fn left_and_right_skip_five_seconds_in_a_clip() {
    let mut r = Rig::new("skip");
    r.clip("a", 1000);
    r.clip("b", 2000);
    r.show();
    r.play();
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let time = |r: &Rig, pos: f64| r.script.push(Event::Time { pos, dur: 30.0 });
    let words = |r: &Rig| r.view().preview_time_text;
    time(&r, 12.4);
    r.tab.tick(at(0));

    // the bar goes with the press, and a time from before it does not take it back
    r.act("forward");
    assert_eq!(seeks(&r), ["seek 17.40"]);
    assert_eq!(words(&r), "0:17 / 0:30");
    time(&r, 12.6);
    r.tab.tick(at(10));
    assert_eq!(words(&r), "0:17 / 0:30");
    // a second press counts from the first, though the player is not there yet
    r.act("forward");
    assert_eq!(seeks(&r).last().unwrap(), "seek 22.40");
    time(&r, 17.4); // from the first press
    r.tab.tick(at(20));
    assert_eq!(words(&r), "0:22 / 0:30");
    time(&r, 22.45);
    r.script.picture(1, RED);
    r.tab.tick(at(30));
    assert!(r.tab.grown.as_ref().unwrap().skip.is_none(), "landed");
    time(&r, 23.2);
    r.tab.tick(at(800));
    assert_eq!(words(&r), "0:23 / 0:30");

    // the end: no further than half a second before it, and there it stays
    r.act("forward");
    r.act("forward");
    r.act("forward");
    assert_eq!(
        seeks(&r)[2..],
        ["seek 28.20", "seek 29.50"],
        "nothing is asked for twice"
    );
    // the clip loops: the start is next to the end
    time(&r, 0.2);
    r.tab.tick(at(900));
    assert_eq!(words(&r), "0:00 / 0:30");

    // the start
    time(&r, 3.0);
    r.script.picture(0, RED);
    r.tab.tick(at(1000));
    r.act("rewind");
    r.act("rewind");
    assert_eq!(seeks(&r)[4..], ["seek 0.00"]);
    let v = r.view();
    assert_eq!(
        (v.preview_progress, v.preview_state, v.cursor),
        (0.0, "playing", 0),
        "it is still the same clip, and it plays"
    );
    assert_eq!(r.script.started().len(), 1);
    r.act("close");
    r.ended();
}

#[test]
fn a_skip_the_player_does_not_answer_is_given_up() {
    let mut r = Rig::new("skip-lost");
    r.clip("a", 1000);
    r.show();
    r.play();
    let start = Instant::now();
    r.act("forward");
    let mut now = start;
    for _ in 0..3 {
        now += Duration::from_secs(1);
        r.script.push(Event::Time {
            pos: 12.0,
            dur: 30.0,
        });
        r.tab.tick(now);
    }
    assert_eq!(r.view().preview_time_text, "0:12 / 0:30");
    assert!(r.tab.grown.as_ref().unwrap().skip.is_none());
}

#[test]
fn a_paused_clip_skips_and_stays_paused() {
    let mut r = Rig::new("skip-paused");
    r.clip("a", 1000);
    r.show();
    r.play();
    r.act("toggle");
    assert_eq!(r.tab.every(), Some(Duration::from_millis(250)));
    r.act("forward");
    assert_eq!(r.view().preview_time_text, "0:05 / 0:30");
    // looked for as in a playing clip until the new place is on the screen
    assert_eq!(r.tab.every(), Some(Duration::from_millis(4)));
    r.script.push(Event::Time {
        pos: 5.0,
        dur: 30.0,
    });
    r.tab.tick(Instant::now());
    assert_eq!(r.tab.every(), Some(Duration::from_millis(4)));
    r.script.picture(1, RED);
    let t = r.tab.tick(Instant::now());
    assert!(t.frame);
    assert_eq!(r.tab.every(), Some(Duration::from_millis(250)));
    assert_eq!(r.view().preview_state, "paused");
    assert_eq!(r.script.commands(), ["pause", "seek 5.00"]);
}

#[test]
fn a_clip_says_where_a_skip_has_nowhere_to_go() {
    let mut r = Rig::new("skip-ends");
    r.clip("c", 1000);
    r.shot("s", 500);
    r.show();
    let ends = |r: &Rig| {
        let v = r.view();
        (v.preview_at_start, v.preview_at_end)
    };
    assert_eq!(ends(&r), (false, false), "nothing is grown");
    r.act("open");
    assert_eq!(ends(&r), (true, true), "no picture yet");
    r.play();
    for (pos, want) in [
        (0.0, (true, false)),
        (0.2, (false, false)),
        (12.0, (false, false)),
        (29.4, (false, false)),
        (29.6, (false, true)),
    ] {
        r.script.push(Event::Time { pos, dur: 30.0 });
        r.tab.tick(Instant::now());
        assert_eq!(ends(&r), want, "at {pos}");
        // it is what a press finds, too
        for (what, stuck) in [("rewind", want.0), ("forward", want.1)] {
            r.script.forget();
            r.tab.grown.as_mut().unwrap().pos = pos;
            r.act(what);
            assert_eq!(r.script.commands().is_empty(), stuck, "{what} at {pos}");
            r.tab.grown.as_mut().unwrap().skip = None;
        }
    }
    // the same keys lead on to other captures there
    r.tab.close_preview();
    r.tab.cursor = 1;
    r.act("open");
    assert_eq!(ends(&r), (false, false), "a screenshot");
    // held on, they do so over a clip too, as far as there are captures
    r.shot("t", 1500);
    r.tab.refresh();
    r.quiet();
    assert_eq!(
        (r.titles(), r.here()),
        (vec!["t".into(), "c".into(), "s".into()], "s".into())
    );
    r.act("rewind");
    assert_eq!(
        (r.here(), ends(&r)),
        ("c".into(), (false, false)),
        "a clip on the way"
    );
    r.act("rewind");
    r.act("forward");
    r.act("forward");
    r.act("rewind");
    assert_eq!(r.here(), "c");
    r.tab.browsed = None;
    assert_eq!(
        ends(&r),
        (true, true),
        "and then it is the clip's own, which has no picture yet"
    );
}

#[test]
fn a_skip_waits_for_the_menu_and_steps_where_there_is_nothing_to_skip() {
    let mut r = Rig::new("skip-not");
    r.clip("a", 1000);
    r.shot("b", 2000);
    r.clip("c", 3000);
    r.show();
    // nothing is grown: the words are nothing
    r.act("forward");
    assert_eq!((r.tab.cursor, r.view().preview_id.as_str()), (0, ""));
    // a clip without a picture yet: nothing to seek in, and it is not left either
    r.act("open");
    r.act("forward");
    assert_eq!((seeks(&r).len(), r.tab.cursor), (0, 0));
    r.act("close");
    r.quiet();
    r.play();
    r.act("menu");
    r.act("forward");
    r.act("menu:delete");
    r.act("forward");
    assert_eq!(seeks(&r).len(), 0, "the menu and the question wait");
    r.act("cancel");
    // a screenshot: the capture after it, and the one before it
    assert!(r.tab.nudge(1));
    r.act("rewind");
    assert_eq!(r.tab.cursor, 0);
    assert!(r.tab.nudge(1));
    r.act("forward");
    assert_eq!(r.tab.cursor, 2);
    // a clip that cannot be played
    r.quiet();
    r.script.push(Event::Failed("broken".into()));
    r.tab.tick(Instant::now());
    assert_eq!(r.view().preview_state, "failed");
    r.act("rewind");
    assert_eq!(r.tab.cursor, 1);
    r.act("close");
    r.ended();
}

#[test]
fn a_direction_held_over_screenshots_goes_on_over_the_clips() {
    let mut r = Rig::new("skip-held");
    r.shot("a", 1000);
    r.clip("b", 2000);
    r.shot("c", 3000);
    r.show();
    r.act("open");
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    r.tab.skip(1, at(0));
    assert_eq!(r.here(), "b");
    r.until("the player", |t| t.grown.as_ref().unwrap().player.is_some());
    r.script.picture(0, RED);
    r.tab.tick(at(300));
    // the first repeat of a held key comes after 0.4 s, the next ones sooner
    r.tab.skip(1, at(400));
    assert_eq!((r.here().as_str(), seeks(&r).len()), ("a", 0));
    r.tab.skip(-1, at(500));
    assert_eq!(r.here(), "b");
    r.until("the player", |t| t.grown.as_ref().unwrap().player.is_some());
    r.script.picture(0, RED);
    r.tab.tick(at(900));
    // a press of its own skips
    r.tab.skip(1, at(1100));
    assert_eq!(
        (r.here(), seeks(&r)),
        ("b".into(), vec!["seek 5.00".into()])
    );
    // and a hold that began in the clip stays in it
    r.tab.skip(1, at(1500));
    assert_eq!((r.here().as_str(), seeks(&r).len()), ("b", 2));
}

#[test]
fn a_skip_is_no_slow_picture_in_the_log() {
    let mut r = Rig::new("skip-pace");
    r.clip("a", 1000);
    r.show();
    r.play();
    let start = Instant::now();
    let show = |r: &mut Rig, ms: u64| {
        r.script.picture(1, RED);
        r.tab.tick(start + Duration::from_millis(ms));
    };
    show(&mut r, 1000);
    show(&mut r, 1016);
    r.act("forward");
    show(&mut r, 1032); // still from before
    r.script.push(Event::Time {
        pos: 5.0,
        dur: 30.0,
    });
    show(&mut r, 1232);
    show(&mut r, 1248);
    show(&mut r, 1264);
    let line = r.tab.grown.as_ref().unwrap().pace.line().unwrap();
    assert!(line.contains("the longest wait 16 ms"), "{line}");
}

#[test]
fn a_pause_before_the_first_picture_holds() {
    let mut r = Rig::new("early");
    r.clip("c", 1000);
    r.show();
    r.act("open");
    r.act("toggle");
    assert_eq!(r.view().preview_state, "paused");
    r.until("the player", |t| t.grown.as_ref().unwrap().player.is_some());
    r.script.picture(0, RED);
    r.tab.tick(Instant::now());
    assert_eq!(r.script.commands(), ["pause"]);
    assert_eq!(r.view().preview_state, "paused");
    assert!(r.view().preview_has_image);
}

#[test]
fn a_player_that_comes_after_the_close_is_ended() {
    let mut r = Rig::new("late");
    r.clip("c", 1000);
    r.show();
    for _ in 0..40 {
        r.act("open");
        r.act("close");
    }
    r.quiet();
    r.ended();
    assert!(r.tab.grown.is_none());
    assert!(lock(&r.tab.dock).arrived.is_none());
    // the same when it had arrived but no tick took it in
    r.act("open");
    let dock = r.tab.dock.clone();
    r.until("the arrival", |t| {
        // hold the tick off: only look at the dock
        let there = lock(&dock).arrived.is_some();
        there || t.grown.as_ref().is_some_and(|g| g.player.is_some())
    });
    r.act("close");
    r.quiet();
    r.ended();
}

#[test]
fn a_grown_preview_goes_along_with_the_strip() {
    let mut r = Rig::new("along");
    let a = r.clip("a", 1000);
    r.shot("b", 2000);
    let c = r.clip("c", 3000);
    r.show();
    r.play();
    assert!(r.tab.nudge(1));
    let v = r.view();
    assert_eq!((v.cursor, &v.preview_id), (1, &v.items[1].id));
    assert!(!r.tab.holds_music(), "a screenshot has no sound");
    r.quiet();
    let v = r.view();
    assert_eq!((v.preview_state, v.preview_has_image), ("poster", true));
    assert_eq!(
        (v.preview_time_text.as_str(), v.preview_progress),
        ("", 0.0)
    );
    assert_eq!(r.tab.picture().unwrap().1, (8, 4), "never scaled up");
    r.tab.nudge(1);
    r.until("the player", |t| t.grown.as_ref().unwrap().player.is_some());
    let files: Vec<_> = r.script.started().into_iter().map(|s| s.0).collect();
    assert_eq!(files, [c, a]);
    // at the end of the strip the clip simply goes on
    assert!(!r.tab.nudge(1));
    assert_eq!(r.script.started().len(), 2);
    r.act("close");
    r.ended();
}

#[test]
fn a_big_screenshot_is_cut_down_to_the_preview() {
    let mut r = Rig::new("big");
    let p = r.shot("a", 1000);
    image::RgbImage::new(1920, 1080).save(&p).unwrap();
    r.show();
    r.tab.set_size((640, 360));
    r.act("open");
    let t = r.quiet();
    assert!(t.iter().any(|t| t.frame));
    assert_eq!(r.tab.picture().unwrap().1, (640, 360));
    assert_eq!(r.act("toggle"), Effect::None);
    assert_eq!(r.view().preview_state, "poster", "nothing to pause");
}

#[test]
fn what_cannot_be_shown_says_so() {
    let mut r = Rig::new("fail");
    let s = r.shot("s", 1000);
    r.clip("c", 2000);
    r.show();
    // the player does not start
    r.script.refuse("no mpv");
    r.act("open");
    r.quiet();
    let v = r.view();
    assert_eq!(
        (v.preview_state, v.preview_note.as_str()),
        ("failed", "Could not play this clip")
    );
    assert!(!v.preview_has_image);
    assert_eq!(v.preview_time_text, "");
    assert!(!r.tab.holds_music(), "the music comes back");
    r.act("close");
    // the player dies on the way
    r.play();
    r.script.push(Event::Failed("gone".into()));
    let t = r.tab.tick(Instant::now());
    assert!(t.changed && !t.frame);
    assert_eq!(r.view().preview_state, "failed");
    assert!(r.tab.picture().is_none(), "the thumbnail is under the note");
    r.ended();
    assert_eq!(r.tab.every(), None);
    // B still closes it, and Start still reaches Delete
    r.act("menu");
    assert!(r.view().menu_open);
    r.act("close");
    r.act("close");
    assert_eq!(r.view().preview_state, "");
    // a screenshot that is no picture
    std::fs::write(&s, b"broken").unwrap();
    date(&s, 1000);
    r.tab.refresh();
    r.quiet();
    r.tab.nudge(1);
    r.act("open");
    r.quiet();
    assert_eq!(r.view().preview_note, "Could not open this screenshot");
}

#[test]
fn b_closes_one_level_at_a_time() {
    let mut r = Rig::new("levels");
    r.clip("a", 1000);
    r.clip("b", 2000);
    r.show();
    r.play();
    r.act("menu");
    let v = r.view();
    assert!(v.menu_open);
    assert_eq!(v.menu_title, "Beta");
    assert_eq!(v.menu, MENU);
    assert!(!r.tab.nudge(1), "the strip waits for the menu");
    assert_eq!(
        v.preview_hints.clone(),
        [("a", "Select".into()), ("b", "Back".into())]
    );
    r.act("toggle");
    assert_eq!(r.view().preview_state, "playing", "so does A");
    r.act("close");
    assert!(!r.view().menu_open);
    assert_eq!(r.view().preview_state, "playing");
    assert_eq!(r.view().preview_hints[0], ("a", "Pause".into()));
    r.act("menu");
    assert!(matches!(r.act("menu:delete"), Effect::AskDelete { .. }));
    let v = r.view();
    assert_eq!((v.menu_open, v.preview_state), (false, "paused"));
    assert!(!r.tab.nudge(1));
    r.act("menu");
    assert!(!r.view().menu_open, "the question is in front");
    r.act("close");
    assert_eq!(r.view().preview_state, "playing");
    assert_eq!(r.script.commands(), ["pause", "resume"]);
    r.act("close");
    assert_eq!(r.view().preview_state, "");
    r.ended();
}

#[test]
fn the_folder_of_the_game_is_opened() {
    let mut r = Rig::new("folder");
    let p = r.clip("c", 1000);
    r.show();
    r.play();
    assert_eq!(r.act("menu:folder"), Effect::None, "only from the menu");
    r.act("menu");
    let want = Effect::Folder(p.parent().unwrap().to_path_buf());
    assert_eq!(r.act("menu:folder"), want);
    assert_eq!(r.view().preview_state, "");
    r.ended();
}

#[test]
fn delete_asks_and_moves_to_the_trash() {
    let mut r = Rig::new("delete");
    r.clip("a", 1000);
    let b = r.clip("b", 2000);
    r.shot("c", 3000);
    r.show();
    let id = captures::id(&r.cap(&b));
    r.tab.nudge(1);
    r.play();
    // no
    r.act("menu");
    let Effect::AskDelete { title, line } = r.act("menu:delete") else {
        panic!("no question");
    };
    assert_eq!(title, "Delete this clip?");
    assert!(
        line.starts_with("Beta, ") && line.ends_with("0:30"),
        "{line}"
    );
    r.act("cancel");
    assert_eq!(r.view().preview_state, "playing");
    assert_eq!(r.act("confirm"), Effect::None, "the question is over");
    assert!(b.exists());
    // a clip the user had paused stays paused after a no
    r.act("toggle");
    r.act("menu");
    r.act("menu:delete");
    r.act("cancel");
    assert_eq!(r.view().preview_state, "paused");
    // yes
    r.act("menu");
    r.act("menu:delete");
    r.act("confirm");
    assert_eq!(r.view().preview_state, "");
    let said: Vec<_> = r.quiet().into_iter().filter_map(|t| t.said).collect();
    assert_eq!(said, [("Moved to the trash".to_string(), true)]);
    assert!(!b.exists());
    assert!(r.dir.join("Trash/files/b.mp4").exists());
    assert!(r.dir.join("Trash/info/b.mp4.trashinfo").exists());
    assert!(!r.cache(&id, "jpg").exists() && !r.cache(&id, "len").exists());
    assert_eq!(r.titles(), ["c", "a"]);
    assert_eq!(r.here(), "a", "the next older one is under the cursor");
    r.ended();
}

#[test]
fn the_strip_keeps_its_place_while_the_trash_works() {
    let mut r = Rig::new("deleteplace");
    for i in 0..5 {
        r.shot(&format!("s{i}"), 1000 + i);
    }
    r.show();
    r.tab.nudge(1);
    r.act("open");
    r.act("menu");
    r.act("menu:delete");
    r.act("confirm");
    r.tab.nudge(2);
    assert_eq!(r.here(), "s1");
    r.quiet();
    assert_eq!((r.titles().len(), r.here().as_str()), (4, "s1"));
}

#[test]
fn only_captures_of_foyer_are_deleted() {
    let mut r = Rig::new("foreign");
    let mine = r.shot("a", 1000);
    r.show();
    let other = r.dir.join("Pictures/holiday.png");
    std::fs::copy(&mine, &other).unwrap();
    r.act("open");
    r.tab.grown.as_mut().unwrap().cap.path = other.clone();
    r.act("menu");
    r.act("menu:delete");
    r.act("confirm");
    let said: Vec<_> = r.quiet().into_iter().filter_map(|t| t.said).collect();
    assert_eq!(said, [("It could not be deleted.".to_string(), false)]);
    assert!(other.exists() && mine.exists());
    assert_eq!(r.titles(), ["a"]);
}

#[test]
fn a_preview_closes_when_its_file_is_gone() {
    let mut r = Rig::new("gone");
    let c = r.clip("c", 2000);
    r.shot("s", 1000);
    r.show();
    r.play();
    r.act("menu");
    std::fs::remove_file(c).unwrap();
    r.tab.refresh();
    r.quiet();
    let v = r.view();
    assert_eq!(
        (v.preview_state, v.menu_open, v.items.len()),
        ("", false, 1)
    );
    r.ended();
}

#[test]
fn a_delete_of_a_file_that_is_gone_takes_its_card_away() {
    let mut r = Rig::new("deletegone");
    let a = r.shot("a", 2000);
    r.shot("b", 1000);
    r.show();
    r.act("open");
    r.act("menu");
    r.act("menu:delete");
    std::fs::remove_file(a).unwrap();
    r.act("confirm");
    let said: Vec<_> = r.quiet().into_iter().filter_map(|t| t.said).collect();
    assert_eq!(said, [("It could not be deleted.".to_string(), false)]);
    assert_eq!(r.titles(), ["b"]);
}

#[test]
fn the_options_and_the_preview_are_never_both_open() {
    let mut r = Rig::new("drop");
    r.clip("c", 1000);
    r.show();
    let m = menu(true);
    assert!(r.tab.options(&m).is_empty());
    assert!(r.tab.share_drop("toggle"));
    assert!(!r.tab.share_drop("open"), "open already");
    assert_eq!(r.tab.options(&m).len(), 2);
    r.play();
    assert!(!r.tab.drop_is_open(), "the preview closes the options");
    assert!(r.tab.share_drop("open"));
    assert_eq!(r.view().preview_state, "", "and the options the preview");
    assert!(!r.tab.share_drop("nonsense") && r.tab.drop_is_open());
    assert!(r.tab.share_drop("close") && !r.tab.drop_is_open());
    // they close by themselves when the recorder went away
    r.tab.share_drop("open");
    assert!(r.tab.options(&menu(false)).is_empty());
    assert!(!r.tab.drop_is_open());
    r.ended();
}

#[test]
fn a_row_that_runs_clears_the_screen() {
    let mut r = Rig::new("runs");
    r.clip("c", 1000);
    r.show();
    r.play();
    r.tab.row_runs();
    assert_eq!(r.view().preview_state, "");
    r.tab.share_drop("open");
    r.tab.row_runs();
    assert!(!r.tab.drop_is_open());
    r.ended();
}

#[test]
fn another_tab_keeps_the_place_and_a_closed_guide_does_not() {
    let mut r = Rig::new("leave");
    r.clip("a", 1000);
    r.shot("b", 2000);
    r.show();
    r.tab.nudge(1);
    r.play();
    r.tab.leave();
    assert!(!r.tab.shown() && !r.tab.holds_music());
    assert_eq!(r.view().preview_state, "");
    assert_eq!(r.tab.cursor, 1);
    assert!(r.view().items[1].thumb.is_some());
    r.ended();
    r.shot("c", 3000);
    r.tab.refresh();
    r.quiet();
    assert_eq!(r.titles().len(), 2, "nothing is read while it is not shown");
    r.show();
    assert_eq!((r.titles().len(), r.here().as_str()), (3, "a"));
    r.tab.rest();
    assert_eq!(r.tab.cursor, 0);
    assert!(
        r.view().items.iter().all(|i| i.thumb.is_none()),
        "given back"
    );
    assert_eq!(
        r.tab.every(),
        None,
        "and nobody makes them while it is closed"
    );
}

#[test]
fn a_guide_that_is_dropped_ends_the_player() {
    let mut r = Rig::new("dropped");
    r.clip("c", 1000);
    r.show();
    r.play();
    let (start, _) = scripted();
    r.tab = ShareTab::new(PathBuf::new(), PathBuf::new(), start);
    r.ended();
}

#[test]
fn the_sound_can_be_off() {
    let mut r = Rig::new("mute");
    r.clip("c", 1000);
    r.show();
    r.tab.set_sound(false);
    r.play();
    assert!(!r.script.started()[0].2);
    assert!(!r.tab.holds_music(), "a silent clip leaves the music alone");
}

#[test]
fn the_preview_is_bigger_on_a_big_screen() {
    assert_eq!(pip_size(0), (640, 360));
    assert_eq!(pip_size(720), (960, 540));
    assert_eq!(pip_size(1080), (1440, 810));
    assert_eq!(pip_size(1440), (1920, 1080));
    assert_eq!(pip_size(2160), (1920, 1080), "a clip has no more than that");
    for h in 360..2200 {
        let (w, h) = pip_size(h);
        assert!(w % 2 == 0 && h % 2 == 0 && (w * 9).abs_diff(h * 16) < 32);
    }
}

#[test]
fn a_thumbnail_that_is_busy_does_not_hold_the_others_back() {
    let mut r = Rig::new("starve");
    r.shot("older", 1000);
    let p = r.shot("newer", 2000);
    // what a maker that was killed leaves: the card stays "busy" for a minute
    let id = captures::id(&r.cap(&p));
    std::fs::create_dir_all(&r.tab.cache).unwrap();
    std::fs::write(r.tab.cache.join(format!("{id}.jpg.part")), b"").unwrap();
    r.tab.show();
    r.until("the other card's picture", |t| {
        t.thumbs.len() == 1 && t.thumb_job.is_none()
    });
    assert!(r.view().items[1].thumb.is_some());
    assert!(r.view().items[0].thumb.is_none());
    assert_eq!(
        r.tab.every(),
        Some(BUSY),
        "the busy one is still waited for"
    );
}

#[test]
fn the_log_says_how_smooth_a_clip_was() {
    let mut p = Shown::default();
    let mut now = Instant::now();
    assert_eq!(p.line(), None, "a screenshot, or a clip that never played");
    p.add(now);
    assert_eq!(p.line(), None);
    for ms in [20, 20, 5000, 20, 40] {
        now += Duration::from_millis(ms); // the five seconds are a pause
        p.add(now);
    }
    assert_eq!(
        p.line().unwrap(),
        "the clip was shown at 40.0 pictures a second (4 pictures, the longest wait 40 ms)"
    );
}

#[path = "share_tab_trim_tests.rs"]
mod trimming;
