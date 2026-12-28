//! A tool for looking at figures without the app and without a card.
//!   figure info <file>...                        what is in a file, or why it is refused
//!   figure still <out.png> [key=value]...        one picture: preset=3 | file=x.glb | outline=1, view=body|head|back, h=700, turn=30, face=happy,
//!                                                clip=wave@1.2, threads=2, mirror=0.19, fill=, feet=, aspect=
//!   figure sheet <out.png>                       every preset, three outfits from three sides, the views
//!   figure random <out.png>                      twenty figures of the form's Random
//!   figure choices <out.png>                     every choice of the form's rows
//!   figure bench                                 what reading, stills and poses cost here
use lco_avatar::choices::Look;
use lco_avatar::figure::Dress;
use lco_avatar::loaded::{FileKey, Loaded};
use lco_avatar::look::View;
use lco_avatar::pose::{Pose, sample};
use lco_avatar::refused::Stop;
use lco_avatar::still::{self, Spec, Still, Want};
use lco_avatar::{builtin, cover, import, measure, presets};
use std::collections::HashMap;
use std::time::Instant;

fn save(path: &str, s: &Still) {
    image::save_buffer(path, &s.px, s.w, s.h, image::ExtendedColorType::Rgba8)
        .expect("the picture can be written");
}

fn rss() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    s.split(' ')
        .nth(1)
        .and_then(|x| x.parse::<f64>().ok())
        .unwrap_or(0.0)
        * 4096.0
        / 1048576.0
}

fn info(path: &str) {
    let t = Instant::now();
    let Ok(data) = std::fs::read(path) else {
        return println!("{path}: cannot be opened");
    };
    match std::panic::catch_unwind(|| import::read(&data, &Stop::new())) {
        Err(_) => println!("{path}: PANIC"),
        Ok(Err(e)) => println!(
            "{path}: refused: {e} ({:.1} ms)",
            t.elapsed().as_secs_f32() * 1e3
        ),
        Ok(Ok(m)) => {
            println!(
                "{path}: {} bytes, read in {:.1} ms, {:.1} MiB in memory",
                data.len(),
                t.elapsed().as_secs_f32() * 1e3,
                m.bytes() as f64 / 1048576.0
            );
            println!(
                "  {} nodes, {} joints, {} parts, {} vertices, {} triangles, {} materials, {} pictures",
                m.nodes.len(),
                m.palette.len(),
                m.parts.len(),
                m.verts(),
                m.tris(),
                m.mats.len(),
                m.images.len()
            );
            println!(
                "  name '{}', credit '{}', bones {}, person {}, faces {}",
                m.name,
                m.credit,
                m.human.len(),
                m.humanoid(),
                m.exprs.len()
            );
            println!(
                "  body {:.3}, height {:.3}, surface {:.2} heights squared",
                m.body,
                m.height,
                cover::at_rest(&m)
            );
            for c in &m.clips {
                println!(
                    "  clip {} {:.2} s, {} tracks",
                    c.name,
                    c.len,
                    c.channels.len()
                );
            }
            if m.sets.is_some() {
                let d = Dress::new(&m, None, builtin::rows());
                println!(
                    "  proportions {:?}, hair over the head {:.4}",
                    measure::proportions(&m, &d, "idle"),
                    measure::hair_share(&m, &d)
                );
            }
        }
    }
}

fn load(a: &HashMap<String, String>) -> (Loaded, Spec) {
    let stop = Stop::new();
    let ours = || Loaded::body("a", &stop).expect("the built-in figure can be read");
    if let Some(f) = a.get("file") {
        let data = std::fs::read(f).expect("the file can be read");
        let l = Loaded::user(FileKey::User("0".into(), 0), &data, &ours(), &stop)
            .unwrap_or_else(|e| panic!("{e}"));
        return (l, Spec::file("0", 0));
    }
    let rows = builtin::rows();
    let mut spec = match a.get("preset") {
        Some(p) => presets::find(rows, p).expect("such a preset").spec(),
        None => Spec::look(rows.usual()),
    };
    if let Some(s) = &a.get("look") {
        let mut l: Look = spec.look.clone().unwrap_or_default();
        for x in s.split(',') {
            let (k, v) = x.split_once(':').expect("row:choice");
            l = rows.with(&l, k, v).expect("such a row and choice");
        }
        spec = Spec::look(l);
    }
    if a.contains_key("outline") {
        spec = Spec::nobody();
    }
    let FileKey::Body(b) = spec.file else {
        unreachable!()
    };
    (
        Loaded::body(b, &stop).expect("the built-in figure can be read"),
        spec,
    )
}

fn picture(l: &Loaded, spec: &Spec, a: &HashMap<String, String>) -> Still {
    let num = |k: &str, d: f32| a.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    let face: Vec<(&str, f32)> = a
        .get("face")
        .iter()
        .flat_map(|f| f.split('+'))
        .map(|f| (f, 1.0))
        .collect();
    let mut want = Want {
        view: View::parse(a.get("view").map(|s| s.as_str()).unwrap_or("")),
        height: num("h", 700.0) as u32,
        turn: num("turn", 0.0),
        face: &face,
        threads: num("threads", 2.0) as usize,
        ..Want::default()
    };
    want.stage.fill = num("fill", want.stage.fill);
    want.stage.feet = num("feet", want.stage.feet);
    want.stage.aspect = num("aspect", want.stage.aspect);
    // as the first theme with figures has it
    want.stage.mirror = num("mirror", 0.0);
    let mut p = l.stand_pose(&spec.dress(l));
    if let Some(c) = a.get("clip") {
        let (n, t) = c.split_once('@').unwrap_or((c, "0"));
        match l.clips.iter().position(|c| c.name == n) {
            Some(c) => {
                p = l.moment(&spec.dress(l), Some(c), t.parse().expect("seconds"));
            }
            None => println!(
                "no clip {n}; there are {:?}",
                l.info.iter().map(|c| &c.name).collect::<Vec<_>>()
            ),
        }
    }
    still::draw_pose(l, &spec.dress(l), &p, &want, &Stop::new()).unwrap_or_else(|e| panic!("{e}"))
}

/// lays pictures side by side on a plain ground
fn lay(rows: &[Vec<Still>], ground: [u8; 3]) -> Still {
    let w = rows
        .iter()
        .map(|r| r.iter().map(|s| s.w).sum::<u32>())
        .max()
        .unwrap_or(1);
    let h = rows
        .iter()
        .map(|r| r.iter().map(|s| s.h).max().unwrap_or(0))
        .sum::<u32>();
    let mut px = [ground[0], ground[1], ground[2], 255].repeat((w * h) as usize);
    let mut y0 = 0;
    for r in rows {
        let mut x0 = (w - r.iter().map(|s| s.w).sum::<u32>()) / 2;
        let tall = r.iter().map(|s| s.h).max().unwrap_or(0);
        for s in r {
            for y in 0..s.h {
                for x in 0..s.w {
                    let (i, o) = (
                        ((y * s.w + x) * 4) as usize,
                        (((y0 + tall - s.h + y) * w + x0 + x) * 4) as usize,
                    );
                    let a = s.px[i + 3] as u32;
                    for k in 0..3 {
                        px[o + k] = ((s.px[i + k] as u32 * a + px[o + k] as u32 * (255 - a) + 127)
                            / 255) as u8;
                    }
                }
            }
            x0 += s.w;
        }
        y0 += tall;
    }
    Still { w, h, px }
}

fn sheet(out: &str) {
    let args = |s: &str| -> HashMap<String, String> {
        s.split_whitespace()
            .filter_map(|x| x.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    };
    let mut rows: Vec<Vec<Still>> = vec![];
    let one = |s: &str| {
        let a = args(s);
        let (l, spec) = load(&a);
        picture(&l, &spec, &a)
    };
    rows.push(
        (1..=10)
            .map(|i| one(&format!("preset={i} h=430")))
            .collect(),
    );
    rows.push(vec![
        one("preset=1 h=430 turn=0"),
        one("preset=1 h=430 turn=90"),
        one("preset=1 view=back h=430"),
        one("preset=1 h=430 clip=wave@1.2"),
        one("preset=1 h=430 clip=look@2.5"),
        one("outline=1 h=430"),
        one("preset=1 view=head h=430"),
        one("preset=4 view=head h=430 face=happy"),
    ]);
    save(out, &lay(&rows, [96, 108, 118]));
}

/// twenty figures as Random makes them
fn random(out: &str) {
    let rows = builtin::rows();
    let one = |k: u64| {
        let spec = Spec::look(rows.random(k));
        let FileKey::Body(b) = spec.file else {
            unreachable!()
        };
        let l = Loaded::body(b, &Stop::new()).expect("the built-in figure can be read");
        let a = HashMap::from([("h".to_string(), "430".to_string())]);
        picture(&l, &spec, &a)
    };
    let sheet = [(1..=10).map(one).collect(), (11..=20).map(one).collect()];
    save(out, &lay(&sheet, [96, 108, 118]));
}

/// every choice of the seventeen rows, as the form shows them
fn choices(out: &str) {
    let rows = builtin::rows();
    let lines: [&[&str]; 10] = [
        &["body", "height", "width", "head"],
        &["skin"],
        &["hair"],
        &["hair-color"],
        &["eyes", "brows", "mouth"],
        &["nose", "ears", "face-shape"],
        &["marks"],
        &["top", "bottom", "shoes"],
        &["top-color"],
        &["bottom-color", "glasses"],
    ];
    let mut sheet = vec![];
    for line in lines {
        let mut v = vec![];
        for r in rows.rows.iter().filter(|r| line.contains(&r.id.as_str())) {
            let face = [
                "skin",
                "hair",
                "hair-color",
                "eyes",
                "brows",
                "mouth",
                "nose",
                "ears",
                "face-shape",
                "marks",
                "glasses",
            ]
            .contains(&r.id.as_str());
            for c in &r.choices {
                let l = rows.with(&rows.usual(), &r.id, &c.id).expect("a choice");
                let spec = Spec::look(l);
                let FileKey::Body(b) = spec.file else {
                    unreachable!()
                };
                let l = Loaded::body(b, &Stop::new()).expect("the built-in figure can be read");
                let a = if face {
                    [("view", "head"), ("h", "128")]
                } else {
                    [("view", "body"), ("h", "240")]
                };
                let a = a.map(|(k, v)| (k.to_string(), v.to_string()));
                v.push(picture(&l, &spec, &HashMap::from(a)));
            }
        }
        sheet.push(v);
    }
    save(out, &lay(&sheet, [96, 108, 118]));
}

fn bench() {
    let r0 = rss();
    let stop = Stop::new();
    let t = Instant::now();
    std::hint::black_box(builtin::presets());
    let once = t.elapsed().as_secs_f32() * 1e3;
    println!("the rows and the ready-made figures, read once at the start: {once:.2} ms");
    for b in ["a", "b"] {
        let t = Instant::now();
        let n = 20;
        for _ in 0..n {
            std::hint::black_box(
                import::read_builtin(builtin::file(b), &stop)
                    .map(|m| m.tris())
                    .unwrap_or(0),
            );
        }
        println!(
            "read body {b}: {:.2} ms ({} bytes)",
            t.elapsed().as_secs_f32() * 1e3 / n as f32,
            builtin::file(b).len()
        );
    }
    let l = Loaded::body("a", &stop).expect("the built-in figure can be read");
    let t = Instant::now();
    l.mips(&stop).expect("mips");
    println!(
        "smaller copies of its pictures: {:.1} ms; held {:.1} MiB, process {:.1} to {:.1} MiB",
        t.elapsed().as_secs_f32() * 1e3,
        l.bytes() as f64 / 1048576.0,
        r0,
        rss()
    );
    let d = Dress::new(&l.model, Some(&builtin::rows().usual()), builtin::rows());
    for (h, view) in [
        (256, View::Head),
        (430, View::Body),
        (700, View::Body),
        (1400, View::Body),
        (2160, View::Body),
    ] {
        for threads in [1, 2] {
            let want = Want {
                view,
                height: h,
                threads,
                ..Want::default()
            };
            let mut v: Vec<f32> = (0..9)
                .map(|_| {
                    let t = Instant::now();
                    std::hint::black_box(still::draw(&l, &d, &want, &stop).expect("a picture"));
                    t.elapsed().as_secs_f32() * 1e3
                })
                .collect();
            v.sort_by(|a, b| a.total_cmp(b));
            println!(
                "still {} {h}, {threads} threads: {:.1} ms",
                view.name(),
                v[4]
            );
        }
    }
    let mut rig = lco_avatar::pose::Rig::new(&l.model);
    let (mut p, mut q) = (Pose::rest(&l.model), Pose::rest(&l.model));
    let t = Instant::now();
    let n = 10_000;
    for i in 0..n {
        p.copy_from(&q);
        sample(&l.clips[0], i as f32 * 0.016 % 7.0, &mut p);
        sample(&l.clips[1], i as f32 * 0.016 % 6.0, &mut q);
        p.blend(&q, 0.5);
        rig.layers(
            &l.model,
            &mut p,
            lco_avatar::pose::Layers {
                breath: 1.0,
                look: (4.0, 2.0),
                eyes: (0.0, 0.0),
                held: None,
            },
            i as f64 * 0.016,
        );
        rig.palette(&l.model, &p, l.model.root, 1.0);
    }
    println!(
        "pose and palette (two clips, layers): {:.1} us",
        t.elapsed().as_secs_f32() * 1e6 / n as f32
    );
    let t = Instant::now();
    for i in 0..n {
        std::hint::black_box(cover::fits(&l.model, &rig.pal, &d.hidden, i));
    }
    println!(
        "surface watch of a live figure: {:.1} us",
        t.elapsed().as_secs_f32() * 1e6 / n as f32
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let kv: HashMap<String, String> = args
        .iter()
        .filter_map(|x| x.split_once('='))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    match (args.first().map(|s| s.as_str()), args.get(1)) {
        (Some("info"), Some(_)) => args[1..].iter().for_each(|p| info(p)),
        (Some("still"), Some(out)) => {
            let (l, spec) = load(&kv);
            save(out, &picture(&l, &spec, &kv));
        }
        (Some("sheet"), Some(out)) => sheet(out),
        (Some("random"), Some(out)) => random(out),
        (Some("choices"), Some(out)) => choices(out),
        (Some("bench"), _) => bench(),
        _ => println!(
            "figure info <file>... | still <out.png> key=value... | sheet, random, choices <out.png> | bench"
        ),
    }
}
