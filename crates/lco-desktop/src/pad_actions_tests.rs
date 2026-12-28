use super::*;
use crate::inputplumber::Fake;
use std::cell::RefCell;

#[derive(Default)]
struct Rec {
    have: Vec<&'static str>,
    fail: bool,
    calls: RefCell<Vec<(String, Vec<String>)>>,
}

impl Runner for Rec {
    fn which(&self, prog: &str) -> bool {
        self.have.contains(&prog)
    }
    fn run(&self, prog: &str, args: &[String]) -> Result<(), String> {
        self.calls.borrow_mut().push((prog.into(), args.to_vec()));
        if self.fail {
            Err("boom".into())
        } else {
            Ok(())
        }
    }
}

fn ctx<'a>(r: &'a Rec, p: &'a Fake, pad: Option<&'a Pad>, home: &'a Path) -> Ctx<'a> {
    Ctx {
        runner: r,
        plumber: p,
        pad,
        home,
        stamp: "20261210-120000",
    }
}

#[test]
fn the_screenshot_goes_to_pictures_with_spectacles_flags() {
    let home = tempfile::tempdir().unwrap();
    let r = Rec {
        have: vec!["spectacle"],
        ..Rec::default()
    };
    let f = Fake::new(Fake::demo());
    let out = execute(ChordAction::Screenshot, &ctx(&r, &f, None, home.path()));
    assert_eq!(out, Outcome::Toast("Screenshot saved".into()));
    let calls = r.calls.borrow();
    let file = home
        .path()
        .join("Pictures/Screenshots/foyer-20261210-120000.png");
    assert_eq!(calls[0].0, "spectacle");
    assert_eq!(
        calls[0].1,
        ["-b", "-n", "-m", "-o", &file.display().to_string()]
    );
    assert!(file.parent().unwrap().is_dir(), "the folder was made");
}

#[test]
fn volume_and_mute_use_wpctl() {
    let home = tempfile::tempdir().unwrap();
    let r = Rec {
        have: vec!["wpctl"],
        ..Rec::default()
    };
    let f = Fake::new(Fake::demo());
    for a in [
        ChordAction::VolumeUp,
        ChordAction::VolumeDown,
        ChordAction::Mute,
    ] {
        assert!(matches!(
            execute(a, &ctx(&r, &f, None, home.path())),
            Outcome::Toast(_)
        ));
    }
    let c = r.calls.borrow();
    assert_eq!(c[0].1, ["set-volume", "@DEFAULT_AUDIO_SINK@", "5%+"]);
    assert_eq!(c[1].1, ["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"]);
    assert_eq!(c[2].1, ["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
}

#[test]
fn a_missing_tool_is_a_toast_not_a_run() {
    let home = tempfile::tempdir().unwrap();
    let r = Rec::default();
    let f = Fake::new(Fake::demo());
    let c = ctx(&r, &f, None, home.path());
    assert_eq!(
        execute(ChordAction::Screenshot, &c),
        Outcome::Toast("Screenshots need spectacle".into())
    );
    assert_eq!(
        execute(ChordAction::Mute, &c),
        Outcome::Toast("Volume needs wpctl (PipeWire)".into())
    );
    assert!(r.calls.borrow().is_empty());
    assert!(!home.path().join("Pictures").exists());
}

#[test]
fn a_failing_tool_is_reported() {
    let home = tempfile::tempdir().unwrap();
    let r = Rec {
        have: vec!["spectacle", "wpctl"],
        fail: true,
        ..Rec::default()
    };
    let f = Fake::new(Fake::demo());
    let c = ctx(&r, &f, None, home.path());
    assert_eq!(
        execute(ChordAction::Screenshot, &c),
        Outcome::Toast("Screenshot failed: boom".into())
    );
    assert_eq!(
        execute(ChordAction::VolumeUp, &c),
        Outcome::Toast("Volume did not change: boom".into())
    );
}

#[test]
fn none_and_quit_run_nothing() {
    let home = tempfile::tempdir().unwrap();
    let r = Rec {
        have: vec!["spectacle", "wpctl"],
        ..Rec::default()
    };
    let f = Fake::new(Fake::demo());
    let c = ctx(&r, &f, None, home.path());
    assert_eq!(execute(ChordAction::None, &c), Outcome::Silent);
    assert_eq!(execute(ChordAction::QuitGame, &c), Outcome::Host);
    assert!(r.calls.borrow().is_empty());
}

#[test]
fn controller_off_is_for_bluetooth_pads_only() {
    let home = tempfile::tempdir().unwrap();
    let r = Rec::default();
    let mk = |n: &str, wireless| Pad {
        path: format!("/p/{n}"),
        name: format!("Pad {n}"),
        key: format!("k{n}"),
        on: true,
        wireless,
        ..Pad::default()
    };
    let (wired, wireless) = (mk("w", false), mk("b", true));
    let f = Fake::new(crate::inputplumber::State {
        managing: true,
        pads: vec![wired.clone(), wireless.clone()],
    });
    assert_eq!(
        execute(ChordAction::ControllerOff, &ctx(&r, &f, None, home.path())),
        Outcome::Toast("No controller to turn off".into())
    );
    assert_eq!(
        execute(
            ChordAction::ControllerOff,
            &ctx(&r, &f, Some(&wired), home.path())
        ),
        Outcome::Toast(format!(
            "{}: no off command. Hold its Home button to turn it off.",
            wired.display_name()
        ))
    );
    let out = execute(
        ChordAction::ControllerOff,
        &ctx(&r, &f, Some(&wireless), home.path()),
    );
    // a generic key: the link was dropped, the toast says so
    assert_eq!(
        out,
        Outcome::Toast(format!(
            "{} disconnected (it has no off command)",
            wireless.display_name()
        ))
    );
    assert!(
        f.state()
            .unwrap()
            .pads
            .iter()
            .all(|p| p.path != wireless.path)
    );
    // gone now: the error is reported
    let again = execute(
        ChordAction::ControllerOff,
        &ctx(&r, &f, Some(&wireless), home.path()),
    );
    assert!(matches!(again, Outcome::Toast(t) if t.starts_with("Could not turn it off")));
    // a kind with an off command: "turned off"
    let mut ds = mk("d", true);
    ds.key = "054c:0ce6@aa:bb:cc:dd:ee:ff".into();
    let f = Fake::new(crate::inputplumber::State {
        managing: true,
        pads: vec![ds.clone()],
    });
    assert_eq!(
        execute(
            ChordAction::ControllerOff,
            &ctx(&r, &f, Some(&ds), home.path())
        ),
        Outcome::Toast(format!("{} turned off", ds.display_name()))
    );
    assert_eq!(off_toast("P", OffHow::Command), "P turned off");
    assert_eq!(
        off_toast("P", OffHow::CommandFailed),
        "P disconnected, but its off command failed (it may stay on)"
    );
}

#[test]
fn the_stamp_has_the_file_name_shape() {
    let s = stamp(1_800_000_000);
    assert_eq!(s.len(), 15);
    assert_eq!(&s[8..9], "-");
    assert!(s.chars().filter(|c| *c != '-').all(|c| c.is_ascii_digit()));
}

#[test]
fn which_looks_at_executable_files_on_the_path() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let exe = d.path().join("tool");
    std::fs::write(&exe, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let plain = d.path().join("plain");
    std::fs::write(&plain, "x").unwrap();
    let p = std::ffi::OsString::from(d.path());
    assert!(which_in("tool", Some(&p)));
    assert!(!which_in("plain", Some(&p)));
    assert!(!which_in("nothing", Some(&p)));
    assert!(!which_in("tool", None));
}
