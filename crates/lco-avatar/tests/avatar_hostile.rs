//! Files that mean harm: each is refused or taken as it should be, without a panic, and without
//! keeping a core busy for long.
mod common;
use common::bad::{self, Want};
use common::{cpu, swallow};
use lco_avatar::refused::{Refused, Stop};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// seconds of one core for one file: reading, fitting clips, two stills, 24 poses
const LONGEST: f64 = 3.0;
/// the same for files that do not draw much: those that only ask for much reading
const READING: f64 = 1.0;
/// Bytes of one request for memory: the largest picture of sixteen bits a channel takes 134 MB, the
/// largest list of the JSON reader 174 MB (130,000 materials). Zeros that nobody touches cost
/// nothing at first, so only the request itself shows that a file's number was believed.
const MOST: usize = 180_000_000;

thread_local! {
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

/// remembers the largest request of every thread, and refuses what would take the machine down
struct Watch;

fn seen(n: usize) -> bool {
    let _ = LARGEST.try_with(|l| l.set(l.get().max(n)));
    n < 1 << 30
}

// SAFETY: everything is handed on to the system's allocator as it came, or refused with a null.
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if seen(l.size()) {
            unsafe { System.alloc(l) }
        } else {
            std::ptr::null_mut()
        }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if seen(l.size()) {
            unsafe { System.alloc_zeroed(l) }
        } else {
            std::ptr::null_mut()
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if seen(n) {
            unsafe { System.realloc(p, l, n) }
        } else {
            std::ptr::null_mut()
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static WATCH: Watch = Watch;

fn run(only: &str) {
    let longest = if only == "slow" { READING } else { LONGEST };
    let (mut wrong, mut n, mut slowest) = (vec![], 0, (0.0, ""));
    for b in bad::list().into_iter().filter(|b| b.name.starts_with(only)) {
        let data = (b.make)();
        LARGEST.set(0);
        let t = cpu();
        let got = catch_unwind(AssertUnwindSafe(|| swallow(&data, 256)));
        let took = cpu() - t;
        let asked = LARGEST.get();
        n += 1;
        if asked > MOST {
            wrong.push(format!("{}: {asked} bytes at once", b.name));
        }
        if took > slowest.0 {
            slowest = (took, b.name);
        }
        if took > longest {
            wrong.push(format!("{}: {took:.1} s", b.name));
        }
        if let (Want::Any, Ok(r)) = (b.want, &got) {
            println!(
                "    {}: {}",
                b.name,
                r.map_or_else(|e| format!("{e:?}"), |()| "taken".to_string())
            );
        }
        match (&got, b.want) {
            (Err(_), _) => wrong.push(format!("{}: a panic", b.name)),
            (Ok(Ok(())), Want::No(l)) => wrong.push(format!("{}: taken, and not {l:?}", b.name)),
            (Ok(Err(e)), Want::No(l)) if !l.contains(e) => {
                wrong.push(format!("{}: {e:?}, and not {l:?}", b.name))
            }
            (Ok(Err(e)), Want::Yes) => wrong.push(format!("{}: {e:?}, and not taken", b.name)),
            _ => {}
        }
    }
    println!(
        "{only} {n} files, the slowest {:.2} s ({})",
        slowest.0, slowest.1
    );
    assert!(n > 0 && wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn avatar_hostile_outside() {
    for k in [
        "nothing",
        "one byte",
        "only",
        "a ",
        "zeros",
        "version",
        "numbers",
        "two",
        "rubbish",
        "no numbers",
        "fewer",
    ] {
        run(k);
    }
}

#[test]
fn avatar_hostile_json() {
    run("JSON");
}

#[test]
fn avatar_hostile_nodes() {
    run("nodes");
}

#[test]
fn avatar_hostile_accessors() {
    for k in ["accessor", "view", "sparse", "mesh"] {
        run(k);
    }
}

#[test]
fn avatar_hostile_skins() {
    run("skin");
}

#[test]
fn avatar_hostile_pictures() {
    run("picture");
}

/// The decoder gets only the pieces of a PNG that make its picture. Those are all of them: a picture
/// with a palette and holes in it looks the same, whatever else lies between.
#[test]
fn avatar_hostile_pictures_keep_what_they_show() {
    use bad::{ihdr, png_of};
    let stored = |d: &[u8]| {
        let (mut a, mut b) = (1u32, 0u32);
        for x in d {
            a = (a + *x as u32) % 65521;
            b = (b + a) % 65521;
        }
        let n = d.len() as u16;
        let mut z = vec![0x78, 0x01, 0x01];
        z.extend(n.to_le_bytes());
        z.extend((!n).to_le_bytes());
        z.extend(d);
        z.extend((b << 16 | a).to_be_bytes());
        z
    };
    let pixels = stored(&[0, 0, 1, 2]);
    let file = png_of(&[
        (b"IHDR", ihdr(3, 1, 8, 3, false)),
        (b"iCCP", b"rubbish".to_vec()),
        (b"PLTE", vec![200, 10, 20, 30, 210, 40, 50, 60, 220]),
        (b"tEXt", vec![b'x'; 100_000]),
        (b"tRNS", vec![255, 128]),
        (b"gAMA", vec![0; 3]),
        (b"IDAT", pixels[..5].to_vec()),
        (b"IDAT", pixels[5..].to_vec()),
        (b"zTXt", vec![1; 10]),
        (b"IEND", vec![]),
    ]);
    let mut g = common::glb::Glb::one_box();
    g.shown_picture(&file, "image/png");
    let m = common::glb::read(&g.bytes()).expect("a file");
    assert_eq!(
        (m.images[0].w, m.images[0].h, &m.images[0].px[..]),
        (
            3,
            1,
            &[200, 10, 20, 255, 30, 210, 40, 128, 50, 60, 220, 255][..]
        )
    );
}

/// The watchdog can only tell a job to stop. Whoever is told ends with that answer, wherever it
/// stands.
#[test]
fn avatar_hostile_stops_at_every_question() {
    use lco_avatar::loaded::{FileKey, Loaded};
    use lco_avatar::still::{self, Spec, Want};
    // a person with all there is: a skin, clips, faces, pictures
    let (mut g, bones) = common::glb::person(1.0, true);
    common::glb::vrm(&mut g, &bones, serde_json::json!({}));
    let m = g.shown_picture(&common::glb::png(2500, 40), "image/png");
    g.j["meshes"][0]["primitives"][0]["material"] = m.into();
    let data = g.bytes();
    let work = |stop: &Stop| {
        let key = FileKey::User("x".into(), 0);
        let l = Loaded::user(key, &data, common::body("a"), stop)?;
        let want = Want {
            height: 64,
            threads: 1,
            ..Want::default()
        };
        still::draw(&l, &Spec::file("x", 0).dress(&l), &want, stop).map(|_| ())
    };
    let mut n = 0;
    loop {
        match catch_unwind(AssertUnwindSafe(|| work(&Stop::after(n)))) {
            Ok(Ok(())) => break,
            r => assert!(
                matches!(r, Ok(Err(Refused::Stopped))),
                "question {n}: {r:?}"
            ),
        }
        n += 1;
    }
    // not one of them was answered with yes and gone over
    let s = Stop::after(u32::MAX - 1);
    work(&s).expect("a still");
    assert_eq!(n, u32::MAX - 1 - s.left());
    assert!(n > 100, "{n}");
}

/// What takes long asks often enough: one more of it is one more question at least.
#[test]
fn avatar_hostile_asks_for_all_that_is_long() {
    use common::glb::{self, Glb};
    use lco_avatar::loaded::{FileKey, Loaded};
    use lco_avatar::still::{self, Spec, Want};
    use serde_json::json;
    let asked = |work: &dyn Fn(&Stop)| {
        let s = Stop::after(u32::MAX - 1);
        work(&s);
        u32::MAX - 1 - s.left()
    };
    let read = |g: &Glb| {
        let d = g.bytes();
        asked(&|s| drop(lco_avatar::import::read(&d, s).expect("a file")))
    };
    let check = |what: &str, few: u32, many: u32, more: u32| {
        println!("{what}: {few} questions, {many}");
        assert!(many >= few + more, "{what}: {few}, {many}, not {more} more");
    };
    let one = Glb::one_box;
    let with = |what: &str, more: u32, change: &dyn Fn(&mut Glb)| {
        let mut g = one();
        let few = read(&g);
        change(&mut g);
        check(what, few, read(&g), more);
    };
    with("ten buffers", 10, &|g| {
        let b = json!({ "byteLength": 1, "uri": "data:application/octet-stream;base64,AAAA" });
        let own = json!({ "byteLength": g.bin.len() });
        g.list("buffers").push(own);
        g.list("buffers").extend(vec![b; 10]);
    });
    // itself, its places and its corners
    with("ten parts", 30, &|g| {
        let p = g.j["meshes"][0]["primitives"][0].clone();
        let all = g.j["meshes"][0]["primitives"].as_array_mut();
        all.expect("a list").extend(vec![p; 10]);
    });
    with("ten shapes", 10, &|g| {
        let t = json!({ "POSITION": g.j["meshes"][0]["primitives"][0]["attributes"]["POSITION"] });
        g.j["meshes"][0]["primitives"][0]["targets"] = json!(vec![t; 10]);
        let binds: Vec<_> = (0..10)
            .map(|i| json!({ "node": 0, "index": i, "weight": 0.01 }))
            .collect();
        g.extension(
            "VRMC_vrm",
            json!({ "expressions": { "preset": { "happy": { "morphTargetBinds": binds } } } }),
        );
    });
    with("ten pictures", 10, &|g| {
        (0..10).for_each(|_| {
            g.shown_picture(&glb::jpeg(8, 8), "image/jpeg");
        });
    });
    with("a picture that is halved once", 2, &|g| {
        g.shown_picture(&glb::jpeg(4096, 1), "image/jpeg");
    });
    // 64 MB that a PNG cannot make smaller, in pieces of 64 KB
    with("a large picture", 900, &|g| {
        let mut d = lco_avatar::plan::Dice::new(5);
        let px: Vec<u8> = (0..4096 * 4096)
            .flat_map(|_| (d.roll() as u32).to_le_bytes())
            .collect();
        let mut p = std::io::Cursor::new(vec![]);
        image::RgbaImage::from_raw(4096, 4096, px)
            .expect("a picture")
            .write_to(&mut p, image::ImageFormat::Png)
            .expect("a PNG");
        g.shown_picture(&p.into_inner(), "image/png");
    });
    // itself and its values, the times that all of them share, the one pose of a clip without length
    with("ten tracks", 22, &|g| {
        let (i, o) = (
            g.floats("SCALAR", 1, &[0.0]),
            g.floats("VEC3", 3, &[0.0; 3]),
        );
        let c = json!({ "sampler": 0, "target": { "node": 0, "path": "translation" } });
        g.j["animations"] =
            json!([{ "samplers": [{ "input": i, "output": o }], "channels": vec![c; 10] }]);
    });
    // every pose that is looked at
    with("a clip of a minute", 200, &|g| {
        g.clip("c", 0, "translation", &[0.0, 60.0], &[0.0; 6]);
    });
    let skins = |n: usize| {
        let mut g = bad::skinned(4, 0);
        let s = g.j["skins"][0].clone();
        let node = g.j["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .find(|x| x["skin"] == 0);
        let node = node.expect("a node with the skin").clone();
        for k in 1..n {
            let m = [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0f32,
            ];
            let a = g.floats("MAT4", 16, &m.repeat(4));
            let mut s = s.clone();
            s["inverseBindMatrices"] = json!(a);
            g.list("skins").push(s);
            let mut x = node.clone();
            x["skin"] = json!(k);
            g.node(x);
        }
        read(&g)
    };
    // its matrices; its mesh is a part once more, with four lists of its own
    check("ten skins", skins(1), skins(11), 60);

    // what is made of it: clips of ours for a person, and the poses of these
    let ours = common::body("a");
    let user = |g: &Glb| {
        let d = g.bytes();
        Loaded::user(FileKey::User("x".into(), 0), &d, ours, &Stop::new()).expect("a figure")
    };
    let (mut g, bones) = glb::person(1.0, false);
    glb::vrm(&mut g, &bones, json!({}));
    let l = user(&g);
    let d = g.bytes();
    let alone = asked(&|s| drop(lco_avatar::import::read(&d, s).expect("a file")));
    let whole = asked(&|s| {
        let key = FileKey::User("x".into(), 0);
        drop(Loaded::user(key, &d, ours, s).expect("a figure"));
    });
    let poses: f32 = l
        .clips
        .iter()
        .map(|c| c.len * lco_avatar::cover::RATE)
        .sum();
    let clips = l.clips.len() as u32;
    check("our clips", alone, whole, clips + poses as u32);
    let fit = asked(&|s| {
        let c = lco_avatar::retarget::retarget(&ours.model, &ours.clips, &l.model, s);
        drop(c.expect("clips"));
    });
    check("fitting our clips", 0, fit, ours.clips.len() as u32);

    // a still: the pictures of the figure once, every part twice, and the triangles of every band
    let still = |g: &Glb| {
        let l = user(g);
        let d = Spec::file("x", 0).dress(&l);
        let want = Want {
            height: 64,
            threads: 1,
            ..Want::default()
        };
        asked(&|s| drop(still::draw(&l, &d, &want, s).expect("a still")))
    };
    let few = still(&one());
    let mut g = one();
    (0..10).for_each(|_| {
        g.shown_picture(&glb::png(8, 8), "image/png");
    });
    check("a still with ten pictures", few, still(&g), 10);
    let mut g = one();
    let p = g.j["meshes"][0]["primitives"][0].clone();
    let all = g.j["meshes"][0]["primitives"].as_array_mut();
    all.expect("a list").extend(vec![p; 10]);
    check("a still with ten parts more", few, still(&g), 20);
    let mut g = one();
    let small = [[0.0, 1.0, 0.2], [0.05, 1.0, 0.2], [0.0, 1.05, 0.2]];
    let (pos, many) = (g.places(&small), g.whole(&[0, 1, 2].repeat(10_240)));
    let m = g.mesh("many", pos, Some(many), None);
    g.node(json!({ "mesh": m }));
    // two for the part; in each of the four bands one for every 1,024 triangles
    check("a still with many triangles", few, still(&g), 42);
}

#[test]
fn avatar_hostile_clips() {
    run("clip");
}

#[test]
fn avatar_hostile_extensions() {
    run("extension");
}

#[test]
fn avatar_hostile_surfaces() {
    run("surface");
}

#[test]
fn avatar_hostile_slow() {
    run("slow");
}

/// Numbers of a face that point outside are left out when the file is read, so that nobody has to
/// look for them later; what is bound twice is one thing.
#[test]
fn avatar_hostile_faces_point_inside() {
    use common::glb::{Glb, read};
    use serde_json::json;
    let face = |new: bool| {
        let mut g = Glb::one_box();
        g.j["meshes"][0]["primitives"][0]["targets"] = json!([{ "POSITION": 0 }]);
        g.material(json!({}));
        if new {
            let shapes: Vec<_> = [(0, 0), (0, 1), (0, 99), (9, 0)]
                .map(|(n, i)| json!({ "node": n, "index": i, "weight": 0.5 }))
                .to_vec();
            let places: Vec<_> = [0, 1, 99]
                .map(|m| json!({ "material": m, "offset": [0.5, 0.0], "scale": [1.0, 1.0] }))
                .to_vec();
            g.extension("VRMC_vrm", json!({ "expressions": { "preset": { "happy": { "morphTargetBinds": shapes, "textureTransformBinds": places } } } }));
        } else {
            let shapes: Vec<_> = [(0, 0), (0, 1), (0, 99), (9, 0)]
                .map(|(m, i)| json!({ "mesh": m, "index": i, "weight": 50.0 }))
                .to_vec();
            g.extension("VRM", json!({ "blendShapeMaster": { "blendShapeGroups": [{ "presetName": "joy", "binds": shapes }] } }));
        }
        read(&g.bytes()).expect("a file").exprs["happy"].clone()
    };
    let f = face(true);
    assert_eq!(f.shapes, [(0, 0, 0.5)]);
    assert_eq!(f.uv.iter().map(|u| u.0).collect::<Vec<_>>(), [0]);
    assert_eq!(face(false).shapes, [(0, 0, 0.5)]);
}

/// A face that moves half a million places is not put on while the figure moves: that work would
/// be the window's, sixty times a second.
#[test]
fn avatar_hostile_heavy_faces() {
    use common::glb::{BOX, Glb, corners};
    use lco_avatar::host::Play;
    use lco_avatar::live::{Live, SHAPED};
    use lco_avatar::loaded::{FileKey, Loaded};
    use lco_avatar::look::View;
    use serde_json::json;
    let moved = |verts: usize, shapes: usize| {
        let mut g = Glb::new();
        let mut v = corners([-0.25, 0.0, -0.15], [0.25, 1.7, 0.15]);
        v.resize(verts, [0.0; 3]);
        let pos = g.places(&v);
        let idx = g.whole(&BOX);
        let m = g.mesh("face", pos, Some(idx), None);
        g.j["meshes"][m]["primitives"][0]["targets"] =
            json!(vec![json!({ "POSITION": pos }); shapes]);
        let n = g.node(json!({ "mesh": m }));
        let binds: Vec<_> = (0..shapes)
            .map(|i| json!({ "node": n, "index": i, "weight": 0.01 }))
            .collect();
        g.extension(
            "VRMC_vrm",
            json!({ "expressions": { "preset": { "happy": { "morphTargetBinds": binds } } } }),
        );
        let l = Loaded::user(
            FileKey::User("x".into(), 0),
            &g.bytes(),
            common::body("a"),
            &Stop::new(),
        )
        .expect("a figure");
        assert_eq!(l.moves, verts * shapes);
        let d = lco_avatar::still::Spec::file("x", 0).dress(&l);
        let mut live = Live::new(&l, &d);
        let play = Play {
            layers: vec![],
            breath: 0.0,
            look: (0.0, 0.0),
            blink: 0.0,
            face: &["happy"],
            turn: 0.0,
            own: 1.0,
            floor: 1.0,
            rest: 0.0,
            time: 0.0,
            eyes: (0.0, 0.0),
            held: None,
        };
        live.play(&l, &d, View::Body, &play);
        live.face.shapes.len()
    };
    assert_eq!(moved(SHAPED / 10, 10), 10);
    assert_eq!(moved(SHAPED / 10 + 1, 10), 0);
    assert_eq!(moved(40_000, 100), 0);
}

#[test]
fn avatar_hostile_every_file_has_a_test() {
    let groups = [
        "nothing",
        "one byte",
        "only",
        "a ",
        "zeros",
        "version",
        "numbers",
        "two",
        "rubbish",
        "no numbers",
        "fewer",
        "JSON",
        "nodes",
        "accessor",
        "view",
        "sparse",
        "mesh",
        "skin",
        "picture",
        "clip",
        "extension",
        "surface",
        "slow",
    ];
    let mut names = std::collections::HashSet::new();
    for b in bad::list() {
        assert!(groups.iter().any(|g| b.name.starts_with(g)), "{}", b.name);
        assert!(names.insert(b.name), "{} is there twice", b.name);
    }
}

/// every beginning of a file, up to all of it
#[test]
fn avatar_hostile_every_cut() {
    let d = common::glb::Glb::one_box().bytes();
    for n in 0..d.len() {
        let e = catch_unwind(|| lco_avatar::import::read(&d[..n], &Stop::new()).err());
        assert!(
            matches!(e, Ok(Some(Refused::CutOff | Refused::NotGltf))),
            "{n} bytes: {e:?}"
        );
    }
    assert!(lco_avatar::import::read(&d, &Stop::new()).is_ok());
}

/// every byte of a small file bent in four ways
#[test]
fn avatar_hostile_every_byte() {
    let (g, bones) = common::glb::person(1.0, true);
    let mut g = g;
    common::glb::vrm(
        &mut g,
        &bones,
        serde_json::json!({ "preset": { "blink": { "textureTransformBinds": [{ "material": 0, "offset": [0.5, 0.0], "scale": [1.0, 1.0] }] } } }),
    );
    let d = g.bytes();
    let (mut taken, mut refused, t) = (0, 0, cpu());
    for at in 0..d.len() {
        for how in 0..4u8 {
            let mut x = d.clone();
            x[at] = [0, 0xff, x[at] ^ 0x80, x[at].wrapping_add(1)][how as usize];
            match catch_unwind(|| lco_avatar::import::read(&x, &Stop::new()).is_ok()) {
                Ok(true) => taken += 1,
                Ok(false) => refused += 1,
                Err(_) => panic!("byte {at}, way {how}"),
            }
        }
    }
    println!(
        "{} bytes: {taken} taken, {refused} refused, {:.1} s",
        d.len(),
        cpu() - t
    );
    assert!(taken > 1000 && refused > 1000);
}
