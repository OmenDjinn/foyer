//! The real D-Bus code paths of lco-desktop against STAND-IN services on a private bus.
//!
//! A private `dbus-daemon` (tests/bench/bus.conf style: no service directories, so nothing can be
//! bus-activated) listens on a socket in a temp dir. Stand-in `login1`, `org.kde.Shutdown` and KWin
//! services record what they are asked. Neither the real system bus nor the real session bus is
//! touched: `RealPower` gets explicit connections to the private bus, and the KWin strategies find it
//! through `DBUS_SESSION_BUS_ADDRESS`, which the test sets (and asserts) before the first call.
//! One `#[test]` sets process environment variables, so it is the only one that touches the bus
//! variables; the guard test below uses its own daemon and no environment.

use lco_desktop::activate::{ActivationStrategy, KwinScript, Shows, WindowsRunner};
use lco_desktop::power::{Avail, PowerAction, PowerBackend, PowerError, RealPower};
use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, Mutex};
use zbus::zvariant::OwnedValue;

mod common;
use common::start_bus;

type Log = Arc<Mutex<Vec<String>>>;

/// Every thread of this process pinned to the CPU the caller runs on (threads made meanwhile inherit
/// it); the old masks come back on drop. Holds the threads it pinned.
struct PinAll(Vec<(libc::pid_t, libc::cpu_set_t)>);
impl PinAll {
    fn new() -> PinAll {
        let size = std::mem::size_of::<libc::cpu_set_t>();
        // SAFETY: plain syscalls on this process's own threads with stack-owned masks
        let cpu = unsafe { libc::sched_getcpu() };
        assert!(cpu >= 0, "sched_getcpu");
        let mut old = vec![];
        for e in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
            let Ok(tid) = e.file_name().to_string_lossy().parse::<libc::pid_t>() else {
                continue;
            };
            unsafe {
                let mut was: libc::cpu_set_t = std::mem::zeroed();
                if libc::sched_getaffinity(tid, size, &mut was) != 0 {
                    continue;
                }
                let mut one: libc::cpu_set_t = std::mem::zeroed();
                libc::CPU_SET(cpu as usize, &mut one);
                if libc::sched_setaffinity(tid, size, &one) == 0 {
                    old.push((tid, was));
                }
            }
        }
        PinAll(old)
    }
}
impl Drop for PinAll {
    fn drop(&mut self) {
        for (tid, m) in &self.0 {
            // SAFETY: as above; a thread that ended meanwhile just fails the call
            unsafe {
                libc::sched_setaffinity(*tid, std::mem::size_of::<libc::cpu_set_t>(), m);
            }
        }
    }
}

/// What the stand-ins do next (tests flip these between steps).
struct Knobs {
    /// `CanPowerOff` answer.
    can_off: String,
    /// `Suspend` holds the call this long before it returns (a polkit prompt that is still open).
    suspend_ms: u64,
    /// `loadScript` result (-1 = refused).
    load_id: i32,
    /// What `Script<id>.run` does.
    run: RunMode,
    /// The Windows runner knows no window.
    runner_empty: bool,
    /// The last script text that was loaded.
    body: String,
    /// The private bus address (the stand-in KWin reports back through it).
    addr: String,
}
#[derive(Clone, Copy)]
enum RunMode {
    /// run the script as KWin would: tell the caller what was found (0 none, 1 gated, 2 raised)
    Report(i32),
    /// run, but never report back
    Silent,
    /// `run` fails with a D-Bus error
    Error,
}
type Shared = Arc<Mutex<Knobs>>;

struct Login1 {
    log: Log,
    fail_with: Option<&'static str>,
    can: &'static str,
    knobs: Shared,
}
#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Login1 {
    #[zbus(name = "Suspend")]
    async fn suspend(&self, interactive: bool) -> zbus::fdo::Result<()> {
        let r = self.rec(format!("logind.Suspend({interactive})"));
        let ms = self.knobs.lock().unwrap().suspend_ms;
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
        r
    }
    #[zbus(name = "Reboot")]
    fn reboot(&self, interactive: bool) -> zbus::fdo::Result<()> {
        self.rec(format!("logind.Reboot({interactive})"))
    }
    #[zbus(name = "PowerOff")]
    fn power_off(&self, interactive: bool) -> zbus::fdo::Result<()> {
        self.rec(format!("logind.PowerOff({interactive})"))
    }
    #[zbus(name = "CanSuspend")]
    fn can_suspend(&self) -> String {
        self.can.into()
    }
    #[zbus(name = "CanReboot")]
    fn can_reboot(&self) -> String {
        "challenge".into()
    }
    #[zbus(name = "CanPowerOff")]
    fn can_power_off(&self) -> String {
        self.knobs.lock().unwrap().can_off.clone()
    }
}
impl Login1 {
    fn rec(&self, s: String) -> zbus::fdo::Result<()> {
        self.log.lock().unwrap().push(s);
        match self.fail_with {
            Some(m) => Err(zbus::fdo::Error::Failed(m.into())),
            None => Ok(()),
        }
    }
}

struct Kde(Log);
#[zbus::interface(name = "org.kde.Shutdown")]
impl Kde {
    #[zbus(name = "logout")]
    fn logout(&self) {
        self.0.lock().unwrap().push("kde.logout".into());
    }
    #[zbus(name = "logoutAndShutdown")]
    fn logout_and_shutdown(&self) {
        self.0.lock().unwrap().push("kde.logoutAndShutdown".into());
    }
    #[zbus(name = "logoutAndReboot")]
    fn logout_and_reboot(&self) {
        self.0.lock().unwrap().push("kde.logoutAndReboot".into());
    }
}

struct Scripting(Log, Shared);
#[zbus::interface(name = "org.kde.kwin.Scripting")]
impl Scripting {
    #[zbus(name = "loadScript")]
    fn load_script(&self, path: String, name: String) -> i32 {
        let body = std::fs::read_to_string(&path).unwrap_or_default();
        self.0.lock().unwrap().push(format!(
            "kwin.loadScript({name}) {}",
            body.contains("w.pid ==")
        ));
        let mut k = self.1.lock().unwrap();
        k.body = body;
        k.load_id
    }
    #[zbus(name = "unloadScript")]
    fn unload_script(&self, name: String) -> bool {
        self.0
            .lock()
            .unwrap()
            .push(format!("kwin.unloadScript({name})"));
        true
    }
}
struct ScriptObj(Log, Shared);
#[zbus::interface(name = "org.kde.kwin.Script")]
impl ScriptObj {
    #[zbus(name = "run")]
    async fn run(&self) -> zbus::fdo::Result<()> {
        self.0.lock().unwrap().push("kwin.run".into());
        let (mode, body, addr) = {
            let k = self.1.lock().unwrap();
            (k.run, k.body.clone(), k.addr.clone())
        };
        match mode {
            RunMode::Error => Err(zbus::fdo::Error::Failed("script crashed".into())),
            RunMode::Silent => Ok(()),
            RunMode::Report(state) => {
                // what KWin's callDBus does with the script's last line
                let svc = body
                    .split("callDBus(\"")
                    .nth(1)
                    .and_then(|r| r.split('"').next())
                    .expect("the script reports back")
                    .to_owned();
                let c = zbus::connection::Builder::address(addr.as_str())
                    .unwrap()
                    .build()
                    .await
                    .unwrap();
                c.call_method(
                    Some(svc.as_str()),
                    "/org/lutris_console/Activate",
                    Some("org.lutris_console.Activate"),
                    "Report",
                    &(state,),
                )
                .await
                .unwrap();
                Ok(())
            }
        }
    }
}
struct Runner(Log, Shared);
#[allow(clippy::type_complexity)]
#[zbus::interface(name = "org.kde.krunner1")]
impl Runner {
    #[zbus(name = "Match")]
    fn match_(
        &self,
        q: String,
    ) -> Vec<(
        String,
        String,
        String,
        i32, // what KWin really sends (a(sssida{sv})); its introspection XML says u, and is wrong
        f64,
        HashMap<String, OwnedValue>,
    )> {
        self.0.lock().unwrap().push(format!("runner.Match({q})"));
        // the real runner matches by window title: a title nobody has gives an empty list
        if self.1.lock().unwrap().runner_empty || q != "Foyer" {
            return vec![];
        }
        vec![
            (
                "0_other".into(),
                "Foyer (old)".into(),
                "".into(),
                0,
                0.5,
                HashMap::new(),
            ),
            ("0_ours".into(), q, "".into(), 0, 1.0, HashMap::new()),
        ]
    }
    #[zbus(name = "Run")]
    fn run(&self, id: String, action: String) {
        self.0
            .lock()
            .unwrap()
            .push(format!("runner.Run({id},{action:?})"));
    }
}

#[test]
fn a_failed_bus_start_leaves_no_daemon_behind() {
    // r21-TP-6: kill by pid, our own child only
    let dir = tempfile::tempdir().unwrap();
    let (pid, _) = start_bus(dir.path(), true).err().expect("sabotaged");
    assert!(
        !std::path::Path::new(&format!("/proc/{pid}")).exists(),
        "dbus-daemon {pid} is still running after a failed start"
    );
}

async fn service(addr: &str, name: &str) -> zbus::connection::Builder<'static> {
    zbus::connection::Builder::address(addr)
        .unwrap()
        .name(name.to_owned())
        .unwrap()
}

#[test]
fn real_code_paths_against_stand_in_services() {
    if Command::new("dbus-daemon")
        .arg("--version")
        .output()
        .is_err()
    {
        // a gate that skips itself passes without testing anything: fail loudly instead
        panic!("dbus-daemon is not installed; this test needs it (package: dbus)");
    }
    let dir = tempfile::tempdir().unwrap();
    let (daemon, addr) = start_bus(dir.path(), false).expect("private bus");
    let _daemon = daemon;
    // From here on the "session bus" of this process is the private one. Single test, so no race.
    unsafe {
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &addr);
        std::env::set_var("XDG_RUNTIME_DIR", dir.path());
    }
    assert_eq!(std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap(), addr);

    let log: Log = Arc::default();
    let knobs: Shared = Arc::new(Mutex::new(Knobs {
        // what real logind returns for a block inhibitor held by the user's own uid
        can_off: "inhibited".into(),
        suspend_ms: 0,
        load_id: 7,
        run: RunMode::Report(2),
        runner_empty: false,
        body: String::new(),
        addr: addr.clone(),
    }));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let (system, session, _keep) = rt.block_on(async {
        let logind = service(&addr, "org.freedesktop.login1")
            .await
            .serve_at(
                "/org/freedesktop/login1",
                Login1 {
                    log: log.clone(),
                    fail_with: None,
                    can: "yes",
                    knobs: knobs.clone(),
                },
            )
            .unwrap()
            .build()
            .await
            .unwrap();
        let kde = service(&addr, "org.kde.Shutdown")
            .await
            .serve_at("/Shutdown", Kde(log.clone()))
            .unwrap()
            .build()
            .await
            .unwrap();
        let kwin = service(&addr, "org.kde.KWin")
            .await
            .serve_at("/Scripting", Scripting(log.clone(), knobs.clone()))
            .unwrap()
            .serve_at("/Scripting/Script7", ScriptObj(log.clone(), knobs.clone()))
            .unwrap()
            .serve_at("/WindowsRunner", Runner(log.clone(), knobs.clone()))
            .unwrap()
            .build()
            .await
            .unwrap();
        // the client side: two plain connections (stand-ins for system and session)
        let sys = zbus::connection::Builder::address(addr.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let ses = zbus::connection::Builder::address(addr.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        (sys, ses, (logind, kde, kwin))
    });
    let take = || std::mem::take(&mut *log.lock().unwrap());

    // ---- power
    let p = RealPower::with_connections(system.clone(), session.clone());
    assert_eq!(p.available(PowerAction::Sleep), Ok(Avail::Yes));
    assert_eq!(p.available(PowerAction::Restart), Ok(Avail::Challenge));
    assert_eq!(p.available(PowerAction::ShutDown), Ok(Avail::Blocked));
    assert_eq!(p.available(PowerAction::LogOut), Ok(Avail::Yes));
    // a block inhibitor is held (logind says so in CanPowerOff): Blocked, and nothing is sent
    assert_eq!(p.perform(PowerAction::ShutDown), Err(PowerError::Blocked));
    assert!(
        take().is_empty(),
        "a blocked request must not reach KDE or logind"
    );
    // the other users' form of the answer is the same decision
    knobs.lock().unwrap().can_off = "inhibitor-blocked".into();
    assert_eq!(p.perform(PowerAction::ShutDown), Err(PowerError::Blocked));
    assert!(take().is_empty());
    // the inhibitor goes away
    knobs.lock().unwrap().can_off = "yes".into();
    p.perform(PowerAction::Sleep).unwrap();
    p.perform(PowerAction::Restart).unwrap();
    p.perform(PowerAction::ShutDown).unwrap();
    p.perform(PowerAction::LogOut).unwrap();
    assert_eq!(
        take(),
        [
            "logind.Suspend(true)",
            "kde.logoutAndReboot",
            "kde.logoutAndShutdown",
            "kde.logout"
        ]
    );
    // back to back: a request has ended when its answer comes, so the flag is clear and the next
    // request runs (the flag was cleared after the answer was sent, so a request right after it
    // could be refused as Busy: the gate merge's open item, fixed by review 1 of the build)
    for i in 0..200 {
        assert_eq!(p.perform(PowerAction::LogOut), Ok(()), "request {i}");
        assert!(!p.is_pending(), "request {i}: answered, yet still pending");
    }
    assert_eq!(take(), vec!["kde.logout"; 200]);
    // back to back: a request that answered has cleared its pending flag before the caller sees the
    // answer, so the next one is never refused as Busy. With the caller and the bus runtime on one CPU
    // the old order (answer first, flag after) failed at once; on many idle CPUs it almost never did.
    {
        let pinned = PinAll::new();
        assert!(
            pinned.0.len() >= 2,
            "the caller and the bus runtime are pinned"
        );
        for i in 0..300 {
            assert_eq!(p.perform(PowerAction::Sleep), Ok(()), "request {i}");
        }
    }
    assert_eq!(take().len(), 300);

    // ---- power: a request that waits (a prompt that is still open) (r3-CD-6)
    knobs.lock().unwrap().suspend_ms = 1500;
    let slow = RealPower::with_connections(system.clone(), session.clone())
        .with_interactive_timeout(std::time::Duration::from_secs(20));
    std::thread::scope(|sc| {
        let first = sc.spawn(|| slow.perform(PowerAction::Sleep));
        // wait until the stand-in has the call
        let t = std::time::Instant::now();
        while !log
            .lock()
            .unwrap()
            .iter()
            .any(|l| l == "logind.Suspend(true)")
        {
            assert!(
                t.elapsed() < std::time::Duration::from_secs(10),
                "stand-in never got the call"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // a second request is refused and sends nothing
        assert_eq!(slow.perform(PowerAction::LogOut), Err(PowerError::Busy));
        assert_eq!(slow.perform(PowerAction::Sleep), Err(PowerError::Busy));
        assert_eq!(first.join().unwrap(), Ok(()));
    });
    assert_eq!(
        take(),
        ["logind.Suspend(true)"],
        "only the first request was sent"
    );
    // once it is done, the next one runs
    knobs.lock().unwrap().suspend_ms = 0;
    slow.perform(PowerAction::Sleep).unwrap();
    take();
    // no answer in time: NoAnswer (not Failed). The call is still on the bus, so a second request
    // stays Busy (r21-TP-3) until the stand-in answers; then the flag clears and the next runs.
    knobs.lock().unwrap().suspend_ms = 1500;
    let impatient = RealPower::with_connections(system.clone(), session.clone())
        .with_interactive_timeout(std::time::Duration::from_millis(200));
    assert_eq!(
        impatient.perform(PowerAction::Sleep),
        Err(PowerError::NoAnswer)
    );
    assert!(impatient.is_pending(), "the held call is still on the bus");
    assert_eq!(impatient.perform(PowerAction::Sleep), Err(PowerError::Busy));
    assert_eq!(
        impatient.perform(PowerAction::LogOut),
        Err(PowerError::Busy)
    );
    let t = std::time::Instant::now();
    while impatient.is_pending() {
        assert!(
            t.elapsed() < std::time::Duration::from_secs(10),
            "the flag never cleared after the stand-in answered"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        take(),
        ["logind.Suspend(true)"],
        "the Busy presses sent nothing"
    );
    knobs.lock().unwrap().suspend_ms = 0;
    impatient.perform(PowerAction::Sleep).unwrap();
    take();

    // a call that never answers: the task gives it up at its cap and the flag clears, so Busy is
    // not permanent (r21-TP-3). The stand-in holds the call for 8 s; the cap is 300 ms.
    knobs.lock().unwrap().suspend_ms = 8000;
    let capped = RealPower::with_connections(system.clone(), session.clone())
        .with_interactive_timeout(std::time::Duration::from_millis(100))
        .with_task_cap(std::time::Duration::from_millis(300));
    let t0 = std::time::Instant::now();
    assert_eq!(
        capped.perform(PowerAction::Sleep),
        Err(PowerError::NoAnswer)
    );
    assert!(capped.is_pending());
    assert_eq!(capped.perform(PowerAction::Sleep), Err(PowerError::Busy));
    while capped.is_pending() {
        assert!(
            t0.elapsed() < std::time::Duration::from_secs(5),
            "the flag never cleared although the cap passed"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        t0.elapsed() < std::time::Duration::from_secs(6),
        "cleared by the cap, not by the stand-in's answer"
    );
    knobs.lock().unwrap().suspend_ms = 0;
    capped.perform(PowerAction::Sleep).unwrap();
    take();

    // ---- power: no KDE service -> logind fallback; an inhibitor is reported as Blocked
    rt.block_on(async { session.release_name("org.kde.Shutdown").await.ok() });
    // the stand-in KDE connection owns the name; drop it
    drop(_keep.1);
    // wait until the bus no longer lists the name (a fixed sleep was flaky under load, r2 F1)
    let t_gone = std::time::Instant::now();
    while p.available(PowerAction::LogOut) != Ok(Avail::Na) {
        assert!(
            t_gone.elapsed() < std::time::Duration::from_secs(10),
            "the stand-in KDE name never went away"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(p.available(PowerAction::LogOut), Ok(Avail::Na));
    p.perform(PowerAction::Restart).unwrap();
    p.perform(PowerAction::ShutDown).unwrap();
    assert_eq!(take(), ["logind.Reboot(true)", "logind.PowerOff(true)"]);
    knobs.lock().unwrap().can_off = "challenge-inhibitor-blocked".into();
    assert_eq!(p.perform(PowerAction::ShutDown), Err(PowerError::Blocked));
    knobs.lock().unwrap().can_off = "yes".into();
    assert!(take().is_empty());
    assert!(matches!(
        p.perform(PowerAction::LogOut),
        Err(PowerError::Failed(_))
    ));
    assert!(take().is_empty());

    // ---- window activation: sequence and script text
    KwinScript::cleanup_leak();
    let unload_look = "kwin.unloadScript(lutris-console-look)";
    let unload_shows = "kwin.unloadScript(lutris-console-shows)";
    assert_eq!(
        take(),
        [
            "kwin.unloadScript(lutris-console-activate)",
            unload_look,
            unload_shows
        ]
    );
    KwinScript::new(4242).try_activate().unwrap();
    assert_eq!(
        take(),
        [
            "kwin.unloadScript(lutris-console-activate)",
            "kwin.loadScript(lutris-console-activate) true",
            "kwin.run",
            "kwin.unloadScript(lutris-console-activate)",
        ]
    );
    let script = std::fs::read_to_string(dir.path().join("lutris-console/activate.js")).unwrap();
    assert!(script.contains("w.pid == 4242"));
    // ---- window activation: the failure and no-match paths (r6-SF-04, DK-2, DK-5)
    let unload = "kwin.unloadScript(lutris-console-activate)";
    // KWin refuses to load: Err, nothing runs, the name is unloaded again
    knobs.lock().unwrap().load_id = -1;
    assert!(KwinScript::new(4242).try_activate().is_err());
    assert_eq!(
        take(),
        [
            unload,
            "kwin.loadScript(lutris-console-activate) true",
            unload
        ]
    );
    knobs.lock().unwrap().load_id = 7;
    // run fails: Err, and the script is still unloaded
    knobs.lock().unwrap().run = RunMode::Error;
    assert!(KwinScript::new(4242).try_activate().is_err());
    assert_eq!(
        take(),
        [
            unload,
            "kwin.loadScript(lutris-console-activate) true",
            "kwin.run",
            unload
        ]
    );
    // the script ran but found no window of ours: Err (it used to be Ok, so the chain stopped)
    knobs.lock().unwrap().run = RunMode::Report(0);
    let e = KwinScript::new(4242).try_activate().unwrap_err();
    assert!(e.contains("no window"), "{e}");
    assert_eq!(*take().last().unwrap(), unload);
    // a window that a gate kept from taking the focus is still a success (it asked for attention)
    knobs.lock().unwrap().run = RunMode::Report(1);
    KwinScript::new(4242).try_activate().unwrap();
    take();
    // the script never reports: Err after the wait, still unloaded
    knobs.lock().unwrap().run = RunMode::Silent;
    let t = std::time::Instant::now();
    let e = KwinScript::new(4242).try_activate().unwrap_err();
    assert!(e.contains("did not report"), "{e}");
    assert!(t.elapsed() >= lco_desktop::activate::REPORT_WAIT);
    assert_eq!(*take().last().unwrap(), unload);
    // ---- "does the game still have a window?": yes, no, and no answer; the activation script of
    // the same moment is never replaced (its own name)
    for (run, answer) in [(2, true), (0, false)] {
        knobs.lock().unwrap().run = RunMode::Report(run);
        assert_eq!(
            KwinScript::game_has_window(&[4242], Some(42)),
            Ok(answer),
            "{run}"
        );
        let calls = take();
        assert!(!calls.iter().any(|c| c.contains("activate")), "{calls:?}");
        assert_eq!(*calls.last().unwrap(), unload_look);
    }
    knobs.lock().unwrap().load_id = -1;
    assert!(KwinScript::game_has_window(&[4242], None).is_err());
    knobs.lock().unwrap().load_id = 7;
    knobs.lock().unwrap().run = RunMode::Silent;
    let t = std::time::Instant::now();
    assert!(KwinScript::game_has_window(&[4242], None).is_err());
    assert!(t.elapsed() >= lco_desktop::activate::REPORT_WAIT);
    assert_eq!(*take().last().unwrap(), unload_look);
    // ---- "how much of the screen has the game?", asked once a second while a game starts
    for (run, answer) in [(0, Shows::Nothing), (1, Shows::Part), (2, Shows::Full)] {
        knobs.lock().unwrap().run = RunMode::Report(run);
        assert_eq!(KwinScript::game_shows(&[4242], Some(42)), Ok(answer));
        let calls = take();
        let others = ["activate", "-look"];
        assert!(
            !calls.iter().any(|c| others.iter().any(|o| c.contains(o))),
            "{calls:?}"
        );
        assert_eq!(*calls.last().unwrap(), unload_shows);
    }
    knobs.lock().unwrap().load_id = -1;
    assert!(KwinScript::game_shows(&[4242], None).is_err());
    knobs.lock().unwrap().load_id = 7;
    knobs.lock().unwrap().run = RunMode::Silent;
    assert!(KwinScript::game_shows(&[4242], None).is_err());
    assert_eq!(*take().last().unwrap(), unload_shows);
    knobs.lock().unwrap().run = RunMode::Report(2);
    // the chain: a script that found nothing hands over to the WindowsRunner, which runs
    {
        use lco_desktop::activate::{Activator, Chain};
        knobs.lock().unwrap().run = RunMode::Report(0);
        let chain = Chain::new(vec![
            Box::new(KwinScript::new(4242)),
            Box::new(WindowsRunner::new("Foyer")),
        ])
        .with_debounce(std::time::Duration::ZERO);
        assert_eq!(
            chain.bring_to_front(),
            lco_desktop::activate::ActivationResult::Requested(
                lco_desktop::activate::Strategy::WindowsRunner
            )
        );
        let l = take();
        assert!(
            l.contains(&"kwin.run".to_string())
                && l.contains(&"runner.Run(0_ours,\"\")".to_string()),
            "{l:?}"
        );
        knobs.lock().unwrap().run = RunMode::Report(2);
    }
    // the runner knows no window: Err
    knobs.lock().unwrap().runner_empty = true;
    assert!(WindowsRunner::new("Foyer").try_activate().is_err());
    take();
    knobs.lock().unwrap().runner_empty = false;
    WindowsRunner::new("Foyer").try_activate().unwrap();
    assert_eq!(take(), ["runner.Match(Foyer)", "runner.Run(0_ours,\"\")"]);
    assert!(WindowsRunner::new("Nope").try_activate().is_err()); // no window of that title
    assert_eq!(take(), ["runner.Match(Nope)"], "and nothing was run");

    drop(rt);
}
