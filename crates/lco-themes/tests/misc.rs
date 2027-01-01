//! API schema, scaffold, pack/install, vocabulary, CLI.
mod common;
use common::*;
use lco_themes::schema::ApiSchema;
use lco_themes::{headless, pack, scaffold, vocab};
use std::process::Command;

fn schema() -> ApiSchema {
    ApiSchema::load(&themes().join("lco/api.slint")).unwrap()
}

#[test]
fn the_shipped_api_reads_as_data() {
    let s = schema();
    assert_eq!(s.globals.len(), 63, "{:?}", s.global_names());
    for g in [
        "Updates",
        "Lco",
        "Motion",
        "Params",
        "ThemeStore",
        "Nav",
        "Library",
        "Presets",
        "Manage",
        "Rules",
        "Session",
        "Search",
        "TextEntry",
        "Actions",
        "Dialog",
        "Picker",
        "Toasts",
        "Forms",
        "Themes",
        "Extensions",
        "Input",
        "System",
        "Video",
        "Panels",
        "Achievements",
        "Stats",
        "Reader",
        "Attract",
        "Online",
        "Artwork",
        "LogoPlaces",
        "Decks",
        "Saves",
        "Music",
        "Channels",
        "Profile",
        "Avatar",
        "Creations",
        "Intro",
        "Intros",
        "Pads",
        "Frames",
        "Modes",
        "PadTest",
        "GuidePages",
        "Calibration",
        "GamePage",
        "Scenery",
        "WideCovers",
        "LogoEditor",
        "Blanks",
        "Browser",
        "GuideMenu",
        "Tokens",
        "Shaders",
        "Downloads",
        "Nexus",
        "Captures",
        "Gallery",
        "ModList",
        "ModsMenu",
        "Backups",
        "Friends",
        "Updates",
    ] {
        assert!(s.global(g).is_some(), "global {g}");
    }
    assert_eq!(
        (s.api_major, s.api_minor),
        (vocab::API_MAJOR, vocab::API_MINOR),
        "app API version equals the file's"
    );
    let game = &s.structs["Game"];
    assert!(
        game.fields.iter().any(|(n, _)| n == "key")
            && game.fields.iter().any(|(n, _)| n == "sort-name")
    );
    assert_eq!(s.prop_type("Library", "games").unwrap().name(), "[Game]");
    assert_eq!(
        s.prop_type("Library", "selected").unwrap().name(),
        "GameDetail"
    );
    assert!(
        s.global("Nav")
            .unwrap()
            .callbacks
            .contains(&"go".to_string())
    );
    assert!(
        s.global("Motion")
            .unwrap()
            .functions
            .contains(&"dur".to_string())
    );
}

fn kebab(n: &str) -> String {
    let mut o = String::new();
    for (i, c) in n.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                o.push('-');
            }
            o.push(c.to_ascii_lowercase());
        } else {
            o.push(c);
        }
    }
    o
}

#[test]
fn blanks_has_an_out_property_for_every_struct_of_the_api() {
    let s = schema();
    let blanks = s.global("Blanks").expect("Blanks");
    let have: std::collections::BTreeSet<&str> =
        blanks.props.iter().map(|p| p.name.as_str()).collect();
    let missing: Vec<String> = s
        .structs
        .keys()
        .map(|n| kebab(n))
        .filter(|k| !have.contains(k.as_str()))
        .collect();
    assert!(missing.is_empty(), "Blanks lacks: {missing:?}");
    let want: std::collections::BTreeSet<String> = s.structs.keys().map(|n| kebab(n)).collect();
    let extra: Vec<&&str> = have.iter().filter(|k| !want.contains(**k)).collect();
    assert!(extra.is_empty(), "Blanks has no struct for: {extra:?}");
}

#[test]
fn the_mock_answers_every_1_17_member() {
    // Only a presence check: the text of populate.rs must name every member; it does not read a value back from the mock.
    let s = schema();
    let src: String = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mock/populate.rs"),
    )
    .unwrap()
    .split_whitespace()
    .collect();
    let mut missing = vec![];
    for g in [
        "GamePage",
        "Scenery",
        "WideCovers",
        "LogoEditor",
        "GuideMenu",
    ] {
        for p in &s.global(g).unwrap().props {
            if !src.contains(&format!("\"{g}\",\"{}\"", p.name)) {
                missing.push(format!("{g}.{}", p.name));
            }
        }
    }
    for p in ["preview-key", "preview-id"] {
        if !src.contains(&format!("\"Params\",\"{p}\"")) {
            missing.push(format!("Params.{p}"));
        }
    }
    assert!(missing.is_empty(), "the mock never sets: {missing:?}");
}

#[test]
fn the_mock_answers_every_1_18_member() {
    // Only a presence check, as for 1.17: the text of populate.rs must name every in property of `Browser`.
    let s = schema();
    let src: String = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mock/populate.rs"),
    )
    .unwrap()
    .split_whitespace()
    .collect();
    let missing: Vec<String> = s
        .global("Browser")
        .unwrap()
        .props
        .iter()
        .filter(|p| p.dir.starts_with("in"))
        .filter(|p| !src.contains(&format!("\"Browser\",\"{}\"", p.name)))
        .map(|p| format!("Browser.{}", p.name))
        .collect();
    assert!(missing.is_empty(), "the mock never sets: {missing:?}");
}

#[test]
fn every_struct_builds_with_defaults() {
    let s = schema();
    headless::init();
    for name in s.structs.keys() {
        let v = s
            .row(name)
            .try_build()
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(matches!(v, slint_interpreter::Value::Struct(_)));
    }
}

#[test]
fn a_wrong_field_is_named_not_swallowed() {
    let s = schema();
    let e = s.row("Game").set("nme", "x").try_build().unwrap_err();
    assert!(
        e[0].contains("Game.nme") && e[0].contains("no such field"),
        "{e:?}"
    );
    let e = s
        .row("Game")
        .set("favourite", "yes")
        .try_build()
        .unwrap_err();
    assert!(
        e[0].contains("Game.favourite") && e[0].contains("expected bool"),
        "{e:?}"
    );
    let e = s.row("Nope").try_build().unwrap_err();
    assert!(e[0].contains("unknown struct"));
    let r = std::panic::catch_unwind(|| schema().row("Game").set("bogus", 1).build());
    assert!(r.is_err());
}

/// The theme the mock tests run against: NXE, which ships with the repo and reads every global of
/// the contract (the old `base` it replaces went with the Hub).
fn widgets_instance() -> slint_interpreter::ComponentInstance {
    headless::init();
    let roots = lco_themes::discovery::ThemeRoots::new(vec![themes(), repo().join("nxe")]);
    let a = lco_themes::analyze::analyze(&roots, &repo().join("nxe/nxe"), &Default::default());
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    a.def.unwrap().create().unwrap()
}

#[test]
fn every_global_property_is_set_by_the_mock_and_accepted() {
    // the interpreter rejects a struct value with a wrong or missing field: this is the "populate
    // every global" test of spec 9.2 item 4 for the mock driver's data
    let inst = widgets_instance();
    for case in lco_themes::mock::MockCase::every() {
        let app = lco_themes::mock::MockApp::new(std::rc::Rc::new(schema()), case);
        app.wire(&inst);
        // the data of every page too (validator step 9 visits them), not only the first one
        walk_pages(&app, &inst, |_| {});
        assert_eq!(app.set_errors(), Vec::<String>::new(), "{case:?}");
    }
    // and the properties it fills cover the contract: read back every `in` property that has data
    let s = schema();
    let mut untouched = vec![];
    for g in &s.globals {
        for p in g.props.iter().filter(|p| p.dir.starts_with("in")) {
            if inst.get_global_property(&g.name, &p.name).is_err() {
                untouched.push(format!("{}.{}", g.name, p.name));
            }
        }
    }
    assert!(
        untouched.is_empty(),
        "properties the interpreter cannot read: {untouched:?}"
    );
}

/// The pages a golden state or validator step 9 shows (spec 10.3): every route, every layer over
/// the library, the organizer and rule-editor params of `categories`, the text-entry owners, the
/// five Properties pages and a focus on the second row of each list. `seen` runs after each one.
fn walk_pages(
    app: &lco_themes::mock::MockApp,
    inst: &slint_interpreter::ComponentInstance,
    mut seen: impl FnMut(&str),
) {
    for r in vocab::ROUTES {
        app.set_route(r, "none");
        let _ = app.set_focus("1");
        seen(r);
    }
    for l in vocab::LAYERS {
        app.set_route("library", l);
        let _ = app.set_focus("1");
        seen(l);
    }
    for p in [
        "organizer:tags",
        "organizer:statuses",
        "organizer:fields",
        "rules:new",
        "rules:pl1",
    ] {
        app.set_page("categories", p, "none", "");
        let _ = app.set_focus("1");
        seen(p);
    }
    for o in [
        "create:category",
        "create:tag",
        "rename:cat1",
        "field-options",
        "rules-limit",
        "form:args",
    ] {
        app.set_page("categories", "", "text-entry", o);
        seen(o);
    }
    app.set_page("properties", "g1-0000000000000000", "none", "");
    for p in ["launch", "runner", "system", "advanced", "organize"] {
        inst.invoke_global(
            "Forms",
            "set-page-id",
            &[slint_interpreter::Value::String(p.into())],
        )
        .unwrap();
        seen(p);
    }
    app.set_route("home", "none");
}

/// `in` properties the mock may leave at their default, and why. Everything else must be set.
const MOCK_ALLOW: &[(&str, &str)] = &[
    (
        "Params.items",
        "written by params::apply from the theme's manifest, not by the data mock",
    ),
    ("Params.revision", "written by params::apply"),
    ("Params.variant", "written by params::apply"),
    ("Params.palette", "written by params::apply"),
    ("Params.font-scale", "written by params::apply"),
    (
        "Themes.variant-id",
        "owned by the app's theme picker (hub), not by library data",
    ),
    ("Themes.palette-id", "owned by the app's theme picker (hub)"),
    ("Themes.palettes", "owned by the app's theme picker (hub)"),
    ("Themes.font-scale", "owned by the app's theme picker (hub)"),
    (
        "Themes.motion-scale",
        "owned by the app's theme picker (hub)",
    ),
];

/// Struct members the mock still leaves at their default (r27-CD-1, remainder: the mock gets
/// them case by case; a new member of the contract must be written by the mock, not added here).
/// as-of-s, has-hero-blur and tile-generated are written now.
const STRUCT_ALLOW: &[&str] = &[
    "AchievementItem.icon",
    "AchievementItem.has-icon",
    "AchievementItem.hidden",
    "AchievementItem.points",
    "AchievementItem.icon-locked",
    "AchievementItem.has-icon-locked",
    "AchievementItem.group",
    "ActionItem.icon",
    "ActionItem.danger",
    "Badge.icon",
    "Collection.covers",
    "Collection.icon",
    "ExtensionInfo.author",
    "ExtensionInfo.summary",
    "ExtensionInfo.bundled",
    "ExtensionInfo.error",
    "ExtensionInfo.permissions",
    "ExtensionInfo.attention",
    "Field.color",
    "Field.has-color",
    "Field.icon",
    "Field.order",
    "Field.stale",
    "Field.overridden",
    "Field.url",
    "Field.items",
    "Field.raw",
    "Form.errors",
    "FormRow.unit",
    "FormRow.route",
    "FormRow.badge",
    "FormRow.danger",
    "Game.icon",
    "Game.has-icon",
    "GameDetail.versions",
    "GameDetail.shots",
    "MediaItem.role",
    "MediaItem.image",
    "MediaItem.aspect",
    "MediaItem.credit",
    "MediaItem.has",
    "MediaSet.logo",
    "MediaSet.banner",
    "MediaSet.icon",
    "MediaSet.has-logo",
    "MediaSet.has-banner",
    "MediaSet.has-icon",
    "MediaSet.credit",
    "MediaSet.extra",
    "NavRoot.params",
    "NavRoot.icon",
    "NavRoot.badge",
    "Panel.source",
    "PanelRow.num",
    "PanelRow.max",
    "PanelRow.image",
    "PanelRow.icon",
    "PanelRow.color",
    "PanelRow.has-color",
    "Param.key",
    "Param.kind",
    "Param.text",
    "Param.num",
    "Param.flag",
    "Param.color",
    "Section.subtitle",
    "Section.more",
    "SplashInfo.key",
    "SplashInfo.art",
    "SplashInfo.has-art",
    "SplashInfo.logo",
    "SplashInfo.has-logo",
    "StatSeries.color",
    "ThemeInfo.license",
    "ThemeInfo.preview",
    "ThemeInfo.has-preview",
    "ThemeInfo.problems",
    "ThemeInfo.user",
    "ThemeInfo.extends",
    "ThemeInfo.palettes",
    "ThemeInfo.has-params",
    "ToastItem.icon",
];

#[test]
fn the_mock_sets_every_in_property_of_the_contract_except_a_listed_few() {
    // r9-TH-8: a property the mock leaves alone reads 0 or empty in every test and in step 9 of
    // the validator, so a theme that breaks on real data there is judged valid
    let inst = widgets_instance();
    let app = lco_themes::mock::MockApp::new(
        std::rc::Rc::new(schema()),
        lco_themes::mock::MockCase::Normal,
    );
    app.wire(&inst);
    let touched = app.touched();
    let mut missing = vec![];
    for g in &schema().globals {
        for p in g.props.iter().filter(|p| p.dir.starts_with("in")) {
            let name = format!("{}.{}", g.name, p.name);
            if !touched.contains(&name) && !MOCK_ALLOW.iter().any(|(n, _)| *n == name) {
                missing.push(name);
            }
        }
    }
    assert!(missing.is_empty(), "the mock never sets: {missing:#?}");
    for (n, why) in MOCK_ALLOW {
        assert!(
            !why.is_empty() && !touched.contains(*n),
            "stale allow-list entry {n}"
        );
    }
}

#[test]
fn the_mock_writes_every_struct_member_of_the_contract_in_some_case() {
    // r27-CD-1: a member left at its default (as-of-s 0 = 1970, has-hero-blur false) hides what a
    // theme does with it from every test and from step 9 of the validator
    let inst = widgets_instance();
    for case in lco_themes::mock::MockCase::every() {
        let app = lco_themes::mock::MockApp::new(std::rc::Rc::new(schema()), case);
        app.wire(&inst);
        // validator step 9 shows every route and layer: a member written on one of them (the
        // Properties form's pairs, the add-to-category counts) is seen there
        walk_pages(&app, &inst, |_| {});
    }
    let set = lco_themes::schema::struct_fields_set();
    let mut missing = vec![];
    for (name, def) in &schema().structs {
        for (f, _) in &def.fields {
            let n = format!("{name}.{f}");
            if !set.contains(&n) && !STRUCT_ALLOW.contains(&n.as_str()) {
                missing.push(n);
            }
        }
    }
    assert!(missing.is_empty(), "the mock never writes: {missing:#?}");
    // the allow-list shrinks: an entry the mock now writes must be removed
    let stale: Vec<_> = STRUCT_ALLOW.iter().filter(|n| set.contains(**n)).collect();
    assert!(stale.is_empty(), "stale allow-list entries: {stale:?}");
}

#[test]
fn scaffold_makes_a_valid_theme_that_extends_base() {
    let fx = Fx::new();
    let d =
        scaffold::write_new(&fx.user, "my-theme", Some("base"), &fx.themes.join("lco")).unwrap();
    for f in ["theme.toml", "theme.slint", "README.md"] {
        assert!(d.join(f).is_file(), "{f}");
    }
    let a = fx.check(&d);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    assert_eq!(a.report.chain, vec!["my-theme", "base"]);
    assert!(
        scaffold::write_new(&fx.user, "my-theme", Some("base"), &fx.themes.join("lco")).is_err(),
        "never overwrites"
    );
    assert!(scaffold::write_new(&fx.user, "Bad Id", None, &fx.themes.join("lco")).is_err());
    assert!(scaffold::write_new(&fx.user, "../evil", None, &fx.themes.join("lco")).is_err());
}

#[test]
fn a_standalone_scaffold_checks_and_a_bad_parent_is_refused() {
    let fx = Fx::new();
    let lib = fx.themes.join("lco");
    let d = scaffold::write_new(&fx.user, "my-own", None, &lib).unwrap();
    assert!(d.join("theme.toml").is_file());
    let a = fx.check(&d);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    assert_eq!(a.report.chain[0], "my-own");
    for bad in ["Bad Id", "../x", "other-theme"] {
        let e = scaffold::write_new(&fx.user, "my-two", Some(bad), &lib).unwrap_err();
        assert!(format!("{e}").contains("extend"), "{bad}: {e}");
        assert!(
            !fx.user.join("my-two").exists(),
            "{bad}: nothing is left behind"
        );
    }
}

#[test]
fn pack_and_install_round_trip() {
    let fx = Fx::new();
    let d = fx.child("shareable", "base");
    fx.file(&d, "assets/images/pic.png", "not really a png");
    let pkg = fx.tmp.path().join("shareable.lcotheme");
    pack::pack(&d, &pkg).unwrap();
    let dest = fx.tmp.path().join("installed");
    headless::init();
    let roots = fx.roots().with_extra(dest.clone());
    let id = pack::install(&pkg, &dest, |tmp| {
        let r = lco_themes::analyze::analyze(&roots, tmp, &Default::default()).report;
        r.errors().map(|d| d.to_string()).collect()
    })
    .unwrap();
    assert_eq!(id, "shareable");
    assert!(
        dest.join("shareable/theme.toml").is_file()
            && dest.join("shareable/assets/images/pic.png").is_file()
    );
    assert!(
        pack::install(&pkg, &dest, |_| vec![]).is_err(),
        "no silent overwrite"
    );
    // a package that does not validate is not installed and leaves nothing behind
    let bad = fx.user_dir("bad-pack");
    fx.file(&bad, "theme.toml", "id = \"bad-pack\"\nname = \"x\"\nversion = \"1.0.0\"\napi = \"1.0\"\nentry = \"theme.slint\"\nextends = \"base\"\n[screens]\nimplemented = []\n");
    fx.file(&bad, "theme.slint", "garbage");
    let pkg2 = fx.tmp.path().join("bad.lcotheme");
    pack::pack(&bad, &pkg2).unwrap();
    let r = pack::install(&pkg2, &dest, |tmp| {
        let r = lco_themes::analyze::analyze(&roots, tmp, &Default::default()).report;
        r.errors().map(|d| d.to_string()).collect()
    });
    assert!(r.is_err());
    assert!(!dest.join("bad-pack").exists());
    assert_eq!(
        std::fs::read_dir(&dest).unwrap().count(),
        1,
        "no temp folder left behind"
    );
}

#[test]
fn unpack_rejects_path_traversal() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("evil.lcotheme");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&f).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("theme.toml", o).unwrap();
    z.write_all(b"id = \"x\"").unwrap();
    z.start_file("../../escaped.txt", o).unwrap();
    z.write_all(b"pwned").unwrap();
    z.finish().unwrap();
    let dest = tmp.path().join("out/dest");
    assert!(pack::unpack(&f, &dest).is_err());
    assert!(!tmp.path().join("escaped.txt").exists());
    // pack refuses a folder without a manifest
    assert!(pack::pack(tmp.path(), &tmp.path().join("x.lcotheme")).is_err());
}

#[test]
fn the_cli_commands_work_end_to_end() {
    let fx = Fx::new();
    let common = |c: &mut Command| {
        c.args([
            "--builtin",
            fx.themes.to_str().unwrap(),
            "--user",
            fx.user.to_str().unwrap(),
        ]);
    };
    // new
    let mut c = cli();
    c.args([
        "new",
        "cli-made",
        "--extends",
        "base",
        "--into",
        fx.user.to_str().unwrap(),
    ]);
    common(&mut c);
    let o = c.output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // check: human output, exit 0
    let mut c = cli();
    c.args(["check", fx.user_dir("cli-made").to_str().unwrap()]);
    common(&mut c);
    let o = c.output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(String::from_utf8_lossy(&o.stdout).contains("cli-made: ok"));
    // break it: exit 1 and the message names file:line:col and the code
    std::fs::write(
        fx.user_dir("cli-made").join("theme.slint"),
        "export component Theme inherits Window {\n  Text { text: } \n}\n",
    )
    .unwrap();
    let mut c = cli();
    c.args(["check", fx.user_dir("cli-made").to_str().unwrap()]);
    common(&mut c);
    let o = c.output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(
        out.contains("cli-made/theme.slint:2:") && out.contains("[compile-error]"),
        "{out}"
    );
    // pack refuses it
    let mut c = cli();
    c.args([
        "pack",
        fx.user_dir("cli-made").to_str().unwrap(),
        "-o",
        fx.tmp.path().join("x.lcotheme").to_str().unwrap(),
    ]);
    common(&mut c);
    assert_eq!(c.output().unwrap().status.code(), Some(1));
    // list, screens, schema
    let mut c = cli();
    c.arg("list");
    common(&mut c);
    let o = c.output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("base") && out.contains("cli-made") && out.contains("FAILED"),
        "{out}"
    );
    let o = cli().arg("screens").output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&o.stdout).lines().count(),
        vocab::screen_ids().count()
    );
    let o = cli().arg("schema").output().unwrap();
    assert!(serde_json::from_slice::<serde_json::Value>(&o.stdout).is_ok());
    assert_eq!(cli().output().unwrap().status.code(), Some(2));
}

#[test]
fn diagnostics_print_in_the_documented_format() {
    use lco_themes::diag::{Diagnostic, code};
    let d = Diagnostic::error(code::COMPILE_ERROR, "ps5", "boom").at("screens/home.slint", 12, 4);
    assert_eq!(
        d.to_string(),
        "ps5/screens/home.slint:12:4: error: boom [compile-error]"
    );
    let d = Diagnostic::warning(
        code::SLOW_COMPILE,
        "ps5",
        "compile took 300 ms (budget 150)",
    );
    assert_eq!(
        d.to_string(),
        "ps5: warning: compile took 300 ms (budget 150) [slow-compile]"
    );
}

#[test]
fn vocabulary_matches_the_manifest_schema_enum() {
    let schema: serde_json::Value =
        serde_json::from_str(lco_themes::manifest::SCHEMA_JSON).unwrap();
    let en: Vec<String> = schema["$defs"]["routeId"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let mine: Vec<String> = vocab::screen_ids().map(String::from).collect();
    let mut a = en.clone();
    let mut b = mine.clone();
    a.sort();
    b.sort();
    assert_eq!(a, b);
    assert_eq!(vocab::pascal("add-to-category"), "AddToCategory");
}

// `no_theme_id_literal_in_engine_sources` (spec 9.5) became `theme_no_look_id_in_rust` in phase6a.rs
// (phase 6a): every crate's src/, eight ids.
