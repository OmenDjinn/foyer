//! Opt-in end-to-end test of lco-desktop against a LIVE, patched InputPlumber (the `lco-gyro` fork) and two
//! uhid pads (a DualSense and a DualShock 4). Nothing here runs in a normal `cargo test`:
//!
//! * every test is `#[ignore]` (run with `-- --ignored`), and
//! * every test returns at once unless `LCO_LIVE_IP=1`.
//!
//! It needs root helpers that the driver script `run_live_e2e.sh` starts (see the README text at the top of
//! that script): a recorder that writes the events of InputPlumber's virtual targets to a JSONL file
//! (`LCO_LIVE_REC`), two FIFOs that drive the uhid pads (`LCO_LIVE_DS5_CTL`, `LCO_LIVE_DS4_CTL`), and the
//! transient systemd unit (`LCO_LIVE_UNIT`) that runs InputPlumber, so that "restart InputPlumber" is a real
//! `systemctl restart`. `XDG_CONFIG_HOME` must point to a temp dir with `lutris-console/controllers.json`
//! (`{"managing": true}`: the uhid pads are adopted only when ManageAllDevices is on). The test refuses to run
//! against the user's own config dir, and refuses when [`lco_desktop::fakes_required`] is true (it needs the
//! Real plumber from [`inputplumber::select`]).
//!
//! Results go to stdout and, as JSON lines `{"check","pass","evidence"}`, to `LCO_LIVE_OUT`.

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lco_core::pad_combo::PadButton;
use lco_desktop::gyro;
use lco_desktop::inputplumber::{self, Pad, Plumber, Saved};
use lco_desktop::layout::{
    Gate, GyroCfg, GyroMode, Layouts, MouseBtn, PlayerLayout, Remap, Space, StickMode, Target,
};
use lco_desktop::layout_apply;
use lco_desktop::layout_profile::NEUTRAL_NAME;

const KBD: &str = "InputPlumber Keyboard";
const MOUSE: &str = "InputPlumber Mouse";
const DS5_TARGET: &str = "Sony Interactive Entertainment DualSense Wireless Controller";

const KEY_W: u16 = 17;
const KEY_A: u16 = 30;
const BTN_LEFT: u16 = 272;
const BTN_SOUTH: u16 = 304;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const ABS_RX: u16 = 3;
const ABS_RY: u16 = 4;

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

fn sleep(s: f64) {
    std::thread::sleep(Duration::from_secs_f64(s));
}

#[derive(Debug, Clone)]
struct Ev {
    t: f64,
    name: String,
    ty: u16,
    code: u16,
    v: i32,
}

struct Live {
    rec: PathBuf,
    ds5_ctl: PathBuf,
    ds4_ctl: PathBuf,
    unit: String,
    out: Option<PathBuf>,
    results: Vec<(String, bool, String)>,
}

impl Live {
    /// None unless LCO_LIVE_IP=1 (the test then returns). Panics when the environment is unsafe.
    fn start() -> Option<Live> {
        if std::env::var("LCO_LIVE_IP").as_deref() != Ok("1") {
            eprintln!("live_ip: skipped (LCO_LIVE_IP is not 1)");
            return None;
        }
        assert!(
            !lco_desktop::fakes_required(),
            "LCO_TEST_MODE / LGUI_FIXTURE is set: the Real plumber is needed"
        );
        let xdg = PathBuf::from(
            std::env::var("XDG_CONFIG_HOME").expect("XDG_CONFIG_HOME must be a temp dir"),
        );
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
        assert!(
            xdg.is_absolute() && xdg != home.join(".config"),
            "XDG_CONFIG_HOME must not be the user's config dir"
        );
        assert!(
            xdg.join("lutris-console").join("controllers.json").exists(),
            "temp controllers.json missing"
        );
        let var =
            |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set")));
        Some(Live {
            rec: var("LCO_LIVE_REC"),
            ds5_ctl: var("LCO_LIVE_DS5_CTL"),
            ds4_ctl: var("LCO_LIVE_DS4_CTL"),
            unit: std::env::var("LCO_LIVE_UNIT").unwrap_or_else(|_| "lco-live-ip".into()),
            out: std::env::var_os("LCO_LIVE_OUT").map(PathBuf::from),
            results: Vec::new(),
        })
    }

    fn check(&mut self, name: &str, pass: bool, evidence: impl Into<String>) {
        let evidence = evidence.into();
        println!(
            "[{}] {name}: {evidence}",
            if pass { "PASS" } else { "FAIL" }
        );
        if let Some(o) = &self.out
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(o)
        {
            let line = serde_json::json!({"check": name, "pass": pass, "evidence": evidence});
            let _ = writeln!(f, "{line}");
        }
        self.results.push((name.to_owned(), pass, evidence));
    }

    fn finish(&self) {
        let failed: Vec<&str> = self
            .results
            .iter()
            .filter(|r| !r.1)
            .map(|r| r.0.as_str())
            .collect();
        assert!(failed.is_empty(), "failed checks: {failed:?}");
    }

    fn ctl(&self, pad: &PathBuf, line: &str) {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(pad)
            .unwrap_or_else(|e| panic!("{}: {e}", pad.display()));
        writeln!(f, "{line}").unwrap();
    }
    fn ds5(&self, line: &str) {
        self.ctl(&self.ds5_ctl, line)
    }
    fn ds4(&self, line: &str) {
        self.ctl(&self.ds4_ctl, line)
    }

    /// Events of the recorder with t >= since.
    fn events(&self, since: f64) -> Vec<Ev> {
        let text = std::fs::read_to_string(&self.rec).unwrap_or_default();
        text.lines()
            .filter_map(|l| {
                let v: serde_json::Value = serde_json::from_str(l).ok()?;
                Some(Ev {
                    t: v.get("t")?.as_f64()?,
                    name: v.get("name")?.as_str()?.to_owned(),
                    ty: v.get("ty")?.as_u64()? as u16,
                    code: v.get("c")?.as_u64()? as u16,
                    v: v.get("v")?.as_i64()? as i32,
                })
            })
            .filter(|e| e.t >= since)
            .collect()
    }

    fn of(&self, since: f64, name: &str, ty: u16, code: u16) -> Vec<Ev> {
        sleep(0.2);
        self.events(since)
            .into_iter()
            .filter(|e| e.name == name && e.ty == ty && e.code == code)
            .collect()
    }

    fn sudo(&self, args: &[&str]) -> bool {
        std::process::Command::new("sudo")
            .args(args)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

/// The Real plumber, and proof that it is the real one (pads have composite object paths).
fn plumber() -> Box<dyn Plumber> {
    inputplumber::select()
}

struct Pads {
    ds5: Pad,
    ds4: Pad,
    others: Vec<Pad>,
}

fn find_pads(p: &dyn Plumber) -> Option<Pads> {
    let st = p.state().ok()?;
    let ds5 = st
        .pads
        .iter()
        .find(|x| x.key.contains("0ce6") && x.key.contains("02:00:00:00:00"))?
        .clone();
    let ds4 = st
        .pads
        .iter()
        .find(|x| x.key.contains("09cc") && x.key.contains("02:00:00:00:00"))?
        .clone();
    let others = st
        .pads
        .iter()
        .filter(|x| x.path != ds5.path && x.path != ds4.path)
        .cloned()
        .collect();
    Some(Pads { ds5, ds4, others })
}

fn wait_pads(p: &dyn Plumber, secs: f64) -> Option<Pads> {
    let end = Instant::now() + Duration::from_secs_f64(secs);
    loop {
        if let Some(x) = find_pads(p)
            && p.target_types(&x.ds5.path)
                .map(|t| !t.is_empty())
                .unwrap_or(false)
            && p.target_types(&x.ds4.path)
                .map(|t| !t.is_empty())
                .unwrap_or(false)
        {
            return Some(x);
        }
        if Instant::now() > end {
            return None;
        }
        sleep(0.2);
    }
}

fn is_ours(n: &str) -> bool {
    n.starts_with("lco-") && n != NEUTRAL_NAME
}

fn remap_layout(gyro: Option<GyroCfg>) -> PlayerLayout {
    PlayerLayout {
        buttons: vec![
            Remap {
                from: PadButton::A,
                to: Target::Key("KeyW".into()),
            },
            Remap {
                from: PadButton::Rb,
                to: Target::Mouse(MouseBtn::Left),
            },
        ],
        left: StickMode::Wasd(0.3),
        right: StickMode::Stick,
        gyro,
        ..PlayerLayout::default()
    }
}

fn gyro_cfg(mode: GyroMode, gate: Gate) -> GyroCfg {
    GyroCfg {
        mode,
        enable: gate,
        space: Space::Local,
        sens: 1.0,
        smoothing_ms: 30,
        ..GyroCfg::default()
    }
}

fn write_layouts(ds5: Option<(&Pad, PlayerLayout)>, ds4: Option<(&Pad, PlayerLayout)>) {
    let path = Layouts::default_path().expect("layouts path");
    assert!(
        path.to_string_lossy().contains("/xdg/"),
        "layouts path {path:?} is not the temp one"
    );
    let mut l = Layouts::default();
    for (pad, lay) in ds5.into_iter().chain(ds4) {
        l.global.pads.insert(pad.key.clone(), lay);
    }
    l.save_to(&path).expect("save layouts");
    // reconcile caches by (mtime, length): make sure the change is seen even in the same second
    sleep(0.05);
}

fn activate(
    p: &dyn Plumber,
    game: Option<&str>,
    ui_front: bool,
    overlay: bool,
) -> layout_apply::Report {
    let game = game.map(str::to_owned);
    layout_apply::update_and_reconcile(p, move |a| {
        a.game = game;
        a.ui_front = ui_front;
        a.overlay_open = overlay;
    })
}

fn settle_ms() {
    sleep(0.4);
}

/// The sum and the count of the values of the events.
fn sum(e: &[Ev]) -> i64 {
    e.iter().map(|x| x.v as i64).sum()
}

fn thread_cpu_ticks(comm: &str) -> Option<u64> {
    for e in std::fs::read_dir("/proc/self/task").ok()?.flatten() {
        let s = std::fs::read_to_string(e.path().join("stat")).ok()?;
        let open = s.find('(')?;
        let close = s.rfind(')')?;
        if &s[open + 1..close] == comm {
            let f: Vec<&str> = s[close + 2..].split_whitespace().collect();
            // fields after the comm: state is f[0]; utime f[11], stime f[12]
            return Some(f[11].parse::<u64>().ok()? + f[12].parse::<u64>().ok()?);
        }
    }
    None
}

fn mouse_total(l: &Live, since: f64, code: u16) -> i64 {
    sum(&l.of(since, MOUSE, EV_REL, code))
}

// ---------------------------------------------------------------------------------------------------------
// 1 + 2: remap, restart, set_on

#[test]
#[ignore = "live InputPlumber; set LCO_LIVE_IP=1 (see run_live_e2e.sh)"]
fn live_remap_restart_set_on() {
    let Some(mut l) = Live::start() else { return };
    let p = plumber();

    // The temp world: apply_saved turns ManageAllDevices on (the uhid pads are adopted only then).
    let saved = Saved::load();
    let did = inputplumber::apply_saved(p.as_ref(), &saved);
    l.check(
        "setup: apply_saved from the temp controllers.json",
        did.is_ok(),
        format!("{did:?}"),
    );
    let pads = wait_pads(p.as_ref(), 15.0).expect("the uhid DS5 and DS4 were not adopted");
    l.check(
        "setup: Real plumber sees the uhid pads",
        pads.ds5.path.contains("CompositeDevice") && pads.ds5.key != pads.ds4.key,
        format!(
            "ds5 {} {}  ds4 {} {}  others {:?}",
            pads.ds5.path,
            pads.ds5.key,
            pads.ds4.path,
            pads.ds4.key,
            pads.others
                .iter()
                .map(|x| (&x.key, &x.name))
                .collect::<Vec<_>>()
        ),
    );
    let stock_before: Vec<(String, String)> = pads
        .others
        .iter()
        .map(|x| (x.key.clone(), p.profile_name(&x.path).unwrap_or_default()))
        .collect();

    // ---- remap: the DS5 gets a layout, nobody else
    write_layouts(Some((&pads.ds5, remap_layout(None))), None);
    let rep = activate(p.as_ref(), Some("livegame"), false, false);
    settle_ms();
    let n5 = p.profile_name(&pads.ds5.path).unwrap();
    let n4 = p.profile_name(&pads.ds4.path).unwrap();
    l.check(
        "remap: ACTIVE gives the DS5 an lco-xxxxxxxx profile",
        is_ours(&n5),
        format!("ds5 ProfileName={n5} report={rep:?}"),
    );
    l.check(
        "remap: the DS4 (no layout) stays stock",
        n4 == "Default" || n4 == NEUTRAL_NAME,
        format!("ds4 ProfileName={n4} (stock or the neutral profile; never lco-xxxxxxxx)"),
    );
    let stock_now: Vec<(String, String)> = pads
        .others
        .iter()
        .map(|x| (x.key.clone(), p.profile_name(&x.path).unwrap_or_default()))
        .collect();
    l.check(
        "remap: every other pad (the real GameSir, keyboards) keeps its profile",
        stock_now == stock_before && stock_now.iter().all(|x| !x.1.starts_with("lco-")),
        format!("{stock_now:?}"),
    );

    let remap_checks = |l: &mut Live, tag: &str| {
        let t = now();
        l.ds5("press cross");
        sleep(0.3);
        l.ds5("release cross");
        let w = l.of(t, KBD, EV_KEY, KEY_W);
        let south = l.of(t, DS5_TARGET, EV_KEY, BTN_SOUTH);
        l.check(
            &format!("remap{tag}: cross gives KEY_W on 'InputPlumber Keyboard' (and no BTN_SOUTH)"),
            w.iter().any(|e| e.v == 1) && w.iter().any(|e| e.v == 0) && south.is_empty(),
            format!(
                "KEY_W {:?} BTN_SOUTH events {}",
                w.iter().map(|e| e.v).collect::<Vec<_>>(),
                south.len()
            ),
        );
        let t = now();
        l.ds5("stick 0 128 128 128");
        sleep(0.4);
        l.ds5("stick 128 128 128 128");
        let a = l.of(t, KBD, EV_KEY, KEY_A);
        l.check(
            &format!("remap{tag}: stick left gives KEY_A"),
            a.iter().any(|e| e.v == 1) && a.iter().any(|e| e.v == 0),
            format!("KEY_A {:?}", a.iter().map(|e| e.v).collect::<Vec<_>>()),
        );
        let t = now();
        l.ds5("press r1");
        sleep(0.3);
        l.ds5("release r1");
        let m = l.of(t, MOUSE, EV_KEY, BTN_LEFT);
        l.check(
            &format!("remap{tag}: R1 gives BTN_LEFT on 'InputPlumber Mouse'"),
            m.iter().any(|e| e.v == 1) && m.iter().any(|e| e.v == 0),
            format!("BTN_LEFT {:?}", m.iter().map(|e| e.v).collect::<Vec<_>>()),
        );
    };
    remap_checks(&mut l, "");

    // ---- neutral in the three cases
    for (tag, game, front, overlay) in [
        ("overlay open", Some("livegame"), false, true),
        ("ui_front", Some("livegame"), true, false),
        ("game None", None, false, false),
    ] {
        activate(p.as_ref(), game, front, overlay);
        settle_ms();
        let n = p.profile_name(&pads.ds5.path).unwrap();
        let t = now();
        l.ds5("press cross");
        sleep(0.3);
        l.ds5("release cross");
        let south = l.of(t, DS5_TARGET, EV_KEY, BTN_SOUTH);
        let w = l.of(t, KBD, EV_KEY, KEY_W);
        l.check(
            &format!("neutral: {tag} gives the neutral profile and cross is BTN_SOUTH again"),
            n == NEUTRAL_NAME && south.iter().any(|e| e.v == 1) && w.is_empty(),
            format!(
                "ProfileName={n} BTN_SOUTH {:?} KEY_W events {}",
                south.iter().map(|e| e.v).collect::<Vec<_>>(),
                w.len()
            ),
        );
    }
    activate(p.as_ref(), Some("livegame"), false, false);
    settle_ms();
    let n = p.profile_name(&pads.ds5.path).unwrap();
    l.check(
        "remap: re-activating gives the lco profile back",
        is_ours(&n),
        format!("ProfileName={n}"),
    );

    // ---- set_on(false) / set_on(true) keeps the keyboard and mouse targets, and the profile
    let before = p.target_types(&pads.ds5.path).unwrap();
    let off = p.set_on(&pads.ds5.path, false);
    sleep(0.8);
    let mid = p.target_types(&pads.ds5.path).unwrap();
    let on = p.set_on(&pads.ds5.path, true);
    sleep(1.5);
    let after = p.target_types(&pads.ds5.path).unwrap();
    let mut b = before.clone();
    let mut a = after.clone();
    b.sort();
    a.sort();
    let np = p.profile_name(&pads.ds5.path).unwrap();
    l.check(
        "set_on: off then on keeps the keyboard and mouse targets",
        off.is_ok()
            && on.is_ok()
            && mid.is_empty()
            && b == a
            && a.iter().any(|t| t == "mouse")
            && a.iter().any(|t| t == "keyboard"),
        format!("before {before:?} off {mid:?} after {after:?} off={off:?} on={on:?}"),
    );
    l.check(
        "set_on: the profile survives the target change",
        is_ours(&np),
        format!("ProfileName={np}"),
    );
    let rep = layout_apply::reconcile_now(p.as_ref());
    settle_ms();
    remap_checks(&mut l, " after set_on");
    l.check(
        "set_on: reconcile after it is quiet",
        !rep.retry(),
        format!("{rep:?}"),
    );

    // ---- restart InputPlumber with the real keep() watcher
    inputplumber::keep();
    sleep(2.5); // keep()'s first pass settles
    let t_restart = now();
    let ok = l.sudo(&["systemctl", "restart", &l.unit]);
    l.check(
        "restart: systemctl restart of the transient unit",
        ok,
        format!("unit {}", l.unit),
    );
    // see the composite come back with the stock profile (before keep() re-applies the layout), then ours
    let end = Instant::now() + Duration::from_secs(25);
    let mut first_seen: Option<(f64, String)> = None;
    let mut back_at: Option<f64> = None;
    let mut last = String::new();
    while Instant::now() < end {
        if let Some(x) = find_pads(p.as_ref())
            && let Ok(n) = p.profile_name(&x.ds5.path)
        {
            if first_seen.is_none() {
                first_seen = Some((now() - t_restart, n.clone()));
            }
            last = n.clone();
            if is_ours(&n) {
                back_at = Some(now() - t_restart);
                break;
            }
        }
        sleep(0.1);
    }
    l.check(
        "restart: ProfileName is Default after the restart",
        first_seen.as_ref().is_some_and(|f| f.1 == "Default"),
        format!("first seen {first_seen:?}"),
    );
    l.check(
        "restart: keep() re-applies the layout within a few seconds",
        back_at.is_some_and(|s| s < 10.0),
        format!("back after {back_at:?} s (last ProfileName {last})"),
    );
    let _ = wait_pads(p.as_ref(), 10.0);
    sleep(1.0);
    remap_checks(&mut l, " after restart");

    // leave the test world neutral
    activate(p.as_ref(), None, true, false);
    l.finish();
}

// ---------------------------------------------------------------------------------------------------------
// 3: the gyro worker

#[test]
#[ignore = "live InputPlumber; set LCO_LIVE_IP=1 (see run_live_e2e.sh)"]
fn live_gyro_worker() {
    let Some(mut l) = Live::start() else { return };
    let p = plumber();
    let did = inputplumber::apply_saved(p.as_ref(), &Saved::load());
    assert!(did.is_ok(), "{did:?}");
    let pads = wait_pads(p.as_ref(), 15.0).expect("the uhid DS5 and DS4 were not adopted");
    l.ds5("gyro 0 0 0");
    l.ds4("gyro 0 0 0");
    gyro::start();

    // ---- mouse, DS5, Always, Local space. 100 dps of yaw is -1000 px/s at sens 1 (sens*10 px/deg).
    write_layouts(
        Some((
            &pads.ds5,
            remap_layout(Some(gyro_cfg(GyroMode::Mouse, Gate::Always))),
        )),
        None,
    );
    activate(p.as_ref(), Some("livegame"), false, false);
    gyro::wake();
    sleep(5.0); // the engine's bias calibration (up to 3 s) with the pad still
    let st = gyro::status();
    l.check(
        "gyro: the worker found the motion nodes (patched IP, DS5 and DS4 paired)",
        st.patched_ip == Some(true)
            && st.motion_pads.contains(&pads.ds5.key)
            && st.motion_pads.contains(&pads.ds4.key),
        format!("{st:?}"),
    );
    l.check(
        "gyro: no other pad (GameSir, target nodes) is taken for a motion pad",
        st.motion_pads
            .iter()
            .all(|k| *k == pads.ds5.key || *k == pads.ds4.key),
        format!(
            "motion_pads {:?} others {:?}",
            st.motion_pads,
            pads.others.iter().map(|x| &x.key).collect::<Vec<_>>()
        ),
    );

    let t0 = now();
    l.ds5("gyro 0 100 0");
    sleep(2.0);
    l.ds5("gyro 0 0 0");
    let steady = l.of(t0 + 0.5, MOUSE, EV_REL, REL_X);
    let span = steady.last().map(|e| e.t).unwrap_or(0.0) - (t0 + 0.5);
    let rate_x = sum(&steady) as f64 / 1.5;
    let y_total = sum(&l.of(t0, MOUSE, EV_REL, REL_Y));
    l.check(
        "gyro mouse: yaw +100 dps gives REL_X, negative, about 1000 px/s (sens 1)",
        (-1300.0..=-700.0).contains(&rate_x),
        format!(
            "REL_X {rate_x:.0} px/s over 1.5 s (events span {span:.2} s); REL_Y total {y_total}"
        ),
    );
    sleep(0.5);

    let t0 = now();
    l.ds5("gyro 100 0 0");
    sleep(2.0);
    l.ds5("gyro 0 0 0");
    let steady = l.of(t0 + 0.5, MOUSE, EV_REL, REL_Y);
    let rate_y = sum(&steady) as f64 / 1.5;
    let x_total = sum(&l.of(t0, MOUSE, EV_REL, REL_X));
    l.check(
        "gyro mouse: pitch +100 dps gives REL_Y, negative (pointer up), about 1000 px/s",
        (-1300.0..=-700.0).contains(&rate_y),
        format!("REL_Y {rate_y:.0} px/s over 1.5 s; REL_X total {x_total}"),
    );
    sleep(0.5);

    // stopped: nothing more
    let t0 = now();
    sleep(1.0);
    let idle = mouse_total(&l, t0, REL_X).abs() + mouse_total(&l, t0, REL_Y).abs();
    l.check(
        "gyro mouse: no movement while still",
        idle <= 2,
        format!("|REL| total {idle} px in 1 s"),
    );

    // ---- CPU of the worker at 250 Hz
    let tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    let idle0 = thread_cpu_ticks("lco-gyro");
    sleep(5.0);
    let idle1 = thread_cpu_ticks("lco-gyro");
    l.ds5("gyro 0 60 0");
    sleep(1.0);
    let busy0 = thread_cpu_ticks("lco-gyro");
    sleep(5.0);
    let busy1 = thread_cpu_ticks("lco-gyro");
    l.ds5("gyro 0 0 0");
    let cpu = |a: Option<u64>, b: Option<u64>| match (a, b) {
        (Some(a), Some(b)) => (b - a) as f64 / tck / 5.0 * 100.0,
        _ => f64::NAN,
    };
    let (ci, cb) = (cpu(idle0, idle1), cpu(busy0, busy1));
    l.check(
        "gyro worker CPU at 250 Hz (one pad moving, gyro on, 5 s)",
        cb.is_finite() && cb < 5.0,
        format!(
            "thread lco-gyro: still {ci:.2}% of one core, rotating {cb:.2}% (clock tick {tck}/s)"
        ),
    );

    // ---- stick mode on the DS5 target: tilt up = aim up
    write_layouts(
        Some((
            &pads.ds5,
            remap_layout(Some(gyro_cfg(GyroMode::Stick, Gate::Always))),
        )),
        None,
    );
    activate(p.as_ref(), Some("livegame"), false, false);
    gyro::wake();
    sleep(4.5);
    let t0 = now();
    l.ds5("gyro 0 100 0");
    sleep(1.5);
    l.ds5("gyro 0 0 0");
    let rx = l.of(t0, DS5_TARGET, EV_ABS, ABS_RX);
    let ry = l.of(t0, DS5_TARGET, EV_ABS, ABS_RY);
    let rx_peak = rx.iter().map(|e| e.v).min().unwrap_or(128);
    let rx_max = rx.iter().map(|e| e.v).max().unwrap_or(128);
    l.check(
        "gyro stick: yaw +100 dps gives ABS_RX away from centre (left), RY stays",
        rx_peak < 100 && rx_max < 140 && ry.iter().all(|e| (118..=138).contains(&e.v)),
        format!(
            "ABS_RX min {rx_peak} max {rx_max} ({} events), ABS_RY {:?}",
            rx.len(),
            ry.iter().map(|e| e.v).collect::<Vec<_>>()
        ),
    );
    sleep(0.6);
    let rx_end = l
        .events(now() - 0.4)
        .iter()
        .filter(|e| e.name == DS5_TARGET && e.ty == EV_ABS && e.code == ABS_RX)
        .count();
    let last_rx = l.of(t0, DS5_TARGET, EV_ABS, ABS_RX).last().map(|e| e.v);
    l.check(
        "gyro stick: back to centre after the rotation stops",
        last_rx.is_some_and(|v| (126..=129).contains(&v)),
        format!("last ABS_RX {last_rx:?} (events in the last 0.4 s: {rx_end})"),
    );

    let t0 = now();
    l.ds5("gyro 100 0 0");
    sleep(1.5);
    l.ds5("gyro 0 0 0");
    let ry = l.of(t0, DS5_TARGET, EV_ABS, ABS_RY);
    let ry_min = ry.iter().map(|e| e.v).min().unwrap_or(128);
    let ry_max = ry.iter().map(|e| e.v).max().unwrap_or(128);
    l.check(
        "gyro stick: pitch +100 dps (the mouse test's pointer-up direction) gives ABS_RY below centre = aim up (STICK_Y_SIGN)",
        ry_min < 100 && ry_max < 140,
        format!("ABS_RY min {ry_min} max {ry_max} ({} events); mouse mode gave REL_Y negative for the same rotation", ry.len()),
    );
    sleep(0.6);
    let last = l.of(t0, DS5_TARGET, EV_ABS, ABS_RY).last().map(|e| e.v);
    l.check(
        "gyro stick: ABS_RY back to centre",
        last.is_some_and(|v| (126..=129).contains(&v)),
        format!("last ABS_RY {last:?}"),
    );

    // ---- deactivate while rotating: offset 0, gate Off
    sleep(4.5); // the pad stays still first: the bias calibration (up to 3 s) must be over
    let t0 = now();
    l.ds5("gyro 0 100 0");
    sleep(1.0);
    activate(p.as_ref(), None, true, false); // console in front, no game
    gyro::wake();
    let t_off = now();
    sleep(1.5);
    let late: Vec<i32> = l
        .events(t_off + 0.4)
        .iter()
        .filter(|e| e.name == DS5_TARGET && e.ty == EV_ABS && e.code == ABS_RX)
        .map(|e| e.v)
        .collect();
    let pre = l
        .of(t0, DS5_TARGET, EV_ABS, ABS_RX)
        .iter()
        .filter(|e| e.t < t_off)
        .map(|e| e.v)
        .min(); // a held stick sends one event, at the start
    let last = l.of(t0, DS5_TARGET, EV_ABS, ABS_RX).last().map(|e| e.v);
    l.ds5("gyro 0 0 0");
    l.check(
        "gyro deactivate: stick offset is 0 and the gate Off while the pad still rotates",
        pre.is_some_and(|v| v < 100) && last.is_some_and(|v| (126..=129).contains(&v)) && late.is_empty(),
        format!(
            "RX min before {pre:?}, last {last:?}, events 0.4 s after deactivation {late:?}; all events since the rotation began: {:?}",
            l.events(t0).iter().map(|e| (e.name.rsplit(' ').next().unwrap_or("").to_owned(), e.code, e.v)).take(24).collect::<Vec<_>>()
        ),
    );

    // ---- Hold gate (L1), mouse mode
    write_layouts(
        Some((
            &pads.ds5,
            remap_layout(Some(gyro_cfg(GyroMode::Mouse, Gate::Hold(PadButton::Lb)))),
        )),
        None,
    );
    activate(p.as_ref(), Some("livegame"), false, false);
    gyro::wake();
    sleep(4.5);
    l.ds5("gyro 0 100 0");
    let t0 = now();
    sleep(1.0);
    let without = mouse_total(&l, t0, REL_X);
    l.ds5("press l1");
    let t1 = now();
    sleep(1.2);
    let with = mouse_total(&l, t1 + 0.3, REL_X);
    l.ds5("release l1");
    let t2 = now();
    sleep(1.0);
    let after = mouse_total(&l, t2 + 0.3, REL_X);
    l.ds5("gyro 0 0 0");
    l.check(
        "gyro Hold gate: moves only while L1 is held",
        without.abs() <= 2 && with < -400 && after.abs() <= 2,
        format!("REL_X: before L1 {without}, L1 held {with} (0.9 s), after release {after}"),
    );

    // ---- DS4: mouse, and pairing (DS5 on stick mode, DS4 on mouse; rotate each in turn)
    write_layouts(
        Some((
            &pads.ds5,
            remap_layout(Some(gyro_cfg(GyroMode::Stick, Gate::Always))),
        )),
        Some((
            &pads.ds4,
            PlayerLayout {
                gyro: Some(gyro_cfg(GyroMode::Mouse, Gate::Always)),
                ..PlayerLayout::default()
            },
        )),
    );
    activate(p.as_ref(), Some("livegame"), false, false);
    gyro::wake();
    sleep(4.5);
    let t0 = now();
    l.ds4("gyro 0 100 0");
    sleep(2.0);
    l.ds4("gyro 0 0 0");
    let rate4 = sum(&l.of(t0 + 0.5, MOUSE, EV_REL, REL_X)) as f64 / 1.5;
    let ds5_abs = l
        .events(t0)
        .iter()
        .filter(|e| {
            e.name == DS5_TARGET && e.ty == EV_ABS && (e.code == ABS_RX || e.code == ABS_RY)
        })
        .count();
    l.check(
        "DS4 gyro mouse: yaw +100 dps gives REL_X about -1000 px/s; the DS5 target stays still (pairing)",
        (-1300.0..=-700.0).contains(&rate4) && ds5_abs == 0,
        format!("REL_X {rate4:.0} px/s; DS5 ABS_RX/RY events {ds5_abs}"),
    );
    sleep(0.6);
    let t0 = now();
    l.ds5("gyro 0 100 0");
    sleep(1.5);
    l.ds5("gyro 0 0 0");
    let mouse5 = mouse_total(&l, t0, REL_X).abs();
    let ds5_rx = l
        .of(t0, DS5_TARGET, EV_ABS, ABS_RX)
        .iter()
        .map(|e| e.v)
        .min()
        .unwrap_or(128);
    l.check(
        "DS5 gyro stick: rotating the DS5 moves its stick, not the DS4's mouse (pairing)",
        ds5_rx < 100 && mouse5 <= 2,
        format!("DS5 ABS_RX min {ds5_rx}; REL_X total {mouse5}"),
    );

    activate(p.as_ref(), None, true, false);
    gyro::wake();
    sleep(0.6);
    l.finish();
}

// ---------------------------------------------------------------------------------------------------------
// 4: the evdev ioctls and units the gyro module (`gyro/`) relies on, checked against the real nodes with constants of our own

fn ioc(dir: u64, ty: u8, nr: u64, size: u64) -> u64 {
    (dir << 30) | (size << 16) | ((ty as u64) << 8) | nr
}
const IOC_READ: u64 = 2;

struct Dev {
    name: String,
    uniq: String,
    vendor: u16,
    product: u16,
    event: String,
}

fn input_devices() -> Vec<Dev> {
    let text = std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default();
    let mut out = Vec::new();
    for block in text.split("\n\n") {
        let (mut name, mut uniq, mut v, mut p, mut ev) =
            (String::new(), String::new(), 0u16, 0u16, String::new());
        for line in block.lines() {
            if let Some(r) = line.strip_prefix("N: Name=") {
                name = r.trim_matches('"').to_owned();
            } else if let Some(r) = line.strip_prefix("U: Uniq=") {
                uniq = r.trim().to_owned();
            } else if let Some(r) = line.strip_prefix("I: ") {
                for f in r.split_whitespace() {
                    if let Some(x) = f.strip_prefix("Vendor=") {
                        v = u16::from_str_radix(x, 16).unwrap_or(0);
                    }
                    if let Some(x) = f.strip_prefix("Product=") {
                        p = u16::from_str_radix(x, 16).unwrap_or(0);
                    }
                }
            } else if let Some(r) = line.strip_prefix("H: Handlers=") {
                ev = r
                    .split_whitespace()
                    .find(|h| h.starts_with("event"))
                    .unwrap_or("")
                    .to_owned();
            }
        }
        if !name.is_empty() && !ev.is_empty() {
            out.push(Dev {
                name,
                uniq,
                vendor: v,
                product: p,
                event: ev,
            });
        }
    }
    out
}

#[test]
#[ignore = "live InputPlumber; set LCO_LIVE_IP=1 (see run_live_e2e.sh)"]
fn live_evdev_ioctls() {
    use std::os::fd::AsRawFd;
    let Some(mut l) = Live::start() else { return };
    let p = plumber();
    let did = inputplumber::apply_saved(p.as_ref(), &Saved::load());
    assert!(did.is_ok(), "{did:?}");
    let pads = wait_pads(p.as_ref(), 15.0).expect("the uhid DS5 and DS4 were not adopted");
    gyro::start();
    write_layouts(
        Some((
            &pads.ds5,
            remap_layout(Some(gyro_cfg(GyroMode::Mouse, Gate::Always))),
        )),
        Some((
            &pads.ds4,
            PlayerLayout {
                gyro: Some(gyro_cfg(GyroMode::Mouse, Gate::Always)),
                ..PlayerLayout::default()
            },
        )),
    );
    activate(p.as_ref(), Some("livegame"), false, false);
    gyro::wake();
    sleep(2.5);

    let devs = input_devices();
    let motion: Vec<&Dev> = devs
        .iter()
        .filter(|d| d.name.ends_with("Motion Sensors"))
        .collect();
    l.check(
        "ioctl: motion nodes on the system",
        !motion.is_empty(),
        motion
            .iter()
            .map(|d| {
                format!(
                    "{} {} {:04x}:{:04x} uniq={}",
                    d.event, d.name, d.vendor, d.product, d.uniq
                )
            })
            .collect::<Vec<_>>()
            .join(" | "),
    );

    for (tag, pad, vid, pid, uniq, name) in [
        (
            "DS5",
            &pads.ds5,
            0x054cu16,
            0x0ce6u16,
            "02:00:00:00:00:01",
            "DualSense Wireless Controller Motion Sensors",
        ),
        (
            "DS4",
            &pads.ds4,
            0x054c,
            0x09cc,
            "02:00:00:00:00:02",
            "Wireless Controller Motion Sensors",
        ),
    ] {
        // the source's own motion node: the hid-playstation one carries the pad's uniq
        let node = motion
            .iter()
            .find(|d| d.vendor == vid && d.product == pid && d.uniq.eq_ignore_ascii_case(uniq));
        let Some(node) = node else {
            l.check(
                &format!("ioctl {tag}: source motion node found"),
                false,
                format!("no motion node with {vid:04x}:{pid:04x} uniq {uniq}"),
            );
            continue;
        };
        let path = format!("/dev/input/{}", node.event);
        let f = std::fs::File::open(&path);
        let Ok(f) = f else {
            l.check(
                &format!("ioctl {tag}: open {path}"),
                false,
                format!("{:?}", f.err()),
            );
            continue;
        };
        let fd = f.as_raw_fd();
        // EVIOCGID = _IOR('E', 0x02, struct input_id (8 bytes))
        let mut id = [0u16; 4];
        let r = unsafe { libc::ioctl(fd, ioc(IOC_READ, b'E', 0x02, 8) as _, id.as_mut_ptr()) };
        // EVIOCGPROP(len) = _IOC(_IOC_READ, 'E', 0x09, len): bit 6 = INPUT_PROP_ACCELEROMETER
        let mut prop = [0u8; 8];
        let rp = unsafe { libc::ioctl(fd, ioc(IOC_READ, b'E', 0x09, 8) as _, prop.as_mut_ptr()) };
        // EVIOCGBIT(EV_ABS = 3, len) = _IOC(_IOC_READ, 'E', 0x20 + 3, len)
        let mut absbits = [0u8; 8];
        let rb = unsafe {
            libc::ioctl(
                fd,
                ioc(IOC_READ, b'E', 0x20 + 3, 8) as _,
                absbits.as_mut_ptr(),
            )
        };
        // EVIOCGABS(abs) = _IOR('E', 0x40 + abs, struct input_absinfo (24 bytes)); fields: value, min, max, fuzz, flat, resolution
        let mut res = Vec::new();
        for a in 0..6u64 {
            let mut info = [0i32; 6];
            let ra = unsafe {
                libc::ioctl(
                    fd,
                    ioc(IOC_READ, b'E', 0x40 + a, 24) as _,
                    info.as_mut_ptr(),
                )
            };
            res.push((a, ra, info[1], info[2], info[5]));
        }
        // EVIOCGBIT(EV_MSC = 4): MSC_TIMESTAMP = 5
        let mut mscbits = [0u8; 4];
        let rm = unsafe {
            libc::ioctl(
                fd,
                ioc(IOC_READ, b'E', 0x20 + 4, 4) as _,
                mscbits.as_mut_ptr(),
            )
        };
        // sysfs says the same about the properties, with no ioctl at all
        let sys_prop =
            std::fs::read_to_string(format!("/sys/class/input/{}/device/properties", node.event))
                .unwrap_or_default();
        let sys_prop = u64::from_str_radix(sys_prop.trim(), 16).unwrap_or(0);
        let accel_prop = prop[0] & (1 << 6) != 0;
        let abs_have: Vec<u64> = (0..6).filter(|b| absbits[0] & (1 << b) != 0).collect();
        let gyro_res: Vec<i32> = res.iter().filter(|r| r.0 >= 3).map(|r| r.4).collect();
        let accel_res: Vec<i32> = res.iter().filter(|r| r.0 < 3).map(|r| r.4).collect();
        l.check(
            &format!("ioctl {tag}: EVIOCGID / EVIOCGPROP / EVIOCGBIT / EVIOCGABS on {path} agree with the device"),
            r == 0
                && id[1] == vid
                && id[2] == pid
                && rp >= 0
                && accel_prop
                && sys_prop & (1 << 6) != 0
                && rb >= 0
                && abs_have == [0, 1, 2, 3, 4, 5]
                && rm >= 0
                && mscbits[0] & (1 << 5) != 0,
            format!(
                "id {:04x}:{:04x} prop[0]={:#x} sysfs props={sys_prop:#x} abs bits {abs_have:?} msc bits[0]={:#x} (MSC_TIMESTAMP=5)",
                id[1], id[2], prop[0], mscbits[0]
            ),
        );
        l.check(
            &format!("ioctl {tag}: resolutions are units per dps (gyro) and per g (accel) as the fallbacks assume"),
            gyro_res.iter().all(|&r| r == 1024) && accel_res.iter().all(|&r| r == 8192),
            format!("ABS 0..2 (accel) res {accel_res:?} (want 8192), ABS 3..5 (gyro) res {gyro_res:?} (want 1024); ranges {:?}", res.iter().map(|r| (r.0, r.2, r.3)).collect::<Vec<_>>()),
        );
        // pairing: the worker found this node for this pad (status) and read it (the other tests moved the pointer)
        let st = gyro::status();
        l.check(
            &format!(
                "pairing {tag}: motion node {} {} belongs to pad key {}",
                node.event, name, pad.key
            ),
            st.motion_pads.contains(&pad.key) && node.name == name,
            format!("status.motion_pads {:?}", st.motion_pads),
        );
    }
    l.check(
        "pairing: the IP target's own motion nodes (other uniq) are not taken for source nodes",
        gyro::status().motion_pads.len() == 2,
        format!("{:?}", gyro::status().motion_pads),
    );
    activate(p.as_ref(), None, true, false);
    gyro::wake();
    sleep(0.5);
    l.finish();
}
