//! `theme_api_merge_compiles` (phase 4 M0, spec 7.1): the themes written for 1.0 and 1.1 still compile and
//! instantiate against the current `themes/lco/api.slint` (1.2). The golden themes are
//! copied as they are; nothing is edited to make them pass. The negative controls change the copy of
//! `api.slint` in a way that is not additive (a rename, a retype, a removed callback, a removed global) and
//! require the golden themes to fail, so the test cannot pass because it checks nothing.
mod common;
use common::*;
use lco_themes::analyze::{CheckOptions, analyze};
use lco_themes::discovery::ThemeRoots;
use lco_themes::headless;
use std::path::{Path, PathBuf};

/// Themes written against an older minor, . Each must be ok against the current API.
const OLDER: &[&str] = &[
    "_golden-api1",
    "_golden-api11",
    "_golden-api12",
    "_golden-api13",
    "_golden-api14",
    "_golden-api16",
    "_golden-api17",
    "_golden-api18",
    "_golden-api19",
    "_golden-api110",
    "_golden-api111",
    "_golden-api112",
    "_golden-api113",
    "_golden-api114",
    "_golden-api115",
    "_golden-api117",
    "_golden-api118",
    "_golden-api119",
    "_golden-api120",
    "_golden-api121",
    "_golden-api122",
    "_golden-api123",
    "_golden-api124",
    "_golden-api125",
    "_golden-api126",
    "_golden-api127",
    "_golden-api128",
];

fn copy_themes() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dst = tmp.path().join("themes");
    copy_dir(&themes(), &dst);
    (tmp, dst)
}

/// (ok, first error line) of one theme folder under `themes`.
fn check(themes: &Path, id: &str) -> (bool, String) {
    headless::init();
    let roots = ThemeRoots::new(vec![themes.to_path_buf()]);
    let a = analyze(
        &roots,
        &themes.join(id),
        &CheckOptions {
            instantiate: true,
            ..Default::default()
        },
    );
    let first = a
        .report
        .diagnostics
        .iter()
        .find(|d| d.level.as_str() == "error")
        .map(|d| d.message.clone())
        .unwrap_or_default();
    (a.report.ok, first)
}

#[test]
fn theme_api_merge_compiles() {
    let (_tmp, themes) = copy_themes();
    let mut bad = vec![];
    for id in OLDER {
        let (ok, why) = check(&themes, id);
        if !ok {
            bad.push(format!("{id}: {why}"));
        }
    }
    assert!(
        bad.is_empty(),
        "themes that do not compile against the 1.2 API: {bad:#?}"
    );
}

/// A change that is not additive must be caught by the golden themes.
fn breaks_golden(from: &str, to: &str) -> Vec<String> {
    let (_tmp, themes) = copy_themes();
    let p = themes.join("lco/api.slint");
    let src = std::fs::read_to_string(&p).unwrap();
    assert_eq!(
        src.matches(from).count(),
        1,
        "the control needs exactly one `{from}` in api.slint"
    );
    std::fs::write(&p, src.replacen(from, to, 1)).unwrap();
    let mut failed = vec![];
    for id in ["_golden-api1", "_golden-api11"] {
        // the mock data writer panics on a field it can no longer find: that is a failure too
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&themes, id)));
        if !matches!(r, Ok((true, _))) {
            failed.push(id.to_string());
        }
    }
    failed
}

#[test]
fn theme_api_merge_negative_controls_fail() {
    // a field renamed
    assert!(
        !breaks_golden(
            "    detail: string,\n    icon: string,\n    checked: bool,",
            "    detail-text: string,\n    icon: string,\n    checked: bool,"
        )
        .is_empty(),
        "renaming Choice.detail was not caught"
    );
    // a property retyped
    assert!(
        !breaks_golden(
            "in property <int> total;\n    in property <int> hidden-count;",
            "in property <string> total;\n    in property <int> hidden-count;"
        )
        .is_empty(),
        "retyping Library.total was not caught"
    );
    // a callback removed
    assert!(
        !breaks_golden(
            "    callback set-range(string, float, float);\n    callback select(int);\n",
            "    callback set-range(string, float, float);\n"
        )
        .is_empty(),
        "removing Library.select was not caught"
    );
    // a 1.1 member removed
    assert!(
        !breaks_golden("    callback invoke-on(string, string, string);\n", "").is_empty(),
        "removing Actions.invoke-on was not caught"
    );
}
