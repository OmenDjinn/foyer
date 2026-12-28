//! The same for an AppImage: one file, exchanged in its place, whose program is inside of it.

use super::tests::{What, with};
use super::*;
use crate::state::{Failed, Say, Store, Why};
use crate::testing::{Files, Pc, appimage, starts, v};

fn old() -> Files {
    appimage("0.1.0", 1)
}

fn new() -> Files {
    appimage("0.2.0", 2)
}

fn pc() -> Pc {
    Pc::of_an_image().having(&old())
}

/// 0.2.0 is fetched.
fn ready() -> Pc {
    let pc = pc();
    pc.ready("0.2.0", &new());
    pc
}

/// 0.2.0 went in, and it runs.
fn updated() -> Pc {
    let pc = ready();
    assert_eq!(pc.starts(), 2);
    passed(&pc);
    pc
}

fn passed(pc: &Pc) {
    let mut s = Store::open(&pc.p);
    s.state.trial_passed();
    assert!(s.save_now());
}

/// Exactly this version is there, and nothing else in its folder or in that of the user's data.
fn is(pc: &Pc, files: &Files) {
    assert_eq!(pc.installed(), *files);
    assert!(pc.manifest_is(files));
    assert!(!waits(&pc.p));
    assert_eq!(pc.state().installed, Manifest::read(&pc.p).id());
}

#[test]
fn the_new_version_takes_the_place_of_the_old_one_which_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let pc = ready();
    // all of the download is in the set, nothing lies about
    let left = std::fs::read_dir(pc.p.updates()).unwrap().flatten();
    let mut left: Vec<_> = left.map(|e| e.file_name()).collect();
    left.sort();
    assert_eq!(left, ["sets", "state.json"]);
    assert_eq!(pc.starts(), 2, "it starts once more");
    is(&pc, &new());
    let mode = std::fs::metadata(pc.p.program()).unwrap().permissions();
    assert_eq!(mode.mode() & 0o777, 0o755);
    let s = pc.state();
    let about = s.about.unwrap();
    assert_eq!((about.version, about.db), (v("0.2.0"), 5));
    assert_eq!(about.notes, "New in 0.2.0");
    assert_eq!(s.trial.unwrap().starts, 1);
    let kept = s.previous.unwrap();
    assert_eq!((kept.version, kept.db), (v("0.1.0"), 5));
    let set = Set::open(&pc.p.sets(), &kept.id).unwrap();
    assert_eq!(set.check(), Ok(()));
    assert_eq!(
        std::fs::read_to_string(set.program()).unwrap(),
        old()[PROGRAM]
    );
    assert!(
        !pc.p.updates().join("changed").exists(),
        "nobody edits an AppImage"
    );
    // a home install on the same PC does not see any of it
    assert!(!Places::new(pc.dir.path(), &pc.p.data).updates().exists());
}

#[test]
fn stopped_at_any_step_the_next_start_finishes_it() {
    for what in [What::Kill, What::FailOnce, What::Fail] {
        let (mut met, mut olds) = (0, 0);
        for at in 0.. {
            let pc = ready();
            if !with(at, what, || {
                pc.starts();
            }) {
                break;
            }
            met += 1;
            // there is one of the two to start, whatever happened
            let now = std::fs::read_to_string(pc.p.program()).unwrap();
            assert!([&old(), &new()].iter().any(|f| f[PROGRAM] == now));
            pc.starts();
            let s = pc.state();
            if pc.version() == "0.2.0" {
                is(&pc, &new());
                assert_eq!(s.previous.unwrap().version, v("0.1.0"));
            } else {
                olds += 1;
                is(&pc, &old());
                assert_eq!((s.next, s.trial), (None, None));
                assert_eq!(s.failed.unwrap().why, Why::Files);
            }
        }
        assert!(met >= 7, "{what:?}: {met} steps were tried");
        // what was only stopped goes on; what failed is put back
        assert_eq!(olds > 0, what != What::Kill, "{what:?}: {olds}");
    }
}

#[test]
fn a_version_that_does_not_start_goes_out_again_wherever_that_is_stopped() {
    let mut met = 0;
    for at in 0.. {
        let pc = ready();
        assert_eq!(pc.starts(), 2);
        // its first start did not end well
        let stopped = with(at, What::Kill, || {
            pc.starts();
        });
        pc.starts();
        is(&pc, &old());
        let s = pc.state();
        assert_eq!((s.trial, s.next), (None, None));
        assert_eq!(s.quiet, Some(v("0.2.0")));
        assert_eq!(
            s.failed,
            Some(Failed {
                version: v("0.2.0"),
                why: Why::Start
            })
        );
        assert_eq!(
            s.say,
            Some(Say::Undone {
                version: "0.2.0".into(),
                back: "0.1.0".into()
            })
        );
        if !stopped {
            break;
        }
        met += 1;
    }
    assert!(met >= 7, "{met} steps were tried");
}

#[test]
fn the_way_back_from_a_terminal() {
    let pc = updated();
    assert_eq!(crate::start::undo(&pc.p), Ok(v("0.1.0")));
    is(&pc, &old());
    assert_eq!(pc.starts(), 1);
    assert!(
        crate::start::undo(&pc.p).is_err(),
        "there is none before it"
    );
    // also over an exchange that was stopped
    for at in 0.. {
        let pc = ready();
        if !with(at, What::Kill, || {
            pc.starts();
        }) {
            break;
        }
        let r = crate::start::undo(&pc.p);
        assert_eq!(pc.version(), "0.1.0", "step {at}: {r:?}");
        assert_eq!(pc.installed(), old());
        // one that had not gone in yet still waits
        pc.starts();
        let now = if r.is_ok() { old() } else { new() };
        is(&pc, &now);
    }
}

#[test]
fn another_file_put_there_by_hand_ends_all_plans() {
    let hand = appimage("0.1.0", 9);
    let mut stopped = 0;
    for at in 0.. {
        let pc = ready();
        let met = with(at, What::Kill, || {
            pc.starts();
        });
        stopped += u32::from(waits(&pc.p));
        pc.install(&hand);
        assert_eq!(pc.starts(), 1, "step {at}");
        is(&pc, &hand);
        let s = pc.state();
        assert_eq!((s.next, s.previous, s.trial), (None, None, None));
        assert!(s.found.is_some(), "what the last look saw is still true");
        if !met {
            break;
        }
    }
    assert!(stopped > 3, "{stopped} times it was in the middle");
}

/// The user puts the file into another folder and gives it another name.
fn moved(pc: &mut Pc) {
    let was = pc.p.program();
    let file = pc.dir.path().join("elsewhere/F.AppImage");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::rename(was, &file).unwrap();
    pc.p.image.as_mut().unwrap().file = file;
}

#[test]
fn an_appimage_that_was_moved_is_still_the_same_one() {
    // what waits goes in
    let mut pc = ready();
    let was = pc.p.updates();
    moved(&mut pc);
    assert_eq!(pc.starts(), 2);
    is(&pc, &new());
    assert_eq!(pc.state().file, pc.p.program().to_str().unwrap());
    assert!(!was.exists(), "it took all of it along");
    // and the way back is still there, also when that is what it is started for
    let mut pc = updated();
    moved(&mut pc);
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.state().previous.unwrap().version, v("0.1.0"));
    let mut pc = updated();
    moved(&mut pc);
    assert_eq!(crate::start::undo(&pc.p), Ok(v("0.1.0")));
    is(&pc, &old());
}

#[test]
fn moved_while_it_runs_it_goes_on_with_its_plans() {
    let mut pc = updated();
    let mut running = Store::open(&pc.p);
    moved(&mut pc);
    let before = running.state.clone();
    assert!(running.bind());
    assert_eq!(running.state, before);
    // the page's "Go back"
    let set = running.state.previous.clone().unwrap();
    running.state.next = Some(crate::state::Next::back(set));
    assert!(running.save_now());
    running.prune();
    assert_eq!(pc.starts(), 2);
    is(&pc, &old());
}

#[test]
fn a_second_appimage_leaves_the_first_ones_memory_alone() {
    let trial = || {
        let pc = ready();
        assert_eq!(pc.starts(), 2);
        pc
    };
    let in_the_middle = || {
        let at = |at| {
            let pc = ready();
            let met = with(at, What::Kill, || {
                pc.starts();
            });
            assert!(met, "it never was");
            waits(&pc.p).then_some(pc)
        };
        (0..).find_map(at).unwrap()
    };
    for (n, first) in [ready as fn() -> Pc, updated, trial, in_the_middle]
        .iter()
        .enumerate()
    {
        let pc = first();
        let before = Pc::all_in(&pc.p.updates());
        // the old download, and a copy of the very file that is in
        for files in [old(), pc.installed()] {
            let second = pc.second(&files);
            assert_eq!(starts(&second), 1);
            let mut s = Store::open(&second);
            assert_eq!((&s.state.next, &s.state.trial), (&None, &None));
            assert_eq!((&s.state.previous, &s.state.about), (&None, &None));
            s.bind();
            s.save();
            assert_eq!(starts(&second), 1);
            s.prune();
            assert!(crate::start::undo(&second).is_err());
            assert_eq!(
                std::fs::read_to_string(second.program()).unwrap(),
                files[PROGRAM]
            );
        }
        assert_eq!(Pc::all_in(&pc.p.updates()), before, "{n}");
        pc.starts();
        // the trial that was open ends as if there had been no other file
        let now = if n == 2 { old() } else { new() };
        is(&pc, &now);
    }
}

/// It runs, and its page keeps something.
fn remembers(p: &Places) {
    assert_eq!(starts(p), 1);
    let mut s = Store::open(p);
    s.bind();
    assert!(s.save_now() && p.updates().exists());
}

/// The new download is put in the place of the one that was used so far.
#[test]
fn moved_over_another_appimage_it_keeps_its_own_memory() {
    for (undo, cut) in [(false, false), (true, false), (false, true)] {
        let mut pc = updated();
        let second = pc.second(&old());
        remembers(&second);
        if cut {
            // the start that did this was stopped while it cleared the folder
            std::fs::create_dir_all(second.sets()).unwrap();
            std::fs::remove_file(second.updates().join("state.json")).unwrap();
        }
        let was = pc.p.updates();
        std::fs::rename(pc.p.program(), second.program()).unwrap();
        pc.p = second;
        if undo {
            assert_eq!(crate::start::undo(&pc.p), Ok(v("0.1.0")));
            is(&pc, &old());
        } else {
            assert_eq!(pc.starts(), 1);
            is(&pc, &new());
            assert_eq!(pc.state().previous.unwrap().version, v("0.1.0"));
        }
        assert!(!was.exists());
    }
}

/// The time of this file, so many days ago.
fn dated(file: &Path, days: u32) {
    use std::time::{Duration, SystemTime};
    let f = std::fs::File::options().write(true).open(file).unwrap();
    let day = Duration::from_secs(24 * 3600);
    f.set_modified(SystemTime::now() - day * days).unwrap();
}

#[test]
fn what_was_kept_for_an_appimage_that_is_gone_goes_after_a_while() {
    let pc = updated();
    let second = pc.second(&old());
    let (file, away) = (pc.p.program(), pc.dir.path().join("away"));
    let (here, missed) = (pc.p.updates(), pc.p.updates().join("missed"));
    let kept = |why: &str, there: bool, misses: bool| {
        Store::open(&second).prune();
        assert_eq!((here.exists(), missed.exists()), (there, misses), "{why}");
    };
    // names that are not an updater's are never touched
    let theirs = second.data.join("lutris-console/updates-appimage/mine");
    std::fs::create_dir_all(&theirs).unwrap();
    dated(&here.join("state.json"), 400);
    kept("the file is there", true, false);
    // the drive it lies on is unplugged
    std::fs::rename(&file, &away).unwrap();
    kept("it was there a moment ago", true, true);
    dated(&missed, 29);
    kept("not for long", true, true);
    std::fs::rename(&away, &file).unwrap();
    kept("it is back", true, false);
    std::fs::rename(&file, &away).unwrap();
    kept("the days count anew", true, true);
    dated(&missed, 31);
    std::fs::rename(&away, &file).unwrap();
    pc.starts();
    assert!(!missed.exists(), "it runs");
    std::fs::rename(&file, &away).unwrap();
    kept("the days count anew", true, true);
    dated(&missed, 31);
    kept("it is long gone", false, false);
    assert!(theirs.exists());
    // one that was moved is found by its next start
    let mut pc = updated();
    let second = pc.second(&old());
    moved(&mut pc);
    Store::open(&second).prune();
    pc.starts();
    assert_eq!(pc.state().previous.unwrap().version, v("0.1.0"));
    assert!(!pc.p.updates().join("missed").exists());
}

/// A newer version may have written it, or the disk was full.
#[test]
fn a_memory_that_cannot_be_read_stays() {
    let pc = updated();
    let second = pc.second(&old());
    std::fs::remove_file(pc.p.program()).unwrap();
    let state = pc.p.updates().join("state.json");
    let text = std::fs::read_to_string(&state).unwrap();
    let newer = text.replace("\"format\": 1", "\"format\": 2");
    assert_ne!(newer, text);
    for t in [&newer, "", "no"] {
        std::fs::write(&state, t).unwrap();
        dated(&state, 400);
        std::fs::write(pc.p.updates().join("missed"), "").unwrap();
        dated(&pc.p.updates().join("missed"), 400);
        Store::open(&second).prune();
        assert_eq!(std::fs::read_to_string(&state).unwrap(), t);
    }
}

/// Its path cannot be kept as it is, so nobody can tell from it whether the file is there.
#[test]
fn an_appimage_whose_path_is_no_text_keeps_its_memory() {
    use std::os::unix::ffi::OsStrExt;
    let mut pc = updated();
    let name = std::ffi::OsStr::from_bytes(b"Foyer-\xe9.AppImage");
    let file = pc.dir.path().join(name);
    std::fs::rename(pc.p.program(), &file).unwrap();
    pc.p.image.as_mut().unwrap().file = file.clone();
    assert_eq!(pc.starts(), 1);
    assert_eq!(pc.state().previous.unwrap().version, v("0.1.0"));
    let before = Pc::all_in(&pc.p.updates());
    // a copy of it, with its time
    let second = pc.second(&new());
    let time = std::fs::metadata(&file).unwrap().modified().unwrap();
    let copy = std::fs::File::options().write(true).open(second.program());
    copy.unwrap().set_modified(time).unwrap();
    assert_eq!(starts(&second), 1);
    let s = Store::open(&second);
    assert_eq!(s.state.previous, None);
    s.prune();
    assert_eq!(Pc::all_in(&pc.p.updates()), before);
    assert_eq!(crate::start::undo(&pc.p), Ok(v("0.1.0")));
}

#[test]
fn the_file_that_runs_and_the_one_in_its_place() {
    use crate::start::{Go, Me, start};
    use std::os::fd::AsRawFd;
    // somebody replaced it while it ran: nothing goes in over that one
    let pc = ready();
    let open = std::fs::File::open(pc.p.program()).unwrap();
    let hand = appimage("0.4.0", 7);
    pc.install(&hand);
    let runs = format!("/proc/self/fd/{}", open.as_raw_fd());
    let me = Me {
        version: &v("0.1.0"),
        db: 5,
        file: Path::new(&runs),
        safe: false,
        again: false,
    };
    assert_eq!(start(&pc.p, &me), Go::On);
    assert_eq!(pc.installed(), hand);
}
