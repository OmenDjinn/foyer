//! Every limit of `limits.rs`: one file just under it, one just over it.
mod common;
use common::bad;
use common::glb::{self, BOX, F32, Glb, read, refused};
use lco_avatar::limits::*;
use lco_avatar::model::Model;
use lco_avatar::refused::Refused;
use serde_json::json;

fn ok(g: &Glb, what: &str) -> Model {
    read(&g.bytes()).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn no(g: &Glb, want: Refused, what: &str) {
    assert_eq!(refused(&g.bytes()), want, "{what}");
}

/// a box file whose JSON gets something more behind it
fn with_json(tail: &str) -> Vec<u8> {
    let g = Glb::one_box();
    let mut j = g.j.clone();
    j["buffers"] = json!([{ "byteLength": g.bin.len() }]);
    j.as_object_mut().expect("an object").remove("materials");
    let mut text = serde_json::to_string(&j).expect("json");
    text.pop();
    text.push_str(tail);
    text.push('}');
    glb::raw(text.as_bytes(), Some(&g.bin))
}

#[test]
fn avatar_limits_bytes_of_the_file() {
    let mut g = Glb::one_box();
    let spare = g.bytes().len();
    g.bin.resize(g.bin.len() + FILE - spare - 64, 0);
    let mut data = g.bytes();
    assert!(data.len() <= FILE && data.len() > FILE - 256);
    data.resize(FILE, 0);
    assert!(read(&data).is_ok(), "{} bytes", data.len());
    data.push(0);
    assert_eq!(refused(&data), Refused::TooLarge);
}

#[test]
fn avatar_limits_json_bytes() {
    let pad = |n: usize| {
        let d = with_json("");
        let json = u32::from_le_bytes(d[12..16].try_into().expect("four bytes")) as usize;
        with_json(&" ".repeat(n - json))
    };
    assert!(read(&pad(JSON)).is_ok());
    assert_eq!(refused(&pad(JSON + 4)), Refused::TooMuchText);
}

/// how many objects, values and levels the file without more has
fn counts(d: &[u8]) -> (usize, usize) {
    let n = u32::from_le_bytes(d[12..16].try_into().expect("four bytes")) as usize;
    let j = &d[20..20 + n];
    let c = |b: &[u8]| j.iter().filter(|x| b.contains(x)).count();
    (c(b"{"), 1 + c(b"{[,"))
}

#[test]
fn avatar_limits_json_objects() {
    let list = |n: usize| with_json(&format!(",\"extras\":[{}]", vec!["{}"; n].join(",")));
    let (have, _) = counts(&list(1));
    let most = JSON_OBJECTS - have + 1;
    assert_eq!(counts(&list(most)).0, JSON_OBJECTS);
    assert!(read(&list(most)).is_ok());
    assert_eq!(refused(&list(most + 1)), Refused::TooMuchText);
}

#[test]
fn avatar_limits_json_values() {
    let list = |n: usize| with_json(&format!(",\"extras\":[{}]", vec!["0"; n].join(",")));
    let (_, have) = counts(&list(1));
    let most = JSON_VALUES - have + 1;
    assert_eq!(counts(&list(most)).1, JSON_VALUES);
    assert!(read(&list(most)).is_ok());
    assert_eq!(refused(&list(most + 1)), Refused::TooMuchText);
}

#[test]
fn avatar_limits_json_depth() {
    let nest = |n: usize| with_json(&format!(",\"extras\":{}{}", "[".repeat(n), "]".repeat(n)));
    assert!(
        read(&nest(JSON_DEPTH - 1)).is_ok(),
        "the file itself is the outermost level"
    );
    assert_eq!(refused(&nest(JSON_DEPTH)), Refused::TooMuchText);
    // brackets inside of text count for nothing
    let text = with_json(&format!(
        ",\"extras\":\"{}\\\"{}\"",
        "[{".repeat(400_000),
        ",".repeat(2_000_000)
    ));
    assert!(read(&text).is_ok());
}

fn zeros(g: &mut Glb, shape: &str, n: usize) -> usize {
    // an accessor without a view is all zeros: the file stays small
    g.list("accessors")
        .push(json!({ "componentType": F32, "type": shape, "count": n }));
    let a = g.list("accessors").len() - 1;
    if shape == "VEC3" {
        g.j["accessors"][a]["min"] = json!([0.0, 0.0, 0.0]);
        g.j["accessors"][a]["max"] = json!([0.0, 0.0, 0.0]);
    }
    a
}

#[test]
fn avatar_limits_triangles() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let pos = zeros(&mut g, "VEC3", 3);
        // the box has twelve
        let idx = g.whole(&vec![0u32; (n - 12) * 3]);
        let m = g.mesh("many", pos, Some(idx), None);
        g.node(json!({ "mesh": m }));
        g
    };
    assert_eq!(ok(&with(TRIANGLES), "triangles").tris(), TRIANGLES);
    no(&with(TRIANGLES + 1), Refused::Triangles, "triangles");
    // also if the same mesh is shown many times
    let mut g = with(TRIANGLES / 2 + 100);
    let m = g.list("meshes").len() - 1;
    g.node(json!({ "mesh": m }));
    no(&g, Refused::Triangles, "shown twice");
}

/// The built-in figure has its own, larger limit; a file from outside keeps the small one.
#[test]
fn avatar_limits_builtin_triangles() {
    use lco_avatar::refused::Stop;
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let pos = zeros(&mut g, "VEC3", 3);
        let idx = g.whole(&vec![0u32; (n - 12) * 3]);
        let m = g.mesh("many", pos, Some(idx), None);
        g.node(json!({ "mesh": m }));
        g.bytes()
    };
    assert_eq!(BUILTIN_TRIANGLES, 600_000);
    assert_eq!(TRIANGLES, 200_000);
    // over the user limit: a user file is refused, the built-in reader takes it
    let big = with(TRIANGLES + 1);
    assert_eq!(refused(&big), Refused::Triangles);
    let m = lco_avatar::import::read_builtin(&big, &Stop::new()).expect("built-in size");
    assert_eq!(m.tris(), TRIANGLES + 1);
    // exactly at the built-in limit: taken; one more: refused, also for the built-in reader
    let top = with(BUILTIN_TRIANGLES);
    assert_eq!(
        lco_avatar::import::read_builtin(&top, &Stop::new())
            .expect("at the built-in limit")
            .tris(),
        BUILTIN_TRIANGLES
    );
    assert_eq!(refused(&top), Refused::Triangles);
    let over = with(BUILTIN_TRIANGLES + 1);
    assert_eq!(
        lco_avatar::import::read_builtin(&over, &Stop::new()).err(),
        Some(Refused::Triangles)
    );
}

#[test]
fn avatar_limits_vertices() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let pos = zeros(&mut g, "VEC3", n - 8);
        let idx = g.whole(&[0, 1, 2]);
        let m = g.mesh("many", pos, Some(idx), None);
        g.node(json!({ "mesh": m }));
        g
    };
    assert_eq!(ok(&with(VERTICES), "vertices").verts(), VERTICES);
    no(&with(VERTICES + 1), Refused::Vertices, "vertices");
    // a triangle soup without indices counts too
    let mut g = Glb::one_box();
    let pos = zeros(&mut g, "VEC3", 4_000_000_000);
    let m = g.mesh("many", pos, None, None);
    g.node(json!({ "mesh": m }));
    no(&g, Refused::Triangles, "four thousand million places");
}

/// a figure whose box hangs on joints: `used` of them in the vertices, `named` in the skin
fn skinned(used: usize, named: usize) -> Glb {
    let mut g = Glb::new();
    let root = g.node(json!({ "name": "root" }));
    let joints: Vec<usize> = (0..named.min(NODES - 8))
        .map(|i| {
            g.child(
                root,
                json!({ "name": format!("j{i}"), "translation": [i as f32 * 1e-5, 0.0, 0.0] }),
            )
        })
        .collect();
    // one part for every four joints, so that each is used; the first one is the figure, the others
    // are small
    let parts = used.div_ceil(4).max(1);
    let mut k = 0u32;
    for part in 0..parts {
        let (w, h) = if part == 0 { (0.25, 1.7) } else { (0.02, 0.1) };
        let pos = g.places(&glb::corners([-w, 0.0, -w], [w, h, w]));
        let idx = g.whole(&BOX);
        let m = g.mesh(&format!("part {part}"), pos, Some(idx), None);
        let jj: Vec<u8> = (0..8)
            .flat_map(|_| [k, k + 1, k + 2, k + 3].map(|j| (j.min(used as u32 - 1)) as u16))
            .flat_map(|j| j.to_le_bytes())
            .collect();
        let v = g.view(&jj);
        let a = g.acc(v, glb::U16, "VEC4", 8);
        let w = g.floats("VEC4", 4, &[0.25f32; 32]);
        g.j["meshes"][m]["primitives"][0]["attributes"]["JOINTS_0"] = json!(a);
        g.j["meshes"][m]["primitives"][0]["attributes"]["WEIGHTS_0"] = json!(w);
        g.node(json!({ "mesh": m, "skin": 0 }));
        k += 4;
    }
    let list: Vec<usize> = (0..named).map(|i| joints[i % joints.len()]).collect();
    g.j["skins"] = json!([{ "joints": list }]);
    g
}

#[test]
fn avatar_limits_joints() {
    assert_eq!(ok(&skinned(JOINTS, JOINTS), "joints").palette.len(), JOINTS);
    no(&skinned(JOINTS + 1, JOINTS + 1), Refused::Joints, "joints");
    // joints that no vertex uses cost nothing
    assert_eq!(ok(&skinned(8, 1000), "unused joints").palette.len(), 8);
}

#[test]
fn avatar_limits_skin_entries() {
    assert!(ok(&skinned(4, SKIN_ENTRIES), "entries").palette.len() <= 4);
    no(&skinned(4, SKIN_ENTRIES + 1), Refused::Joints, "entries");
}

#[test]
fn avatar_limits_nodes() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        for _ in 1..n {
            g.node(json!({}));
        }
        g
    };
    assert_eq!(ok(&with(NODES), "nodes").nodes.len(), NODES);
    no(&with(NODES + 1), Refused::Nodes, "nodes");
}

#[test]
fn avatar_limits_nodes_in_one_chain() {
    // as deep as it goes: nothing here walks the tree by calling itself
    let mut g = Glb::new();
    let m = g.cuboid([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]);
    let mut at = g.node(json!({}));
    for _ in 2..NODES {
        at = g.child(at, json!({}));
    }
    g.child(at, json!({ "mesh": m }));
    assert_eq!(ok(&g, "a chain").nodes.len(), NODES);
}

#[test]
fn avatar_limits_materials() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        for i in 0..n {
            g.material(json!({ "name": format!("m{i}") }));
        }
        g
    };
    // one more stands behind them, for parts without one
    assert_eq!(ok(&with(MATERIALS), "materials").mats.len(), MATERIALS + 1);
    no(&with(MATERIALS + 1), Refused::Parts, "materials");
}

#[test]
fn avatar_limits_parts() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        // one mesh of many parts, each of one small triangle
        let i = g.whole(&[0, 1, 2]);
        let tiny = g.places(&[[0.0, 0.0, 0.0], [0.01, 0.0, 0.0], [0.0, 0.01, 0.0]]);
        let m = g.mesh("many", tiny, Some(i), None);
        let one = g.j["meshes"][m]["primitives"][0].clone();
        g.j["meshes"][m]["primitives"] = json!(vec![one; n - 1]);
        g.node(json!({ "mesh": m }));
        g
    };
    assert_eq!(ok(&with(PARTS), "parts").parts.len(), PARTS);
    no(&with(PARTS + 1), Refused::Parts, "parts");
    // lines and points are parts too
    let mut g = with(PARTS);
    let m = g.list("meshes").len() - 1;
    g.j["meshes"][m]["primitives"][0]["mode"] = json!(1);
    assert_eq!(ok(&g, "lines").parts.len(), PARTS - 1);
    let mut g = with(PARTS + 1);
    g.j["meshes"][m]["primitives"][0]["mode"] = json!(1);
    no(&g, Refused::Parts, "lines");
    // a part that stands still on a node of its own needs a joint of its own
    let many = |n: usize| {
        let mut g = with(2);
        for _ in 2..n {
            let m = g.list("meshes").len() - 1;
            g.node(json!({ "mesh": m }));
        }
        g
    };
    assert_eq!(ok(&many(JOINTS), "nodes with a mesh").palette.len(), JOINTS);
    no(&many(JOINTS + 1), Refused::Joints, "nodes with a mesh");
}

#[test]
fn avatar_limits_buffers() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let mut list = vec![json!({ "byteLength": g.bin.len() })];
        list.resize(
            n,
            json!({ "byteLength": 1, "uri": "data:application/octet-stream;base64,AAAA" }),
        );
        g.j["buffers"] = json!(list);
        g
    };
    ok(&with(BUFFERS), "buffers");
    no(&with(BUFFERS + 1), Refused::OtherFiles, "buffers");
}

#[test]
fn avatar_limits_pictures() {
    let with = |n: usize, shown: usize| {
        let mut g = Glb::one_box();
        let p = glb::png(4, 4);
        for i in 0..n {
            let m = g.shown_picture(&p, "image/png");
            if i >= shown {
                g.j["materials"][m]
                    .as_object_mut()
                    .expect("an object")
                    .remove("pbrMetallicRoughness");
            }
        }
        g
    };
    assert_eq!(
        ok(&with(PICTURES, PICTURES), "pictures").images.len(),
        PICTURES
    );
    no(
        &with(PICTURES + 1, PICTURES + 1),
        Refused::Pictures,
        "pictures",
    );
    // what no material shows (normal maps and the like) is not even unpacked
    assert_eq!(
        ok(&with(PICTURES + 50, PICTURES), "some unused")
            .images
            .len(),
        PICTURES
    );
}

#[test]
fn avatar_limits_side_of_a_picture() {
    let with = |p: &[u8], mime: &str| {
        let mut g = Glb::one_box();
        g.shown_picture(p, mime);
        g
    };
    for (w, h) in [(PICTURE_SIDE, 1), (1, PICTURE_SIDE)] {
        let m = ok(&with(&glb::png(w, h), "image/png"), "a strip");
        assert!(m.images[0].w <= PICTURE_KEPT && m.images[0].h <= PICTURE_KEPT);
        ok(&with(&glb::jpeg(w, h), "image/jpeg"), "a strip");
    }
    for (w, h) in [(PICTURE_SIDE + 1, 1), (1, PICTURE_SIDE + 1)] {
        no(
            &with(&glb::png(w, h), "image/png"),
            Refused::PictureSize,
            "a strip",
        );
        no(
            &with(&glb::jpeg(w, h), "image/jpeg"),
            Refused::PictureSize,
            "a strip",
        );
    }
    // larger ones are kept at half the size
    for (n, want) in [
        (PICTURE_KEPT, PICTURE_KEPT),
        (PICTURE_KEPT + 2, PICTURE_KEPT / 2 + 1),
    ] {
        let m = ok(&with(&glb::png(n, 8), "image/png"), "kept");
        assert_eq!(m.images[0].w, want, "{n}");
    }
}

#[test]
fn avatar_limits_work_of_a_jpeg() {
    let with = |p: &[u8]| {
        let mut g = Glb::one_box();
        g.shown_picture(p, "image/jpeg");
        g
    };
    ok(
        &with(&bad::refining(64, 64, 1, PICTURE_LAYERS, &[])),
        "layers",
    );
    no(
        &with(&bad::refining(64, 64, 1, PICTURE_LAYERS + 1, &[])),
        Refused::PictureBroken,
        "layers",
    );
    // it has three lists of codes of its own
    let lists = |n: usize| bad::refining(64, 64, 1, 3, &bad::JPEG_TABLE.repeat(n - 3));
    ok(&with(&lists(PICTURE_TABLES)), "lists of codes");
    no(
        &with(&lists(PICTURE_TABLES + 1)),
        Refused::PictureBroken,
        "lists of codes",
    );
}

#[test]
fn avatar_limits_pictures_that_lie_in_one_place() {
    // a PNG of any size: a part that shows nothing stands behind its head
    let with = |n: usize, bytes: usize| {
        let p = glb::png(8, 8);
        let more = bytes - p.len() - 12;
        let part = [
            &(more as u32).to_be_bytes()[..],
            b"tEXt",
            &vec![0; more],
            &[0; 4],
        ]
        .concat();
        let p = [&p[..33], &part, &p[33..]].concat();
        assert_eq!(p.len(), bytes);
        bad::same_picture(n, &p, "image/png")
    };
    assert_eq!(ok(&with(1, FILE / 2), "one picture").images.len(), 1);
    assert_eq!(ok(&with(2, FILE / 2), "the same twice").images.len(), 2);
    no(&with(2, FILE / 2 + 1), Refused::Pictures, "the same twice");
    assert_eq!(ok(&with(64, FILE / 64), "64 times").images.len(), 64);
    no(&with(64, FILE / 64 + 1), Refused::Pictures, "64 times");
}

#[test]
fn avatar_limits_bytes_of_pictures() {
    // four of the largest are exactly the limit
    let p = glb::png(PICTURE_SIDE, PICTURE_SIDE);
    let each = PICTURE_SIDE as usize * PICTURE_SIDE as usize * 4;
    let with = |n: usize| {
        let mut g = Glb::one_box();
        (0..n).for_each(|_| {
            g.shown_picture(&p, "image/png");
        });
        g
    };
    let n = PICTURE_BYTES / each;
    assert_eq!(n * each, PICTURE_BYTES);
    assert_eq!(ok(&with(n), "pictures").images.len(), n);
    // and one pixel more is too much
    let mut g = with(n);
    g.shown_picture(&glb::png(1, 1), "image/png");
    no(&g, Refused::Pictures, "pictures");
}

#[test]
fn avatar_limits_clips() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let i = g.floats("SCALAR", 1, &[0.0, 1.0]);
        let o = g.floats("VEC4", 4, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        for k in 0..n {
            g.track(&format!("clip {k}"), 0, "rotation", i, o);
        }
        g
    };
    assert_eq!(ok(&with(CLIPS), "clips").clips.len(), CLIPS);
    no(&with(CLIPS + 1), Refused::Clips, "clips");
}

#[test]
fn avatar_limits_seconds_of_a_clip() {
    let with = |s: f32| {
        let mut g = Glb::one_box();
        g.clip(
            "long",
            0,
            "rotation",
            &[0.0, s],
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        );
        g
    };
    assert_eq!(
        ok(&with(CLIP_SECONDS), "ten minutes").clips[0].len,
        CLIP_SECONDS
    );
    no(&with(CLIP_SECONDS + 0.01), Refused::Clips, "a moment more");
}

#[test]
fn avatar_limits_tracks_of_a_clip() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        g.clip(
            "busy",
            0,
            "rotation",
            &[0.0, 1.0],
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        );
        let one = g.j["animations"][0]["channels"][0].clone();
        g.j["animations"][0]["channels"] = json!(vec![one; n]);
        g
    };
    assert_eq!(
        ok(&with(CHANNELS), "tracks").clips[0].channels.len(),
        CHANNELS
    );
    no(&with(CHANNELS + 1), Refused::ClipKeys, "tracks");
    // what is not read (shapes of a mesh that moves) does not count
    let mut g = with(CHANNELS + 1);
    g.j["animations"][0]["channels"][0]["target"]["path"] = json!("weights");
    assert_eq!(
        ok(&g, "a track that is not read").clips[0].channels.len(),
        CHANNELS
    );
}

#[test]
fn avatar_limits_keys() {
    // the same two lists of numbers for every track: the file is small, what it becomes is not
    let per = 40_000;
    let with = |tracks: usize, extra: usize| {
        let mut g = Glb::one_box();
        let times: Vec<f32> = (0..per).map(|i| i as f32 * 1e-3).collect();
        let i = g.floats("SCALAR", 1, &times);
        let o = g.floats("VEC4", 4, &[0.0f32, 0.0, 0.0, 1.0].repeat(per));
        for k in 0..tracks {
            let n = g.node(json!({}));
            g.track(&format!("clip {k}"), n, "rotation", i, o);
        }
        if extra > 0 {
            g.clip(
                "more",
                0,
                "rotation",
                &vec![0.0; extra],
                &[0.0f32, 0.0, 0.0, 1.0].repeat(extra),
            );
        }
        g
    };
    assert_eq!(per * 100, KEYS);
    assert_eq!(ok(&with(99, per), "keys").clips.len(), 100);
    no(&with(99, per + 1), Refused::ClipKeys, "keys");
}

/// a box with shapes, and expressions that use them
fn shaped(verts: usize, shapes: usize, used: usize) -> Glb {
    let mut g = Glb::new();
    let mut v = glb::corners([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]);
    v.resize(verts, [0.0; 3]);
    let pos = g.places(&v);
    let idx = g.whole(&BOX);
    let m = g.mesh("face", pos, Some(idx), None);
    let t = zeros(&mut g, "VEC3", verts);
    g.j["meshes"][m]["primitives"][0]["targets"] = json!(vec![json!({ "POSITION": t }); shapes]);
    let n = g.node(json!({ "mesh": m }));
    let mut custom = json!({});
    for k in 0..used {
        custom[format!("e{k}")] =
            json!({ "morphTargetBinds": [{ "node": n, "index": k, "weight": 1.0 }] });
    }
    g.extension(
        "VRMC_vrm",
        json!({ "specVersion": "1.0", "expressions": { "custom": custom } }),
    );
    g
}

#[test]
fn avatar_limits_shape_values() {
    let verts = 40_000;
    assert_eq!(verts * 100, SHAPE_VALUES);
    ok(&shaped(verts, 100, 100), "shapes");
    no(&shaped(verts + 1, 100, 100), Refused::Shapes, "shapes");
    // shapes that no face uses are not read
    ok(&shaped(verts + 1, 200, 10), "unused shapes");
}

#[test]
fn avatar_limits_bones() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let bones: serde_json::Map<String, serde_json::Value> = (0..n)
            .map(|k| (format!("bone {k}"), json!({ "node": 0 })))
            .collect();
        g.extension(
            "VRMC_vrm",
            json!({ "specVersion": "1.0", "humanoid": { "humanBones": bones } }),
        );
        ok(&g, "bones").human.len()
    };
    assert_eq!(with(JOINTS), JOINTS);
    assert_eq!(with(JOINTS + 1), JOINTS, "the others are left out");
}

#[test]
fn avatar_limits_expressions() {
    assert_eq!(
        ok(&shaped(8, EXPRESSIONS, EXPRESSIONS), "faces")
            .exprs
            .len(),
        EXPRESSIONS
    );
    assert_eq!(
        ok(&shaped(8, EXPRESSIONS + 40, EXPRESSIONS + 40), "faces")
            .exprs
            .len(),
        EXPRESSIONS,
        "the others are left out"
    );
    // the same in a file of the older kind
    let old = |n: usize| {
        let mut g = Glb::one_box();
        let list: Vec<_> = (0..n)
            .map(|k| json!({ "name": format!("e{k}"), "binds": [] }))
            .collect();
        g.extension(
            "VRM",
            json!({ "blendShapeMaster": { "blendShapeGroups": list } }),
        );
        ok(&g, "faces").exprs.len()
    };
    assert_eq!(old(EXPRESSIONS), EXPRESSIONS);
    assert_eq!(old(EXPRESSIONS + 1), EXPRESSIONS);
}

#[test]
fn avatar_limits_binds() {
    let with = |list: Vec<usize>| {
        let mut g = shaped(8, BINDS + 1, 1);
        let binds: Vec<_> = list
            .into_iter()
            .map(|i| json!({ "node": 0, "index": i, "weight": 0.4 }))
            .collect();
        g.j["extensions"]["VRMC_vrm"]["expressions"]["custom"]["e0"]["morphTargetBinds"] =
            json!(binds);
        ok(&g, "binds").exprs["e0"].shapes.clone()
    };
    assert_eq!(with((0..BINDS).collect()).len(), BINDS);
    assert_eq!(with((0..BINDS + 1).collect()).len(), BINDS);
    // the same shape more than once is that shape with all of the weights, and never more than all
    // of it
    assert_eq!(with(vec![3, 3]), [(0, 3, 0.8)]);
    assert_eq!(with(vec![3; 250]), [(0, 3, 1.0)]);
    // places of materials
    let places = |list: Vec<usize>| {
        let mut g = Glb::one_box();
        for _ in 0..BINDS + 1 {
            g.material(json!({}));
        }
        let binds: Vec<_> = list
            .into_iter()
            .enumerate()
            .map(|(k, m)| json!({ "material": m, "offset": [k as f32, 0.0], "scale": [1.0, 1.0] }))
            .collect();
        g.extension("VRMC_vrm", json!({ "specVersion": "1.0", "expressions": { "custom": { "e0": { "textureTransformBinds": binds } } } }));
        ok(&g, "binds").exprs["e0"].uv.clone()
    };
    assert_eq!(places((0..BINDS).collect()).len(), BINDS);
    assert_eq!(places((0..BINDS + 1).collect()).len(), BINDS);
    // the same material more than once: the last one, and only that
    let l = places(vec![3, 3, 3]);
    assert_eq!((l.len(), l[0].0, l[0].1.x), (1, 3, 2.0));
    // the older kind
    let old = |n: usize| {
        let mut g = shaped(8, BINDS + 1, 1);
        g.j["extensions"] = json!({});
        g.j["extensionsUsed"] = json!([]);
        let binds: Vec<_> = (0..n)
            .map(|k| json!({ "mesh": 0, "index": k, "weight": 40.0 }))
            .collect();
        g.extension(
            "VRM",
            json!({ "blendShapeMaster": { "blendShapeGroups": [{ "name": "e0", "binds": binds }] } }),
        );
        let s = ok(&g, "binds").exprs["e0"].shapes.clone();
        assert!(s.iter().all(|s| s.2 == 0.4), "its weights are of a hundred");
        s.len()
    };
    assert_eq!(old(BINDS), BINDS);
    assert_eq!(old(BINDS + 1), BINDS);
}

#[test]
fn avatar_limits_sets() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let parts: serde_json::Map<String, serde_json::Value> = (0..n)
            .map(|i| {
                (
                    format!("p:{i:04}"),
                    json!({ "hides": vec!["x"; n], "not": vec!["y"; n] }),
                )
            })
            .collect();
        let colors: serde_json::Map<String, serde_json::Value> = (0..n)
            .map(|i| (format!("c{i:04}"), json!([0.5, 0.5, 0.5])))
            .collect();
        let default: Vec<String> = (0..n).map(|i| format!("p:{i}")).collect();
        g.extension(
            "LCO_avatar",
            json!({ "parts": parts, "colors": colors, "default": default.join(",") }),
        );
        let s = ok(&g, "sets").sets.expect("sets");
        let hides = s.parts.values().map(|h| h.len()).max();
        let not = s.not.values().map(|h| h.len()).max();
        assert_eq!((hides, s.not.len()), (not, s.parts.len()));
        (s.parts.len(), s.colors.len(), s.default.len(), hides)
    };
    assert_eq!(with(SETS), (SETS, SETS, SETS, Some(SETS)));
    assert_eq!(with(SETS + 1), (SETS, SETS, SETS, Some(SETS)));
}

#[test]
fn avatar_limits_names() {
    let with = |n: usize| {
        let mut g = Glb::one_box();
        let long = "é".repeat(n);
        g.j["nodes"][0]["name"] = json!(long);
        g.j["meshes"][0]["name"] = json!(long);
        g.material(json!({ "name": long, "extras": { "slot": long, "kind": long } }));
        g.extension("VRMC_vrm", json!({ "specVersion": "1.0", "meta": { "name": long, "authors": [long], "copyrightInformation": long } }));
        ok(&g, "names")
    };
    let count = |s: &str| s.chars().count();
    let m = with(NAME);
    assert_eq!(
        [
            count(&m.name),
            count(&m.nodes[0].name),
            count(&m.parts[0].name),
            count(&m.mats[0].name),
            count(&m.mats[0].slot),
            count(&m.mats[0].kind)
        ],
        [NAME; 6]
    );
    let m = with(NAME + 1);
    assert_eq!(
        [
            count(&m.name),
            count(&m.nodes[0].name),
            count(&m.parts[0].name),
            count(&m.mats[0].name),
            count(&m.mats[0].slot),
            count(&m.mats[0].kind)
        ],
        [NAME; 6]
    );
    assert!(count(&m.credit) <= CREDIT);
    let m = with(100_000);
    assert_eq!(count(&m.credit), CREDIT);
    for n in [NAME, NAME + 1, 100_000] {
        let mut g = Glb::one_box();
        let turn = [0.0, 0.0, 0.0, 1.0];
        g.clip(&"é".repeat(n), 0, "rotation", &[0.0], &turn);
        assert_eq!(count(&ok(&g, "a clip").clips[0].name), NAME);
    }
    // the credit of a file that is no VRM
    for n in [CREDIT, CREDIT + 1, 100_000] {
        let mut g = Glb::one_box();
        g.j["asset"]["copyright"] = json!("é".repeat(n));
        assert_eq!(count(&ok(&g, "a credit").credit), CREDIT);
    }
    // bones and faces with longer names are left out
    for (n, there) in [(NAME, true), (NAME + 1, false)] {
        let long = "x".repeat(n);
        let mut g = Glb::one_box();
        g.extension("VRMC_vrm", json!({ "specVersion": "1.0", "humanoid": { "humanBones": { &long: { "node": 0 } } }, "expressions": { "custom": { &long: {} } } }));
        let m = ok(&g, "words");
        assert_eq!(m.human.contains_key(&long), there);
        assert_eq!(m.exprs.contains_key(&long), there);
    }
    // what a name may not bring into our own text
    let mut g = Glb::one_box();
    g.extension("VRMC_vrm", json!({ "specVersion": "1.0", "meta": { "name": "a\u{202e}b\nc\u{0}d\u{200b}  e\u{feff}", "authors": ["\u{1b}[31mred"] } }));
    let m = ok(&g, "names");
    assert_eq!(
        (m.name.as_str(), m.credit.as_str()),
        ("ab cd e", "ab cd e by [31mred")
    );
}

/// a box of 1.7 m and a sheet beside it, so that the surface is so many heights squared
fn sheet(heights: f32, clip: Option<f32>) -> Glb {
    let mut g = Glb::one_box();
    let h = 1.7 * (1.0 + lco_avatar::measure::HAIR);
    let have = 2.0 * (0.5 * 1.7 + 0.5 * 0.3 + 1.7 * 0.3);
    let w = (heights * h * h - have) / 1.7;
    let pos = g.places(&[
        [-w / 2.0, 0.0, 0.0],
        [w / 2.0, 0.0, 0.0],
        [-w / 2.0, 1.7, 0.0],
        [w / 2.0, 1.7, 0.0],
    ]);
    let idx = g.whole(&[0, 1, 2, 1, 3, 2]);
    let m = g.mesh("sheet", pos, Some(idx), None);
    let n = g.node(json!({ "mesh": m }));
    if let Some(k) = clip {
        g.clip(
            "grow",
            n,
            "scale",
            &[0.0, 1.0],
            &[1.0, 1.0, 1.0, k, 1.0, 1.0],
        );
    }
    g
}

#[test]
fn avatar_limits_surface() {
    let m = ok(&sheet(COVER - 0.05, None), "surface");
    assert!((lco_avatar::cover::at_rest(&m) - (COVER - 0.05)).abs() < 0.01);
    no(&sheet(COVER + 0.05, None), Refused::Cover, "surface");
    // in a clip it may be half as much again
    ok(
        &sheet(COVER - 1.0, Some(1.45)),
        "a clip that grows a little",
    );
    no(
        &sheet(COVER - 1.0, Some(1.65)),
        Refused::Cover,
        "a clip that grows too much",
    );
    // a figure as it should be has a small part of it
    for b in ["a", "b"] {
        // every part at once (all the hair, tops, trousers, hats, scarves, bag and what is in the hand), with one costume at
        // a time, for no more than one can be on. The limit was COVER / 3 = 13.3 (10.7 and 10.2 measured) until merge 2 of the
        // wardrobe brought the raised hood, the poncho, the trench coat (about 0.6 each), the cape and the striped scarf, and
        // has been COVER / 2 = 20 since. With the costumes, trousers, shoes, special hats and prints of merge 3 it is 17.7 and
        // 17.0 (the pirate). This sum grows with every garment of the wardrobe and nobody wears it: what ONE figure wears is
        // held to 5 in the next test
        let m = &common::body(b).model;
        assert!(lco_avatar::cover::at_rest(m) < COVER, "body {b}, all of it");
        let mut rig = lco_avatar::pose::Rig::new(m);
        rig.palette(m, &lco_avatar::pose::Pose::rest(m), m.root, 1.0);
        let costume =
            |n: &str| Some(n.split('/').next()?.to_string()).filter(|n| n.starts_with("outfit:"));
        let all: std::collections::BTreeSet<_> =
            m.parts.iter().filter_map(|p| costume(&p.name)).collect();
        assert_eq!(all.len(), 6);
        for on in &all {
            let other = |p: &lco_avatar::model::Part| costume(&p.name).is_some_and(|c| c != *on);
            let hidden: Vec<bool> = m.parts.iter().map(other).collect();
            let rest = lco_avatar::cover::estimate(m, &rig.pal, Some(&hidden), usize::MAX, 0);
            println!("body {b}, {on} and everything that is no costume: {rest:.1}");
            assert!(rest < COVER / 2.0, "body {b}, {on}: {rest}");
        }
    }
}

/// What one dressed figure is drawn with, with everything hidden that the program hides, stays under 5 heights squared: in
/// every costume, and without one in every top with every bottom, each with the largest that every other slot of the form
/// has. Which that is is looked for, for things hide each other (a raised hood takes hair and hat away): from the largest
/// choice of each slot, one slot after the other takes what makes the whole larger, until nothing does.
#[test]
fn avatar_limits_surface_of_one_dressed_figure() {
    use lco_avatar::choices::{Look, OUTFIT};
    use lco_avatar::{builtin, cover, figure::Dress};
    let rows = builtin::rows();
    let slots: Vec<_> = (rows.rows.iter())
        .filter(|r| r.choices.iter().any(|c| !c.set.parts.is_empty()))
        .collect();
    let row = |id: &str| rows.row(id).expect("the row");
    let with = |l: &Look, r: &str, c: &str| rows.with(l, r, c).expect("the form offers it");
    for b in ["a", "b"] {
        let m = &common::body(b).model;
        let pal = cover::rest_palette(m);
        // each part by itself, once
        let mut hidden = vec![true; m.parts.len()];
        let own: Vec<f32> = (0..m.parts.len())
            .map(|k| {
                hidden[k] = false;
                let a = cover::estimate(m, &pal, Some(&hidden), usize::MAX, 0);
                hidden[k] = true;
                a
            })
            .collect();
        let worn = |l: &Look| -> f32 {
            let d = Dress::new(m, Some(l), rows);
            (own.iter().zip(&d.hidden))
                .filter(|(_, h)| !**h)
                .map(|(a, _)| a)
                .sum()
        };
        // the heaviest look that has these choices
        let heaviest = |fixed: &[(&str, &str)]| -> (f32, Look) {
            let mut l = with(&rows.usual(), "body", b);
            for (r, c) in fixed {
                l = with(&l, r, c);
            }
            let free = || slots.iter().filter(|r| fixed.iter().all(|f| f.0 != r.id));
            let best = |l: &Look, r: &lco_avatar::choices::Row| {
                let all = r.choices.iter().map(|c| with(l, &r.id, &c.id));
                all.map(|l| (worn(&l), l))
                    .max_by(|x, y| x.0.total_cmp(&y.0))
                    .expect("a choice")
            };
            // the largest of each slot, as if nothing hid anything of another
            let start = l.clone();
            for r in free() {
                let c = best(&start, r).1.0[&r.id].clone();
                l = with(&l, &r.id, &c);
            }
            let mut at = worn(&l);
            loop {
                let before = at;
                for r in free() {
                    let (a, more) = best(&l, r);
                    if a > at {
                        (at, l) = (a, more);
                    }
                }
                if at <= before {
                    return (at, l);
                }
            }
        };
        let say = |l: &Look| -> String {
            let on = slots.iter().map(|r| format!("{} {}", r.id, l.0[&r.id]));
            on.collect::<Vec<_>>().join(", ")
        };
        let mut all = Vec::new();
        for o in &row(OUTFIT).choices {
            if !o.set.parts.is_empty() {
                // what is under a costume is not drawn, whatever it is
                let (t, u) = (row("top"), row("bottom"));
                let (t, u) = (&t.choices[t.usual].id, &u.choices[u.usual].id);
                let one = heaviest(&[(OUTFIT, &o.id), ("top", t), ("bottom", u)]);
                println!("body {b}, {}: {:.2}, {}", o.id, one.0, say(&one.1));
                all.push(one);
                continue;
            }
            for t in &row("top").choices {
                for u in &row("bottom").choices {
                    all.push(heaviest(&[
                        (OUTFIT, &o.id),
                        ("top", &t.id),
                        ("bottom", &u.id),
                    ]));
                }
            }
            let most = all.iter().max_by(|x, y| x.0.total_cmp(&y.0));
            let (a, l) = most.expect("a look");
            println!("body {b}, no costume: {a:.2}, {}", say(l));
        }
        let looks = 6 + row("top").choices.len() * row("bottom").choices.len();
        assert_eq!(
            all.len(),
            looks,
            "every costume, every top with every bottom"
        );
        let most = all.into_iter().max_by(|x, y| x.0.total_cmp(&y.0));
        let (a, l) = most.expect("a look");
        // the sum of the parts is what the program itself would say of the figure
        let d = Dress::new(m, Some(&l), rows);
        let whole = cover::estimate(m, &pal, Some(&d.hidden), usize::MAX, 0);
        assert!((whole - a).abs() < 0.01, "body {b}: {whole}, not {a}");
        assert!(
            (2.0..5.0).contains(&a),
            "body {b}: the largest dressed figure has {a:.2} heights squared, 5 at most: {}",
            say(&l)
        );
    }
}

/// a figure from outside as the worker would make it
fn user(g: &Glb) -> Result<lco_avatar::loaded::Loaded, Refused> {
    use lco_avatar::loaded::{FileKey, Loaded};
    let stop = lco_avatar::refused::Stop::new();
    let key = FileKey::User("x".into(), 0);
    Loaded::user(key, &g.bytes(), common::body("a"), &stop)
}

/// The looks of the reader are a quarter of a second apart. What blows up between two of them is
/// seen while it is live, in every picture.
#[test]
fn avatar_limits_surface_between_two_looks() {
    use lco_avatar::host::Play;
    use lco_avatar::live::{Changed, Live};
    use lco_avatar::look::View;
    use lco_avatar::plan::Layer;
    let mut g = sheet(8.0, None);
    g.clip(
        "puff",
        1,
        "scale",
        &[0.0, 0.10, 0.12, 0.14, 1.0],
        &[
            1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 100.0, 100.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        ],
    );
    let l = user(&g).expect("the looks do not see it");
    let d = lco_avatar::still::Spec::file("x", 0).dress(&l);
    let mut live = Live::new(&l, &d);
    let mut at = |at: f32| {
        let play = Play {
            layers: vec![Layer {
                clip: 0,
                at,
                weight: 1.0,
            }],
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
        };
        live.play(&l, &d, View::Body, &play)
    };
    assert_ne!(at(0.0), Changed::Unfit);
    assert_eq!(at(0.12), Changed::Unfit);
    assert_ne!(
        at(0.5),
        Changed::Unfit,
        "and is drawn again when it is over"
    );
}

/// A person who stands still looks harmless: a ribbon that hangs on his hand and on his hips, a
/// hundred metres away. Our clips lift the hand.
#[test]
fn avatar_limits_surface_with_our_clips() {
    let with = |far: f32| {
        let (mut g, bones) = glb::person(1.0, false);
        let node = |b: &str| bones.iter().find(|x| x.0 == b).expect("a bone").1;
        let (hips, hand) = (node("hips"), node("leftHand"));
        // where the two stand, in the pose of the file
        let at = [[0.0, 0.9, 0.0], [0.18 + 0.25 + 0.23, 1.35, 0.0]];
        let pos = g.places(&[
            [far, 1.0, -5.0],
            [far, 1.0, 5.0],
            [far, 1.01, -5.0],
            [far, 1.01, 5.0],
        ]);
        let idx = g.whole(&[0, 1, 2, 1, 3, 2]);
        let m = g.mesh("ribbon", pos, Some(idx), None);
        let j: Vec<u8> = [0u8, 0, 1, 1].iter().flat_map(|k| [*k, 0, 0, 0]).collect();
        let v = g.view(&j);
        let a = g.acc(v, glb::U8, "VEC4", 4);
        let w = g.floats("VEC4", 4, &[1.0f32, 0.0, 0.0, 0.0].repeat(4));
        g.j["meshes"][m]["primitives"][0]["attributes"]["JOINTS_0"] = json!(a);
        g.j["meshes"][m]["primitives"][0]["attributes"]["WEIGHTS_0"] = json!(w);
        let back: Vec<f32> = at
            .iter()
            .flat_map(|p| glam::Mat4::from_translation(-glam::Vec3::from(*p)).to_cols_array())
            .collect();
        let ibm = g.floats("MAT4", 16, &back);
        g.j["skins"] = json!([{ "joints": [hips, hand], "inverseBindMatrices": ibm }]);
        g.node(json!({ "mesh": m, "skin": 0 }));
        glb::vrm(&mut g, &bones, json!({}));
        g
    };
    ok(&with(1000.0), "the file alone");
    assert_eq!(user(&with(1000.0)).err(), Some(Refused::Cover));
    assert_eq!(user(&with(0.5)).err(), None, "a ribbon as it should be");
}

#[test]
fn avatar_limits_every_reason_has_its_sentence() {
    let mut seen = std::collections::HashSet::new();
    for r in Refused::ALL {
        let s = r.sentence();
        assert!(
            s.ends_with('.') && s.len() < 90 && !s.contains(['/', '\\', '{', '<']),
            "{s}"
        );
        assert!(seen.insert(s), "{s}");
    }
}
