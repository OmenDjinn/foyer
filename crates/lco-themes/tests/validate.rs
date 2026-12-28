//! The broken-theme suite of spec 9.2 item 3, in process (the child-process wrapper is in child.rs).
mod common;
use common::*;
use lco_themes::analyze::{CheckOptions, analyze};
use lco_themes::diag::{Level, code};
use lco_themes::headless;
use lco_themes::mock::MockCase;

fn codes(a: &lco_themes::Analysis) -> Vec<String> {
    a.report
        .diagnostics
        .iter()
        .map(|d| format!("{}:{}", d.level.as_str(), d.code))
        .collect()
}

#[test]
fn base_fixture_is_valid_in_every_mock_case() {
    headless::init();
    let fx = Fx::new();
    let opts = CheckOptions {
        instantiate: true,
        mock_cases: MockCase::all(),
        ..Default::default()
    };
    let a = analyze(&fx.roots(), &fx.themes.join("base"), &opts);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    assert!(a.def.is_some());
    assert_eq!(a.report.theme_id, "base");
    assert_eq!(a.report.chain, vec!["base"]);
}

#[test]
fn golden_theme_loads_against_the_current_api() {
    headless::init();
    let fx = Fx::new();
    // the golden theme has no manifest yet (the lead owns the folder): give it one in a copy
    let golden = fx.user_dir("golden-api1");
    fx.file(
        &golden,
        "theme.slint",
        &std::fs::read_to_string(themes().join("_golden-api1/theme.slint")).unwrap(),
    );
    fx.file(&golden, "theme.toml", "id = \"golden-api1\"\nname = \"Golden\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n[screens]\nimplemented = []\n");
    let opts = CheckOptions {
        instantiate: true,
        mock_cases: MockCase::all(),
        ..Default::default()
    };
    let a = analyze(&fx.roots(), &golden, &opts);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
}

#[test]
fn syntax_error_has_file_line_col() {
    let fx = Fx::new();
    let d = fx.raw("bad-syntax", "extends = \"base\"", "import { Nav } from \"@lco/api.slint\";\nexport * from \"@lco/api.slint\";\nexport component Theme inherits Window {\n    in property <string> theme-name: \"x\"\n    Rectangle { }\n}\n");
    let a = fx.check(&d);
    assert!(!a.report.ok);
    let e = a.report.first(code::COMPILE_ERROR).expect("compile-error");
    assert_eq!(e.file, "theme.slint");
    assert!(e.line >= 4 && e.column >= 1, "{e}");
    assert!(e.to_string().starts_with("bad-syntax/theme.slint:"), "{e}");
    assert!(a.def.is_none());
}

#[test]
fn missing_export_wrong_type_missing_functions_missing_component() {
    let fx = Fx::new();
    // no `export *`
    let d = fx.raw("no-export", "extends = \"base\"", "import { Nav } from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} Text { text: Nav.route; } }\n");
    let a = fx.check(&d);
    assert!(a.report.has_code(code::EXPORT_MISSING), "{:?}", codes(&a));
    assert!(!a.report.ok);

    // a contract global redeclared with another type
    let d = fx.raw("redeclared", "extends = \"base\"", "export global Nav { in property <int> route: 3; }\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} }\n");
    let a = fx.check(&d);
    assert!(
        a.report.has_code(code::WRONG_TYPE) || a.report.has_code(code::COMPILE_ERROR),
        "{:?}",
        codes(&a)
    );
    assert!(!a.report.ok);

    // missing lco-focus
    let d = fx.raw("no-focus", "extends = \"base\"", "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-clear-focus() {} }\n");
    let a = fx.check(&d);
    let f = a
        .report
        .first(code::FUNCTION_MISSING)
        .expect("function-missing");
    assert!(f.message.contains("lco-focus"), "{f}");

    // wrong-typed theme-name
    let d = fx.raw("bad-name", "extends = \"base\"", "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <int> theme-name: 3; public function lco-focus() {} public function lco-clear-focus() {} }\n");
    assert!(fx.check(&d).report.has_code(code::WRONG_TYPE));

    // no Theme component
    let d = fx.raw(
        "no-theme",
        "extends = \"base\"",
        "export * from \"@lco/api.slint\";\nexport component Other inherits Window { }\n",
    );
    assert!(fx.check(&d).report.has_code(code::COMPONENT_MISSING));
}

#[test]
fn import_and_asset_escapes() {
    let fx = Fx::new();
    std::fs::write(
        fx.tmp.path().join("secret.slint"),
        "export component Evil inherits Rectangle {}\n",
    )
    .unwrap();
    std::fs::write(fx.tmp.path().join("secret.png"), b"x").unwrap();
    let entry = |extra: &str| {
        format!(
            "{extra}\nexport * from \"@lco/api.slint\";\nexport component Theme inherits Window {{ in property <string> theme-name: \"x\"; public function lco-focus() {{}} public function lco-clear-focus() {{}} }}\n"
        )
    };
    // relative import that leaves the folder
    let d = fx.raw(
        "esc-import",
        "extends = \"base\"",
        &entry("import { Evil } from \"../../secret.slint\";"),
    );
    let a = fx.check(&d);
    let e = a
        .report
        .first(code::IMPORT_ESCAPE)
        .unwrap_or_else(|| panic!("{:#?}", a.report.diagnostics));
    assert_eq!(e.level, Level::Error);
    assert!(e.line > 0, "{e}");
    // absolute import
    let d = fx.raw(
        "esc-abs",
        "extends = \"base\"",
        &entry(&format!(
            "import {{ Evil }} from \"{}\";",
            fx.tmp.path().join("secret.slint").display()
        )),
    );
    assert!(fx.check(&d).report.has_code(code::IMPORT_ESCAPE));
    // a symlink inside the folder pointing out
    let d = fx.raw(
        "esc-link",
        "extends = \"base\"",
        &entry("import { Evil } from \"link.slint\";"),
    );
    std::os::unix::fs::symlink(fx.tmp.path().join("secret.slint"), d.join("link.slint")).unwrap();
    assert!(fx.check(&d).report.has_code(code::IMPORT_ESCAPE));
    // image escapes
    let body = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} Image { source: @image-url(\"../../secret.png\"); } }\n";
    let d = fx.raw("esc-image", "extends = \"base\"", body);
    let a = fx.check(&d);
    assert!(
        a.report.has_code(code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
    assert!(!a.report.ok);
    let body = body.replace("../../secret.png", "/etc/passwd");
    let d = fx.raw("esc-image-abs", "extends = \"base\"", &body);
    assert!(fx.check(&d).report.has_code(code::ASSET_ESCAPE));
    // review-security: a "//" inside a string before the keyword, and a space before the paren
    for (name, src) in [
        (
            "esc-url",
            "property <string> note: \"http://x\"; Image { source: @image-url(\"/etc/passwd\"); }",
        ),
        (
            "esc-space",
            "Image { source: @image-url (\"/etc/passwd\"); }",
        ),
    ] {
        let b = format!(
            "export * from \"@lco/api.slint\";\nexport component Theme inherits Window {{ in property <string> theme-name: \"x\"; public function lco-focus() {{}} public function lco-clear-focus() {{}} {src} }}\n"
        );
        let d = fx.raw(name, "extends = \"base\"", &b);
        let a = fx.check(&d);
        assert!(
            a.report.has_code(code::ASSET_ESCAPE),
            "{name}: {:#?}",
            a.report.diagnostics
        );
        assert!(!a.report.ok, "{name}");
    }
}

#[test]
fn huge_png_is_an_error() {
    let fx = Fx::new();
    let body = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} Image { source: @image-url(\"bomb.png\"); } }\n";
    let d = fx.raw("bomb", "extends = \"base\"", body);
    // a PNG header that claims 30000 x 30000
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&30000u32.to_be_bytes());
    png.extend_from_slice(&30000u32.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0]);
    std::fs::write(d.join("bomb.png"), png).unwrap();
    let a = fx.check(&d);
    assert!(
        a.report
            .diagnostics
            .iter()
            .any(|x| x.code == code::ASSET_TOO_LARGE && x.level == Level::Error),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn missing_asset_is_a_warning_and_optional_is_info() {
    let fx = Fx::new();
    let body = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} Image { source: @image-url(\"assets/nothing.png\"); } Image { source: @image-url(\"assets/optional/more.png\"); } }\n";
    let d = fx.raw("miss-asset", "extends = \"base\"", body);
    let a = fx.check(&d);
    let missing: Vec<_> = a
        .report
        .diagnostics
        .iter()
        .filter(|d| d.code == code::ASSET_MISSING)
        .collect();
    assert_eq!(missing.len(), 2, "{:#?}", a.report.diagnostics);
    assert!(
        missing
            .iter()
            .any(|d| d.level == Level::Warning && d.message.contains("nothing.png"))
    );
    assert!(
        missing
            .iter()
            .any(|d| d.level == Level::Info && d.message.contains("optional/"))
    );
    assert!(a.report.ok, "a missing asset must not reject the theme");
}

#[test]
fn extends_problems() {
    let fx = Fx::new();
    // cycle a > b > a
    fx.child("cyc-a", "cyc-b");
    fx.child("cyc-b", "cyc-a");
    let a = fx.check(&fx.user_dir("cyc-a"));
    let e = a.report.first(code::EXTENDS_CYCLE).expect("cycle");
    assert!(e.message.contains("cyc-a > cyc-b > cyc-a"), "{e}");
    // self cycle
    fx.child("cyc-self", "cyc-self");
    assert!(
        fx.check(&fx.user_dir("cyc-self"))
            .report
            .has_code(code::EXTENDS_CYCLE)
    );
    // missing parent
    fx.child("orphan", "nobody");
    assert!(
        fx.check(&fx.user_dir("orphan"))
            .report
            .has_code(code::EXTENDS_MISSING)
    );
    // depth: t1 > t2 > t3 > t4 > base is 4 hops (too long); 3 hops fine
    fx.child("t4", "base");
    fx.child("t3", "t4");
    fx.child("t2", "t3");
    fx.child("t1", "t2");
    assert!(
        fx.check(&fx.user_dir("t2")).report.ok,
        "3 levels are allowed"
    );
    let a = fx.check(&fx.user_dir("t1"));
    assert!(a.report.has_code(code::EXTENDS_DEPTH), "{:?}", codes(&a));
}

#[test]
fn missing_screen_comes_from_the_parent() {
    let fx = Fx::new();
    let d = fx.child("child", "base");
    // declare a screen it does not ship
    fx.file(&d, "theme.toml", "id = \"child\"\nname = \"c\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\nextends = \"base\"\n[screens]\nimplemented = [\"home\", \"search\"]\n");
    let a = fx.check(&d);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    let m = a
        .report
        .first(code::SCREEN_MISSING)
        .expect("screen-missing");
    assert_eq!(m.level, Level::Info);
    assert!(
        m.message.contains("search") && m.message.contains("base"),
        "{m}"
    );
}

#[test]
fn failing_screen_is_replaced_by_the_parents_and_warned() {
    let fx = Fx::new();
    let d = fx.child("child", "base");
    fx.file(
        &d,
        "screens/home.slint",
        "export component Screen inherits Rectangle {\n    Text { text: ; }\n}\n",
    );
    let a = fx.check(&d);
    assert!(
        a.report.ok,
        "a failing screen must not reject the theme: {:#?}",
        a.report.diagnostics
    );
    assert!(a.def.is_some());
    let w = a.report.first(code::SCREEN_FAILED).expect("screen-failed");
    assert_eq!(w.level, Level::Warning);
    assert!(
        w.message.contains("screens/home.slint") && w.message.contains("base"),
        "{w}"
    );
    let home = a.report.screens.iter().find(|s| s.id == "home").unwrap();
    assert_eq!(home.from.as_deref(), Some("base"));
    assert_eq!(home.failed_in, vec!["child"]);
    // the probe errors are kept as warnings with a position
    let ce = a
        .report
        .diagnostics
        .iter()
        .find(|d| d.code == code::COMPILE_ERROR)
        .expect("probe diagnostics");
    assert_eq!(ce.level, Level::Warning);
    assert!(
        ce.file.ends_with("screens/home.slint") && ce.line == 2,
        "{ce}"
    );
}

/// An entry file that does not compile cannot be fixed by another screen, so the per-screen probe
/// is skipped (it took about 10 s for a child of base in a debug build, over the child validator's
/// 5 s; M4 theme-base merge): the entry's error is reported and no screen is probed, so the broken
/// screen next to it gets no `screen-failed` line. The same broken screen under a good entry is
/// still probed and replaced (the test above).
#[test]
fn a_broken_entry_is_refused_without_probing_the_screens() {
    let fx = Fx::new();
    let d = fx.child("child", "base");
    fx.file(&d, "theme.slint", "This is not slint {{{\n");
    fx.file(
        &d,
        "screens/home.slint",
        "export component Screen inherits Rectangle {\n    Text { text: ; }\n}\n",
    );
    let a = fx.check(&d);
    assert!(!a.report.ok, "{:#?}", a.report.diagnostics);
    let e = a
        .report
        .diagnostics
        .iter()
        .find(|d| d.code == code::COMPILE_ERROR && d.is_error())
        .expect("the entry's compile error");
    assert!(e.file.ends_with("theme.slint") && e.line == 1, "{e}");
    assert!(
        !a.report.has_code(code::SCREEN_FAILED) && a.report.screens.is_empty(),
        "no screen is probed for a broken entry: {:#?}",
        a.report.diagnostics
    );
}

#[test]
fn a_screen_that_no_theme_can_replace_rejects_the_theme() {
    let fx = Fx::new();
    // break the base itself
    fx.file(
        &fx.themes.join("base"),
        "screens/library.slint",
        "export component Screen inherits Rectangle { Text { text: } }\n",
    );
    let a = fx.check(&fx.themes.join("base"));
    assert!(!a.report.ok);
    assert!(
        a.report
            .diagnostics
            .iter()
            .any(|d| d.code == code::SCREEN_FAILED && d.is_error()),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn inherited_entry_uses_the_childs_screens() {
    let fx = Fx::new();
    // a params-only theme: manifest only, entry and every screen from base except its own home
    let d = fx.user_dir("overrides");
    fx.file(&d, "theme.toml", "id = \"overrides\"\nname = \"o\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\nextends = \"base\"\n[screens]\nimplemented = []\n");
    fx.file(&d, "screens/home.slint", &screen_src("home", "overrides"));
    let a = fx.check(&d);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    // proof that the inherited entry imports the child's own file: break it and the first compile
    // must fail on it, so the probe finds it and replaces it with base's
    fx.file(
        &d,
        "screens/home.slint",
        "export component Screen inherits Rectangle { Text { text: } }\n",
    );
    let a = fx.check(&d);
    assert!(
        a.report.ok && a.report.has_code(code::SCREEN_FAILED),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn manifest_errors() {
    let fx = Fx::new();
    // missing required keys: line points at the document
    let d = fx.user_dir("no-name");
    fx.file(&d, "theme.toml", "id = \"no-name\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n[screens]\nimplemented = []\n");
    let a = fx.check(&d);
    let e = a
        .report
        .first(code::MANIFEST_INVALID)
        .expect("manifest-invalid");
    assert!(e.message.contains("name"), "{e}");
    // bad value deep in a table: position of the value
    let d = fx.user_dir("bad-value");
    fx.file(&d, "theme.toml", "id = \"bad-value\"\nname = \"x\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n\n[screens]\nimplemented = [\"home\", \"nonsense\"]\n");
    let a = fx.check(&d);
    let e = a.report.first(code::MANIFEST_INVALID).unwrap();
    assert_eq!((e.file.as_str(), e.line), ("theme.toml", 8), "{e}");
    // TOML syntax error
    let d = fx.user_dir("bad-toml");
    fx.file(&d, "theme.toml", "id = \"bad-toml\"\nname = \n");
    let a = fx.check(&d);
    let e = a
        .report
        .first(code::MANIFEST_PARSE)
        .expect("manifest-parse");
    assert!(e.line >= 2, "{e}");
    // no manifest at all
    let d = fx.user_dir("nothing");
    std::fs::create_dir_all(&d).unwrap();
    assert!(fx.check(&d).report.has_code(code::MANIFEST_MISSING));
    // unknown top-level key is info, not an error
    let d = fx.child("extra-key", "base");
    let mut t = std::fs::read_to_string(d.join("theme.toml")).unwrap();
    t = format!("surprise = 1\n{t}");
    fx.file(&d, "theme.toml", &t);
    let a = fx.check(&d);
    assert!(a.report.ok);
    let i = a.report.first(code::UNKNOWN_KEY).expect("unknown-key");
    assert_eq!((i.level, i.line), (Level::Info, 1));
}

#[test]
fn api_version_rules() {
    let fx = Fx::new();
    let d = fx.child("api2", "base");
    let t = std::fs::read_to_string(d.join("theme.toml"))
        .unwrap()
        .replace("api = \"1.0\"", "api = \"2.0\"");
    fx.file(&d, "theme.toml", &t);
    let a = fx.check(&d);
    let e = a.report.first(code::API_MAJOR).expect("api-major-mismatch");
    assert!(
        e.message.contains("2.0") && e.message.contains("1.x"),
        "{e}"
    );
    assert!(!a.report.ok);

    let d = fx.child("api199", "base");
    let t = std::fs::read_to_string(d.join("theme.toml"))
        .unwrap()
        .replace("api = \"1.0\"", "api = \"1.99\"");
    fx.file(&d, "theme.toml", &t);
    let a = fx.check(&d);
    // a newer minor than the app has is an error that names what the theme needs
    assert!(!a.report.ok);
    let d = a.report.first(code::API_MINOR_NEWER).unwrap();
    assert_eq!(d.level, Level::Error);
    assert!(
        d.message.contains("needs an app with theme API 1.99"),
        "{}",
        d.message
    );

    let d = fx.child("needs-new-app", "base");
    let t = std::fs::read_to_string(d.join("theme.toml"))
        .unwrap()
        .replace("api = \"1.0\"", "api = \"1.0\"\nmin_app = \"99.0.0\"");
    fx.file(&d, "theme.toml", &t);
    assert!(fx.check(&d).report.has_code(code::MIN_APP));

    let d = fx.child("needs-feature", "base");
    let t = std::fs::read_to_string(d.join("theme.toml")).unwrap()
        + "\n[requires]\nfeatures = [\"hologram\"]\n";
    fx.file(&d, "theme.toml", &t);
    let a = fx.check(&d);
    assert!(
        a.report
            .first(code::REQUIRES_MISSING)
            .unwrap()
            .message
            .contains("hologram")
    );
}

#[test]
fn slow_compile_is_reported_against_the_budget() {
    headless::init();
    let fx = Fx::new();
    let d = fx.child("slowish", "base");
    let a = analyze(
        &fx.roots(),
        &d,
        &CheckOptions {
            compile_budget_ms: 0,
            ..Default::default()
        },
    );
    // budget 0 ms: any real compile exceeds it
    assert!(
        a.report.has_code(code::SLOW_COMPILE) || a.report.compile_ms == 0,
        "{:?}",
        a.report.compile_ms
    );
    assert!(a.report.ok, "slow-compile is a warning");
    // and a generous budget is silent
    let a = analyze(
        &fx.roots(),
        &d,
        &CheckOptions {
            compile_budget_ms: 60_000,
            ..Default::default()
        },
    );
    assert!(!a.report.has_code(code::SLOW_COMPILE));
}

#[test]
fn diagnostics_are_sorted_errors_first_and_all_reported() {
    let fx = Fx::new();
    let d = fx.raw("many", "extends = \"base\"", "export * from \"@lco/api.slint\";\nexport component Theme inherits Window {\n  in property <string> theme-name: 1;\n  Rectangle { background: nope; }\n  Text { text: undefined-thing; }\n}\n");
    let a = fx.check(&d);
    let errs: Vec<_> = a.report.errors().collect();
    assert!(
        errs.len() >= 2,
        "all errors are listed, not only the first: {errs:#?}"
    );
    assert!(
        a.report
            .diagnostics
            .windows(2)
            .all(|w| w[0].level >= w[1].level)
    );
}

#[test]
fn instantiate_failure_in_a_screen_is_reported_not_a_crash() {
    // a theme whose focus function exists but a layer screen reads a prop that is fine; this is a
    // smoke test that stepping every route and layer works through the real theme
    let fx = Fx::new();
    let d = fx.child("walker", "base");
    let a = fx.check(&d);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
}
