//! End-to-end tests of launch, tracker and stop against real Lutris, inside the hidden
//! nested KWin sandbox (`tests/bench/run-hidden.sh`). They are `#[ignore]`d for a plain
//! `cargo test`: they only make sense inside the sandbox, where HOME and every XDG dir are
//! a fixture. Run them with `tests/integration-core/run.sh`.
//!
//! Scenarios (one test function each, one sandbox each):
//!   cold      no Lutris GUI running: launch, Running, natural end, Idle, stop
//!   gui       a Lutris GUI instance is already running (single-instance hand-off): same
//!   f5_cold / f5_gui   global, runner and game launch options reach the game
//!
//! Every scenario writes `$LGUI_FIXTURE/it-<name>.txt` (PASS / FAIL / INFO lines), then
//! the marker file `$LGUI_FIXTURE/done` that makes the harness take its screenshot.

mod common;
use common::alive;
use lco_core::launch::Launcher;
use lco_core::library::Library;
use lco_core::paths::LutrisPaths;
use lco_core::stop::{StopOptions, stop_group};
use lco_core::tracker::{RunningGame, Tracker, TrackerConfig, TrackerEvent};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const BENCH: i64 = 900001;
const SECOND: i64 = 900002;

struct Ctx {
    name: String,
    fixture: PathBuf,
    lines: Vec<String>,
    failed: bool,
    t0: Instant,
}

impl Ctx {
    fn new(name: &str) -> Ctx {
        let fixture = PathBuf::from(
            std::env::var("LGUI_FIXTURE")
                .expect("LGUI_FIXTURE: run inside tests/bench/run-hidden.sh"),
        );
        Ctx {
            name: name.into(),
            fixture,
            lines: vec![],
            failed: false,
            t0: Instant::now(),
        }
    }
    fn info(&mut self, s: impl AsRef<str>) {
        let l = format!(
            "INFO  [{:6.2}s] {}",
            self.t0.elapsed().as_secs_f64(),
            s.as_ref()
        );
        println!("{l}");
        self.lines.push(l);
    }
    fn check(&mut self, ok: bool, s: impl AsRef<str>) -> bool {
        let l = format!(
            "{} [{:6.2}s] {}",
            if ok { "PASS " } else { "FAIL " },
            self.t0.elapsed().as_secs_f64(),
            s.as_ref()
        );
        println!("{l}");
        self.lines.push(l);
        self.failed |= !ok;
        ok
    }
    fn markers(&self) -> PathBuf {
        self.fixture.join("markers")
    }
    fn finish(mut self, hold: Duration) -> bool {
        let _ = std::fs::write(
            self.fixture.join(format!("it-{}.txt", self.name)),
            self.lines.join("\n") + "\n",
        );
        // the harness screenshots shortly after this file appears
        let _ = std::fs::write(self.fixture.join("done"), "done\n");
        std::thread::sleep(hold);
        let failed = self.failed;
        self.lines.clear();
        failed
    }
}

fn run(name: &str, hold: Duration, body: impl FnOnce(&mut Ctx, &mut Vec<Child>)) {
    let mut ctx = Ctx::new(name);
    let mut kids: Vec<Child> = Vec::new();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&mut ctx, &mut kids)));
    if let Err(p) = r {
        let msg = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        ctx.check(false, format!("scenario panicked: {msg}"));
    }
    let failed = ctx.finish(hold);
    // children we started (GUI, bystander), by handle
    for k in &mut kids {
        let _ = k.kill();
        let _ = k.wait();
    }
    assert!(!failed, "scenario {name} had failures, see it-{name}.txt");
}

/// Wait for a tracker event satisfying `pred`; returns when it arrived and the groups.
fn wait_event(
    rx: &Receiver<TrackerEvent>,
    timeout: Duration,
    pred: impl Fn(&[RunningGame]) -> bool,
) -> Option<(Instant, Vec<RunningGame>)> {
    let end = Instant::now() + timeout;
    loop {
        let left = end.checked_duration_since(Instant::now())?;
        match rx.recv_timeout(left) {
            Ok(TrackerEvent::Running(v)) if pred(&v) => return Some((Instant::now(), v)),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

fn has(v: &[RunningGame], id: i64) -> bool {
    v.iter().any(|g| g.game_id == Some(id))
}

fn read_marker(ctx: &Ctx, slug: &str, kind: &str) -> Option<serde_json::Value> {
    let p = ctx.markers().join(format!("{slug}.{kind}.json"));
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

fn wait_marker(ctx: &Ctx, slug: &str, kind: &str, timeout: Duration) -> Option<serde_json::Value> {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        if let Some(v) = read_marker(ctx, slug, kind) {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

fn clear_markers(ctx: &Ctx) {
    if let Ok(rd) = std::fs::read_dir(ctx.markers()) {
        for e in rd.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

struct World {
    tracker: Tracker,
    rx: Receiver<TrackerEvent>,
    launcher: Launcher,
    paths: LutrisPaths,
}

fn world(ctx: &mut Ctx) -> World {
    // explicit paths (spec 4.9: tests never resolve the Lutris folder): the sandbox's
    // XDG_DATA_HOME is $LGUI_FIXTURE/data (isolate.sh), and the fixture has no lutris.conf
    let paths = LutrisPaths::for_data_dir(ctx.fixture.join("data/lutris"));
    ctx.info(format!("lutris data dir {}", paths.data_dir.display()));
    // the Lutris these scenarios start finds its folder through XDG_DATA_HOME: the same one
    ctx.check(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) == Some(ctx.fixture.join("data")),
        "XDG_DATA_HOME is the fixture's data folder (the Lutris started here reads the same pga.db)",
    );
    ctx.check(paths.pga_path.is_file(), "the fixture's pga.db is there");
    let lib = Library::load(&paths).expect("library loads");
    ctx.check(
        lib.by_id(BENCH).is_some(),
        "fixture library has Bench Sleeper (900001)",
    );
    let launcher = Launcher::resolve("").expect("lutris found");
    ctx.info(format!("lutris binary: {}", launcher.lutris_bin.display()));
    let (tx, rx) = channel();
    let tracker = Tracker::spawn(TrackerConfig::default(), lib.games().to_vec(), tx);
    let first = wait_event(&rx, Duration::from_secs(5), |_| true);
    ctx.check(
        first.as_ref().is_some_and(|(_, v)| v.is_empty()),
        "tracker starts idle with an empty first event",
    );
    World {
        tracker,
        rx,
        launcher,
        paths,
    }
}

/// Start the Lutris GUI (no arguments) and wait until it owns its bus name.
fn start_gui(ctx: &mut Ctx, w: &World, kids: &mut Vec<Child>) {
    let mut cmd = Command::new(&w.launcher.lutris_bin);
    cmd.env("GDK_BACKEND", "wayland")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, _) in std::env::vars() {
        if k.starts_with("SLINT_") || k.starts_with("LCO_") {
            cmd.env_remove(k);
        }
    }
    let child = cmd.spawn().expect("start lutris GUI");
    let pid = child.id();
    kids.push(child);
    let t = Instant::now();
    let mut up = false;
    while t.elapsed() < Duration::from_secs(40) {
        let out = Command::new("/usr/bin/busctl")
            .args(["--user", "--no-pager", "list"])
            .output();
        if out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("net.lutris.Lutris")) {
            up = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    ctx.check(
        up,
        format!("Lutris GUI (pid {pid}) owns net.lutris.Lutris on the private bus"),
    );
    ctx.info(format!("GUI up after {:.1}s", t.elapsed().as_secs_f64()));
    std::thread::sleep(Duration::from_secs(2));
    ctx.check(alive(pid), "GUI process alive");
}

/// Wait (cold scenario) until no Lutris instance of ours is left, so the next launch is
/// cold again.
fn wait_no_lutris(ctx: &mut Ctx, kids: &[Child]) {
    let gui: Vec<u32> = kids.iter().map(|k| k.id()).collect();
    let t = Instant::now();
    loop {
        let n = lutris_processes()
            .into_iter()
            .filter(|p| !gui.contains(p))
            .count();
        if n == 0 || t.elapsed() > Duration::from_secs(15) {
            ctx.info(format!(
                "lutris processes left after {:.1}s: {n}",
                t.elapsed().as_secs_f64()
            ));
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn lutris_processes() -> Vec<u32> {
    let mut v = Vec::new();
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let cmd = std::fs::read(e.path().join("cmdline")).unwrap_or_default();
        let cmd = String::from_utf8_lossy(&cmd).replace('\0', " ");
        if (cmd.contains("/usr/bin/lutris") || cmd.contains("bin/lutris "))
            && !cmd.contains("lutris-wrapper")
            && alive(pid)
        {
            v.push(pid);
        }
    }
    v
}

fn no_lutris_config_dir(ctx: &mut Ctx) {
    let cfg = ctx.fixture.join("config/lutris");
    ctx.check(!cfg.exists(), format!("{} was not created", cfg.display()));
    let home_cfg = ctx.fixture.join("home/.config/lutris");
    ctx.check(
        !home_cfg.exists(),
        format!("{} was not created", home_cfg.display()),
    );
}

/// launch -> Running (<= 10 s) -> natural end -> Idle (<= 3 s)
fn phase_launch_and_idle(ctx: &mut Ctx, w: &World, hand_off: bool) {
    clear_markers(ctx);
    let t = Instant::now();
    w.launcher.launch(BENCH).expect("spawn lutris");
    w.tracker.poke();
    let ev = wait_event(&w.rx, Duration::from_secs(10), |v| has(v, BENCH));
    let Some((at, groups)) = ev else {
        ctx.check(false, "tracker reported Running for 900001 within 10 s");
        return;
    };
    let lat = at.duration_since(t).as_secs_f64();
    ctx.check(
        lat <= 10.0,
        format!("Running reported {lat:.2}s after spawn (limit 10 s, hand_off={hand_off})"),
    );
    let mut g = groups
        .iter()
        .find(|g| g.game_id == Some(BENCH))
        .unwrap()
        .clone();
    ctx.info(format!(
        "first sight: name {:?} wrapper {} pids {:?} can_stop {}",
        g.name, g.wrapper_pid, g.pids, g.can_stop
    ));
    ctx.check(
        g.name == "Bench Sleeper" && g.can_stop && g.pids.contains(&g.wrapper_pid),
        "group has the right name, wrapper and can_stop",
    );
    // the wrapper can be seen a moment before the game process exists: members changing is an event
    if g.pids.len() < 2 {
        let more = wait_event(&w.rx, Duration::from_secs(5), |v| {
            v.iter()
                .any(|x| x.game_id == Some(BENCH) && x.pids.len() >= 2)
        });
        if let Some((_, v)) = more {
            g = v.into_iter().find(|x| x.game_id == Some(BENCH)).unwrap();
        }
    }
    ctx.info(format!("group: pids {:?}", g.pids));
    ctx.check(
        g.pids.len() >= 2,
        "group holds the wrapper and the game process",
    );
    let started = wait_marker(ctx, "bench-sleeper", "started", Duration::from_secs(5));
    ctx.check(
        started.is_some(),
        "game marker bench-sleeper.started.json exists",
    );
    if let Some(m) = &started {
        let uuid = m["env"]["LUTRIS_GAME_UUID"].as_str().unwrap_or("");
        ctx.check(
            uuid == g.uuid && !uuid.is_empty(),
            "the tracked uuid is the game's LUTRIS_GAME_UUID",
        );
    }
    // when does the group really end? an independent /proc poll
    let end_by = Instant::now() + Duration::from_secs(60);
    let mut t_end = None;
    while Instant::now() < end_by {
        if !g.pids.iter().any(|p| alive(*p)) {
            t_end = Some(Instant::now());
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let Some(t_end) = t_end else {
        ctx.check(false, "the fixture game ended on its own");
        return;
    };
    ctx.info(format!(
        "game group gone {:.1}s after spawn",
        t_end.duration_since(t).as_secs_f64()
    ));
    let idle = wait_event(&w.rx, Duration::from_secs(10), |v| !has(v, BENCH));
    match idle {
        Some((at, v)) => {
            let d = at.saturating_duration_since(t_end).as_secs_f64();
            ctx.check(
                d <= 3.0,
                format!("Idle reported {d:.2}s after the group ended (limit 3 s)"),
            );
            ctx.check(v.is_empty(), "no other group reported");
        }
        None => {
            ctx.check(false, "tracker reported Idle after the game ended");
        }
    }
    let ended = read_marker(ctx, "bench-sleeper", "ended");
    ctx.check(
        ended.is_some_and(|m| m["signal"].is_null()),
        "the game ended by itself (ended marker without signal)",
    );
}

/// Two games running; stop one; the other one and a lookalike bystander must survive.
fn phase_stop(ctx: &mut Ctx, w: &World, kids: &mut Vec<Child>) {
    clear_markers(ctx);
    // a bystander: our own uid, carries a LUTRIS_GAME_UUID, but is not under a wrapper
    let by = Command::new("sleep")
        .arg("300")
        .env("LUTRIS_GAME_UUID", "bystander-uuid")
        .env("GAME_NAME", "Bystander")
        .stdin(Stdio::null())
        .spawn()
        .expect("bystander");
    let by_pid = by.id();
    kids.push(by);
    w.launcher.launch(BENCH).expect("spawn 1");
    w.tracker.poke();
    let first = wait_event(&w.rx, Duration::from_secs(15), |v| has(v, BENCH));
    ctx.check(first.is_some(), "stop phase: 900001 running");
    // the second game goes through the same launcher
    w.launcher.launch(SECOND).expect("spawn 2");
    w.tracker.poke();
    let both = wait_event(&w.rx, Duration::from_secs(20), |v| {
        has(v, BENCH) && has(v, SECOND)
    });
    let Some((_, groups)) = both else {
        ctx.check(false, "stop phase: both 900001 and 900002 running");
        return;
    };
    ctx.check(true, "stop phase: both 900001 and 900002 running");
    ctx.check(
        groups.len() == 2,
        format!(
            "exactly two groups (the bystander is no group): {}",
            groups.len()
        ),
    );
    let g1 = groups
        .iter()
        .find(|g| g.game_id == Some(BENCH))
        .unwrap()
        .clone();
    let g2 = groups
        .iter()
        .find(|g| g.game_id == Some(SECOND))
        .unwrap()
        .clone();
    ctx.check(
        g1.uuid != g2.uuid && g1.pids.iter().all(|p| !g2.pids.contains(p)),
        "the groups are disjoint",
    );
    let t = Instant::now();
    let res = stop_group(&g1, &StopOptions::default());
    let took = t.elapsed().as_secs_f64();
    ctx.info(format!(
        "stop_group: terminated {:?} killed {:?} skipped {:?} empty {} in {took:.2}s",
        res.terminated, res.killed, res.skipped, res.group_empty
    ));
    ctx.check(res.group_empty, "stop_group emptied the group");
    ctx.check(
        res.terminated.is_empty(),
        "no SIGTERM: games are killed straight away",
    );
    ctx.check(
        res.killed.contains(&g1.wrapper_pid),
        "SIGKILL went to the wrapper and the group",
    );
    ctx.check(took < 8.0, format!("stop took {took:.2}s"));
    let idle1 = wait_event(&w.rx, Duration::from_secs(6), |v| !has(v, BENCH));
    ctx.check(idle1.is_some(), "tracker dropped 900001 after the stop");
    // everything else is untouched
    std::thread::sleep(Duration::from_millis(1500));
    ctx.check(
        g2.pids.iter().all(|p| alive(*p)),
        "second game's whole group is still alive",
    );
    ctx.check(
        alive(by_pid),
        "the bystander with a foreign LUTRIS_GAME_UUID is still alive",
    );
    ctx.check(
        read_marker(ctx, "alpha-strike", "ended").is_none(),
        "the second game was not signalled",
    );
    // now the second one (also cleans up); then the tracker is idle again
    let res2 = stop_group(&g2, &StopOptions::default());
    ctx.check(res2.group_empty, "second group stopped too");
    let idle = wait_event(&w.rx, Duration::from_secs(6), |v| v.is_empty());
    ctx.check(idle.is_some(), "tracker idle after both stops");
    ctx.check(alive(by_pid), "the bystander is still alive at the end");
}

/// A game that ignores SIGTERM and leaves a double-forked child, under the real wrapper (ST-2).
/// The stop SIGKILLs the wrapper and every descendant straight away, orphans included, and nothing
/// else.
fn phase_stubborn(ctx: &mut Ctx, w: &World, kids: &mut Vec<Child>) {
    clear_markers(ctx);
    let by = Command::new("sleep")
        .arg("300")
        .env("LUTRIS_GAME_UUID", "bystander-uuid")
        .env("GAME_NAME", "Bystander")
        .stdin(Stdio::null())
        .spawn()
        .expect("bystander");
    let by_pid = by.id();
    kids.push(by);
    // the fixture game reads this from its environment (Lutris passes ours on to the game)
    unsafe { std::env::set_var("LGUI_STUBBORN", "1") };
    let launched = w.launcher.launch(SECOND);
    unsafe { std::env::remove_var("LGUI_STUBBORN") };
    launched.expect("spawn stubborn game");
    w.tracker.poke();
    let ev = wait_event(&w.rx, Duration::from_secs(20), |v| has(v, SECOND));
    let Some((_, groups)) = ev else {
        ctx.check(false, "stubborn: 900002 running");
        return;
    };
    let child = wait_marker(
        ctx,
        "alpha-strike",
        "stubborn-child",
        Duration::from_secs(10),
    );
    let Some(child_pid) = child
        .as_ref()
        .and_then(|m| m["pid"].as_u64())
        .map(|p| p as u32)
    else {
        ctx.check(false, "stubborn: the double-forked child wrote its marker");
        return;
    };
    ctx.check(alive(child_pid), "stubborn: the orphaned child is alive");
    // the group is re-read after the child exists, as the app's tracker would deliver it
    w.tracker.poke();
    let g = wait_event(&w.rx, Duration::from_secs(10), |v| {
        v.iter()
            .any(|g| g.game_id == Some(SECOND) && g.pids.contains(&child_pid))
    });
    let group = g
        .map(|(_, v)| v)
        .unwrap_or(groups)
        .into_iter()
        .find(|g| g.game_id == Some(SECOND))
        .expect("group");
    ctx.check(
        group.pids.contains(&child_pid),
        "stubborn: the tracker's group includes the orphaned child",
    );
    let t = Instant::now();
    let opts = StopOptions {
        term_timeout: Duration::from_secs(3),
        ..StopOptions::default()
    };
    let res = stop_group(&group, &opts);
    ctx.info(format!(
        "stubborn stop: terminated {:?} killed {:?} skipped {:?} empty {} in {:.2}s",
        res.terminated,
        res.killed,
        res.skipped,
        res.group_empty,
        t.elapsed().as_secs_f64()
    ));
    ctx.check(
        !res.killed.is_empty(),
        "stubborn: SIGKILL was needed and used",
    );
    ctx.check(res.group_empty, "stubborn: the group is empty afterwards");
    ctx.check(
        !alive(child_pid),
        "stubborn: the double-forked child is dead",
    );
    ctx.check(alive(by_pid), "stubborn: the bystander is still alive");
    ctx.check(
        read_marker(ctx, "alpha-strike", "ended").is_none(),
        "stubborn: the game never reacted to SIGTERM",
    );
    let idle = wait_event(&w.rx, Duration::from_secs(8), |v| v.is_empty());
    ctx.check(idle.is_some(), "stubborn: tracker idle afterwards");
}

fn scenario(name: &str, gui: bool, with_stop: bool) {
    run(name, Duration::from_millis(1200), |ctx, kids| {
        let w = world(ctx);
        if gui {
            start_gui(ctx, &w, kids);
        }
        phase_launch_and_idle(ctx, &w, gui);
        if !gui {
            wait_no_lutris(ctx, kids);
        }
        if with_stop {
            phase_stop(ctx, &w, kids);
        }
        no_lutris_config_dir(ctx);
        if gui {
            let gui_pid = kids[0].id();
            ctx.check(alive(gui_pid), "the Lutris GUI survived the whole scenario");
        }
        w.tracker.stop();
        let _ = &w.paths;
    });
}

#[test]
#[ignore = "runs inside the hidden sandbox; use tests/integration-core/run.sh"]
fn cold() {
    scenario("cold", false, true);
}

#[test]
#[ignore = "runs inside the hidden sandbox; use tests/integration-core/run.sh"]
fn stubborn() {
    run("stubborn", Duration::from_millis(1200), |ctx, kids| {
        let w = world(ctx);
        phase_stubborn(ctx, &w, kids);
        no_lutris_config_dir(ctx);
        w.tracker.stop();
    });
}

#[test]
#[ignore = "runs inside the hidden sandbox; use tests/integration-core/run.sh"]
fn gui() {
    scenario("gui", true, true);
}

/// F5: system.yml (global env + prefix command), runner yml and game yml options reach the
/// game with the right precedence. The fixture is prepared by run.sh.
fn f5(name: &str, gui: bool) {
    run(name, Duration::from_millis(1200), |ctx, kids| {
        let w = world(ctx);
        if gui {
            start_gui(ctx, &w, kids);
        }
        clear_markers(ctx);
        w.launcher.launch(BENCH).expect("spawn");
        w.tracker.poke();
        let ev = wait_event(&w.rx, Duration::from_secs(15), |v| has(v, BENCH));
        ctx.check(ev.is_some(), "F5: game running");
        let m = wait_marker(ctx, "bench-sleeper", "started", Duration::from_secs(8));
        let Some(m) = m else {
            ctx.check(false, "F5: game marker written");
            return;
        };
        let env = &m["env"];
        let want = [
            ("F5_GLOBAL", "global"),
            ("F5_RUNNER_ONLY", "runner"),
            ("F5_GAME_ONLY", "game"),
            ("F5_RUNNER_OVER_GLOBAL", "runner"),
            ("F5_GAME_OVER_GLOBAL", "game"),
            ("F5_GAME_OVER_RUNNER", "game"),
            ("F5_ALL_THREE", "game"),
        ];
        for (k, v) in want {
            let got = env[k].as_str().unwrap_or("<unset>");
            ctx.check(got == v, format!("F5: {k} = {v} (got {got})"));
        }
        // the command prefix wrapped the game: its marker lists the game script in its argv
        let pre = read_marker(ctx, "f5-prefix", "ran");
        ctx.check(
            pre.is_some(),
            "F5: the prefix command ran (f5-prefix.ran.json)",
        );
        if let Some(p) = pre {
            let argv = p["argv"].to_string();
            ctx.check(
                argv.contains("bench-sleeper.py"),
                format!("F5: the prefix wrapped the game command: {argv}"),
            );
            ctx.check(
                p["env"]["F5_ALL_THREE"] == "game",
                "F5: the prefix saw the merged env too",
            );
        }
        // clean up the game
        if let Some((_, v)) = ev
            && let Some(g) = v.iter().find(|g| g.game_id == Some(BENCH))
        {
            let r = stop_group(g, &StopOptions::default());
            ctx.check(r.group_empty, "F5: game stopped");
        }
        no_lutris_config_dir(ctx);
        w.tracker.stop();
    });
}

#[test]
#[ignore = "runs inside the hidden sandbox; use tests/integration-core/run.sh"]
fn f5_cold() {
    f5("f5_cold", false);
}

#[test]
#[ignore = "runs inside the hidden sandbox; use tests/integration-core/run.sh"]
fn f5_gui() {
    f5("f5_gui", true);
}
