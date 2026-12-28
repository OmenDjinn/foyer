//! Damaged files against everything that reads, fits and draws them, on the worker, as the app does
//! it. The list is made of seeds, so it is the same on every machine: 400 files here, 4,000 with
//! `cargo test --test avatar_fuzz -- --ignored`.
mod common;
use common::glb::{self, Glb};
use common::{cpu, swallow};
use lco_avatar::builtin;
use lco_avatar::folder::Folder;
use lco_avatar::loaded::FileKey;
use lco_avatar::plan::{Dice, hash_bytes, mix};
use lco_avatar::refused::Refused;
use lco_avatar::worker::{Answer, Made, Task, Worker};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// seconds of a core that one file may cost
const LONGEST: f64 = 2.0;
const KINDS: [&str; 7] = ["cut", "json", "binary", "digit", "header", "huge", "nan"];

/// a person with everything a file can have: pictures of both kinds, shapes, two faces, clips of
/// all modes, patches
fn person() -> Vec<u8> {
    let (mut g, bones) = glb::person(1.0, true);
    let m = g.shown_picture(&glb::png(32, 16), "image/png");
    let j = g.shown_picture(&glb::jpeg(16, 16), "image/jpeg");
    g.j["materials"][m]["alphaMode"] = json!("MASK");
    g.j["materials"][j]["pbrMetallicRoughness"]["baseColorTexture"]["extensions"] =
        json!({ "KHR_texture_transform": { "offset": [0.25, 0.5], "scale": [0.5, 2.0] } });
    g.j["materials"][j]["extensions"] = json!({ "VRMC_materials_mtoon": { "shadeColorFactor": [0.5, 0.4, 0.4], "shadingToonyFactor": 0.8 } });
    let uv = g.floats(
        "VEC2",
        2,
        &[
            0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0,
        ],
    );
    let nrm = g.floats("VEC3", 3, &[0.577; 24]);
    let push = g.places(&[[0.0, 0.01, 0.02]; 8]);
    for (k, p) in [(4, m), (5, j), (0, j)] {
        let x = &mut g.j["meshes"][k]["primitives"][0];
        x["material"] = json!(p);
        x["attributes"]["TEXCOORD_0"] = json!(uv);
        x["attributes"]["NORMAL"] = json!(nrm);
        x["targets"] = json!([{ "POSITION": push }, { "POSITION": push }]);
    }
    let node = |b: &str| {
        bones
            .iter()
            .find(|x| x.0 == b)
            .map(|x| x.1)
            .expect("a bone")
    };
    g.clip(
        "idle",
        node("chest"),
        "rotation",
        &[0.0, 1.0, 2.0],
        &[0.0, 0.0, 0.0, 1.0, 0.1, 0.0, 0.0, 0.995, 0.0, 0.0, 0.0, 1.0],
    );
    g.clip(
        "wave",
        node("hips"),
        "translation",
        &[0.0, 0.5],
        &[0.0, 0.9, 0.0, 0.0, 0.8, 0.0],
    );
    g.clip(
        "step",
        node("head"),
        "scale",
        &[0.0, 0.5],
        &[1.0, 1.0, 1.0, 1.1, 1.1, 1.1],
    );
    let cubic = [[0.0f32; 4], [0.0, 0.0, 0.0, 1.0], [0.0; 4]].concat();
    let k = g.clip(
        "cubic",
        node("leftUpperArm"),
        "rotation",
        &[0.0, 1.0],
        &[cubic.clone(), cubic].concat(),
    );
    g.j["animations"][k]["samplers"][0]["interpolation"] = json!("CUBICSPLINE");
    let i = g.view(&[0, 0, 0, 0]);
    let v = g.view(&glb::bytes_f(&[-0.1, 0.0, 0.0]));
    let a = g.j["meshes"][1]["primitives"][0]["attributes"]["POSITION"]
        .as_u64()
        .expect("a number") as usize;
    g.j["accessors"][a]["sparse"] = json!({ "count": 1, "indices": { "bufferView": i, "componentType": glb::U8 }, "values": { "bufferView": v } });
    let faces = json!({ "preset": {
        "blink": { "morphTargetBinds": [{ "node": node("head"), "index": 0, "weight": 1.0 }] },
        "happy": { "isBinary": true, "morphTargetBinds": [{ "node": node("head"), "index": 1, "weight": 0.5 }], "textureTransformBinds": [{ "material": m, "offset": [0.5, 0.0], "scale": [1.0, 1.0] }] },
    } });
    glb::vrm(&mut g, &bones, faces);
    g.bytes()
}

/// a skinned box with shared joints and matrices
fn skinned() -> Vec<u8> {
    let mut g = common::bad::skinned(6, 2);
    let eye = [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let a = g.floats("MAT4", 16, &eye.repeat(6));
    g.j["skins"][0]["inverseBindMatrices"] = json!(a);
    g.clip(
        "spin",
        2,
        "rotation",
        &[0.0, 1.0],
        &[0.0, 0.0, 0.0, 1.0, 0.0, 0.7, 0.0, 0.7],
    );
    g.bytes()
}

fn old() -> Vec<u8> {
    let (mut g, bones) = glb::somebody(1.1, false, true);
    glb::old_vrm(&mut g, &bones);
    g.extension("VRM", json!({ "humanoid": { "humanBones": bones.iter().map(|(b, n)| json!({ "bone": b, "node": n })).collect::<Vec<_>>() }, "blendShapeMaster": { "blendShapeGroups": [{ "presetName": "blink", "binds": [] }] } }));
    g.bytes()
}

fn sources() -> Vec<Vec<u8>> {
    let plain: Glb = Glb::one_box();
    // the built-in figure is the largest by far and the slowest to read: one in five
    vec![
        person(),
        skinned(),
        builtin::file("a").to_vec(),
        old(),
        plain.bytes(),
    ]
}

/// file number k: which one it comes from, what was done to it, and what it is now
fn damaged(src: &[Vec<u8>], k: usize) -> (usize, &'static str, Vec<u8>) {
    let mut r = Dice::new(mix(k as u64 + 4));
    let (s, kind) = (k % src.len(), KINDS[(k / src.len()) % KINDS.len()]);
    let d = &src[s];
    let json = u32::from_le_bytes(d[12..16].try_into().expect("four bytes")) as usize;
    let mut b = d.clone();
    let pick = |r: &mut Dice, of: &[usize]| of[r.below(of.len())];
    match kind {
        "cut" => b.truncate(r.below(d.len())),
        "json" => {
            for _ in 0..pick(&mut r, &[1, 1, 3, 10]) {
                b[20 + r.below(json)] = (32 + r.below(95)) as u8;
            }
        }
        "binary" => {
            for _ in 0..pick(&mut r, &[1, 20, 500, 5000]) {
                b[28 + json + r.below(d.len() - 28 - json)] = r.below(256) as u8;
            }
        }
        "header" => {
            for _ in 0..2 {
                b[r.below(24)] = r.below(256) as u8;
            }
        }
        "digit" => {
            // another digit: wrong counts, offsets, indices
            let at: Vec<usize> = (20..20 + json).filter(|&i| d[i].is_ascii_digit()).collect();
            for _ in 0..pick(&mut r, &[1, 2, 5]) {
                b[pick(&mut r, &at)] = b'0' + r.below(10) as u8;
            }
        }
        "huge" => {
            // whole numbers that no program likes
            let text = String::from_utf8_lossy(&d[20..20 + json]).into_owned();
            let mut spans = vec![];
            let mut from = None;
            for (i, c) in text.bytes().enumerate() {
                let num = c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'e' | b'E' | b'+');
                let starts = i > 0 && matches!(text.as_bytes()[i - 1], b':' | b',' | b'[');
                match (from, num) {
                    (None, true) if starts => from = Some(i),
                    (Some(f), false) => {
                        spans.push((f, i));
                        from = None;
                    }
                    _ => {}
                }
            }
            let mut t = text;
            for _ in 0..pick(&mut r, &[1, 1, 2]) {
                let (f, e) = spans[r.below(spans.len())];
                if e <= t.len() && t.is_char_boundary(f) && t.is_char_boundary(e) {
                    let bad = [
                        "-1",
                        "0",
                        "1",
                        "255",
                        "65535",
                        "4294967295",
                        "4294967296",
                        "9223372036854775807",
                        "18446744073709551615",
                        "1e39",
                        "-1e39",
                        "1e-40",
                        "0.5",
                        "null",
                        "\"x\"",
                        "[]",
                        "{}",
                    ];
                    t.replace_range(f..e, bad[r.below(bad.len())]);
                    spans.retain(|s| s.1 < f);
                    if spans.is_empty() {
                        break;
                    }
                }
            }
            b = glb::raw(t.as_bytes(), Some(&d[28 + json..]));
        }
        _ => {
            // floats and whole numbers that are none, where numbers begin
            for _ in 0..pick(&mut r, &[1, 3, 40]) {
                let at = 28 + json + r.below((d.len() - 28 - json) / 4) * 4;
                let x: [u8; 4] = [
                    f32::NAN.to_le_bytes(),
                    f32::INFINITY.to_le_bytes(),
                    (-f32::INFINITY).to_le_bytes(),
                    1e38f32.to_le_bytes(),
                    (-1e9f32).to_le_bytes(),
                    1e-42f32.to_le_bytes(),
                    [255; 4],
                    [0; 4],
                ][r.below(8)];
                b[at..at + 4].copy_from_slice(&x);
            }
        }
    }
    (s, kind, b)
}

fn fuzz(n: usize) {
    let src = sources();
    let dir = tempfile::tempdir().expect("a folder");
    let w = Worker::new(Folder::new(dir.path()), Arc::new(|| {}));
    let mut count: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let (mut slowest, mut all) = ((0.0, 0), 0u64);
    for k in 0..n {
        let (_, kind, data) = damaged(&src, k);
        all = mix(all ^ hash_bytes(&data));
        let len = data.len();
        w.push(Task::Work(
            k as u64,
            true,
            Box::new(move |_| {
                let t = cpu();
                let r = swallow(&data, 110);
                Ok(Box::new((r, cpu() - t)) as Made)
            }),
        ));
        let t = Instant::now();
        let a = loop {
            match w.answers().pop() {
                Some(a) => break a,
                None => std::thread::sleep(Duration::from_micros(300)),
            }
            assert!(
                t.elapsed() < Duration::from_secs(60),
                "file {k} ({kind}, {len} bytes) hangs"
            );
        };
        let what = match a {
            Answer::Work { key, result: Ok(b) } if key == k as u64 => {
                let (r, took) = *b
                    .downcast::<(Result<(), Refused>, f64)>()
                    .expect("what the job gave back");
                if took > slowest.0 {
                    slowest = (took, k);
                }
                assert!(
                    took < LONGEST,
                    "file {k} ({kind}, {len} bytes): {took:.1} s"
                );
                match r {
                    Ok(()) => "taken and drawn",
                    Err(_) => "refused",
                }
            }
            // a panic in the job: the worker has caught it, and the user is told that the file
            // could not be read
            Answer::Work {
                key,
                result: Err(Refused::Failed),
            } if key == k as u64 => "caught",
            a => panic!("file {k} ({kind}): {a:?}"),
        };
        *count.entry((kind, what)).or_insert(0) += 1;
    }
    assert_eq!(w.given_up(), 0);
    // the thread that went through all of it still reads a good file
    w.push(Task::Work(
        1 << 40,
        false,
        Box::new(|t| Ok(Box::new(t.load(&FileKey::Body("a"))?.model.tris()) as Made)),
    ));
    let t = Instant::now();
    let last = loop {
        let a = w.answers().pop();
        if a.is_some() || t.elapsed() > Duration::from_secs(60) {
            break a;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    assert!(matches!(last, Some(Answer::Work { result: Ok(_), .. })));
    for ((kind, what), c) in &count {
        println!("{c:>5} {kind}: {what}");
    }
    println!(
        "{n} files, the slowest {:.2} s (number {}), all of them {all:016x}",
        slowest.0, slowest.1
    );
    let of = |what: &str| {
        count
            .iter()
            .filter(|c| c.0.1 == what)
            .map(|c| c.1)
            .sum::<usize>()
    };
    assert_eq!(of("taken and drawn") + of("refused") + of("caught"), n);
    // a test that refuses everything, or takes everything, would look at nothing
    assert!(
        of("taken and drawn") > n / 10 && of("refused") > n / 4,
        "{count:?}"
    );
    // none is known; if one turns up, the worker has held it, and the reader has to be mended
    assert_eq!(of("caught"), 0, "a panic was caught");
}

#[test]
fn avatar_fuzz() {
    fuzz(400);
}

#[test]
#[ignore = "4,000 files: some minutes of one core (make check-slow)"]
fn avatar_fuzz_many() {
    // LCO_AVATAR_FUZZ=100000 for a night
    fuzz(
        std::env::var("LCO_AVATAR_FUZZ")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(4000),
    );
}

#[test]
fn avatar_fuzz_list_is_the_same_every_time() {
    let src = sources();
    for k in (0..400).step_by(37) {
        assert_eq!(damaged(&src, k).2, damaged(&src, k).2);
    }
    // and no two of them are the same file
    let mut seen = std::collections::HashSet::new();
    let small: Vec<usize> = (0..400).filter(|k| k % src.len() != 2).collect();
    let twice = small
        .iter()
        .filter(|k| !seen.insert(hash_bytes(&damaged(&src, **k).2)))
        .count();
    assert!(twice < 8, "{twice}");
    // what is damaged here is fine as it is
    // (the built-in figure, with its wardrobe, is over what a user's file may hold: as a user's
    // file it is refused for its triangles, which is the limit working, not damage)
    for s in &src {
        let big = s.as_slice() == builtin::file("a");
        assert_eq!(
            swallow(s, 64),
            if big { Err(Refused::Triangles) } else { Ok(()) }
        );
    }
}

/// The built-in figure is read with its own, higher limit (`read_builtin`); damaged copies of it
/// must reach the deep reader (a user-limit read would stop at the size check, so it fuzzes little)
/// and must never panic.
#[test]
fn avatar_fuzz_builtin_reader() {
    use lco_avatar::import;
    use lco_avatar::refused::Stop;
    let src = sources();
    let mut deep = 0;
    // file numbers whose source is the built-in figure (number 2 of the five)
    for k in (0..src.len() * KINDS.len() * 4)
        .filter(|k| k % src.len() == 2)
        .take(24)
    {
        let (_, _, data) = damaged(&src, k);
        let r = std::panic::catch_unwind(|| import::read_builtin(&data, &Stop::new()));
        match r {
            Err(_) => panic!("file {k}: the built-in reader panicked"),
            Ok(Err(Refused::Triangles)) => {
                panic!("file {k}: refused for triangles under the built-in limit")
            }
            Ok(Ok(_)) | Ok(Err(_)) => deep += 1,
        }
    }
    assert!(deep >= 20);
}
