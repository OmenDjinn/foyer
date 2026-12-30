//! API 1.9, part A: the per-member gate (`api-member-newer`), the new feature names, the new
//! `theme.toml` keys and the checks of `[overlay]`, `[[slot]]`, `[[tip]]`, `[tokens]` and `Params.*-of`.
mod common;
use common::*;
use lco_themes::diag::{Diagnostic, code};
use lco_themes::gate::MemberVersions;
use lco_themes::vocab;
use std::path::PathBuf;

/// A child of the fixture base with the given api, extra manifest tables and extra files.
fn theme(fx: &Fx, id: &str, api: &str, extra: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = fx.user_dir(id);
    fx.file(
        &d,
        "theme.toml",
        &format!(
            "id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\napi = \"{api}\"\nentry = \"theme.slint\"\nextends = \"base\"\n{screens}{extra}",
            screens = if extra.contains("[screens]") { "" } else { "\n[screens]\nimplemented = []\n" },
        ),
    );
    fx.file(&d, "theme.slint", &entry_src(id));
    for (rel, text) in files {
        fx.file(&d, rel, text);
    }
    d
}

fn diags(fx: &Fx, d: &std::path::Path) -> Vec<Diagnostic> {
    fx.check(d).report.diagnostics
}

fn with<'a>(ds: &'a [Diagnostic], c: &str) -> Vec<&'a Diagnostic> {
    ds.iter().filter(|d| d.code == c).collect()
}

const USES_OVERLAY: &str = "import { Lco } from \"@lco/api.slint\";\nexport component Extra inherits Rectangle {\n    property <bool> o: Lco.overlay;\n}\n";
const USES_TOKENS: &str = "import { Tokens } from \"@lco/api.slint\";\nexport component Extra inherits Rectangle {\n    background: Tokens.surface;\n}\n";
const USES_CHANNELS: &str = "import { Channels } from \"@lco/api.slint\";\nexport component Extra inherits Rectangle {\n    public function go() { Channels.front(0); }\n}\n";

#[test]
fn a_1_8_theme_that_uses_a_1_9_member_gets_the_warning() {
    let fx = Fx::new();
    let d = theme(
        &fx,
        "old-overlay",
        "1.8",
        "",
        &[("extra.slint", USES_OVERLAY)],
    );
    let ds = diags(&fx, &d);
    let w = with(&ds, code::API_MEMBER_NEWER);
    assert_eq!(w.len(), 1, "{ds:#?}");
    let m = &w[0].message;
    assert!(
        m.contains("Lco.overlay") && m.contains("1.9") && m.contains("1.8"),
        "{m}"
    );
    assert_eq!(w[0].file, "extra.slint");
    assert!(w[0].line >= 1);

    let d = theme(
        &fx,
        "old-tokens",
        "1.8",
        "",
        &[("extra.slint", USES_TOKENS)],
    );
    let ds = diags(&fx, &d);
    let w = with(&ds, code::API_MEMBER_NEWER);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(
        w[0].message.contains("Tokens") && w[0].message.contains("1.9"),
        "{}",
        w[0].message
    );
}

#[test]
fn a_1_9_theme_does_not_get_it_and_a_1_8_member_in_a_1_8_theme_neither() {
    let fx = Fx::new();
    let d = theme(
        &fx,
        "new-overlay",
        "1.9",
        "",
        &[("extra.slint", USES_OVERLAY)],
    );
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::API_MEMBER_NEWER).is_empty(), "{ds:#?}");
    let d = theme(
        &fx,
        "new-tokens",
        "1.9",
        "",
        &[("extra.slint", USES_TOKENS)],
    );
    assert!(with(&diags(&fx, &d), code::API_MEMBER_NEWER).is_empty());
    // Channels.front is 1.8
    let d = theme(&fx, "ok-18", "1.8", "", &[("extra.slint", USES_CHANNELS)]);
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::API_MEMBER_NEWER).is_empty(), "{ds:#?}");
    // ... and warns in a 1.7 theme, naming 1.8
    let d = theme(&fx, "old-17", "1.7", "", &[("extra.slint", USES_CHANNELS)]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::API_MEMBER_NEWER);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(
        w[0].message.contains("1.8") && w[0].message.contains("1.7"),
        "{}",
        w[0].message
    );
    // a comment or a string that names a member is not a use
    let quiet = "// Lco.overlay is 1.9\nexport component Extra inherits Rectangle { property <string> s: \"Lco.overlay\"; }\n";
    let d = theme(&fx, "quiet", "1.8", "", &[("extra.slint", quiet)]);
    assert!(with(&diags(&fx, &d), code::API_MEMBER_NEWER).is_empty());
}

#[test]
fn the_member_versions_come_from_the_snapshots_and_the_newest_minor_from_api_slint() {
    let api = vocab::API_MINOR;
    let v = MemberVersions::load(&themes().join("lco/api.slint")).expect("api.slint");
    // the oldest snapshot is 1.0; 1.6, 1.8, 1.9, 1.10, 1.11, 1.12, 1.13, 1.14, 1.15, 1.17, 1.18 and 1.19 each added members
    // (1.16 adds nothing); each but 1.19 has its own snapshot
    assert_eq!(v.member("Lco", "asset"), Some(0));
    assert_eq!(v.member("Channels", "front"), Some(8));
    assert_eq!(v.member("Lco", "overlay"), Some(9.min(api)));
    assert_eq!(v.member("Pads", "identify"), Some(10.min(api)));
    // 1.11 to 1.14 have their own snapshots (_golden-api111 holds the 1.11 surface, _golden-api112 the 1.12 one,
    // _golden-api113 the 1.13 one, _golden-api114 the 1.14 one, _golden-api115 the 1.15 one, _golden-api117 the 1.17 one,
    // _golden-api118 the 1.18 one; 1.19 is the minor being built)
    assert_eq!(v.member("Forms", "choose-id"), Some(11.min(api)));
    assert_eq!(v.member("Frames", "select"), Some(12.min(api)));
    assert_eq!(v.member("Modes", "use"), Some(13.min(api)));
    assert_eq!(v.type_version("GraphicsMode"), Some(13.min(api)));
    assert_eq!(v.member("PadTest", "active"), Some(14.min(api)));
    assert_eq!(v.member("GuidePages", "key"), Some(14.min(api)));
    assert_eq!(v.member("Forms", "facts"), Some(14.min(api)));
    assert_eq!(v.type_version("GuideRow"), Some(14.min(api)));
    assert_eq!(v.type_version("FormFact"), Some(14.min(api)));
    assert_eq!(v.field("DialogSpec", "subject-kind"), Some(15.min(api)));
    assert_eq!(v.member("GamePage", "tiles"), Some(17.min(api)));
    assert_eq!(v.member("Scenery", "logo-place"), Some(17.min(api)));
    assert_eq!(v.member("WideCovers", "items"), Some(17.min(api)));
    assert_eq!(v.member("LogoEditor", "finish"), Some(17.min(api)));
    assert_eq!(v.member("Blanks", "wide-cover"), Some(17.min(api)));
    assert_eq!(v.member("Params", "preview-key"), Some(17.min(api)));
    assert_eq!(v.type_version("WideCover"), Some(17.min(api)));
    assert_eq!(v.field("Field", "verdict"), Some(17.min(api)));
    assert_eq!(v.field("Field", "live"), Some(17.min(api)));
    assert_eq!(v.member("Browser", "go"), Some(18.min(api)));
    assert_eq!(v.member("Browser", "tabs"), Some(18.min(api)));
    assert_eq!(v.type_version("BrowserTab"), Some(18.min(api)));
    assert_eq!(v.field("ChannelItem", "state"), Some(18.min(api)));
    assert_eq!(v.member("Blanks", "browser-tab"), Some(18.min(api)));
    assert_eq!(v.member("Browser", "zoom"), Some(19.min(api)));
    assert_eq!(v.member("Browser", "zoom-step"), Some(19.min(api)));
    assert_eq!(v.member("TextEntry", "done-label"), Some(19.min(api)));
    assert_eq!(v.member("Browser", "strip"), Some(20.min(api)));
    assert_eq!(v.member("Browser", "strip-held"), Some(20.min(api)));
    assert_eq!(v.field("Field", "rank"), Some(14.min(api)));
    assert_eq!(v.field("DialogSpec", "subject-name"), Some(10.min(api)));
    assert_eq!(v.member("Nobody", "nothing"), None);
}

#[test]
fn the_shipped_themes_are_not_warned_by_the_gate() {
    let fx = Fx::new();
    let _ = &fx;
    // the golden themes too: each declares its own api and reads only what that api had (the 1.0 one
    // has a snapshot without `struct`/`global` lines)
    let mut ids: Vec<String> = ["base", "flow", "handheld", "orbit", "silver-blades"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for e in std::fs::read_dir(themes()).unwrap().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with("_golden-api") && e.path().join("theme.toml").is_file() {
            ids.push(n);
        }
    }
    assert!(ids.iter().any(|i| i == "_golden-api1"), "{ids:?}");
    for id in ids {
        let r = lco_themes::ThemeRoots::new(vec![themes()]);
        lco_themes::headless::init();
        let a = lco_themes::analyze(
            &r,
            &themes().join(&id),
            &lco_themes::CheckOptions::default(),
        );
        assert!(
            with(&a.report.diagnostics, code::API_MEMBER_NEWER).is_empty(),
            "{id}: {:#?}",
            a.report.diagnostics
        );
    }
}

// ---- features ----

#[test]
fn the_new_features_are_known_names() {
    for f in [
        "overlay", "music", "channels", "avatar", "saves", "online", "artwork",
    ] {
        assert!(vocab::DEFAULT_FEATURES.contains(&f), "{f}");
    }
    assert!(
        vocab::DEFAULT_FEATURES.contains(&"audio"),
        "audio was already there"
    );
    let fx = Fx::new();
    let d = theme(
        &fx,
        "wants",
        "1.9",
        "[requires]\nfeatures = [\"overlay\", \"music\", \"channels\"]\n[optional]\nfeatures = [\"avatar\", \"saves\", \"online\", \"artwork\"]\n",
        &[],
    );
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::REQUIRES_MISSING).is_empty(), "{ds:#?}");
    // a name no host has is still reported
    let d = theme(
        &fx,
        "wants-more",
        "1.9",
        "[requires]\nfeatures = [\"overlay\", \"teleport\"]\n",
        &[],
    );
    let ds = diags(&fx, &d);
    let w = with(&ds, code::REQUIRES_MISSING);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("teleport"), "{}", w[0].message);
}

// ---- theme.toml keys ----

#[test]
fn the_1_9_keys_validate_and_an_avatar_without_a_mirror_is_allowed() {
    let fx = Fx::new();
    let extra = r##"
[avatar]
mirror_length = 0

[overlay]
file = "overlay/main.slint"

[launch]
page = true

[tokens]
surface = "#101820"

[motion]
focus_ms = 90
start_ms = 1200
focus_curve = "out-quad"

[input]
repeat_delay_ms = 300
repeat_ms = 60

[screens]
implemented = []
pages = ["home"]
after_game = "home"

[[tip]]
id = "t1"
picture = "tip-art"

[[slot]]
id = "tip-art"
kind = "picture"
size = "640x360"

[[hints."home/panel"]]
key = "a"
label = "Open"
"##;
    let d = theme(
        &fx,
        "keys",
        "1.9",
        extra,
        &[(
            "overlay/main.slint",
            "export component Overlay inherits Rectangle { }\n",
        )],
    );
    let ds = diags(&fx, &d);
    let bad: Vec<_> = ds
        .iter()
        .filter(|x| {
            x.code == code::MANIFEST_INVALID
                || x.code == code::UNKNOWN_KEY
                || x.code == code::OVERLAY_FILE
        })
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
    // 0 is no reflection, but a negative length is not
    let d = theme(
        &fx,
        "keys-neg",
        "1.9",
        "[avatar]\nmirror_length = -0.1\n",
        &[],
    );
    let ds = diags(&fx, &d);
    assert!(!with(&ds, code::MANIFEST_INVALID).is_empty(), "{ds:#?}");
}

#[test]
fn nxe_checks_strict_clean_of_manifest_problems() {
    let r = lco_themes::ThemeRoots::new(vec![themes(), themes().join("../nxe")]);
    lco_themes::headless::init();
    let a = lco_themes::analyze(
        &r,
        &themes().join("../nxe/nxe"),
        &lco_themes::CheckOptions::default(),
    );
    let noisy: Vec<_> = a
        .report
        .diagnostics
        .iter()
        .filter(|d| d.level != lco_themes::diag::Level::Info && d.code != code::SLOW_COMPILE)
        .collect();
    assert!(noisy.is_empty(), "{noisy:#?}");
    let unknown: Vec<_> = a
        .report
        .diagnostics
        .iter()
        .filter(|d| d.code == code::UNKNOWN_KEY)
        .collect();
    assert!(unknown.is_empty(), "{unknown:#?}");
}

// ---- the checks ----

#[test]
fn overlay_file_must_be_in_the_theme_folder() {
    let fx = Fx::new();
    let d = theme(
        &fx,
        "ov-missing",
        "1.9",
        "[overlay]\nfile = \"overlay/none.slint\"\n",
        &[],
    );
    let ds = diags(&fx, &d);
    let w = with(&ds, code::OVERLAY_FILE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert_eq!(w[0].file, "theme.toml");
    assert!(w[0].line > 1, "points at the key: {}", w[0].line);
    let d = theme(
        &fx,
        "ov-there",
        "1.9",
        "[overlay]\nfile = \"overlay/none.slint\"\n",
        &[(
            "overlay/none.slint",
            "export component O inherits Rectangle { }\n",
        )],
    );
    assert!(with(&diags(&fx, &d), code::OVERLAY_FILE).is_empty());
}

/// 1.49: the shade, the cards and how large the pictures of the guide are drawn.
#[test]
fn the_overlay_table_knows_the_cards_and_the_sizes_of_pictures() {
    let fx = Fx::new();
    let file = [(
        "overlay/o.slint",
        "export component O inherits Rectangle { }\n",
    )];
    let of = |id: &str, sizes: &str| {
        let t = format!(
            "[overlay]\nfile = \"overlay/o.slint\"\ndim = false\ncards = true\n[overlay.pictures]\n{sizes}\n"
        );
        diags(&fx, &theme(&fx, id, "1.49", &t, &file))
    };
    let good = "card = [432, 520]\nwide = [520, 292]\ntile = [64, 64]\ncapture = [234, 132]\nask = [148, 148]";
    let toml = |ds: Vec<Diagnostic>| {
        ds.into_iter()
            .filter(|d| d.file == "theme.toml")
            .collect::<Vec<_>>()
    };
    let ds = toml(of("ov-sizes", good));
    assert!(ds.is_empty(), "{ds:#?}");
    // a kind there is not, one number, or a size nobody draws
    for (id, bad) in [
        ("ov-kind", "cards = [432, 520]"),
        ("ov-one", "card = [432]"),
        ("ov-none", "card = [0, 520]"),
    ] {
        assert!(!toml(of(id, bad)).is_empty(), "{bad} was not noticed");
    }
}

/// 1.49: `dim`, `cards` and `pictures` say how the guide of `file` is drawn: without a file nothing reads them.
#[test]
fn what_overlay_says_of_a_guide_needs_its_file() {
    let fx = Fx::new();
    let of = |id: &str, t: &str| {
        let d = theme(&fx, id, "1.49", &format!("[overlay]\n{t}\n"), &[]);
        std::fs::create_dir_all(d.join("overlay")).unwrap();
        std::fs::write(d.join("overlay/overlay.slint"), "").unwrap();
        with(&diags(&fx, &d), code::OVERLAY_FILE)
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    };
    let says = "dim = false\ncards = true\npictures = { card = [432, 520] }";
    let w = of("guide-none", says);
    assert_eq!(w.len(), 3, "{w:#?}");
    assert!(w[1].contains("`cards`"), "{w:#?}");
    let file = "file = \"overlay/overlay.slint\"";
    assert!(of("guide-own", &format!("{file}\n{says}")).is_empty());
    assert!(of("guide-file", file).is_empty());
}

/// 1.50: a theme draws the covers of the games upright or as squares.
#[test]
fn the_covers_table_is_checked() {
    let fx = Fx::new();
    let of = |id: &str, t: &str| {
        diags(
            &fx,
            &theme(&fx, id, "1.50", &format!("[covers]\n{t}\n"), &[]),
        )
        .into_iter()
        .filter(|d| d.file == "theme.toml")
        .collect::<Vec<_>>()
    };
    for (id, good) in [("squares", "square"), ("upright", "upright")] {
        let ds = of(id, &format!("shape = \"{good}\""));
        assert!(ds.is_empty(), "{ds:#?}");
    }
    for (id, bad) in [("round", "shape = \"round\""), ("key", "form = \"square\"")] {
        assert!(!of(id, bad).is_empty(), "{bad} was not noticed");
    }
}

/// 1.53: how large the pictures of a place are drawn; 1.56: that of the upright cover of the game in front.
#[test]
fn the_pictures_table_is_checked() {
    let fx = Fx::new();
    let of = |id: &str, t: &str| {
        let toml = format!("[covers]\nshape = \"square\"\n[pictures]\n{t}\n");
        diags(&fx, &theme(&fx, id, "1.56", &toml, &[]))
            .into_iter()
            .filter(|d| d.file == "theme.toml")
            .collect::<Vec<_>>()
    };
    let ds = of("front", "front = [242, 363]\nlast = [420, 320]");
    assert!(ds.is_empty(), "{ds:#?}");
    for (id, bad) in [
        ("front-one", "front = 363"),
        ("front-half", "front = [242]"),
        ("front-none", "front = [0, 363]"),
        ("front-key", "fronts = [242, 363]"),
    ] {
        assert!(!of(id, bad).is_empty(), "{bad} was not noticed");
    }
}

/// 1.49: the shape of the wall of captures and how large its pictures are drawn.
#[test]
fn the_gallery_table_is_checked() {
    let fx = Fx::new();
    let of = |id: &str, t: &str| {
        diags(
            &fx,
            &theme(&fx, id, "1.49", &format!("[gallery]\n{t}\n"), &[]),
        )
        .into_iter()
        .filter(|d| d.file == "theme.toml")
        .collect::<Vec<_>>()
    };
    let ds = of("wall", "columns = 3\nrows = 4\npicture = [504, 284]");
    assert!(ds.is_empty(), "{ds:#?}");
    assert!(of("wall-one", "columns = 3").is_empty());
    for (id, bad) in [
        ("wall-none", "columns = 0"),
        ("wall-most", "rows = 30"),
        ("wall-size", "picture = [504]"),
        ("wall-key", "colums = 3"),
    ] {
        assert!(!of(id, bad).is_empty(), "{bad} was not noticed");
    }
}

/// 1.53: what a theme wants of the rows of its guide.
#[test]
fn the_guide_table_is_checked() {
    let fx = Fx::new();
    let foot = "[overlay]\nfile = \"overlay/main.slint\"\n[overlay.pictures]\nfoot = [205, 96]\n";
    let file = [(
        "overlay/main.slint",
        "export component X inherits Rectangle { }\n",
    )];
    let of = |id: &str, t: &str, more: &str| {
        let toml = format!("{more}[guide]\n{t}\n");
        diags(&fx, &theme(&fx, id, "1.53", &toml, &file))
            .into_iter()
            .filter(|d| d.file == "theme.toml" && d.message.contains("guide"))
            .collect::<Vec<_>>()
    };
    let all = "power = \"menu\"\ncard = \"menu\"\nleave_out = [\"nav.profile\"]\nnames = { \"nav.settings\" = \"System settings\" }";
    let ds = of("guide-all", all, foot);
    assert!(ds.is_empty(), "{ds:#?}");
    assert!(of("guide-plain", "power = \"rows\"\ncard = \"none\"", "").is_empty());
    for (id, bad) in [
        ("guide-power", "power = \"last\""),
        ("guide-card", "card = true"),
        ("guide-out", "leave_out = \"nav.profile\""),
        ("guide-name", "names = { \"nav.settings\" = \"\" }"),
        ("guide-key", "profile = false"),
    ] {
        assert!(!of(id, bad, foot).is_empty(), "{bad} was not noticed");
    }
    // the menu stands on the card
    let ds = of("guide-foot", "card = \"menu\"", "");
    assert!(with(&ds, code::OVERLAY_GUIDE).len() == 1, "{ds:#?}");
}

/// The console's own settings are read by their keys as a theme's are; one the theme leaves out is not there.
#[test]
fn the_consoles_own_settings_are_known_to_the_check() {
    let fx = Fx::new();
    let src = "import { Params } from \"@lco/api.slint\";\nexport component Extra inherits Rectangle {\n    property <bool> small: Params.text(\"trailer\") == \"window\";\n}\n";
    let of = |id: &str, toml: &str| {
        let d = theme(&fx, id, "1.49", toml, &[("extra.slint", src)]);
        with(&diags(&fx, &d), code::PARAM_OF_UNDECLARED).len()
    };
    assert_eq!(of("reads-it", ""), 0);
    assert_eq!(of("left-it", "[settings]\nwithout = [\"trailer\"]\n"), 1);
}

/// 1.49: the console's settings a theme has no place for, by the names the console has for them.
#[test]
fn the_settings_a_theme_leaves_out_are_checked() {
    let fx = Fx::new();
    let of = |id: &str, t: &str| {
        let d = theme(&fx, id, "1.49", &format!("[settings]\n{t}\n"), &[]);
        diags(&fx, &d)
            .into_iter()
            .filter(|d| d.file == "theme.toml")
            .collect::<Vec<_>>()
    };
    let all = format!("without = {:?}", lco_themes::vocab::CONSOLE_SETTINGS);
    let ds = of("left-out", &all);
    assert!(ds.is_empty(), "{ds:#?}");
    assert!(!of("left-word", "without = [\"sounds\"]").is_empty());
    assert!(!of("left-key", "with = [\"motto\"]").is_empty());
}

#[test]
fn a_guide_of_its_own_needs_the_files_the_overlay_draws_it_with() {
    let fx = Fx::new();
    let src = "export component X inherits Rectangle { }\n";
    // a file the theme only inherits does not count: the overlay reads the theme's own folder
    fx.file(&fx.themes.join("base"), "components/calm.slint", src);
    let all: Vec<(&str, &str)> = [vocab::GUIDE_VIEW, "overlay/main.slint"]
        .iter()
        .chain(vocab::OVERLAY_GUIDE_FILES)
        .map(|f| (*f, src))
        .collect();
    let table = "[overlay]\nfile = \"overlay/main.slint\"\n";

    let d = theme(&fx, "guide-whole", "1.9", table, &all);
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::OVERLAY_GUIDE).is_empty(), "{ds:#?}");

    // each of them alone is missed, and only that one is named
    for gone in vocab::OVERLAY_GUIDE_FILES {
        std::fs::remove_file(d.join(gone)).unwrap();
        let ds = diags(&fx, &d);
        let w = with(&ds, code::OVERLAY_GUIDE);
        assert_eq!(w.len(), 1, "{gone}: {ds:#?}");
        assert_eq!(w[0].file, vocab::GUIDE_VIEW);
        for f in vocab::OVERLAY_GUIDE_FILES {
            assert_eq!(w[0].message.contains(f), f == gone, "{}", w[0].message);
        }
        fx.file(&d, gone, src);
    }

    // several at once are one warning
    let d = theme(&fx, "guide-alone", "1.9", table, &all[..2]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::OVERLAY_GUIDE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    for f in vocab::OVERLAY_GUIDE_FILES {
        assert!(w[0].message.contains(f), "{f}: {}", w[0].message);
    }

    // what they import is needed too, down to the last file. One that only the base has is missing, and so is what
    // that one imports; a comment, the library and the compiler's own widgets ask for nothing
    let view = "import { A } from \"parts/a.slint\";\nimport { Lco } from \"@lco/api.slint\";\nimport { Button } from \"std-widgets.slint\";\n// import { No } from \"no.slint\";\nexport component X inherits Rectangle { }\n";
    let a =
        "import { Deep } from \"../../deep.slint\";\nexport component A inherits Rectangle { }\n";
    fx.file(&fx.themes.join("base"), "guide/parts/a.slint", a);
    let mut parts = all.clone();
    parts[0].1 = view;
    let d = theme(&fx, "guide-parts", "1.9", table, &parts);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::OVERLAY_GUIDE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    let named = "has no \"deep.slint\", \"guide/parts/a.slint\" (";
    assert!(w[0].message.contains(named), "{}", w[0].message);
    fx.file(&d, "guide/parts/a.slint", a);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::OVERLAY_GUIDE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(
        w[0].message.contains("has no \"deep.slint\" ("),
        "{}",
        w[0].message
    );
    fx.file(
        &d,
        "deep.slint",
        "export component Deep inherits Rectangle { }\n",
    );
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::OVERLAY_GUIDE).is_empty(), "{ds:#?}");

    // without [overlay] file the overlay does not find the theme at all
    let d = theme(&fx, "guide-no-key", "1.9", "", &all);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::OVERLAY_GUIDE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert_eq!(w[0].file, "theme.toml");
    assert!(w[0].message.contains("[overlay] file"), "{}", w[0].message);

    // a theme without a guide of its own is not asked for anything
    let d = theme(&fx, "guide-none", "1.9", table, &all[1..3]);
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::OVERLAY_GUIDE).is_empty(), "{ds:#?}");
}

#[test]
fn tip_pictures_resolve_to_a_slot_an_asset_or_a_file() {
    let fx = Fx::new();
    let tips = "\n[[tip]]\nid = \"a\"\npicture = \"nothing-here\"\n";
    let d = theme(&fx, "tip-bad", "1.9", tips, &[]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::TIP_PICTURE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("nothing-here"));
    let d = theme(
        &fx,
        "tip-slot",
        "1.9",
        &format!("{tips}\n[[slot]]\nid = \"nothing-here\"\nkind = \"picture\"\n"),
        &[],
    );
    assert!(with(&diags(&fx, &d), code::TIP_PICTURE).is_empty());
    let d = theme(
        &fx,
        "tip-file",
        "1.9",
        "\n[[tip]]\nid = \"a\"\npicture = \"art/x.png\"\n",
        &[("art/x.png", "x")],
    );
    assert!(with(&diags(&fx, &d), code::TIP_PICTURE).is_empty());
    let d = theme(
        &fx,
        "tip-nofile",
        "1.9",
        "\n[[tip]]\nid = \"a\"\npicture = \"art/y.png\"\n",
        &[],
    );
    assert_eq!(with(&diags(&fx, &d), code::TIP_PICTURE).len(), 1);
}

#[test]
fn the_pictures_of_the_entrance_are_read_and_checked() {
    let fx = Fx::new();
    let table = |rest: &str| format!("\n[entrance]\ncolor = \"#04070a\"\nout_ms = 650\n{rest}");
    let one = |file: &str| {
        table(&format!(
            "[[entrance.picture]]\nfile = \"{file}\"\nsize = 240\nbreathe = 0.4\nto = {{ right = 184, down = 411, size = 96 }}\n"
        ))
    };
    // a file that is not there, one that is no picture, and one that is
    let d = theme(&fx, "in-none", "1.54", &one("art/gone.png"), &[]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::ENTRANCE_PICTURE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("art/gone.png") && w[0].file == "theme.toml");
    let d = theme(
        &fx,
        "in-text",
        "1.54",
        &one("art/x.png"),
        &[("art/x.png", "x")],
    );
    let w = diags(&fx, &d);
    assert!(
        with(&w, code::ENTRANCE_PICTURE)[0]
            .message
            .contains("no png")
    );
    image::RgbaImage::new(3, 2)
        .save(d.join("art/x.png"))
        .unwrap();
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::ENTRANCE_PICTURE).is_empty(), "{ds:#?}");
    let m = lco_themes::manifest::load(&d, "").manifest.unwrap();
    let e = m.entrance.unwrap();
    assert_eq!((e.color.as_deref(), e.out_ms), (Some("#04070a"), Some(650)));
    let p = &e.picture[0];
    assert_eq!((p.size, p.breathe), (240.0, 0.4));
    let to = p.to.unwrap();
    assert_eq!(
        (to.left, to.right, to.down, to.size),
        (None, Some(184.0), 411.0, 96.0)
    );
    // what is no colour, and a picture without a size, are said too
    for (id, bad) in [
        ("in-color", "\n[entrance]\ncolor = \"black\"\n"),
        (
            "in-size",
            "\n[entrance]\n[[entrance.picture]]\nfile = \"a.png\"\n",
        ),
    ] {
        let ds = diags(&fx, &theme(&fx, id, "1.54", bad, &[]));
        assert!(
            ds.iter().any(|x| x.level == lco_themes::Level::Error),
            "{id}: {ds:#?}"
        );
    }
    // the looks of the app have one, with pictures that are there
    for dir in ["nxe/nxe", "themes/lumen", "themes/iris"] {
        let d = repo().join(dir);
        let m = lco_themes::manifest::load(&d, "").manifest.unwrap();
        let e = m
            .entrance
            .unwrap_or_else(|| panic!("{dir} has no entrance"));
        assert!(!e.picture.is_empty());
        for p in e.picture {
            assert!(
                image::image_dimensions(d.join(&p.file)).is_ok(),
                "{dir}: {}",
                p.file
            );
        }
    }
}

#[test]
fn slot_ids_in_the_sources_and_files_of_slots_are_checked() {
    let fx = Fx::new();
    let src = "import { Lco } from \"@lco/api.slint\";\nexport component Extra inherits Rectangle {\n    Image { source: Lco.asset(\"sky\"); }\n    Text { font-family: Lco.font(\"title\"); text: Lco.asset-source(\"sky\"); }\n    Image { source: Lco.asset(root.dynamic-id); }\n    // Lco.asset(\"in-a-comment\")\n}\n";
    let d = theme(&fx, "slot-bad", "1.9", "", &[("extra.slint", src)]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::SLOT_UNDECLARED);
    assert_eq!(w.len(), 3, "{ds:#?}");
    assert!(
        w.iter()
            .any(|x| x.message.contains("\"sky\"") && x.message.contains("Lco.asset("))
    );
    assert!(w.iter().any(|x| x.message.contains("Lco.font")));
    assert!(w.iter().any(|x| x.message.contains("Lco.asset-source")));
    assert!(!w.iter().any(|x| x.message.contains("in-a-comment")));
    assert!(w.iter().all(|x| x.file == "extra.slint"));

    // a declared slot (a font one for Lco.font) or a file of assets/ settles each of them
    let ok = "\n[[slot]]\nid = \"sky\"\nkind = \"picture\"\nfallback = \"assets/sky.png\"\n\n[[slot]]\nid = \"title\"\nkind = \"font\"\nfallback = \"Sans\"\n";
    let d = theme(
        &fx,
        "slot-ok",
        "1.9",
        ok,
        &[("extra.slint", src), ("assets/sky.png", "x")],
    );
    let ds = diags(&fx, &d);
    assert!(
        with(&ds, code::SLOT_UNDECLARED).is_empty() && with(&ds, code::SLOT_FILE).is_empty(),
        "{ds:#?}"
    );
    let d = theme(
        &fx,
        "slot-assets",
        "1.9",
        "\n[[slot]]\nid = \"title\"\nkind = \"font\"\n",
        &[("extra.slint", src), ("assets/sky.png", "x")],
    );
    assert!(with(&diags(&fx, &d), code::SLOT_UNDECLARED).is_empty());

    // the file of a picture slot
    let missing = "\n[[slot]]\nid = \"sky\"\nkind = \"picture\"\nfallback = \"assets/gone.png\"\n";
    let d = theme(&fx, "slot-nofile", "1.9", missing, &[]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::SLOT_FILE);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("gone.png"));
    // a font slot's fallback is a family name, not a file
    let d = theme(
        &fx,
        "slot-font",
        "1.9",
        "\n[[slot]]\nid = \"title\"\nkind = \"font\"\nfallback = \"Titillium Web\"\n",
        &[],
    );
    assert!(with(&diags(&fx, &d), code::SLOT_FILE).is_empty());
    // a token that names a slot
    let d = theme(
        &fx,
        "tok-slot",
        "1.9",
        "\n[tokens]\nfont = \"slot:nope\"\n",
        &[],
    );
    let ds = diags(&fx, &d);
    assert!(
        with(&ds, code::SLOT_UNDECLARED)
            .iter()
            .any(|x| x.message.contains("slot:nope")),
        "{ds:#?}"
    );
}

#[test]
fn unknown_token_names_warn() {
    let fx = Fx::new();
    let d = theme(
        &fx,
        "tok-bad",
        "1.9",
        "\n[tokens]\nsurface = \"#112233\"\nsurfce = \"#445566\"\n",
        &[],
    );
    let ds = diags(&fx, &d);
    let w = with(&ds, code::TOKEN_UNKNOWN);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("surfce"));
    let d = theme(
        &fx,
        "tok-ok",
        "1.9",
        "\n[tokens]\nsurface = \"#112233\"\n",
        &[],
    );
    assert!(with(&diags(&fx, &d), code::TOKEN_UNKNOWN).is_empty());
}

#[test]
fn a_preview_of_a_param_that_is_not_declared_is_reported() {
    let fx = Fx::new();
    let src = "import { Params } from \"@lco/api.slint\";\nexport component Extra inherits Rectangle {\n    callback go;\n    go => { Params.preview(\"typo\", \"x\"); Params.preview(\"backdrop\", \"dawn\"); }\n}\n";
    let toml = "\n[[param]]\nkey = \"backdrop\"\nlabel = \"Backdrop\"\nkind = \"select\"\ndefault = \"dawn\"\noptions = [{ id = \"dawn\", label = \"Dawn\" }, { id = \"dusk\", label = \"Dusk\" }]\n";
    let d = theme(&fx, "pv", "1.10", toml, &[("extra.slint", src)]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::PARAM_OF_UNDECLARED);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("typo"), "{ds:#?}");
    assert!(w[0].message.contains("preview"), "{ds:#?}");
}

#[test]
fn params_read_by_key_are_checked_and_need_no_root_property() {
    let fx = Fx::new();
    let src = "import { Params } from \"@lco/api.slint\";\nexport component Extra inherits Rectangle {\n    property <color> a: Params.color(\"tint\");\n    property <float> b: Params.num-of(\"speed\");\n    property <bool> c: Params.flag(\"typo\");\n}\n";
    let toml = "\n[[param]]\nkey = \"tint\"\nlabel = \"Tint\"\nkind = \"color\"\ndefault = \"#ff0000\"\n\n[[param]]\nkey = \"speed\"\nlabel = \"Speed\"\nkind = \"slider\"\ndefault = 1\nmin = 0\nmax = 5\nstep = 1\n";
    let d = theme(&fx, "pk", "1.9", toml, &[("extra.slint", src)]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::PARAM_OF_UNDECLARED);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("typo"));
    // both params are read by key, so neither is "ignored" for lacking a Theme property
    assert!(with(&ds, code::PARAM_INVALID).is_empty(), "{ds:#?}");
    // one that nothing reads and the root lacks is still reported
    let unread = format!(
        "{toml}\n[[param]]\nkey = \"lost\"\nlabel = \"Lost\"\nkind = \"toggle\"\ndefault = true\n"
    );
    let d = theme(&fx, "pk2", "1.9", &unread, &[("extra.slint", src)]);
    let ds = diags(&fx, &d);
    let w = with(&ds, code::PARAM_INVALID);
    assert_eq!(w.len(), 1, "{ds:#?}");
    assert!(w[0].message.contains("lost"));
}

#[test]
fn zones_set_through_the_page_component_count_as_writes() {
    let fx = Fx::new();
    let src = "import { Page } from \"@lco/page.slint\";\nexport component Extra inherits Page {\n    route: \"home\";\n    zone: root.a ? \"mine\" : Params.flag(\"x\") ? \"grid\" : \"other\";\n}\n";
    let d = theme(
        &fx,
        "zones",
        "1.9",
        "\n[[hints.\"home/mine\"]]\nkey = \"a\"\nlabel = \"Open\"\n",
        &[("extra.slint", src)],
    );
    let ds = diags(&fx, &d);
    let w = with(&ds, code::NAV_ZONE);
    // "mine" has a hint table, "grid" is the app's, "x" is an argument; only "other" is unknown
    let own: Vec<_> = w.iter().filter(|x| x.file == "extra.slint").collect();
    assert_eq!(own.len(), 1, "{ds:#?}");
    assert!(own[0].message.contains("\"other\""));
}

/// A theme that declares a struct of its own with a field named like a newer field of the API is not
/// judged for reading that field.
#[test]
fn fields_of_the_themes_own_structs_are_its_own() {
    let v = MemberVersions::load(&themes().join("lco/api.slint")).expect("api.slint");
    // AchievementItem.has-icon-locked is a 1.1 field; nothing else is named so
    let name = "has-icon-locked";
    assert_eq!(v.field("AchievementItem", name), Some(1));
    let probe = |text: &str| v.newer_uses(text, 0);
    let bare = format!("component A {{ property <bool> x: foo.{name}; }}");
    assert_eq!(probe(&bare).len(), 1, "{:?}", probe(&bare));
    let own = format!(
        "struct Mine {{ a: int, {name}: bool, }}\ncomponent A {{ in property <Mine> m; property <bool> x: m.{name}; }}"
    );
    assert!(probe(&own).is_empty(), "{:?}", probe(&own));
    // the struct body ends at its closing brace: a later `.field` of the API is still judged
    let after =
        format!("struct Mine {{ a: int }}\ncomponent A {{ property <bool> x: foo.{name}; }}");
    assert_eq!(probe(&after).len(), 1);
}

/// `RootKeys.on`, a member of a global the theme declares in another file, is not the field `on`
/// of IntroItem (1.10); a value's field (`item.on`) still is.
#[test]
fn a_member_of_the_themes_own_global_is_not_a_newer_field() {
    let v = MemberVersions::load(&themes().join("lco/api.slint")).expect("api.slint");
    assert_eq!(v.field("IntroItem", "on"), Some(10));
    let probe = |text: &str| v.newer_uses(text, 3);
    let own = "component A { property <bool> x: RootKeys.on; }";
    assert!(probe(own).is_empty(), "{:?}", probe(own));
    let value = "component A { in property <IntroItem> item; property <bool> x: item.on; }";
    assert_eq!(probe(value).len(), 2, "{:?}", probe(value));
    // an enum's value is not a field either
    let en = "component A { property <TextHorizontalAlignment> a: TextHorizontalAlignment.on; }";
    assert!(probe(en).is_empty(), "{:?}", probe(en));
}

#[test]
fn a_computed_first_argument_is_not_read_as_its_first_literal() {
    use lco_themes::tomlcheck::calls;
    let arg = |t: &str| calls(t, "Lco.asset").pop().expect("a call").arg;
    assert_eq!(arg("x: Lco.asset(\"a\")"), Some("a".into()));
    assert_eq!(arg("x: Lco.asset ( \"a\" , 1)"), Some("a".into()));
    assert_eq!(arg("x: Lco.asset(\"a\" + \"b\")"), None);
    assert_eq!(arg("x: Lco.asset(\"a\" + root.n)"), None);
    assert_eq!(arg("x: Lco.asset(root.n)"), None);
    // so a computed id is neither undeclared nor a param read of a key that is not there
    let fx = Fx::new();
    let src = "export component Extra inherits Rectangle {\n    property <image> i: Lco.asset(\"no\" + \"such\");\n    property <color> c: Params.color-of(\"no\" + \"such\", 0);\n}\n";
    let d = theme(&fx, "computed", "1.9", "", &[("extra.slint", src)]);
    let ds = diags(&fx, &d);
    assert!(with(&ds, code::SLOT_UNDECLARED).is_empty(), "{ds:#?}");
    assert!(with(&ds, code::PARAM_OF_UNDECLARED).is_empty(), "{ds:#?}");
}

#[test]
fn a_private_global_named_like_a_1_9_global_is_an_error_only_from_1_9() {
    let fx = Fx::new();
    let src = "export global Tokens {\n    in-out property <int> mine: 1;\n}\n";
    let old = theme(&fx, "own-tokens-old", "1.8", "", &[("extra.slint", src)]);
    let ds = diags(&fx, &old);
    assert!(
        !ds.iter()
            .any(|d| d.code == code::WRONG_TYPE && d.message.contains("Tokens")),
        "{ds:#?}"
    );
    let new = theme(&fx, "own-tokens-new", "1.9", "", &[("extra.slint", src)]);
    let ds = diags(&fx, &new);
    assert!(
        ds.iter()
            .any(|d| d.code == code::WRONG_TYPE && d.message.contains("Tokens")),
        "{ds:#?}"
    );
    // a global of 1.0 stays reserved whatever the theme declares
    let src = "export global Nav {\n    in-out property <int> mine: 1;\n}\n";
    let d = theme(&fx, "own-nav-old", "1.8", "", &[("extra.slint", src)]);
    let ds = diags(&fx, &d);
    assert!(
        ds.iter()
            .any(|d| d.code == code::WRONG_TYPE && d.message.contains("Nav")),
        "{ds:#?}"
    );
}

#[test]
fn a_zone_property_of_the_themes_own_component_is_not_nav_zone() {
    let fx = Fx::new();
    // `Dock` has a property `zone` of its own, set in another file; the `Page` below sets Nav.zone
    let dock =
        "export component Dock inherits Rectangle {\n    in property <string> zone: \"dock\";\n}\n";
    let uses = "import { Dock } from \"dock.slint\";\nimport { Page } from \"@lco/page.slint\";\nexport component Extra inherits Rectangle {\n    d := Dock { zone: \"left-edge\"; }\n    Dock {\n        zone: \"mid-edge\";\n    }\n    Page {\n        route: \"home\";\n        zone: \"other\";\n    }\n}\n";
    let d = theme(
        &fx,
        "zone-own",
        "1.9",
        "",
        &[("dock.slint", dock), ("extra.slint", uses)],
    );
    let ds = diags(&fx, &d);
    let msgs: Vec<&str> = with(&ds, code::NAV_ZONE)
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        !msgs
            .iter()
            .any(|m| m.contains("dock") || m.contains("-edge")),
        "{msgs:#?}"
    );
    assert!(msgs.iter().any(|m| m.contains("\"other\"")), "{msgs:#?}");
}

/// 1.53: the `motion` of an option counts on a select only.
#[test]
fn motion_of_an_option_is_only_for_a_select() {
    let fx = Fx::new();
    let of = |id: &str, kind: &str| {
        let p = format!(
            "[[param]]\nkey = \"turns\"\nlabel = \"Turns\"\nkind = \"{kind}\"\ndefault = \"slow\"\n\
             options = [{{ id = \"slow\", label = \"Slow\", motion = {{ page_ms = 1500 }} }}]\n"
        );
        diags(&fx, &theme(&fx, id, "1.53", &p, &[]))
            .iter()
            .filter(|d| d.message.contains("`motion` of an option"))
            .count()
    };
    assert_eq!(of("good", "select"), 0);
    assert_eq!(of("bad", "toggle"), 1);
}

/// 1.57: the `entrance` of a chosen option stands in for the theme's, part by part. Its pictures are checked too, and it counts on a select only.
#[test]
fn the_entrance_of_a_chosen_option() {
    let fx = Fx::new();
    let of = |id: &str, kind: &str| {
        let t = format!(
            "\n[entrance]\ncolor = \"#ebebeb\"\nout_ms = 300\n\n[[param]]\nkey = \"look\"\nlabel = \"Look\"\nkind = \"{kind}\"\ndefault = \"white\"\n\
             options = [{{ id = \"white\", label = \"White\" }}, {{ id = \"black\", label = \"Black\", entrance = {{ color = \"#1f1f1f\", picture = [{{ file = \"art/gone.png\", size = 200 }}] }} }}]\n"
        );
        theme(&fx, id, "1.57", &t, &[])
    };
    let good = of("en-select", "select");
    let ds = diags(&fx, &good);
    assert_eq!(with(&ds, code::ENTRANCE_PICTURE).len(), 1, "{ds:#?}");
    let said = |ds: &[lco_themes::Diagnostic]| {
        (ds.iter())
            .filter(|d| d.message.contains("`entrance` of an option"))
            .count()
    };
    assert_eq!(said(&ds), 0);
    assert_eq!(said(&diags(&fx, &of("en-toggle", "toggle"))), 1);

    let m = lco_themes::manifest::load(&good, "").manifest.unwrap();
    let kept = |k: Option<&str>| {
        m.entrance_with(|key| k.filter(|_| key == "look").map(String::from))
            .unwrap()
    };
    // as delivered, and with a choice that is not there any more
    for k in [None, Some("blue")] {
        assert_eq!(kept(k).color.as_deref(), Some("#ebebeb"));
        assert!(kept(k).picture.is_empty());
    }
    let black = kept(Some("black"));
    assert_eq!(
        (black.color.as_deref(), black.out_ms),
        (Some("#1f1f1f"), Some(300))
    );
    assert_eq!(black.picture[0].file, "art/gone.png");
}

/// 1.57: a toggle has an `entrance` of its own, which counts while it is on. Its pictures are checked too, and beside another kind it says nothing.
#[test]
fn the_entrance_of_a_switch() {
    let fx = Fx::new();
    let of = |id: &str, kind: &str, on: &str| {
        let t = format!(
            "\n[entrance]\ncolor = \"#ebebeb\"\nout_ms = 300\n\n[[param]]\nkey = \"dark\"\nlabel = \"Dark mode\"\nkind = \"{kind}\"\ndefault = {on}\n\
             entrance = {{ color = \"#1f1f1f\", picture = [{{ file = \"art/gone.png\", size = 200 }}] }}\n"
        );
        theme(&fx, id, "1.57", &t, &[])
    };
    let light = of("sw-light", "toggle", "false");
    let ds = diags(&fx, &light);
    assert_eq!(with(&ds, code::ENTRANCE_PICTURE).len(), 1, "{ds:#?}");
    let said = |ds: &[lco_themes::Diagnostic]| {
        (ds.iter())
            .filter(|d| d.message.contains("read from a toggle only"))
            .count()
    };
    assert_eq!(said(&ds), 0);
    assert_eq!(said(&diags(&fx, &of("sw-text", "text", "\"no\""))), 1);

    let color = |dir: &std::path::Path, k: Option<&str>| {
        let m = lco_themes::manifest::load(dir, "").manifest.unwrap();
        let e = m.entrance_with(|key| k.filter(|_| key == "dark").map(String::from));
        let e = e.unwrap();
        (e.color.unwrap(), e.out_ms, e.picture.len())
    };
    let (day, night) = (
        ("#ebebeb".to_string(), Some(300), 0),
        ("#1f1f1f".to_string(), Some(300), 1),
    );
    assert_eq!(color(&light, None), day);
    assert_eq!(color(&light, Some("true")), night);
    assert_eq!(color(&light, Some("false")), day);
    // a look that is dark as delivered
    let dark = of("sw-dark", "toggle", "true");
    assert_eq!(color(&dark, None), night);
    assert_eq!(color(&dark, Some("false")), day);
}
