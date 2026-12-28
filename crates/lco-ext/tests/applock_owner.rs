//! `ExtHost::new` takes the schema owner from the app-lock proof, not from the extension host lock
//! (phase 4 spec 4.6, review 3 code-1, R3-3), with the owner check of `lco_state::applock`
//! switched on as the console does at start. The check is a process-wide switch, so this binary
//! holds one test only: no other test can run while it is on.

mod common;
use common::*;
use lco_ext::host::{ExtHost, HostConfig, START_CONSOLE_FIRST};
use std::os::fd::AsRawFd;

#[test]
fn with_the_check_on_only_the_app_lock_holder_migrates_whoever_has_the_host_lock() {
    const { assert!(3 < lco_state::db::LATEST) };
    lco_state::applock::enforce(true);
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    old_state_db(&paths.state_db());
    let before = std::fs::read(paths.state_db()).unwrap();

    // no app lock: the host lock is free and this host gets it, yet it does not migrate
    assert!(!lco_state::applock::held());
    let err = match ExtHost::new(HostConfig::new(paths.clone())) {
        Ok(h) => {
            h.shutdown();
            panic!("a host without the app lock opened a version 3 file");
        }
        Err(e) => e,
    };
    assert!(err.contains(START_CONSOLE_FIRST), "{err}");
    assert_eq!(
        std::fs::read(paths.state_db()).unwrap(),
        before,
        "untouched"
    );

    // the app lock taken, and the extension host lock held by someone else: it migrates
    std::fs::create_dir_all(&paths.runtime_root).unwrap();
    let host_lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(paths.runtime_root.join("host.lock"))
        .unwrap();
    assert_eq!(
        unsafe { libc::flock(host_lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
    let app_lock = lco_state::applock::AppLock::take(&paths.data_root)
        .unwrap()
        .expect("the app lock is free");
    let host = ExtHost::new(HostConfig::new(paths.clone())).expect("the lock holder opens it");
    assert!(!host.is_owner(), "another holder runs the extensions");
    assert_eq!(version_of(&paths.state_db()), lco_state::db::LATEST);
    host.shared_state()
        .lock()
        .unwrap()
        .kv_set("p4.test", "yes")
        .unwrap();
    host.shutdown();
    drop(host);

    // a command never migrates, even in the process that holds the app lock
    drop(app_lock);
    let tmp2 = tempfile::tempdir_in(scratch()).unwrap();
    let paths2 = lco_ext::HostPaths::under(tmp2.path());
    old_state_db(&paths2.state_db());
    let _app_lock2 = lco_state::applock::AppLock::take(&paths2.data_root)
        .unwrap()
        .unwrap();
    let mut cfg = HostConfig::new(paths2.clone());
    cfg.schema_owner = false;
    let err = ExtHost::new(cfg).err().expect("refused");
    assert!(err.contains(START_CONSOLE_FIRST), "{err}");
    assert_eq!(version_of(&paths2.state_db()), 3);
}
