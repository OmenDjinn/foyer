//! The two colours of a pattern: they can be told apart, and the second one is still the colour that was chosen. It may get
//! lighter or darker, never another hue: the cuffs beside it have the chosen colour itself.
mod common;

use glam::Vec3;
use lco_avatar::builtin;
use lco_avatar::choices::Look;
use lco_avatar::face::Face;
use lco_avatar::figure::Dress;
use lco_avatar::look::{self, PATTERN, hex};
use lco_avatar::pattern::apart;

/// lightness, saturation, hue (degrees) of a linear colour, by OKLab (Ottosson 2020)
fn lch(c: Vec3) -> [f32; 3] {
    let l = 0.412_221_47 * c.x + 0.536_332_55 * c.y + 0.051_445_995 * c.z;
    let m = 0.211_903_5 * c.x + 0.680_699_5 * c.y + 0.107_396_96 * c.z;
    let s = 0.088_302_46 * c.x + 0.281_718_85 * c.y + 0.629_978_7 * c.z;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    let light = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    [light, a.hypot(b), b.atan2(a).to_degrees()]
}
fn turned(a: f32, b: f32) -> f32 {
    ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs()
}
/// how far apart two colours look: a step of lightness, and one of hue and saturation
fn step(a: Vec3, b: Vec3) -> (f32, f32) {
    let ([l, c, h], [m, d, i]) = (lch(a), lch(b));
    let h = turned(h, i).to_radians();
    (
        (l - m).abs(),
        (c * c + d * d - 2.0 * c * d * h.cos()).max(0.0).sqrt(),
    )
}
/// The same colour but for its lightness: the hue stays, a grey stays a grey, and nothing gets more colourful.
fn same(is: Vec3, chosen: Vec3, what: &str) {
    let ([_, c, h], [_, d, i]) = (lch(is), lch(chosen));
    if d > 0.03 {
        assert!(c > 0.3 * d, "{what}: hardly a colour left, {c} of {d}");
        assert!(turned(h, i) < 4.0, "{what}: hue {i} became {h}");
    } else {
        assert!(c < 0.035, "{what}: a grey got a colour, {c}");
    }
    assert!(c < d + 0.01, "{what}: more colourful, {d} to {c}");
}

fn look(pairs: &[(&str, &str)]) -> Look {
    let mut l = builtin::rows().usual();
    for (k, v) in pairs {
        l.0.insert(k.to_string(), v.to_string());
    }
    l
}

/// Every first colour with every second one that the rows offer, as the figure is dressed in them.
#[test]
fn avatar_pattern_keeps_the_chosen_hue() {
    let rows = builtin::rows();
    let m = &common::body("a").model;
    let (mut kept, mut all) = (0, 0);
    for slot in ["top", "bottom"] {
        let of = |n: &str| m.mats.iter().position(|x| x.name == n).unwrap();
        let (i, two) = (of(&format!("{slot}.cloth")), of(&format!("{slot}2.cloth")));
        for c in &rows.row(&format!("{slot}-color")).unwrap().choices {
            for t in &rows.row(&format!("{slot}-trim")).unwrap().choices {
                let what = format!("{slot} {} with {}", c.id, t.id);
                let l = look(&[
                    (&format!("{slot}-color"), &c.id),
                    (&format!("{slot}-trim"), &t.id),
                    (&format!("{slot}-pattern"), "stripes"),
                ]);
                let d = Dress::new(m, Some(&l), rows);
                let one = |i: usize| look::material(m, i, &Face::default(), &d, None);
                let (u, chosen) = (one(i), Vec3::from_slice(&one(two)));
                let first = Vec3::from_slice(&u[PATTERN + 8..]);
                assert_eq!(
                    first,
                    Vec3::from_slice(&u),
                    "{what}: the cloth's own colour"
                );
                let second = Vec3::from_slice(&u[PATTERN..]);
                same(second, chosen, &what);
                let (light, rest) = step(first, second);
                let need = if t.set.colors.is_empty() { 0.28 } else { 0.22 };
                let far = light.hypot(1.4 * rest);
                assert!(far > need - 0.045, "{what}: too alike, {light} {rest}");
                // (what is hardly another colour has to be seen by its lightness alone)
                assert!(light > 0.14 || rest > 0.09, "{what}: {light} {rest}");
                all += 1;
                kept += (second == chosen) as u32;
            }
        }
    }
    assert!(
        kept > 200,
        "{kept} of {all} are the chosen colours themselves"
    );
}

/// The same of colours that no row has: a look may carry any.
#[test]
fn avatar_pattern_keeps_any_hue() {
    let some = |i: u32| {
        let by = |k: u32| (i.wrapping_mul(k) >> 7 & 255) as f32 / 255.0;
        Vec3::new(by(0x9e37_79b1), by(0x85eb_ca77), by(0xc2b2_ae3d)).powf(2.2)
    };
    for i in 0..4000 {
        let (a, b) = (some(i), some(i + 7919));
        for need in [0.16, 0.22, 0.28] {
            let c = apart(a, b, need);
            let (light, rest) = step(a, c);
            let what = format!("{a} {b} {need}: {c}");
            assert!(light.hypot(1.4 * rest) > need - 0.09, "{what}");
            assert!(c.min_element() >= 0.0 && c.max_element() <= 1.0, "{what}");
            let (l, r) = step(a, b);
            if l.hypot(1.4 * r) > need + 1e-3 {
                assert_eq!(c, b, "{what}: far enough as it is");
            }
            let ([_, now, h], [_, was, k]) = (lch(c), lch(b));
            assert!(now < was + 0.01, "{what}");
            if was > 0.03 && now > 0.02 {
                assert!(turned(h, k) < 6.0, "{what}: hue {k} became {h}");
            }
        }
    }
    for bad in [Vec3::ZERO, Vec3::ONE, Vec3::X, Vec3::splat(1e-9)] {
        assert!(apart(bad, bad, 0.28).is_finite());
    }
}

/// What is printed on the cloth is read on every colour: on a pattern it has the pattern's second colour, on plain cloth
/// a chosen colour too near the first one moves a little. Nothing else about plain clothes changes.
#[test]
fn avatar_prints_are_seen() {
    let rows = builtin::rows();
    let m = &common::body("a").model;
    let of = |n: &str| m.mats.iter().position(|x| x.name == n).unwrap();
    let one = |d: &Dress, i: usize| look::material(m, i, &Face::default(), d, None);
    let prints = ["print.peak", "print.seven", "print.stripe"].map(of);
    for c in &rows.row("top-color").unwrap().choices {
        for t in &rows.row("top-trim").unwrap().choices {
            for kind in ["plain", "hoops"] {
                let what = format!("{} with {} {kind}", c.id, t.id);
                let l = look(&[
                    ("top", "team"),
                    ("top-color", &c.id),
                    ("top-trim", &t.id),
                    ("top-pattern", kind),
                ]);
                let d = Dress::new(m, Some(&l), rows);
                let cloth = one(&d, of("top.cloth"));
                let cuffs = Vec3::from_slice(&one(&d, of("top2.cloth")));
                for i in prints {
                    let ink = Vec3::from_slice(&one(&d, i));
                    if kind == "hoops" {
                        let b = Vec3::from_slice(&cloth[PATTERN..]);
                        assert!((ink - b).abs().max_element() < 1e-6, "{what}: {ink} {b}");
                        continue;
                    }
                    if t.set.colors.is_empty() {
                        let own = m.mats[i].slot.clone();
                        let want = rows.worn(&l).colors.get(&own).and_then(|c| hex(c));
                        assert_eq!(ink, Vec3::from(want.unwrap()), "{what}: as it was");
                        continue;
                    }
                    same(ink, cuffs, &what);
                    let (light, rest) = step(Vec3::from_slice(&cloth), ink);
                    // (0.16, but for a yellow that the screen does not have so bright)
                    assert!(light.hypot(1.4 * rest) > 0.145, "{what}: {light} {rest}");
                }
            }
        }
    }
}
