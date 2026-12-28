use super::*;
use crate::state::{Say, Why};
use crate::testing::{Files, Pc, files, put as place, v};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum What {
    /// the program ends there, as with `kill -9`
    Kill,
    /// this one step fails
    FailOnce,
    /// this step and all after it fail
    Fail,
}

thread_local! {
    static AT: Cell<Option<(usize, What)>> = const { Cell::new(None) };
    static STEPS: Cell<usize> = const { Cell::new(0) };
}

struct Killed;

/// Before everything that changes something.
pub fn step() -> Result<()> {
    let n = STEPS.replace(STEPS.get() + 1);
    match AT.get() {
        Some((at, What::Kill)) if n == at => std::panic::panic_any(Killed),
        Some((at, What::FailOnce)) if n == at => Err(std::io::Error::other("no room")),
        Some((at, What::Fail)) if n >= at => Err(std::io::Error::other("no room")),
        _ => Ok(()),
    }
}

/// Run `f` with this fault. `true`: the fault was met.
pub(super) fn with(at: usize, what: What, f: impl FnOnce()) -> bool {
    std::panic::set_hook(Box::new(|i| {
        if i.payload().downcast_ref::<Killed>().is_none() {
            eprintln!("{i}");
        }
    }));
    STEPS.set(0);
    AT.set(Some((at, what)));
    let r = catch_unwind(AssertUnwindSafe(f));
    AT.set(None);
    if let Err(e) = r
        && e.downcast_ref::<Killed>().is_none()
    {
        std::panic::resume_unwind(e);
    }
    STEPS.get() > at
}

/// Two versions that differ in all the ways there are: changed, new, gone, a new folder, a folder that empties.
fn old() -> Files {
    files(
        "0.1.0",
        &[
            ("share/lutris-console/shipped-nxe/nxe/a.slint", "a1"),
            ("share/lutris-console/shipped-nxe/nxe/old/gone.slint", "g"),
            (
                "share/lutris-console/shipped-nxe/nxe/old/too/deep.slint",
                "d",
            ),
        ],
    )
}

fn new() -> Files {
    files(
        "0.2.0",
        &[
            ("share/lutris-console/shipped-nxe/nxe/a.slint", "a2"),
            ("share/lutris-console/shipped-nxe/nxe/new/b.slint", "b"),
            ("lib/lutris-console/aria2c/aria2c", "#!/bin/sh\n"),
        ],
    )
}

fn no_leftovers(pc: &Pc) {
    let all: Vec<_> = pc.installed().into_keys().collect();
    assert!(!all.iter().any(|f| f.contains(WAITS)), "{all:?}");
    assert!(!journal(&pc.p).exists());
    assert_eq!(empty_folders(&pc.p.data.join("lutris-console")), [""; 0]);
}

fn empty_folders(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    let mut all = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        all += 1;
        if e.path().is_dir() {
            out.extend(empty_folders(&e.path()));
        }
    }
    if all == 0 {
        out.push(dir.display().to_string());
    }
    out
}

fn is_new(pc: &Pc) {
    assert_eq!(pc.installed(), new());
    assert!(pc.manifest_is(&new()));
    assert_eq!(pc.state().previous.unwrap().version.to_string(), "0.1.0");
    no_leftovers(pc);
}

/// After a way back: a program the newer version brought stays, and is listed; all else is as before.
fn is_old(pc: &Pc) {
    const STAYS: &str = "lib/lutris-console/aria2c/aria2c";
    let have = pc.installed();
    let mut want = old();
    if have.contains_key(STAYS) {
        want.insert(STAYS.into(), new()[STAYS].clone());
    }
    assert_eq!(have, want);
    assert!(pc.manifest_is(&want));
    no_leftovers(pc);
}

/// One in which a swap was stopped in the middle.
fn half() -> Pc {
    (0..100)
        .find_map(|at| {
            let pc = Pc::with(&old());
            pc.ready("0.2.0", &new());
            with(at, What::Kill, || {
                pc.starts();
            });
            let j = Journal::read(&pc.p);
            j.is_some_and(|j| j.moving).then_some(pc)
        })
        .expect("it can be stopped in the middle")
}

#[test]
fn a_swap_puts_the_new_version_in_and_keeps_the_old_one() {
    let pc = Pc::with(&old());
    pc.ready("0.2.0", &new());
    assert_eq!(pc.starts(), 2, "it starts once more");
    is_new(&pc);
    let s = pc.state();
    assert_eq!(s.about.unwrap().notes, "New in 0.2.0");
    assert_eq!(s.trial.unwrap().starts, 1);
    assert_eq!(s.next, None);
    // the programs run, the others do not
    use std::os::unix::fs::PermissionsExt;
    for (rel, mode) in [
        ("bin/lutris-console", 0o755),
        ("lib/lutris-console/aria2c/aria2c", 0o755),
        ("share/lutris-console/shipped-nxe/nxe/new/b.slint", 0o644),
    ] {
        let m = std::fs::metadata(pc.p.target(rel).unwrap()).unwrap();
        assert_eq!(m.permissions().mode() & 0o777, mode, "{rel}");
    }
}

/// The heart of it: ended at any step, the next start leaves one whole version, and there is a program to start at any
/// moment.
#[test]
fn stopped_at_any_step_the_next_start_finishes_it() {
    let mut met = 0;
    for at in 0.. {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        if !with(at, What::Kill, || {
            pc.starts();
        }) {
            break;
        }
        met += 1;
        assert!(["0.1.0", "0.2.0"].contains(&pc.version().as_str()));
        pc.starts();
        is_new(&pc);
    }
    assert!(met >= 18, "{met} steps were tried");
}

#[test]
fn stopped_twice_it_is_finished_as_well() {
    for at in 0.. {
        let mut any = false;
        for again in [0, 1, 2, 3, 5, 8, 13, 21] {
            let pc = Pc::with(&old());
            pc.ready("0.2.0", &new());
            if !with(at, What::Kill, || {
                pc.starts();
            }) {
                break;
            }
            any = true;
            // when it ran through this time the new version has started
            if with(again, What::Kill, || {
                pc.starts();
            }) {
                pc.starts();
            }
            is_new(&pc);
        }
        if !any {
            break;
        }
    }
}

#[test]
fn a_way_back_stopped_at_any_step_is_finished() {
    let mut met = 0;
    for at in 0.. {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        pc.starts();
        // the first start of 0.2.0 did not end well: the next one goes back
        let killed = with(at, What::Kill, || {
            pc.starts();
        });
        if !killed {
            is_old(&pc);
            break;
        }
        met += 1;
        pc.starts();
        is_old(&pc);
        let s = pc.state();
        assert_eq!((s.trial, s.next), (None, None));
        assert_eq!(
            s.say,
            Some(Say::Undone {
                version: "0.2.0".into(),
                back: "0.1.0".into()
            }),
            "step {at}"
        );
    }
    assert!(met >= 18, "{met} steps were tried");
}

#[test]
fn a_step_that_fails_leaves_the_old_version_and_the_start_goes_on() {
    let mut met = 0;
    for at in 0.. {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        let mut starts = 0;
        if !with(at, What::FailOnce, || starts = pc.starts()) {
            break;
        }
        met += 1;
        if pc.version() == "0.1.0" {
            assert_eq!(starts, 1, "step {at}");
            is_old(&pc);
            let s = pc.state();
            assert_eq!(s.failed.unwrap().why, Why::Files);
            assert_eq!(
                s.say,
                Some(Say::NotIn {
                    version: "0.2.0".into()
                })
            );
            assert_eq!(s.next, None, "it is not tried at every start");
            assert_eq!(pc.starts(), 1);
            is_old(&pc);
        } else {
            is_new(&pc);
        }
    }
    assert!(met >= 18, "{met} steps were tried");
}

/// The disk is full from some step on, also for putting things back: Foyer starts all the same, and the first start with
/// room makes one whole version of it.
#[test]
fn when_nothing_can_be_written_any_more_the_start_goes_on() {
    for at in 0.. {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        if !with(at, What::Fail, || {
            pc.starts();
            pc.starts();
        }) {
            break;
        }
        pc.starts();
        pc.starts();
        match pc.version().as_str() {
            "0.1.0" => is_old(&pc),
            _ => is_new(&pc),
        }
    }
}

#[test]
fn a_swap_that_cannot_be_finished_is_tried_at_every_start() {
    use std::os::unix::fs::PermissionsExt;
    let pc = half();
    let stuck = || {
        for _ in 0..TRIES + 2 {
            assert_eq!(pc.starts(), 1);
            assert_eq!(pc.state().say, Some(Say::Stuck));
        }
    };
    let dir = pc.p.data.join("lutris-console/shipped-nxe/nxe");
    let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    stuck();
    // nothing is in the way any more
    mode(0o755);
    assert_eq!(pc.starts(), 2);
    is_new(&pc);
}

/// Both versions are damaged: there is nothing to put in, and the console still starts.
#[test]
fn a_swap_with_nothing_whole_to_put_in_does_not_stop_the_start() {
    let pc = half();
    for e in std::fs::read_dir(pc.p.sets()).unwrap().flatten() {
        std::fs::write(e.path().join("tree/bin/lco-theme"), "damaged").unwrap();
    }
    for _ in 0..TRIES + 2 {
        assert_eq!(pc.starts(), 1);
        assert_eq!(pc.state().say, Some(Say::Stuck));
    }
}

#[test]
fn a_swap_that_ends_the_program_is_left_alone_until_somebody_asks() {
    let pc = half();
    for _ in 0..TRIES {
        let killed = with(3, What::Kill, || {
            pc.starts();
        });
        assert!(killed);
    }
    for _ in 0..3 {
        assert_eq!(pc.starts(), 1);
        assert_eq!(pc.state().say, Some(Say::Stuck));
    }
    assert_eq!(Journal::read(&pc.p).unwrap().tries, TRIES);
    assert_eq!(crate::start::undo(&pc.p).unwrap().to_string(), "0.1.0");
    is_old(&pc);
}

/// A new version without an extension that came with the one before: it stays, also after the way back. One it does bring
/// is exchanged as everything else.
#[test]
fn an_extension_no_longer_shipped_stays() {
    const MODS: &str = "share/lutris-console/shipped-extensions/some-mods/main.py";
    const OTHER: &str = "share/lutris-console/shipped-extensions/other/main.py";
    const PART: &str = "share/lutris-console/shipped-extensions/other/part.py";
    let mut was = old();
    was.extend([MODS, OTHER, PART].map(|f| (f.to_string(), "1".to_string())));
    let pc = Pc::with(&was);
    let mut comes = new();
    comes.insert(OTHER.into(), "2".into());
    pc.ready("0.2.0", &comes);
    pc.starts();
    let mut want = comes.clone();
    want.insert(MODS.into(), "1".into());
    assert_eq!(pc.installed(), want);
    assert!(pc.manifest_is(&want));
    assert_eq!(crate::start::undo(&pc.p).unwrap().to_string(), "0.1.0");
    let have = pc.installed();
    for f in [MODS, OTHER, PART] {
        assert_eq!(have.get(f).map(String::as_str), Some("1"), "{f}");
    }
    no_leftovers(&pc);
}

/// Stopped anywhere, and then `scripts/install.sh` put another build in: that one stays, and only that one.
#[test]
fn a_build_put_in_by_hand_over_a_stopped_swap_stays() {
    let hand = files(
        "0.1.0",
        &[("share/lutris-console/shipped-nxe/nxe/a.slint", "mine")],
    );
    let mut half = 0;
    for at in 0.. {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        if !with(at, What::Kill, || {
            pc.starts();
        }) {
            break;
        }
        let stopped = waits(&pc.p);
        pc.install(&hand);
        assert_eq!(pc.starts(), 1, "step {at}");
        assert_eq!(pc.version(), "0.1.0");
        let have = pc.installed();
        for (rel, text) in &hand {
            assert_eq!(have.get(rel), Some(text), "step {at}: {rel}");
        }
        if stopped {
            half += 1;
            assert_eq!(have, hand, "step {at}");
        }
        assert!(pc.manifest_is(&hand));
        assert!(!have.keys().any(|f| f.contains(WAITS)));
        assert!(!journal(&pc.p).exists());
        assert_eq!(pc.starts(), 1);
    }
    assert!(half >= 10, "{half} times it was in the middle");
}

/// A file that no installer put there lies where the new version has one of its own. Stopped anywhere, and whatever is
/// installed over that: it still lies there, or in `updates/changed`.
#[test]
fn somebody_elses_file_is_not_lost() {
    const REL: &str = "share/lutris-console/shipped-nxe/nxe/new/b.slint";
    let hand = files("0.1.0", &[]);
    let (mut stays, mut moved) = (0, 0);
    for at in 0.. {
        let pc = Pc::with(&old());
        let f = pc.p.target(REL).unwrap();
        place(&f, "somebody's", REL);
        pc.ready("0.2.0", &new());
        if !with(at, What::Kill, || {
            pc.starts();
        }) {
            break;
        }
        let was = std::fs::read_to_string(&f).unwrap();
        pc.install(&hand);
        assert_eq!(pc.starts(), 1);
        if was == "somebody's" {
            stays += 1;
            assert_eq!(std::fs::read_to_string(&f).unwrap(), was, "step {at}");
        } else {
            moved += 1;
            let kept = pc.p.updates().join("changed/0.1.0").join(REL);
            assert_eq!(std::fs::read_to_string(kept).unwrap(), "somebody's");
        }
    }
    assert!(stays > 3 && moved > 3, "{stays} {moved}");
}

/// An update over an update goes wrong and is put back: the installed version, the one before it and what failed are still
/// known at the next start, also when a program of the new one stays.
#[test]
fn a_swap_that_is_put_back_forgets_nothing() {
    let newer = files("0.3.0", &[("bin/lco-more", "more")]);
    let mut back = 0;
    for at in 0.. {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        pc.starts();
        let mut s = crate::state::Store::open(&pc.p);
        s.state.trial_passed();
        s.save_now();
        pc.ready("0.3.0", &newer);
        if !with(at, What::FailOnce, || {
            pc.starts();
        }) {
            break;
        }
        if pc.version() != "0.2.0" {
            continue;
        }
        back += 1;
        pc.starts();
        let s = pc.state();
        assert_eq!(s.previous.unwrap().version, v("0.1.0"), "step {at}");
        assert_eq!(s.about.unwrap().version, v("0.2.0"));
        assert_eq!(s.failed.unwrap().version, v("0.3.0"));
    }
    assert!(back > 10, "{back}");
}

/// A manifest nobody can read lists nothing: that is no reason to take Foyer away.
#[test]
fn without_a_manifest_nothing_is_taken_away() {
    let pc = half();
    let before = pc.installed();
    std::fs::write(pc.p.manifest(), "").unwrap();
    assert_eq!(recover(&pc.p, false), Some(Found::Nothing));
    let gone = |f: &&String| !f.contains(WAITS);
    let after = pc.installed();
    assert!(before.keys().filter(gone).eq(after.keys()));
}

/// `--undo-update` after a swap that was stopped: never a set of mixed files.
#[test]
fn the_way_back_from_a_terminal_finishes_a_stopped_swap_first() {
    for at in 0.. {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        if !with(at, What::Kill, || {
            pc.starts();
        }) {
            break;
        }
        let r = crate::start::undo(&pc.p);
        assert_eq!(pc.version(), "0.1.0", "step {at}: {r:?}");
        is_old(&pc);
        pc.starts();
        if let Some(kept) = pc.state().previous {
            let set = Set::open(&pc.p.sets(), &kept.id).unwrap();
            assert_eq!(set.check(), Ok(()));
        }
    }
}

/// A way back that was stopped is finished by it, and an update that cannot be finished is taken out: that is what was asked
/// for, not one version more.
#[test]
fn the_way_back_from_a_terminal_ends_with_the_one_it_found() {
    let updated = || {
        let pc = Pc::with(&old());
        pc.ready("0.2.0", &new());
        pc.starts();
        let mut s = crate::state::Store::open(&pc.p);
        s.state.trial_passed();
        s.save_now();
        pc.ready("0.3.0", &files("0.3.0", &[]));
        pc
    };
    let mut half = 0;
    for at in 0.. {
        let pc = updated();
        pc.starts();
        // the first start of 0.3.0 did not end well: the next one goes back
        if !with(at, What::Kill, || {
            pc.starts();
        }) {
            break;
        }
        half += usize::from(Journal::read(&pc.p).is_some_and(|j| j.moving));
        assert_eq!(crate::start::undo(&pc.p), Ok(v("0.2.0")), "step {at}");
        assert_eq!(pc.version(), "0.2.0");
    }
    assert!(half > 3, "{half}");
    let pc = (0..100)
        .find_map(|at| {
            let pc = updated();
            with(at, What::Kill, || {
                pc.starts();
            });
            let j = Journal::read(&pc.p)?;
            let to = Set::open(&pc.p.sets(), &j.to).ok()?;
            std::fs::write(to.file("bin/lco-theme"), "damaged").unwrap();
            j.moving.then_some(pc)
        })
        .unwrap();
    assert_eq!(crate::start::undo(&pc.p), Ok(v("0.2.0")));
    assert_eq!(pc.state().previous.unwrap().version, v("0.1.0"));
}

/// Whatever stops the swap: what the user had changed is told once the new version runs.
#[test]
fn the_users_files_are_counted_through_a_stop() {
    const REL: &str = "share/lutris-console/shipped-nxe/nxe/a.slint";
    for at in 0.. {
        let pc = Pc::with(&old());
        place(&pc.p.target(REL).unwrap(), "the user's", REL);
        pc.ready("0.2.0", &new());
        if !with(at, What::Kill, || {
            pc.starts();
        }) {
            break;
        }
        pc.starts();
        assert_eq!(pc.version(), "0.2.0");
        assert_eq!(pc.state().trial.unwrap().changed, 1, "step {at}");
    }
}

#[test]
fn the_manifest_keeps_the_lines_that_are_not_ours() {
    let pc = Pc::with(&old());
    let mut text = std::fs::read_to_string(pc.p.manifest()).unwrap();
    let own = pc.dir.path().join("home/.local/share-other");
    std::fs::write(&own, "x").unwrap();
    text += &format!("{}  {}\n", "1".repeat(64), own.display());
    text += &format!("{}  /gone/long/ago\n", "2".repeat(64));
    std::fs::write(pc.p.manifest(), &text).unwrap();
    pc.ready("0.2.0", &new());
    pc.starts();
    let now = Manifest::read(&pc.p);
    assert_eq!(now.sum(&own), Some("1".repeat(64).as_str()));
    assert_eq!(now.sum(Path::new("/gone/long/ago")), None);
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "x");
    let sorted: Vec<&str> = now.text.lines().map(|l| &l[66..]).collect();
    assert!(sorted.is_sorted());
}
