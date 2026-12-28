use lco_gyro::*;

struct Lcg(u64);
impl Lcg {
    /// uniform in -1..1
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
    }
}

impl Lcg {
    /// standard normal (Box-Muller)
    fn gauss(&mut self) -> f32 {
        let u1 = (self.next() * 0.5 + 0.5).max(1e-6);
        let u2 = self.next() * 0.5 + 0.5;
        (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
    }
}

const DT: f32 = 0.004;
const FLAT: [f32; 3] = [0.0, 1.0, 0.0];

fn mouse(o: Out) -> (i32, i32) {
    match o {
        Out::Mouse { dx, dy } => (dx, dy),
        o => panic!("{o:?}"),
    }
}

fn still(e: &mut Engine, rng: &mut Lcg, secs: f32, offset: [f32; 3]) -> (i64, i64) {
    let (mut sx, mut sy) = (0i64, 0i64);
    for _ in 0..(secs / DT) as usize {
        let g = [
            offset[0] + 0.05 * rng.next(),
            offset[1] + 0.05 * rng.next(),
            offset[2] + 0.05 * rng.next(),
        ];
        if let Out::Mouse { dx, dy } = e.feed(Sample {
            gyro_dps: g,
            accel_g: FLAT,
            dt: DT,
        }) {
            sx += i64::from(dx);
            sy += i64::from(dy);
        }
    }
    (sx, sy)
}

#[test]
fn bias_converges_within_two_seconds() {
    let mut e = Engine::new(Config::default());
    let mut rng = Lcg(1);
    assert!(e.calibrating());
    still(&mut e, &mut rng, 2.0, [3.0, -2.0, 1.5]);
    assert!(!e.calibrating());
    let b = e.bias();
    for (got, want) in b.iter().zip([3.0, -2.0, 1.5]) {
        assert!((got - want).abs() < 0.01, "{b:?}");
    }
}

fn still_gauss(
    e: &mut Engine,
    rng: &mut Lcg,
    secs: f32,
    offset: [f32; 3],
    sigma: f32,
) -> (i64, i64) {
    let (mut sx, mut sy) = (0i64, 0i64);
    for _ in 0..(secs / DT) as usize {
        let g = [
            offset[0] + sigma * rng.gauss(),
            offset[1] + sigma * rng.gauss(),
            offset[2] + sigma * rng.gauss(),
        ];
        if let Out::Mouse { dx, dy } = e.feed(Sample {
            gyro_dps: g,
            accel_g: FLAT,
            dt: DT,
        }) {
            sx += i64::from(dx);
            sy += i64::from(dy);
        }
    }
    (sx, sy)
}

#[test]
fn bias_locks_with_realistic_gaussian_noise() {
    for (sigma, seed) in [(0.15f32, 11u64), (0.3, 12), (0.5, 13)] {
        let want = [3.0, -2.0, 1.5];
        let mut e = Engine::new(Config::default());
        let mut rng = Lcg(seed);
        still_gauss(&mut e, &mut rng, 2.0, want, sigma);
        assert!(!e.calibrating(), "sigma {sigma}");
        let b = e.bias();
        // averaging 500 samples: the error is about sigma / 22
        for (got, w) in b.iter().zip(want) {
            assert!(
                (got - w).abs() < 0.08 * sigma.max(0.15) + 0.01,
                "sigma {sigma}: {b:?}"
            );
        }
        // the bias keeps getting better while the pad lies still, and the cursor does not wander
        let (sx, sy) = still_gauss(&mut e, &mut rng, 10.0, want, sigma);
        let b = e.bias();
        for (got, w) in b.iter().zip(want) {
            assert!(
                (got - w).abs() < 0.04 * sigma + 0.005,
                "sigma {sigma} after 12 s: {b:?}"
            );
        }
        assert!(sx.abs() <= 30 && sy.abs() <= 30, "sigma {sigma}: {sx} {sy}");
    }
}

#[test]
fn quietest_block_is_taken_when_nothing_is_quiet_enough() {
    // sigma 1.2 is above the stillness threshold: after 3 s the quietest block is adopted instead of zero
    let want = [3.0, -2.0, 1.5];
    let mut e = Engine::new(Config::default());
    let mut rng = Lcg(21);
    still_gauss(&mut e, &mut rng, 4.0, want, 1.2);
    assert!(!e.calibrating());
    let b = e.bias();
    for (got, w) in b.iter().zip(want) {
        assert!((got - w).abs() < 1.0, "{b:?}");
    }
}

#[test]
fn no_drift_over_ten_seconds_still() {
    let mut e = Engine::new(Config::default());
    let mut rng = Lcg(7);
    let (sx, sy) = still(&mut e, &mut rng, 10.0, [3.0, -2.0, 1.5]);
    assert!(sx.abs() <= 1 && sy.abs() <= 1, "{sx} {sy}");
}

fn warmed(cfg: Config) -> Engine {
    let mut e = Engine::new(cfg);
    let mut rng = Lcg(3);
    still(&mut e, &mut rng, 1.0, [0.0; 3]);
    assert!(!e.calibrating());
    e
}

#[test]
fn local_yaw_gives_ten_pixels_per_degree_with_the_sign() {
    let mut e = warmed(Config {
        space: Space::Local,
        ..Config::default()
    });
    // 90 deg/s of ABS_RY for 1 s, counter-clockwise seen from above = turning left = mouse left
    let (mut sx, mut sy) = (0, 0);
    for _ in 0..250 {
        let (dx, dy) = mouse(e.feed(Sample {
            gyro_dps: [0.0, 90.0, 0.0],
            accel_g: FLAT,
            dt: DT,
        }));
        sx += dx;
        sy += dy;
    }
    assert!((sx + 900).abs() <= 2 && sy == 0, "{sx} {sy}");
    // nose up (+ABS_RX) = mouse up
    let (mut sx, mut sy) = (0, 0);
    for _ in 0..250 {
        let (dx, dy) = mouse(e.feed(Sample {
            gyro_dps: [10.0, 0.0, 0.0],
            accel_g: FLAT,
            dt: DT,
        }));
        sx += dx;
        sy += dy;
    }
    assert!((sy + 100).abs() <= 2 && sx == 0, "{sx} {sy}");
}

#[test]
fn invert_and_separate_vertical_sens() {
    let cfg = Config {
        space: Space::Local,
        invert_x: true,
        invert_y: true,
        sens_y: Some(2.0),
        ..Config::default()
    };
    let mut e = warmed(cfg);
    let (mut sx, mut sy) = (0, 0);
    for _ in 0..250 {
        let (dx, dy) = mouse(e.feed(Sample {
            gyro_dps: [10.0, 10.0, 0.0],
            accel_g: FLAT,
            dt: DT,
        }));
        sx += dx;
        sy += dy;
    }
    assert!((sx - 100).abs() <= 2 && (sy - 200).abs() <= 2, "{sx} {sy}");
}

fn stick_cfg(smoothing_ms: f32, cutoff: f32) -> Config {
    Config {
        mode: Mode::Stick,
        space: Space::Local,
        stick_max_dps: 100.0,
        smoothing_ms,
        smooth_cutoff_dps: cutoff,
        ..Config::default()
    }
}

fn sx(o: Out) -> (f32, f32) {
    match o {
        Out::Stick { x, y } => (x, y),
        o => panic!("{o:?}"),
    }
}

#[test]
fn smoothing_step_response() {
    // a step of 40 deg/s (x = -yaw), window 100 ms, cutoff far above: a linear ramp, then the full value
    let mut e = warmed(stick_cfg(100.0, 1000.0));
    let mut outs = vec![];
    for _ in 0..50 {
        outs.push(
            sx(e.feed(Sample {
                gyro_dps: [0.0, 40.0, 0.0],
                accel_g: FLAT,
                dt: DT,
            }))
            .0,
        );
    }
    assert!(
        (outs[0] + 0.4 / 25.0).abs() < 1e-3,
        "first sample is 1/25 of the step: {}",
        outs[0]
    );
    assert!((outs[12] + 0.4 * 13.0 / 25.0).abs() < 0.01, "{}", outs[12]);
    assert!((outs[49] + 0.4).abs() < 0.005, "{}", outs[49]);
    assert!(outs.windows(2).all(|w| w[1] <= w[0] + 1e-6), "monotone");
}

#[test]
fn cutoff_passes_fast_motion_and_smooths_slow() {
    let mut e = warmed(stick_cfg(100.0, 20.0));
    // 40 deg/s is above the 20 deg/s cutoff: untouched from the first sample
    let o = sx(e.feed(Sample {
        gyro_dps: [0.0, 40.0, 0.0],
        accel_g: FLAT,
        dt: DT,
    }))
    .0;
    assert!((o + 0.4).abs() < 1e-3, "{o}");
    // slow 4 deg/s (below half the cutoff) after a quiet period: fully averaged, so the first sample is small
    let mut e = warmed(stick_cfg(100.0, 20.0));
    let o = sx(e.feed(Sample {
        gyro_dps: [0.0, 4.0, 0.0],
        accel_g: FLAT,
        dt: DT,
    }))
    .0;
    assert!(o.abs() < 0.04 / 10.0, "{o}");
}

#[test]
fn stick_vectors() {
    use lco_gyro::stick::stick_vector;
    assert_eq!(stick_vector(0.0, 0.0, 100.0, 0.0), (0.0, 0.0));
    let (x, y) = stick_vector(100.0, 0.0, 100.0, 0.0);
    assert!((x - 1.0).abs() < 1e-6 && y == 0.0);
    let (x, y) = stick_vector(300.0, 400.0, 100.0, 0.0);
    assert!(((x * x + y * y).sqrt() - 1.0).abs() < 1e-5 && (x / y - 0.75).abs() < 1e-5);
    // undeadzone: a tiny movement starts at the game's deadzone, max stays 1, below the floor stays 0
    let (x, _) = stick_vector(2.0, 0.0, 100.0, 0.2);
    assert!((x - (0.2 + 0.02 * 0.8)).abs() < 1e-5, "{x}");
    assert_eq!(stick_vector(0.5, 0.0, 100.0, 0.2), (0.0, 0.0));
    let (x, _) = stick_vector(100.0, 0.0, 100.0, 0.2);
    assert!((x - 1.0).abs() < 1e-6);
    assert_eq!(stick_vector(5.0, 5.0, 0.0, 0.0), (0.0, 0.0));
}

#[test]
fn mouse_carry_is_exact_and_symmetric() {
    let mut a = mouse::MouseAccum::new();
    let mut b = mouse::MouseAccum::new();
    let (mut pos, mut neg) = (0, 0);
    for _ in 0..100 {
        pos += a.add(0.4, 0.0).0;
        neg += b.add(-0.4, 0.0).0;
    }
    assert_eq!((pos, neg), (40, -40));
}

#[test]
fn player_space_ignores_the_tilt_of_the_pad() {
    // yaw about the world vertical at 90 deg/s for 1 s, pad flat or pitched 30 degrees
    let run = |tilt_deg: f32, space: Space| {
        let (s, c) = tilt_deg.to_radians().sin_cos();
        let up = [0.0, c, s]; // accel reads the reaction to gravity
        let mut e = Engine::new(Config {
            space,
            ..Config::default()
        });
        for _ in 0..250 {
            e.feed(Sample {
                gyro_dps: [0.0; 3],
                accel_g: up,
                dt: DT,
            });
        }
        assert!(!e.calibrating());
        let mut sx = 0;
        for _ in 0..250 {
            let w = 90.0;
            sx += mouse(e.feed(Sample {
                gyro_dps: [0.0, w * c, w * s],
                accel_g: up,
                dt: DT,
            }))
            .0;
        }
        sx as f32
    };
    let flat = run(0.0, Space::Player);
    let tilted = run(30.0, Space::Player);
    assert!((flat + 900.0).abs() < 5.0, "{flat}");
    assert!(
        (tilted - flat).abs() < 0.05 * flat.abs(),
        "{flat} vs {tilted}"
    );
    // local space does see the tilt (cos 30 = 0.866)
    let local = run(30.0, Space::Local);
    assert!((local / flat - 0.866).abs() < 0.02, "{local}");
}

#[test]
fn dt_guard() {
    let mut e = warmed(Config::default());
    for dt in [0.0, -0.1, 0.051, 1.0] {
        assert_eq!(
            e.feed(Sample {
                gyro_dps: [0.0, 500.0, 0.0],
                accel_g: FLAT,
                dt
            }),
            Out::Mouse { dx: 0, dy: 0 }
        );
    }
    let mut e = warmed(stick_cfg(0.0, 5.0));
    assert_eq!(
        e.feed(Sample {
            gyro_dps: [0.0, 500.0, 0.0],
            accel_g: FLAT,
            dt: 0.06
        }),
        Out::Stick { x: 0.0, y: 0.0 }
    );
    assert_eq!(
        e.feed(Sample {
            gyro_dps: [f32::NAN, 0.0, 0.0],
            accel_g: FLAT,
            dt: DT
        }),
        Out::None
    );
}

#[test]
fn scripted_stream_is_deterministic() {
    let run = || {
        let mut e = Engine::new(Config {
            smoothing_ms: 30.0,
            ..Config::default()
        });
        let mut rng = Lcg(99);
        let mut h: u64 = 0xcbf29ce484222325; // FNV-1a 64
        for i in 0..4000 {
            let t = i as f32 * DT;
            let g = [
                20.0 * (t * 3.0).sin() + 0.1 * rng.next(),
                30.0 * (t * 1.7).cos() + 0.1 * rng.next(),
                5.0 * rng.next(),
            ];
            let a = [0.1 * (t * 2.0).sin(), 1.0, 0.1 * (t * 2.0).cos()];
            if let Out::Mouse { dx, dy } = e.feed(Sample {
                gyro_dps: g,
                accel_g: a,
                dt: DT,
            }) {
                for b in dx.to_le_bytes().into_iter().chain(dy.to_le_bytes()) {
                    h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
            }
        }
        h
    };
    let h = run();
    assert_eq!(h, run());
    assert_eq!(
        h, GOLDEN_STREAM_HASH,
        "the maths changed: new hash is {h:#018x}"
    );
}

#[test]
fn player_space_follows_a_pad_that_pitches_while_it_turns() {
    // the pad pitches 45 degrees about its X axis over 1.5 s with the accel following the real rotation,
    // then yaws 90 deg/s about the world vertical (which is the accel direction in the pad's frame)
    let mut e = Engine::new(Config {
        space: Space::Player,
        ..Config::default()
    });
    let mut rng = Lcg(5);
    still(&mut e, &mut rng, 1.0, [0.0; 3]);
    let (mut up, rate) = ([0.0f32, 1.0, 0.0], 30.0f32);
    for _ in 0..375 {
        let a = (rate * DT).to_radians();
        let (s, c) = (-a).sin_cos(); // a world fixed vector turns against the pad
        up = [up[0], up[1] * c - up[2] * s, up[1] * s + up[2] * c];
        e.feed(Sample {
            gyro_dps: [rate, 0.0, 0.0],
            accel_g: up,
            dt: DT,
        });
    }
    assert!((up[2] + 0.7071).abs() < 1e-3, "{up:?}");
    let mut sx = 0;
    for _ in 0..250 {
        let w = 90.0;
        sx += mouse(e.feed(Sample {
            gyro_dps: [0.0, w * up[1], w * up[2]],
            accel_g: up,
            dt: DT,
        }))
        .0;
    }
    assert!((sx + 900).abs() < 45, "gravity must follow the accel: {sx}");
    // the same turn in local space only sees the yaw axis component (cos 45)
    let mut l = Engine::new(Config {
        space: Space::Local,
        ..Config::default()
    });
    still(&mut l, &mut rng, 1.0, [0.0; 3]);
    let mut lx = 0;
    for _ in 0..250 {
        lx += mouse(l.feed(Sample {
            gyro_dps: [0.0, 90.0 * up[1], 90.0 * up[2]],
            accel_g: up,
            dt: DT,
        }))
        .0;
    }
    assert!((lx as f32 / -900.0 - 0.7071).abs() < 0.02, "{lx}");
}

const GOLDEN_STREAM_HASH: u64 = 0x1c13343e16a8707e;

#[test]
fn reset_and_config_round_trip() {
    let mut e = warmed(Config::default());
    e.reset();
    assert!(e.calibrating());
    let c = Config {
        mode: Mode::Stick,
        space: Space::Local,
        sens_y: Some(0.5),
        ..Config::default()
    };
    let j = serde_json::to_string(&c).unwrap();
    assert_eq!(serde_json::from_str::<Config>(&j).unwrap(), c);
    assert_eq!(
        serde_json::from_str::<Config>("{}").unwrap(),
        Config::default()
    );
}
