//! Opt-in end-to-end test of the stick calibration against a LIVE InputPlumber (the fork, with `stick-calibration`)
//! and a made-up DualSense whose left stick rests off centre and falls short on one side. Nothing here runs in a
//! normal `cargo test`: the test is `#[ignore]` and returns at once unless `LCO_LIVE_CALIB=1`.
//!
//! The driver `sandbox/calibration-xbox/live/run.sh` makes the pad (`/dev/uhid`, root) and sets
//! * `LCO_LIVE_UNIQ`: the pad's MAC, so that no other pad is ever touched, and
//! * `LCO_LIVE_CTL`: the file the pad reads its stick from: `x y` (what the hand does, -1..1), or `spin r`.
//!
//! The wizard ([`lco_services::calib::Wizard`]) is fed from InputPlumber's virtual pad, as the console does it, and
//! what it finds goes back as the profile the console would load.

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::time::{Duration, Instant};

use lco_desktop::inputplumber::{self, Pad, Plumber};
use lco_desktop::layout::PlayerLayout;
use lco_desktop::layout_profile::{Caps, generate_calibrated};
use lco_services::calib::{Act, PadCal, Stick, Wizard};

/// `EVIOCGRAB`: no program but the test sees the made-up pad's virtual pad move.
const EVIOCGRAB: libc::c_ulong = 0x4004_4590;
/// `EVIOCGABS(0)`; the axis is added.
const EVIOCGABS: libc::c_ulong = 0x8018_4540;

struct Stick2 {
    f: File,
    lo: [f32; 2],
    hi: [f32; 2],
    at: [f32; 2],
}

impl Stick2 {
    fn open(node: &str) -> Stick2 {
        let f = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(node)
            .unwrap_or_else(|e| panic!("{node}: {e}"));
        // SAFETY: plain ioctls on an open evdev node; `v` is an `input_absinfo` (six i32).
        assert_eq!(unsafe { libc::ioctl(f.as_raw_fd(), EVIOCGRAB, 1) }, 0);
        let (mut lo, mut hi, mut at) = ([0.0; 2], [0.0; 2], [0.0; 2]);
        for a in 0..2 {
            let mut v = [0i32; 6];
            let n = unsafe { libc::ioctl(f.as_raw_fd(), EVIOCGABS + a as u64, v.as_mut_ptr()) };
            assert!(n >= 0, "{node}: no axis {a}");
            (lo[a], hi[a]) = (v[1] as f32, v[2] as f32);
            at[a] = norm(v[0], lo[a], hi[a]);
        }
        Stick2 { f, lo, hi, at }
    }

    /// What came in since the last call; where the stick is.
    fn read(&mut self) -> (f32, f32) {
        let mut b = [0u8; 24 * 64];
        while let Ok(n) = self.f.read(&mut b) {
            for e in b[..n].chunks_exact(24) {
                let ty = u16::from_ne_bytes([e[16], e[17]]);
                let code = u16::from_ne_bytes([e[18], e[19]]) as usize;
                let v = i32::from_ne_bytes([e[20], e[21], e[22], e[23]]);
                if ty == 3 && code < 2 {
                    self.at[code] = norm(v, self.lo[code], self.hi[code]);
                }
            }
        }
        (self.at[0], self.at[1])
    }
}

fn norm(v: i32, lo: f32, hi: f32) -> f32 {
    ((v as f32 - lo) / (hi - lo) * 2.0 - 1.0).clamp(-1.0, 1.0)
}

fn hand(cmd: &str) {
    let p = std::env::var("LCO_LIVE_CTL").expect("LCO_LIVE_CTL");
    std::fs::write(format!("{p}.new"), cmd).unwrap();
    std::fs::rename(format!("{p}.new"), p).unwrap();
}

/// Where a game sees the stick with the hand at rest and fully at every side: rest, left, right, up, down.
/// A pad says only what changed, so the stick is nudged first: both axes then have been said under this profile.
fn chart(s: &mut Stick2) -> [(f32, f32); 5] {
    hand("0.3 0.3");
    std::thread::sleep(Duration::from_millis(250));
    ["0 0", "-1 0", "1 0", "0 -1", "0 1"].map(|c| {
        hand(c);
        std::thread::sleep(Duration::from_millis(250));
        let v = s.read();
        println!("  hand {c:>5}: {:+.3} {:+.3}", v.0, v.1);
        v
    })
}

fn load(p: &dyn Plumber, pad: &Pad, c: PadCal) -> String {
    let feat = p.probe_features();
    let zones = (!c.zones.is_identity()).then_some(c.zones);
    let sticks = (!c.sticks.is_identity()).then_some(c.sticks);
    let l = PlayerLayout::default();
    let g = generate_calibrated(&l, &[], Caps::ALL, zones.as_ref(), sticks.as_ref(), &feat);
    p.load_profile(&pad.path, &g[0].yaml)
        .expect("LoadProfileFromYaml");
    std::thread::sleep(Duration::from_millis(200));
    g[0].name.clone()
}

#[test]
#[ignore = "needs a live InputPlumber and a made-up pad"]
fn a_drifting_stick_reads_centred_and_reaches_all_the_way_after_the_wizard() {
    if std::env::var("LCO_LIVE_CALIB").as_deref() != Ok("1") {
        return;
    }
    assert!(!lco_desktop::fakes_required(), "the real plumber is needed");
    let uniq = std::env::var("LCO_LIVE_UNIQ").expect("LCO_LIVE_UNIQ");
    let p = inputplumber::select();
    assert!(p.probe_features().stick_calibration, "no stick-calibration");
    let t0 = Instant::now();
    let pad = loop {
        let pads = p.state().map(|s| s.pads).unwrap_or_default();
        if let Some(x) = pads
            .into_iter()
            .find(|x| x.key.to_lowercase().contains(&uniq) && !x.dev_nodes.is_empty())
        {
            break x;
        }
        assert!(
            t0.elapsed() < Duration::from_secs(8),
            "the pad did not come"
        );
        std::thread::sleep(Duration::from_millis(200));
    };
    println!("pad {} {} {:?}", pad.key, pad.path, pad.dev_nodes);
    std::thread::sleep(Duration::from_millis(800));
    let mut s = Stick2::open(&pad.dev_nodes[0]);

    println!("before");
    load(&*p, &pad, PadCal::default());
    let raw = chart(&mut s);
    assert!(raw[0].0 > 0.08, "the made-up stick does not drift");
    assert!(raw[2].0 < 0.9, "the made-up stick reaches the edge");

    // the wizard, fed as the console feeds it
    let mut w = Wizard::open(Stick::Left, Vec::new(), true);
    assert_eq!(w.key("activate"), Act::Measure);
    load(&*p, &pad, PadCal::default().dropped(Stick::Left));
    let t0 = Instant::now();
    let now = || t0.elapsed().as_secs_f32();
    w.arm(now());
    hand("spin 1.0");
    let mut resting = false;
    let found = loop {
        let (x, y) = s.read();
        if let Act::Finish(f) = w.feed(now(), x, y) {
            break f;
        }
        if !resting && w.view().step == "centre" {
            hand("0 0");
            resting = true;
        }
        assert!(now() < 25.0, "the wizard does not end: {:?}", w.view());
        std::thread::sleep(Duration::from_millis(16));
    };
    println!("found {found:?}");
    for l in found.lines() {
        println!("  {l}");
    }

    println!("after");
    let name = load(&*p, &pad, found.apply(PadCal::default(), Stick::Left));
    let v = chart(&mut s);
    assert!(v[0].0.hypot(v[0].1) < 0.02, "rests at {:?}", v[0]);
    assert!(
        v[1].0 < -0.99 && v[2].0 > 0.99,
        "left {:?} right {:?}",
        v[1],
        v[2]
    );
    assert!(
        v[3].1 < -0.99 && v[4].1 > 0.99,
        "up {:?} down {:?}",
        v[3],
        v[4]
    );
    assert_eq!(p.profile_name(&pad.path).as_deref(), Ok(name.as_str()));
    hand("0 0");
}
