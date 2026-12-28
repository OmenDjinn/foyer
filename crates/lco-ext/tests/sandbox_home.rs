//! The sandbox hides the user's home folder (`--tmpfs $HOME`). The host reads `HOME` from its
//! own environment, so this test sets it to a folder with a file in it; it has its own test
//! binary (one test, no other thread reads `HOME` meanwhile).

mod common;
use common::*;
use serde_json::{Value, json};

fn probe_read(e: &Env, id: &str, path: &str) -> Value {
    let v = e
        .host
        .call(
            id,
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__probe__"}, "probe": {"read": [path]}}),
            None,
            None,
        )
        .expect("the probe call works");
    v["raw"]["read"][path].clone()
}

#[test]
fn a_file_in_the_home_folder_is_invisible_in_the_sandbox_and_visible_without_it() {
    if !lco_ext::supervisor::sandbox_available() {
        if std::env::var("LCO_REQUIRE_SANDBOX").as_deref() == Ok("1") {
            panic!("LCO_REQUIRE_SANDBOX=1 but bwrap does not work here");
        }
        eprintln!("SKIPPED: bwrap does not work here");
        return;
    }
    // the host's folders sit inside HOME, as they do for the user (~/.local/share/...)
    let home = tempfile::Builder::new()
        .prefix("lco-home-")
        // not /tmp: the sandbox hides /tmp anyway, which would make the test meaningless
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let h = home.path().join("user");
    std::fs::create_dir_all(h.join(".ssh")).unwrap();
    let file = h.join(".ssh/id_test");
    std::fs::write(&file, "not a key").unwrap();
    let docs = h.join("Documents");
    std::fs::create_dir_all(&docs).unwrap();
    std::fs::write(docs.join("notes.txt"), "mine").unwrap();
    // SAFETY: the only test of this binary, before any thread of it is started
    unsafe {
        std::env::set_var("HOME", &h);
        std::env::set_var("TMPDIR", h.join("scratch"));
    }
    std::fs::create_dir_all(h.join("scratch")).unwrap();
    let path = file.to_string_lossy().into_owned();
    let notes = docs.join("notes.txt").to_string_lossy().into_owned();

    let e = env();
    assert!(e.tmp.path().starts_with(&h), "the host folders are in HOME");
    fake("t.home").activate(&e);
    for p in [&path, &notes] {
        assert_ne!(
            probe_read(&e, "t.home", p),
            json!(true),
            "{p} in HOME is visible in the sandbox"
        );
    }
    // the extension still has a HOME of its own that it can write to
    let own = h.join("own.txt").to_string_lossy().into_owned();
    let v = e
        .host
        .call(
            "t.home",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__probe__"}, "probe": {"write": [own]}}),
            None,
            None,
        )
        .unwrap();
    assert_eq!(v["raw"]["write"][&own], json!(true), "{v}");
    assert!(
        !h.join("own.txt").exists(),
        "the write went to the host's HOME"
    );
    // control: the same reads work when the sandbox is off, so the test can fail
    let e2 = env_with(|c| c.sandbox = false);
    fake("t.home2").activate(&e2);
    for p in [&path, &notes] {
        assert_eq!(probe_read(&e2, "t.home2", p), json!(true));
    }
}
