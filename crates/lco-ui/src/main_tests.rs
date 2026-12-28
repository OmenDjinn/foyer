//! The unit tests of `main.rs` (the argument check, the removed flags, the helper command, the scratch folders and the guard
//! that keeps the deleted Hub out of the files that stay). A child module of the crate root, so `super::` reaches its private
//! items.

/// p4-rv1-code-8: every argument of an app start is checked before anything starts; the ones
/// the app knows pass (with their values), `--help` asks for the usage, anything else is refused
/// with the line that names it.
#[test]
fn app_args_checked() {
    use super::{ArgCheck, USAGE, check_args};
    let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for ok in [
        &[][..],
        &["--windowed"],
        &["--test-mode", "--windowed"],
        &["--windowed", "--size", "1280x720"],
    ] {
        assert_eq!(check_args(&a(ok)), ArgCheck::Run, "{ok:?}");
    }
    for help in [&["--help"][..], &["-h"], &["--windowed", "--help"]] {
        assert_eq!(check_args(&a(help)), ArgCheck::Help, "{help:?}");
    }
    assert_eq!(check_args(&a(&["--undo-update"])), ArgCheck::Undo);
    for (bad, why) in [
        (&["--windowd"][..], "unknown argument: --windowd"),
        // it changes the installed program: never by the way of something else
        (
            &["--windowed", "--undo-update"],
            "--undo-update stands alone",
        ),
        (
            &["--windowed", "steam://run/1"],
            "unknown argument: steam://run/1",
        ),
        (&["-w"], "unknown argument: -w"),
        (&["--size", "big"], "--size needs <W>x<H>"),
        (&["--test-mode", "extra"], "unknown argument: extra"),
        // 9c: a removed flag is not quietly accepted by the check either
        (&["--fake"], "unknown argument: --fake"),
        (&["--script", "x"], "unknown argument: --script"),
        (&["--fake=1"], "unknown argument: --fake=1"),
    ] {
        assert_eq!(check_args(&a(bad)), ArgCheck::Bad(why.into()), "{bad:?}");
    }
    assert!(USAGE.starts_with("usage: lutris-console "));
    for flag in [
        "--windowed",
        "--size",
        "--test-mode",
        "--help",
        "--version",
        "--undo-update",
    ] {
        assert!(USAGE.contains(flag), "{flag}");
    }
    for gone in super::REMOVED_FLAGS {
        assert!(!USAGE.contains(gone), "{gone} is gone");
    }
}

/// 9c: every removed flag is found, with its own line, wherever it stands among the arguments; the
/// kept ones and the values of `cats` are not taken for one.
#[test]
fn removed_flags_are_named_and_kept_ones_are_not() {
    use super::{removed_flag, removed_flag_line};
    let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for f in [
        "--fake",
        "--safe-mode",
        "--theme-dev",
        "--snapshot",
        "--script",
        "--bench",
    ] {
        assert_eq!(removed_flag(&a(&["--windowed", f, "x"])), Some(f), "{f}");
        assert_eq!(
            removed_flag_line(f),
            format!("lutris-console: {f} is no longer supported")
        );
    }
    // the `FLAG=value` form is the same flag
    assert_eq!(removed_flag(&a(&["--fake=1"])), Some("--fake"));
    assert_eq!(removed_flag(&a(&["--script=f.txt"])), Some("--script"));
    assert_eq!(removed_flag(&a(&["--version", "--fake"])), Some("--fake"));
    assert_eq!(removed_flag(&a(&["--overlay", "--fake"])), Some("--fake"));
    // a flag of the same start of letters is not one
    assert_eq!(removed_flag(&a(&["--fakery"])), None);
    for ok in [
        &[][..],
        &["--windowed", "--size", "1280x720", "--test-mode"],
        &["cats", "restore", "snapshot", "--category", "x"],
        &["--overlay", "--game", "u"],
        &["--help"],
        &["--version"],
    ] {
        assert_eq!(removed_flag(&a(ok)), None, "{ok:?}");
    }
}

/// p4-ui-v2-spec-7: the setting `lutris_python` (4.4) reaches the helper command of
/// Properties; empty (and blank) is the system Python.
#[test]
fn the_lutris_python_setting_reaches_the_helper() {
    let mut cfg =
        lco_core::config::Config::parse("lutris_python = \"/opt/py/bin/python3\"\n", "t").unwrap();
    assert_eq!(
        super::helper_cmd(&cfg, false).python,
        std::path::PathBuf::from("/opt/py/bin/python3")
    );
    cfg.lutris_python = "  ".into();
    assert_eq!(
        super::helper_cmd(&cfg, false).python,
        std::path::PathBuf::from("/usr/bin/python3")
    );
    assert_eq!(
        super::helper_cmd(&lco_core::config::Config::default(), false).python,
        std::path::PathBuf::from("/usr/bin/python3")
    );
}

#[test]
fn the_version_line_names_the_program_and_its_version() {
    assert_eq!(
        super::version_line(),
        format!("lutris-console {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn the_default_log_filter_keeps_warnings_and_the_console_milestones() {
    // realrun of 2026-11-26: the old default (ERROR only) dropped every line that would
    // have said what the console was doing
    let f = super::log_filter(None).to_string();
    for d in [
        "warn",
        "lutris_console=info",
        "lco_core=info",
        "lco_input=info",
        "lco_themes=info",
        "lco_update=info",
        "lco::theme=warn",
    ] {
        assert!(f.split(',').any(|x| x == d), "{d} missing from {f}");
    }
    assert!(
        !f.split(',').any(|x| x.starts_with("lco_ext")),
        "extension lines stay at warn: {f}"
    );
    // an empty RUST_LOG is no choice: the default applies; a set one wins
    assert_eq!(super::log_filter(Some(" ")).to_string(), f);
    assert_eq!(
        super::log_filter(Some("lutris_console=debug")).to_string(),
        "lutris_console=debug"
    );
}

/// 4.9 (pa-leak): a test build never starts the user's installed helper. Every way the app
/// builds the helper's command (Properties through `helper_cmd`,
/// `--check-helper` through `cli_cats`) goes through `installed_helper`, and in a test build its
/// command is never under the data home (`lco_core::lutris_helper::data_home()`) and starts no
/// process, whatever test mode the caller passes; only a test run inside a fixture keeps the
/// fixture's helper. Nothing else in the workspace builds the installed helper's command
/// (lco-core's own code and tests aside).
#[test]
fn ui_test_run_helper_never_installed() {
    use lco_core::lutris_helper::data_home;
    let home = data_home();
    let fixture = lco_core::policy::fixture_env_with(
        &|k| std::env::var_os(k),
        lco_core::policy::passwd_home().as_deref(),
    )
    .ok();
    let with_python = super::Config {
        lutris_python: "/usr/bin/python3".into(),
        ..super::Config::default()
    };
    for test in [true, false] {
        for cfg in [super::Config::default(), with_python.clone()] {
            let cmd = super::helper_cmd(&cfg, test);
            match &fixture {
                None => {
                    assert!(cmd.off.is_some(), "test mode {test}: {cmd:?}");
                    assert!(
                        !cmd.script.starts_with(&home) && !cmd.data_home.starts_with(&home),
                        "test mode {test}: {cmd:?}"
                    );
                }
                // a test run inside a fixture (tests/bench/isolate.sh) keeps the fixture's helper
                Some(m) => assert!(cmd.script.starts_with(&m.dir), "{cmd:?}"),
            }
        }
    }
    // --check-helper in a test build: the cause line and exit 1, no process (through a name:
    // `main_dispatches_before_config_backend_and_app_id` counts the dispatch calls in this file)
    let entry = crate::cli_cats::dispatch;
    if fixture.is_none() {
        assert_eq!(entry(&["--check-helper".to_string()]), Some(1));
    }
    // the one call site: lco-core's own code and tests, and installed_helper in main.rs
    fn rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    rs_files(&crates, &mut files);
    let call = ["HelperCmd", "::installed"].concat();
    let mut sites = Vec::new();
    for f in &files {
        let rel = f
            .strip_prefix(&crates)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if rel.starts_with("lco-core/src/lutris_helper") {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if !code.starts_with("//") && code.contains(&call) {
                sites.push(format!("{rel}:{}", n + 1));
            }
        }
    }
    assert_eq!(sites.len(), 1, "{sites:?}");
    let src = include_str!("main.rs");
    let body = &src[src.find("fn installed_helper(").expect("installed_helper")..];
    let body = &body[..body.find("\n}\n").expect("its end")];
    assert!(body.contains(&format!("{call}(python, test || cfg!(test))")));
    assert!(sites[0].starts_with("lco-ui/src/main.rs:"), "{sites:?}");
}

/// 4.9 (v1 defects-7): the app finds Lutris's folder through the policy resolver; a test run
/// (cargo test sets no `LCO_LUTRIS_DATA_DIR`) gets an error, never the default folder.
#[test]
fn a_test_run_without_a_fixture_resolves_no_lutris_folder() {
    assert!(std::env::var_os(lco_core::paths::ENV_DATA_DIR).is_none());
    let r = super::lutris_paths(true);
    assert!(r.is_err(), "resolved {:?}", r.map(|p| p.data_dir));
}

#[test]
fn scratch_folders_of_dead_processes_are_swept_and_the_base_is_not_tmp() {
    // r2 final: a killed run left its folder; the base is the runtime folder, not the RAM-disk /tmp
    let t = tempfile::tempdir().unwrap();
    let base = super::scratch_base_from(Some(t.path().into()));
    assert_eq!(base, t.path());
    assert_eq!(
        super::scratch_base_from(Some("relative".into())),
        std::env::temp_dir(),
        "a relative runtime folder is not used"
    );
    for d in [
        "lco-test-state-111",
        "lco-demo-covers-111",
        "lco-test-state-222",
        "other-111",
    ] {
        std::fs::create_dir_all(t.path().join(d).join("x")).unwrap();
    }
    super::sweep_scratch_in(t.path(), &|pid| pid == 222);
    assert!(!t.path().join("lco-test-state-111").exists());
    assert!(!t.path().join("lco-demo-covers-111").exists());
    assert!(
        t.path().join("lco-test-state-222").exists(),
        "a live process's folder stays"
    );
    assert!(t.path().join("other-111").exists(), "other names stay");
}

#[test]
fn the_scratch_folder_of_this_process_is_removed() {
    // r13-XT-6: /tmp is a RAM disk, test runs must not leave their folders there
    let a = super::scratch_dir();
    std::fs::create_dir_all(a.join("x")).unwrap();
    std::fs::write(a.join("x/f"), b"1").unwrap();
    super::remove_scratch();
    assert!(!a.exists());
    // only this process's own name
    assert!(
        a.to_string_lossy()
            .ends_with(&std::process::id().to_string())
    );
}

/// The names of the deleted Hub host (9d, 10a).
const GONE: [&str; 17] = [
    "hub",
    "router",
    "app",
    "theme_store",
    "snapshot",
    "e2e",
    "bench",
    "viewwork",
    "confirm",
    "demo",
    "testkit",
    "hostkeys",
    "desktop",
    "idle",
    "images",
    "audio_bridge",
    "drawn",
];

/// Code of `text` without its comments and with all white space gone: `use crate :: {\n hub }` and `crate::\nhub` look the
/// same as `use crate::{hub}`.
fn squeezed(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('/', Some('/')) => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
            }
            (c, _) if c.is_whitespace() => {}
            (c, _) => out.push(c),
        }
    }
    out
}

/// Every use of a deleted module in `text` as `crate::name`, `super::name`, `::crate::name`, in a group
/// (`crate::{ui_state, hub::X}`) or as a `mod name;`.
fn uses_of_gone(text: &str) -> Vec<String> {
    let t = squeezed(text);
    let ident = |s: &str| {
        s.chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
    };
    let mut hits = Vec::new();
    for root in ["crate::", "super::"] {
        for (i, _) in t.match_indices(root) {
            let rest = &t[i + root.len()..];
            if let Some(group) = rest.strip_prefix('{') {
                // the items of the group at depth 0
                let mut depth = 0;
                let mut start = 0;
                let bytes: Vec<(usize, char)> = group.char_indices().collect();
                let mut items = Vec::new();
                for (k, c) in &bytes {
                    match c {
                        '{' => depth += 1,
                        '}' if depth == 0 => {
                            items.push(&group[start..*k]);
                            break;
                        }
                        '}' => depth -= 1,
                        ',' if depth == 0 => {
                            items.push(&group[start..*k]);
                            start = k + 1;
                        }
                        _ => {}
                    }
                }
                for it in items {
                    let name = ident(it);
                    if GONE.contains(&name.as_str()) {
                        hits.push(format!("{root}{{{name}"));
                    }
                }
            } else {
                let name = ident(rest);
                if GONE.contains(&name.as_str()) {
                    hits.push(format!("{root}{name}"));
                }
            }
        }
    }
    for g in GONE {
        if t.contains(&format!("mod{g};")) || t.contains(&format!("pubmod{g};")) {
            hits.push(format!("mod {g}"));
        }
    }
    hits
}

#[test]
fn the_guard_finds_every_way_to_name_a_deleted_module() {
    for bad in [
        "use crate::hub::Hub;",
        "use crate::{ui_state, hub};",
        "use crate::{\n    ui_state,\n    hub::{A, B},\n};",
        "let x = crate::\nhub::f();",
        "use ::crate::hub::f;",
        "use super :: router ::*;",
        "use crate::hub::*;",
        "mod snapshot;",
        "/* x */ use crate::{ui_state, /* y */ app};",
    ] {
        assert!(!uses_of_gone(bad).is_empty(), "{bad}");
    }
    for ok in [
        "use crate::{ui_state, paths};",
        "// use crate::hub::Hub;\nuse crate::ui_state;",
        "/* crate::hub */ let a = 1;",
        "use crate::paths::state_dir; // hub",
        "use super::*;",
        "crate::install_quit_signals();",
        "use crate::{ui_state::{load_theme, save_theme}};",
    ] {
        assert!(uses_of_gone(ok).is_empty(), "{ok}: {:?}", uses_of_gone(ok));
    }
}

/// 9d, 10a: every file that is left in `src` uses nothing of the Hub, whatever it is called or how it is written.
#[test]
fn the_files_of_the_crate_use_nothing_of_the_hub() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let p = e.path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        // this file names them on purpose
        if p.extension().is_none_or(|x| x != "rs") || name == "main_tests.rs" {
            continue;
        }
        seen += 1;
        let hits = uses_of_gone(&std::fs::read_to_string(&p).unwrap());
        assert!(hits.is_empty(), "{name}: {hits:?}");
    }
    assert!(seen >= 9, "only {seen} files seen");
}
