//! Validation fixes of hardening round 2 (analyze.rs).
mod common;
use common::*;
use lco_themes::diag::{Level, code};

#[test]
fn an_absolute_import_inside_a_screen_is_an_error_not_a_screen_failed_warning() {
    // r9-TL-4: the screen is replaced by the parent's, so the second compile is clean and the
    // escape used to vanish
    let fx = Fx::new();
    let d = fx.child("esc-screen", "base");
    let secret = fx.tmp.path().join("secret.slint");
    std::fs::write(&secret, "export component Evil inherits Rectangle {}\n").unwrap();
    fx.file(
        &d,
        "screens/home.slint",
        &format!(
            "import {{ Evil }} from \"{}\";\nexport component Screen inherits Rectangle {{ Evil {{ }} }}\n",
            secret.display()
        ),
    );
    let a = fx.check(&d);
    let e = a
        .report
        .first(code::IMPORT_ESCAPE)
        .unwrap_or_else(|| panic!("{:#?}", a.report.diagnostics));
    assert_eq!(e.level, Level::Error, "{e}");
    assert!(!a.report.ok);
}

#[test]
fn a_parent_that_needs_a_newer_app_fails_the_child_and_names_the_parent() {
    // r9-TL-10
    let fx = Fx::new();
    fx.raw(
        "par",
        "extends = \"base\"\nmin_app = \"99.0.0\"",
        &entry_src("par"),
    );
    let d = fx.child("kid", "par");
    let a = fx.check(&d);
    let e = a
        .report
        .first(code::MIN_APP)
        .unwrap_or_else(|| panic!("{:#?}", a.report.diagnostics));
    assert!(e.message.contains("par"), "{e}");
    assert!(!a.report.ok);
}

#[test]
fn a_redeclared_contract_global_with_a_wrong_signature_is_an_error() {
    // r9-TL-11: a copy of Actions with the same properties and callback names but another
    // signature passed the old checks (they compare names and property types only)
    let fx = Fx::new();
    let api = std::fs::read_to_string(themes().join("lco/api.slint")).unwrap();
    let start = api.find("export global Actions {").unwrap();
    let end = start + api[start..].find("\n}\n").unwrap() + 3;
    let copy = api[start..end].replace("callback invoke(string, string);", "callback invoke(int);");
    assert!(copy.contains("callback invoke(int);"));
    let src = format!(
        "import {{ ActionItem }} from \"@lco/api.slint\";\n\
         export * from \"@lco/api.slint\";\n{copy}\n\
         export component Theme inherits Window {{ in property <string> theme-name: \"x\"; public function lco-focus() {{}} public function lco-clear-focus() {{}} }}\n"
    );
    let d = fx.raw("fake-actions", "extends = \"base\"", &src);
    let a = fx.check(&d);
    assert!(!a.report.ok, "{:#?}", a.report.diagnostics);
    assert!(
        a.report
            .diagnostics
            .iter()
            .any(|d| d.is_error() && d.message.contains("global 'Actions'")),
        "{:#?}",
        a.report.diagnostics
    );
    // the same text in a comment or a string is not a declaration
    assert!(
        lco_themes::analyze::scan_global_decls("// global Actions {}\nx: \"global Actions\";")
            .is_empty()
    );
    assert_eq!(
        lco_themes::analyze::scan_global_decls("export global Mine { }")[0].1,
        "Mine"
    );
}

#[test]
fn a_typo_inside_a_table_is_an_unknown_key_info_and_strict_fails_on_it() {
    // r9-TL-9
    let text = "id = \"tt\"\nname = \"t\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n[screens]\nimplemented = []\n\
        [nav]\naccept_extension_rootz = true\n[[nav.roots]]\nid = \"home\"\nlable = \"Home\"\nlabel = \"Home\"\nroute = \"home\"\n";
    let p = lco_themes::manifest::parse_text(text, "tt", "tt");
    assert!(p.manifest.is_some(), "{:?}", p.diags);
    let keys: Vec<String> = p
        .diags
        .iter()
        .filter(|d| d.code == code::UNKNOWN_KEY)
        .map(|d| d.message.clone())
        .collect();
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert!(
        keys.iter()
            .any(|k| k.contains("nav.accept_extension_rootz"))
    );
    assert!(keys.iter().any(|k| k.contains("nav.roots.0.lable")));
    // a free-form map (palette values) is never flagged
    let ok = "id = \"tt\"\nname = \"t\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n[screens]\nimplemented = []\n\
        [[palette]]\nid = \"a\"\nlabel = \"A\"\nvalues = { whatever = \"#fff\" }\n";
    let p = lco_themes::manifest::parse_text(ok, "tt", "tt");
    assert!(
        p.diags.iter().all(|d| d.code != code::UNKNOWN_KEY),
        "{:?}",
        p.diags
    );
}

#[test]
fn check_strict_exits_3_on_an_unknown_key_and_0_without_strict() {
    let fx = Fx::new();
    let d = fx.child("typo", "base");
    let mut t = std::fs::read_to_string(d.join("theme.toml")).unwrap();
    t.push_str("\n[nav]\naccept_extension_rootz = true\n");
    std::fs::write(d.join("theme.toml"), t).unwrap();
    let run = |strict: bool| {
        let mut c = cli();
        c.env_remove("LCO_THEMES_DIR")
            .env_remove("LCO_BUILTIN_THEMES")
            .env_remove("LCO_TEST_MODE");
        c.args([
            "check",
            d.to_str().unwrap(),
            "--quick",
            "--builtin",
            fx.themes.to_str().unwrap(),
            "--user",
            fx.user.to_str().unwrap(),
        ]);
        if strict {
            c.arg("--strict");
        }
        let o = c.output().unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).to_string(),
        )
    };
    let (code0, out0) = run(false);
    assert_eq!(code0, Some(0), "{out0}");
    let (code3, out3) = run(true);
    assert_eq!(code3, Some(3), "{out3}");
}

#[test]
fn an_experimental_feature_fails_the_same_with_and_without_the_cargo_env() {
    // r9-TH-10: `.cargo/config.toml` enables component-container for cargo runs only
    let fx = Fx::new();
    let src = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} ComponentContainer { } }\n";
    let d = fx.raw("exp-feature", "extends = \"base\"", src);
    let run = |env: Option<&str>| {
        let mut c = cli();
        c.env_remove("LCO_THEMES_DIR")
            .env_remove("LCO_BUILTIN_THEMES")
            .env_remove("LCO_TEST_MODE");
        match env {
            Some(v) => c.env("SLINT_ENABLE_EXPERIMENTAL_FEATURES", v),
            None => c.env_remove("SLINT_ENABLE_EXPERIMENTAL_FEATURES"),
        };
        c.args([
            "check",
            d.to_str().unwrap(),
            "--quick",
            "--builtin",
            fx.themes.to_str().unwrap(),
            "--user",
            fx.user.to_str().unwrap(),
        ]);
        let o = c.output().unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).to_string(),
        )
    };
    let with = run(Some("component-container"));
    let without = run(None);
    assert_eq!(with.0, Some(1), "{}", with.1);
    assert_eq!(without.0, Some(1), "{}", without.1);
    let errors = |t: &str| {
        t.lines()
            .filter(|l| l.contains("error:"))
            .map(String::from)
            .collect::<Vec<_>>()
    };
    assert!(
        errors(&with.1).iter().any(|l| l.contains("experimental")),
        "{}",
        with.1
    );
    assert_eq!(
        errors(&with.1),
        errors(&without.1),
        "the same errors in both"
    );
}

#[test]
fn an_image_format_the_build_cannot_load_is_a_warning() {
    // r9-TH-11: Slint's image-default-formats is off, so only PNG, JPEG and SVG load
    let fx = Fx::new();
    let body = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} Image { source: @image-url(\"pic.webp\"); } }\n";
    let d = fx.raw("webp-theme", "extends = \"base\"", body);
    std::fs::write(d.join("pic.webp"), b"RIFF\0\0\0\0WEBPVP8 ").unwrap();
    let a = fx.check(&d);
    let w = a
        .report
        .first(code::IMAGE_FORMAT)
        .unwrap_or_else(|| panic!("{:#?}", a.report.diagnostics));
    assert_eq!(w.level, Level::Warning);
    assert!(w.message.contains("pic.webp"));
}

#[test]
fn a_nav_root_the_app_cannot_reach_is_a_warning() {
    // RV-API-2b
    let text = "id = \"tt\"\nname = \"t\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\n[screens]\nimplemented = []\n\
        [[nav.roots]]\nid = \"h\"\nlabel = \"Home\"\nroute = \"home\"\n[[nav.roots]]\nid = \"s\"\nlabel = \"Stats\"\nroute = \"stats\"\n";
    let p = lco_themes::manifest::parse_text(text, "tt", "tt");
    assert!(p.manifest.is_some(), "{:?}", p.diags);
    let w: Vec<_> = p
        .diags
        .iter()
        .filter(|d| d.code == code::NAV_ROOT_UNREACHABLE)
        .collect();
    assert_eq!(w.len(), 1, "{:?}", p.diags);
    assert_eq!(w[0].level, Level::Warning);
    assert!(w[0].message.contains("'stats'"), "{}", w[0].message);
}
