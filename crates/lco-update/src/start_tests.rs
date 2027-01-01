use super::*;
use crate::place::PROGRAM;
use crate::state::{Failed, Say, Why};
use crate::testing::{Files, Pc, files, program, put, v};

fn old() -> Files {
    files("0.1.0", &[])
}

fn new() -> Files {
    files("0.2.0", &[])
}

/// 0.2.0 went in over 0.1.0 and its first start has begun.
fn updated() -> Pc {
    let pc = Pc::with(&old());
    pc.ready("0.2.0", &new());
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.version(), "0.2.0");
    pc
}

fn edit(pc: &Pc, f: impl FnOnce(&mut crate::state::State)) {
    let mut s = Store::open(&pc.p);
    f(&mut s.state);
    assert!(s.save_now());
}

#[test]
fn a_start_with_nothing_to_do_writes_nothing() {
    let pc = Pc::with(&old());
    assert_eq!(pc.starts(), 1);
    assert!(!pc.p.updates().exists());
    // also with a look that was made
    edit(&pc, |s| {
        s.installed = Manifest::read(&pc.p).id();
        s.looked = 5
    });
    let f = pc.p.updates().join("state.json");
    let time = std::fs::metadata(&f).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(pc.starts(), 1);
    assert_eq!(std::fs::metadata(&f).unwrap().modified().unwrap(), time);
}

#[test]
fn a_version_that_runs_stays() {
    let pc = updated();
    let mut s = Store::open(&pc.p);
    assert_eq!(
        s.state.trial_passed(),
        Some(Say::Updated {
            version: "0.2.0".into(),
            changed: 0
        })
    );
    assert_eq!(s.state.trial_passed(), None, "said once");
    s.save();
    for _ in 0..3 {
        assert_eq!(pc.starts(), 1);
    }
    assert_eq!(pc.version(), "0.2.0");
    assert_eq!(pc.state().previous.unwrap().version, v("0.1.0"));
}

#[test]
fn one_that_ends_without_a_word_goes_out_at_the_next_start() {
    let pc = updated();
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.installed(), old());
    assert!(pc.manifest_is(&old()));
    let s = pc.state();
    assert_eq!(s.trial, None, "a way back is never on trial");
    assert_eq!(s.previous.unwrap().version, v("0.2.0"), "one can return");
    assert_eq!(
        s.failed,
        Some(Failed {
            version: v("0.2.0"),
            why: Why::Start
        })
    );
    assert_eq!(s.quiet, Some(v("0.2.0")));
    assert_eq!(
        s.say,
        Some(Say::Undone {
            version: "0.2.0".into(),
            back: "0.1.0".into()
        })
    );
    // and then it stays
    for _ in 0..3 {
        assert_eq!(pc.starts(), 1);
    }
    assert_eq!(pc.version(), "0.1.0");
}

#[test]
fn a_start_that_was_only_closed_early_does_not_count() {
    let pc = updated();
    for _ in 0..3 {
        edit(&pc, |s| s.trial_open());
        assert_eq!(pc.starts(), 1);
        assert_eq!(pc.version(), "0.2.0");
        assert_eq!(pc.state().trial.unwrap().starts, 1);
    }
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.version(), "0.1.0");
}

#[test]
fn when_the_pc_went_down_with_it_there_is_one_more_try() {
    let pc = updated();
    let reboot = |pc: &Pc| edit(pc, |s| s.trial.as_mut().unwrap().boot = "another".into());
    reboot(&pc);
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.version(), "0.2.0");
    assert_eq!(pc.state().trial.unwrap().starts, 2);
    reboot(&pc);
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.version(), "0.1.0");
}

#[test]
fn closed_early_after_the_pc_went_down_it_still_has_its_trial() {
    let pc = updated();
    edit(&pc, |s| s.trial.as_mut().unwrap().boot = "another".into());
    assert_eq!(pc.starts(), 1);
    // the second start was closed before it could show anything: nothing was wrong with it
    edit(&pc, |s| s.trial_open());
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.version(), "0.2.0");
    assert_eq!(pc.state().trial.unwrap().starts, 1);
}

#[test]
fn a_database_that_could_not_go_back_is_tried_again() {
    let pc = updated();
    let db = pc.p.data.join("lutris-console/state.db");
    std::fs::write(&db, "nothing SQLite can read").unwrap();
    // it did not start: the version before comes back
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.version(), "0.1.0");
    assert!(pc.state().stepped);
    assert_eq!(pc.starts(), 1);
    assert!(pc.state().stepped);
    std::fs::write(&db, "").unwrap();
    assert_eq!(pc.starts(), 1);
    assert!(!pc.state().stepped);
}

#[test]
fn the_safe_screen_neither_counts_nor_puts_anything_new_in() {
    let me = |version: &'static str, safe| (v(version), safe);
    let run = |pc: &Pc, (version, safe): (Version, bool)| {
        start(
            &pc.p,
            &Me {
                version: &version,
                db: 5,
                file: &pc.p.program(),
                safe,
                again: false,
            },
        )
    };
    // the buttons for the safe screen were held in the first seconds
    let pc = updated();
    edit(&pc, |s| s.trial_open());
    assert_eq!(run(&pc, me("0.2.0", true)), Go::On);
    assert_eq!(pc.state().trial.unwrap().starts, 0);
    assert_eq!(run(&pc, me("0.2.0", false)), Go::On);
    assert_eq!(pc.state().trial.unwrap().starts, 1);
    // the window of the new version could not be shown: instead of the safe screen the version before comes back
    assert_eq!(run(&pc, me("0.2.0", true)), Go::Again);
    assert_eq!(pc.version(), "0.1.0");

    let pc = Pc::with(&old());
    pc.ready("0.2.0", &new());
    assert_eq!(run(&pc, me("0.1.0", true)), Go::On);
    assert_eq!(pc.version(), "0.1.0");
    assert_eq!(run(&pc, me("0.1.0", false)), Go::Again);
}

#[test]
fn back_and_forth_by_hand() {
    let pc = updated();
    edit(&pc, |s| {
        s.trial_passed();
        s.next = s.previous.clone().map(Next::back);
    });
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.installed(), old());
    let s = pc.state();
    assert_eq!(
        s.say,
        Some(Say::Back {
            version: "0.1.0".into()
        })
    );
    assert_eq!(s.quiet, Some(v("0.2.0")), "it does not ask again");
    assert_eq!((s.about, s.failed), (None, None));
    // the newer one is on trial again, as any that goes in
    edit(&pc, |s| s.next = s.previous.clone().map(Next::update));
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.installed(), new());
    let s = pc.state();
    assert_eq!(s.trial.unwrap().starts, 1);
    assert_eq!(s.about.unwrap().notes, "New in 0.2.0");
    let kept = std::fs::read_dir(pc.p.sets()).unwrap().count();
    assert_eq!(kept, 2, "both versions, each once");
}

#[test]
fn another_build_put_in_by_hand_ends_all_plans() {
    let hand = files("0.1.0", &[("share/lutris-console/helper/more.py", "x")]);
    // one waits
    let pc = Pc::with(&old());
    pc.ready("0.2.0", &new());
    pc.install(&hand);
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.installed(), hand);
    let s = pc.state();
    assert_eq!((s.next, s.previous, s.trial), (None, None, None));
    assert!(s.found.is_some(), "what the last look saw is still true");
    // one is on trial: no way back over the new build
    let pc = updated();
    pc.install(&hand);
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.installed(), hand);
    assert_eq!(pc.state().previous, None);
}

#[test]
fn a_file_the_user_changed_is_kept() {
    let rel = "share/lutris-console/shipped-nxe/nxe/theme.toml";
    let pc = Pc::with(&old());
    put(&pc.p.target(rel).unwrap(), "my colours", rel);
    pc.ready("0.2.0", &new());
    pc.starts();
    assert_eq!(pc.installed(), new());
    let kept = pc.p.updates().join("changed/0.1.0").join(rel);
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "my colours");
    assert_eq!(
        Store::open(&pc.p).state.trial_passed(),
        Some(Say::Updated {
            version: "0.2.0".into(),
            changed: 1
        })
    );
    // the way back brings it back, and the manifest knows that it was changed
    pc.starts();
    let mut mine = old();
    mine.insert(rel.into(), "my colours".into());
    assert_eq!(pc.installed(), mine);
    assert!(pc.manifest_is(&old()));
}

#[test]
fn a_link_into_somebodys_sources_is_not_written_through() {
    let pc = Pc::with(&old());
    pc.ready("0.2.0", &new());
    let shipped = pc.p.data.join("lutris-console/shipped-nxe");
    let sources = pc.dir.path().join("sources");
    std::fs::rename(&shipped, &sources).unwrap();
    std::os::unix::fs::symlink(&sources, &shipped).unwrap();
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.version(), "0.1.0");
    assert!(shipped.is_symlink());
    assert_eq!(
        std::fs::read_to_string(sources.join("nxe/theme.toml")).unwrap(),
        "the same in all versions"
    );
    assert_eq!(
        pc.state().say,
        Some(Say::NotIn {
            version: "0.2.0".into()
        })
    );
}

#[test]
fn what_waits_is_checked_again_before_it_goes_in() {
    // damaged on the disk since (a power cut)
    let pc = Pc::with(&old());
    let set = pc.ready("0.2.0", &new());
    let at = pc.p.sets().join(&set.id).join("tree");
    std::fs::write(at.join("bin/lco-theme"), "").unwrap();
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.installed(), old());
    assert_eq!(pc.state().next, None);
    // its program does not run any more (the system changed); its sums are the right ones
    let pc = Pc::with(&old());
    let mut broken = new();
    broken.insert(PROGRAM.into(), "#!/bin/sh\nexit 1\n".into());
    let id = {
        let set = pc.ready("0.2.0", &new());
        let list = Set::open(&pc.p.sets(), &set.id).unwrap().list;
        let mut list = crate::set::List { ..list };
        let e = list.files.get_mut(PROGRAM).unwrap();
        e.sha256 = crate::sums::of(broken[PROGRAM].as_bytes());
        e.size = broken[PROGRAM].len() as u64;
        let (from, to) = (pc.p.sets().join(&set.id), pc.p.sets().join(list.id()));
        std::fs::rename(from, &to).unwrap();
        put(&to.join("tree").join(PROGRAM), &broken[PROGRAM], PROGRAM);
        std::fs::write(to.join("release.json"), serde_json::to_vec(&list).unwrap()).unwrap();
        list.id()
    };
    edit(&pc, |s| s.next.as_mut().unwrap().set.id = id);
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.installed(), old());
    assert_eq!(pc.state().failed.unwrap().why, Why::Files);
}

#[test]
fn a_swap_that_ends_the_program_is_not_begun_for_ever() {
    let pc = Pc::with(&old());
    pc.ready("0.2.0", &new());
    edit(&pc, |s| s.next.as_mut().unwrap().tries = TRIES);
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.version(), "0.1.0");
    let s = pc.state();
    assert_eq!(s.next, None);
    assert_eq!(s.failed.unwrap().why, Why::Files);
}

#[test]
fn nothing_goes_in_when_the_running_program_is_not_the_installed_one() {
    let pc = Pc::with(&old());
    pc.ready("0.2.0", &new());
    let other = pc.dir.path().join("build/lutris-console");
    put(&other, &program("0.1.0"), PROGRAM);
    let me = Me {
        version: &v("0.1.0"),
        db: 5,
        file: &other,
        safe: false,
        again: false,
    };
    assert_eq!(start(&pc.p, &me), Go::On);
    assert_eq!(pc.version(), "0.1.0");
    assert!(pc.state().next.is_some(), "it waits for the right one");
}

#[test]
fn a_way_back_without_the_version_before_goes_on_with_what_is_there() {
    let pc = updated();
    std::fs::remove_dir_all(pc.p.sets()).unwrap();
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.version(), "0.2.0");
    let s = pc.state();
    assert_eq!((s.trial, s.next), (None, None));
    assert_eq!(pc.starts(), 1);
}

#[test]
fn the_version_before_can_be_put_back_from_a_terminal() {
    let pc = updated();
    assert_eq!(undo(&pc.p), Ok(v("0.1.0")));
    assert_eq!(pc.installed(), old());
    assert_eq!(pc.starts(), 1);
    assert_eq!(
        undo(&pc.p).unwrap_err(),
        "the installed version did not come with an update"
    );
    let pc = Pc::with(&old());
    assert_eq!(
        undo(&pc.p).unwrap_err(),
        "there is no version before this one"
    );
}

/// 0.3.0 did not start and went out again. The version that is kept then is that one: no way back leads to it.
#[test]
fn the_way_back_never_puts_the_newer_version_in() {
    let pc = updated();
    edit(&pc, |s| drop(s.trial_passed()));
    pc.ready("0.3.0", &files("0.3.0", &[]));
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.version(), "0.2.0");
    let s = pc.state();
    assert_eq!(s.about.as_ref().unwrap().version, v("0.2.0"));
    assert_eq!(s.previous.as_ref().unwrap().version, v("0.3.0"));
    assert_eq!(
        undo(&pc.p).unwrap_err(),
        "there is no version before this one"
    );
    assert_eq!(pc.version(), "0.2.0");
    assert_eq!(pc.state(), s);
}

#[test]
fn a_way_back_does_not_bring_an_answered_question_again() {
    let pc = updated();
    edit(&pc, |s| {
        s.trial_passed();
        // 0.3.0 came out, and the answer was "Later"
        s.quiet = Some(v("0.3.0"));
        s.next = s.previous.clone().map(Next::back);
    });
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.version(), "0.1.0");
    assert_eq!(pc.state().quiet, Some(v("0.3.0")));
}

#[test]
fn a_state_nobody_can_read_is_an_empty_one() {
    let pc = updated();
    std::fs::write(pc.p.updates().join("state.json"), "{").unwrap();
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.version(), "0.2.0");
    std::fs::write(pc.p.updates().join("state.json"), r#"{"format":9}"#).unwrap();
    assert_eq!(pc.starts(), 1);
}

#[test]
fn an_appimage_renews_the_program_steam_starts_games_through() {
    let pc = Pc::of_an_image();
    let bin = pc.dir.path().join("mount/usr/bin");
    put(&bin.join("lco-steam-env"), "new", "bin/lco-steam-env");
    let at = pc.p.bin.join("lco-steam-env");
    let mark = pc.p.data.join("lutris-console/steam-env-from-appimage");
    let now = || std::fs::read_to_string(&at).ok();
    renew_steam_env(&pc.p, &bin);
    assert_eq!(now(), None, "nobody asked for one");
    put(&at, "old", "bin/lco-steam-env");
    renew_steam_env(&pc.p, &bin);
    assert_eq!(now().as_deref(), Some("old"), "it is not the AppImage's");
    std::fs::write(&mark, "").unwrap();
    // it is of a home install by now
    let line = format!("{}  {}\n", "0".repeat(64), at.display());
    std::fs::write(pc.p.manifest(), line).unwrap();
    renew_steam_env(&pc.p, &bin);
    assert_eq!(now().as_deref(), Some("old"));
    std::fs::remove_file(pc.p.manifest()).unwrap();
    // a home copy has its own way to do it
    let home = Places {
        image: None,
        ..pc.p.clone()
    };
    renew_steam_env(&home, &bin);
    assert_eq!(now().as_deref(), Some("old"));
    renew_steam_env(&pc.p, &bin);
    assert_eq!(now().as_deref(), Some("new"));
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let m = std::fs::metadata(&at).unwrap();
    assert_eq!(m.permissions().mode() & 0o777, 0o755);
    // and then it is left as it is
    renew_steam_env(&pc.p, &bin);
    assert_eq!(std::fs::metadata(&at).unwrap().ino(), m.ino());
    assert_eq!(std::fs::read_dir(&pc.p.bin).unwrap().count(), 1);
    // the add-on goes, and comes again as an extension
    drop_steam_env(&pc.p);
    assert!(now().is_none() && !mark.exists());
    add_steam_env(&home, &bin);
    assert_eq!(now(), None, "a home install brings its own");
    add_steam_env(&pc.p, &bin);
    assert_eq!(now().as_deref(), Some("new"));
    drop_steam_env(&pc.p);
    put(&at, "theirs", "bin/lco-steam-env");
    add_steam_env(&pc.p, &bin);
    drop_steam_env(&pc.p);
    assert_eq!(now().as_deref(), Some("theirs"));
}
