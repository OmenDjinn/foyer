use super::*;

fn env(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    let v: Vec<_> = pairs.to_vec();
    move |k: &str| v.iter().find(|(a, _)| *a == k).map(|(_, b)| b.to_string())
}

#[test]
fn the_net_override_needs_a_test_world_and_not_just_the_test_variable() {
    let ov = ("LCO_EXT_NET_OVERRIDE", "api.example.com=127.0.0.1:9");
    // a stale shell: both variables set, but not a test world
    assert!(net_override_from(&env(&[("LCO_EXT_TEST_MODE", "1"), ov])).is_empty());
    // a test world without LCO_EXT_TEST_MODE
    assert!(net_override_from(&env(&[("LCO_TEST_MODE", "1"), ov])).is_empty());
    // both
    let m = net_override_from(&env(&[
        ("LCO_EXT_TEST_MODE", "1"),
        ("LGUI_FIXTURE", "/fx"),
        ov,
    ]));
    assert_eq!(
        m.get("api.example.com"),
        Some(&"127.0.0.1:9".parse().unwrap())
    );
    let m = net_override_from(&env(&[
        ("LCO_EXT_TEST_MODE", "1"),
        ("LCO_TEST_MODE", "1"),
        ov,
    ]));
    assert_eq!(m.len(), 1);
}

#[test]
fn fs_write_never_reaches_the_lutris_data_folder() {
    let t = tempfile::tempdir().unwrap();
    let lutris = t.path().join("lutris");
    std::fs::create_dir_all(lutris.join("games")).unwrap();
    let other = t.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let got = without_lutris_data(
        vec![
            lutris.clone(),
            lutris.join("games"),
            t.path().to_path_buf(),
            other.clone(),
        ],
        std::slice::from_ref(&lutris),
    );
    assert_eq!(
        got,
        vec![other],
        "the folder, a folder inside it and a parent of it are all dropped"
    );
}

#[test]
fn two_rescans_never_run_at_the_same_time() {
    // r24-HL-9: concurrent scans could both insert a new extension and orphan its process
    use std::sync::atomic::Ordering::SeqCst;
    let t = tempfile::tempdir().unwrap();
    let host =
        std::sync::Arc::new(ExtHost::new(HostConfig::new(HostPaths::under(t.path()))).unwrap());
    let mut hs = vec![];
    for _ in 0..8 {
        let h = host.clone();
        hs.push(std::thread::spawn(move || {
            for _ in 0..5 {
                h.rescan();
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    assert_eq!(
        host.inner.rescan_max.load(SeqCst),
        1,
        "never two scans at once"
    );
}

#[test]
fn two_rebuilds_never_run_at_the_same_time() {
    // The reaper rebuilds after another process changed state.db while an enable or a
    // disable of this host may rebuild too: a build that read the old state must not publish
    // after the one that read the new state.
    use std::sync::atomic::Ordering::SeqCst;
    let t = tempfile::tempdir().unwrap();
    let host =
        std::sync::Arc::new(ExtHost::new(HostConfig::new(HostPaths::under(t.path()))).unwrap());
    let mut hs = vec![];
    for _ in 0..8 {
        let h = host.clone();
        hs.push(std::thread::spawn(move || {
            for _ in 0..5 {
                h.rebuild_registries();
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    assert_eq!(
        host.inner.rebuild_max.load(SeqCst),
        1,
        "never two builds at once"
    );
}

#[test]
fn the_sandbox_switch_is_read_from_the_variable() {
    assert!(sandbox_from(&env(&[])));
    assert!(!sandbox_from(&env(&[("LCO_EXT_SANDBOX", "off")])));
}
