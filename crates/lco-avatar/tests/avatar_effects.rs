//! C1: the level of effects, the slow rate, the catch-light and the contact shadow.
mod common;
use common::stage::*;
use lco_avatar::builtin;
use lco_avatar::host::*;
use lco_avatar::live::Live;
use lco_avatar::loaded::Loaded;
use lco_avatar::look::{self, CATCH, Effects, Fx, GLANCE, PUPIL, View};
use lco_avatar::model::Model;
use lco_avatar::plan::Layer;
use lco_avatar::refused::Stop;
use lco_avatar::still::{self, Spec, Want};
use std::time::Instant;

fn figures(w: &mut World, n: usize) {
    // different heights, so that the order of sizes is clear: "f0" is the largest
    let e = (0..n)
        .map(|i| el(&format!("f{i}"), "preset:1", 900.0 - 60.0 * i as f32))
        .collect();
    w.show(MAIN, e);
    w.window(MAIN).busy = true;
}

fn per_second(w: &mut World, name: &str) -> f64 {
    let p = w.live(MAIN, name).expect("live");
    let t = w.now;
    w.run(2.0);
    w.pictures(p, t) as f64 / 2.0
}

#[test]
fn avatar_effects_words() {
    assert_eq!(Effects::parse("light"), Effects::Light);
    assert_eq!(Effects::parse(" Light "), Effects::Light);
    assert_eq!(Effects::parse("full"), Effects::Full);
    assert_eq!(Effects::parse("nonsense"), Effects::Full);
    assert_eq!(Effects::parse(Effects::Light.word()), Effects::Light);
    assert_eq!(Effects::default(), Effects::Full);
    assert_eq!(Fx::default(), Fx::FULL);
    // light is lighter in every knob, and only uses what the card of Slint can do
    let (f, l) = (Fx::FULL, Fx::LIGHT);
    assert!(l.msaa < f.msaa && l.map < f.map && l.taps < f.taps && l.live < f.live);
    assert!(!l.sway && !l.mirror && f.sway && f.mirror);
    assert!([1, 4].contains(&l.msaa) && [1, 4].contains(&f.msaa));
    assert!(l.live <= 4);
}

#[test]
fn avatar_effects_light_has_fewer_moving_figures() {
    let mut w = World::new();
    figures(&mut w, 9);
    w.run(2.0);
    let full = w.card.held.len();
    assert!(full > 4, "{full}");
    w.host.set_effects(&mut w.card, Effects::Light, w.now);
    w.run(2.0);
    assert!(w.card.held.len() <= 4, "{}", w.card.held.len());
    assert_eq!(w.host.effects(), Effects::Light);
    w.host.set_effects(&mut w.card, Effects::Full, w.now);
    w.run(2.0);
    assert_eq!(w.card.held.len(), full);
}

#[test]
fn avatar_rate_is_fifteen_or_thirty() {
    let mut w = World::new();
    figures(&mut w, 8);
    w.run(2.0);
    let last = "f7";
    w.host.set_rate(15, w.now);
    assert_eq!(w.host.rate(), 15);
    let slow = per_second(&mut w, last);
    w.host.set_rate(30, w.now);
    assert_eq!(w.host.rate(), 30);
    let fast = per_second(&mut w, last);
    let big = per_second(&mut w, "f0");
    println!("pictures a second: slow {slow}, fast {fast}, largest {big}");
    assert!((13.0..=17.0).contains(&slow), "{slow}");
    assert!((27.0..=33.0).contains(&fast), "{fast}");
    assert!(big > 50.0, "the largest keep their pace: {big}");
    // other numbers are the nearer of the two
    for (said, is) in [
        (0, 15),
        (10, 15),
        (22, 15),
        (23, 30),
        (25, 30),
        (60, 30),
        (u32::MAX, 30),
    ] {
        w.host.set_rate(said, w.now);
        assert_eq!(w.host.rate(), is, "{said}");
    }
}

#[test]
fn avatar_rate_walks_and_runs_never_go_below_the_slow_rate() {
    for rate in [15, 30] {
        let mut w = World::new();
        w.card.clips = (sided(), Some(0));
        figures(&mut w, 6);
        w.host.set_rate(rate, w.now);
        w.run(1.0);
        let p = w.live(MAIN, "f5").expect("live");
        for (what, least) in [("walk:left", 27.0), ("run:left", 55.0)] {
            let t = w.now;
            // asked again and again, as the line-up does it
            for _ in 0..10 {
                assert!(w.host.react(MAIN, "f5", what, w.now), "{what}");
                w.run(0.1);
            }
            let n = w.pictures(p, t) as f64;
            assert!(n >= least, "a {what} at {rate}: {n}");
        }
    }
}

/// the near-white points of the head picture: the catch-lights, one cluster for each eye
fn glints(s: &still::Still) -> Vec<(f32, f32)> {
    let lum = |x: i64, y: i64| -> f32 {
        if x < 0 || y < 0 || x >= s.w as i64 || y >= s.h as i64 {
            return 255.0;
        }
        let p = &s.px[((y as u32 * s.w + x as u32) * 4) as usize..][..4];
        0.3 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32
    };
    let (mut l, mut r) = ((0.0, 0.0, 0.0), (0.0, 0.0, 0.0));
    for y in 0..s.h as i64 {
        for x in 0..s.w as i64 {
            // a bright point inside something dark: all round it, 9 pixels off, is dark
            if lum(x, y) < 175.0 {
                continue;
            }
            let ring = [
                (9, 0),
                (-9, 0),
                (0, 9),
                (0, -9),
                (6, 6),
                (-6, 6),
                (6, -6),
                (-6, -6),
            ];
            if ring.iter().all(|(a, b)| lum(x + a, y + b) < 110.0) {
                let c = if x < s.w as i64 / 2 { &mut l } else { &mut r };
                *c = (c.0 + x as f32, c.1 + y as f32, c.2 + 1.0);
            }
        }
    }
    [l, r]
        .iter()
        .filter(|c| c.2 > 0.0)
        .map(|c| (c.0 / c.2, c.1 / c.2))
        .collect()
}

fn head(gaze: (f32, f32), eyes: &str) -> still::Still {
    face_of("a", eyes, gaze, &[])
}

/// the head of a body with a shape of eyes, a gaze and a face on top of its own
fn face_of(body: &'static str, eyes: &str, gaze: (f32, f32), face: &[(&str, f32)]) -> still::Still {
    let l = Loaded::body(body, &Stop::new()).expect("figure");
    let rows = builtin::rows();
    let look = rows
        .with(
            &rows.with(&Default::default(), "body", body).unwrap(),
            "eyes",
            eyes,
        )
        .unwrap();
    let spec = Spec::look(look);
    still::draw(
        &l,
        &spec.dress(&l),
        &Want {
            view: View::Head,
            height: 800,
            threads: 2,
            gaze,
            face,
            ..Want::default()
        },
        &Stop::new(),
    )
    .expect("a still")
}

fn lum_at(s: &still::Still, x: i64, y: i64) -> f32 {
    if x < 0 || y < 0 || x >= s.w as i64 || y >= s.h as i64 {
        return 255.0;
    }
    let p = &s.px[((y as u32 * s.w + x as u32) * 4) as usize..][..4];
    0.3 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32
}

/// The highlights of a head picture one by one: bright points inside something dark (as `glints`
/// finds them) that touch each other are one. Middle and number of pixels of each, from the left.
fn sparks(s: &still::Still) -> Vec<(f32, f32, usize)> {
    let (w, h) = (s.w as i64, s.h as i64);
    let ring = [
        (9, 0),
        (-9, 0),
        (0, 9),
        (0, -9),
        (6, 6),
        (-6, 6),
        (6, -6),
        (-6, -6),
    ];
    let bright = |x: i64, y: i64| {
        lum_at(s, x, y) >= 175.0 && ring.iter().all(|(a, b)| lum_at(s, x + a, y + b) < 110.0)
    };
    let mut seen = vec![false; (w * h) as usize];
    let mut out = vec![];
    for y in 0..h {
        for x in 0..w {
            if seen[(y * w + x) as usize] || !bright(x, y) {
                continue;
            }
            let (mut todo, mut sum) = (vec![(x, y)], (0.0, 0.0, 0usize));
            seen[(y * w + x) as usize] = true;
            while let Some((a, b)) = todo.pop() {
                sum = (sum.0 + a as f32, sum.1 + b as f32, sum.2 + 1);
                for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                    let (c, d) = (a + dx, b + dy);
                    if c >= 0
                        && d >= 0
                        && c < w
                        && d < h
                        && !seen[(d * w + c) as usize]
                        && bright(c, d)
                    {
                        seen[(d * w + c) as usize] = true;
                        todo.push((c, d));
                    }
                }
            }
            out.push((sum.0 / sum.2 as f32, sum.1 / sum.2 as f32, sum.2));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The middle of the pupil that a highlight lies on: the black in the rows a little below it (the
/// lash line is above it, the lower lid further down).
fn pupil(s: &still::Still, g: &(f32, f32, usize)) -> (f32, usize) {
    let (gx, gy) = (g.0.round() as i64, g.1.round() as i64);
    let (mut sum, mut n) = (0.0, 0usize);
    for y in gy + 4..gy + 11 {
        for x in gx - 22..gx + 23 {
            if lum_at(s, x, y) < 12.0 {
                sum += x as f32;
                n += 1;
            }
        }
    }
    (sum / n.max(1) as f32, n)
}

/// Both highlights lie on the side the key light comes from, the viewer's right of the pupil,
/// though the right eye's picture is the left one's, mirrored (as each other's mirror image they
/// would lie towards the ears: one to the left of its pupil, one to the right).
#[test]
fn avatar_catch_light_is_on_the_key_lights_side_in_both_eyes() {
    assert!(lco_avatar::look::Light::default().key_dir.x > 0.0);
    for body in ["a", "b"] {
        for eyes in ["calm", "bright", "narrow", "soft"] {
            for face in ["", "surprised", "lookLeft", "lookRight"] {
                let on = [(face, 1.0)];
                let s = face_of(
                    body,
                    eyes,
                    (0.0, 0.0),
                    if face.is_empty() { &[] } else { &on },
                );
                let g = sparks(&s);
                assert_eq!(g.len(), 2, "{body} {eyes} {face}: one in each eye: {g:?}");
                let off: Vec<f32> = g.iter().map(|g| g.0 - pupil(&s, g).0).collect();
                println!(
                    "{body} {eyes} {face}: highlights {g:?}, right of their pupils by {off:?} px ({} and {} black pixels)",
                    pupil(&s, &g[0]).1,
                    pupil(&s, &g[1]).1
                );
                for (k, g) in g.iter().enumerate() {
                    assert!(pupil(&s, g).1 > 40, "{body} {eyes} {face} eye {k}: a pupil");
                    assert!(
                        (2.5..9.0).contains(&off[k]),
                        "{body} {eyes} {face} eye {k}: {} px",
                        off[k]
                    );
                }
                assert!(
                    (off[0] - off[1]).abs() < 2.0,
                    "{body} {eyes} {face}: {off:?}"
                );
            }
        }
    }
}

/// A glance of the face (look-left, look-right: other cells of the picture, with the pupil elsewhere)
/// has one highlight in each eye too, and it has gone with the pupil.
#[test]
fn avatar_catch_light_goes_with_a_glance() {
    for eyes in ["calm", "bright", "narrow", "soft"] {
        let mid = sparks(&face_of("a", eyes, (0.0, 0.0), &[]));
        for (face, to) in [("lookLeft", 1.0), ("lookRight", -1.0)] {
            let g = sparks(&face_of("a", eyes, (0.0, 0.0), &[(face, 1.0)]));
            println!("{eyes} {face}: {g:?} (straight: {mid:?})");
            assert_eq!(g.len(), 2, "{eyes} {face}: one in each eye: {g:?}");
            for k in 0..2 {
                // to the figure's left is to the viewer's right
                let went = (g[k].0 - mid[k].0) * to;
                assert!(
                    (4.0..16.0).contains(&went),
                    "{eyes} {face} eye {k}: it went {went} px"
                );
            }
        }
    }
}

/// The lid lines are whole in every face: nothing is cut out of them where an open eye has its
/// highlight (the lid pictures once carried a light dot there, which is taken out). In a happy face
/// the eye is one arc: it has no gap.
#[test]
fn avatar_lid_lines_have_no_hole() {
    for body in ["a", "b"] {
        for eyes in ["calm", "bright", "narrow", "soft"] {
            let open = sparks(&face_of(body, eyes, (0.0, 0.0), &[]));
            assert_eq!(open.len(), 2, "{body} {eyes}");
            for face in ["happy", "laugh"] {
                let s = face_of(body, eyes, (0.0, 0.0), &[(face, 1.0)]);
                assert!(sparks(&s).is_empty(), "{body} {eyes} {face}: no highlight");
                for (k, g) in open.iter().enumerate() {
                    // the columns round the eye that the arc is in, in the rows of the eye
                    let (gx, gy) = (g.0.round() as i64, g.1.round() as i64);
                    let dark = |x: i64| (gy - 10..gy + 22).any(|y| lum_at(&s, x, y) < 70.0);
                    let cols: Vec<i64> = (gx - 45..gx + 45).filter(|x| dark(*x)).collect();
                    let gaps = cols.windows(2).filter(|p| p[1] - p[0] > 1).count();
                    println!(
                        "{body} {eyes} {face} eye {k}: the arc is in {} columns, {gaps} gaps",
                        cols.len()
                    );
                    assert!(
                        cols.len() > 30,
                        "{body} {eyes} {face} eye {k}: {}",
                        cols.len()
                    );
                    assert_eq!(gaps, 0, "{body} {eyes} {face} eye {k}: {cols:?}");
                }
            }
        }
    }
}

#[test]
fn avatar_catch_light_one_in_each_eye_and_moves_with_the_iris() {
    for eyes in ["calm", "bright", "narrow", "soft"] {
        let mid = glints(&head((0.0, 0.0), eyes));
        assert_eq!(mid.len(), 2, "{eyes}: a catch-light in each eye");
        // (that it is on the same side of the pupil in both eyes is the next test's)
        let left = glints(&head((-1.0, 0.0), eyes));
        let right = glints(&head((1.0, 0.0), eyes));
        let up = glints(&head((0.0, 1.0), eyes));
        for k in 0..2 {
            assert!(
                left[k].0 < mid[k].0 - 1.0 && right[k].0 > mid[k].0 + 1.0,
                "{eyes} eye {k}: it follows the iris sideways: {:?} {:?} {:?}",
                left[k],
                mid[k],
                right[k]
            );
            assert!(
                up[k].1 < mid[k].1 - 0.3,
                "{eyes} eye {k}: and upwards: {:?} {:?}",
                up[k],
                mid[k]
            );
        }
    }
}

/// the texels of one cell of the picture that a material shows: linear colour and alpha
fn texels(m: &Model, i: usize, cell: [f32; 2]) -> Vec<(f32, f32, [f32; 3], f32)> {
    let mt = &m.mats[i];
    let im = &m.images[mt.tex.expect("a picture")];
    let (x0, y0) = (
        (cell[0] * im.w as f32).round() as u32,
        (cell[1] * im.h as f32).round() as u32,
    );
    let (cw, ch) = (
        (mt.uv_scale.x * im.w as f32).round() as u32,
        (mt.uv_scale.y * im.h as f32).round() as u32,
    );
    assert_eq!([cw as f32, ch as f32], look::CELL, "{}", mt.name);
    let mut out = vec![];
    for y in 0..ch {
        for x in 0..cw {
            let p = &im.px[(((y0 + y) * im.w + x0 + x) * 4) as usize..][..4];
            let c = [0, 1, 2].map(|k| look::dec(p[k] as f32 / 255.0));
            out.push((
                (x as f32 + 0.5) / cw as f32,
                (y as f32 + 0.5) / ch as f32,
                c,
                p[3] as f32 / 255.0,
            ));
        }
    }
    out
}

/// every cell that a material shows: its own, and what each face gives it
fn cells(m: &Model, i: usize) -> Vec<(String, [f32; 2])> {
    let mut out = vec![("open".to_string(), m.mats[i].uv_off.to_array())];
    for (name, e) in &m.exprs {
        out.extend(
            e.uv.iter()
                .filter(|u| u.0 == i)
                .map(|u| (name.clone(), u.1.to_array())),
        );
    }
    out
}

/// What is taken out of the lid pictures is their light dot and nothing of their lines: read from
/// the pictures that are shipped, every cell of every lid of both bodies.
#[test]
fn avatar_lid_pictures_lose_their_dot_and_nothing_of_their_lines() {
    let lum = |c: &[f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    assert_eq!(look::lid_kept(glam::Vec3::ZERO), 1.0);
    assert_eq!(look::lid_kept(glam::Vec3::ONE), 0.0);
    for body in ["a", "b"] {
        let l = Loaded::body(body, &Stop::new()).expect("figure");
        let m = &l.model;
        let (mut lids, mut dotted) = (0, 0);
        for i in (0..m.mats.len()).filter(|i| m.mats[*i].name.starts_with("face.eyeL")) {
            lids += 1;
            for (face, cell) in cells(m, i) {
                let (mut lines, mut dot, mut between) = (0, 0, 0);
                for (_, _, c, a) in texels(m, i, cell) {
                    if a <= 0.0 {
                        continue;
                    }
                    let kept = look::lid_kept(glam::Vec3::from(c));
                    if lum(&c) <= 0.02 {
                        assert_eq!(kept, 1.0, "{body} {} {face}: a line", m.mats[i].name);
                        lines += 1;
                    } else if lum(&c) >= 0.055 {
                        assert_eq!(kept, 0.0, "{body} {} {face}: the dot", m.mats[i].name);
                        dot += 1;
                    } else {
                        between += 1;
                    }
                }
                assert!(lines > 500, "{body} {} {face}: {lines}", m.mats[i].name);
                // (where the dot lies on a line, a few texels are a mixture of both)
                assert!(between <= 6, "{body} {} {face}: {between}", m.mats[i].name);
                dotted += (dot >= 10) as usize;
            }
        }
        // four shapes of eyes, two eyes; the open eye, the wide one, the sad one and the two glances
        // carry the dot (several faces show the same cell)
        println!("{body}: {lids} lids, {dotted} cells with the dot");
        assert_eq!(lids, 8, "{body}");
        assert!(dotted >= lids * 5, "{body}: {dotted}");
    }
}

/// The catch-light is where the pupil of the cell is, by the same step to the side in every cell:
/// the numbers of the look against the pictures that are shipped. The right eye's is on the other
/// side in its picture, which is mirrored on the face.
#[test]
fn avatar_catch_light_follows_the_pupil_of_each_cell() {
    let rows = builtin::rows();
    for body in ["a", "b"] {
        let l = Loaded::body(body, &Stop::new()).expect("figure");
        let m = &l.model;
        let d = Spec::look(rows.with(&rows.usual(), "body", body).unwrap()).dress(&l);
        let mut seen = 0;
        for i in 0..m.mats.len() {
            let name = &m.mats[i].name;
            let own = look::material(m, i, &Default::default(), &d, None)[27];
            if name.starts_with("face.eyeL") {
                assert_eq!(own, -1.0, "{name}");
            }
            if !lco_avatar::face::iris(name) {
                assert!(own <= 0.0, "{name}: only an iris has a catch-light");
                continue;
            }
            // in the outline nothing has one
            let flat = look::material(m, i, &Default::default(), &d, Some([0.0; 3]));
            assert_eq!(flat[27], 0.0, "{name}");
            let side = if lco_avatar::face::iris_mirrored(name) {
                -1.0
            } else {
                1.0
            };
            for face in ["", "surprised", "sad", "lookLeft", "lookRight"] {
                let f = lco_avatar::face::face(m, &[(face, 1.0)]);
                let u = look::material(m, i, &f, &d, None);
                let (lo, _) = look::cell(&u).expect("an iris keeps to its cell");
                // the pupil: the black of the cell
                let (mut sum, mut n) = (0.0, 0);
                for (x, _, c, a) in texels(m, i, lo) {
                    if a > 0.8 && c.iter().all(|c| *c < 0.004) {
                        sum += x;
                        n += 1;
                    }
                }
                assert!(n > 100, "{body} {name} {face}: a pupil of {n} texels");
                let pupil = sum / n as f32;
                println!(
                    "{body} {name} {face:<9}: pupil at {pupil:.4}, catch-light at {:.4}",
                    u[27]
                );
                assert!(
                    (u[27] - (pupil + side * CATCH[0])).abs() < 0.008,
                    "{body} {name} {face}: {} against a pupil at {pupil}",
                    u[27]
                );
                // which cell is which: the glance of the mirrored eye is the other one's picture
                let glance = match (face, side > 0.0) {
                    ("lookLeft", true) | ("lookRight", false) => GLANCE[0],
                    ("lookRight", true) | ("lookLeft", false) => -GLANCE[1],
                    _ => 0.0,
                };
                assert!(
                    (pupil - PUPIL - glance).abs() < 0.006,
                    "{body} {name} {face}: {pupil}"
                );
                seen += 1;
            }
        }
        assert_eq!(
            seen,
            8 * 5,
            "{body}: four shapes of eyes, two eyes, five cells"
        );
    }
}

#[test]
fn avatar_contact_shadow_lies_under_the_shoes() {
    let l = Loaded::body("a", &Stop::new()).expect("figure");
    let spec = Spec::nobody();
    let dress = spec.dress(&l);
    let draw = |shadow: f32| {
        let mut stage = lco_avatar::look::Stage::default();
        stage.shadow = shadow;
        stage.mirror = 0.0;
        still::draw(
            &l,
            &dress,
            &Want {
                height: 700,
                threads: 2,
                stage,
                ..Want::default()
            },
            &Stop::new(),
        )
        .expect("a still")
    };
    let (with, without) = (draw(0.35), draw(0.0));
    // darkness added at the feet: the rows round the soles, the middle of the picture
    let (mut added, mut far) = (0.0, 0.0);
    for y in 0..with.h {
        for x in 0..with.w {
            let i = ((y * with.w + x) * 4) as usize;
            let d: f32 = (0..4)
                .map(|c| (with.px[i + c] as f32 - without.px[i + c] as f32).abs())
                .sum();
            if y > with.h * 70 / 100 && y < with.h * 90 / 100 {
                added += d;
            } else {
                far += d;
            }
        }
    }
    println!("shadow: {added} round the soles, {far} elsewhere");
    assert!(added > 20000.0, "a shadow lies round the shoes: {added}");
    assert!(added > far * 4.0, "and not elsewhere: {far}");
}

/// what the springs cost: milliseconds of one `Live::play` of a walking figure
#[test]
#[ignore = "measures: run with --nocapture on a quiet machine"]
fn avatar_fx_cost_cpu() {
    let l = Loaded::body("a", &Stop::new()).expect("figure");
    let spec = Spec::nobody();
    let d = spec.dress(&l);
    for sway in [true, false, true, false] {
        let mut live = Live::new_in(&l, &d, sway);
        let n = 300;
        let t = Instant::now();
        for k in 0..n {
            let play = Play {
                layers: l
                    .stand_of(&d)
                    .map(|clip| Layer {
                        clip,
                        at: (k % 30) as f32 / 30.0,
                        weight: 1.0,
                    })
                    .into_iter()
                    .collect(),
                breath: (k % 60) as f32 / 60.0,
                look: (0.0, 0.0),
                blink: 0.0,
                face: &[],
                turn: (k % 40) as f32,
                own: 1.0,
                floor: 1.0,
                rest: 0.0,
                time: k as f64 / 30.0,
                eyes: (0.0, 0.0),
                held: None,
            };
            live.play(&l, &d, View::Body, &play);
            let _ = live.shot(&l, &d, View::Body, &Default::default(), &play, (310, 700));
        }
        println!(
            "CPU sway {sway}: {:.3} ms per frame",
            t.elapsed().as_secs_f64() * 1000.0 / n as f64
        );
    }
}
