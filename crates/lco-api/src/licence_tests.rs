//! The licence audit of the shipped themes (`scripts/audit-assets.py`) and the cases it must
//! fail on.

use super::contract_tests::themes_dir;
use super::testing::scratch_dir;

// ---- licence audit ----------------------------------------------------------------------------

fn audit(dir: &std::path::Path) -> (bool, String) {
    let script = themes_dir().join("../scripts/audit-assets.py");
    let out = std::process::Command::new("python3")
        .arg("-I")
        .arg(script)
        .arg(dir)
        .output()
        .expect("python3");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

#[test]
fn the_shipped_themes_pass_the_licence_audit() {
    let (ok, out) = audit(&themes_dir());
    assert!(ok, "{out}");
}

#[test]
fn the_licence_audit_fails_on_a_missing_notice_a_false_claim_and_a_trademark_file_name() {
    let guard = scratch_dir("lco-audit-");
    let root = guard.path().to_path_buf();
    let t = root.join("bad");
    std::fs::create_dir_all(t.join("assets")).unwrap();
    std::fs::write(
        t.join("theme.toml"),
        "id = \"bad\"\nlicense = \"GPL-3.0-only\"\nassets_license = \"Icons: the app's own simple shapes. Lucide, ISC\"\n",
    )
    .unwrap();
    std::fs::write(t.join("assets/xbox-logo.svg"), "<svg/>").unwrap();
    let (ok, out) = audit(&root);
    assert!(!ok, "{out}");
    assert!(out.contains("no NOTICE.md"), "{out}");
    assert!(out.contains("trademark"), "{out}");
    assert!(out.contains("ISC but its notice text"), "{out}");
    assert!(out.contains("app's own"), "{out}");
}

#[test]
fn the_licence_audit_fails_on_a_stray_asset_a_non_slint_file_in_the_library_and_a_fixture_asset() {
    let guard = scratch_dir("lco-audit-stray-");
    let root = guard.path().to_path_buf();
    let t = root.join("ok");
    std::fs::create_dir_all(t.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("lco")).unwrap();
    std::fs::write(
        t.join("theme.toml"),
        "id = \"ok\"\nlicense = \"GPL-3.0-only\"\nassets_license = \"Icons: MIT\"\n",
    )
    .unwrap();
    std::fs::write(
        t.join("NOTICE.md"),
        "Permission is hereby granted. Files: `assets/listed.svg` (MIT, own work)\n",
    )
    .unwrap();
    std::fs::write(t.join("assets/listed.svg"), "<svg/>").unwrap();
    std::fs::write(root.join("lco/api.slint"), "").unwrap();
    let (ok, out) = audit(&root);
    assert!(ok, "a listed asset passes: {out}");
    // a stray picture dropped in the assets folder, with a harmless name
    std::fs::write(t.join("assets/screenshot.png"), "x").unwrap();
    let (ok, out) = audit(&root);
    assert!(
        !ok && out.contains("assets/screenshot.png is not named"),
        "{out}"
    );
    // a data file in the library
    std::fs::remove_file(t.join("assets/screenshot.png")).unwrap();
    std::fs::write(root.join("lco/logo.png"), "x").unwrap();
    let (ok, out) = audit(&root);
    assert!(!ok && out.contains("logo.png is not a .slint"), "{out}");
    std::fs::remove_file(root.join("lco/logo.png")).unwrap();
    // the fixtures run in --assets-only mode: a broken manifest is fine, a stray asset is not
    let fx_guard = scratch_dir("lco-audit-fx-");
    let fx = fx_guard.path().to_path_buf();
    std::fs::create_dir_all(fx.join("bad/assets")).unwrap();
    std::fs::write(fx.join("bad/theme.toml"), "id = \"bad\"\n").unwrap();
    std::fs::write(fx.join("bad/assets/x.png"), "x").unwrap();
    let out = std::process::Command::new("python3")
        .arg("-I")
        .arg(themes_dir().join("../scripts/audit-assets.py"))
        .arg("--assets-only")
        .arg(&fx)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        !out.status.success() && text.contains("x.png is not named"),
        "{text}"
    );
    assert!(
        !text.contains("no license"),
        "manifest checks are skipped: {text}"
    );
}
