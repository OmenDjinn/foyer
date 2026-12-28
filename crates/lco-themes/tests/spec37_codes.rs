//! r9-TC-15: one broken theme for every code of the table in spec 3.7. The list of codes is read
//! from docs/phase3-spec.md, so a new row there fails this test until a broken theme exists for it.
mod common;
use common::*;
use lco_themes::Level;
use lco_themes::analyze::CheckOptions;
use lco_themes::diag::Diagnostic;

const ENTRY_OK: &str = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} ";

fn entry(body: &str) -> String {
    format!("{ENTRY_OK}{body} }}\n")
}

fn patch(fx: &Fx, d: &std::path::Path, from: &str, to: &str) {
    let t = std::fs::read_to_string(d.join("theme.toml")).unwrap();
    assert!(t.contains(from), "{t}");
    fx.file(d, "theme.toml", &t.replace(from, to));
}

struct Case {
    code: &'static str,
    level: Level,
    /// the diagnostic must carry a file and a line
    located: bool,
    run: fn(&Fx) -> Vec<Diagnostic>,
}

fn check(fx: &Fx, d: &std::path::Path) -> Vec<Diagnostic> {
    fx.check(d).report.diagnostics
}

fn cases() -> Vec<Case> {
    use lco_themes::diag::code as c;
    vec![
        Case {
            code: c::MANIFEST_MISSING,
            level: Level::Error,
            located: false,
            run: |fx| {
                let d = fx.user_dir("nothing");
                std::fs::create_dir_all(&d).unwrap();
                check(fx, &d)
            },
        },
        Case {
            code: c::MANIFEST_PARSE,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.user_dir("bad-toml");
                fx.file(&d, "theme.toml", "id = \"bad-toml\"\nname = \n");
                check(fx, &d)
            },
        },
        Case {
            code: c::MANIFEST_INVALID,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.user_dir("no-name");
                fx.file(&d, "theme.toml", "id = \"no-name\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n[screens]\nimplemented = []\n");
                check(fx, &d)
            },
        },
        Case {
            code: c::ID_MISMATCH,
            level: Level::Warning,
            located: true,
            run: |fx| {
                let d = fx.child("other-id", "base");
                let moved = fx.user.join("folder-name");
                std::fs::rename(&d, &moved).unwrap();
                check(fx, &moved)
            },
        },
        Case {
            code: c::ID_DUPLICATE,
            level: Level::Warning,
            located: false,
            run: |fx| {
                fx.child("twin", "base");
                let extra = fx.tmp.path().join("extra");
                let d = extra.join("twin");
                fx.file(
                    &d,
                    "theme.toml",
                    &std::fs::read_to_string(fx.user_dir("twin").join("theme.toml")).unwrap(),
                );
                fx.file(&d, "theme.slint", &entry_src("twin"));
                fx.roots().with_extra(extra).list().1
            },
        },
        Case {
            code: c::API_MAJOR,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.child("api2", "base");
                patch(fx, &d, "api = \"1.0\"", "api = \"2.0\"");
                check(fx, &d)
            },
        },
        Case {
            code: c::API_MINOR_NEWER,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.child("api99", "base");
                patch(fx, &d, "api = \"1.0\"", "api = \"1.99\"");
                check(fx, &d)
            },
        },
        Case {
            code: c::MIN_APP,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.child("newapp", "base");
                patch(
                    fx,
                    &d,
                    "api = \"1.0\"",
                    "api = \"1.0\"\nmin_app = \"99.0.0\"",
                );
                check(fx, &d)
            },
        },
        Case {
            code: c::REQUIRES_MISSING,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.child("feat", "base");
                let t = std::fs::read_to_string(d.join("theme.toml")).unwrap()
                    + "\n[requires]\nfeatures = [\"hologram\"]\n";
                fx.file(&d, "theme.toml", &t);
                check(fx, &d)
            },
        },
        Case {
            code: c::EXTENDS_MISSING,
            level: Level::Error,
            located: false,
            run: |fx| {
                let d = fx.child("orphan", "nobody");
                check(fx, &d)
            },
        },
        Case {
            code: c::EXTENDS_CYCLE,
            level: Level::Error,
            located: false,
            run: |fx| {
                fx.child("cyc-a", "cyc-b");
                let d = fx.child("cyc-b", "cyc-a");
                check(fx, &d)
            },
        },
        Case {
            code: c::EXTENDS_DEPTH,
            level: Level::Error,
            located: false,
            run: |fx| {
                fx.child("t4", "base");
                fx.child("t3", "t4");
                fx.child("t2", "t3");
                let d = fx.child("t1", "t2");
                check(fx, &d)
            },
        },
        Case {
            code: c::SCREEN_MISSING,
            level: Level::Info,
            located: false,
            run: |fx| {
                // declared, no file: the parent's screen is used
                let d = fx.child("lacks", "base");
                patch(
                    fx,
                    &d,
                    "implemented = [\"home\"]",
                    "implemented = [\"home\", \"library\"]",
                );
                check(fx, &d)
            },
        },
        Case {
            code: c::SCREEN_FAILED,
            level: Level::Warning,
            located: true,
            run: |fx| {
                let d = fx.child("bad-screen", "base");
                fx.file(
                    &d,
                    "screens/home.slint",
                    "export component Screen inherits Rectangle { this is wrong }\n",
                );
                check(fx, &d)
            },
        },
        Case {
            code: c::COMPILE_ERROR,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.raw("syntax", "extends = \"base\"", "export component Theme inherits Window {\n    in property <string> theme-name: \"x\"\n}\n");
                check(fx, &d)
            },
        },
        Case {
            code: c::EXPORT_MISSING,
            level: Level::Error,
            located: false,
            run: |fx| {
                let d = fx.raw("no-export", "extends = \"base\"", "export component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} }\n");
                check(fx, &d)
            },
        },
        Case {
            code: c::WRONG_TYPE,
            level: Level::Error,
            located: false,
            run: |fx| {
                let d = fx.raw("bad-name", "extends = \"base\"", "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <int> theme-name: 3; public function lco-focus() {} public function lco-clear-focus() {} }\n");
                check(fx, &d)
            },
        },
        Case {
            code: c::FUNCTION_MISSING,
            level: Level::Error,
            located: false,
            run: |fx| {
                let d = fx.raw("no-focus", "extends = \"base\"", "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-clear-focus() {} }\n");
                check(fx, &d)
            },
        },
        Case {
            code: c::COMPONENT_MISSING,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.raw("no-theme", "extends = \"base\"", "export * from \"@lco/api.slint\";\nexport component Other inherits Window { }\n");
                check(fx, &d)
            },
        },
        Case {
            code: c::IMPORT_ESCAPE,
            level: Level::Error,
            located: true,
            run: |fx| {
                std::fs::write(
                    fx.tmp.path().join("secret.slint"),
                    "export component Evil inherits Rectangle {}\n",
                )
                .unwrap();
                let d = fx.raw(
                    "esc-import",
                    "extends = \"base\"",
                    &format!(
                        "import {{ Evil }} from \"../../secret.slint\";\n{}",
                        entry("")
                    ),
                );
                check(fx, &d)
            },
        },
        Case {
            code: c::ASSET_ESCAPE,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.raw(
                    "esc-asset",
                    "extends = \"base\"",
                    &entry("Image { source: @image-url(\"/etc/hostname\"); }"),
                );
                check(fx, &d)
            },
        },
        Case {
            code: c::IMAGE_FORMAT,
            level: Level::Warning,
            located: false,
            run: |fx| {
                let d = fx.raw(
                    "webp",
                    "extends = \"base\"",
                    &entry("Image { source: @image-url(\"pic.webp\"); }"),
                );
                std::fs::write(d.join("pic.webp"), b"RIFF\0\0\0\0WEBPVP8 ").unwrap();
                check(fx, &d)
            },
        },
        Case {
            code: c::NAV_ROOT_UNREACHABLE,
            level: Level::Warning,
            located: false,
            run: |fx| {
                let d = fx.raw(
                    "navroot",
                    "extends = \"base\"\n[[nav.roots]]\nid = \"s\"\nlabel = \"Stats\"\nroute = \"stats\"",
                    &entry(""),
                );
                check(fx, &d)
            },
        },
        Case {
            code: c::ASSET_MISSING,
            level: Level::Warning,
            located: true,
            run: |fx| {
                let d = fx.raw(
                    "miss",
                    "extends = \"base\"",
                    &entry("Image { source: @image-url(\"nothing.png\"); }"),
                );
                check(fx, &d)
            },
        },
        Case {
            code: c::ASSET_TOO_LARGE,
            level: Level::Error,
            located: true,
            run: |fx| {
                let d = fx.raw(
                    "bomb",
                    "extends = \"base\"",
                    &entry("Image { source: @image-url(\"bomb.png\"); }"),
                );
                let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
                png.extend_from_slice(&30000u32.to_be_bytes());
                png.extend_from_slice(&30000u32.to_be_bytes());
                png.extend_from_slice(&[8, 6, 0, 0, 0]);
                std::fs::write(d.join("bomb.png"), png).unwrap();
                check(fx, &d)
            },
        },
        Case {
            code: c::FONT_LICENSE,
            level: Level::Warning,
            located: true,
            run: |fx| {
                let d = fx.raw(
                    "font",
                    "extends = \"base\"",
                    &format!("import \"fonts/x.ttf\";\n{}", entry("")),
                );
                fx.file(&d, "fonts/x.ttf", "not really a font");
                check(fx, &d)
            },
        },
        Case {
            code: c::DEAD_OVERRIDE,
            level: Level::Warning,
            located: true,
            run: |fx| {
                let d = fx.raw("dead", "extends = \"base\"", &entry(""));
                fx.file(&d, "components/tk.slint", "export global Tk { out property <color> bg: #ff0000; out property <string> font: \"sans\"; }\n");
                check(fx, &d)
            },
        },
        Case {
            code: c::PARAM_INVALID,
            level: Level::Warning,
            located: true,
            run: |fx| {
                let d = fx.child("param", "base");
                let t = std::fs::read_to_string(d.join("theme.toml")).unwrap()
                    + "\n[[param]]\nkey = \"ghost\"\nlabel = \"Ghost\"\nkind = \"toggle\"\ndefault = false\n";
                fx.file(&d, "theme.toml", &t);
                check(fx, &d)
            },
        },
        Case {
            code: c::UNKNOWN_KEY,
            level: Level::Info,
            located: true,
            run: |fx| {
                let d = fx.child("extra-key", "base");
                let t = format!(
                    "surprise = 1\n{}",
                    std::fs::read_to_string(d.join("theme.toml")).unwrap()
                );
                fx.file(&d, "theme.toml", &t);
                check(fx, &d)
            },
        },
        Case {
            code: c::SLOW_COMPILE,
            level: Level::Warning,
            located: false,
            run: |fx| {
                lco_themes::headless::init();
                let d = fx.child("slow", "base");
                lco_themes::analyze::analyze(
                    &fx.roots(),
                    &d,
                    &CheckOptions {
                        compile_budget_ms: 0,
                        ..Default::default()
                    },
                )
                .report
                .diagnostics
            },
        },
    ]
}

/// Codes of the spec table that have no broken theme here, and where they are tested instead.
const EXEMPT: &[(&str, &str)] = &[
    (
        "instantiate-failed",
        "needs a theme whose creation fails with mock data; asserted through the host in engine2.rs (a failing factory) and engine2_conformance.rs",
    ),
    (
        "focus-failed",
        "cannot happen for a public function the root declares (round 2, r9-TC-7); lco-focus is checked as function-missing",
    ),
    (
        "validator-unavailable",
        "needs the child process to fail to start: hardening.rs an_unstartable_validator_is_its_own_outcome_and_built_in_themes_still_load",
    ),
    (
        "validator-crashed",
        "needs the child process to die: tests/child.rs (a validator that exits or prints junk)",
    ),
    (
        "safe-screen-open",
        "raised by the manager when a switch completes under the safe screen: tests/engine3.rs a_switch_that_finishes_under_the_safe_screen_is_refused",
    ),
    (
        "theme-not-found",
        "raised by the manager for an id nobody installed, not by checking a folder: tests/manager.rs (apply of an unknown id)",
    ),
    (
        "validator-timeout",
        "needs the child process: tests/child.rs (hanging theme, LCO_TEST_MODE)",
    ),
];

#[test]
fn every_code_of_the_spec_table_has_a_broken_theme_with_its_level_and_place() {
    for case in cases() {
        let fx = Fx::new();
        let diags = (case.run)(&fx);
        let d = diags
            .iter()
            .find(|d| d.code == case.code)
            .unwrap_or_else(|| panic!("{}: not reported, got {diags:#?}", case.code));
        assert_eq!(d.level, case.level, "{}: {d}", case.code);
        if case.located {
            assert!(
                !d.file.is_empty() && d.line >= 1,
                "{} has no place: {d:?}",
                case.code
            );
        }
    }
}

#[test]
fn the_case_list_covers_the_whole_spec_table() {
    let spec = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/phase3-spec.md"),
    )
    .unwrap();
    let start = spec.find("| Code | Level |").expect("the table of 3.7");
    let mut in_spec: Vec<String> = vec![];
    for line in spec[start..].lines().skip(2) {
        if !line.starts_with('|') {
            break;
        }
        let first = line.split('|').nth(1).unwrap_or("");
        for part in first.split('/') {
            let code = part.trim().trim_matches('`').to_string();
            if !code.is_empty() {
                in_spec.push(code);
            }
        }
    }
    assert!(in_spec.len() >= 25, "{in_spec:?}");
    let have: Vec<&str> = cases().iter().map(|c| c.code).collect();
    for code in &in_spec {
        let exempt = EXEMPT.iter().any(|(c, why)| c == code && !why.is_empty());
        assert!(
            have.contains(&code.as_str()) || exempt,
            "spec 3.7 lists '{code}' but there is no broken theme for it"
        );
    }
    for (c, _) in EXEMPT {
        assert!(!have.contains(c), "{c} is exempt and also has a case");
    }
}
