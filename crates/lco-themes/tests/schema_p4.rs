//! theme.schema.json keys added in phase 4 (M0): `[screens] params` (D65) and `[confirm]` (D67).
//! The app reads and checks them in M1 (themekit); here the schema must accept them and reject a wrong value.
use lco_themes::manifest;

const HEAD: &str =
    "id = \"tt\"\nname = \"T\"\nversion = \"1.0.0\"\napi = \"1.2\"\nentry = \"theme.slint\"\n";

fn load(extra: &str) -> manifest::Parsed {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("theme.toml"), format!("{HEAD}{extra}")).unwrap();
    manifest::load(d.path(), "tt")
}

fn errors(p: &manifest::Parsed) -> Vec<String> {
    p.diags
        .iter()
        .filter(|d| d.level.as_str() == "error")
        .map(|d| d.message.clone())
        .collect()
}

fn infos(p: &manifest::Parsed) -> Vec<String> {
    p.diags
        .iter()
        .filter(|d| d.level.as_str() == "info")
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn screens_params_and_confirm_are_accepted() {
    let p = load(
        "[screens]\nimplemented = [\"categories\"]\nparams = [\"organizer\", \"rules\"]\n\n[confirm]\nbackground = \"#101018\"\ntext = \"#f0f0f0\"\naccent = \"#8be9fd\"\ndanger = \"#ff5555\"\nradius = 12\nfont-size = 28\n",
    );
    assert!(errors(&p).is_empty(), "{:?}", p.diags);
    assert!(
        !infos(&p).iter().any(|m| m.contains("confirm")),
        "confirm is a known table now: {:?}",
        infos(&p)
    );
}

#[test]
fn a_value_outside_the_app_clamp_is_not_a_schema_error() {
    // the app clamps and falls back to its built-in palette and logs why (ui_confirm_style_clamped)
    let p = load("[screens]\nimplemented = []\n\n[confirm]\nradius = 500\nfont-size = 3\n");
    assert!(errors(&p).is_empty(), "{:?}", p.diags);
}

#[test]
fn an_unknown_params_page_is_an_error() {
    let p = load("[screens]\nimplemented = []\nparams = [\"organizer\", \"nope\"]\n");
    assert!(!errors(&p).is_empty(), "{:?}", p.diags);
}

#[test]
fn a_confirm_colour_must_be_a_hex_colour() {
    let p = load("[screens]\nimplemented = []\n\n[confirm]\nbackground = \"red\"\n");
    assert!(!errors(&p).is_empty(), "{:?}", p.diags);
}

#[test]
fn a_typo_inside_confirm_is_reported() {
    let p = load("[screens]\nimplemented = []\n\n[confirm]\nfontsize = 20\n");
    assert!(
        infos(&p)
            .iter()
            .chain(errors(&p).iter())
            .any(|m| m.contains("fontsize")),
        "{:?}",
        p.diags
    );
}
