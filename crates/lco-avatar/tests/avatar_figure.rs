//! The built-in figure and how it stands in its picture: files, outline, heights, proportions,
//! borders, clips.
mod common;
use common::glb::{self, Glb};
use common::reach::{LARGEST, Reach, one as reach_one, reach};
use glam::{Quat, Vec3};
use lco_avatar::builtin;
use lco_avatar::choices::{Look, Rows, SLOT, STAND};
use lco_avatar::face::{self, Face};
use lco_avatar::figure::Dress;
use lco_avatar::host::Play;
use lco_avatar::live::{Changed, Live};
use lco_avatar::loaded::{FileKey, Loaded};
use lco_avatar::look::{self, Stage, View, enc8};
use lco_avatar::measure;
use lco_avatar::model::*;
use lco_avatar::plan::Layer;
use lco_avatar::pose::{Pose, Rig, sample};
use lco_avatar::presets;
use lco_avatar::refused::Stop;
use lco_avatar::retarget::retarget;
use lco_avatar::still::{self, Spec, Still, Want};
use serde_json::json;
use sha2::{Digest, Sha256};

fn stop() -> Stop {
    Stop::new()
}

/// first and last row or column of a picture that shows something of the figure itself (the floor
/// shadow is fainter)
fn ink(s: &Still, least: u8) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for y in 0..s.h {
        for x in 0..s.w {
            if s.px[((y * s.w + x) * 4 + 3) as usize] >= least {
                let o = b.unwrap_or((x, y, x, y));
                b = Some((o.0.min(x), o.1.min(y), o.2.max(x), o.3.max(y)));
            }
        }
    }
    b
}

/// the stage without its floor: only the figure itself draws something
fn bare() -> Stage {
    Stage {
        mirror: 0.0,
        shadow: 0.0,
        ..Stage::default()
    }
}

// ---- files

#[test]
fn avatar_default_files() {
    // the files that are built in are the recorded ones, every one of them, and nothing else lies
    // beside them
    let mut want: std::collections::BTreeMap<String, String> = builtin::SUMS
        .lines()
        .filter_map(|l| l.split_once("  "))
        .map(|(h, n)| (n.to_string(), h.to_string()))
        .collect();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
    for e in std::fs::read_dir(dir)
        .expect("the folder of the figure")
        .flatten()
    {
        let name = e.file_name().to_string_lossy().to_string();
        if name == "SHA256SUMS" {
            continue;
        }
        let data = std::fs::read(e.path()).expect("a file");
        let hash: String = Sha256::digest(&data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            want.remove(&name),
            Some(hash),
            "{name} is not the recorded file"
        );
    }
    assert!(want.is_empty(), "missing: {want:?}");
    for (n, built) in [("avatar-a.glb", builtin::A), ("avatar-b.glb", builtin::B)] {
        assert!(
            built == std::fs::read(format!("{dir}/{n}")).expect("a file"),
            "{n}: the program holds another one"
        );
    }
}

#[test]
fn avatar_default_files_hold_what_the_form_offers() {
    let rows = builtin::rows();
    for which in ["a", "b"] {
        let l = common::body(which);
        let m = &l.model;
        let sets = m.sets.as_ref().expect("our own file");
        // the joints that hold skin (167 on both), not all bones (218, check.py pins those at 256): the renderer takes 256
        // (limits::JOINTS), and every one costs a matrix a picture. It was 160 before the striped scarf and the cape came,
        // whose chains hold 18, and the poncho's and the trench coat's took it on
        assert!(
            m.humanoid()
                && m.tris() <= lco_avatar::limits::BUILTIN_TRIANGLES
                && m.palette.len() <= 192,
            "{which}: {} triangles, {} joints",
            m.tris(),
            m.palette.len()
        );
        assert!(m.images.iter().all(|i| i.w <= 1024 && i.h <= 1024));
        for r in &rows.rows {
            for c in &r.choices {
                for p in &c.set.parts {
                    assert!(
                        sets.parts.contains_key(p)
                            && m.parts.iter().any(|x| x.name.split('/').next() == Some(p)),
                        "{which}: {}: no part {p}",
                        r.id
                    );
                }
                for s in c.set.colors.keys() {
                    assert!(
                        m.mats.iter().any(|x| x.slot == *s),
                        "{which}: {}: nothing has the colour {s}",
                        r.id
                    );
                }
                for b in c.set.bones.keys() {
                    assert!(
                        m.nodes.iter().any(|x| x.name == *b),
                        "{which}: {}: no bone {b}",
                        r.id
                    );
                }
                for mat in c.set.uv.keys().chain(c.set.shift.keys()) {
                    assert!(
                        m.mats.iter().any(|x| x.name == *mat),
                        "{which}: {}: no material {mat}",
                        r.id
                    );
                }
            }
            // a choice that changes nothing would be a tile that looks like its neighbour (a row that works on some parts
            // only is asked with the first of them worn: what "None" of the prints takes off is part of that one)
            let sets: Vec<_> = match r.on.first().and_then(|p| p.split_once(':')) {
                Some((row, id)) => {
                    let l = rows.with(&rows.usual(), row, id).expect("a choice");
                    let l = |c| rows.with(&l, &r.id, c).expect("a choice");
                    let worn = r.choices.iter().map(|c| rows.worn(&l(&c.id)));
                    worn.map(|w| format!("{w:?}")).collect()
                }
                None => r.choices.iter().map(|c| format!("{:?}", c.set)).collect(),
            };
            assert!(
                (0..sets.len()).all(|i| (0..i).all(|j| sets[i] != sets[j])),
                "{}: two choices do the same",
                r.id
            );
        }
        // clips: what the program asks for by name is there
        for n in [
            "idle", "look", "shift", "wave", "stretch", "cheer", "thumb", "sit",
        ] {
            assert!(l.clips.iter().any(|c| c.name == n), "{which}: no clip {n}");
        }
        assert_eq!(l.info[l.stand.expect("it stands")].name, "idle");
        assert!(m.exprs.contains_key("blink"));
        // what a clip leads into and what it comes out of is there; so are the faces it has
        for c in &l.clips {
            for k in [&c.says.then, &c.says.needs].into_iter().flatten() {
                let to = l.clips.iter().find(|x| x.name == k.clip);
                let to = to.unwrap_or_else(|| panic!("{which}: {}: no {}", c.name, k.clip));
                assert!(to.says.loops && k.at >= 0.0 && k.at < to.len, "{}", c.name);
            }
            for a in &c.acts {
                assert!(m.exprs.contains_key(&a.face), "{}: {}", c.name, a.face);
                assert!(a.from < c.len && a.to <= c.len + 0.3, "{}: {a:?}", c.name);
            }
        }
        // whatever it stands on, it has all of this on the same feet
        for (k, stand) in l.info.iter().enumerate().filter(|c| c.1.says.stand) {
            let p = lco_avatar::plan::Plan::new(1, l.info.clone(), Some(k), 0.0);
            for n in [
                "look", "shift", "wave", "stretch", "cheer", "thumb", "leave",
            ] {
                let (c, _) = p.means(n).unwrap_or_else(|| panic!("{which}: no {n}"));
                assert_eq!(l.info[c].says.feet, stand.says.feet, "{which}: {n}");
            }
        }
    }
}

#[test]
fn avatar_new_tops_resolve_in_both_bodies() {
    // the tops of the wardrobe (vest, varsity jacket, cardigan, tank and the two-colour ones) are choices of the top
    // row, name a part that both bodies hold, and are drawn in both of them
    let rows = builtin::rows();
    let row = rows
        .rows
        .iter()
        .find(|r| r.id == "top")
        .expect("the top row");
    for id in [
        "vest",
        "varsity",
        "cardigan",
        "tank",
        "fan",
        "blockhoodie",
        "paneljacket",
    ] {
        let c = row
            .choices
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("no choice {id}"));
        assert!(
            c.set.parts.contains(&format!("top:{id}")),
            "{id}: it does not name its part"
        );
        for which in ["a", "b"] {
            let l = common::body(which);
            for p in &c.set.parts {
                assert!(
                    l.model
                        .parts
                        .iter()
                        .any(|x| x.name.split('/').next() == Some(p.as_str())),
                    "{which}: {id}: no part {p}"
                );
            }
        }
    }
}

#[test]
fn avatar_presets_can_be_drawn() {
    // every ready-made figure, in every view, small: a picture with a figure in it
    for p in builtin::presets() {
        let spec = Spec::look(p.look.clone());
        let FileKey::Body(b) = spec.file else {
            panic!("a body")
        };
        let l = common::body(b);
        for view in [View::Body, View::Head, View::Back] {
            let s = still::draw(
                l,
                &spec.dress(l),
                &Want {
                    view,
                    height: 160,
                    ..Want::default()
                },
                &stop(),
            )
            .expect("a picture");
            let i = ink(&s, 250).expect("something is drawn");
            assert!(i.3 - i.1 > 90, "{} {view:?}: {i:?}", p.id);
        }
    }
    // no two of them look alike, nor are they ten of one shape
    for row in ["height", "width", "head", "nose", "ears", "face-shape"] {
        if builtin::rows().row(row).is_some() {
            let mut v: Vec<_> = builtin::presets().iter().map(|p| &p.look.0[row]).collect();
            v.sort();
            v.dedup();
            assert!(v.len() > 2, "{row}: {v:?}");
        }
    }
    let looks: Vec<_> = builtin::presets().iter().map(|p| p.look.clone()).collect();
    assert!((0..looks.len()).all(|i| (0..i).all(|j| looks[i] != looks[j])));
}

// ---- the outline

#[test]
fn avatar_outline() {
    let l = common::body("a");
    let spec = Spec::nobody();
    let draw = |view| {
        still::draw(
            l,
            &spec.dress(l),
            &Want {
                view,
                height: 400,
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
    };
    let tone = look::hex(look::OUTLINE).expect("a colour").map(enc8);
    for view in [View::Body, View::Head, View::Back] {
        let s = draw(view);
        let mut full = 0;
        for p in s.px.as_chunks::<4>().0.iter().filter(|p| p[3] == 255) {
            assert_eq!(
                [p[0], p[1], p[2]],
                tone,
                "{view:?}: one tone, without light, face and clothes"
            );
            full += 1;
        }
        assert!(full > 5000, "{view:?}: {full} pixels");
    }
    // it has its floor shadow, in front of the feet where the figure is not
    let s = draw(View::Body);
    let floor = (s.h as f32 * 0.805) as u32;
    let shade = (0..s.w)
        .map(|x| s.px[((floor * s.w + x) * 4 + 3) as usize])
        .max()
        .unwrap_or(0);
    assert!((20..255).contains(&shade), "{shade}");
    // the same shape as the figure that wears the usual things
    let usual = still::draw(
        l,
        &Dress::new(&l.model, None, builtin::rows()),
        &Want {
            height: 400,
            stage: bare(),
            ..Want::default()
        },
        &stop(),
    )
    .expect("a picture");
    let alone = still::draw(
        l,
        &spec.dress(l),
        &Want {
            height: 400,
            stage: bare(),
            ..Want::default()
        },
        &stop(),
    )
    .expect("a picture");
    let other = usual
        .px
        .as_chunks::<4>()
        .0
        .iter()
        .zip(alone.px.as_chunks::<4>().0)
        .filter(|(a, b)| (a[3] > 127) != (b[3] > 127))
        .count();
    assert!(other < 30, "{other} pixels of another shape");
}

#[test]
fn avatar_outline_has_no_face() {
    // the layers of the face draw nothing at all: together they would be a second, thicker edge
    for which in ["a", "b"] {
        let l = common::body(which);
        let d = Spec::nobody().dress(l);
        let mut layers = 0;
        for (i, mt) in l.model.mats.iter().enumerate() {
            let tone = look::hex(look::OUTLINE);
            let u = look::material(&l.model, i, &Face::default(), &d, tone);
            if mt.alpha == Alpha::Blend {
                assert_eq!(u[3], 0.0, "{}", mt.name);
                layers += 1;
            } else {
                assert_eq!(u[3], mt.color.w, "{}", mt.name);
            }
            assert_eq!(Some([u[0], u[1], u[2]]), tone, "{}", mt.name);
        }
        assert!(layers > 4, "{layers}");
    }
}

#[test]
fn avatar_outline_of_a_picture_with_holes() {
    // the pictures on the things it wears do not show, their holes do
    let png = {
        let mut p = image::RgbaImage::from_pixel(4, 4, image::Rgba([250, 10, 10, 255]));
        for (x, _, c) in p.enumerate_pixels_mut() {
            *c = match x {
                0 => image::Rgba([10, 250, 10, 255]),
                3 => image::Rgba([10, 250, 10, 0]),
                _ => *c,
            };
        }
        let mut out = std::io::Cursor::new(vec![]);
        p.write_to(&mut out, image::ImageFormat::Png)
            .expect("a PNG");
        out.into_inner()
    };
    let figure = |mask: bool| {
        let mut g = Glb::new();
        let mat = g.shown_picture(&png, "image/png");
        if mask {
            g.j["materials"][mat]["alphaMode"] = json!("MASK");
        }
        g.j["materials"][mat]["doubleSided"] = json!(true);
        let pos = g.places(&[
            [-0.3, 0.0, 0.0],
            [0.3, 0.0, 0.0],
            [0.3, 1.7, 0.0],
            [-0.3, 1.7, 0.0],
        ]);
        let uv = g.floats("VEC2", 2, &[0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
        let idx = g.whole(&[0, 1, 2, 0, 2, 3]);
        let m = g.mesh("skin:all", pos, Some(idx), Some(mat));
        g.j["meshes"][m]["primitives"][0]["attributes"]["TEXCOORD_0"] = json!(uv);
        g.node(json!({ "mesh": m }));
        g.extension("LCO_avatar", json!({ "body_height": 1.7 }));
        let l = Loaded::user(
            FileKey::User("x".into(), 0),
            &g.bytes(),
            common::body("a"),
            &stop(),
        )
        .expect("a figure");
        still::draw(
            &l,
            &Dress::outline(&l.model, builtin::rows()),
            &Want {
                height: 300,
                stage: bare(),
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
    };
    let tone = look::hex(look::OUTLINE).expect("a colour").map(enc8);
    let full = |s: &Still| {
        let n =
            s.px.as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] == 255)
                .inspect(|p| assert_eq!([p[0], p[1], p[2]], tone))
                .count();
        assert!(n > 4000, "{n}");
        n as f32
    };
    let (whole, cut) = (full(&figure(false)), full(&figure(true)));
    assert!(
        (0.70..0.85).contains(&(cut / whole)),
        "a quarter is a hole: {cut} of {whole}"
    );
}

#[test]
fn avatar_outline_in_every_pose() {
    let l = common::body("a");
    let tone = look::hex(look::OUTLINE).expect("a colour").map(enc8);
    for (i, c) in l.clips.iter().enumerate() {
        let mut p = Pose::rest(&l.model);
        sample(&l.clips[i], c.len * 0.4, &mut p);
        let s = still::draw_pose(
            l,
            &Spec::nobody().dress(l),
            &p,
            &Want {
                height: 200,
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture");
        assert!(
            s.px.as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] == 255)
                .all(|p| [p[0], p[1], p[2]] == tone),
            "{}",
            c.name
        );
    }
}

// ---- heights

#[test]
fn avatar_height_ignores_hair() {
    let l = common::body("a");
    let rows = builtin::rows();
    let hair = rows.row("hair").expect("hair");
    // the figure is as large with every hairdo: the soles and the eyes are where they were
    let mut feet = vec![];
    let mut heights = vec![];
    for c in &hair.choices {
        let look = rows.with(&rows.usual(), "hair", &c.id).expect("a choice");
        let d = Dress::new(&l.model, Some(&look), rows);
        let s = still::draw(
            l,
            &d,
            &Want {
                height: 600,
                stage: bare(),
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture");
        let i = ink(&s, 128).expect("a figure");
        feet.push(i.3);
        heights.push(i.1);
    }
    assert!(feet.iter().all(|f| *f == feet[0]), "{feet:?}");
    assert!(
        heights.iter().any(|h| *h != heights[0]),
        "the hairdos are of different heights: {heights:?}"
    );
    assert_eq!(l.model.height, l.model.body * (1.0 + measure::HAIR));
    // the usual hair stands as far over the head as the share says
    let mut p = Pose::rest(&l.model);
    sample(&l.clips[l.stand.expect("it stands")], 0.0, &mut p);
    let mut rig = Rig::new(&l.model);
    rig.palette(&l.model, &p, l.model.root, 1.0);
    let share = measure::hair_share(&l.model, &Dress::new(&l.model, None, rows));
    assert!((share - measure::HAIR).abs() < 0.02, "{share}");
    // a figure from outside with hair of half a metre is as tall as without it
    let with = |tall: f32| {
        let (mut g, bones) = glb::person(1.0, false);
        let mesh = g.cuboid([-0.05, 0.0, -0.05], [0.05, tall, 0.05]);
        g.j["meshes"][mesh]["name"] = json!("Hair_top");
        g.child(
            bones.iter().find(|b| b.0 == "head").expect("a head").1,
            json!({ "name": "hair", "mesh": mesh, "translation": [0.0, 0.4, 0.0] }),
        );
        glb::vrm(&mut g, &bones, json!({}));
        glb::read(&g.bytes()).expect("a figure")
    };
    let (a, b) = (with(0.01), with(0.6));
    assert!(
        (a.body - b.body).abs() < 1e-4 && (a.height - b.height).abs() < 1e-4,
        "{} and {}",
        a.body,
        b.body
    );
    // our own files say how tall the body is; what they say of their tallest hairdo is not asked
    let ours = |says: serde_json::Value| {
        let mut g = Glb::one_box();
        g.j["meshes"][0]["name"] = json!("hair:tall");
        let skin = g.cuboid([-0.2, 0.0, -0.1], [0.2, 1.25, 0.1]);
        g.j["meshes"][skin]["name"] = json!("skin:body");
        g.node(json!({ "mesh": skin }));
        g.extension("LCO_avatar", says);
        let m = glb::read(&g.bytes()).expect("a figure");
        assert_eq!(m.height, m.body * (1.0 + measure::HAIR));
        m.body
    };
    assert_eq!(ours(json!({ "body_height": 1.5, "height": 1.7 })), 1.5);
    // and one that does not say it is as tall as its skin
    assert!((ours(json!({ "height": 1.7 })) - 1.25).abs() < 1e-4);
    // but one whose every part is called hair is as tall as it is
    let mut g = Glb::one_box();
    g.j["meshes"][0]["name"] = json!("hair");
    assert!((glb::read(&g.bytes()).expect("a figure").body - 1.7).abs() < 1e-4);
}

#[test]
fn avatar_height_of_any_unit_and_place() {
    // centimetres, a giant, a figure far from the origin: all stand on the floor, about as tall as
    // a person
    for (k, at) in [
        (1.0, 0.0),
        (100.0, 0.0),
        (0.01, 0.0),
        (1000.0, 0.0),
        (1.0, 500.0),
        (30.0, -70.0),
    ] {
        let mut g = Glb::new();
        let m = g.cuboid(
            [-0.25 * k + at, at, -0.15 * k],
            [0.25 * k + at, 1.7 * k + at, 0.15 * k],
        );
        g.node(json!({ "mesh": m }));
        let m = glb::read(&g.bytes()).unwrap_or_else(|e| panic!("{k} {at}: {e}"));
        assert!((m.body - 1.7).abs() < 0.01, "{k} {at}: {}", m.body);
        let mut rig = Rig::new(&m);
        rig.palette(&m, &Pose::rest(&m), m.root, 1.0);
        let (lo, hi) = lco_avatar::cover::bounds(&m, &rig.pal, |_| true).expect("bounds");
        assert!(
            lo.y.abs() < 1e-3 && (hi.y - 1.7).abs() < 1e-2 && (lo.x + hi.x).abs() < 1e-2,
            "{k} {at}: {lo} {hi}"
        );
    }
    // a child stays a child
    let mut g = Glb::new();
    let m = g.cuboid([-0.1, 0.0, -0.1], [0.1, 1.0, 0.1]);
    g.node(json!({ "mesh": m }));
    assert!((glb::read(&g.bytes()).expect("a figure").body - 1.0).abs() < 1e-4);
}

#[test]
fn avatar_height_and_the_way_it_looks() {
    // whichever way a file is turned, the figure looks at the viewer: its left hand is on the
    // right, its toes are in front
    for old in [false, true] {
        for turns in [false, true] {
            let (mut g, bones) = glb::somebody(1.0, turns, old);
            if old {
                glb::old_vrm(&mut g, &bones);
            } else {
                glb::vrm(&mut g, &bones, json!({}));
            }
            let m = glb::read(&g.bytes()).expect("a person");
            let mut rig = Rig::new(&m);
            rig.palette(&m, &Pose::rest(&m), m.root, 1.0);
            let left = rig.at(&m, "leftHand").expect("a hand");
            let right = rig.at(&m, "rightHand").expect("a hand");
            assert!(
                left.x > 0.4 && right.x < -0.4,
                "{old} {turns}: {left} {right}"
            );
            // the boxes of the feet lie in front of their bones
            let feet = |p: &Part| p.name.contains("Foot");
            let (lo, hi) = lco_avatar::cover::bounds(&m, &rig.pal, feet).expect("feet");
            assert!(hi.z > 0.1 && lo.z > -0.1, "{old} {turns}: {lo} {hi}");
        }
    }
}

#[test]
fn avatar_height_in_the_picture_is_the_stages() {
    // 0.68 of the picture's height, soles 0.21 above its lower edge (3.10): with the hair that the
    // share stands for
    let l = common::body("a");
    let d = Dress::new(&l.model, None, builtin::rows());
    for h in [400, 878] {
        let s = still::draw(
            l,
            &d,
            &Want {
                height: h,
                stage: bare(),
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture");
        let i = ink(&s, 128).expect("a figure");
        let tall = (i.3 + 1 - i.1) as f32 / h as f32;
        let feet = 1.0 - (i.3 + 1) as f32 / h as f32;
        assert!((tall - 0.68).abs() < 0.02, "{tall} of the picture");
        // the toes stand a little in front of the middle of the soles
        assert!((feet - 0.21).abs() < 0.015, "{feet} above the edge");
        assert_eq!((s.w, s.h), ((h as f32 * 0.44).round() as u32, h));
    }
}

// ---- the stage

/// the largest figure's picture: with these numbers nothing of it reaches the border
const ROOMY: Stage = Stage {
    fill: 0.66,
    feet: 0.18,
    fov: 24.0,
    eye: 0.63,
    aspect: 0.46,
    mirror: 0.0,
    mirror_length: 0.15,
    shadow: 0.0,
    fps: 60,
};

#[test]
fn avatar_frame_fits() {
    // No clip touches the border of the picture at fill 0.68 and aspect 0.44; else the stage's
    // numbers move, not the figure (6.5). At its usual sizes none does, with everything on that
    // there is. The widest and tallest figure of the form reaches a little further in its run and
    // its jumps (measured with examples/fits.rs: 1.4 % of the height at the sides, 3.4 % above; with the
    // wardrobe's first hats, cut to the largest hair, 4.2 % (M1a, the limit was 1.05 then); with
    // hats that hug the head, the beanie's pom included, 3.3 % (second hats pass), so the
    // limit is 1.04 again; the picture ends softly there), and stays inside with the numbers of `ROOMY`.
    let rows = builtin::rows();
    for which in ["a", "b"] {
        let l = common::body(which);
        let half = Stage::default().aspect / 2.0;
        for (sizes, side, top) in [(&[][..], half, 1.0), (&LARGEST[..], half + 0.015, 1.04)] {
            let mut look = rows.usual();
            for (r, c) in [("body", which)].iter().chain(sizes) {
                look = rows.with(&look, r, c).expect("such a choice");
            }
            // three of the proof's clips are wider: wave 0.51, cheer 0.49, stretch 0.63
            let wide = ["wave", "cheer", "stretch"];
            let counts = |r: &Reach| {
                let n = r.clip.as_str();
                !builtin::POSES.contains(&n) && !(proof() && wide.contains(&n))
            };
            let mut list = reach(l, &look, &[Stage::default(), ROOMY], 8.0);
            list.iter_mut().for_each(|r| r.retain(counts));
            assert!(list[0].len() > 15);
            for r in &list[0] {
                assert!(
                    r.side.0 <= side && r.top.0 <= top,
                    "body {which}, {sizes:?}: {r:?}"
                );
            }
            for r in list[1].iter().filter(|_| !proof()) {
                assert!(
                    r.side.0 <= ROOMY.aspect / 2.0 - 0.002 && r.top.0 <= 0.99,
                    "body {which}, {sizes:?}: {r:?}"
                );
            }
        }
    }
}

#[test]
fn avatar_frame_fits_as_drawn() {
    // what is worked out is what is drawn
    let l = common::body("a");
    let c = l.clips.iter().find(|c| c.name == "wave").expect("a wave");
    let d = Dress::new(&l.model, None, builtin::rows());
    for k in [0.0, 0.3, 0.6, 0.8] {
        let mut p = Pose::rest(&l.model);
        sample(c, c.len * k, &mut p);
        let stage = Stage {
            aspect: 1.0,
            ..bare()
        };
        let want = Want {
            height: 400,
            stage,
            ..Want::default()
        };
        let s = still::draw_pose(l, &d, &p, &want, &stop()).expect("a picture");
        let b = ink(&s, 60).expect("a figure");
        let side = (200 - b.0).max(b.2 + 1 - 200) as f32 / 400.0;
        let top = 1.0 - b.1 as f32 / 400.0;
        let (x, y) = reach_one(l, &d, &p, &[stage], false)[0];
        assert!(
            (side - x).abs() < 0.006 && (top - y).abs() < 0.006,
            "at {k}: {side} {top}, worked out {x} {y}"
        );
    }
}

#[test]
fn avatar_frame_ends_softly() {
    // a figure with its arms out is wider than the picture: it is cut off without a line
    let l = common::body("a");
    let d = Dress::new(&l.model, None, builtin::rows());
    let p = Pose::rest(&l.model);
    let alpha = |view, stage: Stage, x: f32, y: f32| {
        let want = Want {
            height: 600,
            view,
            stage,
            ..Want::default()
        };
        let s = still::draw_pose(l, &d, &p, &want, &stop()).expect("a picture");
        let (x, y) = ((s.w - 1) as f32 * x, (s.h - 1) as f32 * y);
        let (x, w) = (x as usize, s.w as usize);
        // the strongest pixel of a row or a column that runs through the figure
        if y == 0.0 {
            (0..w).map(|x| s.px[x * 4 + 3]).max()
        } else {
            (0..s.h as usize).map(|y| s.px[(y * w + x) * 4 + 3]).max()
        }
    };
    let narrow = Stage {
        aspect: 0.3,
        ..bare()
    };
    for (x, least, most) in [(0.0, 0, 8), (0.015, 60, 200), (0.05, 255, 255)] {
        for x in [x, 1.0 - x] {
            let a = alpha(View::Body, narrow, x, 0.5).expect("a column");
            assert!((least..=most).contains(&a), "{a} at {x}");
        }
    }
    let high = Stage {
        fill: 0.9,
        ..bare()
    };
    assert!(alpha(View::Body, high, 0.0, 0.0).expect("a row") <= 2);
    assert!(alpha(View::Air, high, 0.0, 0.0).expect("a row") <= 2);
    // the shoulders of a head end at the border of its picture
    assert_eq!(alpha(View::Head, bare(), 0.0, 0.5), Some(255));
}

#[test]
fn avatar_frame_shadow_ends_before_the_border() {
    let l = common::body("a");
    let s = still::draw(
        l,
        &Dress::new(&l.model, None, builtin::rows()),
        &Want {
            height: 600,
            ..Want::default()
        },
        &stop(),
    )
    .expect("a picture");
    let at = |x: u32, y: u32| s.px[((y * s.w + x) * 4 + 3) as usize];
    assert!(
        (0..s.h).all(|y| at(0, y) <= 3 && at(s.w - 1, y) <= 3)
            && (0..s.w).all(|x| at(x, s.h - 1) <= 3 && at(x, 0) == 0)
    );
}

#[test]
fn avatar_frame_floor_fades_before_the_border() {
    let l = common::body("a");
    let draw = |stage| {
        still::draw(
            l,
            &Dress::new(&l.model, None, builtin::rows()),
            &Want {
                height: 600,
                stage,
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
    };
    let at = |s: &Still, x: u32, y: u32| s.px[((y * s.w + x) * 4 + 3) as usize];
    // a picture so narrow that the shadow under the body is wider than it
    let s = draw(Stage {
        aspect: 0.32,
        ..Stage::default()
    });
    assert!((0..s.h).all(|y| at(&s, 0, y) <= 3 && at(&s, s.w - 1, y) <= 3));
    let floor = (s.h as f32 * 0.79) as u32;
    assert!(
        (0..s.w / 4).any(|x| at(&s, x, floor) > 20),
        "there is a shadow beside the figure"
    );
    // a mirror image that is longer than the floor below the feet
    let s = draw(Stage {
        feet: 0.05,
        fill: 0.8,
        mirror: 1.0,
        mirror_length: 1.0,
        ..Stage::default()
    });
    assert!((0..s.w).all(|x| at(&s, x, s.h - 1) <= 3));
    assert!(
        (0..s.w).any(|x| at(&s, x, s.h - 12) > 60),
        "there is a mirror image just above it"
    );
}

#[test]
fn avatar_frame_views() {
    let l = common::body("a");
    let d = Dress::new(&l.model, None, builtin::rows());
    let draw = |view, turn| {
        still::draw(
            l,
            &d,
            &Want {
                view,
                turn,
                height: 300,
                stage: bare(),
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
    };
    assert_eq!(
        (draw(View::Head, 0.0).w, draw(View::Head, 0.0).h),
        (300, 300)
    );
    assert_eq!(
        draw(View::Back, 0.0).px,
        draw(View::Body, 180.0).px,
        "the back is the figure turned round"
    );
    assert_ne!(draw(View::Back, 0.0).px, draw(View::Body, 0.0).px);
    // the head fills its square: crown near the top, shoulders at the bottom
    let i = ink(&draw(View::Head, 0.0), 128).expect("a head");
    assert!((3..60).contains(&i.1) && i.3 == 299, "{i:?}");
    // in the middle, or nearly: a figure leans on one of its legs
    assert!((i.0 + i.2).abs_diff(299) < 24, "{i:?}");
}

#[test]
fn avatar_frame_alpha_is_straight() {
    // half covered pixels at the edge of the outline have the outline's colour, not a darker one
    let l = common::body("a");
    let s = still::draw(
        l,
        &Spec::nobody().dress(l),
        &Want {
            height: 400,
            stage: bare(),
            ..Want::default()
        },
        &stop(),
    )
    .expect("a picture");
    let tone = look::hex(look::OUTLINE).expect("a colour").map(enc8);
    let edge: Vec<&[u8; 4]> =
        s.px.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| (60..200).contains(&p[3]))
            .collect();
    assert!(edge.len() > 100);
    assert!(
        edge.iter()
            .all(|p| (0..3).all(|k| p[k].abs_diff(tone[k]) <= 1))
    );
}

// ---- proportions

/// gap between the legs on a picture of the standing figure, as a share of its height from the top
fn crotch_on_picture(l: &Loaded, d: &Dress) -> f32 {
    let mut p = Pose::rest(&l.model);
    let c = l
        .clips
        .iter()
        .position(|c| c.name == "model")
        .or(l.stand)
        .expect("a pose");
    sample(&l.clips[c], 0.0, &mut p);
    let s = still::draw_pose(
        l,
        d,
        &p,
        &Want {
            height: 1000,
            stage: bare(),
            ..Want::default()
        },
        &stop(),
    )
    .expect("a picture");
    let i = ink(&s, 128).expect("a figure");
    let mid = (i.0 + i.2) / 2;
    let solid = |x: u32, y: u32| s.px[((y * s.w + x) * 4 + 3) as usize] >= 128;
    // from the soles upwards: the last row in which the figure is open somewhere near its middle,
    // with legs on both sides
    let gap = |y: u32| {
        ((mid - s.w / 20)..(mid + s.w / 20)).any(|x| !solid(x, y))
            && (i.0..mid).any(|x| solid(x, y))
            && (mid..i.2).any(|x| solid(x, y))
    };
    let mut top = i.3;
    for y in (i.1..i.3).rev() {
        if gap(y) {
            top = y;
        } else if top < i.3 {
            break;
        }
    }
    (top - i.1) as f32 / (i.3 + 1 - i.1) as f32
}

#[test]
fn avatar_proportions() {
    // a grown-up: crotch at .63 and fingertips at .71 of the height from the top, head .27 to .30
    // (2.6)
    let rows = builtin::rows();
    for which in ["a", "b"] {
        let m = lco_avatar::import::read_builtin(builtin::file(which), &stop()).expect("a file");
        let mut look: Look = rows.usual();
        look.0.insert("body".into(), which.into());
        let d = Dress::new(&m, Some(&look), rows);
        let p = measure::proportions(&m, &d, "idle").expect("proportions");
        let crotch = crotch_on_picture(common::body(which), &d);
        println!(
            "body {which}: crotch {crotch:.3} on the picture, {:.3} by geometry, fingertips {:.3}, head {:.3}, width of the head {:.3}",
            p.crotch, p.fingertips, p.head, p.head_width
        );
        if proof() {
            // the proof's figure reads as a child of ten: its own numbers, until the grown-up one
            // is here (scripts/take-figure.py)
            assert!(
                (crotch - 0.665).abs() < 0.02
                    && (p.fingertips - 0.664).abs() < 0.02
                    && (p.head - 0.275).abs() < 0.02,
                "{which}: {crotch} {p:?}"
            );
            continue;
        }
        assert!((crotch - 0.63).abs() <= 0.02, "{which}: crotch at {crotch}");
        assert!((p.crotch - crotch).abs() < 0.03, "{which}: {p:?}");
        assert!(
            (p.fingertips - 0.71).abs() <= 0.02,
            "{which}: fingertips at {}",
            p.fingertips
        );
        assert!((0.27..=0.30).contains(&p.head), "{which}: head {}", p.head);
    }
}

/// Are the files still those of the proof (the first study of the figure)? Their SHA-256.
fn proof() -> bool {
    builtin::SUMS.contains(PROOF_A)
}
const PROOF_A: &str = "1e76df8c24410770d08aa076ba63369dd486dd585e692641813e2c40fd54829c";

// ---- looks

#[test]
fn avatar_look_every_choice_shows() {
    // every choice of every row changes the picture of the usual figure (in some view)
    let rows = builtin::rows();
    let usual = rows.usual();
    let draw = |look: &Look, view| {
        let spec = Spec::look(look.clone());
        let FileKey::Body(b) = spec.file else {
            panic!("a body")
        };
        let l = common::body(b);
        still::draw(
            l,
            &spec.dress(l),
            &Want {
                view,
                height: 200,
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
        .px
    };
    let base: Vec<Vec<u8>> = [View::Body, View::Head].map(|v| draw(&usual, v)).to_vec();
    for r in &rows.rows {
        // the colour of a hat, scarf or bag shows only on one that is worn: it starts from the
        // figure with the first of them on
        let item =
            r.id.strip_suffix("-color")
                .or(r.id.strip_suffix("-trim"))
                .and_then(|i| rows.row(i));
        let start = match item.filter(|i| i.choices[i.usual].set.parts.is_empty()) {
            Some(i) => rows.with(&usual, &i.id, &i.choices[1].id).expect("an item"),
            // a hoodie has no print of its own that "None" could take away
            None if r.is_print() => rows.with(&usual, "top", "tee").expect("a top"),
            None => usual.clone(),
        };
        let base: Vec<Vec<u8>> = if start == usual {
            base.clone()
        } else {
            [View::Body, View::Head].map(|v| draw(&start, v)).to_vec()
        };
        // a second colour shows on one garment of its kind only (the cap's is a button): any of the item's choices will do
        let starts: Vec<Look> = match item.filter(|_| r.is_trim() && start != usual) {
            Some(i) => (1..i.choices.len())
                .map(|k| rows.with(&usual, &i.id, &i.choices[k].id).expect("an item"))
                .collect(),
            None => vec![],
        };
        for c in r.choices.iter().filter(|c| usual.0[&r.id] != c.id) {
            // a second colour that is the one the figure has anyway (white beside the usual blue) changes nothing
            let has = |l: &Look| {
                let w = rows.worn(l);
                c.set.colors.iter().all(|(k, v)| w.colors.get(k) == Some(v))
            };
            if r.is_trim() && starts.is_empty() && has(&start) {
                continue;
            }
            if !starts.is_empty() {
                let shows = starts.iter().any(|s| {
                    let l = rows.with(s, &r.id, &c.id).expect("a choice");
                    [View::Body, View::Head]
                        .iter()
                        .any(|v| draw(&l, *v) != draw(s, *v))
                });
                assert!(shows, "{}={} changes nothing", r.id, c.id);
                continue;
            }
            let l = rows.with(&start, &r.id, &c.id).expect("a choice");
            assert!(
                [View::Body, View::Head]
                    .iter()
                    .zip(&base)
                    .any(|(v, b)| draw(&l, *v) != *b),
                "{}={} changes nothing",
                r.id,
                c.id
            );
        }
    }
    // a colour of one's own
    let l = rows.with(&usual, "top-color", "#00ff00").expect("a colour");
    assert_ne!(draw(&l, View::Body), base[0]);
}

/// A hat is one shape that hugs the head (its only mesh is `hat:<kind>/fit`), and every hair has
/// a part of its own for what lies under a hat, `hair:<name>/under`: a worn hat hides that part
/// and the rest of the hair stays; without a hat both are drawn, and they are the whole hair.
/// (The buzz cut is stubble on the scalp: nothing of it is in a hat's way, it has no such part.)
/// A pony tail and the top of a plait are a third part, `hair:<name>/out`: the cap has an opening
/// at the back and they come through it, so the cap draws that part; the beanie and the bucket
/// hat have no opening and hide it. No other hair has such a part.
/// The hair of the head behind a tail sways with the tail, so it is in that part too; a hat that
/// hides the tail brings the same hair at rest as a mesh of its own, `hat:<kind>/nape`, which
/// every hair but the tail hides.
/// The tricorn and the crown are worn like the beanie. The space helmet and the ninja's hood hold
/// the whole head: no hair is drawn with them. The party hat is a small cone that stands on the
/// hair: with it all of the hair is drawn.
#[test]
fn avatar_hat_hides_the_hair_under_it() {
    let rows = builtin::rows();
    let hairs = &rows
        .rows
        .iter()
        .find(|r| r.id == "hair")
        .expect("hair")
        .choices;
    for which in ["a", "b"] {
        let l = common::body(which);
        let shown = |hair: &str, hat: &str| -> Vec<String> {
            let mut look = rows.with(&rows.usual(), "body", which).expect("a body");
            look = rows.with(&look, "hair", hair).expect("a hair");
            look = rows.with(&look, "hat", hat).expect("a hat");
            let d = Dress::new(&l.model, Some(&look), rows);
            let parts = l.model.parts.iter().zip(&d.hidden);
            parts
                .filter(|(_, h)| !**h)
                .map(|(p, _)| p.name.clone())
                .collect()
        };
        let mut split = 0;
        for c in hairs.iter().filter(|c| !c.set.parts.is_empty()) {
            let (hair, under) = (c.set.parts[0].clone(), format!("{}/under", c.set.parts[0]));
            let out = format!("{hair}/out");
            let bare = shown(&c.id, "none");
            assert!(bare.contains(&hair), "body {which}: {hair} bare");
            let has = bare.contains(&under);
            assert!(
                has || c.id == "buzz",
                "body {which}: {hair} has no part under a hat"
            );
            split += has as usize;
            let comes_out = l.model.parts.iter().any(|p| p.name == out);
            assert_eq!(
                comes_out,
                c.id == "tail" || c.id == "braid",
                "body {which}: {out}"
            );
            assert_eq!(bare.contains(&out), comes_out, "body {which}: {out} bare");
            for hat in ["helmet", "ninja", "party"] {
                let on = shown(&c.id, hat);
                let of = |all: &[String]| -> Vec<String> {
                    let mut hair: Vec<_> = all
                        .iter()
                        .filter(|n| n.starts_with("hair:"))
                        .cloned()
                        .collect();
                    hair.sort();
                    hair
                };
                let want = if hat == "party" { of(&bare) } else { vec![] };
                assert_eq!(of(&on), want, "body {which}: {hair} with the {hat}");
                let mut hats: Vec<_> = on.iter().filter(|n| n.starts_with("hat:")).collect();
                hats.sort();
                hats.dedup();
                // (the ninja's mask over the nape is a part of its own: a thick collar hides it)
                let mut want = vec![format!("hat:{hat}/fit")];
                if hat == "ninja" {
                    want.insert(0, format!("hat:{hat}/collar"));
                }
                assert_eq!(
                    hats.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
                    want.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
                    "body {which}, {hair}"
                );
            }
            for hat in ["cap", "beanie", "bucket", "tricorn", "crown"] {
                let on = shown(&c.id, hat);
                assert!(on.contains(&hair), "body {which}: {hair} under the {hat}");
                assert!(
                    !on.contains(&under),
                    "body {which}: the {hat} shows {under}"
                );
                assert_eq!(
                    on.contains(&out),
                    comes_out && hat == "cap",
                    "body {which}: {out} with the {hat}"
                );
                let mut hats: Vec<_> = on.iter().filter(|n| n.starts_with("hat:")).collect();
                hats.sort();
                hats.dedup();
                let mut want = vec![format!("hat:{hat}/fit")];
                if c.id == "tail" && hat != "cap" {
                    want.push(format!("hat:{hat}/nape"));
                }
                assert_eq!(
                    hats.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
                    want.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
                    "body {which}, {hair}"
                );
            }
        }
        assert_eq!(split, 14, "body {which}");
    }
}

#[test]
fn avatar_look_parts_hide_what_lies_under_them() {
    let l = common::body("a");
    let rows = builtin::rows();
    let sets = l.model.sets.as_ref().expect("our own file");
    for r in &rows.rows {
        for c in r.choices.iter().filter(|c| !c.set.parts.is_empty()) {
            let look = rows.with(&rows.usual(), &r.id, &c.id).expect("a choice");
            let d = Dress::new(&l.model, Some(&look), rows);
            for on in &c.set.parts {
                assert!(
                    l.model
                        .parts
                        .iter()
                        .zip(&d.hidden)
                        .any(|(p, h)| !h && p.name.split('/').next() == Some(on)),
                    "{on} is not shown"
                );
                for hide in &sets.parts[on] {
                    assert!(
                        !l.model
                            .parts
                            .iter()
                            .zip(&d.hidden)
                            .any(|(p, h)| !h && p.name == *hide),
                        "{on} does not hide {hide}"
                    );
                }
            }
            // of every kind that is worn only one item is shown
            let kind = c.set.parts[0].split(':').next().expect("a kind");
            let others = l
                .model
                .parts
                .iter()
                .zip(&d.hidden)
                .filter(|(p, h)| {
                    !**h && p.name.starts_with(&format!("{kind}:"))
                        && !c
                            .set
                            .parts
                            .iter()
                            .any(|on| p.name.split('/').next() == Some(on))
                })
                .count();
            assert_eq!(others, 0, "{}={}: other {kind}s are shown too", r.id, c.id);
        }
    }
}

/// A small figure that speaks like our own files: parts that hide each other, slots, a face of
/// cells, two clips to stand in.
fn small() -> Loaded {
    let mut g = Glb::new();
    let skin = g.material(json!({ "name": "skin", "extras": { "slot": "skin", "kind": "skin" } }));
    let cloth = g.material(json!({ "name": "cloth", "extras": { "slot": "top" } }));
    let shoe = g.material(json!({ "name": "leather", "extras": { "slot": "shoe" } }));
    let mouth = g.shown_picture(&glb::png(8, 8), "image/png");
    g.j["materials"][mouth]["name"] = json!("face.mouth");
    g.j["materials"][mouth]["extras"] = json!({ "kind": "face" });
    g.j["materials"][mouth]["alphaMode"] = json!("BLEND");
    let eyes = g.material(json!({ "name": "face.eyes", "extras": { "kind": "face" } }));
    g.j["materials"][eyes]["alphaMode"] = json!("BLEND");
    let mut part = |name: &str, mat: usize, y: f32| {
        let m = g.cuboid([-0.2, y, -0.1], [0.2, y + 0.2, 0.1]);
        g.j["meshes"][m]["name"] = json!(name);
        g.j["meshes"][m]["primitives"][0]["material"] = json!(mat);
        g.node(json!({ "name": name, "mesh": m }))
    };
    part("skin:feet", skin, 0.0);
    part("skin:torso", skin, 0.8);
    part("shoes:boots", shoe, 0.0);
    part("shoes:boots/shaft", shoe, 0.2);
    part("bottom:jeans", cloth, 0.4);
    part("bottom:shorts", cloth, 0.4);
    part("top:tee", cloth, 0.8);
    part("top:coat", cloth, 0.8);
    let head = part("skin:head", skin, 1.5);
    part("skin:mouth", mouth, 1.5);
    part("skin:eyes", eyes, 1.5);
    for (n, stand) in [("idle", true), ("wave", false), ("hip", true)] {
        let turn = [0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.866];
        let k = g.clip(n, head, "rotation", &[0.0, 1.0], &turn);
        g.j["animations"][k]["extras"] = json!({ "stand": stand });
    }
    let on = |m: usize, x: f32| json!([{ "material": m, "offset": [x, 0.0], "scale": [1.0, 1.0] }]);
    let bind = |x: f32| on(mouth, x);
    g.extension(
        "VRMC_vrm",
        json!({ "expressions": {
            "preset": { "blink": { "isBinary": true, "textureTransformBinds": bind(0.5) } },
            "custom": {
                "smile": { "textureTransformBinds": bind(0.75) }, "half": { "textureTransformBinds": bind(0.25) },
                "open": { "textureTransformBinds": on(eyes, 0.375) },
            },
        } }),
    );
    g.extension(
        "LCO_avatar",
        json!({
            "body_height": 1.7,
            "default": "top:tee,bottom:shorts,shoes:boots",
            "parts": {
                "top:tee": { "hides": ["skin:torso"] }, "top:coat": { "hides": [], "not": ["wave", "sit", 3] },
                "bottom:jeans": { "hides": ["skin:feet", "shoes/shaft"] }, "bottom:shorts": { "not": ["cheer"] },
                "shoes:boots": { "hides": ["skin:feet"] },
            },
        }),
    );
    let ours = common::body("a");
    Loaded::user(FileKey::User("x".into(), 0), &g.bytes(), ours, &stop()).expect("a figure")
}

fn small_rows() -> Rows {
    Rows::parse(
        &json!({
            "faces": ["smile"], "stands": ["idle", "hip", "wave"], "slots": ["shoe", "top"],
            "rows": [
                { "id": "top", "label": "Top", "choices": [
                    { "id": "tee", "label": "T", "parts": ["top:tee"] }, { "id": "coat", "label": "C", "parts": ["top:coat"] } ] },
                { "id": "top-color", "label": "Top colour", "slot": "top", "choices": [
                    { "id": "red", "label": "R", "colors": { "top": "#ff0000" } }, { "id": "blue", "label": "B", "colors": { "top": "#0000ff" } } ] },
                { "id": "bottom", "label": "Bottom", "choices": [
                    { "id": "shorts", "label": "S", "parts": ["bottom:shorts"] }, { "id": "jeans", "label": "J", "parts": ["bottom:jeans"] } ] },
                { "id": "shoes", "label": "Shoes", "choices": [ { "id": "boots", "label": "B", "parts": ["shoes:boots"] } ] },
                { "id": "mouth", "label": "Mouth", "choices": [
                    { "id": "own", "label": "O" }, { "id": "wide", "label": "W", "uv": { "face.mouth": [0.25, 0.5] } } ] },
                { "id": "mark", "label": "Mark", "choices": [
                    { "id": "none", "label": "N" }, { "id": "low", "label": "L", "shift": { "face.mouth": [0.0, 0.125] } } ] },
                { "id": "nose", "label": "Nose", "choices": [
                    { "id": "own", "label": "O" }, { "id": "long", "label": "L", "bones": {
                        "skin:head": { "scale": [1.0, 2.0, 0.5], "move": [0.0, 0.05, -0.1] }, "nobody": { "scale": [2, 2, 2] } } } ] },
                { "id": "face", "label": "Face", "choices": [
                    { "id": "own", "label": "O" }, { "id": "wide", "label": "W", "bones": {
                        "skin:head": { "scale": [1.5, 2.0, 100.0], "move": [5.0] }, "skin:eyes": { "move": ["x", null, 0.125] } } } ] },
                { "id": "size", "label": "Size", "choices": [
                    { "id": "usual", "label": "U" }, { "id": "other", "label": "O", "tall": 1.25, "wide": 0.75, "head": 1.5 } ] },
            ],
        })
        .to_string(),
    )
    .expect("rows")
}

#[test]
fn avatar_look_what_is_covered_takes_no_clips_out() {
    // a skirt under a long coat: nothing of it is drawn, so it does not keep the figure standing
    let mut l = small();
    let rows = small_rows();
    let look = rows
        .with(&rows.usual(), "bottom", "shorts")
        .expect("shorts");
    assert_eq!(Dress::new(&l.model, Some(&look), &rows).not, ["cheer"]);
    let sets = l.model.sets.as_mut().expect("sets");
    let top = sets.parts.get_mut("top:tee").expect("a tee");
    top.push("bottom:shorts".into());
    let d = Dress::new(&l.model, Some(&look), &rows);
    let off = |n: &str| {
        let i = l.model.parts.iter().position(|p| p.name == n);
        d.hidden[i.expect(n)]
    };
    assert!(off("bottom:shorts") && !off("top:tee"));
    assert_eq!(d.not, Vec::<String>::new());
}

#[test]
fn avatar_look_takes_clips_out() {
    // what it wears decides what it can play: the file says which clips do not go with a part
    let (l, rows) = (small(), small_rows());
    let not = |set: &[(&str, &str)]| {
        let mut look = rows.usual();
        for (r, c) in set {
            look = rows.with(&look, r, c).expect("a choice");
        }
        Dress::new(&l.model, Some(&look), &rows).not.join(" ")
    };
    assert_eq!(not(&[]), "cheer");
    assert_eq!(not(&[("bottom", "jeans")]), "");
    assert_eq!(not(&[("bottom", "jeans"), ("top", "coat")]), "wave sit");
    // without a look: what the file wears by itself; a file that is worn as it is: nothing
    assert_eq!(Dress::new(&l.model, None, &rows).not, ["cheer"]);
    assert!(Dress::plain(&l.model).not.is_empty());
    // the planner gets to know it
    let l = common::body("a");
    let d = Dress {
        not: vec!["wave".into(), "nothing".into()],
        ..Dress::plain(&l.model)
    };
    let (clips, stand) = l.clips_of(&d);
    assert_eq!((clips.len(), stand), (l.info.len(), l.stand));
    let off = clips.iter().filter(|c| c.off).map(|c| c.name.as_str());
    assert_eq!(off.collect::<Vec<_>>(), ["wave"]);
}

#[test]
fn avatar_look_becomes_a_dress() {
    let (l, rows) = (small(), small_rows());
    let m = &l.model;
    let look = |set: &[(&str, &str)]| {
        let mut l = rows.usual();
        for (r, c) in set {
            l = rows.with(&l, r, c).expect("a choice");
        }
        l
    };
    let dress = |set: &[(&str, &str)]| Dress::new(m, Some(&look(set)), &rows);
    let shown = |d: &Dress| -> Vec<String> {
        let p = m.parts.iter().zip(&d.hidden).filter(|(_, h)| !**h);
        p.map(|(p, _)| p.name.clone()).collect()
    };
    assert_eq!(
        shown(&dress(&[])),
        [
            "shoes:boots",
            "shoes:boots/shaft",
            "bottom:shorts",
            "top:tee",
            "skin:head",
            "skin:mouth",
            "skin:eyes"
        ]
    );
    // trousers hide the shaft of whatever shoes are worn
    assert_eq!(
        shown(&dress(&[("bottom", "jeans"), ("top", "coat")])),
        [
            "skin:torso",
            "shoes:boots",
            "bottom:jeans",
            "top:coat",
            "skin:head",
            "skin:mouth",
            "skin:eyes"
        ]
    );
    // without a look: what the file says
    assert_eq!(shown(&Dress::new(m, None, &rows)), shown(&dress(&[])));
    // sizes
    let d = dress(&[("size", "other")]);
    assert_eq!((d.size, d.head), (Vec3::new(0.75, 1.25, 0.75), 1.5));
    assert_eq!((dress(&[]).size, dress(&[]).head), (Vec3::ONE, 1.0));
    // bones: those that are there, each number within its limits, two rows that mean the same one
    let node = |n: &str| m.nodes.iter().position(|x| x.name == n).expect("a node");
    let (head, eyes) = (node("skin:head"), node("skin:eyes"));
    let long = (head, Vec3::new(1.0, 2.0, 0.5), Vec3::new(0.0, 0.05, -0.1));
    assert_eq!(dress(&[("nose", "long")]).bones, [long]);
    let wide = (head, Vec3::new(1.5, 2.0, 4.0), Vec3::new(0.2, 0.0, 0.0));
    let far = (eyes, Vec3::ONE, Vec3::new(0.0, 0.0, 0.125));
    assert_eq!(dress(&[("face", "wide")]).bones, [wide, far]);
    let d = dress(&[("nose", "long"), ("face", "wide")]);
    let both = (head, Vec3::new(1.5, 4.0, 2.0), Vec3::new(0.2, 0.05, -0.1));
    assert_eq!(d.bones, [both, far]);
    assert!(dress(&[]).bones.is_empty());
    // whatever the pose is, it comes on top of it; and it is seen in a still and in what moves
    let mut p = Pose::rest(m);
    p.s[head] = Vec3::splat(2.0);
    p.t[head] = Vec3::new(1.0, 1.0, 1.0);
    d.shape(&mut p);
    assert_eq!(p.s[head], Vec3::new(3.0, 8.0, 4.0));
    assert_eq!(p.t[head], Vec3::new(1.2, 1.05, 0.9));
    assert_eq!(p.s[node("skin:feet")], Vec3::ONE);
    let at = |d: &Dress| {
        let mut live = Live::new(&l, d);
        live.play(&l, d, View::Body, &still_play());
        live.rig.world[head].w_axis.truncate()
    };
    let off = at(&d) - at(&dress(&[]));
    assert!((off - Vec3::new(0.2, 0.05, -0.1)).length() < 1e-4, "{off}");
    let px = |d: &Dress| {
        let want = Want {
            height: 120,
            stage: bare(),
            ..Want::default()
        };
        still::draw(&l, d, &want, &stop()).expect("a picture").px
    };
    assert!(px(&d) != px(&dress(&[])));
    // colours: by the slot, linear, and one of one's own
    let mat = |n: &str| m.mats.iter().position(|x| x.name == n).expect("a material");
    let colour = |d: &Dress, n: &str| d.colors[mat(n)];
    assert_eq!(colour(&dress(&[]), "cloth"), Some([1.0, 0.0, 0.0]));
    assert_eq!(
        colour(&dress(&[("top-color", "blue")]), "cloth"),
        Some([0.0, 0.0, 1.0])
    );
    assert_eq!(
        colour(&dress(&[("top-color", "#00ff00")]), "cloth"),
        Some([0.0, 1.0, 0.0])
    );
    assert_eq!(colour(&dress(&[]), "skin"), None);
    let mut own = look(&[]);
    own.0.insert("slot:shoe".into(), "#00ff00".into());
    let d = Dress::new(m, Some(&own), &rows);
    assert_eq!(colour(&d, "leather"), Some([0.0, 1.0, 0.0]));
    // the face's place in its picture: the file's, the choice's, a face's; and what is added to it
    let at = |d: &Dress, face: &[(&str, f32)]| {
        let f = face::face(m, face);
        let u = look::material(m, mat("face.mouth"), &f, d, None);
        [u[4], u[5]]
    };
    assert_eq!(at(&dress(&[]), &[]), [0.0, 0.0]);
    let wide = dress(&[("mouth", "wide")]);
    assert_eq!(at(&wide, &[]), [0.25, 0.5]);
    assert_eq!(at(&wide, &[("smile", 1.0)]), [0.75, 0.0]);
    let both = dress(&[("mouth", "wide"), ("mark", "low")]);
    assert_eq!(at(&both, &[]), [0.25, 0.625]);
    assert_eq!(at(&both, &[("smile", 1.0)]), [0.75, 0.125]);
    // the last face wins; one that is on or off is never half on; what is no number is nothing
    let d = dress(&[]);
    assert_eq!(at(&d, &[("smile", 1.0), ("blink", 0.6)]), [0.5, 0.0]);
    assert_eq!(at(&d, &[("smile", 1.0), ("blink", 0.4)]), [0.75, 0.0]);
    assert_eq!(at(&d, &[("half", 0.5)]), [0.125, 0.0]);
    assert_eq!(at(&d, &[("smile", 7.0)]), [0.75, 0.0]);
    assert_eq!(at(&d, &[("smile", f32::NAN)]), [0.0, 0.0]);
    assert_eq!(at(&d, &[("nothing", 1.0)]), [0.0, 0.0]);
}

#[test]
fn avatar_look_says_how_it_stands() {
    let (l, rows) = (small(), small_rows());
    let name = |look: &Look| {
        let d = Dress::new(&l.model, Some(look), &rows);
        l.info[l.stand_of(&d).expect("a clip")].name.clone()
    };
    let with = |k: &str, v: &str| {
        let mut l = rows.usual();
        l.0.insert(k.into(), v.into());
        l
    };
    assert_eq!(name(&rows.usual()), "idle");
    assert_eq!(name(&with(STAND, "hip")), "hip");
    assert_eq!(
        name(&with(STAND, "wave")),
        "idle",
        "nobody stands in a clip that is a move"
    );
    assert_eq!(name(&with(STAND, "nothing")), "idle");
    assert_eq!(
        l.info.iter().map(|c| c.says.stand).collect::<Vec<_>>(),
        [true, false, true]
    );
    // the usual face stays while it blinks, and gives way to one that is asked for
    let d = Dress::new(&l.model, Some(&rows.usual()), &rows);
    assert_eq!(d.face.as_deref(), Some("smile"));
    let mut live = Live::new(&l, &d);
    let mut worn = |face: &'static [&'static str], blink: f32| {
        let play = Play {
            layers: vec![],
            breath: 0.0,
            look: (0.0, 0.0),
            blink,
            face,
            turn: 0.0,
            own: 1.0,
            floor: 1.0,
            rest: 0.0,
            time: 0.0,
            eyes: (0.0, 0.0),
            held: None,
        };
        let c = live.play(&l, &d, View::Body, &play);
        let mut off: Vec<f32> = live.face.uv.values().map(|x| x.0.x).collect();
        off.sort_by(f32::total_cmp);
        (c, off)
    };
    assert_eq!(worn(&[], 0.0), (Changed::Face, vec![0.75]));
    assert_eq!(worn(&[], 0.0), (Changed::Pose, vec![0.75]));
    assert_eq!(worn(&[], 1.0), (Changed::Face, vec![0.5]), "the eyes shut");
    assert_eq!(worn(&["half"], 1.0), (Changed::Face, vec![0.25]));
    assert_eq!(
        worn(&["open"], 0.0),
        (Changed::Face, vec![0.375]),
        "nothing of the usual one is left"
    );
    assert_eq!(worn(&["nothing"], 0.0), (Changed::Face, vec![0.75]));
    // a still has it too
    let draw = |d: &Dress| {
        still::draw(
            &l,
            d,
            &Want {
                height: 100,
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
        .px
    };
    let hip = Dress::new(&l.model, Some(&with(STAND, "hip")), &rows);
    assert_eq!(hip.stand.as_deref(), Some("hip"));
    assert!(draw(&d) == draw(&hip), "the same first picture here");
}

/// What a file says of its clips, one by one; what is of another kind says nothing.
#[test]
fn avatar_clips_say_how_they_are_played() {
    let read = |extras: serde_json::Value| {
        let mut g = Glb::one_box();
        let turn = [0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.866];
        let k = g.clip("x", 0, "rotation", &[0.0, 1.0], &turn);
        g.j["animations"][k]["extras"] = extras;
        let mut m = glb::read(&g.bytes()).expect("a figure");
        let c = m.clips.remove(0);
        (c.says, c.acts)
    };
    let says = |extras: serde_json::Value| read(extras).0;
    let none = Says::default;
    assert_eq!(read(json!(null)), (none(), vec![]));
    assert_eq!(says(json!({ "stand": true, "loop": true })), {
        let (stand, loops) = (true, true);
        Says {
            stand,
            loops,
            ..none()
        }
    });
    assert_eq!(says(json!({ "free": false, "set": "m" })), {
        let (asked, feet) = (true, "m".to_string());
        Says {
            asked,
            feet,
            ..none()
        }
    });
    assert_eq!(says(json!({ "free": true, "floor": true })), none());
    assert_eq!(
        says(json!({ "floor": false })),
        Says {
            hangs: true,
            ..none()
        }
    );
    // where it goes: to where it looks, or by its own way
    let goes = |e: serde_json::Value| {
        let s = says(e);
        (s.goes, s.fast)
    };
    assert_eq!(goes(json!({ "speed": 1.16 })), (Some(0), false));
    assert_eq!(goes(json!({ "speed": 3.1 })), (Some(0), true));
    assert_eq!(goes(json!({ "speed": 1.16, "turn": 90 })), (Some(1), false));
    assert_eq!(
        goes(json!({ "speed": 1.16, "turn": -90 })),
        (Some(-1), false)
    );
    assert_eq!(
        goes(json!({ "way": [[0.0, 0.775], [0.5, 0.0]] })),
        (Some(-1), true)
    );
    assert_eq!(
        goes(json!({ "way": [[0.0, -0.7], [0.2, -0.3], [0.5, 0.0]] })),
        (Some(1), true)
    );
    assert_eq!(
        goes(json!({ "way": [[0.0, 0.0], [0.4, 0.44]] })),
        (Some(1), true)
    );
    assert_eq!(
        goes(json!({ "way": [[0.0, 0.0], [0.4, -0.44]] })),
        (Some(-1), true)
    );
    assert_eq!(goes(json!({ "turn": 90 })), (None, false));
    // what it leads into and what it comes out of
    let link = |clip: &str, at: f32, turn: f32| {
        let clip = clip.to_string();
        Some(Link { clip, at, turn })
    };
    let s = says(json!({ "way": [[0, 0], [1, 1]], "then": "run", "at": 0.0667, "turn": 90 }));
    assert_eq!((s.then, s.needs), (link("run", 0.0667, 90.0), None));
    let s = says(json!({ "way": [[0, 1], [1, 0]], "needs": "run", "at": 0.25 }));
    assert_eq!((s.then, s.needs), (None, link("run", 0.25, -90.0)));
    let s = says(json!({ "needs": "sit" }));
    assert_eq!(s.needs, link("sit", 0.0, 0.0));
    // names are short and clean, as the clips' own are
    let s = says(json!({ "set": "m\u{202e}\n".repeat(300), "then": "n".repeat(500) }));
    assert_eq!(s.feet.chars().count(), 63, "its last blank is cut off");
    assert!(s.feet.starts_with("m m m") && !s.feet.contains('\u{202e}'));
    assert_eq!(s.then, link(&"n".repeat(64), 0.0, 0.0));
    // faces
    let acts = |e: serde_json::Value| read(json!({ "faces": e })).1;
    let act = |from: f32, to: f32, face: &str| Act {
        from,
        to,
        face: face.to_string(),
    };
    assert_eq!(
        acts(json!([[0.25, "blink", 0.5], [1, "grin", 2]])),
        [act(0.25, 0.75, "blink"), act(1.0, 3.0, "grin")]
    );
    let many: Vec<_> = (0..200).map(|i| json!([i, "a", 1])).collect();
    assert_eq!(acts(json!(many)).len(), 64);
    let long = acts(json!([[0, "n".repeat(500), 1]]));
    assert_eq!(long[0].face.len(), 64);
    // things of other kinds, and numbers that are none
    for e in [
        json!([]),
        json!("stand"),
        json!({ "stand": "yes", "loop": 1, "free": 0, "set": 5, "floor": null }),
        json!({ "speed": "fast", "way": "x", "then": 7, "needs": [], "turn": {}, "at": true }),
        json!({ "way": [], "faces": {} }),
        json!({ "way": [[0.0, 1.0]] }),
        json!({ "way": [[0.0, 1.0], [0.5]] }),
        json!({ "way": [[0.0], "x", 5] }),
        json!({ "speed": 1e300, "turn": 1e300, "at": -1e300 }),
        json!({ "way": [[0.0, 1e300], [1.0, -1e300]] }),
        json!({ "faces": [1, [], ["a", "b"], [0.1, 5, 1], [0.1, "x", "y"], [1e300, "x", 1], [0, "x"]] }),
        json!({ "stand": true, "more": "x".repeat(5000) }),
    ] {
        let what = e.to_string().chars().take(80).collect::<String>();
        let (s, a) = read(e);
        assert_eq!((s.goes, &s.then, &s.needs), (None, &None, &None), "{what}");
        assert_eq!((s, a.len()), (none(), 0), "{what}");
    }
    let s = says(json!({ "then": "x", "at": 1e30, "turn": 1e30 }));
    assert_eq!(s.then, link("x", 600.0, 360.0));
}

/// a figure that does nothing
fn still_play() -> Play {
    Play {
        layers: vec![],
        breath: 0.0,
        look: (0.0, 0.0),
        blink: 0.0,
        face: &[],
        turn: 0.0,
        own: 1.0,
        floor: 1.0,
        rest: 0.0,
        time: 0.0,
        eyes: (0.0, 0.0),
        held: None,
    }
}

/// Somebody whose face does something in the course of a clip.
#[test]
fn avatar_clips_have_faces() {
    let mut g = Glb::one_box();
    let mouth = g.material(json!({ "name": "face.mouth" }));
    let eyes = g.material(json!({ "name": "face.eyes" }));
    let turn = [0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.866];
    for (n, extras) in [
        ("idle", json!({ "stand": true })),
        (
            "wave",
            json!({ "faces": [[0.2, "grin", 0.3], [0.4, "lookLeft", 0.3], [0.8, "nothing", 0.1]] }),
        ),
        ("nod", json!({ "faces": [[0.2, "wide", 0.3]] })),
    ] {
        let k = g.clip(n, 0, "rotation", &[0.0, 1.0], &turn);
        g.j["animations"][k]["extras"] = extras;
    }
    let on = |m: usize, x: f32| {
        json!({ "isBinary": true, "textureTransformBinds": [
            { "material": m, "offset": [x, 0.0], "scale": [1.0, 1.0] }] })
    };
    g.extension(
        "VRMC_vrm",
        json!({ "expressions": {
            "preset": { "happy": on(mouth, 0.125), "blink": on(eyes, 0.5), "lookLeft": on(eyes, 0.625) },
            "custom": { "open": on(mouth, 0.375), "wide": on(mouth, 0.875), "calm": on(mouth, 0.75) },
        } }),
    );
    let key = FileKey::User("x".into(), 0);
    let l = Loaded::user(key, &g.bytes(), common::body("a"), &stop()).expect("a figure");
    let d = Dress {
        face: Some("calm".into()),
        ..Dress::plain(&l.model)
    };
    let clip = |n: &str| l.clips.iter().position(|c| c.name == n).expect("a clip");
    let layer = |n: &str, at: f32, weight: f32| lco_avatar::plan::Layer {
        clip: clip(n),
        at,
        weight,
    };
    let play = |layers: Vec<lco_avatar::plan::Layer>| Play {
        layers,
        ..still_play()
    };
    // (mouth, eyes), 0 = as the file has it
    let worn = |live: &mut Live, p: &Play| {
        let c = live.play(&l, &d, View::Body, p);
        let at = |m: usize| live.face.uv.get(&m).map_or(0.0, |x| x.0.x);
        (c, at(mouth), at(eyes))
    };
    let mut live = Live::new(&l, &d);
    let at = |x: f32| play(vec![layer("wave", x, 1.0)]);
    use Changed::{Face as F, Pose as P};
    for (x, want) in [
        (0.0, (F, 0.75, 0.0)),
        (0.1, (P, 0.75, 0.0)),
        // the file has no grin, but what comes nearest to it
        (0.2, (F, 0.125, 0.0)),
        (0.3, (P, 0.125, 0.0)),
        (0.45, (F, 0.125, 0.625)),
        (0.5, (F, 0.75, 0.625)),
        (0.65, (P, 0.75, 0.625)),
        (0.72, (F, 0.75, 0.0)),
        // a face that this file does not have at all
        (0.85, (F, 0.75, 0.0)),
        (0.95, (F, 0.75, 0.0)),
    ] {
        assert_eq!(worn(&mut live, &at(x)), want, "{x}");
    }
    // a blink shuts the eyes, wherever they look
    let blink = Play {
        blink: 1.0,
        ..at(0.45)
    };
    assert_eq!(worn(&mut live, &blink), (F, 0.125, 0.5));
    // one that somebody asks for goes before all of it
    let asked = Play {
        face: &["open"],
        ..at(0.45)
    };
    assert_eq!(worn(&mut live, &asked), (F, 0.375, 0.0));
    let later = Play {
        face: &["open"],
        ..at(0.72)
    };
    assert_eq!(worn(&mut live, &later), (P, 0.375, 0.0), "nothing new");
    let unknown = Play {
        face: &["none"],
        ..at(0.45)
    };
    assert_eq!(worn(&mut live, &unknown), (F, 0.125, 0.625));
    // the clip that comes in has the face, the one that goes has not
    let both = play(vec![layer("wave", 0.45, 1.0), layer("nod", 0.3, 0.1)]);
    assert_eq!(worn(&mut live, &both), (F, 0.875, 0.0));
    let back = play(vec![layer("nod", 0.3, 1.0), layer("idle", 0.3, 0.1)]);
    assert_eq!(worn(&mut live, &back), (F, 0.75, 0.0));
    // two clips that do the same thing at the same place of their lists are two
    assert_eq!(worn(&mut live, &at(0.3)), (F, 0.125, 0.0));
    let nod = play(vec![layer("nod", 0.3, 1.0)]);
    assert_eq!(worn(&mut live, &nod), (F, 0.875, 0.0));
    // a figure at rest has its usual face, and so has one without any layer, or with a wrong one
    let rest = Play {
        rest: 0.6,
        ..at(0.45)
    };
    assert_eq!(worn(&mut live, &rest), (F, 0.75, 0.0));
    let rest = Play {
        rest: 0.4,
        ..at(0.45)
    };
    assert_eq!(worn(&mut live, &rest), (F, 0.125, 0.625));
    assert_eq!(worn(&mut live, &play(vec![])), (F, 0.75, 0.0));
    let wrong = lco_avatar::plan::Layer {
        clip: 99,
        at: 0.3,
        weight: 1.0,
    };
    assert_eq!(worn(&mut live, &play(vec![wrong])), (P, 0.75, 0.0));
    // the outline has no face
    let flat = Dress {
        outline: true,
        ..d.clone()
    };
    let mut live = Live::new(&l, &flat);
    live.play(&l, &flat, View::Body, &at(0.45));
    assert!(live.face.uv.is_empty());
}

#[test]
fn avatar_frame_in_the_air() {
    let l = common::body("a");
    let d = Dress::new(&l.model, None, builtin::rows());
    let draw = |view: &str, stage| {
        let want = Want {
            view: View::parse(view),
            height: 300,
            stage,
            ..Want::default()
        };
        still::draw(l, &d, &want, &stop()).expect("a picture").px
    };
    let stage = Stage::default();
    assert!(stage.mirror > 0.0 && stage.shadow > 0.0);
    // the same figure in the same place, without a shadow and without a mirror image
    assert!(draw("air", stage) == draw("body", bare()));
    assert!(draw("air", stage) != draw("body", stage));
    assert_eq!(View::Air.name(), "air");
    assert_eq!(stage.size(View::Air, 700), stage.size(View::Body, 700));
    // arms held out in the air are not cut off: a square picture of the same scale
    assert_eq!(View::Wide.name(), "wide");
    assert_eq!(View::parse("wide"), View::Wide);
    assert_eq!(stage.size(View::Wide, 700), (700, 700));
    // a floor that goes goes by and by, and only the floor
    assert_eq!(stage.floor(1.0), stage);
    let half = stage.floor(0.5);
    assert_eq!(
        (half.mirror, half.shadow),
        (stage.mirror / 2.0, stage.shadow / 2.0)
    );
    assert!(draw("body", stage.floor(0.0)) == draw("air", stage));
    // the same for what moves
    let mut live = Live::new(l, &d);
    let floor = |live: &mut Live, view, floor: f32| {
        let play = Play {
            floor,
            ..still_play()
        };
        live.play(l, &d, view, &play);
        let s = live.shot(l, &d, view, &stage, &play, (132, 300));
        (s.mirror, s.blobs[5][2])
    };
    let all = floor(&mut live, View::Body, 1.0);
    assert!(all.0 == stage.mirror && all.1 > 0.1);
    let some = floor(&mut live, View::Body, 0.25);
    assert!(some.0 == all.0 / 4.0 && (some.1 - all.1 / 4.0).abs() < 1e-6);
    assert_eq!(floor(&mut live, View::Body, 0.0), (0.0, 0.0));
    assert_eq!(floor(&mut live, View::Air, 1.0), (0.0, 0.0));
    let dark = |s: Stage| {
        let px = draw("body", s);
        px.as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3] as u64)
            .sum::<u64>()
    };
    assert!(dark(stage) > dark(half) && dark(half) > dark(stage.floor(0.0)));
}

#[test]
fn avatar_presets_stand_in_a_moment_of_their_own() {
    // a still is the moment of the standing clip that the figure names, and what moves begins there
    let l = common::body("a");
    let spec = |phase: u16| Spec {
        phase,
        turn: 20,
        ..Spec::look(builtin::rows().usual())
    };
    let c = &l.clips[l.stand.expect("it stands")];
    let want = Want {
        height: 200,
        ..Want::default()
    };
    let mut seen = vec![];
    for (phase, at) in [(0, 0.0), (170, 1.7), (310, 3.1), (6000, 60.0 % c.len)] {
        let d = spec(phase).dress(l);
        let px = still::draw(l, &d, &want, &stop()).expect("a picture").px;
        let mut p = Pose::rest(&l.model);
        sample(c, at, &mut p);
        let pose = still::draw_pose(l, &d, &p, &want, &stop()).expect("a picture");
        assert!(px == pose.px, "{phase}");
        // the first picture of one that moves: whatever the plan has, the pose is the still's
        let mut live = Live::new(l, &d);
        let play = Play {
            layers: vec![Layer {
                clip: l.stand.expect("it stands"),
                at: 2.345,
                weight: 1.0,
            }],
            rest: 1.0,
            time: 77.7,
            eyes: (0.0, 0.0),
            held: None,
            ..still_play()
        };
        live.play(l, &d, View::Body, &play);
        let mut rig = Rig::new(&l.model);
        d.shape(&mut p);
        // hair and skirt hang by themselves for a second at the start, in a still as in a figure that moves
        let head = (rig.head_node(), d.head);
        lco_avatar::spring::Springs::new(&l.model, &d.springs)
            .apply(&l.model, &mut p, d.turn, head, 0.0);
        rig.palette(&l.model, &p, d.root(&l.model, 0.0), d.head);
        let far = |a: &[f32; 12], b: &[f32; 12]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-4);
        let off = live.rig.pal.iter().zip(&rig.pal).filter(|(a, b)| far(a, b));
        assert_eq!(off.count(), 0, "{phase}");
        seen.push(px);
    }
    assert!((0..seen.len()).all(|i| (0..i).all(|j| seen[i] != seen[j])));
    // the ten of a set do not stand in one moment, hand-made ones or made ones, and their stills say so
    let sets = [0, 1, 2, 3].map(|n| presets::set(builtin::rows(), n));
    for set in &sets {
        let mut v: Vec<u16> = set.iter().map(|p| p.phase).collect();
        v.sort();
        v.dedup();
        assert!(v.len() > 7, "{v:?}");
        let p = &set[1];
        assert_eq!(p.clone().spec().phase, p.phase);
    }
    assert!(presets::set(builtin::rows(), 3) == sets[3]);
}

#[test]
fn avatar_presets_stand_turned() {
    let l = common::body("a");
    let spec = |turn: i16| Spec {
        turn,
        ..Spec::look(builtin::rows().usual())
    };
    let draw = |spec: &Spec, turn: f32, view| {
        let want = Want {
            view,
            height: 200,
            turn,
            ..Want::default()
        };
        still::draw(l, &spec.dress(l), &want, &stop())
            .expect("a picture")
            .px
    };
    // a figure that stands turned is one that is turned, in every view; the theme's turn is added
    for view in [View::Body, View::Back, View::Head] {
        let turned = draw(&spec(30), 0.0, view);
        assert!(turned == draw(&spec(0), 30.0, view));
        assert!(turned != draw(&spec(0), 0.0, view));
        assert!(draw(&spec(30), -30.0, view) == draw(&spec(0), 0.0, view));
    }
    // while it moves there can be less of it
    let d = spec(40).dress(l);
    let mut live = Live::new(l, &d);
    let mut nose = |own: f32, turn: f32| {
        let play = Play {
            own,
            turn,
            ..still_play()
        };
        live.play(l, &d, View::Body, &play);
        let h = live.rig.at(&l.model, "leftUpperArm").expect("an arm");
        let r = live.rig.at(&l.model, "rightUpperArm").expect("an arm");
        (r.z - h.z).atan2(h.x - r.x).to_degrees()
    };
    for (own, turn, want) in [
        (1.0, 0.0, 40.0),
        (0.5, 0.0, 20.0),
        (0.0, 0.0, 0.0),
        (0.0, -90.0, -90.0),
        (1.0, 20.0, 60.0),
    ] {
        let at = nose(own, turn);
        assert!((at - want).abs() < 1.0, "{own} {turn}: {at}");
    }
}

#[test]
fn avatar_presets_are_as_they_were_made() {
    // colours that no row has, the face and the way it stands: what the file of the ready-made
    // figures says is what is drawn. It names a choice for every row of the form
    let path = format!("{}/assets/presets.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).expect("the file");
    let file: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let file = file["presets"].as_array().expect("a list");
    assert_eq!(file.len(), builtin::presets().len());
    for (f, p) in file.iter().zip(builtin::presets()) {
        for r in &builtin::rows().rows {
            let says = f["look"][&r.id].as_str();
            let there = |c: &str| r.at(c).is_some() || !r.slot.is_empty() && c.starts_with('#');
            // the first ten were made before hats, scarves, bags, things in the hand and costumes, and a
            // later one may leave a colour out: a row of these that is not named has its usual choice
            let later = ["hat", "scarf", "bag", "prop", "shoe"]
                .iter()
                .any(|i| r.id == *i || r.id.strip_prefix(i) == Some("-color"))
                || r.is_trim()
                || r.is_pattern()
                || r.is_print()
                || r.is_outfit();
            // and a look in a costume does not say what would be under it
            let under = builtin::rows().covered(&p.look).contains(&r.id.as_str());
            if (later || under) && says.is_none() {
                assert_eq!(
                    p.look.0.get(&r.id),
                    Some(&r.choices[r.usual].id),
                    "{}",
                    p.id
                );
                continue;
            }
            assert!(says.is_some_and(there), "{}: {}", p.id, r.id);
            assert_eq!(says, p.look.0.get(&r.id).map(String::as_str), "{}", p.id);
        }
    }
    for (n, p) in builtin::presets().iter().enumerate() {
        let spec = Spec::look(p.look.clone());
        let FileKey::Body(b) = spec.file else {
            panic!("a body")
        };
        let l = common::body(b);
        let d = spec.dress(l);
        let mut seen = 0;
        for (k, v) in &p.look.0 {
            let Some(slot) = k.strip_prefix(SLOT) else {
                continue;
            };
            for (mt, c) in l
                .model
                .mats
                .iter()
                .zip(&d.colors)
                .filter(|x| x.0.slot == slot)
            {
                assert_eq!(*c, look::hex(v), "{}: {}", p.id, mt.name);
                seen += 1;
            }
        }
        // the first fourteen have nearly every colour of their own; the later ones wear the form's, and only their eyes,
        // which have no row, are free
        if n < 14 {
            assert!(seen > 10, "{}: {seen}", p.id);
        } else {
            let own: Vec<_> = p
                .look
                .0
                .keys()
                .filter_map(|k| k.strip_prefix(SLOT))
                .collect();
            assert_eq!(own, ["eyes"], "{}", p.id);
            assert!(seen > 0, "{}", p.id);
        }
        let face = d.face.clone().expect("a face of its own");
        assert!(l.model.exprs.contains_key(&face), "{}: {face}", p.id);
        let stand = &l.clips[l.stand_of(&d).expect("it stands")];
        assert_eq!(Some(&stand.name), p.look.0.get(STAND), "{}", p.id);
        assert!(stand.says.stand);
        // it can be seen: the face on the head, the pose on the whole figure
        let want = |view| Want {
            view,
            height: 120,
            stage: bare(),
            ..Want::default()
        };
        let draw = |d: &Dress, view| {
            still::draw(l, d, &want(view), &stop())
                .expect("a picture")
                .px
        };
        let calm = Dress {
            face: None,
            ..d.clone()
        };
        // (the face that smiles is the one the file has without any)
        assert!(
            (draw(&d, View::Head) != draw(&calm, View::Head)) == (face != "smile"),
            "{}: {face}",
            p.id
        );
        let usual = Dress {
            stand: None,
            ..d.clone()
        };
        // (who holds something stands on the feet its hand asks for: for the mug the usual clip is "idle-m" as well)
        let usual_stand = &l.clips[l.stand_of(&usual).expect("it stands")].name;
        assert!(
            d.hold.is_some() || usual_stand == "idle",
            "{}: {usual_stand}",
            p.id
        );
        assert!(
            (draw(&d, View::Body) != draw(&usual, View::Body)) == (stand.name != *usual_stand),
            "{}: {}",
            p.id,
            stand.name
        );
    }
}

/// Whatever a ready-made figure wears is there to be seen: no top under a costume, no hat under a hood, no bag under a
/// poncho, no colour or print for a thing that is not worn.
#[test]
fn avatar_presets_wear_nothing_that_is_hidden() {
    let rows = builtin::rows();
    let path = format!("{}/assets/presets.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).expect("the file");
    let file: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let file = file["presets"].as_array().expect("a list");
    for (n, (f, p)) in file.iter().zip(builtin::presets()).enumerate() {
        let who = format!("{} {}", p.id, p.label);
        // the costume's own rows are never covered; what it covers is not named. (The first fourteen name all rows there
        // were when they were made, so only the later ones are asked for a colour without its thing.)
        for id in rows.covered(&p.look) {
            assert!(f["look"][id].is_null(), "{who}: {id} is under the costume");
        }
        if n >= 14 {
            for id in rows.quiet(&p.look) {
                assert!(f["look"][id].is_null(), "{who}: {id} changes nothing");
            }
            // (`quiet` does not speak of the colours of a thing that is not there)
            for thing in ["hat", "scarf", "bag", "prop", "outfit"] {
                let has = |id: &str| f["look"][id].as_str().is_some_and(|c| c != "none");
                for (id, _) in f["look"].as_object().expect("a look") {
                    let of = id.strip_prefix(thing).is_some_and(|r| r.starts_with('-'));
                    assert!(!of || has(thing), "{who}: {id} without a {thing}");
                }
            }
        }
        // the raised hood takes off a hat's band only, not the hat: the two are never worn together all the same
        let worn = rows.worn(&p.look).parts;
        let hood = worn.iter().any(|i| i == "top:hood");
        let hat = worn.iter().find(|i| i.starts_with("hat:"));
        assert!(!hood || hat.is_none(), "{who}: {hat:?} under the hood");
        // and no part is taken off by another one that is worn
        let spec = Spec::look(p.look.clone());
        let FileKey::Body(b) = spec.file else {
            panic!("a body")
        };
        let l = common::body(b);
        let d = spec.dress(l);
        let mut worn = 0;
        for item in rows.worn(&p.look).parts {
            // hair is not worn: a hood, a helmet and a hood with a mask cover it whole
            if item.starts_with("hair:") {
                continue;
            }
            let mut all = l
                .model
                .parts
                .iter()
                .zip(&d.hidden)
                .filter(|(m, _)| m.name == item)
                .peekable();
            // (a face's brows and marks are drawn by the face, an empty print has no mesh)
            if all.peek().is_none() {
                continue;
            }
            worn += 1;
            assert!(all.all(|(_, off)| !off), "{who}: {item} cannot be seen");
        }
        assert!(worn >= 2, "{who}: {worn}");
    }
}

#[test]
fn avatar_look_faces() {
    let l = common::body("a");
    let d = Dress::new(&l.model, None, builtin::rows());
    let draw = |f: &[(&str, f32)]| {
        still::draw(
            l,
            &d,
            &Want {
                view: View::Head,
                height: 200,
                face: f,
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
        .px
    };
    let calm = draw(&[]);
    for f in ["blink", "happy", "sad", "surprised"] {
        assert_ne!(draw(&[(f, 1.0)]), calm, "{f}");
    }
    assert_eq!(draw(&[("nothing", 1.0)]), calm);
    assert_eq!(draw(&[("happy", 0.0)]), calm);
    assert_eq!(draw(&[("happy", f32::NAN)]), calm);
    assert_eq!(
        draw(&[("happy", 1.0)]),
        draw(&[("happy", 1.0)]),
        "the same picture again"
    );
}

#[test]
fn avatar_same_picture_with_any_number_of_threads() {
    let l = common::body("b");
    let d = Dress::new(&l.model, None, builtin::rows());
    let draw = |threads| {
        still::draw(
            l,
            &d,
            &Want {
                height: 300,
                threads,
                ..Want::default()
            },
            &stop(),
        )
        .expect("a picture")
        .px
    };
    assert_eq!(draw(1), draw(2));
    assert_eq!(draw(1), draw(7));
}

// ---- clips of one figure on another

fn world(m: &Model, p: &Pose) -> Rig {
    let mut r = Rig::new(m);
    r.palette(m, p, m.root, 1.0);
    r
}

/// the directions of the limbs, from the middle of a figure
fn limbs(m: &Model, r: &Rig) -> Vec<(String, Vec3)> {
    let pairs = [
        ("hips", "spine"),
        ("spine", "chest"),
        ("neck", "head"),
        ("leftUpperArm", "leftLowerArm"),
        ("leftLowerArm", "leftHand"),
        ("rightUpperArm", "rightLowerArm"),
        ("rightLowerArm", "rightHand"),
        ("leftUpperLeg", "leftLowerLeg"),
        ("leftLowerLeg", "leftFoot"),
        ("rightUpperLeg", "rightLowerLeg"),
        ("rightLowerLeg", "rightFoot"),
    ];
    pairs
        .iter()
        .map(|(a, b)| {
            (
                format!("{a}-{b}"),
                (r.at(m, b).expect("a bone") - r.at(m, a).expect("a bone")).normalize(),
            )
        })
        .collect()
}

/// a person with a clip in which every bone turns
fn mover(turns: bool) -> Model {
    let (mut g, bones) = glb::person(1.0, turns);
    let base = glb::read(&{
        let mut h = g.clone();
        glb::vrm(&mut h, &bones, json!({}));
        h.bytes()
    })
    .expect("a person");
    let w = {
        // the world turns of the rest pose, so that the same movement can be written for any rest
        // pose
        let mut w = vec![Quat::IDENTITY; base.nodes.len()];
        for &i in &base.order {
            w[i] = if base.nodes[i].parent == NONE {
                base.nodes[i].r
            } else {
                w[base.nodes[i].parent] * base.nodes[i].r
            };
        }
        w
    };
    let times = [0.0f32, 0.5, 1.0, 1.5];
    let mut channels = vec![];
    let mut samplers = vec![];
    let input = g.floats("SCALAR", 1, &times);
    for (k, (_, n)) in bones.iter().enumerate() {
        let vals: Vec<f32> = times
            .iter()
            .flat_map(|t| {
                // a turn in the figure's own space
                let q = Quat::from_euler(
                    glam::EulerRot::XYZ,
                    0.5 * (t * 2.0 + k as f32).sin(),
                    0.4 * (t * 3.0 + k as f32 * 0.7).cos(),
                    0.6 * (t + k as f32).sin(),
                );
                (base.nodes[*n].r * w[*n].inverse() * q * w[*n]).to_array()
            })
            .collect();
        let o = g.floats("VEC4", 4, &vals);
        samplers.push(json!({ "input": input, "output": o }));
        channels.push(
            json!({ "sampler": samplers.len() - 1, "target": { "node": n, "path": "rotation" } }),
        );
    }
    let hips: Vec<f32> = times
        .iter()
        .flat_map(|t| [0.1 * t, 0.9 - 0.2 * t, 0.05 * t])
        .collect();
    let o = g.floats("VEC3", 3, &hips);
    samplers.push(json!({ "input": input, "output": o }));
    channels.push(json!({ "sampler": samplers.len() - 1, "target": { "node": bones[0].1, "path": "translation" } }));
    g.j["animations"] = json!([{ "name": "move", "samplers": samplers, "channels": channels }]);
    glb::vrm(&mut g, &bones, json!({}));
    glb::read(&g.bytes()).expect("a person that moves")
}

#[test]
fn avatar_retarget_clip() {
    // from bones without a turn of their own, and from bones that have one
    for turns in [false, true] {
        retarget_to_many(&mover(turns));
    }
}

fn retarget_to_many(src: &Model) {
    let other = |size: f32, turns: bool, old: bool| {
        let (mut g, bones) = glb::somebody(size, turns, old);
        if old {
            glb::old_vrm(&mut g, &bones);
        } else {
            glb::vrm(&mut g, &bones, json!({}));
        }
        glb::read(&g.bytes()).expect("a person")
    };
    for (what, dst) in [
        ("the same", other(1.0, false, false)),
        ("turned bones", other(1.0, true, false)),
        ("half the size", other(0.5, false, false)),
        ("half the size, turned bones", other(0.5, true, false)),
    ] {
        let clips = retarget(src, &src.clips, &dst, &stop()).expect("clips");
        assert_eq!(
            (clips.len(), clips[0].name.as_str(), clips[0].len),
            (1, "move", 1.5),
            "{what}"
        );
        for t in [0.0f32, 0.3, 0.5, 0.77, 1.0, 1.5] {
            let (mut a, mut b) = (Pose::rest(src), Pose::rest(&dst));
            sample(&src.clips[0], t, &mut a);
            sample(&clips[0], t, &mut b);
            let (ra, rb) = (world(src, &a), world(&dst, &b));
            for ((n, x), (_, y)) in limbs(src, &ra).into_iter().zip(limbs(&dst, &rb)) {
                // between two keys turns are mixed, and mixing is not the same in two spaces: a
                // little apart there, not at the keys
                let most = if [0.0, 0.5, 1.0, 1.5].contains(&t) {
                    0.002
                } else {
                    0.03
                };
                assert!(
                    (x - y).length() < most,
                    "{what}, {t} s: {n} points to {y}, not to {x}"
                );
            }
            // the hips wander as far as the legs are long
            let k = dst.body / src.body;
            let (ha, hb) = (
                ra.at(src, "hips").expect("hips"),
                rb.at(&dst, "hips").expect("hips"),
            );
            assert!(
                (ha * k - hb).length() < 0.01,
                "{what}, {t} s: the hips are at {hb}, not at {}",
                ha * k
            );
        }
    }
    // a VRM 0.x file looks the other way in its own space: what it shows is the same
    for turns in [false, true] {
        let dst = other(1.0, turns, true);
        assert!(dst.faces_back);
        let clips = retarget(src, &src.clips, &dst, &stop()).expect("clips");
        let (mut a, mut b) = (Pose::rest(src), Pose::rest(&dst));
        sample(&src.clips[0], 1.0, &mut a);
        sample(&clips[0], 1.0, &mut b);
        let (ra, rb) = (world(src, &a), world(&dst, &b));
        for ((n, x), (_, y)) in limbs(src, &ra).into_iter().zip(limbs(&dst, &rb)) {
            assert!(
                (x - y).length() < 0.002,
                "VRM 0.x: {n} points to {y}, not to {x}"
            );
        }
        let (ha, hb) = (
            ra.at(src, "hips").expect("hips"),
            rb.at(&dst, "hips").expect("hips"),
        );
        assert!(
            (ha - hb).length() < 0.01,
            "VRM 0.x: the hips are at {hb}, not at {ha}"
        );
    }
}

#[test]
fn avatar_retarget_leaves_out_what_is_not_there() {
    let src = mover(false);
    let (mut g, mut bones) = glb::person(1.0, false);
    bones.retain(|b| !b.0.contains("Hand") && b.0 != "chest" && b.0 != "neck");
    glb::vrm(&mut g, &bones, json!({}));
    let dst = glb::read(&g.bytes()).expect("a person");
    let clips = retarget(&src, &src.clips, &dst, &stop()).expect("clips");
    assert_eq!(
        clips[0].channels.len(),
        bones.len() + 1,
        "a turn for each bone that is there, and the hips' way"
    );
    let known: Vec<usize> = dst.human.values().copied().collect();
    assert!(clips[0].channels.iter().all(|c| known.contains(&c.node)));
}

/// a clip of one track that was made by hand
fn by_hand(node: usize, track: Track, mode: Mode) -> Clip {
    Clip {
        name: "x".into(),
        len: 1.0,
        says: Says {
            stand: true,
            ..Says::default()
        },
        acts: vec![],
        channels: vec![Channel {
            node,
            times: vec![0.0, 1.0].into(),
            track,
            mode,
        }],
    }
}

#[test]
fn avatar_retarget_only_the_hips_wander() {
    let src = mover(false);
    let (mut g, bones) = glb::person(0.5, true);
    glb::vrm(&mut g, &bones, json!({}));
    let dst = glb::read(&g.bytes()).expect("a person");
    let moved = |bone: &str, t: Track| {
        let c = by_hand(src.human[bone], t, Mode::Linear);
        retarget(&src, &[c], &dst, &stop())
            .expect("clips")
            .remove(0)
    };
    let way = || vec![Vec3::ZERO, Vec3::X];
    assert_eq!(moved("hips", Track::T(way())).channels.len(), 1);
    for bone in ["head", "leftHand", "spine"] {
        assert_eq!(moved(bone, Track::T(way())).channels.len(), 0, "{bone}");
    }
    assert_eq!(moved("hips", Track::S(way())).channels.len(), 0, "no sizes");
    // what a clip is stays with it
    assert!(moved("hips", Track::T(way())).says.stand);
}

#[test]
fn avatar_retarget_speeds_of_a_curve() {
    // of a cubic key only the middle value is a place: speeds are scaled and turned, and nothing is
    // added to them
    let src = mover(false);
    let (mut g, bones) = glb::person(0.5, false);
    // hips that do not stand over the origin
    g.j["nodes"][bones[0].1]["translation"] = json!([0.3, 0.45, 0.0]);
    glb::vrm(&mut g, &bones, json!({}));
    let dst = glb::read(&g.bytes()).expect("a person");
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let keys = [
        v(1.0, 2.0, 3.0),
        v(0.1, 1.0, 0.0),
        v(4.0, 0.0, -2.0),
        v(-1.0, 0.5, 0.0),
        v(0.0, 0.8, 0.2),
        v(0.0, 6.0, 0.0),
    ];
    let c = by_hand(src.human["hips"], Track::T(keys.to_vec()), Mode::Cubic);
    let out = retarget(&src, &[c], &dst, &stop()).expect("clips");
    let Track::T(got) = &out[0].channels[0].track else {
        panic!("places")
    };
    for (i, (a, b)) in keys.iter().zip(got).enumerate() {
        let want = if i % 3 == 1 {
            (*a - v(0.0, 0.9, 0.0)) * 0.5 + v(0.3, 0.45, 0.0)
        } else {
            *a * 0.5
        };
        assert!((*b - want).length() < 1e-4, "{i}: {b} and not {want}");
    }
}

#[test]
fn avatar_clips_turn_the_short_way_round() {
    // a turn and the same turn with the other sign are the same: between two keys, and between two
    // poses, it goes the short way
    let (mut g, bones) = glb::person(1.0, false);
    let to = -Quat::from_rotation_y(0.4);
    let flat: Vec<f32> = [Quat::IDENTITY, to]
        .iter()
        .flat_map(|q| q.to_array())
        .collect();
    g.clip("turn", bones[4].1, "rotation", &[0.0, 1.0], &flat);
    glb::vrm(&mut g, &bones, json!({}));
    let m = glb::read(&g.bytes()).expect("a person");
    let head = m.human["head"];
    let off = |p: &Pose, a: f32| p.r[head].angle_between(Quat::from_rotation_y(a));
    for k in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        let mut p = Pose::rest(&m);
        sample(&m.clips[0], k, &mut p);
        assert!(off(&p, 0.4 * k) < 0.01, "{k}: {}", off(&p, 0.4 * k));
        // the same out of two poses
        let (mut a, mut b) = (Pose::rest(&m), Pose::rest(&m));
        b.r[head] = to;
        a.blend(&b, k);
        assert!(off(&a, 0.4 * k) < 0.01, "{k}: {}", off(&a, 0.4 * k));
    }
}

#[test]
fn avatar_retarget_a_users_figure_plays_our_clips() {
    let ours = common::body("a");
    let (mut g, bones) = glb::person(1.0, true);
    g.clip(
        "Moonwalk",
        bones[0].1,
        "rotation",
        &[0.0, 1.0],
        &[0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.866],
    );
    g.clip(
        "Wave",
        bones[5].1,
        "rotation",
        &[0.0, 9.0],
        &[0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.866],
    );
    glb::vrm(&mut g, &bones, json!({}));
    let l =
        Loaded::user(FileKey::User("1".into(), 1), &g.bytes(), ours, &stop()).expect("a figure");
    let names: Vec<&str> = l.info.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        ours.info
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        "our clips, not its own"
    );
    assert_eq!(
        l.info.iter().find(|c| c.name == "wave").expect("wave").len,
        9.0,
        "but one of our names that it brings is meant"
    );
    // how a clip is played is ours to say, what the face does in it goes with the moves
    for (i, c) in ours.clips.iter().enumerate() {
        assert_eq!(l.info[i].says, ours.info[i].says, "{}", c.name);
        assert_eq!(l.clips[i].says, c.says, "{}", c.name);
        let brought = c.name == "wave";
        assert_eq!(
            l.clips[i].acts,
            if brought { vec![] } else { c.acts.clone() }
        );
    }
    if !proof() {
        assert!(
            ours.clips
                .iter()
                .any(|c| c.name != "wave" && !c.acts.is_empty())
        );
        assert!(ours.clips.iter().any(|c| c.name == "wave" && c.says.asked));
    }
    assert_eq!(l.info[l.stand.expect("it stands")].name, "idle");
    // something that is no person plays what it has
    let mut g = Glb::one_box();
    g.clip(
        "spin",
        0,
        "rotation",
        &[0.0, 1.0],
        &[0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.866],
    );
    let l =
        Loaded::user(FileKey::User("2".into(), 1), &g.bytes(), ours, &stop()).expect("a figure");
    assert_eq!(
        l.info.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        ["spin"]
    );
    assert_eq!(l.stand, Some(0));
    let s = still::draw(
        &l,
        &Dress::plain(&l.model),
        &Want {
            height: 100,
            ..Want::default()
        },
        &stop(),
    )
    .expect("a picture");
    assert!(ink(&s, 250).is_some());
    // nor does one without clips need any
    let l = Loaded::user(
        FileKey::User("3".into(), 1),
        &Glb::one_box().bytes(),
        ours,
        &stop(),
    )
    .expect("a figure");
    assert_eq!(l.stand, None);
    assert!(
        still::draw(
            &l,
            &Dress::plain(&l.model),
            &Want {
                height: 100,
                ..Want::default()
            },
            &stop()
        )
        .is_ok()
    );
}

/// The striped scarf and the cape: offered in the scarf's row, with a label, held by both files, and a look that wears one
/// draws it. The satchel's choice and the skirt's move the shapes that a cape lies on (without them they are hidden in the body).
#[test]
fn avatar_long_scarves_are_offered_and_in_both_files() {
    let rows = builtin::rows();
    let r = rows.row("scarf").expect("the scarf's row");
    for which in ["a", "b"] {
        let l = common::body(which);
        let sets = l.model.sets.as_ref().expect("our own file");
        let bare =
            lco_avatar::still::Spec::look(rows.with(&rows.usual(), "body", which).expect("a body"))
                .dress(&l);
        for (id, label, chains) in [("stripes", "Striped scarf", 1), ("cape", "Cape", 3)] {
            let c = &r.choices[r.at(id).unwrap_or_else(|| panic!("{id} is not offered"))];
            assert_eq!(c.label, label);
            assert!(!c.set.parts.is_empty(), "{id} wears nothing");
            for p in &c.set.parts {
                assert!(sets.parts.contains_key(p), "{which}: no part {p}");
                assert_eq!(sets.springs[p].len(), chains, "{which}: the chains of {p}");
            }
            let look = rows
                .with(
                    &rows.with(&rows.usual(), "body", which).expect("a body"),
                    "scarf",
                    id,
                )
                .expect("taken");
            assert_eq!(rows.clean(&look), look, "{id} does not stay in a look");
            let d = lco_avatar::still::Spec::look(look).dress(&l);
            let on = |d: &Dress| d.springs.iter().filter(|x| **x).count();
            assert_eq!(on(&d), on(&bare) + chains, "{which}: {id} sways");
            let shown = |d: &Dress| d.hidden.iter().filter(|x| !**x).count();
            assert!(shown(&d) > shown(&bare), "{which}: {id} is not drawn");
        }
        for (bone, row, id) in [
            ("bagBall", "bag", "satchel"),
            ("skirtBall", "bottom", "skirt"),
        ] {
            let ball = l
                .model
                .nodes
                .iter()
                .position(|n| n.name == bone)
                .unwrap_or_else(|| panic!("no bone {bone}"));
            let look = rows
                .with(
                    &rows.with(&rows.usual(), "body", which).expect("a body"),
                    row,
                    id,
                )
                .expect("taken");
            let d = lco_avatar::still::Spec::look(look).dress(&l);
            assert!(
                d.bones
                    .iter()
                    .any(|(i, _, far)| *i == ball && far.length() > 0.1),
                "{which}: the {id} moves {bone}"
            );
            assert!(
                bare.bones.iter().all(|(i, _, _)| *i != ball),
                "{which}: without the {id} {bone} stays"
            );
        }
        // what a top covers whole moves nothing: a poncho hides the bag, a trench coat the skirt
        for (top, row, id, bone) in [
            ("poncho", "bag", "satchel", "bagBall"),
            ("trench", "bottom", "skirt", "skirtBall"),
        ] {
            let ball = l
                .model
                .nodes
                .iter()
                .position(|n| n.name == bone)
                .unwrap_or_else(|| panic!("no bone {bone}"));
            let look = rows
                .with(
                    &rows.with(&rows.usual(), "body", which).expect("a body"),
                    row,
                    id,
                )
                .expect("taken");
            let d = lco_avatar::still::Spec::look(rows.with(&look, "top", top).expect("taken"))
                .dress(&l);
            assert!(
                d.bones.iter().all(|(i, _, _)| *i != ball),
                "{which}: the {id} under the {top} moves {bone}"
            );
        }
        // and a poncho, which lies over the cape, takes the elbows away from it
        let look = rows
            .with(
                &rows.with(&rows.usual(), "body", which).expect("a body"),
                "top",
                "poncho",
            )
            .expect("taken");
        let d = lco_avatar::still::Spec::look(look).dress(&l);
        for (bone, far_) in [
            ("leftElbowBall", 0.2),
            ("rightElbowBall", 0.2),
            // and the cape itself comes nearer to the back, with what keeps it off the back
            ("chestBar", 0.029),
            ("spineBar", 0.029),
            ("hipsBar", 0.029),
            ("swCapeL0", 0.029),
            ("swCapeM0", 0.029),
            ("swCapeR0", 0.029),
        ] {
            let ball = l
                .model
                .nodes
                .iter()
                .position(|n| n.name == bone)
                .unwrap_or_else(|| panic!("no bone {bone}"));
            assert!(
                d.bones
                    .iter()
                    .any(|(i, _, far)| *i == ball && far.length() > far_),
                "{which}: the poncho moves {bone}"
            );
        }
    }
}

/// the hood up, the poncho and the trench coat (M2a): each is a choice of the top row, its parts are in
/// both bodies' files, and the figure that wears it can be drawn
#[test]
fn avatar_hood_poncho_and_trench_resolve_in_both_bodies() {
    let rows = builtin::rows();
    let top = rows.row("top").expect("the top row");
    for (id, label) in [
        ("hood", "Hoodie, hood up"),
        ("poncho", "Poncho"),
        ("trench", "Trench coat"),
    ] {
        let c = top
            .choices
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("top:{id} is offered"));
        assert_eq!(c.label, label);
        assert!(c.with.is_none(), "top:{id} is for both bodies");
        for which in ["a", "b"] {
            let l = common::body(which);
            let sets = l.model.sets.as_ref().expect("our own file");
            for p in &c.set.parts {
                assert!(sets.parts.contains_key(p), "{which}: top:{id} part {p}");
            }
            assert!(!c.set.parts.is_empty(), "{which}: top:{id} has parts");
            let mut look = rows.usual();
            look.0.insert("body".into(), which.into());
            look.0.insert("top".into(), id.into());
            let spec = Spec::look(look);
            let s = still::draw(
                l,
                &spec.dress(l),
                &Want {
                    height: 120,
                    ..Want::default()
                },
                &stop(),
            )
            .expect("a picture");
            assert!(ink(&s, 1).is_some(), "{which}: top:{id} draws");
        }
    }
}
