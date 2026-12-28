//! The light on a figure and the floor under it, measured on a column: what the two lights from
//! behind do to its edges, and what keeps them off.
mod common;
use common::glb::{self, Glb};
use glam::Vec3;
use lco_avatar::face::{self, Face};
use lco_avatar::figure::Dress;
use lco_avatar::look::{self, Light, Shot, Stage, View, dec};
use lco_avatar::model::*;
use lco_avatar::pose::{Pose, Rig, skin_cpu};
use lco_avatar::refused::Stop;
use lco_avatar::soft;

/// 1.7 m tall, 0.2 m to its edge; `nrm` says where its surface looks at an angle
fn column(col: [u8; 4], ao: bool, nrm: impl Fn(f32) -> Vec3) -> Model {
    let mut m = glb::read(&Glb::one_box().bytes()).expect("a box");
    let one = m.parts[0].verts[0];
    let (mut verts, mut idx) = (vec![], vec![]);
    for i in 0..=64u32 {
        let a = i as f32 / 64.0 * std::f32::consts::TAU;
        for y in [0.0, 1.7] {
            verts.push(Vert {
                pos: [a.sin() * 0.2, y, a.cos() * 0.2],
                nrm: nrm(a).into(),
                col,
                ..one
            });
        }
        if i < 64 {
            let k = i * 2;
            idx.extend([k, k + 2, k + 1, k + 1, k + 2, k + 3]);
        }
    }
    (m.parts[0].verts, m.parts[0].idx) = (verts, idx);
    m.height = 1.7;
    m.mats[m.parts[0].mat] = Material {
        kind: "cloth".into(),
        ao,
        ..Material::default()
    };
    m
}

fn round(a: f32) -> Vec3 {
    Vec3::new(a.sin(), 0.0, a.cos())
}

fn shot(m: &Model, change: impl Fn(&mut Light)) -> (Rig, Shot) {
    let mut rig = Rig::new(m);
    let d = Dress::plain(m);
    rig.palette(m, &Pose::rest(m), d.root(m, 0.0), 1.0);
    let mut s = look::shot(&Stage::default(), View::Body, m, &rig, &d, 176, 400);
    change(&mut s.light);
    (rig, s)
}

/// how bright it is in the middle, at the viewer's right edge and at the left one
fn edges(m: &Model, change: impl Fn(&mut Light)) -> (f32, f32, f32) {
    let (rig, s) = shot(m, change);
    let (d, f) = (Dress::plain(m), Face::default());
    let mut sk = vec![];
    skin_cpu(m, &rig.pal, &face::shape(m, &f), &d.hidden, &mut sk);
    let px = soft::draw(
        &soft::Job {
            m,
            mips: &soft::mips_of(m, &Stop::new()).expect("no pictures"),
            dress: &d,
            sk: &sk,
            shot: &s,
            face: &f,
            w: 176,
            h: 400,
            threads: 1,
        },
        &Stop::new(),
    )
    .expect("a picture");
    let at = |x: usize, y: usize| {
        let p = &px[(y * 176 + x) * 4..][..4];
        assert_eq!(p[3], 255, "at {x}, {y}");
        (dec(p[0] as f32 / 255.0) + dec(p[1] as f32 / 255.0) + dec(p[2] as f32 / 255.0)) / 3.0
    };
    let mean = |from: usize| {
        let mut v = 0.0;
        for y in 180..220 {
            for x in from..from + 4 {
                v += at(x, y);
            }
        }
        v / 160.0
    };
    (mean(86), mean(88 + 26), mean(88 - 30))
}

const FULL: [u8; 4] = [255, 255, 255, 255];

fn usual(m: &Model) -> (f32, f32, f32) {
    edges(m, |_| {})
}
fn without_edges(m: &Model) -> (f32, f32, f32) {
    edges(m, |l| l.rim = Vec3::ZERO)
}
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01 * b
}

#[test]
fn avatar_light_has_bright_edges() {
    let m = column(FULL, true, round);
    let (mid, right, left) = usual(&m);
    // of a light grey column: a dark middle, a bright edge on the right, a weaker one on the left
    assert!((0.36..0.47).contains(&mid), "{mid}");
    assert!((1.8..2.5).contains(&(right / mid)), "{right} of {mid}");
    assert!((1.0..1.3).contains(&(left / mid)), "{left} of {mid}");
    let (m0, r0, l0) = without_edges(&m);
    assert!(
        near(m0, mid) && r0 < mid && l0 < mid * 0.8,
        "{m0} {r0} {l0}"
    );
    let (_, r1, l1) = edges(&m, |l| l.rim_back = 0.0);
    assert!(near(r1, right) && near(l1, l0), "{r1} {l1}");
    // what is left without the key light
    let (sky, _, _) = edges(&m, |l| l.key = Vec3::ZERO);
    assert!((0.16..0.22).contains(&sky), "{sky}");
}

#[test]
fn avatar_light_keeps_off_what_is_not_open() {
    // inside the face: the file says so beside the shade
    let closed = [255, 255, 0, 255];
    let m = column(closed, true, round);
    assert_eq!(usual(&m), without_edges(&m));
    // half open is half as bright an edge
    let half = column([255, 255, 128, 255], true, round);
    let (a, b, c) = (
        usual(&half).1,
        without_edges(&half).1,
        usual(&column(FULL, true, round)).1,
    );
    assert!(
        (0.4..0.65).contains(&((a - b) / (c - b))),
        "{a} of {b} to {c}"
    );
    // as a share of the shade: in the shade it is open all the same
    let m = column([220, 220, 220, 255], true, round);
    assert!(usual(&m).1 > without_edges(&m).1 * 1.8);
    // of somebody else's file it is a colour and says nothing
    let m = column(closed, false, round);
    assert!(usual(&m).1 > without_edges(&m).1 * 1.8);
    // a fold
    let m = column([100, 100, 100, 255], true, round);
    assert_eq!(usual(&m), without_edges(&m));
}

#[test]
fn avatar_light_keeps_off_stretched_normals() {
    // it faces the viewer, and its normals look to the side
    let m = column(FULL, true, |_| Vec3::X);
    let (mid, _, _) = usual(&m);
    let (without, _, _) = without_edges(&m);
    assert!(near(mid, without), "{mid} {without}");
}

// ---- the floor

/// the alpha of a picture's row at the feet, with no feet in the way
fn floor_row(m: &Model) -> Vec<u8> {
    let (rig, mut s) = shot(m, |_| {});
    s.mirror = 0.0;
    let (d, f) = (Dress::plain(m), Face::default());
    let mut sk = vec![];
    skin_cpu(m, &rig.pal, &face::shape(m, &f), &d.hidden, &mut sk);
    let job = soft::Job {
        m,
        mips: &vec![],
        dress: &d,
        sk: &sk,
        shot: &s,
        face: &f,
        w: 176,
        h: 400,
        threads: 1,
    };
    let px = soft::draw(&job, &Stop::new()).expect("a picture");
    (0..176).map(|x| px[(316 * 176 + x) * 4 + 3]).collect()
}

#[test]
fn avatar_light_floor_is_a_flat_disc() {
    // a stick that begins far above the floor: nothing but its shadow is there
    let mut m = column(FULL, true, round);
    for v in &mut m.parts[0].verts {
        v.pos = [v.pos[0] * 0.05, 1.5 + v.pos[1] * 0.1, v.pos[2] * 0.05];
    }
    let (_, s) = shot(&m, |_| {});
    // without feet: as dark as with both on the floor
    assert!((s.blobs[5][2] - 0.36).abs() < 1e-4, "{:?}", s.blobs);
    let row = floor_row(&m);
    // 160 px a metre, and the disc is 0.45 m to its border, its middle a little to the right
    let at = |px: i32| row[(88 + 2 + px) as usize] as i32;
    assert!((at(0) - 92).abs() <= 3, "{row:?}");
    for x in [-34, -20, 20, 34] {
        assert!((at(x) - at(0)).abs() <= 1, "flat in the middle: {row:?}");
    }
    for x in [-58, 58] {
        let part = at(x) as f32 / at(0) as f32;
        assert!((0.15..0.5).contains(&part), "soft at its border: {row:?}");
    }
    assert!(at(-76) == 0 && at(76) == 0, "{row:?}");
}

#[test]
fn avatar_light_floor_follows_the_feet() {
    let l = common::body("a");
    let m = &l.model;
    let of = |change: &dyn Fn(&mut Pose)| {
        let (mut rig, mut p) = (Rig::new(m), Pose::rest(m));
        change(&mut p);
        let d = Dress::plain(m);
        rig.palette(m, &p, d.root(m, 0.0), 1.0);
        let s = look::shot(&Stage::default(), View::Body, m, &rig, &d, 176, 400);
        let hips = rig.at(m, "hips").expect("hips");
        (s.blobs, hips)
    };
    let (b, hips) = of(&|_| {});
    let k = m.height / 1.7;
    // two faint soles and the disc, which lies between the hips and the feet
    for (i, strong) in [(1, 0.20), (3, 0.20), (5, 0.36)] {
        assert!((b[i][2] - strong).abs() < 0.02, "{b:?}");
    }
    assert!((b[4][0] - hips.x - 0.012 * k).abs() < 0.01, "{b:?}");
    // moved to the side: it comes along
    let bone = |n: &str| m.human[n];
    let (c, _) = of(&|p| p.t[bone("hips")].x += 0.2);
    assert!((c[4][0] - b[4][0] - 0.2).abs() < 1e-3, "{c:?}");
    // one foot out to the side
    let out = glam::Quat::from_rotation_z(0.6);
    let (c, hips) = of(&|p| {
        let i = bone("leftUpperLeg");
        p.r[i] = out * p.r[i];
    });
    assert!((c[4][0] - hips.x).abs() > 0.04, "{c:?}");
    // one foot lifted: its own spot goes, the disc stays
    let up = glam::Quat::from_rotation_x(-1.3);
    let (c, _) = of(&|p| {
        let i = bone("leftUpperLeg");
        p.r[i] = up * p.r[i];
    });
    assert!(
        c[1][2].min(c[3][2]) < 0.05 && c[1][2].max(c[3][2]) > 0.18,
        "{c:?}"
    );
    assert!((c[5][2] - b[5][2]).abs() < 0.02, "{c:?}");
    // a jump: all of it fades
    let (c, _) = of(&|p| p.t[bone("hips")].y += 0.4);
    assert!(c[1][2] < 0.03 && c[3][2] < 0.03, "{c:?}");
    assert!((c[5][2] - 0.36 * 0.55).abs() < 0.01, "{c:?}");
    // wider while it is in the air
    assert!(c[0][2] > b[0][2] * 1.8 && c[0][3] > b[0][3] * 1.8, "{c:?}");
}

#[test]
fn avatar_light_contact_fades_with_the_height_of_the_sole() {
    // the curve: full on the floor, gone by 4.5 cm, smooth and never rising
    assert_eq!(look::contact_fade(0.0), 1.0);
    assert_eq!(look::contact_fade(0.008), 1.0);
    assert_eq!(look::contact_fade(0.045), 0.0);
    assert_eq!(look::contact_fade(0.3), 0.0);
    let mut last = 1.0;
    for i in 0..=100 {
        let f = look::contact_fade(i as f32 * 0.0005);
        assert!(f <= last + 1e-6 && (0.0..=1.0).contains(&f), "{i}: {f}");
        assert!(last - f < 0.06, "no jump at {i}: {last} -> {f}");
        last = f;
    }
    assert!(look::contact_fade(0.0265) > 0.4 && look::contact_fade(0.0265) < 0.6);
    // a flat sole has height 0, a heel or a toe up counts by its lowest point
    assert!(look::sole_height(0.0851, 0.0277, 1.0).abs() < 1e-6);
    assert!(
        (look::sole_height(0.1851, 0.0277, 1.0)).abs() < 1e-6,
        "the toe is still down"
    );
    assert!((look::sole_height(0.1851, 0.0777, 1.0) - 0.05).abs() < 1e-6);
    // on a real figure: both rings dark on the floor, the lifted foot's ring gone, the other kept
    let l = common::body("a");
    let m = &l.model;
    let of = |change: &dyn Fn(&mut Pose)| {
        let (mut rig, mut p) = (Rig::new(m), Pose::rest(m));
        change(&mut p);
        let d = Dress::plain(m);
        rig.palette(m, &p, d.root(m, 0.0), 1.0);
        look::shot(&Stage::default(), View::Body, m, &rig, &d, 176, 400).cores
    };
    let k = of(&|_| {});
    assert!(k[1][2] > 0.2 && k[3][2] > 0.2, "{k:?}");
    let up = glam::Quat::from_rotation_x(-1.3);
    let c = of(&|p| {
        let i = m.human["leftUpperLeg"];
        p.r[i] = up * p.r[i];
    });
    assert!(
        c[1][2].min(c[3][2]) < 0.01 && c[1][2].max(c[3][2]) > 0.2,
        "{c:?}"
    );
    // a jump: both gone
    let c = of(&|p| p.t[m.human["hips"]].y += 0.4);
    assert!(c[1][2] < 0.01 && c[3][2] < 0.01, "{c:?}");
}
