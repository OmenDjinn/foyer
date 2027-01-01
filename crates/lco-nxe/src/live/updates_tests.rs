//! The page of Foyer itself in Settings › Updates, on a golden theme. What downloads and exchanges files is tried in `lco-update`; here it is what the
//! theme gets, and what a press does.

use super::*;
use crate::live::captures::tests::{Rig, rig_on};
use crate::live::forms::items_of;

fn rig() -> Rig {
    let r = rig_on("_golden-api134");
    r.live.go("settings", "updates-foyer", "");
    r
}

/// The page's rows as the theme has them: id, label, can be pressed.
fn rows_of(l: &Live) -> Vec<(String, String, bool)> {
    items_of(&field(&l.get("Forms", "current"), "rows"))
        .iter()
        .map(|r| {
            (
                text(&field(r, "id")),
                text(&field(r, "label")),
                field(r, "enabled") == b(true),
            )
        })
        .collect()
}

fn dialog(l: &Live, k: &str) -> Value {
    field(&l.get("Dialog", "spec"), k)
}

fn open(l: &Live) -> bool {
    l.layers.borrow().iter().any(|x| x.0 == "dialog")
}

#[test]
fn the_page_has_its_buttons_and_the_switch() {
    let r = rig();
    let l = &r.live;
    let ids = |l: &Live| -> Vec<String> { rows_of(l).into_iter().map(|r| r.0).collect() };
    assert_eq!(ids(l), [words::LOOK, "updates-auto"]);
    l.step_updates("fetching");
    assert_eq!(
        ids(l),
        [words::NOW, words::STOP, words::NEWS, "updates-auto"]
    );
    // what only tells how far it is can be read like the others, and a press of it does nothing
    assert!(rows_of(l).iter().all(|r| r.2));
    l.form_activate(words::NOW);
    assert_eq!(rows_of(l)[0].0, words::NOW);
    l.step_updates("ready");
    assert_eq!(rows_of(l)[0].1, "Restart now");
    // what the page tells
    let facts: Vec<String> = items_of(&l.get("Forms", "facts"))
        .iter()
        .map(|f| text(&field(f, "label")))
        .collect();
    assert_eq!(facts, ["This version", "Newest", "Last check"]);
    assert!(text(&l.get("Forms", "facts-foot")).contains("never touched"));
}

#[test]
fn the_switch_is_kept_in_the_settings() {
    let r = rig();
    let l = &r.live;
    assert!(l.shared.share_config().update_look);
    l.form_set("updates-auto", "false");
    assert!(!l.shared.share_config().update_look);
    let on = items_of(&field(&l.get("Forms", "current"), "rows"))
        .iter()
        .find(|r| text(&field(r, "id")) == "updates-auto")
        .map(|r| field(r, "flag"));
    assert_eq!(on, Some(b(false)));
}

#[test]
fn a_stopped_download_is_offered_again() {
    let r = rig();
    let l = &r.live;
    l.step_updates("fetching");
    let run = l.updates.run.get();
    l.form_activate(words::STOP);
    assert_eq!(rows_of(l)[0].1, "Update to 0.2.0");
    assert!(!l.updates.store.borrow().state.wanted);
    // what the thread still sends does not count
    l.updates_step(run, Step::Fetching(5));
    l.updates_got(run, Version::new(0, 2, 0), Err(Trouble::Cut));
    assert_eq!(rows_of(l)[0].1, "Update to 0.2.0");
    assert_eq!(l.updates.busy.get(), Busy::No);
}

#[test]
fn a_download_that_failed_goes_on_by_itself_only_when_that_can_help() {
    let r = rig();
    let l = &r.live;
    let v = Version::new(0, 2, 0);
    let ends = |why: Trouble| {
        l.step_updates("fetching");
        l.updates.rests.set(None);
        l.updates.note.take();
        l.updates_got(l.updates.run.get(), v.clone(), Err(why));
        let s = l.updates.store.borrow().state.clone();
        (
            s.wanted,
            l.updates.rests.get().is_some(),
            l.updates.note.borrow().is_some(),
            s.failed.map(|f| f.why),
        )
    };
    assert_eq!(ends(Trouble::Cut), (true, true, false, None));
    assert_eq!(rows_of(l)[0].1, "Try again");
    assert_eq!(ends(Trouble::Status(503)), (true, true, false, None));
    assert_eq!(ends(Trouble::Room(5)), (false, false, true, None));
    assert_eq!(
        ends(Trouble::Unfit("x".into())),
        (false, false, true, Some(Why::Unfit))
    );
    // a game: no word about it
    assert_eq!(ends(Trouble::Stopped), (true, false, false, None));
    // the next try reads the list of versions first when that may be out of date
    for (why, first) in [
        (Trouble::Gone, true),
        (Trouble::Broken("x".into()), true),
        (Trouble::Room(5), false),
        (Trouble::Cut, false),
    ] {
        ends(why);
        l.updates.asked.set(false);
        l.form_activate(words::GET);
        assert_eq!(l.updates.asked.get(), first);
        assert!(l.updates.store.borrow().state.wanted);
        assert!(l.updates.rests.get().is_none() && l.updates.wrong.borrow().is_none());
    }
}

#[test]
fn a_download_is_not_put_over_a_build_that_was_installed_meanwhile() {
    let r = rig();
    let l = &r.live;
    let set = Named {
        id: String::new(),
        version: Version::new(0, 2, 0),
        db: 5,
        time: 0,
    };
    let places = l.updates.store.borrow().places.clone();
    let installed = lco_update::swap::Manifest::read(&places).id();
    for (was, planned) in [(installed.as_str(), true), ("another one", false)] {
        l.step_updates("fetching");
        l.updates.note.take();
        l.updates.store.borrow_mut().state.installed = was.into();
        l.updates_got(l.updates.run.get(), set.version.clone(), Ok(set.clone()));
        let s = l.updates.store.borrow().state.clone();
        assert_eq!((s.next.is_some(), s.wanted), (planned, false), "{was}");
        assert_eq!(l.updates.note.borrow().is_some(), planned);
        assert_eq!(s.installed, installed);
    }
}

#[test]
fn a_look_keeps_what_was_found_when_it_fails() {
    let r = rig();
    let l = &r.live;
    let u = &l.updates;
    u.busy.set(Busy::Looking);
    l.updates_looked(u.run.get(), Ok(words::sample()));
    assert_eq!(rows_of(l)[0].1, "Update to 0.2.0");
    u.busy.set(Busy::Looking);
    l.updates_looked(u.run.get(), Err(Trouble::Offline));
    assert_eq!(rows_of(l)[0].1, "Update to 0.2.0");
    assert!(u.wrong.borrow().is_some());
    u.busy.set(Busy::Looking);
    l.updates_looked(u.run.get(), Err(Trouble::Nothing));
    assert_eq!(rows_of(l)[0].1, "Check for updates");
    assert!(u.wrong.borrow().is_none(), "that is an answer, no fault");
}

#[test]
fn at_another_address_the_page_begins_anew() {
    let r = rig();
    let l = &r.live;
    let facts = |l: &Live| -> Vec<(String, String)> {
        items_of(&l.get("Forms", "facts"))
            .iter()
            .map(|f| (text(&field(f, "label")), text(&field(f, "value"))))
            .collect()
    };
    l.step_updates("fetching");
    let run = l.updates.run.get();
    let other = |c: &mut lco_core::config::Config| c.update_from = " /srv/made/here/foyer ".into();
    assert!(l.shared.share_edit(other));
    l.updates_show();
    assert_eq!(rows_of(l)[0].1, "Check for updates");
    let f = facts(l);
    assert_eq!(f[1], ("Last check".into(), "not yet".into()));
    assert_eq!(f[2], ("Comes from".into(), "…/here/foyer".into()));
    // what is still fetched from the old one does not count
    l.updates_got(run, Version::new(0, 2, 0), Err(Trouble::Cut));
    assert!(l.updates.wrong.borrow().is_none());
    // the same address again changes nothing
    l.updates.busy.set(Busy::Looking);
    l.updates_looked(l.updates.run.get(), Ok(words::sample()));
    assert_eq!(rows_of(l)[0].1, "Update to 0.2.0");
}

#[test]
fn a_new_version_is_asked_about_once() {
    let r = rig();
    let l = &r.live;
    l.step_updates("ask");
    assert!(open(l));
    assert_eq!(text(&dialog(l, "id")), ASK);
    assert_eq!(text(&dialog(l, "title")), "Update Foyer?");
    // "Later" is where the bar starts and what B answers, and no button is a dangerous one
    assert_eq!(num(&dialog(l, "default-index")), 1.0);
    assert_eq!(num(&dialog(l, "cancel-index")), 1.0);
    assert_eq!(num(&dialog(l, "danger-index")), -1.0);
    l.answered(1);
    assert!(!open(l));
    assert!(!l.updates.store.borrow().state.wanted);
    l.updates_ask();
    assert!(!open(l), "it was asked");
    // the page goes on offering it
    assert_eq!(rows_of(l)[0].1, "Update to 0.2.0");
}

#[test]
fn update_now_fetches_it() {
    let r = rig();
    let l = &r.live;
    l.step_updates("ask");
    l.answered(0);
    assert!(!open(l));
    assert!(l.updates.store.borrow().state.wanted);
    assert_eq!(rows_of(l)[0].1, "Starting the download...");
    let toast = items_of(&l.get("Toasts", "items"));
    assert_eq!(text(&field(&toast[0], "text")), "Downloading Foyer 0.2.0");
}

#[test]
fn the_notes_open_in_a_dialog_of_their_own() {
    let r = rig();
    let l = &r.live;
    l.step_updates("offer");
    l.form_activate(words::NEWS);
    assert!(open(l));
    assert_eq!(text(&dialog(l, "kind")), "info");
    assert_eq!(text(&dialog(l, "title")), "New in 0.2.0");
    assert_eq!(text(&dialog(l, "body")), words::sample().notes);
    assert_eq!(items_of(&dialog(l, "buttons")).len(), 1);
    l.answered(0);
    assert!(!open(l));
}

#[test]
fn going_back_asks_first_and_is_not_kept_for_later() {
    let r = rig();
    let l = &r.live;
    l.step_updates("back");
    l.form_activate(words::BACK);
    assert!(open(l));
    assert_eq!(text(&dialog(l, "title")), "Go back to 0.0.9?");
    assert_eq!(num(&dialog(l, "default-index")), 1.0);
    l.answered(1);
    assert_eq!(l.updates.store.borrow().state.next, None);
    // it was chosen, but the console cannot start again now
    let kept = l.updates.store.borrow().state.previous.clone().unwrap();
    for next in [Next::back(kept.clone()), Next::update(kept.clone())] {
        l.updates.store.borrow_mut().state.next = Some(next);
        l.updates_stays("Close the game first.");
        assert_eq!(l.updates.store.borrow().state.next, None);
    }
    // an update that is ready does stay
    let other = Named {
        version: Version::new(0, 2, 0),
        ..kept
    };
    l.updates.store.borrow_mut().state.next = Some(Next::update(other));
    l.updates_stays("Close the game first.");
    assert!(l.updates.store.borrow().state.next.is_some());
    assert!(!l.update_restarts());
}

#[test]
fn the_older_version_goes_back_in_and_the_newer_one_is_on_trial() {
    let r = rig();
    let l = &r.live;
    for (version, back) in [((0, 0, 9), true), ((0, 2, 0), false)] {
        let version = Version::new(version.0, version.1, version.2);
        // `bind` forgets the plans of another installation
        let places = l.updates.store.borrow().places.clone();
        let installed = lco_update::swap::Manifest::read(&places).id();
        l.updates.store.borrow_mut().state = State {
            installed,
            previous: Some(Named {
                id: String::new(),
                version: version.clone(),
                db: 5,
                time: 0,
            }),
            ..State::default()
        };
        l.updates_back_yes();
        let s = l.updates.store.borrow();
        let next = s.state.next.as_ref().unwrap();
        assert_eq!((&next.set.version, next.back), (&version, back));
    }
}

#[test]
fn a_new_version_has_proved_itself_once_the_window_has_drawn() {
    use lco_update::state::{Say, Trial};
    let r = rig();
    let l = &r.live;
    let trial = || {
        Some(Trial {
            version: Version::new(0, 2, 0),
            starts: 1,
            boot: String::new(),
            changed: 0,
        })
    };
    let state = |f: &dyn Fn(&State) -> bool| f(&l.updates.store.borrow().state);
    // closed before that: the start does not count
    l.updates.store.borrow_mut().state.trial = trial();
    l.update_left();
    assert!(state(&|s| s.trial.as_ref().unwrap().starts == 0));
    l.update_runs();
    assert!(state(&|s| s.trial.is_none()
        && matches!(&s.say, Some(Say::Updated { version, .. }) if version == "0.2.0")));
    // the next close has nothing to take back
    l.update_left();
    assert!(state(&|s| s.trial.is_none()));
}

/// The page of an AppImage keeps what it learned, asks about a new version, and sees what lies in its place.
#[test]
fn an_appimage_that_can_be_replaced_remembers_and_asks() {
    use lco_update::index::{HOME, IMAGE};
    use lco_update::place::Image;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let (file, moved) = (d.path().join("F x.AppImage"), d.path().join("G"));
    let old = std::fs::File::create(&file).unwrap();
    old.set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000))
        .unwrap();
    let runs = PathBuf::from(format!("/proc/self/fd/{}", old.as_raw_fd()));
    let image = Some(Image {
        file: file.clone(),
        unpacked: false,
    });
    let places = Places {
        image,
        ..Places::new(d.path(), &d.path().join("data"))
    };
    let of = |kind, trial| Updates::of(Some(places.clone()), kind, runs.clone(), "0.1.0", trial);
    let mut found = words::sample();
    found.files.insert(IMAGE.into(), found.files[HOME].clone());
    for (kind, trial, can) in [
        (Kind::Other, false, false),
        (Kind::Image, true, false),
        (Kind::Image, false, true),
    ] {
        let u = of(kind, trial);
        u.store.borrow_mut().state.found = Some(found.clone());
        assert_eq!(u.offer().is_some(), kind.updates());
        assert!(u.store.borrow_mut().save_now());
        assert_eq!(places.updates().join("state.json").exists(), can);
    }
    let u = of(Kind::Image, false);
    assert_eq!(u.store.borrow().state.found, Some(found));
    let place = |k, trial| of(k, trial).place(trial);
    assert_eq!(place(Kind::Image, false), Place::Itself);
    std::fs::rename(&file, &moved).unwrap();
    assert_eq!(place(Kind::Image, false), Place::Moved);
    std::fs::remove_file(&moved).unwrap();
    assert_eq!(place(Kind::Image, false), Place::Gone);
    // another one from a browser, then allowed to start
    std::fs::write(&file, b"\x7fELF\x02\x01\x01\x00AI\x02").unwrap();
    assert_eq!(place(Kind::Image, false), Place::Gone);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(place(Kind::Image, false), Place::Another);
    for (kind, trial) in [(Kind::Other, false), (Kind::Image, true)] {
        assert_eq!(place(kind, trial), Place::Itself);
    }
}
