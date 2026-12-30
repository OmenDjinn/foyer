//! Tests of the Captures page's wall: filters, pages, the cursor, delete, the words and sizes.

use std::collections::HashSet;
use std::time::{Duration, UNIX_EPOCH};

use super::super::script::scripted;
use super::super::*;
use super::Tally;

struct Rig {
    dir: PathBuf,
    tab: ShareTab,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

impl Rig {
    /// A 4 x 2 wall over an empty pair of folders.
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("lco-wall-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cache")).unwrap();
        let (start, _script) = scripted();
        let tab = ShareTab::new(dir.join("Pictures"), dir.join("Videos"), start)
            .with_dirs(dir.join("cache"), dir.join("Trash"))
            .with_wall(4, 2);
        Rig { dir, tab }
    }

    /// A file of `size` bytes made at `secs`; a clip gets its length and no thumbnail is made for either.
    fn put(&self, kind: Kind, game: &str, name: &str, secs: u64, size: u64) -> PathBuf {
        let (root, ext) = match kind {
            Kind::Clip => ("Videos", "mp4"),
            Kind::Shot => ("Pictures", "png"),
        };
        let p = self.dir.join(format!("{root}/Foyer/{game}/{name}.{ext}"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(size).unwrap();
        f.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
        p
    }

    /// `n` videos of `game`, the first name the newest.
    fn videos(&self, game: &str, n: u64, from: u64) {
        for i in 0..n {
            self.put(
                Kind::Clip,
                game,
                &format!("{game}{i}"),
                from - i,
                1024 * 1024,
            );
        }
    }

    fn settle(&mut self) {
        let end = Instant::now() + Duration::from_secs(20);
        while self.tab.jobs > 0 || self.tab.wanted().is_some() {
            assert!(Instant::now() < end, "the threads");
            std::thread::sleep(Duration::from_millis(2));
            self.tab.tick(Instant::now());
        }
    }

    fn open(&mut self) {
        self.tab.open_wall();
        self.settle();
    }

    fn view(&self) -> super::WallView {
        self.tab.wall_view(now())
    }

    fn here(&self) -> String {
        let c = &self.tab.list[self.tab.cursor].1;
        c.path.file_stem().unwrap().to_string_lossy().into_owned()
    }

    fn act(&mut self, what: &str) -> Effect {
        self.tab.act(what, now())
    }
}

#[test]
fn holds_every_capture_past_the_strips_limit() {
    let mut r = Rig::new("all");
    r.videos("Alpha", MAX as u64 + 5, 10_000);
    r.open();
    let v = r.view();
    assert_eq!((v.count, v.pages, v.view.items.len()), (35, 5, 8));
    assert_eq!(v.page_text, "1 of 5");
}

#[test]
fn tabs_and_the_game_filter() {
    let mut r = Rig::new("filter");
    r.videos("Alpha", 2, 500);
    r.videos("Beta", 1, 900);
    r.put(Kind::Shot, "Gamma", "g", 700, 2048);
    r.open();
    let v = r.view();
    assert_eq!((v.kind, v.count, v.game_text.as_str()), (0, 3, "All games"));
    assert_eq!(v.kinds, ["Videos", "Screenshots", "All"]);
    assert_eq!(v.count_text, "3 videos \u{b7} 3 MB");
    assert!(r.tab.set_kind(1));
    assert_eq!(r.view().count_text, "1 screenshot \u{b7} 2 KB");
    assert!(r.tab.set_kind(2));
    assert_eq!(r.view().count_text, "3 videos, 1 screenshot \u{b7} 3 MB");
    assert!(!r.tab.set_kind(2) && !r.tab.set_kind(3));
    // the games with the newest capture first, then all again
    for want in ["Beta", "Gamma", "Alpha", "All games"] {
        assert!(r.tab.next_game());
        assert_eq!(r.view().game_text, want);
    }
    // a game with nothing on this tab says so
    r.tab.set_kind(0);
    r.tab.next_game();
    r.tab.next_game();
    let v = r.view();
    assert_eq!(
        (v.count, v.view.empty_text.as_str()),
        (0, "No videos of Gamma")
    );
    assert_eq!(v.count_text, "");
    r.tab.set_kind(1);
    r.tab.next_game();
    assert_eq!(r.view().view.empty_text, "No screenshots of Alpha");
}

#[test]
fn opens_on_videos_and_all_games_again() {
    let mut r = Rig::new("again");
    r.videos("Alpha", 3, 500);
    r.open();
    r.tab.next_game();
    r.tab.set_kind(2);
    r.tab.move_by(1, 0);
    r.tab.rest();
    r.open();
    let v = r.view();
    assert_eq!(
        (v.kind, v.view.cursor, v.game_text.as_str()),
        (0, 0, "All games")
    );
}

#[test]
fn empty_words() {
    let mut r = Rig::new("empty");
    r.open();
    assert_eq!(r.view().view.empty_text, "No captures yet");
    assert_eq!(r.tab.tally(), Some(Tally::default()));
    assert_eq!(r.tab.tally().unwrap().text(), "");
    assert_eq!(r.tab.wall_hints(false), [("b", "Back")]);
    r.put(Kind::Shot, "Alpha", "s", 100, 10);
    r.tab.refresh();
    r.settle();
    assert_eq!(r.view().view.empty_text, "No videos yet");
    assert_eq!(r.tab.tally().unwrap().text(), "1 screenshot");
    assert_eq!(r.tab.newest_video(), None);
}

#[test]
fn the_cursor_on_the_grid_and_the_pages() {
    let mut r = Rig::new("grid");
    r.videos("Alpha", 11, 10_000);
    r.open();
    let t = &mut r.tab;
    assert!(!t.move_by(-1, 0) && !t.move_by(0, -1) && !t.turn(-1));
    assert!(t.move_by(0, 1));
    assert_eq!(t.cursor, 4);
    assert!(!t.move_by(0, 1));
    // past the right edge: the next page, the same row if it has one
    for _ in 0..3 {
        assert!(t.move_by(1, 0));
    }
    assert_eq!(t.cursor, 7);
    assert!(t.move_by(1, 0));
    assert_eq!(t.cursor, 10, "page 2 has 3 cards: its second row is none");
    assert!(!t.move_by(1, 0));
    assert!(t.turn(-1));
    assert_eq!(t.cursor, 2);
    assert!(t.turn(1));
    assert_eq!((t.cursor, t.wall_view(now()).view.cursor), (10, 2));
    // back over the left edge: the row's last card
    t.turn(-1);
    t.turn(1);
    assert!(t.move_by(-1, 0) && t.move_by(-1, 0));
    assert_eq!(t.cursor, 8);
    assert!(t.move_by(-1, 0));
    assert_eq!(t.cursor, 3);
    assert!(t.select(5));
    assert_eq!(t.cursor, 5);
    assert!(!t.select(8));
}

#[test]
fn down_into_a_short_row_takes_its_last_card() {
    let mut r = Rig::new("short");
    r.videos("Alpha", 6, 10_000);
    r.open();
    for _ in 0..3 {
        r.tab.move_by(1, 0);
    }
    assert!(r.tab.move_by(0, 1));
    assert_eq!(r.tab.cursor, 5);
}

#[test]
fn the_menu_over_a_card_and_delete() {
    let mut r = Rig::new("delete");
    r.videos("Alpha", 10, 10_000);
    r.open();
    r.tab.move_by(1, 0);
    r.act("menu");
    let v = r.view();
    assert!(v.view.menu_open && v.view.preview_id.is_empty());
    assert_eq!(v.view.menu_title, "Alpha");
    assert_eq!(r.tab.wall_hints(false), [("a", "Select"), ("b", "Back")]);
    assert!(!r.tab.move_by(1, 0) && !r.tab.turn(1) && !r.tab.next_game());
    r.act("close");
    assert!(!r.view().view.menu_open);
    r.act("menu");
    assert!(matches!(r.act("menu:delete"), Effect::AskDelete { .. }));
    r.act("cancel");
    assert!(!r.tab.asking());
    r.act("menu");
    r.act("menu:delete");
    r.act("confirm");
    r.settle();
    // the cursor stays at its place
    assert_eq!((r.tab.cursor, r.here().as_str()), (1, "Alpha2"));
    assert_eq!(r.view().count, 9);
    assert_eq!(r.tab.tally().unwrap().videos, 9);
    assert!(!r.dir.join("Videos/Foyer/Alpha/Alpha1.mp4").exists());
    assert!(r.dir.join("Trash/files/Alpha1.mp4").exists());
}

#[test]
fn a_question_over_a_card_that_went_is_over() {
    let mut r = Rig::new("gone");
    r.videos("Alpha", 2, 10_000);
    r.open();
    r.act("menu");
    r.act("menu:delete");
    std::fs::remove_file(r.dir.join("Videos/Foyer/Alpha/Alpha0.mp4")).unwrap();
    r.tab.refresh();
    r.settle();
    assert!(!r.tab.asking());
    r.act("confirm");
    r.settle();
    assert!(r.dir.join("Videos/Foyer/Alpha/Alpha1.mp4").exists());
}

#[test]
fn the_folder_of_a_card() {
    let mut r = Rig::new("folder");
    r.videos("Alpha", 1, 10_000);
    r.open();
    r.act("menu");
    assert_eq!(
        r.act("menu:folder"),
        Effect::Folder(r.dir.join("Videos/Foyer/Alpha"))
    );
    assert!(!r.view().view.menu_open);
}

#[test]
fn the_legend_of_the_wall() {
    let mut r = Rig::new("hints");
    r.videos("Alpha", 1, 10_000);
    r.put(Kind::Shot, "Alpha", "s", 100, 10);
    r.open();
    assert_eq!(
        r.tab.wall_hints(false),
        [
            ("a", "Play"),
            ("b", "Back"),
            ("x", "Filter by game"),
            ("start", "Options")
        ]
    );
    assert_eq!(
        r.tab.wall_hints(true),
        [("b", "Back"), ("x", "Filter by game")]
    );
    r.tab.set_kind(1);
    assert_eq!(r.tab.wall_hints(false)[0], ("a", "View"));
}

#[test]
fn thumbnails_of_this_page_and_the_next_only() {
    let mut r = Rig::new("thumbs");
    for i in 0..20 {
        r.put(Kind::Shot, "Alpha", &format!("s{i:02}"), 10_000 - i, 0);
        let p = r.dir.join(format!("Pictures/Foyer/Alpha/s{i:02}.png"));
        image::RgbImage::new(8, 4).save(&p).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(10_000 - i))
            .unwrap();
    }
    r.open();
    r.tab.set_kind(1);
    r.settle();
    assert_eq!(r.tab.thumbs.len(), 16);
    assert!(r.view().view.items.iter().all(|i| i.thumb.is_some()));
    r.tab.turn(1);
    r.tab.turn(1);
    r.settle();
    assert_eq!(r.tab.thumbs.len(), 4);
    r.tab.rest();
    assert!(r.tab.thumbs.is_empty());
}

/// Closed, the wall makes one picture: the newest video's, for the panel on Home. One that cannot be made is tried once.
/// 1.49: a theme that draws its cards larger than a thumbnail is gets pictures of the capture itself, exactly so large.
#[test]
fn large_cards_have_pictures_of_the_capture_itself() {
    let mut r = Rig::new("large");
    let p = r.put(Kind::Shot, "Alpha", "a", 900, 1);
    // one white column in every other pixel: a small copy of it is grey
    image::RgbImage::from_fn(1008, 568, |x, _| {
        image::Rgb([if x % 4 < 2 { 255 } else { 0 }; 3])
    })
    .save(&p)
    .unwrap();
    r.tab.set_thumb_size(Some((504, 284)));
    r.open();
    r.tab.set_kind(1);
    r.settle();
    let cache = r.dir.join("cache");
    let id = r.view().view.items[0].id.clone();
    let of = |r: &Rig| r.view().view.items[0].thumb.clone().unwrap();
    let t = of(&r);
    assert_eq!((t.w, t.h), (504, 284));
    let row: Vec<u8> = t.rgba[504 * 4 * 100..]
        .chunks(4)
        .take(504)
        .map(|c| c[0])
        .collect();
    assert!(
        row.windows(2).filter(|w| w[0].abs_diff(w[1]) > 150).count() > 400,
        "not as sharp as the capture"
    );
    let file = cache.join(format!("{id}.large.jpg"));
    let made = |f: &Path| std::fs::metadata(f).unwrap().modified().unwrap();
    let (first, size) = (made(&file), image::image_dimensions(&file).unwrap());
    assert_eq!(size, (504, 284));

    // smaller cards have theirs from the same file, and larger ones make it anew
    let mut again = |size: Size| {
        r.tab.set_thumb_size(Some(size));
        r.tab.thumbs.clear();
        r.settle();
        let t = of(&r);
        assert_eq!((t.w, t.h), size);
    };
    again((400, 200));
    assert_eq!(made(&file), first);
    again((672, 378));
    assert_eq!(image::image_dimensions(&file).unwrap(), (672, 378));

    // nothing of a capture that went is left
    r.act("menu");
    r.act("menu:delete");
    r.act("confirm");
    r.settle();
    assert!(!p.exists() && !file.exists());
    let left = std::fs::read_dir(&cache).unwrap().count();
    assert_eq!(left, 0, "files of it are still in the cache");
}

#[test]
fn a_closed_wall_makes_the_picture_of_its_newest_video() {
    let mut r = Rig::new("face");
    r.videos("Alpha", 3, 2_000);
    r.put(Kind::Shot, "Alpha", "newer than all", 9_000, 10);
    r.tab.peek();
    r.settle();
    let newest = r.tab.newest_video().unwrap().to_string();
    // the files of this test are no videos: it was the only one looked at, and nothing is left to do
    assert_eq!(r.tab.no_thumb.iter().collect::<Vec<_>>(), [&newest]);
    assert_eq!(r.tab.every(), None);
    assert!(r.tab.thumbs.is_empty());

    // a real one
    let have = |p: &str| {
        std::process::Command::new(p)
            .arg("-version")
            .output()
            .is_ok()
    };
    if !have("ffmpeg") || !have("ffprobe") {
        eprintln!("note: ffmpeg or ffprobe not on PATH: the real clip is skipped");
        return;
    }
    let clip = r.dir.join("Videos/Foyer/Alpha/real.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i"])
        .args(["testsrc=size=320x180:rate=10:duration=1", "-y"])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(made.success());
    r.tab.peek();
    r.settle();
    let id = r.tab.newest_video().unwrap().to_string();
    assert_ne!(id, newest);
    assert!(r.tab.thumb_file(&id).is_file());
    assert_eq!(r.tab.every(), None);
    // the pictures of the wall itself wait until it opens
    assert!(r.tab.thumbs.is_empty());
}

/// Theme API 1.49, `Gallery.latest`: a theme shows the newest of all without the page.
#[test]
fn the_newest_have_their_pictures_while_the_page_is_closed() {
    let mut r = Rig::new("newest");
    let tab = std::mem::replace(
        &mut r.tab,
        ShareTab::new(PathBuf::new(), PathBuf::new(), scripted().0),
    );
    r.tab = tab.keep_newest(2);
    for (name, secs) in [("a", 1_000), ("b", 2_000), ("c", 3_000)] {
        let p = r.put(Kind::Shot, "Alpha", name, secs, 0);
        image::RgbImage::from_pixel(64, 36, image::Rgb([secs as u8, 0, 0]))
            .save(&p)
            .unwrap();
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }
    let told = |t: &ShareTab| -> Vec<(String, bool)> {
        let l = t.newest(now()).into_iter();
        l.map(|i| (i.id, i.thumb.is_some())).collect()
    };
    assert!(told(&r.tab).is_empty(), "not read yet");
    r.tab.peek();
    r.settle();
    let first = told(&r.tab);
    let (c, b) = (&first[0], &first[1]);
    assert_eq!((first.len(), c.1, b.1), (2, true, true));
    assert_eq!(r.tab.every(), None, "nothing is left to do");
    // the page opens on the videos, of which there are none, and closes
    r.open();
    r.settle();
    r.tab.rest();
    assert_eq!(told(&r.tab), first);
    assert_eq!(r.tab.thumbs.len(), 2, "no others are held");
    // a new one takes the place of the older
    let p = r.put(Kind::Shot, "Beta", "d", 4_000, 0);
    image::RgbImage::new(64, 36).save(&p).unwrap();
    r.tab.peek();
    r.settle();
    let then = told(&r.tab);
    assert_eq!((then.len(), &then[1].0, then[0].1), (2, &c.0, true));
    assert_eq!(r.tab.newest(now())[0].title, "Beta");
}

/// Theme API 1.57: a capture that a theme shows elsewhere opens the wall on its card, among the others of its game.
#[test]
fn one_capture_is_shown_among_those_of_its_game() {
    let mut r = Rig::new("show");
    r.videos("Alpha", 12, 5_000);
    r.put(Kind::Shot, "Alpha", "old", 100, 0);
    r.videos("Beta", 3, 9_000);
    r.open();
    let id = |r: &Rig, name: &str| {
        let l = &r.tab.wall.as_ref().unwrap().all;
        let of = |c: &Capture| c.path.file_stem().is_some_and(|s| s == name);
        l.iter().find(|(_, c)| of(c)).unwrap().0.clone()
    };
    let (old, beta) = (id(&r, "old"), id(&r, "Beta1"));
    // the last card of the second page, a screenshot, from the tab of the videos
    assert!(r.tab.show_card(&old));
    let v = r.view();
    assert_eq!((v.kind, v.game_text.as_str()), (2, "Alpha"));
    assert_eq!((v.count, v.page, v.view.cursor), (13, 1, 4));
    assert_eq!(v.view.items[4].id, old);
    r.tab.act("open", now());
    assert_eq!(r.tab.grown.as_ref().unwrap().id, old);
    // another one while this one is grown
    assert!(r.tab.show_card(&beta));
    let v = r.view();
    assert_eq!((v.count, v.view.cursor), (3, 1));
    assert!(r.tab.grown.is_none());
    // the folders are read again: it keeps its place
    r.tab.refresh();
    r.settle();
    assert_eq!(r.view().view.items[1].id, beta);
    // one that is gone changes nothing
    assert!(!r.tab.show_card("gone"));
    assert_eq!(r.view().game_text, "Beta");
}

/// The user hid a game: Home shows nothing of it, the page still has all of its captures.
#[test]
fn the_captures_of_a_quiet_game_are_on_the_page_alone() {
    let mut r = Rig::new("quiet");
    let tab = std::mem::replace(
        &mut r.tab,
        ShareTab::new(PathBuf::new(), PathBuf::new(), scripted().0),
    );
    r.tab = tab.keep_newest(2);
    r.videos("Alpha", 2, 2_000);
    r.videos("Beta", 3, 9_000);
    r.tab.peek();
    r.settle();
    let titles = |t: &ShareTab| -> Vec<String> {
        let l = t.newest(now()).into_iter();
        l.map(|i| i.title).collect()
    };
    let face = |t: &ShareTab| {
        let id = t.newest_video().map(str::to_string);
        let w = t.wall.as_ref().unwrap();
        id.map(|id| w.all.iter().find(|c| c.0 == id).unwrap().1.game.clone())
    };
    assert_eq!(titles(&r.tab), ["Beta", "Beta"]);
    assert_eq!(face(&r.tab).as_deref(), Some("Beta"));

    let beta = || HashSet::from(["Beta".to_string()]);
    assert!(r.tab.keep_quiet(beta()));
    assert!(!r.tab.keep_quiet(beta()), "it is that already");
    r.settle();
    assert_eq!(titles(&r.tab), ["Alpha", "Alpha"]);
    assert_eq!(face(&r.tab).as_deref(), Some("Alpha"));
    // the counts and the page itself are of all
    assert_eq!(r.tab.tally().unwrap().videos, 5);
    r.open();
    assert_eq!(r.tab.wall_view(now()).count, 5);
    assert_eq!(r.tab.wall_view(now()).view.items[0].title, "Beta");
    r.tab.rest();

    // nobody else has a video: there is none to show
    assert!(r.tab.keep_quiet(["Alpha", "Beta"].map(String::from).into()));
    assert_eq!((titles(&r.tab).len(), face(&r.tab)), (0, None));
    // shown again
    assert!(r.tab.keep_quiet(HashSet::new()));
    assert_eq!(face(&r.tab).as_deref(), Some("Beta"));
    // the guide's strip is no wall: nothing to keep quiet there
    let mut strip = ShareTab::new(PathBuf::new(), PathBuf::new(), scripted().0);
    assert!(!strip.keep_quiet(beta()));
}
