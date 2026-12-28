//! Trimming in the Share tab: what every key does in every step, with a scripted player and a cutter that only copies.

use super::*;
use crate::share_tab::trim::{Tools, TrimView};

type Asked = Arc<Mutex<Vec<(PathBuf, f64, f64, Save)>>>;

/// A clip of half a minute that plays at 12 s, in a tab whose theme can show the trimming. What the cutter was asked for
/// is written down; it answers `answer`, or copies the clip to where the real one would put the part.
fn rig(tag: &str, answer: Option<Fail>) -> (Rig, Asked) {
    let mut r = Rig::new(tag);
    r.clip("old", 1000);
    r.clip("new", 2000);
    let asked: Asked = Arc::default();
    let log = asked.clone();
    r.tab.set_trims(true);
    r.tab.tools = Tools {
        save: Arc::new(move |c, from, to, how, trash| {
            log.lock().unwrap().push((c.path.clone(), from, to, how));
            if let Some(f) = &answer {
                return Err(f.clone());
            }
            let part = c.path.with_file_name("part.tmp");
            std::fs::write(&part, "a part").unwrap();
            let path = match how {
                Save::New => {
                    let to = c.path.with_file_name("part.mp4");
                    std::fs::rename(&part, &to).unwrap();
                    to
                }
                Save::Replace => {
                    crate::trash::replace_in(trash, &c.path, &part).unwrap();
                    let f = std::fs::File::options().write(true).open(&c.path);
                    f.unwrap().set_modified(c.when).unwrap();
                    c.path.clone()
                }
            };
            Ok(Cut { path, early: 0.0 })
        }),
        strip: Arc::new(|_, len| {
            assert_eq!(len, 30.0);
            Ok(Pixels {
                w: 2,
                h: 1,
                rgba: vec![7; 8],
            })
        }),
    };
    r.show();
    r.play();
    r.script.push(Event::Time {
        pos: 12.0,
        dur: 30.0,
    });
    r.tab.tick(Instant::now());
    (r, asked)
}

impl Rig {
    /// The player arrived at a picture.
    fn lands(&mut self, pos: f64) {
        self.script.picture(1, RED);
        self.script.push(Event::Time { pos, dur: 30.0 });
        self.until("the move", |t| t.trimming().is_none_or(|t| !t.moves()));
    }

    fn trims(&mut self) {
        self.act("menu");
        self.act("menu:trim");
        self.lands(12.05);
        self.script_from_here();
    }

    fn script_from_here(&self) {
        self.script.forget();
    }

    fn trim(&self) -> TrimView {
        self.view().trim
    }

    fn keys(&self) -> Vec<(&'static str, String)> {
        self.view().preview_hints
    }

    fn says(&self) -> [String; 3] {
        let t = self.trim();
        [t.start_text, t.title, t.end_text]
    }

    /// To the save menu with the part from 12.05 to 20.
    fn chooses(&mut self) {
        self.trims();
        self.act("toggle");
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(1));
            self.act("forward");
            // (a held direction is another test)
            self.tab
                .grown
                .as_mut()
                .unwrap()
                .trim
                .as_mut()
                .unwrap()
                .let_go();
        }
        self.lands(20.05);
        self.act("toggle");
    }
}

fn labels(keys: &[(&'static str, String)]) -> Vec<String> {
    keys.iter().map(|(g, l)| format!("{g}:{l}")).collect()
}

#[test]
fn the_menu_of_a_clip_offers_it_where_the_theme_can_show_it() {
    let (mut r, _) = rig("trim-menu", None);
    let ids = |r: &Rig| r.view().menu.iter().map(|m| m.id).collect::<Vec<_>>();
    r.act("menu");
    assert_eq!(ids(&r), ["trim", "folder", "delete"]);
    r.tab.set_trims(false);
    assert_eq!(ids(&r), ["folder", "delete"]);
    r.act("menu:trim");
    assert!(r.tab.trimming().is_none(), "an old theme cannot get in");
    r.tab.set_trims(true);
    // too short to take anything off
    r.tab.grown.as_mut().unwrap().dur = 1.9;
    assert_eq!(ids(&r), ["folder", "delete"]);
    r.act("menu:trim");
    assert!(r.tab.trimming().is_none());
    // a clip that cannot be played, a screenshot
    r.tab.grown.as_mut().unwrap().dur = 30.0;
    r.script.push(Event::Failed("x".into()));
    r.tab.tick(Instant::now());
    assert_eq!(ids(&r), ["folder", "delete"]);
    r.shot("shot", 3000);
    r.tab.close_preview();
    r.tab.cursor = 0;
    r.show();
    r.act("open");
    r.act("menu");
    assert_eq!(ids(&r), ["folder", "delete"]);
}

#[test]
fn a_part_is_chosen_in_three_steps() {
    let (mut r, asked) = rig("trim-steps", None);
    assert_eq!(r.trim(), TrimView::default());
    r.act("menu");
    r.act("menu:trim");
    assert_eq!(r.script.commands(), ["trim on"]);
    r.lands(12.05);
    r.script.forget();
    let v = r.view();
    assert_eq!((v.preview_state, v.menu_open), ("paused", false));
    assert_eq!((v.trim.state, v.trim.from, v.trim.to), ("start", 0.0, 1.0));
    assert_eq!(r.says(), ["0:12.05", "Find the start", "0:30.00"]);
    assert_eq!(
        labels(&r.keys()),
        [
            "a:Start here",
            "dpad-h:1 s",
            "lb+rb:1 picture",
            "y:Play",
            "b:Back"
        ]
    );
    r.until("the filmstrip", |t| t.trimming().unwrap().has_strip());
    assert_eq!(r.trim().strip.unwrap().w, 2);
    // the first picture
    r.act("rewind");
    assert_eq!(r.script.commands(), ["seek 11.05"]);
    assert_eq!(
        r.says()[0],
        "0:11.05",
        "the bar does not wait for the player"
    );
    r.lands(11.0667);
    r.act("toggle");
    let t = r.trim();
    assert_eq!((t.state, t.to), ("end", 1.0));
    assert!((t.from - 11.0667 / 30.0).abs() < 1e-4);
    assert_eq!(r.says(), ["Start 0:11.07", "Find the end", "0:11.07"]);
    // nothing to end yet: no A
    assert_eq!(
        labels(&r.keys()),
        [
            "dpad-h:1 s",
            "lb+rb:1 picture",
            "x:To the end",
            "y:Play from the start",
            "b:Back"
        ]
    );
    r.act("toggle");
    assert_eq!(r.trim().state, "end");
    // the last one
    r.script.forget();
    r.act("forward");
    r.act("forward");
    assert_eq!(r.script.commands(), ["seek 12.07", "seek 13.07"]);
    r.lands(13.0667);
    assert_eq!(r.keys()[0], ("a", "End here".to_string()));
    r.script.forget();
    r.act("toggle");
    let v = r.view();
    assert_eq!(v.trim.state, "save");
    assert_eq!(r.says(), ["Start 0:11.07", "0:02.00 kept", "End 0:13.07"]);
    assert_eq!(
        (v.menu_open, v.menu_title.as_str()),
        (true, "Save trimmed clip")
    );
    let rows: Vec<_> = v.menu.iter().map(|m| (m.id, m.hint)).collect();
    assert_eq!(
        rows,
        [
            ("trim-new", "The old clip stays as it is."),
            ("trim-replace", "The old one goes to the trash.")
        ]
    );
    assert_eq!(labels(&r.keys()), ["a:Select", "b:Change the end"]);
    // what is kept plays behind the menu
    assert_eq!(r.script.commands(), ["play 11.07 13.07"]);
    assert_eq!(v.preview_state, "playing");
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn a_trimmed_clip_says_where_a_step_has_nowhere_to_go() {
    let (mut r, _) = rig("trim-ends", None);
    let ends = |r: &Rig| {
        let v = r.view();
        (v.preview_at_start, v.preview_at_end)
    };
    // the player shows this picture now
    let shows = |r: &mut Rig, pos: f64| {
        r.script.push(Event::Time { pos, dur: 30.0 });
        r.tab.tick(Instant::now());
        assert!((r.tab.grown.as_ref().unwrap().pos - pos).abs() < 1e-9);
    };
    r.trims();
    assert_eq!(ends(&r), (false, false));
    // the first picture of the clip
    shows(&mut r, 0.0333);
    assert_eq!(ends(&r), (false, false), "one picture is before it");
    r.act("rewind");
    assert_eq!(ends(&r), (true, false), "from the press on");
    shows(&mut r, 0.0);
    assert_eq!(ends(&r), (true, false));
    assert!(!r.tab.nudge(-1), "and a picture back is none");
    // while the end is looked for it is the first picture of the part
    shows(&mut r, 12.05);
    r.act("toggle");
    assert_eq!(r.trim().state, "end");
    assert_eq!(ends(&r), (true, false));
    r.act("rewind");
    shows(&mut r, 12.05);
    assert_eq!(ends(&r), (true, false));
    shows(&mut r, 12.0833);
    assert_eq!(ends(&r), (false, false));
    // where the sound goes on behind the pictures, a step on that came no further says so, for this picture
    shows(&mut r, 29.0);
    assert!(r.tab.nudge(1));
    shows(&mut r, 29.0333);
    assert_eq!(ends(&r), (false, false), "it went on");
    assert!(r.tab.nudge(1));
    shows(&mut r, 29.0333);
    assert_eq!(ends(&r), (false, true));
    assert!(r.tab.nudge(-1));
    shows(&mut r, 29.0);
    assert_eq!(ends(&r), (false, false));
    // the last picture is known once it was shown; the one before it is not the last
    r.act("edge");
    shows(&mut r, 29.9667);
    assert_eq!(ends(&r), (false, true));
    shows(&mut r, 29.9333);
    assert_eq!(ends(&r), (false, false));
    shows(&mut r, 20.05);
    r.act("toggle");
    assert_eq!(r.trim().state, "save");
    assert_eq!(ends(&r), (true, true), "no key moves it any more");
}

#[test]
fn b_goes_back_one_step_at_a_time() {
    let (mut r, asked) = rig("trim-back", None);
    r.chooses();
    assert_eq!(r.trim().state, "save");
    r.script.forget();
    r.act("menu-close");
    assert_eq!((r.trim().state, r.view().menu_open), ("end", false));
    assert_eq!(r.script.commands(), ["pause", "seek 20.05"]);
    r.lands(20.05);
    assert_eq!(r.says()[2], "0:20.05");
    r.act("close");
    assert_eq!(r.trim().state, "start");
    r.lands(12.05);
    assert_eq!(r.says()[0], "0:12.05");
    r.script.forget();
    r.act("close");
    // and the clip plays on as it did
    assert_eq!(r.trim(), TrimView::default());
    assert_eq!(r.script.commands(), ["trim off", "resume"]);
    assert_eq!(r.view().preview_state, "playing");
    assert_eq!(r.view().preview_id, r.tab.list[0].0);
    assert!(asked.lock().unwrap().is_empty());
    // a clip that was paused stays so
    r.act("toggle");
    r.trims();
    r.act("close");
    assert_eq!(r.script.commands(), ["trim off"]);
    assert_eq!(r.view().preview_state, "paused");
}

#[test]
fn only_a_picture_the_player_arrived_at_is_taken() {
    let (mut r, _) = rig("trim-arrive", None);
    r.trims();
    // A at once after a step: it waits for the picture that comes
    assert!(r.tab.nudge(1));
    r.act("toggle");
    assert_eq!(r.trim().state, "start");
    r.script.picture(2, RED);
    for _ in 0..5 {
        r.tab.tick(Instant::now());
    }
    assert_eq!(r.trim().state, "start", "the picture has not said its time");
    r.script.push(Event::Time {
        pos: 12.0667,
        dur: 30.0,
    });
    r.tab.tick(Instant::now());
    assert_eq!(r.trim().state, "end");
    assert_eq!(r.says()[0], "Start 0:12.07");
    // another move takes the wish back
    r.act("forward");
    r.act("toggle");
    r.act("forward");
    r.lands(14.0667);
    assert_eq!(r.trim().state, "end");
    r.act("forward");
    assert_eq!(r.says()[2], "0:15.07", "the bar does not wait");
    // a player that says nothing is not waited for for good
    r.act("toggle");
    r.until("the picture", |t| t.trim_view().state == "save");
}

#[test]
fn y_plays_the_part_and_stops_where_it_was_looked_for() {
    let (mut r, _) = rig("trim-play", None);
    r.trims();
    // looking for the start: on from here
    r.act("play");
    assert_eq!(r.script.commands(), ["play 12.05 30.00"]);
    assert_eq!(r.view().preview_state, "playing");
    assert!(r.keys().contains(&("y", "Pause".to_string())));
    r.lands(12.06);
    assert_eq!(r.tab.every(), Some(Duration::from_millis(4)));
    r.script.push(Event::Time {
        pos: 14.0,
        dur: 30.0,
    });
    r.tab.tick(Instant::now());
    // A while it plays: it stands first, and the picture it stands on is taken
    r.script.forget();
    r.act("toggle");
    assert_eq!(r.script.commands(), ["pause"]);
    assert_eq!(
        (r.trim().state, r.view().preview_state),
        ("start", "paused")
    );
    r.script.push(Event::Time {
        pos: 14.05,
        dur: 30.0,
    });
    r.until("the picture", |t| t.trim_view().state == "end");
    assert_eq!(r.says()[0], "Start 0:14.05");
    // no end was looked for yet: on to the end of the clip
    r.script.forget();
    r.act("play");
    assert_eq!(r.script.commands(), ["play 14.05 30.00"]);
    r.lands(14.05);
    // the player says when it stands
    r.script.push(Event::Time {
        pos: 29.98,
        dur: 30.0,
    });
    r.script.push(Event::State(State::Paused));
    r.tab.tick(Instant::now());
    assert_eq!(r.view().preview_state, "paused");
    assert!(!r.keys().contains(&("x", "To the end".to_string())));
    // from a place that was looked for: the part, and back to that place
    r.act("rewind");
    r.lands(28.98);
    r.script.forget();
    r.act("play");
    assert_eq!(r.script.commands(), ["play 14.05 28.98"]);
}

#[test]
fn a_move_stays_within_what_can_be_chosen() {
    let (mut r, _) = rig("trim-edges", None);
    r.trims();
    // the start
    for _ in 0..3 {
        r.tab.grown.as_mut().unwrap().pos = 0.4;
        r.act("rewind");
    }
    assert_eq!(r.script.commands().last().unwrap(), "seek 0.00");
    r.lands(0.0);
    assert!(!r.tab.nudge(-1), "there is no picture before the first");
    // a part needs a second: A does nothing so near the end
    r.act("edge");
    assert_eq!(r.says()[0], "0:00.00", "X is for the end");
    r.tab.grown.as_mut().unwrap().pos = 29.5;
    assert_ne!(r.keys()[0].0, "a");
    r.act("toggle");
    assert_eq!(r.trim().state, "start");
    r.tab.grown.as_mut().unwrap().pos = 0.0;
    r.act("toggle");
    assert_eq!(r.trim().state, "end");
    // all of it is no part
    r.act("edge");
    r.lands(29.9833);
    assert_eq!(r.says()[1], "This is the whole clip");
    assert_ne!(r.keys()[0].0, "a");
    r.act("toggle");
    assert_eq!(r.trim().state, "end");
    assert!(r.tab.nudge(-1));
    r.lands(29.9667);
    assert_eq!(r.keys()[0], ("a", "End here".to_string()));
    // the end is never before the start
    r.act("close");
    r.lands(0.0);
    r.act("forward");
    r.lands(1.0);
    r.act("toggle");
    r.act("rewind");
    r.lands(1.0);
    assert!(!r.tab.nudge(-1));
    assert!(r.tab.nudge(1));
}

/// The sound of a clip can go on behind its last picture, and a picture can stand for a while.
#[test]
fn where_the_player_lands_is_what_counts() {
    let (mut r, _) = rig("trim-lands", None);
    r.trims();
    r.act("toggle");
    // a gap: the picture that is shown began a while before the second that was asked for
    r.act("forward");
    r.act("toggle");
    r.lands(13.6);
    assert_eq!(
        (r.trim().state, r.says()[2].as_str()),
        ("save", "End 0:13.60")
    );
    r.act("menu-close");
    r.lands(13.6);
    // the end of the clip: half a second of sound without a picture
    r.act("edge");
    assert_eq!(r.script.commands().last().unwrap(), "seek 30.00");
    r.lands(29.5);
    assert_eq!(r.says()[2], "0:29.50");
    assert!(!r.keys().contains(&("x", "To the end".to_string())));
    // from the first picture on that is the whole clip
    r.act("close");
    r.lands(12.05);
    r.tab.grown.as_mut().unwrap().pos = 0.0;
    r.act("toggle");
    r.act("edge");
    r.lands(29.5);
    assert_eq!(r.says()[1], "This is the whole clip");
}

/// The same end, found by playing up to it.
#[test]
fn a_part_that_ran_out_shows_where_the_last_picture_is() {
    let (mut r, _) = rig("trim-ran-out", None);
    r.trims();
    let runs_out = |r: &mut Rig| {
        r.lands(20.0);
        r.script.push(Event::State(State::Paused));
        r.tab.tick(Instant::now());
        r.lands(29.5);
        r.script.forget();
    };
    r.act("play");
    runs_out(&mut r);
    // on from the end there is nothing: from the beginning again
    r.act("play");
    assert_eq!(r.script.commands(), ["play 0.00 30.00"]);
    runs_out(&mut r);
    r.tab.grown.as_mut().unwrap().pos = 0.0;
    r.act("toggle");
    r.act("play");
    runs_out(&mut r);
    assert_eq!(r.says()[1], "This is the whole clip");
    // stopped on the way it is no end
    r.act("play");
    r.lands(12.0);
    r.act("play");
    r.lands(12.0);
    assert_eq!(r.says()[1], "Find the end");
}

#[test]
fn a_direction_that_is_held_goes_faster_in_a_long_clip() {
    let (mut r, _) = rig("trim-held", None);
    r.trims();
    let g = r.tab.grown.as_mut().unwrap();
    g.dur = 900.0;
    let t = g.trim.as_mut().unwrap();
    let t0 = Instant::now();
    let at = |ms| t0 + Duration::from_millis(ms);
    let goes: Vec<f64> = (0..7).map(|n| t.stride(1, 900.0, at(n * 200))).collect();
    assert_eq!(goes, [1.0, 1.0, 1.0, 1.0, 1.0, 30.0, 30.0]);
    // the other way, or let go in between
    assert_eq!(t.stride(-1, 900.0, at(1300)), 1.0);
    for n in 0..9 {
        assert_eq!(t.stride(1, 900.0, at(3000 + n * 400)), 1.0);
    }
    // a minute: two seconds at a time
    let goes: Vec<f64> = (0..6)
        .map(|n| t.stride(1, 61.6, at(9000 + n * 200)))
        .collect();
    assert_eq!((goes[4], (goes[5] * 100.0).round()), (1.0, 205.0));
}

#[test]
fn a_new_clip_is_shown_as_soon_as_it_is_there() {
    let (mut r, asked) = rig("trim-new", None);
    r.chooses();
    let old = r.view().preview_id;
    r.script.forget();
    r.act("menu:trim-new");
    let v = r.view();
    assert_eq!(
        (v.trim.state, v.trim.title.as_str()),
        ("saving", "Saving\u{2026}")
    );
    assert_eq!((v.menu_open, v.preview_state), (false, "paused"));
    assert_eq!(labels(&r.keys()), ["b:Back"]);
    assert!(r.tab.saving());
    let ticks = r.until("the part", |t| !t.saving());
    let said: Vec<_> = ticks.into_iter().filter_map(|t| t.said).collect();
    assert_eq!(said, [("Saved as a new clip".to_string(), true)]);
    let a = asked.lock().unwrap().clone();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].0.file_name().unwrap(), "new.mp4");
    assert_eq!((a[0].1, a[0].2, a[0].3), (12.05, 20.05, Save::New));
    // it was made now, so it is the newest, and it is grown in place of the other one
    assert_eq!(r.titles(), ["part", "new", "old"]);
    let v = r.view();
    assert_eq!((v.cursor, v.trim), (0, TrimView::default()));
    assert_eq!(v.preview_id, v.items[0].id);
    assert_ne!(v.preview_id, old);
    r.quiet();
    assert_eq!(r.titles(), ["part", "new", "old"]);
    assert_eq!(
        r.script.started().last().unwrap().0.file_name().unwrap(),
        "part.mp4"
    );
}

#[test]
fn a_replaced_clip_keeps_its_place() {
    let (mut r, asked) = rig("trim-replace", None);
    r.act("close");
    r.tab.nudge(1);
    r.play();
    r.chooses();
    let old = r.view().preview_id;
    let thumb = r.cache(&old, "jpg");
    assert!(thumb.is_file());
    r.act("menu:trim-replace");
    let ticks = r.until("the part", |t| !t.saving());
    let said = ticks.into_iter().find_map(|t| t.said).unwrap();
    assert_eq!(
        said,
        ("Saved. The old clip is in the trash.".to_string(), true)
    );
    assert_eq!(asked.lock().unwrap()[0].3, Save::Replace);
    assert_eq!(r.titles(), ["new", "old"]);
    let v = r.view();
    assert_eq!((v.cursor, &v.preview_id), (1, &v.items[1].id));
    assert_ne!(v.preview_id, old);
    assert!(!thumb.exists(), "the thumbnail of the old one is of no use");
    r.quiet();
    assert_eq!(r.titles(), ["new", "old"]);
    let trash = r.dir.join("Trash/files/old.mp4");
    assert_eq!(std::fs::read(trash).unwrap(), b"not a clip");
}

#[test]
fn it_is_saved_even_when_nobody_waits_for_it() {
    let (mut r, _) = rig("trim-leave", None);
    r.chooses();
    r.act("menu:trim-new");
    r.act("close");
    assert_eq!(r.view().preview_id, "");
    assert!(r.tab.saving());
    // no second one meanwhile
    r.act("open");
    r.act("menu");
    assert_eq!(r.view().menu[0].id, "folder");
    r.tab.rest();
    let ticks = r.until("the part", |t| !t.saving());
    assert!(ticks.iter().any(|t| t.said.is_some()));
    r.quiet();
    assert_eq!(r.view().preview_id, "", "nothing opens by itself");
    assert_eq!(r.titles(), ["part", "new", "old"]);
}

#[test]
fn a_part_that_could_not_be_saved_says_why_and_can_be_tried_again() {
    for (why, words) in [
        (Fail::Space, "There is not enough room on the disk."),
        (
            Fail::Changed,
            "The clip was changed meanwhile. Nothing was saved.",
        ),
        (Fail::Other("x".into()), "The clip could not be trimmed."),
    ] {
        let (mut r, asked) = rig("trim-fail", Some(why));
        r.chooses();
        r.act("menu:trim-replace");
        let ticks = r.until("the answer", |t| !t.saving());
        let said = ticks.into_iter().find_map(|t| t.said).unwrap();
        assert_eq!(said, (words.to_string(), false));
        assert_eq!((r.trim().state, r.view().menu_open), ("end", false));
        assert_eq!(r.titles(), ["new", "old"]);
        r.lands(20.05);
        r.act("toggle");
        r.act("menu:trim-new");
        r.until("the answer", |t| !t.saving());
        assert_eq!(asked.lock().unwrap().len(), 2);
    }
}

#[test]
fn an_early_start_is_said() {
    let (mut r, _) = rig("trim-early", None);
    r.tab.tools.save = Arc::new(|c, _, _, _, _| {
        let path = c.path.with_file_name("part.mp4");
        std::fs::write(&path, "a part").unwrap();
        Ok(Cut { path, early: 1.26 })
    });
    r.chooses();
    r.act("menu:trim-new");
    let ticks = r.until("the part", |t| !t.saving());
    let said = ticks.into_iter().find_map(|t| t.said).unwrap();
    assert_eq!(
        said.0,
        "Saved. It starts 1.3 s earlier: this clip cannot be cut at every picture."
    );
}

#[test]
fn only_clips_of_foyer_are_cut() {
    let (mut r, asked) = rig("trim-ours", None);
    r.chooses();
    let g = r.tab.grown.as_mut().unwrap();
    g.cap.path = r.dir.join("elsewhere.mp4");
    r.act("menu:trim-replace");
    r.until("the answer", |t| !t.saving());
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn whatever_ends_a_preview_ends_the_trimming() {
    let (mut r, _) = rig("trim-ends", None);
    r.trims();
    r.tab.row_runs();
    assert_eq!(r.view().trim, TrimView::default());
    r.play();
    r.act("away");
    assert_eq!(
        (r.view().trim.state, r.view().preview_id.as_str()),
        ("", "")
    );
    r.play();
    r.trims();
    // the player died
    r.script.push(Event::Failed("x".into()));
    r.tab.tick(Instant::now());
    let v = r.view();
    assert_eq!((v.trim.state, v.preview_state), ("", "failed"));
    // B closes it now
    r.act("close");
    assert_eq!(r.view().preview_id, "");
}

#[test]
fn a_clip_can_be_trimmed_before_its_player_came() {
    let (mut r, _) = rig("trim-early-player", None);
    r.act("close");
    r.quiet();
    // the player that was there ends on a thread of its own
    let script = r.script.clone();
    r.until("the old player", |_| {
        script.commands().last().is_some_and(|c| c == "quit")
    });
    r.script.forget();
    r.act("open");
    r.act("menu");
    r.act("menu:trim");
    assert_eq!(r.trim().state, "start");
    r.until("the player", |t| {
        t.jobs == 0 && t.grown.as_ref().is_some_and(|g| g.player.is_some())
    });
    assert_eq!(r.script.commands(), ["trim on"]);
    r.lands(0.0);
    assert_eq!(r.says()[0], "0:00.00");
}
