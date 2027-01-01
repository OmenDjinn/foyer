//! The Share tab's captures on a golden theme: a scripted player, ready thumbnails and folders of the test's own. The
//! small menus of the guide (1.39) are tried on the same rig, at the end.
//! SPDX-License-Identifier: GPL-3.0-only

use std::time::UNIX_EPOCH;

use super::*;
use lco_core::captures;
use lco_core::share_tab::script::{Script, scripted};
use slint::Model;
use slint_interpreter::ComponentInstance;

const RED: [u8; 4] = [200, 30, 30, 255];
const BLUE: [u8; 4] = [30, 30, 200, 255];

fn items(v: &Value) -> Vec<Value> {
    match v {
        Value::Model(m) => m.iter().collect(),
        _ => vec![],
    }
}

/// One way out of a preview.
type Way = fn(&Rig);

pub(in crate::live) struct Rig {
    pub(in crate::live) live: Rc<Live>,
    c: ComponentInstance,
    script: Script,
    pub(in crate::live) tmp: tempfile::TempDir,
}

/// A `Live` on the newest golden theme over a running game, with one clip and two screenshots to show.
fn rig() -> Rig {
    rig_on("_golden-api134")
}

pub(in crate::live) fn rig_on(golden: &str) -> Rig {
    rig_with(golden, |_| (None, None))
}

/// The same with a library of the test's own, which `library` makes in the rig's folder.
pub(in crate::live) fn rig_with(
    golden: &str,
    library: impl FnOnce(&Path) -> (Option<Writer>, Option<std::sync::Arc<crate::LaunchSetup>>),
) -> Rig {
    let (def, c) = crate::apitheme::golden(golden);
    let globals: Vec<(String, Vec<String>)> = def
        .globals()
        .map(|g| {
            let cb = def
                .global_callbacks(&g)
                .map(|l| l.collect())
                .unwrap_or_default();
            (g, cb)
        })
        .collect();
    let tmp = tempfile::tempdir().unwrap();
    let d = |n: &str| tmp.path().join(n);
    let (writer, launch) = library(tmp.path());
    let live = Live::attach(
        &c,
        &globals,
        &crate::live::Start {
            home: d("home"),
            files: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe"),
            themes: vec![],
            nxe: None,
            theme_id: Some(golden.into()),
            theme_dir: Some(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../themes")
                    .join(golden),
            ),
            version: "0".into(),
            trial: true,
            writer,
            heroes: d("heroes"),
            covers: d("covers"),
            logos: d("logos"),
            wide: d("wide"),
            choose: d("choose"),
            helper_cache: d("helper"),
            facts: d("facts"),
            config: d("config.toml"),
            launch,
        },
        1280.0,
        720.0,
    );
    let shots = d("Pictures/Foyer/Alpha");
    let clips = d("Videos/Foyer/Beta");
    let cache = d("cache");
    for p in [&shots, &clips, &cache] {
        std::fs::create_dir_all(p).unwrap();
    }
    for (p, secs) in [(shots.join("a.png"), 1000), (shots.join("c.png"), 2000)] {
        image::RgbImage::from_pixel(8, 4, image::Rgb([9, 99, 199]))
            .save(&p)
            .unwrap();
        date(&p, secs);
    }
    // nobody can decode it: its picture and its length are ready in the cache
    let clip = clips.join("b.mp4");
    std::fs::write(&clip, b"not a clip").unwrap();
    date(&clip, 3000);
    let found = captures::scan_with(&d("Pictures"), &d("Videos"), None, 10, &cache);
    let id = captures::id(found.iter().find(|x| x.path == clip).unwrap());
    image::RgbImage::from_pixel(32, 18, image::Rgb([1, 2, 3]))
        .save(cache.join(format!("{id}.jpg")))
        .unwrap();
    std::fs::write(cache.join(format!("{id}.len")), "30.0").unwrap();

    let (start, script) = scripted();
    let tab = ShareTab::new(d("Pictures"), d("Videos"), start).with_dirs(cache, d("Trash"));
    *live.captures.tab.borrow_mut() = Some(tab);
    live.step_share_game();
    Rig {
        live,
        c,
        script,
        tmp,
    }
}

fn date(path: &Path, secs: u64) {
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

impl Rig {
    pub(in crate::live) fn get(&self, g: &str, p: &str) -> Value {
        self.c.get_global_property(g, p).unwrap()
    }

    fn word(&self, p: &str) -> String {
        text(&self.get("Captures", p))
    }

    fn number(&self, p: &str) -> f64 {
        num(&self.get("Captures", p))
    }

    fn yes(&self, g: &str, p: &str) -> bool {
        self.get(g, p) == b(true)
    }

    fn ids(&self, p: &str) -> Vec<String> {
        items(&self.get("GuideMenu", p))
            .iter()
            .map(|r| text(&field(r, "id")))
            .collect()
    }

    /// Beats as the timer does, until `done`. The deadline is only for a broken build.
    fn until(&self, what: &str, done: impl Fn(&Rig) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "waited too long for {what}");
            std::thread::sleep(Duration::from_millis(2));
            self.live.captures_tick();
        }
    }

    /// Opens the guide and waits for the strip with its pictures.
    fn guide(&self) {
        self.live.open_layer("main-menu", "");
        self.until("the strip", |r| {
            let all = items(&r.get("Captures", "items"));
            all.len() == 3 && all.iter().all(|i| field(i, "has-thumb") == b(true))
        });
    }

    /// Grows the clip under the cursor and gives its player a first picture.
    fn play(&self) {
        self.live.captures_act("open");
        self.until("the player", |r| r.script.alive() == 1);
        self.script.picture(0, RED);
        self.until("the first picture", |r| {
            r.word("preview-state") == "playing"
        });
    }

    /// The clip let go: no player, no held music, no quiet sounds, no timer. The player ends on a thread of its
    /// own and the start's answer may still be on its way, so each is waited for.
    fn let_go(&self, how: &str) {
        self.until(how, |r| r.script.alive() == 0);
        self.until(how, |r| !r.live.captures.holds.get());
        self.until(how, |r| r.live.captures.every.get().is_none());
    }

    fn shot_path(&self) -> PathBuf {
        self.tmp.path().join("Pictures/Foyer/Alpha/c.png")
    }
}

#[test]
fn the_share_tab_has_three_rows_and_its_options_open_and_close() {
    let r = rig();
    assert_eq!(r.ids("share"), ["share.shot", "share.save", "nav.captures"]);
    assert!(r.ids("share-options").is_empty(), "closed");
    r.guide();
    assert!(!r.yes("GuideMenu", "share-open"));
    assert!(r.live.share_invoke("share.save"));
    assert!(r.yes("GuideMenu", "share-open"));
    let options = r.ids("share-options");
    assert_eq!(
        options.last().map(String::as_str),
        Some("share.save.900"),
        "{options:?}"
    );
    assert!(!options.contains(&"share.record".to_string()));
    r.live.captures_drop("toggle");
    assert!(!r.yes("GuideMenu", "share-open"));
    // another row runs: the options and the preview are not in its picture
    r.live.captures_drop("open");
    r.live.captures_row_runs();
    assert!(!r.yes("GuideMenu", "share-open"));
}

#[test]
fn a_theme_older_than_the_dropdown_has_every_row_in_the_tab() {
    let r = rig();
    r.live.share_flat();
    let ids = r.ids("share");
    assert_eq!(ids.first().map(String::as_str), Some("share.shot"));
    assert_eq!(ids.last().map(String::as_str), Some("nav.captures"));
    assert!(ids.contains(&"share.save.30".to_string()), "{ids:?}");
    assert!(ids.contains(&"share.save.900".to_string()), "{ids:?}");
    assert!(!ids.contains(&"share.save".to_string()), "{ids:?}");
    // nothing opens it either
    r.guide();
    r.live.captures_drop("open");
    assert!(!r.yes("GuideMenu", "share-open"));
    assert!(r.ids("share-options").is_empty());
}

#[test]
fn the_strip_is_read_when_the_guide_opens_and_the_cursor_stays_inside() {
    let r = rig();
    assert_eq!(
        r.live.captures.every.get(),
        None,
        "no timer before the guide"
    );
    r.guide();
    assert_eq!(r.number("count"), 3.0);
    assert_eq!(
        r.live.captures.every.get(),
        None,
        "nothing moves in a still strip"
    );
    r.live.captures_nudge(-1);
    assert_eq!(r.number("cursor"), 0.0);
    r.live.captures_nudge(10);
    assert_eq!(r.number("cursor"), 2.0);
}

#[test]
fn a_clip_opens_pauses_and_closes() {
    let r = rig();
    r.guide();
    r.play();
    assert!(r.yes("Captures", "preview-has-image"));
    assert!(r.live.captures.holds.get(), "music and sound step back");
    assert!(r.live.captures.every.get().is_some(), "the timer runs");
    r.live.captures_act("toggle");
    assert_eq!(r.script.commands(), ["pause"]);
    r.live.captures_act("close");
    r.let_go("B");
    assert_eq!(r.word("preview-id"), "");
}

#[test]
fn until_the_first_frame_the_grown_clip_shows_its_thumbnail() {
    let r = rig();
    r.guide();
    let thumb = |i: usize| field(&items(&r.get("Captures", "items"))[i], "thumb");
    assert!(!r.yes("Captures", "preview-has-image"), "nothing is grown");
    r.live.captures_act("open");
    r.until("the player", |r| r.script.alive() == 1);
    assert_eq!(r.word("preview-state"), "poster");
    assert!(r.yes("Captures", "preview-has-image"));
    assert!(r.get("Captures", "preview-image") == thumb(0));
    r.script.picture(0, RED);
    r.until("the first picture", |r| {
        r.word("preview-state") == "playing"
    });
    assert!(r.get("Captures", "preview-image") != thumb(0));
    // to the screenshot and back: the clip starts from its thumbnail, not from the picture before it
    r.live.captures_nudge(1);
    r.until("the screenshot", |r| {
        r.get("Captures", "preview-image") != thumb(1)
    });
    r.live.captures_nudge(-1);
    assert_eq!(r.word("preview-state"), "poster");
    assert!(r.yes("Captures", "preview-has-image"));
    assert!(r.get("Captures", "preview-image") == thumb(0));
    r.live.captures_act("close");
    r.let_go("B");
    assert!(!r.yes("Captures", "preview-has-image"), "shrunk");
}

#[test]
fn the_legend_of_a_preview_names_glyphs_with_their_faces() {
    let r = rig();
    r.guide();
    r.live.captures_act("open");
    let legend = |p: &str| -> Vec<String> {
        items(&r.get("Captures", "preview-hints"))
            .iter()
            .map(|h| text(&field(h, p)))
            .collect()
    };
    assert_eq!(legend("glyph"), ["a", "dpad-h", "lb+rb", "start", "b"]);
    assert_eq!(legend("face"), [""; 5], "an Xbox pad's discs are drawn");
    r.live.put("Input", "pad-family", s("playstation"));
    r.live.captures_act("menu");
    assert_eq!(legend("glyph"), ["a", "b"]);
    assert_eq!(legend("face"), ["\u{2715}", "\u{25cb}"]);
    r.live.captures_act("menu-close");
    r.live.captures_act("close");
    r.let_go("B");
}

#[test]
fn a_video_frame_pushes_the_picture_and_nothing_else() {
    let r = rig();
    r.guide();
    r.play();
    let list = r.get("Captures", "items");
    let menu = r.get("Captures", "menu");
    let hints = r.get("Captures", "preview-hints");
    let first = r.get("Captures", "preview-image");
    r.script.picture(1, BLUE);
    r.until("the next picture", |r| {
        r.get("Captures", "preview-image") != first
    });
    // a model is equal only to itself: none of them was written again
    assert!(r.get("Captures", "items") == list);
    assert!(r.get("Captures", "menu") == menu);
    assert!(r.get("Captures", "preview-hints") == hints);
}

#[test]
fn every_way_out_of_a_clip_ends_its_player() {
    let ways: [(&str, Way); 5] = [
        ("the guide closes", |r| r.live.close_layers()),
        ("the window loses the focus", |r| {
            r.live.captures_unfocused()
        }),
        ("another row runs", |r| r.live.captures_row_runs()),
        ("the player fails", |r| {
            r.script
                .push(lco_core::preview::Event::Failed("no decoder".into()))
        }),
        ("the program leaves", |r| r.live.captures_stop()),
    ];
    for (how, way) in ways {
        let r = rig();
        r.guide();
        r.play();
        way(&r);
        // `captures_stop` ends the player itself and leaves no timer
        if how == "the program leaves" {
            r.until(how, |r| r.script.alive() == 0);
            continue;
        }
        r.let_go(how);
    }
}

#[test]
fn delete_asks_first_and_only_yes_moves_the_file_to_the_trash() {
    let r = rig();
    r.guide();
    r.live.captures_nudge(1);
    let ask = |r: &Rig| {
        // the menu belongs to a grown card
        r.live.captures_act("open");
        r.live.captures_act("menu");
        r.live.captures_act("menu:delete");
        assert!(r.yes("Dialog", "open"), "it asks");
        assert!(r.live.captures.asking.get());
    };
    ask(&r);
    r.live.answered(CONFIRM_CANCEL);
    assert!(!r.live.captures.asking.get());
    ask(&r);
    // B, or anything else that takes the question away
    r.live.close_layer();
    assert!(!r.live.captures.asking.get());
    ask(&r);
    r.live.captures_unfocused();
    assert!(!r.live.captures.asking.get());
    assert!(!r.yes("Dialog", "open"));
    assert!(r.shot_path().exists(), "nothing was deleted");
    ask(&r);
    r.live.answered(CONFIRM_YES);
    r.until("the delete", |r| {
        !r.shot_path().exists() && r.number("count") == 2.0
    });
    assert!(r.tmp.path().join("Trash/files/c.png").exists());
}

#[test]
fn a_late_press_starts_nothing_and_the_folder_row_opens_the_folder() {
    let r = rig();
    r.guide();
    r.live.captures_act("open");
    r.live.captures_act("menu");
    r.live.captures_act("menu:folder");
    assert_eq!(
        *r.live.captures.opened.borrow(),
        [r.tmp.path().join("Videos/Foyer/Beta")]
    );
    r.live.close_layers();
    // the start's answer may still be on its way: the timer runs until it is in
    r.until("the players", |r| {
        r.script.alive() == 0 && r.live.captures.every.get().is_none()
    });
    let started = r.script.started().len();
    r.live.captures_act("open");
    r.live.captures_tick();
    assert_eq!(r.script.started().len(), started);
    assert_eq!(
        r.live.captures.every.get(),
        None,
        "nothing runs after the guide"
    );
}

#[test]
fn a_preview_is_sized_for_the_16_by_9_part_of_the_window() {
    let r = rig();
    // a tall window: the height that counts is its width's
    r.live.captures_size(1600.0, 2000.0);
    r.guide();
    r.play();
    assert_eq!(r.script.started()[0].1, lco_core::share_tab::pip_size(900));
}

#[test]
fn the_themes_own_callbacks_reach_the_tab() {
    let r = rig();
    r.guide();
    let call = |g: &str, cb: &str, a: Value| {
        r.c.invoke_global(g, cb, &[a]).unwrap();
    };
    call("Captures", "nudge", n(1.0));
    assert_eq!(r.number("cursor"), 1.0);
    call("Captures", "nudge", n(-1.0));
    assert_eq!(r.number("cursor"), 0.0);
    call("Captures", "act", s("open"));
    assert_ne!(r.word("preview-id"), "");
    call("Captures", "act", s("close"));
    assert_eq!(r.word("preview-id"), "");
    r.let_go("the theme's B");
    call("GuideMenu", "share-drop", s("toggle"));
    assert!(r.yes("GuideMenu", "share-open"));
    call("GuideMenu", "share-drop", s("close"));
    assert!(!r.yes("GuideMenu", "share-open"));
}

#[test]
fn the_music_and_the_sounds_step_back_for_a_clip_and_come_back() {
    let ways: [(&str, Way); 6] = [
        ("B", |r| r.live.captures_act("close")),
        ("the guide closes", |r| r.live.close_layers()),
        ("the clip fails", |r| {
            r.script
                .push(lco_core::preview::Event::Failed("no decoder".into()))
        }),
        ("a row runs", |r| r.live.captures_row_runs()),
        ("the game ends", |r| {
            r.live.share.fake.set(false);
            r.live.share_menu();
        }),
        ("the clip is deleted", |r| {
            r.live.captures_act("menu");
            r.live.captures_act("menu:delete");
            assert!(r.live.music_asked().is_none(), "not over the question");
            r.live.answered(CONFIRM_YES);
        }),
    ];
    for (how, way) in ways {
        let r = rig();
        // the golden theme names no music: the user's own for it plays
        let mine = r.live.mine.join("music");
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::write(mine.join("home.ogg"), "").unwrap();
        r.live.music_play();
        let own = r.live.music_asked();
        assert!(own.is_some(), "the console's music plays");
        r.guide();
        r.play();
        assert_eq!(r.live.music_asked(), None, "{how}: the clip has the sound");
        assert_eq!(r.live.sound_part(), lco_core::guide_sound::SOFT, "{how}");
        r.live.captures_act("toggle");
        assert_eq!(r.live.music_asked(), None, "{how}: a pause is no end");
        r.live.captures_act("toggle");
        way(&r);
        r.until(how, |r| r.live.music_asked() == own);
        r.let_go(how);
        assert_eq!(r.live.sound_part(), 1.0, "{how}");
    }
}

#[test]
fn a_delete_question_answered_no_leaves_the_clip_its_sound() {
    let r = rig();
    r.live.music_play();
    r.guide();
    r.play();
    r.live.captures_act("menu");
    r.live.captures_act("menu:delete");
    r.live.answered(CONFIRM_CANCEL);
    assert_eq!(r.word("preview-state"), "playing");
    assert_eq!(r.live.music_asked(), None);
    assert_eq!(r.live.sound_part(), lco_core::guide_sound::SOFT);
}

#[test]
fn music_that_was_not_playing_stays_so_after_a_clip() {
    // switched off by the user, and making room for another player
    let ways: [(&str, Way); 2] = [
        ("the setting", |r| {
            r.live.set.borrow_mut().insert("music".into(), false.into());
            r.live.music_play();
        }),
        ("another player", |r| r.live.music_other(true)),
    ];
    for (how, way) in ways {
        let r = rig();
        r.live.music_play();
        way(&r);
        assert_eq!(r.live.music_asked(), None, "{how}");
        r.guide();
        r.play();
        r.live.captures_act("close");
        r.let_go(how);
        assert_eq!(r.live.music_asked(), None, "{how}");
    }
}

#[test]
fn a_chord_or_a_quick_save_row_shrinks_a_grown_clip_first() {
    // no game runs under the rig: nothing is saved, only what happens before the recorder is asked
    let ways: [(&str, Way); 3] = [
        ("Guide + the screenshot button", |r| {
            r.live.share_quick(crate::live::share::Quick::Shot);
        }),
        ("Guide + the clip button", |r| {
            r.live.share_quick(crate::live::share::Quick::Clip);
        }),
        ("a length of Save gameplay", |r| {
            r.live.captures_drop("open");
            assert!(r.live.share_invoke("share.save.15"));
        }),
    ];
    for (how, way) in ways {
        let r = rig();
        r.guide();
        r.play();
        way(&r);
        assert_eq!(r.word("preview-id"), "", "{how}");
        assert!(!r.yes("GuideMenu", "share-open"), "{how}");
        r.let_go(how);
    }
}

#[test]
fn a_guide_closed_over_the_dropdown_comes_back_with_it_closed() {
    let r = rig();
    r.guide();
    r.live.captures_drop("open");
    r.live.close_layers();
    r.live.open_layer("main-menu", "");
    assert!(!r.yes("GuideMenu", "share-open"));
    assert!(r.ids("share-options").is_empty());
}

#[test]
fn a_delete_question_goes_with_the_preview_it_asks_about() {
    let ways: [(&str, Way); 2] = [
        ("Guide + the screenshot button", |r| {
            r.live.share_quick(crate::live::share::Quick::Shot);
        }),
        ("the game ends", |r| {
            r.live.share.fake.set(false);
            r.live.share_menu();
        }),
    ];
    for (how, way) in ways {
        let r = rig();
        r.guide();
        r.live.captures_nudge(1);
        r.live.captures_act("open");
        r.live.captures_act("menu");
        r.live.captures_act("menu:delete");
        assert!(r.yes("Dialog", "open"), "{how}: it asks");
        way(&r);
        // a question left up would take "Delete" and do nothing
        assert!(!r.yes("Dialog", "open"), "{how}");
        assert!(!r.live.captures.asking.get(), "{how}");
        assert!(r.shot_path().exists(), "{how}");
        r.let_go(how);
    }
}

#[test]
fn another_question_over_the_guide_shrinks_the_clip() {
    let r = rig();
    r.guide();
    r.play();
    // what the quit chord puts up
    r.live.ask("quit", "Stop the game?", "", &["Stop", "Keep"]);
    assert!(r.yes("Dialog", "open"));
    assert_eq!(
        r.word("preview-id"),
        "",
        "nothing plays on under a question"
    );
    r.let_go("another question");
}

// ---- the small menu of a row (1.39)

impl Rig {
    fn menu_id(&self) -> String {
        text(&self.get("GuideMenu", "menu-id"))
    }

    fn call(&self, cb: &str, a: &[Value]) {
        self.c.invoke_global("GuideMenu", cb, a).unwrap();
    }

    /// B in a menu, as every theme sends it.
    fn b(&self) {
        self.c.invoke_global("Nav", "close-layer", &[]).unwrap();
    }

    fn stick(&self, x: f32, y: f32) {
        self.live.pad_event(PadEvent::RightStick { x, y });
    }

    fn held(&self) -> Option<lco_input::Dir> {
        self.live.menu_nav.borrow().held()
    }
}

/// The rig on the golden theme that has the small menus, with the guide open and its values read (the trial's own).
fn menu_rig() -> Rig {
    let r = rig_on("_golden-api139");
    r.guide();
    r.live.hot_refresh();
    r
}

#[test]
fn the_volume_and_the_brightness_are_one_row_with_a_small_menu() {
    let r = menu_rig();
    let system = r.ids("system");
    assert_eq!(system.first().map(String::as_str), Some("hot.levels"));
    for gone in ["hot.volume", "hot.brightness", "power.logout"] {
        assert!(!system.contains(&gone.to_string()), "{gone}: {system:?}");
    }
    let row = &items(&r.get("GuideMenu", "system"))[0];
    assert_eq!(text(&field(row, "label")), "Volume and brightness");
    assert_eq!(text(&field(row, "group")), "menu");
    assert_eq!(text(&field(row, "hint")), "", "no values on the row");
    assert_eq!(field(row, "has-submenu"), b(true));
    assert_eq!(r.menu_id(), "");
    assert!(r.ids("menu-items").is_empty());

    // A opens it, and A on the row again closes it
    assert!(r.live.guide_menu_press("hot.levels"));
    assert_eq!(r.menu_id(), "hot.levels");
    assert_eq!(r.ids("menu-items"), ["hot.volume", "hot.brightness"]);
    assert!(r.live.guide_menu_press("hot.levels"));
    assert_eq!(r.menu_id(), "");
    assert!(r.ids("menu-items").is_empty());

    // a step shows in the open menu at once, and so does the mute
    let first = |r: &Rig| items(&r.get("GuideMenu", "menu-items"))[0].clone();
    assert!(r.live.guide_menu_press("hot.levels"));
    assert_eq!(text(&field(&first(&r), "hint")), "65 %");
    r.call("nudge", &[s("hot.volume"), n(1.0)]);
    assert_eq!(text(&field(&first(&r), "hint")), "70 %");
    assert!((num(&field(&first(&r), "level")) - 0.7).abs() < 1e-6);
    assert_eq!(field(&first(&r), "checked"), b(false));
    assert!(r.live.hot_press("hot.volume"));
    assert_eq!(text(&field(&first(&r), "hint")), "Muted");
    assert_eq!(field(&first(&r), "checked"), b(true), "switched off");
    r.call("nudge", &[s("hot.volume"), n(1.0)]);
    assert_eq!(field(&first(&r), "checked"), b(false), "a step up unmutes");
    assert_eq!(r.menu_id(), "hot.levels", "it stays open");
    r.call("menu-close", &[]);
    assert_eq!(r.menu_id(), "");
}

/// One press, one sound: the app is silent where the theme has just sounded for the press itself.
#[test]
fn the_small_menu_comes_with_one_sound() {
    let r = menu_rig();
    let l = &r.live;
    l.quiet.set(false);
    for (theme, heard) in [
        ("", "accept-layer"),
        ("move", "accept-layer"),
        ("page-in", "page-in"),
        ("back-layer", "back-layer"),
    ] {
        *l.heard.borrow_mut() = None;
        if !theme.is_empty() {
            l.sound(theme);
        }
        assert!(l.guide_menu_press("hot.levels"));
        let last = l.heard.borrow().as_ref().map(|h| h.0.clone());
        assert_eq!(last.as_deref(), Some(heard), "after {theme:?}");
    }
}

#[test]
fn save_gameplay_has_the_same_small_menu_and_one_is_open_at_a_time() {
    let r = menu_rig();
    assert!(r.live.share_invoke("share.save"));
    assert_eq!(r.menu_id(), "share.save");
    assert_eq!(r.ids("menu-items"), r.ids("share-options"));
    assert_eq!(r.ids("menu-items").len(), 6);
    r.call("menu-close", &[]);
    assert_eq!(r.menu_id(), "");
    assert!(!r.yes("GuideMenu", "share-open"));
    assert!(r.ids("menu-items").is_empty());

    // the one closes the other, whichever comes second
    assert!(r.live.share_invoke("share.save"));
    assert!(r.live.guide_menu_press("hot.levels"));
    assert_eq!(r.menu_id(), "hot.levels");
    assert!(!r.yes("GuideMenu", "share-open"));
    assert!(r.live.share_invoke("share.save"));
    assert_eq!(r.menu_id(), "share.save");
    r.call("menu-close", &[]);
    assert_eq!(r.menu_id(), "", "nothing is left under it");
}

#[test]
fn a_small_menu_does_not_outlive_the_guide() {
    let r = menu_rig();
    for open in ["hot.levels", "share.save"] {
        if open == "hot.levels" {
            assert!(r.live.guide_menu_press(open));
        } else {
            assert!(r.live.share_invoke(open));
        }
        assert_eq!(r.menu_id(), open);
        r.live.close_layers();
        assert_eq!(r.menu_id(), "", "{open}");
        r.live.open_layer("main-menu", "");
        assert_eq!(r.menu_id(), "", "{open}");
    }
}

#[test]
fn a_theme_older_than_the_small_menu_keeps_the_two_rows() {
    let r = menu_rig();
    r.live.hot_flat();
    let system = r.ids("system");
    assert_eq!(system[..2], ["hot.volume", "hot.brightness"]);
    assert!(!system.contains(&"hot.levels".to_string()));
    assert_eq!(r.menu_id(), "");
}

#[test]
fn the_right_stick_is_a_direction_pad_in_a_small_menu_only() {
    let r = menu_rig();
    r.live.focused.set(true);
    let y = |r: &Rig| num(&r.get("Input", "right-stick-y"));
    r.stick(0.0, 1.0);
    assert_eq!((y(&r), r.held()), (1.0, None), "no menu: the theme has it");
    r.stick(0.0, 0.0);

    assert!(r.live.guide_menu_press("hot.levels"));
    r.stick(1.0, 0.0);
    assert_eq!(r.held(), Some(lco_input::Dir::Right));
    assert_eq!(num(&r.get("Input", "right-stick-x")), 0.0);
    assert!(
        r.live.repeat.borrow().next_deadline().is_some(),
        "held: it repeats like the left stick"
    );
    r.stick(0.0, 0.0);
    assert_eq!(r.held(), None);
    assert!(r.live.repeat.borrow().next_deadline().is_none());

    // the menu closes under a stick that is still pushed over: nothing repeats in the guide behind it
    r.stick(0.0, 1.0);
    r.call("menu-close", &[]);
    assert!(r.live.repeat.borrow().next_deadline().is_none());
    r.stick(0.0, 0.9);
    assert_eq!(r.held(), None);

    // the window loses the focus with the stick held: its way back is not heard, so it is let go here
    assert!(r.live.guide_menu_press("hot.levels"));
    r.stick(0.0, 1.0);
    assert_eq!(r.held(), Some(lco_input::Dir::Down));
    r.live.focus_changed(false);
    assert_eq!(r.held(), None);
    assert!(r.live.repeat.borrow().next_deadline().is_none());
    r.live.focus_changed(true);
    r.call("menu-close", &[]);

    // and a pad that goes with the stick held leaves nothing held
    assert!(r.live.guide_menu_press("hot.levels"));
    r.stick(0.0, 1.0);
    r.live.pad_event(PadEvent::PadRemoved);
    assert_eq!(r.held(), None);
    assert!(r.live.repeat.borrow().next_deadline().is_none());
}

/// Somebody else's pad stays, and so does the player whose pad becomes another one for a game.
#[test]
fn a_pad_is_connected_until_the_last_one_is_gone() {
    let r = rig();
    let add = || {
        r.live.pad_event(PadEvent::PadAdded {
            family: lco_input::GlyphFamily::Xbox,
            name: "Pad".into(),
            vid: 0x045e,
            pid: 0x028e,
        });
    };
    let remove = || r.live.pad_event(PadEvent::PadRemoved);
    let is_connected = || r.yes("Input", "pad-connected");
    add();
    add();
    assert!(is_connected());
    remove();
    assert!(is_connected());
    remove();
    assert!(!is_connected());
    remove();
    add();
    assert!(is_connected());
}

// ---- "More options" of a game's menu (1.39)

impl Rig {
    /// The game's menu is opened for a game of the test's own.
    fn game_menu(&self) {
        let blank = field(&self.get("Library", "selected"), "game");
        let game = with(&blank, &[("key", s("g:1")), ("name", s("Alpha"))]);
        self.live.values.borrow_mut().insert("g:1".into(), game);
        self.live.open_layer("context-menu", "g:1");
        assert_eq!(self.layer(), "context-menu");
    }

    fn layer(&self) -> String {
        text(&self.get("Nav", "layer"))
    }

    fn rows_of(&self, global: &str, list: &str) -> Vec<String> {
        items(&self.get(global, list))
            .iter()
            .map(|r| text(&field(r, "id")))
            .collect()
    }

    fn more(&self) {
        self.live.invoke("game.more", "");
    }
}

#[test]
fn more_options_of_a_game_open_as_a_small_menu_with_hide_game_in_it() {
    let r = rig_on("_golden-api139");
    r.game_menu();
    let menu = r.rows_of("Actions", "menu");
    let row = items(&r.get("Actions", "menu"))
        .into_iter()
        .find(|x| text(&field(x, "id")) == "game.more")
        .expect("the row is there");
    assert_eq!(text(&field(&row, "group")), "menu");
    assert_eq!(field(&row, "has-submenu"), b(true));
    assert_eq!(text(&field(&row, "hint")), "", "no plus sign");
    for gone in ["game.hide", "game.controllers", "game.steamgrid"] {
        assert!(!menu.contains(&gone.to_string()), "{gone}: {menu:?}");
    }
    assert_eq!(r.menu_id(), "", "closed at first");

    r.more();
    assert_eq!(r.menu_id(), "game.more");
    let under = r.ids("menu-items");
    assert_eq!(under.last().map(String::as_str), Some("game.hide"));
    assert!(under.contains(&"game.controllers".to_string()), "{under:?}");
    assert_eq!(r.rows_of("Actions", "menu"), menu, "nothing unfolds");
    r.more();
    assert_eq!(r.menu_id(), "", "the row again closes it");
    assert!(r.ids("menu-items").is_empty());

    // B closes the small menu, then the game's menu
    r.more();
    r.b();
    assert_eq!(
        (r.menu_id().as_str(), r.layer().as_str()),
        ("", "context-menu")
    );
    r.b();
    assert_eq!(r.layer(), "none");

    // so does a press beside it, and a menu opened again starts closed
    r.game_menu();
    r.more();
    r.call("menu-close", &[]);
    assert_eq!(
        (r.menu_id().as_str(), r.layer().as_str()),
        ("", "context-menu")
    );
    r.more();
    r.live.close_layers();
    assert_eq!(r.menu_id(), "");
    r.game_menu();
    assert_eq!(r.menu_id(), "");
}

#[test]
fn more_options_wait_under_a_menu_of_their_own() {
    let r = rig_on("_golden-api139");
    r.game_menu();
    r.more();
    let under = r.ids("menu-items");
    // what "Save backups" does with the layers
    r.live
        .layers
        .borrow_mut()
        .push(("submenu".into(), "g:1".into()));
    r.live.push_layer();
    assert_eq!(r.menu_id(), "", "nothing is open over the other menu");
    r.b();
    assert_eq!(r.layer(), "context-menu");
    assert_eq!(r.menu_id(), "game.more", "B leads back into it");
    assert_eq!(r.ids("menu-items"), under);
}

#[test]
fn more_options_and_the_menus_of_the_guide_do_not_mix() {
    let r = menu_rig();
    assert!(r.live.guide_menu_press("hot.levels"));
    r.game_menu();
    assert_eq!(r.menu_id(), "", "the guide's closes under the game's menu");
    r.more();
    assert_eq!(r.menu_id(), "game.more");
    // the guide's values are read again meanwhile
    r.live.hot_refresh();
    assert_eq!(r.menu_id(), "game.more");
    // the right stick steps in it like the D-pad
    r.stick(0.0, 0.9);
    assert!(r.held().is_some(), "held while it is open");
    r.b();
    assert_eq!(r.menu_id(), "");
    let repeats = r.live.repeat.borrow().next_deadline().is_some();
    assert!(!repeats, "a stick still pushed over repeats nothing");
    r.stick(0.0, 0.9);
    assert_eq!(r.held(), None, "and is let go");
    r.b();
    assert_eq!(r.layer(), "main-menu", "the guide is in front again");
    assert_eq!(r.menu_id(), "");
}

#[test]
fn a_theme_older_than_the_small_menu_unfolds_more_options_in_the_list() {
    let r = rig_on("_golden-api139");
    r.live.hot_flat();
    r.game_menu();
    let at = |l: &[String], id: &str| l.iter().position(|x| x == id);
    let menu = r.rows_of("Actions", "menu");
    let more = at(&menu, "game.more").expect("the row is there");
    assert_eq!(at(&menu, "game.hide"), None);
    r.more();
    let open = r.rows_of("Actions", "menu");
    assert!(at(&open, "game.hide").is_some_and(|i| i > more), "{open:?}");
    assert_eq!(r.menu_id(), "");
    r.b();
    assert_eq!(r.layer(), "none", "B closes the whole menu");
}

// ---- the game that runs

/// `name` runs, with a window (of a process that cannot be there).
fn runs(r: &Rig, name: &str) {
    *r.live.running.borrow_mut() = vec![lco_core::tracker::RunningGame {
        uuid: name.to_lowercase(),
        name: name.into(),
        can_stop: true,
        window_pids: vec![i32::MAX],
        ..Default::default()
    }];
}

#[test]
fn over_a_game_the_strip_has_only_its_captures() {
    let r = rig();
    let kinds = |r: &Rig| -> Vec<String> {
        items(&r.get("Captures", "items"))
            .iter()
            .map(|i| text(&field(i, "kind")))
            .collect()
    };
    runs(&r, "Alpha");
    r.live.open_layer("main-menu", "");
    r.until("its two screenshots", |r| kinds(r).len() == 2);
    assert_eq!(kinds(&r), ["shot", "shot"]);
    r.live.close_layers();
    // the next game: its clip and nothing of the one before
    runs(&r, "Beta");
    r.live.open_layer("main-menu", "");
    r.until("its clip", |r| kinds(r) == ["clip"]);
    r.live.close_layers();
    runs(&r, "Gamma");
    r.live.open_layer("main-menu", "");
    r.until("the words", |r| {
        r.word("empty-text") == "This game's clips and screenshots show up here."
    });
    assert!(kinds(&r).is_empty());
    r.live.close_layers();
}

// ---- the "Mods" row of a game's menu

#[test]
fn a_game_has_the_mods_row_only_while_a_mod_manager_looks_after_it() {
    let r = rig_on("_golden-api140");
    let has = |r: &Rig| r.rows_of("Actions", "menu").iter().any(|i| i == "ext.mods");
    r.game_menu();
    assert!(!has(&r), "nobody looks after its mods");
    r.live.close_layers();
    r.live.step_mods_page("g:1", "empty");
    r.game_menu();
    assert!(has(&r), "a manager, though without any mods yet");
    r.live.close_layers();
    r.live.step_mods_page("g:2", "empty");
    r.game_menu();
    assert!(!has(&r), "the manager of another game");
}

/// 1.53: every row of the console's guide says what it stands for.
#[test]
fn every_row_of_the_consoles_guide_has_a_sign() {
    let r = menu_rig();
    let mut seen = 0;
    for tab in ["player", "controllers", "system", "share"] {
        for row in items(&r.get("GuideMenu", tab)) {
            let id = text(&field(&row, "id"));
            let sign = text(&field(&row, "sign"));
            assert_eq!(sign, lco_core::guide_menu::sign(&id), "{tab}: {id}");
            assert!(!sign.is_empty(), "{tab}: {id} has no sign");
            seen += 1;
        }
    }
    assert!(seen > 4, "{seen}");
}
