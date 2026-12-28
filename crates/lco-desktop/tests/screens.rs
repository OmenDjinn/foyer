//! The `idle_*` tests of docs/phase6a-spec.md section 5: the screens-off source. The output model is
//! fed fake Wayland events (gaps #30: a fake event source); the lock screen runs against a stand-in
//! `org.freedesktop.ScreenSaver` on a private bus. Nothing here touches the real session.

use lco_desktop::screens::{Dpms, OutputEvent as E, Outputs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod common;

/// Two outputs as KWin announces them: DP-1 (1920x1080 and more) and DP-2 (2560x1440), both On.
fn two() -> Outputs {
    let mut o = Outputs::default();
    for e in [
        E::Added(10),
        E::Name(10, "DP-1".into()),
        E::Mode(10, 1920, 1080),
        E::Mode(10, 1280, 720),
        E::Added(11),
        E::Name(11, "DP-2".into()),
        E::Mode(11, 2560, 1440),
        E::Dpms(10, Dpms::On),
        E::Dpms(11, Dpms::On),
        E::Synced,
    ] {
        o.apply(e);
    }
    o
}

#[test]
fn idle_dpms_mode() {
    let mut o = two();
    assert!(!o.off(Some("DP-2")), "On is on");
    for (raw, m) in [(1, Dpms::Standby), (2, Dpms::Suspend), (3, Dpms::Off)] {
        assert_eq!(Dpms::from_raw(raw), m);
        o.apply(E::Dpms(11, m));
        assert!(o.off(Some("DP-2")), "{m:?} of the window's output is off");
        o.apply(E::Dpms(11, Dpms::On));
        assert!(!o.off(Some("DP-2")), "back to On is on");
    }
    // another output's events do not change the answer
    o.apply(E::Dpms(10, Dpms::Off));
    assert!(
        !o.off(Some("DP-2")),
        "DP-1 off does not idle a window on DP-2"
    );
    o.apply(E::Removed(10));
    assert!(
        !o.off(Some("DP-2")),
        "DP-1 gone does not idle a window on DP-2"
    );
    // an unknown mode value is never read as off
    assert_eq!(Dpms::from_raw(77), Dpms::On);
    // before the first round trip nothing is decided
    let mut fresh = Outputs::default();
    fresh.apply(E::Added(1));
    assert!(!fresh.off(Some("DP-2")), "not synced yet: on");
}

#[test]
fn idle_output_gone_or_placeholder() {
    let mut o = two();
    o.apply(E::Removed(11));
    assert!(o.off(Some("DP-2")), "the window's output removed is off");
    // the NVIDIA placeholder comes back under the same name with one 640x480 mode
    o.apply(E::Added(12));
    o.apply(E::Name(12, "DP-2".into()));
    o.apply(E::Mode(12, 640, 480));
    assert!(
        o.off(Some("DP-2")),
        "a single-mode 640x480 output is the placeholder: off"
    );
    // the monitor is back: a new global with its real modes
    o.apply(E::Removed(12));
    o.apply(E::Added(13));
    o.apply(E::Name(13, "DP-2".into()));
    o.apply(E::Mode(13, 2560, 1440));
    o.apply(E::Mode(13, 640, 480));
    assert!(
        !o.off(Some("DP-2")),
        "640x480 among other modes is a real monitor"
    );
    // no window output known: off only when every output is off
    let mut all = two();
    assert!(!all.off(None));
    all.apply(E::Dpms(10, Dpms::Off));
    assert!(!all.off(None));
    all.apply(E::Removed(11));
    assert!(all.off(None), "every output off or gone");
}

/// A stand-in of KWin's `org.freedesktop.ScreenSaver`.
struct Saver(Arc<Mutex<bool>>);
#[zbus::interface(name = "org.freedesktop.ScreenSaver")]
impl Saver {
    #[zbus(name = "GetActive")]
    fn get_active(&self) -> bool {
        *self.0.lock().unwrap()
    }
    #[zbus(signal, name = "ActiveChanged")]
    async fn active_changed(
        e: &zbus::object_server::SignalEmitter<'_>,
        active: bool,
    ) -> zbus::Result<()>;
}

fn wait_for(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::yield_now();
    }
}

#[test]
fn idle_lock_screen() {
    let dir = tempfile::tempdir().unwrap();
    let (daemon, addr) = common::start_bus(dir.path(), false).expect("private bus");
    let _daemon = daemon;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    for start in [true, false] {
        let active = Arc::new(Mutex::new(start));
        let (service, client) = rt.block_on(async {
            let s = zbus::connection::Builder::address(addr.as_str())
                .unwrap()
                .name("org.freedesktop.ScreenSaver")
                .unwrap()
                .serve_at("/org/freedesktop/ScreenSaver", Saver(active.clone()))
                .unwrap()
                .build()
                .await
                .unwrap();
            let c = zbus::connection::Builder::address(addr.as_str())
                .unwrap()
                .build()
                .await
                .unwrap();
            (s, c)
        });
        assert_eq!(
            rt.block_on(lco_desktop::screens::lock_active(&client)),
            Ok(start),
            "GetActive answers {start}"
        );
        // the watch: off while GetActive is true, on while false, and it follows ActiveChanged
        let locked = Arc::new(AtomicBool::new(!start));
        let pokes = Arc::new(Mutex::new(0u32));
        let p2 = pokes.clone();
        lco_desktop::screens::watch_lock(
            Some(client.clone()),
            locked.clone(),
            Arc::new(move || *p2.lock().unwrap() += 1),
        );
        wait_for("the first answer", || *pokes.lock().unwrap() >= 1);
        assert_eq!(
            locked.load(Ordering::SeqCst),
            start,
            "GetActive {start} gives locked {start}"
        );
        *active.lock().unwrap() = !start;
        rt.block_on(async {
            let iface = service
                .object_server()
                .interface::<_, Saver>("/org/freedesktop/ScreenSaver")
                .await
                .unwrap();
            Saver::active_changed(iface.signal_emitter(), !start)
                .await
                .unwrap();
        });
        wait_for("ActiveChanged", || locked.load(Ordering::SeqCst) == !start);
        drop((service, client));
    }
}

#[test]
fn the_fake_file_source_follows_its_file() {
    // the fake of the e2e scripts: LCO_SCREENS_FAKE=<file> with on or off
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("screens");
    std::fs::write(&f, "on\n").unwrap();
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    let env =
        |k: &str| (k == lco_desktop::screens::ENV_SCREENS_FAKE).then(|| f.display().to_string());
    let src = lco_desktop::screens::start_with(
        &env,
        None,
        Arc::new(move |off| s2.lock().unwrap().push(off)),
    );
    assert!(!src.off());
    std::fs::write(&f, "off\n").unwrap();
    wait_for("off", || src.off());
    wait_for("the change call", || {
        seen.lock().unwrap().as_slice() == [true]
    });
    // test mode without the variable: never off, and no Wayland or D-Bus connection is made
    let never = lco_desktop::screens::start_with(
        &|k| (k == "LCO_TEST_MODE").then(|| "1".into()),
        None,
        Arc::new(|_| {}),
    );
    assert!(!never.off());
}
