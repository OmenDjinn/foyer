//! What comes by itself, in a theme with a list for it and in the others. SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::live::own_theme_tests::{Rig, picture, rig, rig_with};
use crate::live::unlocks::tests::game;
use lco_core::avatar_unlocks::{Need, Rule};
use lco_core::downloads::{Record, State};
use lco_core::guide_pictures::Store;
use lco_desktop::pad_battery::{Battery, Said};
use lco_services::downloads::Snapshot;

const LIST: &str = "[notices]\nover_games = true\nawards = true";

fn items(r: &Rig, member: &str) -> Vec<Value> {
    match r.get("Toasts", member) {
        Value::Model(m) => m.iter().collect(),
        _ => vec![],
    }
}
/// `head|text|kind` of each
fn said(r: &Rig, member: &str) -> Vec<String> {
    items(r, member)
        .iter()
        .map(|t| {
            ["head", "text", "kind"]
                .map(|k| text(&field(t, k)))
                .join("|")
        })
        .collect()
}
fn file(name: &str) -> Told {
    Told::of(nt::DOWNLOAD, "Download complete", name).opens("nav.downloads", "")
}
/// What stands there has had its time.
fn time_passes(r: &Rig) {
    r.live.notices.until.set(None);
    r.live.notice_next();
}

#[test]
fn nxe_and_a_theme_without_a_list_hear_it_as_before() {
    for r in [rig(false), rig(true)] {
        r.live.tell("Blue finished downloading", file("Blue"));
        r.live.tell("Green finished downloading", file("Green"));
        // the last one at once
        assert_eq!(said(&r, "items"), ["|Green finished downloading|info"]);
        assert!(items(&r, "history").is_empty());
        assert_eq!(num(&r.get("Toasts", "unseen")), 0.0);
        // nor does it get a list when somebody asks for one
        r.live.notices_ask(Ask::Quiet(true));
        assert_eq!(r.get("Toasts", "quiet"), b(false));
        r.live.toast_as("A song", "music");
        assert_eq!(said(&r, "items"), ["|A song|music"]);
    }
}

#[test]
fn a_theme_with_a_list_keeps_them_and_shows_one_after_the_other() {
    let r = rig_with(true, LIST);
    r.live.tell("Blue finished downloading", file("Blue"));
    r.live.tell("Green finished downloading", file("Green"));
    let (blue, green) = (
        "Download complete|Blue|download",
        "Download complete|Green|download",
    );
    assert_eq!(said(&r, "items"), [blue]);
    assert_eq!(said(&r, "history"), [green, blue]);
    assert_eq!(num(&r.get("Toasts", "unseen")), 2.0);
    let first = &items(&r, "history")[0];
    assert_eq!(text(&field(first, "when-text")), "Just now");
    assert_eq!(text(&field(first, "action")), "nav.downloads");
    assert!(!text(&field(first, "id")).is_empty());
    time_passes(&r);
    assert_eq!(said(&r, "items"), [green]);
    // an answer to a press takes the place at once and is not kept
    r.live.toast("Added to favourites");
    assert_eq!(said(&r, "items"), ["|Added to favourites|info"]);
    assert_eq!(items(&r, "history").len(), 2);
    // more than fit in the line are in the list only
    for i in 0..9 {
        r.live.tell("", file(&format!("File {i}")));
    }
    assert_eq!(items(&r, "history").len(), 11);
    assert_eq!(r.live.notices.waiting.borrow().len(), WAIT_MOST);
}

#[test]
fn the_user_sees_and_empties_the_list() {
    let r = rig_with(true, LIST);
    r.live.tell("", file("Blue"));
    r.say("Toasts", "seen", &[]);
    assert_eq!(num(&r.get("Toasts", "unseen")), 0.0);
    assert_eq!(items(&r, "history").len(), 1);
    r.say("Toasts", "forget", &[]);
    assert!(items(&r, "history").is_empty());
}

#[test]
fn do_not_disturb_is_kept_and_leaves_the_answers_to_a_press() {
    let r = rig_with(true, LIST);
    let l = &r.live;
    l.notices_ask(Ask::Quiet(true));
    assert_eq!(r.get("Toasts", "quiet"), b(true));
    let kept = r.settings()["themes"]["theme"]["notices"]["quiet"].clone();
    assert_eq!(kept, toml::Value::Boolean(true));
    l.tell("", file("Blue"));
    l.toast_as("A song", "music");
    l.notice_came(Told::of("pad", "", "A pad came"), Comes::Passing);
    assert!(items(&r, "items").is_empty(), "{:?}", said(&r, "items"));
    assert_eq!(items(&r, "history").len(), 1, "it is in the list");
    // the user pressed for this one
    let shot = Told::of(nt::CAPTURE, "Blue", "Screenshot saved");
    l.notice_came(shot, Comes::Answer);
    assert_eq!(said(&r, "items"), ["Blue|Screenshot saved|capture"]);
    assert_eq!(items(&r, "history").len(), 2);
    // and this one cannot wait
    l.notices.until.set(None);
    l.notice_came(Told::of("warn", "", "Battery low"), Comes::Urgent);
    assert_eq!(said(&r, "items"), ["|Battery low|warn"]);
    assert_eq!(items(&r, "history").len(), 2, "no news for later");
    // the next start of the console
    l.notices.book.replace(Book::default());
    l.notices_start();
    assert_eq!(r.get("Toasts", "quiet"), b(true));
}

#[test]
fn an_undo_is_not_taken_away() {
    let r = rig_with(true, LIST);
    *r.live.org_undo.borrow_mut() = Some(lco_org::OrgUndoSpec::TagCreate { id: 1 });
    r.live.toast_with("Moved", "", "Undo");
    r.live.notices.until.set(None);
    r.live.tell("", file("Blue"));
    assert_eq!(said(&r, "items"), ["|Moved|"]);
    r.live.org_undo_clear();
    time_passes(&r);
    assert_eq!(said(&r, "items"), ["Download complete|Blue|download"]);
}

#[test]
fn a_capture_has_its_picture_as_large_as_the_theme_draws_it() {
    let r = rig_with(true, LIST);
    let l = &r.live;
    let made = Store::new(r.path("made"));
    assert!(l.guide_cards.store.set(made.clone()).is_ok());
    let shot = r.path("theme/assets/hero.png");
    // 64 x 64 of the design, on a screen of 720 lines
    let shape = l.notice_shape().unwrap();
    made.make(&shot, shape).unwrap();
    l.capture_told("Blue", "Screenshot saved", &shot);
    for member in ["items", "history"] {
        let t = &items(&r, member)[0];
        assert_eq!(field(t, "has-picture"), b(true), "{member}");
        let Value::Image(i) = field(t, "picture") else {
            panic!("no picture");
        };
        assert_eq!((i.size().width, i.size().height), (43, 43), "{member}");
    }
    assert_eq!(
        text(&field(&items(&r, "history")[0], "action")),
        "nav.share"
    );
}

#[test]
fn what_is_told_of_a_game_has_its_picture() {
    let r = rig_with(true, LIST);
    let l = &r.live;
    *l.rows.borrow_mut() = vec![game(7, 0, false, false)];
    let cover = format!("game-7-{}.jpg", lco_media::data::mark(None));
    let cover = r.path("covers").join(format!("7-{cover}"));
    picture(&cover, 60, 90);
    let of_newest = || l.notices.book.borrow().list[0].picture.clone();
    let news = |key: &str| Told::of("ok", "Blue", "It is in its place").opens("nav.game", key);
    l.tell("", news("7"));
    assert_eq!(of_newest(), Some(cover.clone()));
    // one that brings a picture keeps it, and nobody else gets one
    let own = Some(r.path("theme/assets/hero.png"));
    let picture = own.clone();
    l.tell(
        "",
        Told {
            picture,
            ..news("7")
        },
    );
    assert_eq!(of_newest(), own);
    l.tell("", news("8"));
    assert_eq!(of_newest(), None);

    // a download knows its game in another place
    let downloads = |state: State| {
        let file = |id: &str, art: &str| Record {
            id: id.into(),
            name: format!("File {id}"),
            art: art.into(),
            state,
            ..Record::default()
        };
        l.downloads_snapshot(Snapshot {
            records: vec![file("a", ""), file("b", "7")],
            ..Snapshot::default()
        });
    };
    downloads(State::Active);
    for (state, head) in [
        (State::Done, "Download complete"),
        (State::Failed, "Download failed"),
    ] {
        downloads(state);
        assert_eq!(l.notices.book.borrow().list[0].head, head);
        assert_eq!(of_newest(), Some(cover.clone()));
        assert_eq!(l.notices.book.borrow().list[1].picture, None);
        downloads(State::Active);
    }
}

/// a cap for three favourites
const CAP: [Rule; 1] = [Rule {
    row: "hat",
    choice: "cap",
    need: Need::Favourites(3),
}];

#[test]
fn what_was_earned_is_told_but_not_what_was_there_before() {
    let games = |n: i64| (1..=n).map(|i| game(i, 1, true, false)).collect();
    let written = |r: &Rig, words: &str| {
        let f = r.path("lutris-console/nxe/avatars").join("earned.toml");
        for _ in 0..200 {
            if std::fs::read_to_string(&f).is_ok_and(|t| t.contains(words)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{} has no {words:?}", f.display());
    };
    let start = |more: &str, n: i64| {
        let r = rig_with(true, more);
        *r.live.rows.borrow_mut() = games(n);
        r.live.unlocks.rules.set(&CAP);
        r.live.unlocks_check();
        r.live.unlocks_news();
        r
    };
    // three favourites from the time before the theme: earned, and nobody is told
    let r = start(LIST, 3);
    written(&r, "hat=cap");
    assert!(items(&r, "history").is_empty());

    // one that is earned later is news
    let r = start(LIST, 1);
    written(&r, "earned = [");
    *r.live.rows.borrow_mut() = games(3);
    r.live.unlocks_check();
    r.live.unlocks_news();
    assert_eq!(said(&r, "history"), ["3 favourites|Cap earned|award"]);
    assert_eq!(said(&r, "items"), ["3 favourites|Cap earned|award"]);
    // once
    r.live.unlocks_check();
    r.live.unlocks_news();
    assert_eq!(items(&r, "history").len(), 1);

    // the library is not known yet: nothing is earned from it, and nothing begins
    let r = start(LIST, 0);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!r.path("lutris-console/nxe/avatars/earned.toml").exists());
    *r.live.rows.borrow_mut() = games(3);
    r.live.unlocks_check();
    r.live.unlocks_news();
    written(&r, "hat=cap");
    assert!(items(&r, "history").is_empty());

    // a theme that does not ask for it hears nothing, and no file is made for it
    let r = start("[notices]", 1);
    *r.live.rows.borrow_mut() = games(3);
    r.live.unlocks_check();
    r.live.unlocks_news();
    assert!(items(&r, "history").is_empty());
}

#[test]
fn an_award_has_the_sound_of_the_theme_for_it() {
    let r = rig_with(true, LIST);
    assert_eq!(r.live.notice_slot(nt::AWARD), Some("toast"));
    assert_eq!(r.live.notice_slot(nt::DOWNLOAD), Some("toast"));
    assert_eq!(r.live.notice_slot(nt::CAPTURE), None, "it has its own");
    assert_eq!(r.live.notice_slot("music"), None);
    assert_eq!(
        r.live.notice_slot("error"),
        Some("toast"),
        "a theme without one"
    );
    let own = "[[slot]]\nid = \"error\"\nkind = \"sound\"\nlabel = \"Went wrong\"\nfallback = \"assets/accept.wav\"\n";
    let r = rig_with(true, &format!("{own}{LIST}"));
    assert_eq!(r.live.notice_slot("error"), Some("error"));
    let nxe = rig(false);
    assert!(nxe.live.has_sound("error"));
    assert_eq!(nxe.live.notice_slot("error"), None, "NXE's are silent");
    let own = "[[slot]]\nid = \"award\"\nkind = \"sound\"\nlabel = \"Earned\"\nfallback = \"assets/accept.wav\"\n";
    let r = rig_with(true, &format!("{own}{LIST}"));
    assert_eq!(r.live.notice_slot(nt::AWARD), Some("award"));
}

/// A controller says how full its battery is: a theme draws its sign, whatever the words are.
#[test]
fn a_controller_comes_with_its_battery() {
    let r = rig_with(true, LIST);
    let of = |battery| Said {
        text: "Pad A connected".into(),
        warn: false,
        battery,
    };
    let sign = || {
        let t = items(&r, "items").pop().unwrap();
        (num(&field(&t, "battery-bars")), field(&t, "charging"))
    };
    let charges = Battery {
        percent: None,
        level: None,
        charging: true,
    };
    for (battery, bars, plug) in [
        (Some(Battery::at(50)), 2.0, false),
        (Some(charges), -1.0, true),
        (None, -1.0, false),
    ] {
        r.live.notices.until.set(None);
        r.live.pad_said(of(battery));
        assert_eq!(sign(), (bars, b(plug)));
    }
    r.live.toast("Saved");
    assert_eq!(sign(), (-1.0, b(false)));
}

/// 1.57: `seconds` and `sound` of `[notices]`, for what stands over a game.
#[test]
fn a_theme_says_how_long_a_notice_over_a_game_stands_and_that_it_sounds() {
    let heard = |r: &Rig| r.live.heard.borrow_mut().take().map(|(s, _)| s);
    // as before: NXE, and a theme with a list and no such key
    for r in [rig(false), rig_with(true, LIST)] {
        assert_eq!(r.live.over_ms(3000), 3000);
        // a console that may be heard: a test one is silent
        r.live.quiet.set(false);
        heard(&r);
        r.live.over_sound(nt::CAPTURE);
        assert_eq!(heard(&r), None);
    }
    let own = "[[slot]]\nid = \"toast\"\nkind = \"sound\"\nlabel = \"Notice\"\nfallback = \"assets/accept.wav\"\n";
    let r = rig_with(
        true,
        &format!("{own}[notices]\nover_games = true\nseconds = 7\nsound = true"),
    );
    assert_eq!(r.live.over_ms(3000), 7000);
    r.live.quiet.set(false);
    heard(&r);
    r.live.over_sound("info");
    assert_eq!(heard(&r).as_deref(), Some("toast"));
    // a capture has its own, heard when it is taken
    r.live.over_sound(nt::CAPTURE);
    assert_eq!(heard(&r), None);
    r.live.over_sound("warn");
    assert!(heard(&r).is_some());
    // music tells of itself
    r.live.over_sound("music");
    assert_eq!(heard(&r), None);
    // do not disturb takes the sound
    r.live.notices_ask(Ask::Quiet(true));
    r.live.over_sound("info");
    assert_eq!(heard(&r), None);
}
