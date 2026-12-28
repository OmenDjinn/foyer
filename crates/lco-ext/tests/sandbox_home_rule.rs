//! The rule itself: the sandbox gives the extension an empty, writable `$HOME` of its own
//! (`--tmpfs $HOME`). In `sandbox_home.rs` the host's folders sit inside HOME, so bubblewrap
//! creates HOME as the parent of a bind and that test would pass without the rule. Here the
//! host's folders are outside HOME and nothing is bound under it: HOME exists in the box only
//! because of the rule. One test, its own binary (it sets `HOME` before any thread starts).

mod common;
use common::*;
use serde_json::json;

#[test]
fn the_extension_gets_an_empty_writable_home_of_its_own() {
    if !lco_ext::supervisor::sandbox_available() {
        if std::env::var("LCO_REQUIRE_SANDBOX").as_deref() == Ok("1") {
            panic!("LCO_REQUIRE_SANDBOX=1 but bwrap does not work here");
        }
        eprintln!("SKIPPED: bwrap does not work here");
        return;
    }
    let base = tempfile::Builder::new()
        .prefix("lco-homerule-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let home = base.path().join("home");
    let host_side = base.path().join("host");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&host_side).unwrap();
    // SAFETY: the only test of this binary, before any thread of it is started
    unsafe {
        std::env::set_var("HOME", &home);
        std::env::set_var("TMPDIR", &host_side);
    }
    let e = env();
    assert!(
        !e.tmp.path().starts_with(&home),
        "the host's folders must be outside HOME"
    );
    fake("t.homerule").activate(&e);
    let own = home.join("own.txt").to_string_lossy().into_owned();
    let v = e
        .host
        .call(
            "t.homerule",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__probe__"}, "probe": {"write": [own]}}),
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        v["raw"]["write"][&own],
        json!(true),
        "the extension has no writable HOME: {v}"
    );
    assert!(
        std::fs::read_dir(&home).unwrap().next().is_none(),
        "the write reached the host's HOME"
    );
}
