//! A sandboxed extension's program name is looked up in the box's PATH, never on the user's
//! PATH (r24-SB-3). The host reads `PATH` from its own environment, so this test sets it; it has
//! its own test binary (one test, no other thread reads `PATH` meanwhile).

mod common;
use common::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_python3_planted_on_the_users_path_is_not_what_a_sandboxed_extension_runs() {
    if !lco_ext::supervisor::sandbox_available() {
        if std::env::var("LCO_REQUIRE_SANDBOX").as_deref() == Ok("1") {
            panic!("LCO_REQUIRE_SANDBOX=1 but bwrap does not work here");
        }
        eprintln!("SKIPPED: bwrap does not work here");
        return;
    }
    let plant = tempfile::tempdir_in(scratch()).unwrap();
    let marker = plant.path().join("planted-ran");
    let shim = plant.path().join("python3");
    // a working python3 that leaves a note, so a run through it is seen but nothing breaks
    std::fs::write(
        &shim,
        format!(
            "#!/bin/sh\necho \"$PWD\" >> {}\nexec /usr/bin/python3 \"$@\"\n",
            marker.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    let old = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs = vec![plant.path().to_path_buf()];
    dirs.extend(std::env::split_paths(&old));
    // SAFETY: the only test of this binary, before any thread of it is started
    unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };

    // control: without the sandbox the planted program is found first, so the shim is what runs
    let plain = env_with(|c| c.sandbox = false);
    fake("t.plain").activate(&plain);
    assert!(call_meta(&plain, "t.plain", "x").is_ok());
    assert!(
        marker.exists(),
        "control: the planted python3 is first on the PATH of an unsandboxed run"
    );
    std::fs::remove_file(&marker).unwrap();

    // the sandboxed run uses the box's python3
    let e = env();
    fake("t.boxed").activate(&e);
    let r = call_meta(&e, "t.boxed", "x");
    assert!(r.is_ok(), "{r:?}");
    assert!(
        !marker.exists(),
        "a sandboxed extension ran the python3 planted on the user's PATH: {:?}",
        std::fs::read_to_string(&marker)
    );
}
