//! The page "Captures": the gates of its preview, its question, its panel and what `Gallery` holds, on the
//! API 1.42 golden theme with folders, thumbnails and a player of the test's own.
//! SPDX-License-Identifier: GPL-3.0-only

use std::time::UNIX_EPOCH;

use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use lco_core::captures;
use lco_core::share_tab::script::{Script, scripted};
use slint::Model;

struct Wall {
    r: Rig,
    script: Script,
}

/// Nine clips of the game Beta (the newest first) and two screenshots of Alpha.
fn wall() -> Wall {
    wall_on("_golden-api142")
}

fn wall_on(golden: &str) -> Wall {
    let r = rig_on(golden);
    let d = |n: &str| r.tmp.path().join(n);
    let (shots, clips, cache) = (
        d("Pictures/Foyer/Alpha"),
        d("Videos/Foyer/Beta"),
        d("cache"),
    );
    for i in 0..8 {
        let p = clips.join(format!("c{i}.mp4"));
        std::fs::write(&p, b"not a clip").unwrap();
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(UNIX_EPOCH + Duration::from_secs(4000 + i))
            .unwrap();
    }
    for c in captures::scan_with(&d("Pictures"), &d("Videos"), None, 100, &cache) {
        if c.path.parent() == Some(clips.as_path()) {
            let id = captures::id(&c);
            image::RgbImage::from_pixel(32, 18, image::Rgb([1, 2, 3]))
                .save(cache.join(format!("{id}.jpg")))
                .unwrap();
            std::fs::write(cache.join(format!("{id}.len")), "30.0").unwrap();
        }
    }
    assert!(shots.join("a.png").is_file());
    let (start, script) = scripted();
    let mut tab = ShareTab::new(d("Pictures"), d("Videos"), start)
        .with_wall(WALL.0, WALL.1)
        .with_dirs(cache, d("Trash"));
    // as `gallery_start` does for a theme that shows it
    tab.set_trims(true);
    *r.live.gallery.tab.borrow_mut() = Some(tab);
    Wall { r, script }
}

/// 1.49: the table `[gallery]` of a theme.toml is the shape of the wall and the size of its pictures. What makes no sense there is taken
/// as near as it goes, or not at all.
#[test]
fn a_theme_names_its_own_wall() {
    let of = |t: &str| wall_of(&toml::from_str(t).unwrap());
    assert_eq!(of(""), (WALL, None));
    let own = of("columns = 3\nrows = 4\npicture = [504, 284]");
    assert_eq!(own, ((3, 4), Some((504, 284))));
    let odd = of("columns = 0\nrows = 99\npicture = [504]");
    assert_eq!(odd, ((1, WALL_MOST as usize), None));
}

impl Wall {
    fn get(&self, p: &str) -> Value {
        self.r.live.get("Gallery", p)
    }

    fn word(&self, p: &str) -> String {
        text(&self.get(p))
    }

    fn number(&self, p: &str) -> f64 {
        num(&self.get(p))
    }

    fn items(&self) -> Vec<Value> {
        match self.get("items") {
            Value::Model(m) => m.iter().collect(),
            _ => vec![],
        }
    }

    /// Ticks until `done`, for what the threads do.
    fn until(&self, what: &str, done: impl Fn(&Wall) -> bool) {
        for _ in 0..1000 {
            self.r.live.gallery_tick();
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("never: {what}");
    }

    fn open(&self) {
        self.r.live.step_go("home", "", "gallery");
        self.until("the wall", |w| w.items().len() == 8);
    }

    fn play(&self) {
        self.open();
        self.r.live.gallery_act("open");
        assert!(!self.word("preview-id").is_empty());
    }

    fn holds(&self) -> bool {
        self.r.live.gallery.holds.get()
    }
}

#[test]
fn the_page_opens_on_the_videos_and_the_panel_counts_everything() {
    let w = wall();
    w.r.live.gallery.tab.borrow_mut().as_mut().unwrap().peek();
    w.until("the counts", |w| {
        w.r.live
            .gallery_tile()
            .is_some_and(|t| t.0 == "9 videos, 2 screenshots")
    });
    w.open();
    assert_eq!(w.number("count"), 9.0);
    assert_eq!(w.number("kind"), 0.0);
    assert_eq!(w.number("pages"), 2.0);
    assert_eq!(w.word("page-text"), "1 of 2");
    assert_eq!(w.word("game-text"), "All games");
    assert!(w.word("count-text").starts_with("9 videos \u{b7} "));
    // the newest has its thumbnail: the panel shows it
    assert!(w.r.live.gallery_tile().unwrap().1.is_some());

    w.r.live.gallery_move(1, 0);
    assert_eq!(w.number("cursor"), 1.0);
    w.r.live.gallery_turn(1);
    assert_eq!((w.number("page"), w.items().len()), (1.0, 1));
    w.r.live.gallery_set_kind(2);
    assert_eq!((w.number("count"), w.number("page")), (11.0, 0.0));
    w.r.live.gallery_next_game();
    assert_eq!(w.word("game-text"), "Beta");
}

#[test]
fn whatever_covers_the_page_closes_the_preview_and_gives_the_music_back() {
    let w = wall();
    w.play();
    assert!(w.holds());
    w.r.live.open_layer("main-menu", "");
    assert_eq!(w.word("preview-id"), "");
    assert!(!w.holds());
    // a press that comes late starts nothing
    w.r.live.gallery_act("open");
    assert_eq!(w.word("preview-id"), "");
    w.r.live.close_layer();

    w.r.live.gallery_act("open");
    w.r.live.gallery_unfocused();
    assert_eq!(w.word("preview-id"), "");
    assert!(!w.holds());

    w.r.live.gallery_act("open");
    w.r.live.step_go("home", "", "downloads");
    assert_eq!(w.word("preview-id"), "");
    assert!(!w.holds());
}

#[test]
fn leaving_the_page_gives_the_cards_back_and_the_theme_stopping_ends_the_player() {
    let w = wall();
    w.play();
    w.until("the player", |w| w.script.alive() == 1);
    w.r.live.gallery_stop();
    // it ends on a thread of its own
    for _ in 0..1000 {
        if w.script.alive() == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(w.script.alive(), 0);
    assert!(
        !w.r.live
            .gallery
            .tab
            .borrow()
            .as_ref()
            .unwrap()
            .holds_music()
    );
    assert_eq!(w.r.live.gallery.every.get(), None);

    let w = wall();
    w.open();
    // back to Home
    w.r.live.step_go("home", "", "");
    assert!(!w.r.live.gallery.tab.borrow().as_ref().unwrap().shown());
    // what the theme's timer does when the page has slid out
    w.r.live.gallery_left();
    assert!(w.items().is_empty());
}

#[test]
fn a_delete_is_asked_and_the_cursor_stays_at_its_place() {
    let w = wall();
    w.open();
    w.r.live.gallery_move(1, 0);
    let before = w.word("count-text");
    w.r.live.gallery_act("menu");
    w.r.live.gallery_act("menu:delete");
    assert_eq!(*w.r.live.dialog.borrow(), ASK);
    w.r.live.answered(CONFIRM_CANCEL);
    assert_eq!(w.number("count"), 9.0);
    assert!(!w.r.live.gallery.asking.get());

    w.r.live.gallery_act("menu");
    w.r.live.gallery_act("menu:delete");
    w.r.live.answered(CONFIRM_YES);
    w.until("the trash", |w| w.number("count") == 8.0);
    assert_eq!(w.number("cursor"), 1.0);
    assert_ne!(w.word("count-text"), before);
}

/// 1.57: `Gallery.act("show:<id>")` from another page: the captures page over it, on that card and grown; closing it leads back there.
#[test]
fn a_capture_shown_on_another_page_opens_grown_on_its_own() {
    let w = wall();
    w.r.live.gallery.tab.borrow_mut().as_mut().unwrap().peek();
    let tally = |w: &Wall| {
        w.r.live
            .gallery_tile()
            .is_some_and(|t| t.0.contains("videos"))
    };
    w.until("the folders", tally);
    w.r.live.step_go("home", "", "downloads");
    // the third newest video, by the id that `Gallery.latest` and `items` have in common
    let id = {
        let t = w.r.live.gallery.tab.borrow();
        t.as_ref().unwrap().ids()[2].clone()
    };
    w.r.live.gallery_act("show:gone");
    assert_eq!(
        w.r.live.top().page,
        "downloads",
        "nothing of that id: nothing happens"
    );

    w.r.live.gallery_act(&format!("show:{id}"));
    let top = w.r.live.top();
    assert_eq!((top.route.as_str(), top.page.as_str()), ("home", "gallery"));
    assert_eq!(w.word("preview-id"), id);
    assert_eq!((w.number("kind"), w.number("cursor")), (2.0, 2.0));
    assert_eq!(w.word("game-text"), "Beta");
    w.until("the player", |w| w.script.alive() == 1);
    // another one of the game, and a menu over it: B closes the menu first
    w.r.live.gallery_nudge(1);
    assert_ne!(w.word("preview-id"), id);
    w.r.live.gallery_act("menu");
    w.r.live.gallery_act("close");
    assert_eq!(w.r.live.top().page, "gallery");
    w.r.live.gallery_act("close");
    assert_eq!(w.r.live.top().page, "downloads", "never on the wall");
    w.until("no player", |w| w.script.alive() == 0);

    // the one that was opened is deleted: the page stays, with what there is left
    w.r.live.gallery_act(&format!("show:{id}"));
    w.r.live.gallery_act("menu");
    w.r.live.gallery_act("menu:delete");
    w.r.live.answered(CONFIRM_YES);
    w.until("the trash", |w| w.number("count") == 8.0);
    assert_eq!(w.word("preview-id"), "");
    assert_eq!(w.r.live.top().page, "gallery");
    w.r.live.back_pressed();
    assert_eq!(w.r.live.top().page, "downloads");
}

/// The wall itself asks for a capture by its id: there closing it is only closing it.
#[test]
fn a_capture_shown_on_the_wall_itself_closes_into_the_wall() {
    let w = wall();
    w.open();
    let id = {
        let t = w.r.live.gallery.tab.borrow();
        t.as_ref().unwrap().ids()[2].clone()
    };
    w.r.live.gallery_act(&format!("show:{id}"));
    assert_eq!(w.word("preview-id"), id);
    w.r.live.gallery_act("close");
    assert_eq!(w.word("preview-id"), "");
    assert_eq!(w.r.live.top().page, "gallery");
    // from another page, and the window lost the focus: it is closed already, and the page is like any other
    w.r.live.back_pressed();
    w.r.live.step_go("home", "", "downloads");
    w.r.live.gallery_act(&format!("show:{id}"));
    w.r.live.gallery_unfocused();
    assert_eq!(w.word("preview-id"), "");
    w.r.live.gallery_act("open");
    w.r.live.gallery_act("close");
    assert_eq!(w.r.live.top().page, "gallery");
}

#[test]
fn the_menu_opens_the_folder() {
    let w = wall();
    w.open();
    w.r.live.gallery_act("menu");
    w.r.live.gallery_act("menu:folder");
    assert_eq!(w.r.live.gallery.opened.borrow().len(), 1);
}

#[test]
fn the_prompts_are_the_pages_own() {
    let w = wall();
    w.open();
    let labels = |tabs: bool| {
        w.r.live
            .gallery_prompts(tabs)
            .unwrap()
            .into_iter()
            .map(|h| h.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(false), ["Play", "Back", "Filter by game", "Options"]);
    assert_eq!(labels(true), ["Back", "Filter by game"]);
    w.r.live.step_go("home", "", "downloads");
    assert!(w.r.live.gallery_prompts(false).is_none());
}

#[test]
fn a_on_the_panel_of_home_opens_the_page() {
    let w = wall();
    w.r.live.activate("page:gallery");
    let top = w.r.live.top();
    assert_eq!((top.route.as_str(), top.page.as_str()), ("home", "gallery"));
    w.until("the wall", |w| w.items().len() == 8);
}

/// The ids of the rows of the menu that is open.
fn rows_of(w: &Wall) -> Vec<String> {
    match w.get("menu") {
        Value::Model(m) => m
            .iter()
            .map(|r| match r {
                Value::Struct(s) => text(s.get_field("id").unwrap()),
                v => panic!("a row is {v:?}"),
            })
            .collect(),
        v => panic!("menu is {v:?}"),
    }
}

#[test]
fn a_clip_is_trimmed_on_the_page_and_every_step_reaches_the_theme() {
    use lco_core::preview::Event;
    let w = wall_on("_golden-api146");
    w.play();
    let at = |pos: f64| {
        w.script.picture(1, [9, 9, 9, 255]);
        w.script.push(Event::Time { pos, dur: 30.0 });
    };
    w.until("the player", |w| w.script.alive() == 1);
    at(12.0);
    w.until("the time", |w| w.word("preview-time-text") == "0:12 / 0:30");
    w.r.live.gallery_act("menu");
    assert_eq!(rows_of(&w), ["trim", "folder", "delete"]);
    w.r.live.gallery_act("menu:trim");
    assert_eq!(w.word("trim-state"), "start");
    assert_eq!(w.word("trim-title"), "Find the start");
    assert_eq!(w.word("trim-start-text"), "0:12.00");
    // A counts for the picture the player is on its way to
    w.r.live.gallery_act("toggle");
    assert_eq!(w.word("trim-state"), "start");
    at(12.0);
    w.until("the start", |w| w.word("trim-state") == "end");
    assert!((w.number("trim-from") - 0.4).abs() < 0.001);
    // a theme is told where a step has nowhere to go
    let ends =
        |w: &Wall| ["preview-at-start", "preview-at-end"].map(|p| w.get(p) == Value::Bool(true));
    assert_eq!(
        ends(&w),
        [true, false],
        "the end is looked for after the start"
    );
    w.r.live.gallery_act("edge");
    at(29.9);
    w.until("the last picture", |w| ends(w) == [false, true]);
    w.r.live.gallery_act("toggle");
    w.until("the end", |w| w.word("trim-state") == "save");
    assert_eq!(w.word("trim-start-text"), "Start 0:12.00");
    assert_eq!(rows_of(&w), ["trim-new", "trim-replace"]);
    // the theme shows something else: all of it is gone
    w.r.live.gallery_act("away");
    assert_eq!(w.word("trim-state"), "");
    assert_eq!(w.word("preview-id"), "");
}

#[test]
fn a_theme_that_knows_no_trimming_is_not_offered_it() {
    let w = wall();
    w.r.live.captures_uncut();
    w.play();
    w.until("the player", |w| w.script.alive() == 1);
    w.script.push(lco_core::preview::Event::Time {
        pos: 12.0,
        dur: 30.0,
    });
    w.r.live.gallery_tick();
    w.r.live.gallery_act("menu");
    assert_eq!(rows_of(&w), ["folder", "delete"]);
}
