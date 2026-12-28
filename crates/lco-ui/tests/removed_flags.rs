//! 9c: the flags that were taken out with the Hub end the start with one line on stderr and exit 2, and
//! `LCO_E2E_NXE` (still set by the picture net) changes nothing. These runs end before any config, window or lock.

use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_lutris-console");

fn run(args: &[&str], net_var: bool) -> std::process::Output {
    let mut c = Command::new(BIN);
    c.args(args);
    if net_var {
        c.env("LCO_E2E_NXE", "1");
    }
    c.output().expect("run the console")
}

#[test]
fn a_removed_flag_exits_2_with_its_own_line() {
    for f in [
        "--fake",
        "--safe-mode",
        "--theme-dev",
        "--snapshot",
        "--script",
        "--bench",
    ] {
        for net_var in [false, true] {
            let out = run(&[f], net_var);
            assert_eq!(out.status.code(), Some(2), "{f}");
            assert!(out.stdout.is_empty(), "{f}: nothing on stdout");
            assert_eq!(
                String::from_utf8_lossy(&out.stderr).trim(),
                format!("lutris-console: {f} is no longer supported"),
                "{f}"
            );
        }
    }
}

#[test]
fn the_net_variable_alone_changes_nothing() {
    let v = run(&["--version"], true);
    assert_eq!(v.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&v.stdout).starts_with("lutris-console "));
    let h = run(&["--help"], true);
    assert_eq!(h.status.code(), Some(0));
    let usage = String::from_utf8_lossy(&h.stdout);
    for gone in [
        "--fake",
        "--safe-mode",
        "--theme-dev",
        "--snapshot",
        "--script",
        "--bench",
    ] {
        assert!(!usage.contains(gone), "{gone} still in the usage");
    }
}

/// 9c+9d review: the removed flags are checked before `--version`, `--help`, `--overlay` and the `cats` entry, and the
/// `FLAG=value` forms count too. (`cats --fake` used to be answered by the cats entry; it now exits 2 like every start
/// with a removed flag.)
#[test]
fn a_removed_flag_wins_over_every_other_argument() {
    let cases: [(&[&str], &str); 7] = [
        (&["--windowed", "--fake"], "--fake"),
        (&["cats", "--fake"], "--fake"),
        (&["--size", "1x1", "--script", "x"], "--script"),
        (&["--overlay", "--fake"], "--fake"),
        (&["--version", "--fake"], "--fake"),
        (&["--fake=1"], "--fake"),
        (&["--script=F"], "--script"),
    ];
    for (args, flag) in cases {
        let out = run(args, false);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}: nothing on stdout");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr).trim(),
            format!("lutris-console: {flag} is no longer supported"),
            "{args:?}"
        );
    }
}
